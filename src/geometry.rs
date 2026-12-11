//! Core geometric primitives.

use crate::math::Vec2;

/// Axis-aligned rectangle represented by its minimum and maximum corners.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub min: Vec2,
    pub max: Vec2,
}

impl Rect {
    pub fn new(min: Vec2, max: Vec2) -> Option<Self> {
        if !min.is_finite() || !max.is_finite() || min.x > max.x || min.y > max.y {
            return None;
        }
        Some(Self { min, max })
    }

    pub fn from_origin_size(origin: Vec2, size: Vec2) -> Option<Self> {
        if size.x < 0.0 || size.y < 0.0 || !size.is_finite() {
            return None;
        }
        Self::new(origin, origin + size)
    }

    pub fn width(self) -> f64 {
        self.max.x - self.min.x
    }

    pub fn height(self) -> f64 {
        self.max.y - self.min.y
    }

    pub fn area(self) -> f64 {
        self.width() * self.height()
    }

    pub fn contains(self, point: Vec2) -> bool {
        point.x >= self.min.x
            && point.x <= self.max.x
            && point.y >= self.min.y
            && point.y <= self.max.y
    }

    pub fn intersects(self, other: Self) -> bool {
        self.min.x <= other.max.x
            && self.max.x >= other.min.x
            && self.min.y <= other.max.y
            && self.max.y >= other.min.y
    }

    pub fn union(self, other: Self) -> Self {
        Self {
            min: Vec2::new(self.min.x.min(other.min.x), self.min.y.min(other.min.y)),
            max: Vec2::new(self.max.x.max(other.max.x), self.max.y.max(other.max.y)),
        }
    }
}

/// Cubic Bézier curve with two endpoints and two control points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CubicBezier {
    pub p0: Vec2,
    pub p1: Vec2,
    pub p2: Vec2,
    pub p3: Vec2,
}

impl CubicBezier {
    pub const fn new(p0: Vec2, p1: Vec2, p2: Vec2, p3: Vec2) -> Self {
        Self { p0, p1, p2, p3 }
    }

    pub fn evaluate(self, t: f64) -> Option<Vec2> {
        if !t.is_finite() || !(0.0..=1.0).contains(&t) {
            return None;
        }
        let u = 1.0 - t;
        Some(
            self.p0 * (u * u * u)
                + self.p1 * (3.0 * u * u * t)
                + self.p2 * (3.0 * u * t * t)
                + self.p3 * (t * t * t),
        )
    }

    pub fn derivative(self, t: f64) -> Option<Vec2> {
        if !t.is_finite() || !(0.0..=1.0).contains(&t) {
            return None;
        }
        let u = 1.0 - t;
        Some(
            (self.p1 - self.p0) * (3.0 * u * u)
                + (self.p2 - self.p1) * (6.0 * u * t)
                + (self.p3 - self.p2) * (3.0 * t * t),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rectangle_checks_containment_and_intersection() {
        let a = Rect::from_origin_size(Vec2::new(0.0, 0.0), Vec2::new(10.0, 8.0)).unwrap();
        let b = Rect::from_origin_size(Vec2::new(9.0, 2.0), Vec2::new(4.0, 4.0)).unwrap();
        assert!(a.contains(Vec2::new(5.0, 5.0)));
        assert!(a.intersects(b));
        assert_eq!(a.union(b).area(), 104.0);
    }

    #[test]
    fn invalid_rectangles_are_rejected() {
        assert!(Rect::new(Vec2::new(2.0, 0.0), Vec2::new(1.0, 1.0)).is_none());
    }

    #[test]
    fn cubic_bezier_hits_its_endpoints() {
        let curve = CubicBezier::new(
            Vec2::new(0.0, 0.0),
            Vec2::new(0.0, 10.0),
            Vec2::new(10.0, 10.0),
            Vec2::new(10.0, 0.0),
        );
        assert_eq!(curve.evaluate(0.0), Some(curve.p0));
        assert_eq!(curve.evaluate(1.0), Some(curve.p3));
        assert_eq!(curve.evaluate(0.5), Some(Vec2::new(5.0, 7.5)));
        assert!(curve.evaluate(1.1).is_none());
    }
}
