//! Layout and design systems domain-engine foundation.
//!
//! This engine owns the future executable operations in its domain. The
//! foundation layer is established before any individual tool is assigned.
use super::{EngineDescriptor, EngineMaturity};

pub struct LayoutDesignSystemsEngine;

impl super::DomainEngine for LayoutDesignSystemsEngine {
    fn descriptor(&self) -> &'static EngineDescriptor {
        &DEFINITION
    }
}

pub const DEFINITION: EngineDescriptor = EngineDescriptor {
    id: "layout_design_systems",
    name: "Layout and design systems",
    roadmap_category: "layout_design_systems",
    operation_capacity: 14,
    maturity: EngineMaturity::FoundationPartial,
    foundation_modules: &["layout_solver", "optimisation", "snapping"],
};

impl LayoutDesignSystemsEngine {
    pub fn solve(
        &self,
        initial: &[f64],
        constraints: &[crate::layout_solver::LinearConstraint],
        max_iterations: usize,
        tolerance: f64,
    ) -> Option<crate::layout_solver::SolveReport> {
        crate::layout_solver::solve_constraints(initial, constraints, max_iterations, tolerance)
    }
    pub fn distribute(
        &self,
        items: &[crate::optimisation::LayoutItem],
        start: f64,
        end: f64,
    ) -> Option<Vec<f64>> {
        crate::optimisation::distribute_evenly(items, start, end)
    }
}

#[cfg(test)]
mod engine_tests {
    use super::*;
    use crate::layout_solver::{LinearConstraint, Relation};
    #[test]
    fn layout_engine_solves_constraint_systems() {
        let constraints = [LinearConstraint {
            coefficients: vec![1.0],
            relation: Relation::Equal,
            value: 12.0,
            relaxation: 1.0,
        }];
        let result = LayoutDesignSystemsEngine
            .solve(&[0.0], &constraints, 8, 1e-8)
            .unwrap();
        assert!(result.converged);
        assert!((result.values[0] - 12.0).abs() < 1e-8);
    }
}
