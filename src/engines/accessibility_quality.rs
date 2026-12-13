//! Accessibility and quality control domain-engine foundation.
//!
//! This engine owns the future executable operations in its domain. The
//! foundation layer is established before any individual tool is assigned.
use super::{EngineDescriptor, EngineMaturity};

pub struct AccessibilityQualityEngine;

impl super::DomainEngine for AccessibilityQualityEngine {
    fn descriptor(&self) -> &'static EngineDescriptor {
        &DEFINITION
    }
}

pub const DEFINITION: EngineDescriptor = EngineDescriptor {
    id: "accessibility_quality",
    name: "Accessibility and quality control",
    roadmap_category: "accessibility_quality",
    operation_capacity: 8,
    maturity: EngineMaturity::FoundationPartial,
    foundation_modules: &[
        "geometry_robust",
        "colour_difference",
        "document_history",
    ],
};
