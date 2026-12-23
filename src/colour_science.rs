//! Perceptual colour difference and chromaticity utilities.
use crate::colour::{Lab, Rgb, Xyz};
pub fn delta_e_76(a: Lab, b: Lab) -> f64 {
    ((a.l - b.l).powi(2) + (a.a - b.a).powi(2) + (a.b - b.b).powi(2)).sqrt()
}
pub fn lab_chroma(c: Lab) -> f64 {
    c.a.hypot(c.b)
}
pub fn lab_hue_degrees(c: Lab) -> f64 {
    c.b.atan2(c.a).to_degrees().rem_euclid(360.)
}
/// Convert XYZ D65 to linear sRGB. Values may lie outside [0,1] for out-of-gamut colours.
pub fn xyz_to_linear_srgb(c: Xyz) -> Rgb {
    Rgb {
        r: 3.2404542 * c.x - 1.5371385 * c.y - 0.4985314 * c.z,
        g: -0.9692660 * c.x + 1.8760108 * c.y + 0.0415560 * c.z,
        b: 0.0556434 * c.x - 0.2040259 * c.y + 1.0572252 * c.z,
    }
}
/// Simple channel clipping for preview only; not a perceptual gamut-mapping algorithm.
pub fn clip_linear_gamut(c: Rgb) -> Rgb {
    Rgb {
        r: c.r.clamp(0., 1.),
        g: c.g.clamp(0., 1.),
        b: c.b.clamp(0., 1.),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn delta_e_zero() {
        let c = Lab {
            l: 50.,
            a: 10.,
            b: -20.,
        };
        assert_eq!(delta_e_76(c, c), 0.);
    }
    #[test]
    fn neutral_chroma() {
        assert_eq!(
            lab_chroma(Lab {
                l: 50.,
                a: 0.,
                b: 0.
            }),
            0.
        );
    }
}
