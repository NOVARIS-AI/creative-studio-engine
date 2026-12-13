//! Drawing and vector paths domain-engine foundation.
//!
//! This engine owns the future executable operations in its domain. The
//! foundation layer is established before any individual tool is assigned.
use super::{EngineDescriptor, EngineMaturity};

pub struct DrawingVectorPathsEngine;

impl super::DomainEngine for DrawingVectorPathsEngine {
    fn descriptor(&self) -> &'static EngineDescriptor {
        &DEFINITION
    }
}

pub const DEFINITION: EngineDescriptor = EngineDescriptor {
    id: "drawing_vector_paths",
    name: "Drawing and vector paths",
    roadmap_category: "drawing_vector_paths",
    operation_capacity: 12,
    maturity: EngineMaturity::FoundationAvailable,
    foundation_modules: &[
        "vector_path",
        "curves",
        "adaptive_stroke",
    ],
};
