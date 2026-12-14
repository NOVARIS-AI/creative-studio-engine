//! Integration and interoperability domain-engine foundation.
//!
//! This engine owns the future executable operations in its domain. The
//! foundation layer is established before any individual tool is assigned.
use super::{EngineDescriptor, EngineMaturity};

pub struct IntegrationInteroperabilityEngine;

impl super::DomainEngine for IntegrationInteroperabilityEngine {
    fn descriptor(&self) -> &'static EngineDescriptor {
        &DEFINITION
    }
}

pub const DEFINITION: EngineDescriptor = EngineDescriptor {
    id: "integration_interoperability",
    name: "Integration and interoperability",
    roadmap_category: "integration_interoperability",
    operation_capacity: 12,
    maturity: EngineMaturity::FoundationPartial,
    foundation_modules: &["resource_store", "runtime", "svg_export"],
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginManifest {
    pub id: String,
    pub version: String,
    pub operations: Vec<String>,
    pub requested_permissions: Vec<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ManifestError {
    EmptyId,
    InvalidVersion,
    NoOperations,
    InvalidOperation,
    TooManyOperations,
    InvalidPermission,
}

impl IntegrationInteroperabilityEngine {
    /// Validate metadata only; this does not load or execute third-party code.
    pub fn validate_manifest(&self, manifest: &PluginManifest) -> Result<(), ManifestError> {
        if manifest.id.trim().is_empty() || manifest.id.len() > 128 {
            return Err(ManifestError::EmptyId);
        }
        if manifest.version.trim().is_empty() || manifest.version.len() > 64 {
            return Err(ManifestError::InvalidVersion);
        }
        if manifest.operations.is_empty() {
            return Err(ManifestError::NoOperations);
        }
        if manifest.operations.len() > 256 {
            return Err(ManifestError::TooManyOperations);
        }
        if manifest
            .operations
            .iter()
            .any(|op| op.trim().is_empty() || op.len() > 128)
        {
            return Err(ManifestError::InvalidOperation);
        }
        if manifest
            .requested_permissions
            .iter()
            .any(|p| p.trim().is_empty() || p.len() > 64)
        {
            return Err(ManifestError::InvalidPermission);
        }
        Ok(())
    }
}

#[cfg(test)]
mod engine_tests {
    use super::*;
    #[test]
    fn integration_engine_validates_plugin_manifests_without_executing_plugins() {
        let manifest = PluginManifest {
            id: "example.plugin".into(),
            version: "1.0.0".into(),
            operations: vec!["export.svg".into()],
            requested_permissions: vec!["read_document".into()],
        };
        assert!(IntegrationInteroperabilityEngine
            .validate_manifest(&manifest)
            .is_ok());
        let bad = PluginManifest {
            operations: vec![],
            ..manifest
        };
        assert_eq!(
            IntegrationInteroperabilityEngine.validate_manifest(&bad),
            Err(ManifestError::NoOperations)
        );
    }
}
