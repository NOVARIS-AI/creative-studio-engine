//! Runtime-backed pointer adapter for the first-class mixed scene.
//!
//! Native Web, Android and Desktop frontends forward pointer coordinates here.
//! The runtime remains the single source of truth for scene selection/transforms.
use crate::{
    editor::inverse_affine,
    geometry::Rect,
    math::{Mat3, Vec2},
    runtime::{RuntimeError, StudioRuntime},
    scene::{SceneNodeId, SceneNodeKind},
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SceneCanvasView {
    pub pan: Vec2,
    pub zoom: f64,
}
impl Default for SceneCanvasView {
    fn default() -> Self {
        Self { pan: Vec2::ZERO, zoom: 1.0 }
    }
}
impl SceneCanvasView {
    pub fn screen_to_world(self, point: Vec2) -> Option<Vec2> {
        if !point.is_finite() || !self.pan.is_finite() || !self.zoom.is_finite() || self.zoom <= 0.0 {
            return None;
        }
        Some((point - self.pan) / self.zoom)
    }
    pub fn world_to_screen(self, point: Vec2) -> Option<Vec2> {
        if !point.is_finite() || !self.pan.is_finite() || !self.zoom.is_finite() || self.zoom <= 0.0 {
            return None;
        }
        Some(point * self.zoom + self.pan)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SceneCanvasError {
    InvalidPointer,
    InvalidView,
    StaleRuntime,
    Runtime(RuntimeError),
}
impl From<RuntimeError> for SceneCanvasError {
    fn from(value: RuntimeError) -> Self { Self::Runtime(value) }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Drag {
    id: SceneNodeId,
    pointer_start: Vec2,
    original_transform: Mat3,
    expected_revision: u64,
}

/// A small platform-neutral adapter over StudioRuntime's authoritative scene.
/// It deliberately handles only nodes with known geometric hit regions; text,
/// raster images and arbitrary paths can be added by host adapters with metrics.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneCanvasAdapter {
    pub view: SceneCanvasView,
    drag: Option<Drag>,
}
impl Default for SceneCanvasAdapter {
    fn default() -> Self { Self { view: SceneCanvasView::default(), drag: None } }
}
impl SceneCanvasAdapter {
    pub fn is_dragging(&self) -> bool { self.drag.is_some() }

    /// Select the topmost visible, unlocked shape or SVG under the pointer.
    pub fn pointer_down(
        &mut self,
        runtime: &mut StudioRuntime,
        screen: Vec2,
    ) -> Result<Option<SceneNodeId>, SceneCanvasError> {
        if !screen.is_finite() { return Err(SceneCanvasError::InvalidPointer); }
        let world = self.view.screen_to_world(screen).ok_or(SceneCanvasError::InvalidView)?;
        let hit = runtime.scene().nodes.iter().rev().find_map(|node| {
            if !node.visible || node.locked { return None; }
            let inverse = inverse_affine(node.transform)?;
            let local = inverse.transform_point(world);
            let hit = match &node.kind {
                SceneNodeKind::Shape { geometry, .. } => geometry.contains_point(local),
                SceneNodeKind::Svg { placement, .. } => Rect::from_origin_size(placement.origin, placement.size)
                    .is_some_and(|bounds| bounds.contains(local)),
                _ => false,
            };
            hit.then_some(node.id)
        });
        self.drag = None;
        runtime.select_scene_nodes(hit.into_iter().collect())?;
        if let Some(id) = hit {
            let node = runtime.scene().get(id).ok_or(SceneCanvasError::StaleRuntime)?;
            self.drag = Some(Drag {
                id,
                pointer_start: world,
                original_transform: node.transform,
                expected_revision: runtime.revision(),
            });
        }
        Ok(hit)
    }

    /// Apply an absolute drag delta from pointer-down, avoiding cumulative drift.
    /// Each accepted move is a revisioned runtime mutation.
    pub fn pointer_move(
        &mut self,
        runtime: &mut StudioRuntime,
        screen: Vec2,
    ) -> Result<(), SceneCanvasError> {
        let Some(mut drag) = self.drag else { return Ok(()); };
        if runtime.revision() != drag.expected_revision {
            self.drag = None;
            return Err(SceneCanvasError::StaleRuntime);
        }
        let world = self.view.screen_to_world(screen).ok_or(SceneCanvasError::InvalidView)?;
        let delta = world - drag.pointer_start;
        let transform = Mat3::translation(delta.x, delta.y) * drag.original_transform;
        runtime.set_scene_node_transform(drag.id, transform)?;
        drag.expected_revision = runtime.revision();
        self.drag = Some(drag);
        Ok(())
    }

    pub fn pointer_up(&mut self) -> bool { self.drag.take().is_some() }

    /// Cancel only the adapter gesture. Already accepted moves remain in the
    /// runtime; callers wanting transactional rollback should use their history layer.
    pub fn cancel_gesture(&mut self) -> bool { self.pointer_up() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{colour::Rgba, editor::{Document, Geometry}, math::Vec2, runtime::StudioRuntime, scene::{SceneNode, SceneNodeKind}};

    fn runtime() -> StudioRuntime {
        StudioRuntime::new(Document::new(100, 100).unwrap()).unwrap()
    }
    fn add_shape(runtime: &mut StudioRuntime) -> SceneNodeId {
        let id = SceneNodeId(1);
        runtime.add_scene_node(SceneNode {
            id,
            name: "canvas shape".into(),
            transform: Mat3::IDENTITY,
            visible: true,
            locked: false,
            opacity: 1.0,
            kind: SceneNodeKind::Shape {
                geometry: Geometry::Rectangle(Rect::from_origin_size(Vec2::new(10.0, 10.0), Vec2::new(20.0, 20.0)).unwrap()),
                fill: Some(Rgba { r: 1.0, g: 0.0, b: 0.0, a: 1.0 }),
                stroke: None,
            },
        }, 0).unwrap();
        id
    }

    #[test]
    fn pointer_selects_and_drags_authoritative_runtime_scene() {
        let mut runtime = runtime();
        let id = add_shape(&mut runtime);
        let mut canvas = SceneCanvasAdapter::default();
        assert_eq!(canvas.pointer_down(&mut runtime, Vec2::new(15.0, 15.0)).unwrap(), Some(id));
        canvas.pointer_move(&mut runtime, Vec2::new(25.0, 20.0)).unwrap();
        assert_eq!(runtime.scene().get(id).unwrap().transform, Mat3::translation(10.0, 5.0));
        assert!(canvas.pointer_up());
    }

    #[test]
    fn pointer_uses_pan_and_zoom_and_ignores_locked_nodes() {
        let mut runtime = runtime();
        let id = add_shape(&mut runtime);
        runtime.scene.nodes[0].locked = true;
        let mut canvas = SceneCanvasAdapter {
            view: SceneCanvasView { pan: Vec2::new(5.0, 5.0), zoom: 2.0 },
            drag: None,
        };
        assert_eq!(canvas.pointer_down(&mut runtime, Vec2::new(35.0, 35.0)).unwrap(), None);
        assert!(runtime.scene_selection().is_empty());
        assert!(runtime.scene().get(id).is_some());
    }

    #[test]
    fn external_runtime_mutation_invalidates_active_drag() {
        let mut runtime = runtime();
        let id = add_shape(&mut runtime);
        let mut canvas = SceneCanvasAdapter::default();
        canvas.pointer_down(&mut runtime, Vec2::new(15.0, 15.0)).unwrap();
        runtime.set_scene_node_transform(id, Mat3::translation(1.0, 0.0)).unwrap();
        assert_eq!(canvas.pointer_move(&mut runtime, Vec2::new(20.0, 20.0)), Err(SceneCanvasError::StaleRuntime));
        assert!(!canvas.is_dragging());
    }
}
