//! Integration and interoperability domain-engine foundation.
//! Owns file, protocol and application-bridge operations after tool assignment.
use super::{EngineDescriptor, EngineMaturity};
pub struct IntegrationInteroperabilityEngine;
impl super::DomainEngine for IntegrationInteroperabilityEngine {
    fn descriptor(&self) -> &'static EngineDescriptor { &DEFINITION }
}
pub const DEFINITION: EngineDescriptor = EngineDescriptor {
    id: "integration_interoperability",
    name: "Integration and interoperability",
    roadmap_category: "integration_interoperability",
    operation_capacity: 12,
    maturity: EngineMaturity::FoundationPartial,
    foundation_modules: &["resource_store", "runtime", "svg_export"],
};
