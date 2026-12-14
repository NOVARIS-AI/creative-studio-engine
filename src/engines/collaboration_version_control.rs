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
    foundation_modules: &["document_history", "resource_store"],
};

impl CollaborationVersionControlEngine {
    pub fn compare_versions(
        &self,
        history: &crate::document_history::DocumentHistory,
        base: crate::document_history::VersionId,
        head: crate::document_history::VersionId,
    ) -> Result<crate::document_history::DocumentDiff, crate::document_history::HistoryError> {
        history.diff(base, head)
    }
    pub fn restore_version(
        &self,
        history: &crate::document_history::DocumentHistory,
        version: crate::document_history::VersionId,
    ) -> Result<crate::editor::Document, crate::document_history::HistoryError> {
        history.restore(version)
    }
}

#[cfg(test)]
mod engine_tests {
    use super::*;
    #[test]
    fn collaboration_engine_compares_and_restores_snapshots() {
        let mut history = crate::document_history::DocumentHistory::new();
        let document = crate::editor::Document::new(80, 60).unwrap();
        let version = history.record(&document).unwrap();
        assert!(CollaborationVersionControlEngine
            .restore_version(&history, version)
            .is_ok());
        assert_eq!(
            CollaborationVersionControlEngine
                .compare_versions(&history, version, version)
                .unwrap()
                .added
                .len(),
            0
        );
    }
}
