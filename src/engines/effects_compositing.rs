//! Effects and compositing domain-engine foundation.
//!
//! This engine owns the future executable operations in its domain. The
//! foundation layer is established before any individual tool is assigned.
use super::{EngineDescriptor, EngineMaturity};

pub struct EffectsCompositingEngine;

impl super::DomainEngine for EffectsCompositingEngine {
    fn descriptor(&self) -> &'static EngineDescriptor {
        &DEFINITION
    }
}

pub const DEFINITION: EngineDescriptor = EngineDescriptor {
    id: "effects_compositing",
    name: "Effects and compositing",
    roadmap_category: "effects_compositing",
    operation_capacity: 14,
    maturity: EngineMaturity::FoundationPartial,
    foundation_modules: &[
        "render",
        "render_advanced",
        "gpu_compute",
        "gpu_blend",
        "gpu_shadow",
    ],
};
