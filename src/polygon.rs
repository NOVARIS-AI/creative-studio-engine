//! Polygon predicates and measurements for vector editing and hit testing.
use crate::geometry::Rect;
use crate::math::Vec2;
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SegmentHit {
    pub point: Vec2,
    pub t: f64,
    pub u: f64,
}
pub fn signed_area(p: &[Vec2]) -> Option<f64> {
    if p.len() < 3 || p.iter().any(|v| !v.is_finite()) {
        return None;
    }
    let mut s = 0.0;
    for i in 0..p.len() {
        s += p[i].cross(p[(i + 1) % p.len()]);
    }
    Some(s * 0.5)
}
pub fn centroid(p: &[Vec2]) -> Option<Vec2> {
    let a = signed_area(p)?;
    if a.abs() <= 1e-14 {
        return None;
    }
    let mut c = Vec2::ZERO;
    for i in 0..p.len() {
        let x = p[i];
        let y = p[(i + 1) % p.len()];
        c = c + (x + y) * x.cross(y);
    }
    Some(c * (1.0 / (6.0 * a)))
}
pub fn bounds(p: &[Vec2]) -> Option<Rect> {
    if p.is_empty() || p.iter().any(|v| !v.is_finite()) {
        return None;
    }
    let (mut lo, mut hi) = (p[0], p[0]);
    for v in &p[1..] {
        lo.x = lo.x.min(v.x);
        lo.y = lo.y.min(v.y);
        hi.x = hi.x.max(v.x);
        hi.y = hi.y.max(v.y);
    }
    Rect::new(lo, hi)
}
pub fn distance_to_segment(p: Vec2, a: Vec2, b: Vec2) -> f64 {
    let ab = b - a;
    let d = ab.length_squared();
    if d <= f64::EPSILON {
        return p.distance(a);
    }
    let t = ((p - a).dot(ab) / d).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}
/// Even-odd fill rule; points on the boundary count as inside.
pub fn contains_point(poly: &[Vec2], p: Vec2) -> bool {
    if poly.len() < 3 || !p.is_finite() || poly.iter().any(|v| !v.is_finite()) {
        return false;
    }
    let mut inside = false;
    for i in 0..poly.len() {
        let a = poly[i];
        let b = poly[(i + 1) % poly.len()];
        if distance_to_segment(p, a, b) <= 1e-10 {
            return true;
        }
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
    }
    inside
}
pub fn is_convex(p: &[Vec2]) -> Option<bool> {
    if p.len() < 3 || p.iter().any(|v| !v.is_finite()) {
        return None;
    }
    let mut sign = 0.0_f64;
    for i in 0..p.len() {
        let c = (p[(i + 1) % p.len()] - p[i]).cross(p[(i + 2) % p.len()] - p[(i + 1) % p.len()]);
        if c.abs() > 1e-12 {
            if sign == 0.0 {
                sign = c.signum();
            } else if c.signum() != sign {
                return Some(false);
            }
        }
    }
    Some(sign != 0.0)
}
/// Returns finite-segment intersection. Collinear overlap is intentionally not represented.
pub fn segment_intersection(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> Option<SegmentHit> {
    if [a, b, c, d].iter().any(|p| !p.is_finite()) {
        return None;
    }
    let r = b - a;
    let s = d - c;
    let den = r.cross(s);
    if den.abs() <= 1e-12 {
        return None;
    }
    let t = (c - a).cross(s) / den;
    let u = (c - a).cross(r) / den;
    if (-1e-12..=1.0 + 1e-12).contains(&t) && (-1e-12..=1.0 + 1e-12).contains(&u) {
        Some(SegmentHit {
            point: a + r * t,
            t,
            u,
        })
    } else {
        None
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn square_metrics() {
        let p = [
            Vec2::new(0.0, 0.0),
            Vec2::new(4.0, 0.0),
            Vec2::new(4.0, 2.0),
            Vec2::new(0.0, 2.0),
        ];
        assert_eq!(signed_area(&p), Some(8.0));
        assert_eq!(centroid(&p), Some(Vec2::new(2.0, 1.0)));
        assert_eq!(bounds(&p).unwrap().width(), 4.0);
    }
    #[test]
    fn even_odd_contains() {
        let p = [
            Vec2::new(0.0, 0.0),
            Vec2::new(4.0, 0.0),
            Vec2::new(4.0, 4.0),
            Vec2::new(0.0, 4.0),
        ];
        assert!(contains_point(&p, Vec2::new(2.0, 2.0)));
        assert!(!contains_point(&p, Vec2::new(5.0, 2.0)));
    }
    #[test]
    fn segment_crossing() {
        let h = segment_intersection(
            Vec2::new(0.0, 0.0),
            Vec2::new(2.0, 2.0),
            Vec2::new(0.0, 2.0),
            Vec2::new(2.0, 0.0),
        )
        .unwrap();
        assert!((h.point.x - 1.0).abs() < 1e-12 && (h.point.y - 1.0).abs() < 1e-12);
    }
    #[test]
    fn concavity() {
        let p = [
            Vec2::new(0.0, 0.0),
            Vec2::new(2.0, 0.0),
            Vec2::new(1.0, 1.0),
            Vec2::new(2.0, 2.0),
            Vec2::new(0.0, 2.0),
        ];
        assert_eq!(is_convex(&p), Some(false));
    }
}
