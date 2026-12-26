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
    foundation_modules: &["document_history", "svg_export", "runtime"],
};

impl DocumentsPublishingEngine {
    pub fn validate_document(&self, document: &crate::editor::Document) -> bool {
        document.validate()
    }
    pub fn export_svg(
        &self,
        document: &crate::editor::Document,
        styles: &std::collections::HashMap<crate::editor::ObjectId, crate::colour::Rgba>,
    ) -> Option<String> {
        crate::svg_export::export_svg(document, styles)
    }
}

#[cfg(test)]
mod engine_tests {
    use super::*;
    #[test]
    fn publishing_engine_validates_before_export() {
        let document = crate::editor::Document::new(320, 240).unwrap();
        assert!(DocumentsPublishingEngine.validate_document(&document));
        let svg = DocumentsPublishingEngine
            .export_svg(&document, &std::collections::HashMap::new())
            .unwrap();
        assert!(svg.contains("viewBox=\"0 0 320 240\""));
    }
}
