//! Projective geometry and 2D homographies.
use crate::math::Vec2;
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Homography {
    pub m: [[f64; 3]; 3],
}
impl Homography {
    pub const IDENTITY: Self = Self {
        m: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
    };
    pub const fn new(m: [[f64; 3]; 3]) -> Self {
        Self { m }
    }
    pub fn transform(self, p: Vec2) -> Option<Vec2> {
        if !p.is_finite() || self.m.iter().flatten().any(|v| !v.is_finite()) {
            return None;
        }
        let x = self.m[0][0] * p.x + self.m[0][1] * p.y + self.m[0][2];
        let y = self.m[1][0] * p.x + self.m[1][1] * p.y + self.m[1][2];
        let w = self.m[2][0] * p.x + self.m[2][1] * p.y + self.m[2][2];
        if !w.is_finite() || w.abs() < 1e-14 {
            return None;
        }
        let q = Vec2::new(x / w, y / w);
        q.is_finite().then_some(q)
    }
    pub fn inverse(self) -> Option<Self> {
        let m = self.m;
        let c = [
            [
                m[1][1] * m[2][2] - m[1][2] * m[2][1],
                m[0][2] * m[2][1] - m[0][1] * m[2][2],
                m[0][1] * m[1][2] - m[0][2] * m[1][1],
            ],
            [
                m[1][2] * m[2][0] - m[1][0] * m[2][2],
                m[0][0] * m[2][2] - m[0][2] * m[2][0],
                m[0][2] * m[1][0] - m[0][0] * m[1][2],
            ],
            [
                m[1][0] * m[2][1] - m[1][1] * m[2][0],
                m[0][1] * m[2][0] - m[0][0] * m[2][1],
                m[0][0] * m[1][1] - m[0][1] * m[1][0],
            ],
        ];
        let d = m[0][0] * c[0][0] + m[0][1] * c[1][0] + m[0][2] * c[2][0];
        if !d.is_finite() || d.abs() < 1e-14 {
            return None;
        }
        let mut o = c;
        for row in &mut o {
            for v in row {
                *v /= d;
            }
        }
        Some(Self::new(o))
    }
    pub fn from_four_points(src: [Vec2; 4], dst: [Vec2; 4]) -> Option<Self> {
        let mut a = [[0.0; 9]; 8];
        for i in 0..4 {
            let (x, y) = (src[i].x, src[i].y);
            let (u, v) = (dst[i].x, dst[i].y);
            if ![x, y, u, v].iter().all(|z| z.is_finite()) {
                return None;
            }
            a[2 * i] = [x, y, 1.0, 0.0, 0.0, 0.0, -u * x, -u * y, u];
            a[2 * i + 1] = [0.0, 0.0, 0.0, x, y, 1.0, -v * x, -v * y, v];
        }
        for c in 0..8 {
            let p = (c..8).max_by(|&i, &j| a[i][c].abs().total_cmp(&a[j][c].abs()))?;
            if a[p][c].abs() < 1e-12 {
                return None;
            }
            a.swap(c, p);
            let d = a[c][c];
            for value in a[c].iter_mut().skip(c) {
                *value /= d;
            }
            let pivot = a[c];
            for (i, row) in a.iter_mut().enumerate() {
                if i != c {
                    let f = row[c];
                    for j in c..9 {
                        row[j] -= f * pivot[j];
                    }
                }
            }
        }
        let h = [
            a[0][8], a[1][8], a[2][8], a[3][8], a[4][8], a[5][8], a[6][8], a[7][8], 1.0,
        ];
        Some(Self::new([
            [h[0], h[1], h[2]],
            [h[3], h[4], h[5]],
            [h[6], h[7], h[8]],
        ]))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn maps_quad() {
        let s = [
            Vec2::new(0., 0.),
            Vec2::new(1., 0.),
            Vec2::new(1., 1.),
            Vec2::new(0., 1.),
        ];
        let d = [
            Vec2::new(2., 3.),
            Vec2::new(5., 2.),
            Vec2::new(4., 7.),
            Vec2::new(1., 6.),
        ];
        let h = Homography::from_four_points(s, d).unwrap();
        for i in 0..4 {
            let p = h.transform(s[i]).unwrap();
            assert!((p.x - d[i].x).abs() < 1e-9 && (p.y - d[i].y).abs() < 1e-9);
        }
    }
    #[test]
    fn inverse_roundtrip() {
        let h = Homography::new([[1., 0.2, 4.], [0.1, 1., 2.], [0.01, 0.02, 1.]]);
        let p = Vec2::new(3., 8.);
        let q = h
            .inverse()
            .unwrap()
            .transform(h.transform(p).unwrap())
            .unwrap();
        assert!((p - q).length() < 1e-9);
    }
}
