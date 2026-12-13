//! AI creation and assistance domain-engine foundation.
//!
//! This engine owns the future executable operations in its domain. The
//! foundation layer is established before any individual tool is assigned.
use super::{EngineDescriptor, EngineMaturity};

pub struct AiCreationAssistanceEngine;

impl super::DomainEngine for AiCreationAssistanceEngine {
    fn descriptor(&self) -> &'static EngineDescriptor {
        &DEFINITION
    }
}

pub const DEFINITION: EngineDescriptor = EngineDescriptor {
    id: "ai_creation_assistance",
    name: "AI creation and assistance",
    roadmap_category: "ai_creation_assistance",
    operation_capacity: 12,
    maturity: EngineMaturity::ExternalBackendRequired,
    foundation_modules: &[
        "resource_store",
        "runtime",
        "tool_execution",
    ],
};
