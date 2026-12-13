//! Domain-engine foundation layer.
//!
//! Engines are created before individual tools are assigned to them. This
//! catalogue deliberately contains no tool bindings; the next phase will add
//! stable operation contracts to the appropriate domain engine.
pub mod accessibility_quality;
pub mod ai_creation_assistance;
pub mod automation_workflows;
pub mod branding_content;
pub mod canvas_navigation;
pub mod collaboration_version_control;
pub mod colour_painting;
pub mod documents_publishing;
pub mod drawing_vector_paths;
pub mod effects_compositing;
pub mod illustration_brushes;
pub mod image_editing;
pub mod integration_interoperability;
pub mod layers_components;
pub mod layout_design_systems;
pub mod photo_retouching;
pub mod selection_transformation;
pub mod shapes_vector_geometry;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EngineMaturity {
    /// Existing reusable primitives cover a meaningful part of this domain.
    FoundationAvailable,
    /// Some primitives exist, but substantial domain implementation remains.
    FoundationPartial,
    /// A real external model/service/backend must be connected before execution.
    ExternalBackendRequired,
    #[test]
    fn operation_preparation_checks_engine_ownership_and_status() {
        let granted = [EngineCapability::ReadDocument];
        let context = EngineContext {
            document_revision: 1,
            input_bytes: 4,
            max_input_bytes: 64,
            required_capability: EngineCapability::ReadDocument,
            granted_capabilities: &granted,
        };
        assert_eq!(
            EngineCatalog::prepare_tool("canvas_navigation", "canvas_navigation.pan_view", context),
            Err(EngineError::ToolNotImplemented)
        );
        assert_eq!(
            EngineCatalog::prepare_tool("selection_transformation", "canvas_navigation.pan_view", context),
            Err(EngineError::WrongEngine)
        );
        assert_eq!(
            EngineCatalog::prepare_tool("canvas_navigation", "missing.tool", context),
            Err(EngineError::UnknownTool)
        );
    }

}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EngineDescriptor {
    pub id: &'static str,
    pub name: &'static str,
    pub roadmap_category: &'static str,
    pub operation_capacity: usize,
    pub maturity: EngineMaturity,
    pub foundation_modules: &'static [&'static str],
}

pub trait DomainEngine {
    fn descriptor(&self) -> &'static EngineDescriptor;

