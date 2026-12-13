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
    foundation_modules: &[
        "layout_solver",
        "optimisation",
        "snapping",
    ],
};
