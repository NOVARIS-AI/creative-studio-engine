//! RGBA image operations using linear-light premultiplied-alpha interpolation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RgbaImage {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageRect {
    pub x: usize,
    pub y: usize,
    pub width: usize,
    pub height: usize,
}
impl RgbaImage {
    pub fn new(w: usize, h: usize, p: Vec<u8>) -> Option<Self> {
        if w == 0 || h == 0 || w.checked_mul(h)?.checked_mul(4)? != p.len() {
            None
        } else {
            Some(Self {
                width: w,
                height: h,
                pixels: p,
            })
        }
    }
    pub fn pixel(&self, x: usize, y: usize) -> Option<[u8; 4]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let i = (y * self.width + x) * 4;
        self.pixels[i..i + 4].try_into().ok()
    }
    /// Rotate clockwise by an integer number of quarter turns.
    pub fn rotate_quarter_turns(&self, turns: u8) -> Option<Self> {
        let turns = turns % 4;
        if turns == 0 {
            return Some(self.clone());
        }
        let (width, height) = if turns.is_multiple_of(2) {
            (self.width, self.height)
        } else {
            (self.height, self.width)
        };
        let mut pixels = vec![0; width.checked_mul(height)?.checked_mul(4)?];
        for y in 0..self.height {
            for x in 0..self.width {
                let (nx, ny) = match turns {
                    1 => (self.height - 1 - y, x),
                    2 => (self.width - 1 - x, self.height - 1 - y),
                    _ => (y, self.width - 1 - x),
                };
                let src = (y * self.width + x) * 4;
                let dst = (ny * width + nx) * 4;
                pixels[dst..dst + 4].copy_from_slice(&self.pixels[src..src + 4]);
            }
        }
        Self::new(width, height, pixels)
    }
    /// Flip pixels across the horizontal or vertical image axis.
    pub fn flip(&self, horizontal: bool) -> Option<Self> {
        let mut pixels = vec![0; self.pixels.len()];
        for y in 0..self.height {
            for x in 0..self.width {
                let nx = if horizontal { self.width - 1 - x } else { x };
                let ny = if horizontal { y } else { self.height - 1 - y };
                let src = (y * self.width + x) * 4;
                let dst = (ny * self.width + nx) * 4;
                pixels[dst..dst + 4].copy_from_slice(&self.pixels[src..src + 4]);
            }
        }
        Self::new(self.width, self.height, pixels)
    }
    pub fn crop(&self, r: ImageRect) -> Option<Self> {
        if r.width == 0
            || r.height == 0
            || r.x.checked_add(r.width)? > self.width
            || r.y.checked_add(r.height)? > self.height
        {
            return None;
        }
        let mut p = Vec::with_capacity(r.width * r.height * 4);
        for y in r.y..r.y + r.height {
            let i = (y * self.width + r.x) * 4;
            p.extend_from_slice(&self.pixels[i..i + r.width * 4])
        }
        Self::new(r.width, r.height, p)
    }
    fn sample(&self, x: usize, y: usize) -> [f64; 4] {
        let i = (y * self.width + x) * 4;
        let a = self.pixels[i + 3] as f64 / 255.;
        [
            dec(self.pixels[i] as f64 / 255.) * a,
            dec(self.pixels[i + 1] as f64 / 255.) * a,
            dec(self.pixels[i + 2] as f64 / 255.) * a,
            a,
        ]
    }
    /// Nearest-neighbour resampling; preserves source pixel values exactly.
    pub fn resample_nearest(&self, w: usize, h: usize) -> Option<Self> {
        if w == 0 || h == 0 {
            return None;
        }
        let mut pixels = vec![0; w.checked_mul(h)?.checked_mul(4)?];
        for y in 0..h {
            let sy = (y as u128 * self.height as u128 / h as u128) as usize;
            for x in 0..w {
                let sx = (x as u128 * self.width as u128 / w as u128) as usize;
                let src = (sy.min(self.height - 1) * self.width + sx.min(self.width - 1)) * 4;
                let dst = (y * w + x) * 4;
                pixels[dst..dst + 4].copy_from_slice(&self.pixels[src..src + 4]);
            }
        }
        Self::new(w, h, pixels)
    }
    pub fn resize_bilinear(&self, w: usize, h: usize) -> Option<Self> {
        if w == 0 || h == 0 {
            return None;
        }
        let mut p = vec![0; w.checked_mul(h)?.checked_mul(4)?];
        for y in 0..h {
            let sy = if h == 1 {
                0.
            } else {
                y as f64 * (self.height - 1) as f64 / (h - 1) as f64
            };
            let (y0, y1, fy) = (
                sy.floor() as usize,
                (sy.floor() as usize + 1).min(self.height - 1),
                sy.fract(),
            );
            for x in 0..w {
                let sx = if w == 1 {
                    0.
                } else {
                    x as f64 * (self.width - 1) as f64 / (w - 1) as f64
                };
                let (x0, x1, fx) = (
                    sx.floor() as usize,
                    (sx.floor() as usize + 1).min(self.width - 1),
                    sx.fract(),
                );
                let a = self.sample(x0, y0);
                let b = self.sample(x1, y0);
                let c = self.sample(x0, y1);
                let d = self.sample(x1, y1);
                let i = (y * w + x) * 4;
                let alpha = (a[3] * (1. - fx) * (1. - fy)
                    + b[3] * fx * (1. - fy)
                    + c[3] * (1. - fx) * fy
                    + d[3] * fx * fy)
                    .clamp(0., 1.);
                if alpha > 1e-12 {
                    for k in 0..3 {
                        let v = (a[k] * (1. - fx) * (1. - fy)
                            + b[k] * fx * (1. - fy)
                            + c[k] * (1. - fx) * fy
                            + d[k] * fx * fy)
                            / alpha;
                        p[i + k] = (enc(v.clamp(0., 1.)) * 255.).round() as u8
                    }
                }
                p[i + 3] = (alpha * 255.).round() as u8
            }
        }
        Self::new(w, h, p)
    }
    pub fn convolve(&self, k: &[f32], kw: usize, kh: usize) -> Option<Self> {
        if kw == 0
            || kh == 0
            || kw.is_multiple_of(2)
            || kh.is_multiple_of(2)
            || kw.checked_mul(kh)? != k.len()
            || k.iter().any(|v| !v.is_finite())
        {
            return None;
        }
        let mut p = vec![0; self.pixels.len()];
        for y in 0..self.height {
            for x in 0..self.width {
                let mut s = [0.; 4];
                for ky in 0..kh {
                    for kx in 0..kw {
                        let xx = (x as isize + kx as isize - (kw / 2) as isize)
                            .clamp(0, self.width as isize - 1)
                            as usize;
                        let yy = (y as isize + ky as isize - (kh / 2) as isize)
                            .clamp(0, self.height as isize - 1)
                            as usize;
                        let q = self.sample(xx, yy);
                        for c in 0..4 {
                            s[c] += q[c] * k[ky * kw + kx] as f64
                        }
                    }
                }
                let i = (y * self.width + x) * 4;
                let a = s[3].clamp(0., 1.);
                if a > 1e-12 {
                    for c in 0..3 {
                        p[i + c] = (enc((s[c] / a).clamp(0., 1.)) * 255.).round() as u8
                    }
                }
                p[i + 3] = (a * 255.).round() as u8
            }
        }
        Self::new(self.width, self.height, p)
    }
    pub fn create_alpha_mask(&self) -> Option<Self> {
        let mut out = self.clone();
        for pixel in out.pixels.as_chunks_mut::<4>().0 {
            let lum = 0.2126 * dec(pixel[0] as f64 / 255.0)
                + 0.7152 * dec(pixel[1] as f64 / 255.0)
                + 0.0722 * dec(pixel[2] as f64 / 255.0);
            pixel[3] = (pixel[3] as f64 * lum.clamp(0.0, 1.0)).round() as u8;
        }
        Some(out)
    }
    pub fn sharpen(&self, amount: f32) -> Option<Self> {
        if !amount.is_finite() || !(0.0..=2.0).contains(&amount) {
            return None;
        }
        let a = amount;
        self.convolve(&[0.0, -a, 0.0, -a, 1.0 + 4.0 * a, -a, 0.0, -a, 0.0], 3, 3)
    }
    pub fn denoise_median(&self, radius: usize) -> Option<Self> {
        if radius > 4 {
            return None;
        }
        let mut pixels = vec![0; self.pixels.len()];
        for y in 0..self.height {
            for x in 0..self.width {
                for channel in 0..4 {
                    let mut values = Vec::new();
                    for yy in y.saturating_sub(radius)..=(y + radius).min(self.height - 1) {
                        for xx in x.saturating_sub(radius)..=(x + radius).min(self.width - 1) {
                            values.push(self.pixels[(yy * self.width + xx) * 4 + channel]);
                        }
                    }
                    values.sort_unstable();
                    pixels[(y * self.width + x) * 4 + channel] = values[values.len() / 2];
                }
            }
        }
        Self::new(self.width, self.height, pixels)
    }
    pub fn adjust_levels(&self, black: f64, white: f64, gamma: f64) -> Option<Self> {
        if !black.is_finite()
            || !white.is_finite()
            || !gamma.is_finite()
            || black < 0.0
            || white > 255.0
            || white <= black
            || !(0.1..=10.0).contains(&gamma)
        {
            return None;
        }
        let mut out = self.clone();
        for pixel in out.pixels.as_chunks_mut::<4>().0 {
            for channel in &mut pixel[..3] {
                let v = ((*channel as f64 - black) / (white - black)).clamp(0.0, 1.0);
                *channel = (v.powf(1.0 / gamma) * 255.0).round() as u8;
            }
        }
        Some(out)
    }
    pub fn adjust_curve(&self, points: &[(u8, u8)]) -> Option<Self> {
        if points.len() < 2
            || points.len() > 32
            || points[0].0 != 0
            || points[points.len() - 1].0 != 255
            || points.windows(2).any(|w| w[0].0 >= w[1].0)
        {
            return None;
        }
        let mut lut = [0u8; 256];
        for value in 0..=255u16 {
            let x = value as u8;
            let pair = points
                .windows(2)
                .find(|w| x >= w[0].0 && x <= w[1].0)
                .unwrap_or(&points[points.len() - 2..]);
            let t = (x.saturating_sub(pair[0].0)) as f64 / (pair[1].0 - pair[0].0) as f64;
            lut[value as usize] = (pair[0].1 as f64 + (pair[1].1 as f64 - pair[0].1 as f64) * t)
                .round()
                .clamp(0.0, 255.0) as u8;
        }
        let mut out = self.clone();
        for pixel in out.pixels.as_chunks_mut::<4>().0 {
            for channel in &mut pixel[..3] {
                *channel = lut[*channel as usize];
            }
        }
        Some(out)
    }
    pub fn sobel_magnitude(&self) -> Option<Vec<f32>> {
        let gx = [-1., 0., 1., -2., 0., 2., -1., 0., 1.];
        let gy = [-1., -2., -1., 0., 0., 0., 1., 2., 1.];
        let lum = |x: usize, y: usize| {
            let i = (y * self.width + x) * 4;
            0.2126 * dec(self.pixels[i] as f64 / 255.)
                + 0.7152 * dec(self.pixels[i + 1] as f64 / 255.)
                + 0.0722 * dec(self.pixels[i + 2] as f64 / 255.)
        };
        let mut o = vec![0.; self.width.checked_mul(self.height)?];
        for y in 0..self.height {
            for x in 0..self.width {
                let (mut a, mut b) = (0., 0.);
                for ky in 0..3 {
                    for kx in 0..3 {
                        let xx = (x as isize + kx as isize - 1).clamp(0, self.width as isize - 1)
                            as usize;
                        let yy = (y as isize + ky as isize - 1).clamp(0, self.height as isize - 1)
                            as usize;
                        let v = lum(xx, yy);
                        a += v * gx[ky * 3 + kx];
                        b += v * gy[ky * 3 + kx]
                    }
                }
                o[y * self.width + x] = (a * a + b * b).sqrt() as f32
            }
        }
        Some(o)
    }
}
fn dec(v: f64) -> f64 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}
fn enc(v: f64) -> f64 {
    if v <= 0.0031308 {
        12.92 * v
    } else {
        1.055 * v.powf(1. / 2.4) - 0.055
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quarter_turn_rotation_and_axis_flips_preserve_pixel_data() {
        let image = RgbaImage::new(2, 1, vec![255, 0, 0, 255, 0, 255, 0, 255]).unwrap();
        let rotated = image.rotate_quarter_turns(1).unwrap();
        assert_eq!((rotated.width, rotated.height), (1, 2));
        assert_eq!(rotated.pixel(0, 0), Some([255, 0, 0, 255]));
        assert_eq!(rotated.pixel(0, 1), Some([0, 255, 0, 255]));
        let flipped = image.flip(true).unwrap();
        assert_eq!(flipped.pixel(0, 0), Some([0, 255, 0, 255]));
        assert_eq!(flipped.pixel(1, 0), Some([255, 0, 0, 255]));
    }
    #[test]
    fn nearest_resampling_preserves_exact_source_pixels() {
        let image = RgbaImage::new(2, 1, vec![10, 20, 30, 255, 200, 210, 220, 255]).unwrap();
        let output = image.resample_nearest(4, 1).unwrap();
        assert_eq!(output.width, 4);
        assert_eq!(output.pixel(0, 0), Some([10, 20, 30, 255]));
        assert_eq!(output.pixel(3, 0), Some([200, 210, 220, 255]));
    }
    #[test]
    fn crop_and_resize() {
        let i = RgbaImage::new(
            2,
            2,
            vec![
                128, 64, 32, 255, 128, 64, 32, 255, 128, 64, 32, 255, 128, 64, 32, 255,
            ],
        )
        .unwrap();
        assert_eq!(
            i.crop(ImageRect {
                x: 1,
                y: 0,
                width: 1,
                height: 2
            })
            .unwrap()
            .width,
            1
        );
        assert_eq!(
            i.resize_bilinear(4, 3).unwrap().pixel(2, 1),
            Some([128, 64, 32, 255])
        );
    }
    #[test]
    fn edge_filter_returns_one_value_per_pixel() {
        let i = RgbaImage::new(2, 1, vec![0, 0, 0, 255, 255, 255, 255, 255]).unwrap();
        assert_eq!(i.sobel_magnitude().unwrap().len(), 2);
    }
}
