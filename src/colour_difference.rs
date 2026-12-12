//! CIEDE2000 perceptual colour difference.
use crate::colour::Lab;
/// CIEDE2000 colour difference (kL=kC=kH=1), intended for D50/D65-adapted Lab pairs.
pub fn delta_e_2000(a: Lab, b: Lab) -> Option<f64> {
    let vals = [a.l, a.a, a.b, b.l, b.a, b.b];
    if vals.iter().any(|v| !v.is_finite()) {
        return None;
    }
    let (c1, c2) = (a.a.hypot(a.b), b.a.hypot(b.b));
    let cbar = (c1 + c2) / 2.0;
    let c7 = cbar.powi(7);
    let g = 0.5 * (1.0 - (c7 / (c7 + 25.0_f64.powi(7))).sqrt());
    let (a1p, a2p) = (a.a * (1.0 + g), b.a * (1.0 + g));
    let (c1p, c2p) = (a1p.hypot(a.b), a2p.hypot(b.b));
    let hue = |y: f64, x: f64| {
        if x == 0.0 && y == 0.0 {
            0.0
        } else {
            y.atan2(x).to_degrees().rem_euclid(360.0)
        }
    };
    let (h1p, h2p) = (hue(a.b, a1p), hue(b.b, a2p));
    let dl = b.l - a.l;
    let dc = c2p - c1p;
    let dh = if c1p * c2p == 0.0 {
        0.0
    } else {
        let d = h2p - h1p;
        if d.abs() <= 180.0 {
            d
        } else if d > 180.0 {
            d - 360.0
        } else {
            d + 360.0
        }
    };
    let d_h = 2.0 * (c1p * c2p).sqrt() * (dh.to_radians() / 2.0).sin();
    let lbar = (a.l + b.l) / 2.0;
    let cpbar = (c1p + c2p) / 2.0;
    let hpbar = if c1p * c2p == 0.0 {
        h1p + h2p
    } else if (h1p - h2p).abs() <= 180.0 {
        (h1p + h2p) / 2.0
    } else if h1p + h2p < 360.0 {
        (h1p + h2p + 360.0) / 2.0
    } else {
        (h1p + h2p - 360.0) / 2.0
    };
    let t = 1.0 - 0.17 * ((hpbar - 30.0).to_radians()).cos()
        + 0.24 * ((2.0 * hpbar).to_radians()).cos()
        + 0.32 * ((3.0 * hpbar + 6.0).to_radians()).cos()
        - 0.20 * ((4.0 * hpbar - 63.0).to_radians()).cos();
    let sl = 1.0 + 0.015 * (lbar - 50.0).powi(2) / (20.0 + (lbar - 50.0).powi(2)).sqrt();
    let sc = 1.0 + 0.045 * cpbar;
    let sh = 1.0 + 0.015 * cpbar * t;
    let rt = -2.0
        * (cpbar.powi(7) / (cpbar.powi(7) + 25.0_f64.powi(7))).sqrt()
        * (-(((hpbar - 275.0) / 25.0).powi(2))).exp()
        * (60.0 * (-((hpbar - 275.0) / 25.0).powi(2)).exp())
            .to_radians()
            .sin();
    let x = dl / sl;
    let y = dc / sc;
    let z = d_h / sh;
    let result = (x * x + y * y + z * z + rt * y * z).max(0.0).sqrt();
    result.is_finite().then_some(result)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn identical_colours_have_zero_difference() {
        let c = Lab {
            l: 50.,
            a: 2.6772,
            b: -79.7751,
        };
        assert!(delta_e_2000(c, c).unwrap() < 1e-12);
    }
    #[test]
    fn matches_published_reference_pair() {
        let a = Lab {
            l: 50.,
            a: 2.6772,
            b: -79.7751,
        };
        let b = Lab {
            l: 50.,
            a: 0.,
            b: -82.7485,
        };
        assert!((delta_e_2000(a, b).unwrap() - 2.0425).abs() < 0.0002);
    }
}
