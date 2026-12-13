//! Canvas and navigation domain-engine foundation.
//!
//! This engine owns the future executable operations in its domain. The
//! foundation layer is established before any individual tool is assigned.
use super::{EngineDescriptor, EngineMaturity};

pub struct CanvasNavigationEngine;

impl super::DomainEngine for CanvasNavigationEngine {
    fn descriptor(&self) -> &'static EngineDescriptor {
        &DEFINITION
    }
}

pub const DEFINITION: EngineDescriptor = EngineDescriptor {
    id: "canvas_navigation",
    name: "Canvas and navigation",
    roadmap_category: "canvas_navigation",
    operation_capacity: 10,
    maturity: EngineMaturity::FoundationPartial,
    foundation_modules: &[
        "interaction::CanvasView",
        "interaction::CanvasInteraction",
        "snapping",
    ],
};
