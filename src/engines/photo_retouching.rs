//! Photo retouching domain-engine foundation.
//!
//! This engine owns the future executable operations in its domain. The
//! foundation layer is established before any individual tool is assigned.
use super::{EngineDescriptor, EngineMaturity};

pub struct PhotoRetouchingEngine;

impl super::DomainEngine for PhotoRetouchingEngine {
    fn descriptor(&self) -> &'static EngineDescriptor {
        &DEFINITION
    }
}

pub const DEFINITION: EngineDescriptor = EngineDescriptor {
    id: "photo_retouching",
    name: "Photo retouching",
    roadmap_category: "photo_retouching",
    operation_capacity: 10,
    maturity: EngineMaturity::FoundationPartial,
    foundation_modules: &[
        "image_pipeline",
        "image_2d",
        "colour_science",
    ],
};
