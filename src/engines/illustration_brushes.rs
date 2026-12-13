//! Illustration and brushes domain-engine foundation.
//!
//! This engine owns the future executable operations in its domain. The
//! foundation layer is established before any individual tool is assigned.
use super::{EngineDescriptor, EngineMaturity};

pub struct IllustrationBrushesEngine;

impl super::DomainEngine for IllustrationBrushesEngine {
    fn descriptor(&self) -> &'static EngineDescriptor {
        &DEFINITION
    }
}

pub const DEFINITION: EngineDescriptor = EngineDescriptor {
    id: "illustration_brushes",
    name: "Illustration and brushes",
    roadmap_category: "illustration_brushes",
    operation_capacity: 10,
    maturity: EngineMaturity::FoundationPartial,
    foundation_modules: &[
        "vector_path",
        "adaptive_stroke",
        "render_advanced",
    ],
};
