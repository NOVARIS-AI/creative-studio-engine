//! Shapes and vector geometry domain-engine foundation.
//!
//! This engine owns the future executable operations in its domain. The
//! foundation layer is established before any individual tool is assigned.
use super::{EngineDescriptor, EngineMaturity};

pub struct ShapesVectorGeometryEngine;

impl super::DomainEngine for ShapesVectorGeometryEngine {
    fn descriptor(&self) -> &'static EngineDescriptor {
        &DEFINITION
    }
}

pub const DEFINITION: EngineDescriptor = EngineDescriptor {
    id: "shapes_vector_geometry",
    name: "Shapes and vector geometry",
    roadmap_category: "shapes_vector_geometry",
    operation_capacity: 16,
    maturity: EngineMaturity::FoundationPartial,
    foundation_modules: &[
        "geometry",
        "advanced_geometry",
        "geometry_robust",
        "polygon",
    ],
};
