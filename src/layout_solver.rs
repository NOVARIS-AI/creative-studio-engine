//! Weighted projection solver for small linear layout constraint systems.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Relation {
    Equal,
    LessOrEqual,
    GreaterOrEqual,
}
#[derive(Debug, Clone, PartialEq)]
pub struct LinearConstraint {
    pub coefficients: Vec<f64>,
    pub relation: Relation,
    pub value: f64,
    pub relaxation: f64,
}
#[derive(Debug, Clone, PartialEq)]
pub struct SolveReport {
    pub values: Vec<f64>,
    pub iterations: usize,
    pub max_violation: f64,
    pub converged: bool,
}
pub fn solve_constraints(
    initial: &[f64],
    cs: &[LinearConstraint],
    max_iterations: usize,
    tolerance: f64,
) -> Option<SolveReport> {
    if initial.is_empty()
        || max_iterations == 0
        || !tolerance.is_finite()
        || tolerance <= 0.
        || initial.iter().any(|v| !v.is_finite())
    {
        return None;
    }
    if cs.iter().any(|c| {
        c.coefficients.len() != initial.len()
            || c.coefficients.iter().any(|v| !v.is_finite())
            || !c.value.is_finite()
            || !c.relaxation.is_finite()
            || !(0.0..=1.0).contains(&c.relaxation)
            || c.coefficients.iter().all(|v| v.abs() <= f64::EPSILON)
    }) {
        return None;
    }
    let mut x = initial.to_vec();
    let mut error = f64::INFINITY;
    let mut used = 0;
    for it in 0..max_iterations {
        for c in cs {
            let lhs: f64 = c.coefficients.iter().zip(&x).map(|(a, b)| a * b).sum();
            let e = match c.relation {
                Relation::Equal => c.value - lhs,
                Relation::LessOrEqual if lhs > c.value => c.value - lhs,
                Relation::GreaterOrEqual if lhs < c.value => c.value - lhs,
                _ => 0.,
            };
            let n: f64 = c.coefficients.iter().map(|v| v * v).sum();
            let scale = e * c.relaxation / n;
            for (v, a) in x.iter_mut().zip(&c.coefficients) {
                *v += scale * a
            }
        }
        error = cs
            .iter()
            .map(|c| {
                let lhs: f64 = c.coefficients.iter().zip(&x).map(|(a, b)| a * b).sum();
                match c.relation {
                    Relation::Equal => (lhs - c.value).abs(),
                    Relation::LessOrEqual => (lhs - c.value).max(0.),
                    Relation::GreaterOrEqual => (c.value - lhs).max(0.),
                }
            })
            .fold(0., f64::max);
        used = it + 1;
        if !error.is_finite() || x.iter().any(|v| !v.is_finite()) {
            return None;
        }
        if error <= tolerance {
            break;
        }
    }
    Some(SolveReport {
        values: x,
        iterations: used,
        max_violation: error,
        converged: error <= tolerance,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn solves_simple_constraints() {
        let c = [
            LinearConstraint {
                coefficients: vec![1., 0.],
                relation: Relation::Equal,
                value: 10.,
                relaxation: 1.,
            },
            LinearConstraint {
                coefficients: vec![0., 1.],
                relation: Relation::GreaterOrEqual,
                value: 4.,
                relaxation: 1.,
            },
        ];
        let r = solve_constraints(&[0., 0.], &c, 10, 1e-8).unwrap();
        assert!(r.converged);
        assert!((r.values[0] - 10.).abs() < 1e-8 && r.values[1] >= 4.);
    }
    #[test]
    fn rejects_bad_dimensions() {
        let c = LinearConstraint {
            coefficients: vec![1.],
            relation: Relation::Equal,
            value: 0.,
            relaxation: 1.,
        };
        assert!(solve_constraints(&[0., 0.], &[c], 10, 1e-6).is_none());
    }
}
