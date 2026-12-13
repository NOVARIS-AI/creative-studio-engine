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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlipAxis {
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectGeometryKind {
    Rectangle,
    Ellipse,
    Polygon,
}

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

    pub fn select_by_type(
        &self,
        editor: &mut crate::editor::EditorState,
        kind: SelectGeometryKind,
    ) -> Vec<crate::editor::ObjectId> {
        let ids = editor
            .document
            .objects
            .iter()
            .filter_map(|object| {
                let matches = matches!(
                    (&object.geometry, kind),
                    (
                        crate::editor::Geometry::Rectangle(_),
                        SelectGeometryKind::Rectangle
                    ) | (
                        crate::editor::Geometry::Ellipse(_),
                        SelectGeometryKind::Ellipse
                    ) | (
                        crate::editor::Geometry::Polygon(_),
                        SelectGeometryKind::Polygon
                    )
                );
                matches.then_some(object.id)
            })
            .collect::<Vec<_>>();
        editor.select(ids);
        editor.selection.clone()
    }

    pub fn selection_bounds(
        &self,
        editor: &crate::editor::EditorState,
    ) -> Option<crate::geometry::Rect> {
        editor.document.selection_bounds(&editor.selection)
    }

    pub fn add_to_selection(
        &self,
        editor: &mut crate::editor::EditorState,
        ids: &[crate::editor::ObjectId],
    ) -> Vec<crate::editor::ObjectId> {
        let mut selection = editor.selection.clone();
        for id in ids.iter().copied() {
            if editor.document.get(id).is_some() && !selection.contains(&id) {
                selection.push(id);
            }
        }
        editor.select(selection);
        editor.selection.clone()
    }

    pub fn remove_from_selection(
        &self,
        editor: &mut crate::editor::EditorState,
        ids: &[crate::editor::ObjectId],
    ) -> Vec<crate::editor::ObjectId> {
        let selection: Vec<_> = editor
            .selection
            .iter()
            .copied()
            .filter(|id| !ids.contains(id))
            .collect();
        editor.select(selection);
        editor.selection.clone()
    }

    pub fn toggle_selection(
        &self,
        editor: &mut crate::editor::EditorState,
        ids: &[crate::editor::ObjectId],
    ) -> Vec<crate::editor::ObjectId> {
        let mut selection = editor.selection.clone();
        for id in ids.iter().copied() {
            if editor.document.get(id).is_none() {
                continue;
            }
            if let Some(index) = selection.iter().position(|selected| *selected == id) {
                selection.remove(index);
            } else {
                selection.push(id);
            }
        }
        editor.select(selection);
        editor.selection.clone()
    }

    pub fn select_all(
        &self,
        editor: &mut crate::editor::EditorState,
    ) -> Vec<crate::editor::ObjectId> {
        let ids = editor
            .document
            .objects
            .iter()
            .map(|object| object.id)
            .collect::<Vec<_>>();
        editor.select(ids);
        editor.selection.clone()
    }

    pub fn marquee_select(
        &self,
        editor: &mut crate::editor::EditorState,
        marquee: crate::geometry::Rect,
    ) -> Vec<crate::editor::ObjectId> {
        let ids = editor
            .document
            .objects
            .iter()
            .filter_map(|object| {
                object
                    .world_bounds()
                    .filter(|bounds| bounds.intersects(marquee))
                    .map(|_| object.id)
            })
            .collect::<Vec<_>>();
        editor.select(ids);
        editor.selection.clone()
    }

    /// Select objects whose world-bounds centres fall inside a lasso polygon.
    /// The polygon must contain at least three finite, non-collinear points.
    pub fn lasso_select(
        &self,
        editor: &mut crate::editor::EditorState,
        points: &[crate::math::Vec2],
    ) -> Option<Vec<crate::editor::ObjectId>> {
        if points.len() < 3 || points.iter().any(|point| !point.is_finite()) {
            return None;
        }
        let mut twice_area = 0.0;
        for index in 0..points.len() {
            let next = (index + 1) % points.len();
            twice_area += points[index].x * points[next].y - points[next].x * points[index].y;
        }
        if !twice_area.is_finite() || twice_area.abs() <= 1e-10 {
            return None;
        }
        let selected = editor
            .document
            .objects
            .iter()
            .filter_map(|object| {
                let bounds = object.world_bounds()?;
                let centre = (bounds.min + bounds.max) * 0.5;
                let mut inside = false;
                let mut previous = points.len() - 1;
                for current in 0..points.len() {
                    let a = points[current];
                    let b = points[previous];
                    let crosses = (a.y > centre.y) != (b.y > centre.y)
                        && centre.x < (b.x - a.x) * (centre.y - a.y) / (b.y - a.y) + a.x;
                    if crosses {
                        inside = !inside;
                    }
                    previous = current;
                }
                inside.then_some(object.id)
            })
            .collect::<Vec<_>>();
        editor.select(selected);
        Some(editor.selection.clone())
    }

    /// Resize selected objects to the requested aggregate bounds dimensions.
    pub fn resize_selection(
        &self,
        editor: &mut crate::editor::EditorState,
        width: f64,
        height: f64,
    ) -> Result<(), crate::editor::EditError> {
        if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
            return Err(crate::editor::EditError::InvalidTransform);
        }
        let Some(bounds) = self.selection_bounds(editor) else {
            return Ok(());
        };
        if bounds.width() <= 1e-10 || bounds.height() <= 1e-10 {
            return Err(crate::editor::EditError::InvalidTransform);
        }
        let centre = (bounds.min + bounds.max) * 0.5;
        let transform = crate::math::Mat3::translation(centre.x, centre.y)
            * crate::math::Mat3::scale(width / bounds.width(), height / bounds.height())
            * crate::math::Mat3::translation(-centre.x, -centre.y);
        self.transform_selection(editor, transform)
    }

    pub fn rotate_selection(
        &self,
        editor: &mut crate::editor::EditorState,
        radians: f64,
    ) -> Result<(), crate::editor::EditError> {
        if !radians.is_finite() {
            return Err(crate::editor::EditError::InvalidTransform);
        }
        let Some(bounds) = self.selection_bounds(editor) else {
            return Ok(());
        };
        let centre = (bounds.min + bounds.max) * 0.5;
        let transform = crate::math::Mat3::translation(centre.x, centre.y)
            * crate::math::Mat3::rotation(radians)
            * crate::math::Mat3::translation(-centre.x, -centre.y);
        self.transform_selection(editor, transform)
    }

    pub fn flip_selection(
        &self,
        editor: &mut crate::editor::EditorState,
        axis: FlipAxis,
    ) -> Result<(), crate::editor::EditError> {
        let Some(bounds) = self.selection_bounds(editor) else {
            return Ok(());
        };
        let centre = (bounds.min + bounds.max) * 0.5;
        let scale = match axis {
            FlipAxis::Horizontal => crate::math::Mat3::scale(-1.0, 1.0),
            FlipAxis::Vertical => crate::math::Mat3::scale(1.0, -1.0),
        };
        let transform = crate::math::Mat3::translation(centre.x, centre.y)
            * scale
            * crate::math::Mat3::translation(-centre.x, -centre.y);
        self.transform_selection(editor, transform)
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
