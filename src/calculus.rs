//! Numerical differentiation, root finding and adaptive integration.
pub fn derivative<F: Fn(f64) -> f64>(f: &F, x: f64, step: f64) -> Option<f64> {
    if !x.is_finite() || !step.is_finite() || step <= 0.0 {
        return None;
    }
    let h = step * (1.0 + x.abs());
    let v = (f(x + h) - f(x - h)) / (2.0 * h);
    v.is_finite().then_some(v)
}
pub fn second_derivative<F: Fn(f64) -> f64>(f: &F, x: f64, step: f64) -> Option<f64> {
    if !x.is_finite() || !step.is_finite() || step <= 0.0 {
        return None;
    }
    let h = step * (1.0 + x.abs());
    let v = (f(x + h) - 2.0 * f(x) + f(x - h)) / (h * h);
    v.is_finite().then_some(v)
}
/// Newton iteration with a derivative estimated by a central difference.
pub fn newton_root<F: Fn(f64) -> f64>(
    f: F,
    initial: f64,
    tolerance: f64,
    max_iterations: usize,
) -> Option<f64> {
    if !initial.is_finite() || !tolerance.is_finite() || tolerance <= 0.0 {
        return None;
    }
    let mut x = initial;
    for _ in 0..max_iterations {
        let y = f(x);
        if !y.is_finite() {
            return None;
        }
        if y.abs() <= tolerance {
            return Some(x);
        }
        let d = derivative(&f, x, 1e-6)?;
        if d.abs() < 1e-14 {
            return None;
        }
        let next = x - y / d;
        if !next.is_finite() {
            return None;
        }
        if (next - x).abs() <= tolerance {
            return Some(next);
        }
        x = next;
    }
    None
}
fn simpson<F: Fn(f64) -> f64>(f: &F, a: f64, b: f64) -> f64 {
    let c = (a + b) * 0.5;
    (b - a) * (f(a) + 4.0 * f(c) + f(b)) / 6.0
}
fn adaptive<F: Fn(f64) -> f64>(
    f: &F,
    a: f64,
    b: f64,
    whole: f64,
    tol: f64,
    depth: u32,
) -> Option<f64> {
    let c = (a + b) * 0.5;
    let l = simpson(f, a, c);
    let r = simpson(f, c, b);
    if !l.is_finite() || !r.is_finite() {
        return None;
    }
    let delta = l + r - whole;
    if depth == 0 || delta.abs() <= 15.0 * tol {
        return Some(l + r + delta / 15.0);
    }
    Some(adaptive(f, a, c, l, tol * 0.5, depth - 1)? + adaptive(f, c, b, r, tol * 0.5, depth - 1)?)
}
pub fn integrate_adaptive<F: Fn(f64) -> f64>(
    f: F,
    a: f64,
    b: f64,
    tolerance: f64,
    max_depth: u32,
) -> Option<f64> {
    if !a.is_finite() || !b.is_finite() || !tolerance.is_finite() || tolerance <= 0.0 {
        return None;
    }
    if a == b {
        return Some(0.0);
    }
    let w = simpson(&f, a, b);
    if !w.is_finite() {
        return None;
    }
    adaptive(&f, a, b, w, tolerance, max_depth)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn derivatives() {
        assert!((derivative(&|x| x * x * x, 2., 1e-5).unwrap() - 12.).abs() < 1e-7);
        assert!((second_derivative(&|x| x * x, 2., 1e-4).unwrap() - 2.).abs() < 1e-5);
    }
    #[test]
    fn root() {
        assert!((newton_root(|x| x * x - 2., 1., 1e-10, 40).unwrap() - 2f64.sqrt()).abs() < 1e-9);
    }
    #[test]
    fn adaptive_integral() {
        assert!(
            (integrate_adaptive(|x| x.sin(), 0., core::f64::consts::PI, 1e-10, 20).unwrap() - 2.)
                .abs()
                < 1e-9
        );
    }
}
