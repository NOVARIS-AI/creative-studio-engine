//! Validated vector paths and adaptive cubic flattening.
use crate::{geometry::CubicBezier, math::Vec2};
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PathCommand {
    MoveTo(Vec2),
    LineTo(Vec2),
    CubicTo {
        control1: Vec2,
        control2: Vec2,
        to: Vec2,
    },
    Close,
}
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VectorPath {
    pub commands: Vec<PathCommand>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathError {
    MissingMove,
    NonFinite,
    InvalidTolerance,
    InvalidDepth,
}
impl VectorPath {
    pub fn validate(&self) -> Result<(), PathError> {
        let mut open = false;
        for c in &self.commands {
            match *c {
                PathCommand::MoveTo(p) => {
                    if !p.is_finite() {
                        return Err(PathError::NonFinite);
                    }
                    open = true
                }
                PathCommand::LineTo(p) => {
                    if !open {
                        return Err(PathError::MissingMove);
                    }
                    if !p.is_finite() {
                        return Err(PathError::NonFinite);
                    }
                }
                PathCommand::CubicTo {
                    control1,
                    control2,
                    to,
                } => {
                    if !open {
                        return Err(PathError::MissingMove);
                    }
                    if !control1.is_finite() || !control2.is_finite() || !to.is_finite() {
                        return Err(PathError::NonFinite);
                    }
                }
                PathCommand::Close => {
                    if !open {
                        return Err(PathError::MissingMove);
                    }
                    open = false
                }
            }
        }
        Ok(())
    }
    pub fn flatten(&self, tolerance: f64, max_depth: u8) -> Result<Vec<Vec<Vec2>>, PathError> {
        self.validate()?;
        if !tolerance.is_finite() || tolerance <= 0.0 {
            return Err(PathError::InvalidTolerance);
        }
        if max_depth == 0 || max_depth > 32 {
            return Err(PathError::InvalidDepth);
        }
        let (mut contours, mut current) = (Vec::new(), None);
        let (mut cursor, mut start) = (Vec2::ZERO, Vec2::ZERO);
        for c in &self.commands {
            match *c {
                PathCommand::MoveTo(p) => {
                    if let Some(v) = current.take() {
                        contours.push(v)
                    }
                    current = Some(vec![p]);
                    cursor = p;
                    start = p
                }
                PathCommand::LineTo(p) => {
                    current.as_mut().ok_or(PathError::MissingMove)?.push(p);
                    cursor = p
                }
                PathCommand::CubicTo {
                    control1,
                    control2,
                    to,
                } => {
                    let curve = CubicBezier::new(cursor, control1, control2, to);
                    let mut pts = vec![cursor];
                    flatten_curve(curve, tolerance, max_depth, &mut pts);
                    current
                        .as_mut()
                        .ok_or(PathError::MissingMove)?
                        .extend(pts.into_iter().skip(1));
                    cursor = to
                }
                PathCommand::Close => {
                    let v = current.as_mut().ok_or(PathError::MissingMove)?;
                    if v.last() != Some(&start) {
                        v.push(start)
                    }
                    cursor = start
                }
            }
        }
        if let Some(v) = current {
            contours.push(v)
        }
        Ok(contours)
    }
}
fn dist(p: Vec2, a: Vec2, b: Vec2) -> f64 {
    let d = b - a;
    let n = d.length();
    if n <= f64::EPSILON {
        p.distance(a)
    } else {
        d.cross(p - a).abs() / n
    }
}
fn flatten_curve(c: CubicBezier, tol: f64, depth: u8, out: &mut Vec<Vec2>) {
    if dist(c.p1, c.p0, c.p3).max(dist(c.p2, c.p0, c.p3)) <= tol || depth == 0 {
        out.push(c.p3);
        return;
    }
    if let Some((a, b)) = c.split(0.5) {
        flatten_curve(a, tol, depth - 1, out);
        flatten_curve(b, tol, depth - 1, out)
    } else {
        out.push(c.p3)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn adaptively_flattens_curve() {
        let p = VectorPath {
            commands: vec![
                PathCommand::MoveTo(Vec2::ZERO),
                PathCommand::CubicTo {
                    control1: Vec2::new(0., 10.),
                    control2: Vec2::new(10., 10.),
                    to: Vec2::new(10., 0.),
                },
            ],
        };
        let v = p.flatten(0.1, 16).unwrap();
        assert!(v[0].len() > 4);
        assert_eq!(v[0].last(), Some(&Vec2::new(10., 0.)));
    }
    #[test]
    fn rejects_line_before_move() {
        assert_eq!(
            VectorPath {
                commands: vec![PathCommand::LineTo(Vec2::ZERO)]
            }
            .flatten(1., 8),
            Err(PathError::MissingMove)
        );
    }
}
