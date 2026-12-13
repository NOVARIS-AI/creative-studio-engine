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
    foundation_modules: &["resource_store", "runtime", "tool_execution"],
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiGenerationRequest {
    pub task: String,
    pub prompt: String,
    pub max_output_tokens: u32,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiGenerationResult {
    pub provider_id: String,
    pub content: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiRequestError {
    EmptyTask,
    EmptyPrompt,
    PromptTooLarge,
    InvalidOutputLimit,
    InvalidProviderResult,
}

impl AiCreationAssistanceEngine {
    /// Validate a provider-neutral request before handing it to an external model adapter.
    pub fn validate_request(&self, request: &AiGenerationRequest) -> Result<(), AiRequestError> {
        if request.task.trim().is_empty() {
            return Err(AiRequestError::EmptyTask);
        }
        if request.prompt.trim().is_empty() {
            return Err(AiRequestError::EmptyPrompt);
        }
        if request.prompt.len() > 32_768 || request.task.len() > 128 {
            return Err(AiRequestError::PromptTooLarge);
        }
        if !(1..=8_192).contains(&request.max_output_tokens) {
            return Err(AiRequestError::InvalidOutputLimit);
        }
        Ok(())
    }
    pub fn validate_result(&self, result: &AiGenerationResult) -> Result<(), AiRequestError> {
        if result.provider_id.trim().is_empty()
            || result.content.trim().is_empty()
            || result.content.len() > 2_000_000
        {
            return Err(AiRequestError::InvalidProviderResult);
        }
        Ok(())
    }
}

#[cfg(test)]
mod engine_tests {
    use super::*;
    #[test]
    fn ai_engine_validates_provider_boundary_without_faking_generation() {
        let request = AiGenerationRequest {
            task: "design_copy".into(),
            prompt: "Write a short heading".into(),
            max_output_tokens: 128,
        };
        assert!(AiCreationAssistanceEngine
            .validate_request(&request)
            .is_ok());
        let bad = AiGenerationRequest {
            prompt: " ".into(),
            ..request
        };
        assert_eq!(
            AiCreationAssistanceEngine.validate_request(&bad),
            Err(AiRequestError::EmptyPrompt)
        );
    }
}
