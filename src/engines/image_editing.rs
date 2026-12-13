//! Image editing domain-engine foundation.
//!
//! This engine owns the future executable operations in its domain. The
//! foundation layer is established before any individual tool is assigned.
use super::{EngineDescriptor, EngineMaturity};

pub struct ImageEditingEngine;

impl super::DomainEngine for ImageEditingEngine {
    fn descriptor(&self) -> &'static EngineDescriptor {
        &DEFINITION
    }
}

pub const DEFINITION: EngineDescriptor = EngineDescriptor {
    id: "image_editing",
    name: "Image editing",
    roadmap_category: "image_editing",
    operation_capacity: 18,
    maturity: EngineMaturity::FoundationPartial,
    foundation_modules: &[
        "image_pipeline",
        "image_math",
        "image_2d",
    ],
};
