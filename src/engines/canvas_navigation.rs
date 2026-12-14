//! Canvas and navigation domain-engine foundation.
//!
//! This engine owns the future executable operations in its domain. The
//! foundation layer is established before any individual tool is assigned.
use super::{EngineDescriptor, EngineMaturity};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CanvasDisplayOptions {
    pub rulers: bool,
    pub guides: bool,
    pub grid: bool,
}

pub struct CanvasNavigationEngine;

impl super::DomainEngine for CanvasNavigationEngine {
    fn descriptor(&self) -> &'static EngineDescriptor {
        &DEFINITION
    }
}

pub const DEFINITION: EngineDescriptor = EngineDescriptor {
    id: "canvas_navigation",
    name: "Canvas and navigation",
    roadmap_category: "canvas_navigation",
    operation_capacity: 10,
    maturity: EngineMaturity::FoundationPartial,
    foundation_modules: &[
        "interaction::CanvasView",
        "interaction::CanvasInteraction",
        "snapping",
    ],
};

impl CanvasNavigationEngine {
    pub fn toggle_rulers(&self, options: &mut CanvasDisplayOptions, enabled: bool) {
        options.rulers = enabled;
    }

    pub fn toggle_guides(&self, options: &mut CanvasDisplayOptions, enabled: bool) {
        options.guides = enabled;
    }

    pub fn toggle_grid(&self, options: &mut CanvasDisplayOptions, enabled: bool) {
        options.grid = enabled;
    }

    /// Translate the viewport in screen-space pixels.
    pub fn pan_by(
        &self,
        view: &mut crate::interaction::CanvasView,
        delta: crate::math::Vec2,
    ) -> bool {
        if !delta.is_finite() || !view.pan.is_finite() || !view.zoom.is_finite() || view.zoom <= 0.0
        {
            return false;
        }
        view.pan = view.pan + delta;
        true
    }

    /// Zoom around a screen-space anchor while keeping the world point beneath it fixed.
    pub fn zoom_at(
        &self,
        view: &mut crate::interaction::CanvasView,
        anchor: crate::math::Vec2,
        factor: f64,
    ) -> bool {
        if !anchor.is_finite() || !factor.is_finite() || factor <= 0.0 {
            return false;
        }
        let Some(world_anchor) = view.screen_to_world(anchor) else {
            return false;
        };
        let next = (view.zoom * factor).clamp(0.01, 256.0);
        if !next.is_finite() {
            return false;
        }
        view.zoom = next;
        view.pan = anchor - world_anchor * next;
        true
    }

    pub fn set_view(
        &self,
        view: &mut crate::interaction::CanvasView,
        pan: crate::math::Vec2,
        zoom: f64,
    ) -> bool {
        if !pan.is_finite() || !zoom.is_finite() || !(0.01..=256.0).contains(&zoom) {
            return false;
        }
        view.pan = pan;
        view.zoom = zoom;
        true
    }

    /// Centre world-space bounds in a viewport without changing zoom.
    pub fn center_bounds(
        &self,
        view: &mut crate::interaction::CanvasView,
        bounds: crate::geometry::Rect,
        viewport: crate::geometry::Rect,
    ) -> bool {
        if !bounds.min.is_finite()
            || !bounds.max.is_finite()
            || !viewport.min.is_finite()
            || !viewport.max.is_finite()
            || !view.zoom.is_finite()
            || !(0.01..=256.0).contains(&view.zoom)
            || viewport.width() <= 0.0
            || viewport.height() <= 0.0
        {
            return false;
        }
        let centre = (bounds.min + bounds.max) * 0.5;
        let target = (viewport.min + viewport.max) * 0.5;
        view.pan = target - centre * view.zoom;
        true
    }

    /// Fit the current editor selection into the viewport with validated padding.
    pub fn fit_selection(
        &self,
        view: &mut crate::interaction::CanvasView,
        editor: &crate::editor::EditorState,
        viewport: crate::geometry::Rect,
        padding: f64,
    ) -> bool {
        let Some(bounds) = crate::engines::selection_transformation::SelectionTransformationEngine
            .selection_bounds(editor)
        else {
            return false;
        };
        self.fit_bounds(view, bounds, viewport, padding)
    }

    pub fn navigate_to_object(
        &self,
        view: &mut crate::interaction::CanvasView,
        object: &crate::editor::GraphicObject,
        viewport: crate::geometry::Rect,
    ) -> bool {
        let Some(bounds) = object.world_bounds() else {
            return false;
        };
        self.center_bounds(view, bounds, viewport)
    }

    pub fn fit_bounds(
        &self,
        view: &mut crate::interaction::CanvasView,
        bounds: crate::geometry::Rect,
        viewport: crate::geometry::Rect,
        padding: f64,
    ) -> bool {
        if !bounds.min.is_finite()
            || !bounds.max.is_finite()
            || !viewport.min.is_finite()
            || !viewport.max.is_finite()
            || !padding.is_finite()
            || padding < 0.0
            || bounds.width() <= 0.0
            || bounds.height() <= 0.0
            || viewport.width() <= 2.0 * padding
            || viewport.height() <= 2.0 * padding
        {
            return false;
        }
        let zoom = ((viewport.width() - 2.0 * padding) / bounds.width())
            .min((viewport.height() - 2.0 * padding) / bounds.height())
            .clamp(0.01, 256.0);
        let centre = (bounds.min + bounds.max) * 0.5;
        let target = (viewport.min + viewport.max) * 0.5;
        view.zoom = zoom;
        view.pan = target - centre * zoom;
        true
    }
}

#[cfg(test)]
mod engine_tests {
    use super::*;
    use crate::{interaction::CanvasView, math::Vec2};
    #[test]
    fn anchored_zoom_preserves_world_point() {
        let engine = CanvasNavigationEngine;
        let mut view = CanvasView {
            pan: Vec2::new(10.0, 20.0),
            ..CanvasView::default()
        };
        let anchor = Vec2::new(70.0, 80.0);
        let before = view.screen_to_world(anchor).unwrap();
        assert!(engine.zoom_at(&mut view, anchor, 2.0));
        assert!(view.screen_to_world(anchor).unwrap().distance(before) < 1e-9);
    }
    #[test]
    fn rejects_invalid_zoom() {
        let mut view = CanvasView::default();
        assert!(!CanvasNavigationEngine.zoom_at(&mut view, Vec2::ZERO, f64::NAN));
    }
}
