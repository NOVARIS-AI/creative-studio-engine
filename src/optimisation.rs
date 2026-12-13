//! Constraint and numerical optimisation primitives for smart layout.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Interval {
    pub min: f64,
    pub max: f64,
}
impl Interval {
    pub fn new(min: f64, max: f64) -> Option<Self> {
        (min.is_finite() && max.is_finite() && min <= max).then_some(Self { min, max })
    }
    pub fn project(self, x: f64) -> f64 {
        x.clamp(self.min, self.max)
    }
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayoutItem {
    pub position: f64,
    pub size: f64,
}
/// Evenly distribute items between fixed outer edges, preserving their order and sizes.
pub fn distribute_evenly(items: &[LayoutItem], start: f64, end: f64) -> Option<Vec<f64>> {
    if items.is_empty()
        || !start.is_finite()
        || !end.is_finite()
        || items
            .iter()
            .any(|i| !i.position.is_finite() || !i.size.is_finite() || i.size < 0.0)
    {
        return None;
    }
    let total: f64 = items.iter().map(|i| i.size).sum();
    let gap = (end - start - total) / (items.len() + 1) as f64;
    let mut x = start + gap;
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        out.push(x);
        x += item.size + gap;
    }
    Some(out)
}
/// Projected gradient descent for a differentiable scalar objective with box constraints.
pub fn projected_gradient<F, G>(
    mut x: Vec<f64>,
    objective: F,
    gradient: G,
    lower: &[f64],
    upper: &[f64],
    learning_rate: f64,
    iterations: usize,
) -> Option<Vec<f64>>
where
    F: Fn(&[f64]) -> f64,
    G: Fn(&[f64]) -> Vec<f64>,
{
    if x.is_empty()
        || x.len() != lower.len()
        || x.len() != upper.len()
        || !learning_rate.is_finite()
        || learning_rate <= 0.0
        || lower
            .iter()
            .zip(upper)
            .any(|(a, b)| !a.is_finite() || !b.is_finite() || a > b)
    {
        return None;
    }
    for v in &mut x {
        if !v.is_finite() {
            return None;
        }
    }
    for _ in 0..iterations {
        let g = gradient(&x);
        if g.len() != x.len() || g.iter().any(|v| !v.is_finite()) {
            return None;
        }
        for i in 0..x.len() {
            x[i] = (x[i] - learning_rate * g[i]).clamp(lower[i], upper[i]);
        }
        if !objective(&x).is_finite() {
            return None;
        }
    }
    Some(x)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn even_spacing() {
        let a = [
            LayoutItem {
                position: 0.,
                size: 10.,
            },
            LayoutItem {
                position: 30.,
                size: 10.,
            },
        ];
        let positions = distribute_evenly(&a, 0., 40.).unwrap();
        assert!((positions[0] - 20. / 3.).abs() < 1e-12);
        assert!((positions[1] - 70. / 3.).abs() < 1e-12);
    }
    #[test]
    fn constrained_minimum() {
        let r = projected_gradient(
            vec![8., -3.],
            |x| x.iter().map(|v| v * v).sum(),
            |x| x.iter().map(|v| 2. * v).collect(),
            &[-2., -2.],
            &[2., 2.],
            0.1,
            100,
        )
        .unwrap();
        assert!(r.iter().all(|v| v.abs() < 1e-6));
    }
}
