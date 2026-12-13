//! Scale-aware geometric predicates and polygon queries.
use crate::math::Vec2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointLocation {
    Outside,
    Boundary,
    Inside,
}

/// Signed twice-area with a scale-aware near-collinearity tolerance.
pub fn orientation(a: Vec2, b: Vec2, c: Vec2) -> Option<i8> {
    if [a.x, a.y, b.x, b.y, c.x, c.y]
        .iter()
        .any(|v| !v.is_finite())
    {
        return None;
    }
    let ab = b - a;
    let ac = c - a;
    let det = ab.cross(ac);
    let scale =
        ab.x.abs()
            .max(ab.y.abs())
            .max(ac.x.abs())
            .max(ac.y.abs())
            .max(1.0);
    let eps = 32.0 * f64::EPSILON * scale * scale;
    Some(if det > eps {
        1
    } else if det < -eps {
        -1
    } else {
        0
    })
}

pub fn point_on_segment(p: Vec2, a: Vec2, b: Vec2) -> Option<bool> {
    let o = orientation(a, b, p)?;
    if o != 0 {
        return Some(false);
    }
    let eps = 64.0
        * f64::EPSILON
        * (a.x.abs() + a.y.abs() + b.x.abs() + b.y.abs() + p.x.abs() + p.y.abs() + 1.0);
    Some(
        p.x >= a.x.min(b.x) - eps
            && p.x <= a.x.max(b.x) + eps
            && p.y >= a.y.min(b.y) - eps
            && p.y <= a.y.max(b.y) + eps,
    )
}

/// Winding-number point classification; works for simple polygons of either winding.
pub fn locate_point(poly: &[Vec2], p: Vec2) -> Option<PointLocation> {
    if poly.len() < 3
        || !p.x.is_finite()
        || !p.y.is_finite()
        || poly.iter().any(|v| !v.x.is_finite() || !v.y.is_finite())
    {
        return None;
    }
    let mut winding = 0i32;
    for i in 0..poly.len() {
        let a = poly[i];
        let b = poly[(i + 1) % poly.len()];
        if point_on_segment(p, a, b)? {
            return Some(PointLocation::Boundary);
        }
        if a.y <= p.y {
            if b.y > p.y && orientation(a, b, p)? > 0 {
                winding += 1;
            }
        } else if b.y <= p.y && orientation(a, b, p)? < 0 {
            winding -= 1;
        }
    }
    Some(if winding == 0 {
        PointLocation::Outside
    } else {
        PointLocation::Inside
    })
}

pub fn segments_intersect(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> Option<bool> {
    let o1 = orientation(a, b, c)?;
    let o2 = orientation(a, b, d)?;
    let o3 = orientation(c, d, a)?;
    let o4 = orientation(c, d, b)?;
    if o1 == 0 && point_on_segment(c, a, b)? {
        return Some(true);
    }
    if o2 == 0 && point_on_segment(d, a, b)? {
        return Some(true);
    }
    if o3 == 0 && point_on_segment(a, c, d)? {
        return Some(true);
    }
    if o4 == 0 && point_on_segment(b, c, d)? {
        return Some(true);
    }
    Some(o1 != o2 && o3 != o4)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn classifies_inside_outside_boundary() {
        let p = [
            Vec2::new(0., 0.),
            Vec2::new(4., 0.),
            Vec2::new(4., 4.),
            Vec2::new(0., 4.),
        ];
        assert_eq!(
            locate_point(&p, Vec2::new(2., 2.)),
            Some(PointLocation::Inside)
        );
        assert_eq!(
            locate_point(&p, Vec2::new(5., 2.)),
            Some(PointLocation::Outside)
        );
        assert_eq!(
            locate_point(&p, Vec2::new(4., 2.)),
            Some(PointLocation::Boundary)
        );
    }
    #[test]
    fn catches_collinear_overlap() {
        assert_eq!(
            segments_intersect(
                Vec2::new(0., 0.),
                Vec2::new(3., 0.),
                Vec2::new(2., 0.),
                Vec2::new(4., 0.)
            ),
            Some(true)
        );
    }
}
