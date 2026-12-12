//! Numerical analysis primitives for geometry, rendering and layout.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tolerance {
    pub absolute: f64,
    pub relative: f64,
}
impl Tolerance {
    pub const DEFAULT: Self = Self {
        absolute: 1e-12,
        relative: 1e-10,
    };
    pub fn new(absolute: f64, relative: f64) -> Option<Self> {
        (absolute.is_finite() && relative.is_finite() && absolute >= 0.0 && relative >= 0.0)
            .then_some(Self { absolute, relative })
    }
    pub fn equal(self, a: f64, b: f64) -> bool {
        a.is_finite()
            && b.is_finite()
            && (a - b).abs() <= self.absolute.max(self.relative * a.abs().max(b.abs()))
    }
}
pub fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}
pub fn inverse_lerp(a: f64, b: f64, value: f64) -> Option<f64> {
    let d = b - a;
    if !a.is_finite() || !b.is_finite() || !value.is_finite() || d.abs() <= f64::EPSILON {
        None
    } else {
        Some((value - a) / d)
    }
}
pub fn clamp(value: f64, min: f64, max: f64) -> Option<f64> {
    if !value.is_finite() || !min.is_finite() || !max.is_finite() || min > max {
        None
    } else {
        Some(value.max(min).min(max))
    }
}
pub fn smoothstep(edge0: f64, edge1: f64, x: f64) -> Option<f64> {
    let t = inverse_lerp(edge0, edge1, x)?.clamp(0.0, 1.0);
    Some(t * t * (3.0 - 2.0 * t))
}
/// Stable real roots of a*x²+b*x+c=0. Roots are sorted and repeated roots appear once.
pub fn solve_quadratic(a: f64, b: f64, c: f64) -> Option<Vec<f64>> {
    if !a.is_finite() || !b.is_finite() || !c.is_finite() {
        return None;
    }
    if a.abs() <= f64::EPSILON {
        if b.abs() <= f64::EPSILON {
            return Some(Vec::new());
        }
        return Some(vec![-c / b]);
    }
    let disc = b.mul_add(b, -4.0 * a * c);
    if disc < 0.0 {
        return Some(Vec::new());
    }
    let root = disc.sqrt();
    if root == 0.0 {
        return Some(vec![-b / (2.0 * a)]);
    }
    let q = -0.5 * (b + b.signum() * root);
    let mut roots = vec![q / a, c / q];
    roots.sort_by(f64::total_cmp);
    if Tolerance::DEFAULT.equal(roots[0], roots[1]) {
        roots.truncate(1);
    }
    Some(roots)
}
/// Kahan compensated summation.
pub fn compensated_sum(values: impl IntoIterator<Item = f64>) -> Option<f64> {
    let (mut sum, mut correction) = (0.0, 0.0);
    for value in values {
        if !value.is_finite() {
            return None;
        }
        let y = value - correction;
        let next = sum + y;
        correction = (next - sum) - y;
        sum = next;
    }
    Some(sum)
}
/// Composite Simpson integration; the interval count is rounded up to even.
pub fn integrate_simpson<F>(f: F, start: f64, end: f64, intervals: usize) -> Option<f64>
where
    F: Fn(f64) -> f64,
{
    if !start.is_finite() || !end.is_finite() || intervals == 0 {
        return None;
    }
    if start == end {
        return Some(0.0);
    }
    let n = if intervals & 1 == 0 {
        intervals
    } else {
        intervals + 1
    };
    let h = (end - start) / n as f64;
    let mut total = f(start) + f(end);
    if !total.is_finite() {
        return None;
    }
    for i in 1..n {
        let y = f(start + i as f64 * h);
        if !y.is_finite() {
            return None;
        }
        total += if i % 2 == 0 { 2.0 * y } else { 4.0 * y };
    }
    let result = total * h / 3.0;
    result.is_finite().then_some(result)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tolerance() {
        assert!(Tolerance::DEFAULT.equal(1.0, 1.0 + 1e-11));
        assert!(!Tolerance::DEFAULT.equal(1.0, 1.01));
    }
    #[test]
    fn quadratic_stability() {
        assert_eq!(solve_quadratic(0.0, 2.0, -6.0), Some(vec![3.0]));
        let r = solve_quadratic(1.0, 1e8, 1.0).unwrap();
        assert_eq!(r.len(), 2);
        assert!((r[0] * r[1] - 1.0).abs() < 1e-8);
    }
    #[test]
    fn simpson_cubic() {
        assert!((integrate_simpson(|x| x * x * x, 0.0, 1.0, 100).unwrap() - 0.25).abs() < 1e-12);
    }
    #[test]
    fn compensated_sum_rejects_non_finite() {
        assert_eq!(compensated_sum([1.0, 2.0, 3.0]), Some(6.0));
        assert_eq!(compensated_sum([1.0, f64::NAN]), None);
    }
}
