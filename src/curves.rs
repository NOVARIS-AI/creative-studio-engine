//! Advanced cubic Bézier operations.
use crate::geometry::{CubicBezier, Rect};
use crate::math::Vec2;
use crate::numerics::solve_quadratic;
impl CubicBezier {
    /// de Casteljau subdivision.
    pub fn split(self, t: f64) -> Option<(Self, Self)> {
        if !t.is_finite() || !(0.0..=1.0).contains(&t) {
            return None;
        }
        let mix = |a: Vec2, b: Vec2| a * (1.0 - t) + b * t;
        let a = mix(self.p0, self.p1);
        let b = mix(self.p1, self.p2);
        let c = mix(self.p2, self.p3);
        let d = mix(a, b);
        let e = mix(b, c);
        let p = mix(d, e);
        Some((Self::new(self.p0, a, d, p), Self::new(p, e, c, self.p3)))
    }
    /// Conservative bounds from the control-point convex hull.
    pub fn control_bounds(self) -> Option<Rect> {
        let xs = [self.p0.x, self.p1.x, self.p2.x, self.p3.x];
        let ys = [self.p0.y, self.p1.y, self.p2.y, self.p3.y];
        if xs.iter().chain(ys.iter()).any(|v| !v.is_finite()) {
            return None;
        }
        Rect::new(
            Vec2::new(
                xs.iter().copied().fold(f64::INFINITY, f64::min),
                ys.iter().copied().fold(f64::INFINITY, f64::min),
            ),
            Vec2::new(
                xs.iter().copied().fold(f64::NEG_INFINITY, f64::max),
                ys.iter().copied().fold(f64::NEG_INFINITY, f64::max),
            ),
        )
    }
    /// Tight bounds from endpoints and roots of each coordinate derivative.
    pub fn tight_bounds(self) -> Option<Rect> {
        let mut ts = vec![0.0, 1.0];
        for (p0, p1, p2, p3) in [
            (self.p0.x, self.p1.x, self.p2.x, self.p3.x),
            (self.p0.y, self.p1.y, self.p2.y, self.p3.y),
        ] {
            let a = -p0 + 3.0 * p1 - 3.0 * p2 + p3;
            let b = 2.0 * (p0 - 2.0 * p1 + p2);
            let c = p1 - p0;
            if a.abs() <= 1e-14 {
                if b.abs() > 1e-14 {
                    let t = -c / b;
                    if t > 0.0 && t < 1.0 {
                        ts.push(t);
                    }
                }
            } else if let Some(roots) = solve_quadratic(3.0 * a, 3.0 * b, 3.0 * c) {
                for t in roots {
                    if t > 0.0 && t < 1.0 {
                        ts.push(t);
                    }
                }
            }
        }
        let pts: Vec<Vec2> = ts
            .into_iter()
            .map(|t| self.evaluate(t))
            .collect::<Option<Vec<_>>>()?;
        let lo = Vec2::new(
            pts.iter().map(|p| p.x).fold(f64::INFINITY, f64::min),
            pts.iter().map(|p| p.y).fold(f64::INFINITY, f64::min),
        );
        let hi = Vec2::new(
            pts.iter().map(|p| p.x).fold(f64::NEG_INFINITY, f64::max),
            pts.iter().map(|p| p.y).fold(f64::NEG_INFINITY, f64::max),
        );
        Rect::new(lo, hi)
    }
    pub fn approximate_length(self, segments: usize) -> Option<f64> {
        if segments == 0 {
            return None;
        }
        let mut prev = self.evaluate(0.0)?;
        let mut len = 0.0;
        for i in 1..=segments {
            let p = self.evaluate(i as f64 / segments as f64)?;
            len += prev.distance(p);
            prev = p;
        }
        len.is_finite().then_some(len)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn split_continuity() {
        let c = CubicBezier::new(
            Vec2::new(0.0, 0.0),
            Vec2::new(0.0, 10.0),
            Vec2::new(10.0, 10.0),
            Vec2::new(10.0, 0.0),
        );
        let (l, r) = c.split(0.5).unwrap();
        assert_eq!(l.p3, r.p0);
        assert_eq!(l.p3, c.evaluate(0.5).unwrap());
    }
    #[test]
    fn tight_bounds() {
        let c = CubicBezier::new(
            Vec2::new(0.0, 0.0),
            Vec2::new(0.0, 10.0),
            Vec2::new(10.0, 10.0),
            Vec2::new(10.0, 0.0),
        );
        assert!(c.tight_bounds().unwrap().max.y < c.control_bounds().unwrap().max.y);
    }
    #[test]
    fn sampled_length() {
        let c = CubicBezier::new(
            Vec2::new(0.0, 0.0),
            Vec2::new(0.0, 10.0),
            Vec2::new(10.0, 10.0),
            Vec2::new(10.0, 0.0),
        );
        assert!((c.approximate_length(1000).unwrap() - 20.0).abs() < 0.01);
    }
}