    /// Validate and prepare an operation owned by this engine. Preparation is
    /// separate from execution: planned contracts cannot run.
    fn prepare_tool(
        &self,
        tool_id: &str,
        context: EngineContext<'_>,
    ) -> Result<PreparedEngineCall, EngineError> {
        EngineCatalog::prepare_tool(self.descriptor().id, tool_id, context)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineCapability {
    ReadDocument,
    WriteDocument,
    Render,
    ReadResources,
    WriteResources,
    UseGpu,
    UseExternalProvider,
    Collaborate,
    ScheduleAutomation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EngineContext<'a> {
    pub document_revision: u64,
    pub input_bytes: usize,
    pub max_input_bytes: usize,
    pub required_capability: EngineCapability,
    pub granted_capabilities: &'a [EngineCapability],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineError {
    UnknownEngine,
    MissingCapability,
    InputBudgetExceeded,
    UnknownTool,
    WrongEngine,
    ToolNotImplemented,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PreparedEngineCall {
    pub engine_id: &'static str,
    pub document_revision: u64,
    pub input_bytes: usize,
    pub tool_id: Option<&'static str>,
}

/// Immutable engine catalogue. Tools are intentionally not assigned here yet.
pub struct EngineCatalog;

impl EngineCatalog {
    pub const fn all() -> &'static [EngineDescriptor] {
        &[
            canvas_navigation::DEFINITION,
            selection_transformation::DEFINITION,
            shapes_vector_geometry::DEFINITION,
            drawing_vector_paths::DEFINITION,
            colour_painting::DEFINITION,
            image_editing::DEFINITION,
            effects_compositing::DEFINITION,
            layout_design_systems::DEFINITION,
            layers_components::DEFINITION,
            documents_publishing::DEFINITION,
            illustration_brushes::DEFINITION,
            photo_retouching::DEFINITION,
            ai_creation_assistance::DEFINITION,
            branding_content::DEFINITION,
            collaboration_version_control::DEFINITION,
            automation_workflows::DEFINITION,
            accessibility_quality::DEFINITION,
            integration_interoperability::DEFINITION,
        ]
    }

    pub fn find(id: &str) -> Option<&'static EngineDescriptor> {
        Self::all().iter().find(|engine| engine.id == id)
    }

    pub fn total_operation_capacity() -> usize {
        Self::all()
            .iter()
            .map(|engine| engine.operation_capacity)
            .sum()
    }

    /// Prepare a canonical operation contract for exactly one owning engine.
    /// Ownership, status, capability and input budget are checked before execution.
    pub fn prepare_tool(
        engine_id: &str,
        tool_id: &str,
        context: EngineContext<'_>,
    ) -> Result<PreparedEngineCall, EngineError> {
        let engine = Self::find(engine_id).ok_or(EngineError::UnknownEngine)?;
        let contract = crate::tool_contracts::find_contract(tool_id)
            .ok_or(EngineError::UnknownTool)?;
        if contract.engine_id != engine.id {
            return Err(EngineError::WrongEngine);
        }
        if contract.status != crate::tool_contracts::ContractStatus::Implemented {
            return Err(EngineError::ToolNotImplemented);
        }
        if contract.required_capability != context.required_capability {
            return Err(EngineError::MissingCapability);
        }
        let mut prepared = Self::prepare(engine_id, context)?;
        prepared.tool_id = Some(contract.id);
        Ok(prepared)
    }

    /// Return the canonical contracts owned by a domain engine.
    pub fn contracts(engine_id: &str) -> impl Iterator<Item = &'static crate::tool_contracts::ToolContract> + '_ {
        crate::tool_contracts::contracts_for_engine(engine_id)
    }

    pub fn prepare(
        engine_id: &str,
        context: EngineContext,
    ) -> Result<PreparedEngineCall, EngineError> {
        let engine = Self::find(engine_id).ok_or(EngineError::UnknownEngine)?;
        if context.input_bytes > context.max_input_bytes {
            return Err(EngineError::InputBudgetExceeded);
        }
        if !context
            .granted_capabilities
            .contains(&context.required_capability)
        {
            return Err(EngineError::MissingCapability);
        }
        Ok(PreparedEngineCall {
            engine_id: engine.id,
            document_revision: context.document_revision,
            input_bytes: context.input_bytes,
            tool_id: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn all_eighteen_domain_engines_exist_with_unique_ids() {
        let engines = EngineCatalog::all();
        assert_eq!(engines.len(), 18);
        let ids: BTreeSet<_> = engines.iter().map(|engine| engine.id).collect();
        assert_eq!(ids.len(), 18);
        assert!(engines
            .iter()
            .all(|engine| !engine.foundation_modules.is_empty()));
    }

    #[test]
    fn engine_capacity_matches_the_208_operation_roadmap() {
        assert_eq!(EngineCatalog::total_operation_capacity(), 208);
        assert_eq!(
            EngineCatalog::total_operation_capacity(),
            crate::tool_roadmap::roadmap_tool_count()
        );
    }

    #[test]
    fn prepare_enforces_capability_and_input_budget() {
        let granted = [EngineCapability::ReadDocument];
        let context = EngineContext {
            document_revision: 7,
            input_bytes: 64,
            max_input_bytes: 128,
            required_capability: EngineCapability::ReadDocument,
            granted_capabilities: &granted,
        };
        let prepared = EngineCatalog::prepare("canvas_navigation", context).unwrap();
        assert_eq!(prepared.document_revision, 7);
        assert_eq!(prepared.engine_id, "canvas_navigation");
        assert_eq!(prepared.tool_id, None);

        let denied = EngineContext {
            required_capability: EngineCapability::WriteDocument,
            ..context
        };
        assert_eq!(
            EngineCatalog::prepare("canvas_navigation", denied),
            Err(EngineError::MissingCapability)
        );

        let oversized = EngineContext {
            input_bytes: 129,
            ..context
        };
        assert_eq!(
            EngineCatalog::prepare("canvas_navigation", oversized),
            Err(EngineError::InputBudgetExceeded)
        );
        assert_eq!(
            EngineCatalog::prepare("missing_engine", context),
            Err(EngineError::UnknownEngine)
        );
    }
}
