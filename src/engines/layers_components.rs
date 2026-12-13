//! Layers and components domain-engine foundation.
//!
//! This engine owns the future executable operations in its domain. The
//! foundation layer is established before any individual tool is assigned.
use super::{EngineDescriptor, EngineMaturity};

pub struct LayersComponentsEngine;

impl super::DomainEngine for LayersComponentsEngine {
    fn descriptor(&self) -> &'static EngineDescriptor {
        &DEFINITION
    }
}

pub const DEFINITION: EngineDescriptor = EngineDescriptor {
    id: "layers_components",
    name: "Layers and components",
    roadmap_category: "layers_components",
    operation_capacity: 12,
    maturity: EngineMaturity::FoundationAvailable,
    foundation_modules: &[
        "document_tree",
        "resource_store",
    ],
};
