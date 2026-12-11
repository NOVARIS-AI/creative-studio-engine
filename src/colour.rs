//! Colour science: sRGB, linear RGB, XYZ D65, CIELAB, HSL and alpha compositing.
use crate::numerics::clamp;
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rgb {
    pub r: f64,
    pub g: f64,
    pub b: f64,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Xyz {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lab {
    pub l: f64,
    pub a: f64,
    pub b: f64,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hsl {
    pub h: f64,
    pub s: f64,
    pub l: f64,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rgba {
    pub r: f64,
    pub g: f64,
    pub b: f64,
    pub a: f64,
}
impl Rgb {
    pub fn new(r: f64, g: f64, b: f64) -> Option<Self> {
        [r, g, b]
            .iter()
            .all(|v| v.is_finite() && (0.0..=1.0).contains(v))
            .then_some(Self { r, g, b })
    }
    pub fn to_linear(self) -> Self {
        Self {
            r: decode(self.r),
            g: decode(self.g),
            b: decode(self.b),
        }
    }
    pub fn to_xyz(self) -> Xyz {
        let c = self.to_linear();
        Xyz {
            x: 0.4124564 * c.r + 0.3575761 * c.g + 0.1804375 * c.b,
            y: 0.2126729 * c.r + 0.7151522 * c.g + 0.0721750 * c.b,
            z: 0.0193339 * c.r + 0.1191920 * c.g + 0.9503041 * c.b,
        }
    }
    pub fn to_hsl(self) -> Hsl {
        let max = self.r.max(self.g).max(self.b);
        let min = self.r.min(self.g).min(self.b);
        let d = max - min;
        let l = (max + min) / 2.0;
        if d == 0.0 {
            return Hsl { h: 0.0, s: 0.0, l };
        }
        let s = d / (1.0 - (2.0 * l - 1.0).abs());
        let h = if max == self.r {
            60.0 * ((self.g - self.b) / d).rem_euclid(6.0)
        } else if max == self.g {
            60.0 * ((self.b - self.r) / d + 2.0)
        } else {
            60.0 * ((self.r - self.g) / d + 4.0)
        };
        Hsl {
            h: h.rem_euclid(360.0),
            s,
            l,
        }
    }
}
impl Xyz {
    pub fn to_lab(self) -> Lab {
        let x = lab_f(self.x / 0.95047);
        let y = lab_f(self.y);
        let z = lab_f(self.z / 1.08883);
        Lab {
            l: 116.0 * y - 16.0,
            a: 500.0 * (x - y),
            b: 200.0 * (y - z),
        }
    }
}
impl Lab {
    pub fn to_xyz(self) -> Xyz {
        let fy = (self.l + 16.0) / 116.0;
        let fx = fy + self.a / 500.0;
        let fz = fy - self.b / 200.0;
        Xyz {
            x: 0.95047 * lab_f_inv(fx),
            y: lab_f_inv(fy),
            z: 1.08883 * lab_f_inv(fz),
        }
    }
}
impl Hsl {
    pub fn to_rgb(self) -> Option<Rgb> {
        if !self.h.is_finite()
            || !self.s.is_finite()
            || !self.l.is_finite()
            || !(0.0..=1.0).contains(&self.s)
            || !(0.0..=1.0).contains(&self.l)
        {
            return None;
        }
        let h = self.h.rem_euclid(360.0) / 60.0;
        let c = (1.0 - (2.0 * self.l - 1.0).abs()) * self.s;
        let x = c * (1.0 - (h.rem_euclid(2.0) - 1.0).abs());
        let (r, g, b) = match h as u8 {
            0 => (c, x, 0.0),
            1 => (x, c, 0.0),
            2 => (0.0, c, x),
            3 => (0.0, x, c),
            4 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };
        let m = self.l - c / 2.0;
        Rgb::new(r + m, g + m, b + m)
    }
}
impl Rgba {
    /// Porter-Duff source-over compositing in linear-light RGB.
    pub fn source_over(self, bg: Self) -> Option<Self> {
        if [self.r, self.g, self.b, self.a, bg.r, bg.g, bg.b, bg.a]
            .iter()
            .any(|v| !v.is_finite() || !(0.0..=1.0).contains(v))
        {
            return None;
        }
        let fg = Rgb {
            r: self.r,
            g: self.g,
            b: self.b,
        }
        .to_linear();
        let back = Rgb {
            r: bg.r,
            g: bg.g,
            b: bg.b,
        }
        .to_linear();
        let a = self.a + bg.a * (1.0 - self.a);
        if a == 0.0 {
            return Some(Self {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            });
        }
        let ch = |f: f64, b: f64| (f * self.a + b * bg.a * (1.0 - self.a)) / a;
        let out = Rgb {
            r: ch(fg.r, back.r),
            g: ch(fg.g, back.g),
            b: ch(fg.b, back.b),
        };
        Some(Self {
            r: encode(out.r),
            g: encode(out.g),
            b: encode(out.b),
            a,
        })
    }
}
fn decode(v: f64) -> f64 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}
fn encode(v: f64) -> f64 {
    let v = clamp(v, 0.0, 1.0).unwrap_or(0.0);
    if v <= 0.0031308 {
        12.92 * v
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}
fn lab_f(v: f64) -> f64 {
    const D: f64 = 6.0 / 29.0;
    if v > D * D * D {
        v.cbrt()
    } else {
        v / (3.0 * D * D) + 4.0 / 29.0
    }
}
fn lab_f_inv(v: f64) -> f64 {
    const D: f64 = 6.0 / 29.0;
    if v > D {
        v * v * v
    } else {
        3.0 * D * D * (v - 4.0 / 29.0)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lab_round_trip() {
        let c = Rgb::new(0.2, 0.5, 0.8).unwrap();
        let xyz = c.to_xyz().to_lab().to_xyz();
        let l = Rgb {
            r: 3.2404542 * xyz.x - 1.5371385 * xyz.y - 0.4985314 * xyz.z,
            g: -0.9692660 * xyz.x + 1.8760108 * xyz.y + 0.0415560 * xyz.z,
            b: 0.0556434 * xyz.x - 0.2040259 * xyz.y + 1.0572252 * xyz.z,
        };
        let back = Rgb::new(encode(l.r), encode(l.g), encode(l.b)).unwrap();
        assert!(
            (back.r - c.r).abs() < 2e-4
                && (back.g - c.g).abs() < 2e-4
                && (back.b - c.b).abs() < 2e-4
        );
    }
    #[test]
    fn hsl_round_trip() {
        let c = Rgb::new(0.9, 0.2, 0.4).unwrap();
        let b = c.to_hsl().to_rgb().unwrap();
        assert!(
            (c.r - b.r).abs() < 1e-10 && (c.g - b.g).abs() < 1e-10 && (c.b - b.b).abs() < 1e-10
        );
    }
    #[test]
    fn source_over() {
        let f = Rgba {
            r: 1.0,
            g: 0.0,
            b: 0.0,
            a: 0.5,
        };
        let b = Rgba {
            r: 0.0,
            g: 0.0,
            b: 1.0,
            a: 1.0,
        };
        let o = f.source_over(b).unwrap();
        assert!((o.a - 1.0).abs() < 1e-12 && o.r > 0.7 && o.b > 0.7);
    }
}
