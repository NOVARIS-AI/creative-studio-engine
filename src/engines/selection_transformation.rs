//! Selection and transformation domain-engine foundation.
//!
//! This engine owns the future executable operations in its domain. The
//! foundation layer is established before any individual tool is assigned.
use super::{EngineDescriptor, EngineMaturity};

pub struct SelectionTransformationEngine;

impl super::DomainEngine for SelectionTransformationEngine {
    fn descriptor(&self) -> &'static EngineDescriptor {
        &DEFINITION
    }
}

pub const DEFINITION: EngineDescriptor = EngineDescriptor {
    id: "selection_transformation",
    name: "Selection and transformation",
    roadmap_category: "selection_transformation",
    operation_capacity: 12,
    maturity: EngineMaturity::FoundationPartial,
    foundation_modules: &["editor::EditorState", "editor::EditCommand", "math::Mat3"],
};

impl SelectionTransformationEngine {
    pub fn select_existing(
        &self,
        editor: &mut crate::editor::EditorState,
        ids: &[crate::editor::ObjectId],
    ) -> Vec<crate::editor::ObjectId> {
        let valid: Vec<_> = ids
            .iter()
            .copied()
            .filter(|id| editor.document.get(*id).is_some())
            .collect();
        editor.select(valid);
        editor.selection.clone()
    }

    pub fn selection_bounds(
        &self,
        editor: &crate::editor::EditorState,
    ) -> Option<crate::geometry::Rect> {
        editor.document.selection_bounds(&editor.selection)
    }

    pub fn transform_selection(
        &self,
        editor: &mut crate::editor::EditorState,
        transform: crate::math::Mat3,
    ) -> Result<(), crate::editor::EditError> {
        if !transform.is_finite() {
            return Err(crate::editor::EditError::InvalidTransform);
        }
        editor.transform_selection(transform)
    }
}

#[cfg(test)]
mod engine_tests {
    use super::*;
    use crate::{
        editor::{Document, Geometry, GraphicObject, ObjectId},
        geometry::Rect,
        math::{Mat3, Vec2},
    };
    #[test]
    fn selection_filters_missing_ids_and_transforms_atomically() {
        let mut document = Document::new(100, 100).unwrap();
        let object = GraphicObject::new(
            ObjectId(1),
            "box",
            Geometry::Rectangle(Rect::from_origin_size(Vec2::ZERO, Vec2::new(10.0, 10.0)).unwrap()),
        )
        .unwrap();
        document.objects.push(object);
        let mut editor = crate::editor::EditorState::new(document);
        let engine = SelectionTransformationEngine;
        assert_eq!(
            engine.select_existing(&mut editor, &[ObjectId(1), ObjectId(99)]),
            vec![ObjectId(1)]
        );
        engine
            .transform_selection(&mut editor, Mat3::translation(5.0, 3.0))
            .unwrap();
        assert_eq!(
            editor
                .document
                .get(ObjectId(1))
                .unwrap()
                .world_bounds()
                .unwrap()
                .min,
            Vec2::new(5.0, 3.0)
        );
    }
}
