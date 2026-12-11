//! Deterministic image-domain mathematics; pixel buffers are row-major single-channel planes.
#[derive(Debug, Clone, PartialEq)]
pub struct Plane {
    pub width: usize,
    pub height: usize,
    pub data: Vec<f32>,
}
impl Plane {
    pub fn new(width: usize, height: usize, data: Vec<f32>) -> Option<Self> {
        if width == 0
            || height == 0
            || width.checked_mul(height)? != data.len()
            || data.iter().any(|v| !v.is_finite())
        {
            None
        } else {
            Some(Self {
                width,
                height,
                data,
            })
        }
    }
    pub fn get_clamped(&self, x: isize, y: isize) -> f32 {
        let xx = x.clamp(0, self.width as isize - 1) as usize;
        let yy = y.clamp(0, self.height as isize - 1) as usize;
        self.data[yy * self.width + xx]
    }
}
/// Correlation with an odd-sized kernel and clamped edge extension.
pub fn convolve(input: &Plane, kernel: &[f32], kw: usize, kh: usize) -> Option<Plane> {
    if kw == 0
        || kh == 0
        || kw % 2 == 0
        || kh % 2 == 0
        || kw.checked_mul(kh)? != kernel.len()
        || kernel.iter().any(|v| !v.is_finite())
    {
        return None;
    }
    let mut out = vec![0.; input.data.len()];
    for y in 0..input.height {
        for x in 0..input.width {
            let mut sum = 0.0f64;
            for ky in 0..kh {
                for kx in 0..kw {
                    let p = input.get_clamped(
                        x as isize + kx as isize - (kw / 2) as isize,
                        y as isize + ky as isize - (kh / 2) as isize,
                    ) as f64;
                    sum += p * kernel[ky * kw + kx] as f64;
                }
            }
            out[y * input.width + x] = sum as f32;
        }
    }
    Plane::new(input.width, input.height, out)
}
pub fn resample_bilinear(input: &Plane, width: usize, height: usize) -> Option<Plane> {
    if width == 0 || height == 0 {
        return None;
    }
    let mut out = vec![0.; width.checked_mul(height)?];
    for y in 0..height {
        let sy = if height == 1 {
            0.
        } else {
            y as f64 * (input.height - 1) as f64 / (height - 1) as f64
        };
        let y0 = sy.floor() as usize;
        let y1 = (y0 + 1).min(input.height - 1);
        let fy = (sy - y0 as f64) as f32;
        for x in 0..width {
            let sx = if width == 1 {
                0.
            } else {
                x as f64 * (input.width - 1) as f64 / (width - 1) as f64
            };
            let x0 = sx.floor() as usize;
            let x1 = (x0 + 1).min(input.width - 1);
            let fx = (sx - x0 as f64) as f32;
            let a = input.data[y0 * input.width + x0] * (1. - fx)
                + input.data[y0 * input.width + x1] * fx;
            let b = input.data[y1 * input.width + x0] * (1. - fx)
                + input.data[y1 * input.width + x1] * fx;
            out[y * width + x] = a * (1. - fy) + b * fy;
        }
    }
    Plane::new(width, height, out)
}
/// Iterative radix-2 FFT. Inverse mode scales the output by N.
pub fn fft(real: &mut [f64], imag: &mut [f64], inverse: bool) -> Option<()> {
    let n = real.len();
    if n == 0
        || n != imag.len()
        || !n.is_power_of_two()
        || real.iter().chain(imag.iter()).any(|v| !v.is_finite())
    {
        return None;
    }
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            real.swap(i, j);
            imag.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let angle = 2.0 * core::f64::consts::PI / len as f64 * if inverse { 1. } else { -1. };
        let (wi0, wr0) = angle.sin_cos();
        for i in (0..n).step_by(len) {
            let (mut wr, mut wi) = (1., 0.);
            for k in 0..len / 2 {
                let u = i + k;
                let v = u + len / 2;
                let tr = wr * real[v] - wi * imag[v];
                let ti = wr * imag[v] + wi * real[v];
                real[v] = real[u] - tr;
                imag[v] = imag[u] - ti;
                real[u] += tr;
                imag[u] += ti;
                let nr = wr * wr0 - wi * wi0;
                wi = wr * wi0 + wi * wr0;
                wr = nr;
            }
        }
        len *= 2;
    }
    if inverse {
        for i in 0..n {
            real[i] /= n as f64;
            imag[i] /= n as f64;
        }
    }
    Some(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn identity_kernel() {
        let p = Plane::new(2, 2, vec![1., 2., 3., 4.]).unwrap();
        let q = convolve(&p, &[1.], 1, 1).unwrap();
        assert_eq!(p, q);
    }
    #[test]
    fn bilinear_preserves_corners() {
        let p = Plane::new(2, 2, vec![0., 1., 2., 3.]).unwrap();
        let q = resample_bilinear(&p, 3, 3).unwrap();
        assert_eq!(q.data[0], 0.);
        assert_eq!(q.data[8], 3.);
    }
    #[test]
    fn fft_roundtrip() {
        let mut r = vec![1., 2., 3., 4.];
        let mut i = vec![0.; 4];
        let orig = r.clone();
        fft(&mut r, &mut i, false).unwrap();
        fft(&mut r, &mut i, true).unwrap();
        for (a, b) in r.iter().zip(orig) {
            assert!((a - b).abs() < 1e-10);
        }
    }
}
