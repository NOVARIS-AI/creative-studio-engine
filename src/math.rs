//! Small, deterministic 2D mathematical primitives.

use core::ops::{Add, Div, Mul, Neg, Sub};

/// A two-dimensional vector using f64 precision.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vec2 {
    pub x: f64,
    pub y: f64,
}

impl Vec2 {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    pub fn dot(self, rhs: Self) -> f64 {
        self.x * rhs.x + self.y * rhs.y
    }

    pub fn cross(self, rhs: Self) -> f64 {
        self.x * rhs.y - self.y * rhs.x
    }

    pub fn length_squared(self) -> f64 {
        self.dot(self)
    }

    pub fn length(self) -> f64 {
        self.length_squared().sqrt()
    }

    pub fn distance(self, rhs: Self) -> f64 {
        (self - rhs).length()
    }

    pub fn normalized(self) -> Option<Self> {
        let length = self.length();
        if !length.is_finite() || length <= f64::EPSILON {
            None
        } else {
            Some(self / length)
        }
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}

impl Add for Vec2 {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        Self::new(self.x + rhs.x, self.y + rhs.y)
    }
}
impl Sub for Vec2 {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        Self::new(self.x - rhs.x, self.y - rhs.y)
    }
}
impl Mul<f64> for Vec2 {
    type Output = Self;
    fn mul(self, rhs: f64) -> Self {
        Self::new(self.x * rhs, self.y * rhs)
    }
}
impl Div<f64> for Vec2 {
    type Output = Self;
    fn div(self, rhs: f64) -> Self {
        Self::new(self.x / rhs, self.y / rhs)
    }
}
impl Neg for Vec2 {
    type Output = Self;
    fn neg(self) -> Self {
        Self::new(-self.x, -self.y)
    }
}

/// A 3x3 matrix for 2D affine transformations in homogeneous coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mat3 {
    pub m: [[f64; 3]; 3],
}

impl Mat3 {
    pub const IDENTITY: Self = Self {
        m: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
    };

    pub const fn new(m: [[f64; 3]; 3]) -> Self {
        Self { m }
    }

    pub const fn translation(x: f64, y: f64) -> Self {
        Self::new([[1.0, 0.0, x], [0.0, 1.0, y], [0.0, 0.0, 1.0]])
    }

    pub const fn scale(x: f64, y: f64) -> Self {
        Self::new([[x, 0.0, 0.0], [0.0, y, 0.0], [0.0, 0.0, 1.0]])
    }

    pub fn rotation(radians: f64) -> Self {
        let (sin, cos) = radians.sin_cos();
        Self::new([[cos, -sin, 0.0], [sin, cos, 0.0], [0.0, 0.0, 1.0]])
    }

    pub fn transform_point(self, point: Vec2) -> Vec2 {
        Vec2::new(
            self.m[0][0] * point.x + self.m[0][1] * point.y + self.m[0][2],
            self.m[1][0] * point.x + self.m[1][1] * point.y + self.m[1][2],
        )
    }

    pub fn transform_vector(self, vector: Vec2) -> Vec2 {
        Vec2::new(
            self.m[0][0] * vector.x + self.m[0][1] * vector.y,
            self.m[1][0] * vector.x + self.m[1][1] * vector.y,
        )
    }

    pub fn determinant(self) -> f64 {
        let m = self.m;
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
            - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
    }

    pub fn is_finite(self) -> bool {
        self.m.iter().flatten().all(|value| value.is_finite())
    }
}

impl Mul for Mat3 {
    type Output = Self;

    fn mul(self, rhs: Self) -> Self {
        let mut result = [[0.0; 3]; 3];
        for (row, values) in result.iter_mut().enumerate() {
            for (col, value) in values.iter_mut().enumerate() {
                *value = (0..3).map(|k| self.m[row][k] * rhs.m[k][col]).sum();
            }
        }
        Self::new(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vector_operations_are_consistent() {
        let a = Vec2::new(3.0, 4.0);
        let b = Vec2::new(1.0, 2.0);
        assert_eq!(a + b, Vec2::new(4.0, 6.0));
        assert_eq!(a.dot(b), 11.0);
        assert_eq!(a.cross(b), 2.0);
        assert_eq!(a.length(), 5.0);
    }

    #[test]
    fn zero_vector_cannot_be_normalized() {
        assert_eq!(Vec2::ZERO.normalized(), None);
    }

    #[test]
    fn affine_transform_applies_scale_then_translation() {
        let transform = Mat3::translation(10.0, -2.0) * Mat3::scale(2.0, 3.0);
        assert_eq!(
            transform.transform_point(Vec2::new(4.0, 2.0)),
            Vec2::new(18.0, 4.0)
        );
        assert_eq!(
            transform.transform_vector(Vec2::new(4.0, 2.0)),
            Vec2::new(8.0, 6.0)
        );
    }

    #[test]
    fn rotation_preserves_vector_length() {
        let rotated =
            Mat3::rotation(core::f64::consts::FRAC_PI_2).transform_vector(Vec2::new(3.0, 0.0));
        assert!(rotated.x.abs() < 1e-10);
        assert!((rotated.y - 3.0).abs() < 1e-10);
    }
}
