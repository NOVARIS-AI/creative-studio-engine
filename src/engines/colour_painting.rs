//! Colour and painting operations domain-engine foundation.
//!
//! This engine owns the future executable operations in its domain. The
//! foundation layer is established before any individual tool is assigned.
use super::{EngineDescriptor, EngineMaturity};

pub struct ColourPaintingEngine;

impl super::DomainEngine for ColourPaintingEngine {
    fn descriptor(&self) -> &'static EngineDescriptor {
        &DEFINITION
    }
}

pub const DEFINITION: EngineDescriptor = EngineDescriptor {
    id: "colour_painting",
    name: "Colour and painting operations",
    roadmap_category: "colour_painting",
    operation_capacity: 12,
    maturity: EngineMaturity::FoundationPartial,
    foundation_modules: &[
        "colour",
        "colour_science",
        "colour_difference",
    ],
};
