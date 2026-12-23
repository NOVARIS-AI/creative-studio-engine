//! Two-dimensional transforms and grayscale morphology built on the reference 1D FFT.
use crate::image_math::{fft, Plane};

/// In-place separable 2D FFT. Dimensions must each be powers of two.
pub fn fft2d(
    real: &mut [f64],
    imag: &mut [f64],
    width: usize,
    height: usize,
    inverse: bool,
) -> Option<()> {
    if width == 0
        || height == 0
        || !width.is_power_of_two()
        || !height.is_power_of_two()
        || width.checked_mul(height)? != real.len()
        || real.len() != imag.len()
        || real.iter().chain(imag.iter()).any(|v| !v.is_finite())
    {
        return None;
    }
    let mut r = vec![0.0; width.max(height)];
    let mut i = vec![0.0; width.max(height)];
    for y in 0..height {
        for x in 0..width {
            r[x] = real[y * width + x];
            i[x] = imag[y * width + x];
        }
        fft(&mut r[..width], &mut i[..width], inverse)?;
        for x in 0..width {
            real[y * width + x] = r[x];
            imag[y * width + x] = i[x];
        }
    }
    for x in 0..width {
        for y in 0..height {
            r[y] = real[y * width + x];
            i[y] = imag[y * width + x];
        }
        fft(&mut r[..height], &mut i[..height], inverse)?;
        for y in 0..height {
            real[y * width + x] = r[y];
            imag[y * width + x] = i[y];
        }
    }
    Some(())
}

fn morphology(input: &Plane, rx: usize, ry: usize, dilate: bool) -> Option<Plane> {
    if rx > isize::MAX as usize || ry > isize::MAX as usize {
        return None;
    }
    let mut out = vec![0.0; input.data.len()];
    for y in 0..input.height {
        for x in 0..input.width {
            let mut v = if dilate {
                f32::NEG_INFINITY
            } else {
                f32::INFINITY
            };
            for dy in -(ry as isize)..=(ry as isize) {
                for dx in -(rx as isize)..=(rx as isize) {
                    let p = input.get_clamped(x as isize + dx, y as isize + dy);
                    v = if dilate { v.max(p) } else { v.min(p) };
                }
            }
            out[y * input.width + x] = v;
        }
    }
    Plane::new(input.width, input.height, out)
}
/// Flat rectangular grayscale dilation (maximum filter).
pub fn dilate(input: &Plane, radius_x: usize, radius_y: usize) -> Option<Plane> {
    morphology(input, radius_x, radius_y, true)
}
/// Flat rectangular grayscale erosion (minimum filter).
pub fn erode(input: &Plane, radius_x: usize, radius_y: usize) -> Option<Plane> {
    morphology(input, radius_x, radius_y, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fft2d_roundtrip() {
        let mut r = vec![1., 2., 3., 4.];
        let mut i = vec![0.; 4];
        let o = r.clone();
        fft2d(&mut r, &mut i, 2, 2, false).unwrap();
        fft2d(&mut r, &mut i, 2, 2, true).unwrap();
        for (a, b) in r.iter().zip(o) {
            assert!((a - b).abs() < 1e-10);
        }
    }
    #[test]
    fn morphology_expands_bright_pixel() {
        let p = Plane::new(3, 3, vec![0., 0., 0., 0., 1., 0., 0., 0., 0.]).unwrap();
        let d = dilate(&p, 1, 1).unwrap();
        assert_eq!(d.data, vec![1.; 9]);
    }
}
