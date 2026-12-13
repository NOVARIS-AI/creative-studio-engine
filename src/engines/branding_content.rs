//! Branding and content operations domain-engine foundation.
//!
//! This engine owns the future executable operations in its domain. The
//! foundation layer is established before any individual tool is assigned.
use super::{EngineDescriptor, EngineMaturity};

pub struct BrandingContentEngine;

impl super::DomainEngine for BrandingContentEngine {
    fn descriptor(&self) -> &'static EngineDescriptor {
        &DEFINITION
    }
}

pub const DEFINITION: EngineDescriptor = EngineDescriptor {
    id: "branding_content",
    name: "Branding and content operations",
    roadmap_category: "branding_content",
    operation_capacity: 8,
    maturity: EngineMaturity::FoundationPartial,
    foundation_modules: &[
        "colour_science",
        "typography_math",
        "text_layout",
        "svg_export",
    ],
};
