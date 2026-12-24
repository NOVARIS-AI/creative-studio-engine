//! 3D spatial mathematics for perspective-aware canvases and 3D design tools.
use core::ops::{Add, Mul, Neg, Sub};

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub const ZERO: Self = Self {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };

    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    pub fn dot(self, r: Self) -> f64 {
        self.x * r.x + self.y * r.y + self.z * r.z
    }

    pub fn cross(self, r: Self) -> Self {
        Self::new(
            self.y * r.z - self.z * r.y,
            self.z * r.x - self.x * r.z,
            self.x * r.y - self.y * r.x,
        )
    }

    pub fn length(self) -> f64 {
        self.dot(self).sqrt()
    }

    pub fn normalized(self) -> Option<Self> {
        let n = self.length();
        (n.is_finite() && n > f64::EPSILON).then_some(self * (1.0 / n))
    }

    pub fn is_finite(self) -> bool {
        [self.x, self.y, self.z].iter().all(|v| v.is_finite())
    }
}

impl Add for Vec3 {
    type Output = Self;

    fn add(self, r: Self) -> Self {
        Self::new(self.x + r.x, self.y + r.y, self.z + r.z)
    }
}

impl Sub for Vec3 {
    type Output = Self;

    fn sub(self, r: Self) -> Self {
        Self::new(self.x - r.x, self.y - r.y, self.z - r.z)
    }
}

impl Mul<f64> for Vec3 {
    type Output = Self;

    fn mul(self, s: f64) -> Self {
        Self::new(self.x * s, self.y * s, self.z * s)
    }
}

impl Neg for Vec3 {
    type Output = Self;

    fn neg(self) -> Self {
        self * (-1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mat4 {
    pub m: [[f64; 4]; 4],
}

impl Mat4 {
    pub const IDENTITY: Self = Self {
        m: [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ],
    };

    pub const fn new(m: [[f64; 4]; 4]) -> Self {
        Self { m }
    }

    pub fn translation(x: f64, y: f64, z: f64) -> Self {
        let mut m = Self::IDENTITY;
        m.m[0][3] = x;
        m.m[1][3] = y;
        m.m[2][3] = z;
        m
    }

    pub fn scale(x: f64, y: f64, z: f64) -> Self {
        Self::new([
            [x, 0.0, 0.0, 0.0],
            [0.0, y, 0.0, 0.0],
            [0.0, 0.0, z, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ])
    }

    pub fn transform_point(self, p: Vec3) -> Option<Vec3> {
        let v = [p.x, p.y, p.z, 1.0];
        let mut o = [0.0; 4];
        for (r, out) in o.iter_mut().enumerate() {
            *out = (0..4).map(|c| self.m[r][c] * v[c]).sum();
        }
        if !o.iter().all(|x| x.is_finite()) || o[3].abs() <= f64::EPSILON {
            return None;
        }
        Some(Vec3::new(o[0] / o[3], o[1] / o[3], o[2] / o[3]))
    }

    /// Gauss-Jordan inverse with partial pivoting.
    pub fn inverse(self) -> Option<Self> {
        if self.m.iter().flatten().any(|v| !v.is_finite()) {
            return None;
        }

        let mut a = [[0.0; 8]; 4];
        for (r, row) in a.iter_mut().enumerate() {
            for (c, value) in row.iter_mut().take(4).enumerate() {
                *value = self.m[r][c];
            }
            row[r + 4] = 1.0;
        }

        for c in 0..4 {
            let p = (c..4).max_by(|&x, &y| a[x][c].abs().total_cmp(&a[y][c].abs()))?;
            if a[p][c].abs() <= 1e-14 {
                return None;
            }
            a.swap(c, p);
            let d = a[c][c];
            for value in &mut a[c] {
                *value /= d;
            }
            let pivot_row = a[c];
            for (r, row) in a.iter_mut().enumerate() {
                if r != c {
                    let factor = row[c];
                    for (value, pivot_value) in row.iter_mut().zip(pivot_row.iter()) {
                        *value -= factor * pivot_value;
                    }
                }
            }
        }

        let mut out = [[0.0; 4]; 4];
        for (r, row) in out.iter_mut().enumerate() {
            for (c, value) in row.iter_mut().enumerate() {
                *value = a[r][c + 4];
            }
        }
        Some(Self::new(out))
    }
}

impl Mul for Mat4 {
    type Output = Self;

    fn mul(self, r: Self) -> Self {
        let mut o = [[0.0; 4]; 4];
        for (i, row) in o.iter_mut().enumerate() {
            for (j, cell) in row.iter_mut().enumerate() {
                *cell = (0..4).map(|k| self.m[i][k] * r.m[k][j]).sum();
            }
        }
        Self::new(o)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quaternion {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub w: f64,
}

impl Quaternion {
    pub const IDENTITY: Self = Self {
        x: 0.0,
        y: 0.0,
        z: 0.0,
        w: 1.0,
    };

    pub fn from_axis_angle(axis: Vec3, radians: f64) -> Option<Self> {
        if !radians.is_finite() {
            return None;
        }
        let a = axis.normalized()?;
        let (s, c) = (radians * 0.5).sin_cos();
        Some(Self {
            x: a.x * s,
            y: a.y * s,
            z: a.z * s,
            w: c,
        })
    }

    pub fn normalized(self) -> Option<Self> {
        let n = (self.x * self.x + self.y * self.y + self.z * self.z + self.w * self.w).sqrt();
        (n.is_finite() && n > f64::EPSILON).then_some(Self {
            x: self.x / n,
            y: self.y / n,
            z: self.z / n,
            w: self.w / n,
        })
    }

    pub fn conjugate(self) -> Self {
        Self {
            x: -self.x,
            y: -self.y,
            z: -self.z,
            w: self.w,
        }
    }

    pub fn rotate(self, v: Vec3) -> Option<Vec3> {
        let q = self.normalized()?;
        let u = Vec3::new(q.x, q.y, q.z);
        Some(v * (q.w * q.w - u.dot(u)) + u * (2.0 * u.dot(v)) + u.cross(v) * (2.0 * q.w))
    }
}

impl Mul for Quaternion {
    type Output = Self;

    fn mul(self, r: Self) -> Self {
        Self {
            x: self.w * r.x + self.x * r.w + self.y * r.z - self.z * r.y,
            y: self.w * r.y - self.x * r.z + self.y * r.w + self.z * r.x,
            z: self.w * r.z + self.x * r.y - self.y * r.x + self.z * r.w,
            w: self.w * r.w - self.x * r.x - self.y * r.y - self.z * r.z,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matrix_inverse_round_trip() {
        let m = Mat4::translation(3.0, -2.0, 5.0) * Mat4::scale(2.0, 4.0, 0.5);
        let p = Vec3::new(2.0, 3.0, -1.0);
        let q = m
            .inverse()
            .unwrap()
            .transform_point(m.transform_point(p).unwrap())
            .unwrap();
        assert!((q - p).length() < 1e-10);
    }

    #[test]
    fn quaternion_rotation() {
        let q = Quaternion::from_axis_angle(
            Vec3::new(0.0, 0.0, 1.0),
            core::f64::consts::FRAC_PI_2,
        )
        .unwrap();
        let p = q.rotate(Vec3::new(1.0, 0.0, 0.0)).unwrap();
        assert!(p.x.abs() < 1e-10 && (p.y - 1.0).abs() < 1e-10);
    }

    #[test]
    fn singular_inverse_fails() {
        assert!(Mat4::scale(1.0, 0.0, 1.0).inverse().is_none());
    }
}
