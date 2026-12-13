//! Documents and publishing domain-engine foundation.
//!
//! This engine owns the future executable operations in its domain. The
//! foundation layer is established before any individual tool is assigned.
use super::{EngineDescriptor, EngineMaturity};

pub struct DocumentsPublishingEngine;

impl super::DomainEngine for DocumentsPublishingEngine {
    fn descriptor(&self) -> &'static EngineDescriptor {
        &DEFINITION
    }
}

pub const DEFINITION: EngineDescriptor = EngineDescriptor {
    id: "documents_publishing",
    name: "Documents and publishing",
    roadmap_category: "documents_publishing",
    operation_capacity: 12,
    maturity: EngineMaturity::FoundationPartial,
    foundation_modules: &[
        "document_history",
        "svg_export",
        "runtime",
    ],
};
