//! Collaboration and version control domain-engine foundation.
//!
//! This engine owns the future executable operations in its domain. The
//! foundation layer is established before any individual tool is assigned.
use super::{EngineDescriptor, EngineMaturity};

pub struct CollaborationVersionControlEngine;

impl super::DomainEngine for CollaborationVersionControlEngine {
    fn descriptor(&self) -> &'static EngineDescriptor {
        &DEFINITION
    }
}

pub const DEFINITION: EngineDescriptor = EngineDescriptor {
    id: "collaboration_version_control",
    name: "Collaboration and version control",
    roadmap_category: "collaboration_version_control",
    operation_capacity: 8,
    maturity: EngineMaturity::ExternalBackendRequired,
    foundation_modules: &[
        "document_history",
        "resource_store",
    ],
};
