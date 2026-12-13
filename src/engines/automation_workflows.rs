//! Automation and workflows domain-engine foundation.
//!
//! This engine owns the future executable operations in its domain. The
//! foundation layer is established before any individual tool is assigned.
use super::{EngineDescriptor, EngineMaturity};

pub struct AutomationWorkflowsEngine;

impl super::DomainEngine for AutomationWorkflowsEngine {
    fn descriptor(&self) -> &'static EngineDescriptor {
        &DEFINITION
    }
}

pub const DEFINITION: EngineDescriptor = EngineDescriptor {
    id: "automation_workflows",
    name: "Automation and workflows",
    roadmap_category: "automation_workflows",
    operation_capacity: 8,
    maturity: EngineMaturity::ExternalBackendRequired,
    foundation_modules: &[
        "runtime",
        "tool_execution",
        "document_history",
    ],
};
