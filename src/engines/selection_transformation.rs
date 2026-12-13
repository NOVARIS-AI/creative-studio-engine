//! Selection and transformation domain-engine foundation.
//!
//! This engine owns the future executable operations in its domain. The
//! foundation layer is established before any individual tool is assigned.
use super::{EngineDescriptor, EngineMaturity};

pub struct SelectionTransformationEngine;

impl super::DomainEngine for SelectionTransformationEngine {
    fn descriptor(&self) -> &'static EngineDescriptor {
        &DEFINITION
    }
}

pub const DEFINITION: EngineDescriptor = EngineDescriptor {
    id: "selection_transformation",
    name: "Selection and transformation",
    roadmap_category: "selection_transformation",
    operation_capacity: 12,
    maturity: EngineMaturity::FoundationPartial,
    foundation_modules: &[
        "editor::EditorState",
        "editor::EditCommand",
        "math::Mat3",
    ],
};
