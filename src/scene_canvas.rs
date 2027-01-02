//! Runtime-backed pointer adapter for the first-class mixed scene.
//!
//! Native Web, Android and Desktop frontends forward pointer coordinates here.
//! The runtime remains the single source of truth for scene selection/transforms.
use crate::{
    editor::inverse_affine,
    geometry::Rect,
    math::{Mat3, Vec2},
    runtime::{RuntimeError, StudioRuntime},
    scene::{SceneNode, SceneNodeId, SceneNodeKind},
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SceneCanvasView {
    pub pan: Vec2,
    pub zoom: f64,
}
impl Default for SceneCanvasView {
    fn default() -> Self {
        Self {
            pan: Vec2::ZERO,
            zoom: 1.0,
        }
    }
}
impl SceneCanvasView {
    pub fn screen_to_world(self, point: Vec2) -> Option<Vec2> {
        if !point.is_finite() || !self.pan.is_finite() || !self.zoom.is_finite() || self.zoom <= 0.0
        {
            return None;
        }
        Some((point - self.pan) / self.zoom)
    }
    pub fn world_to_screen(self, point: Vec2) -> Option<Vec2> {
        if !point.is_finite() || !self.pan.is_finite() || !self.zoom.is_finite() || self.zoom <= 0.0
        {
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
    fn from(value: RuntimeError) -> Self {
        Self::Runtime(value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Drag {
    id: SceneNodeId,
    pointer_start: Vec2,
    original_transform: Mat3,
    preview_transform: Mat3,
    expected_revision: u64,
}

/// A platform-neutral pointer adapter over StudioRuntime's authoritative scene.
/// Shapes, SVG placements and vector paths are hit-tested geometrically; raster
/// images are hit-tested from decoded dimensions when cpu-scene-render is enabled.
/// Text hit testing is left to host adapters because font shaping metrics are host-provided.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SceneCanvasAdapter {
    pub view: SceneCanvasView,
    drag: Option<Drag>,
}
impl SceneCanvasAdapter {
    pub fn is_dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// Transient transform preview for the frontend to paint before commit.
    pub fn preview_transform(&self) -> Option<(SceneNodeId, Mat3)> {
        self.drag.map(|drag| (drag.id, drag.preview_transform))
    }

    /// Select the topmost visible, unlocked shape or SVG under the pointer.
    pub fn pointer_down(
        &mut self,
        runtime: &mut StudioRuntime,
        screen: Vec2,
    ) -> Result<Option<SceneNodeId>, SceneCanvasError> {
        self.pointer_down_with_text_hit_test(runtime, screen, |_, _| false)
    }

    /// Select using host-provided hit bounds for text or raster images. The callback receives
    /// the node and local-space pointer position; a browser/native host can report the
    /// exact glyph/image target identified by its own renderer.
    pub fn pointer_down_with_text_hit_test<F>(
        &mut self,
        runtime: &mut StudioRuntime,
        screen: Vec2,
        mut text_hit_test: F,
    ) -> Result<Option<SceneNodeId>, SceneCanvasError>
    where
        F: FnMut(&SceneNode, Vec2) -> bool,
    {
        if !screen.is_finite() {
            return Err(SceneCanvasError::InvalidPointer);
        }
        let world = self
            .view
            .screen_to_world(screen)
            .ok_or(SceneCanvasError::InvalidView)?;
        let hit = runtime.scene().nodes.iter().rev().find_map(|node| {
            if !node.visible || node.locked {
                return None;
            }
            let inverse = inverse_affine(node.transform)?;
            let local = inverse.transform_point(world);
            let hit = match &node.kind {
                SceneNodeKind::Shape { geometry, .. } => geometry.contains_point(local),
                SceneNodeKind::Svg { placement, .. } => {
                    Rect::from_origin_size(placement.origin, placement.size)
                        .is_some_and(|bounds| bounds.contains(local))
                }
                SceneNodeKind::VectorPath {
                    path,
                    fill,
                    stroke,
                    tolerance,
                } => vector_path_hit(
                    path,
                    local,
                    fill.is_some(),
                    stroke.map(|value| value.width),
                    *tolerance as f64,
                ),
                SceneNodeKind::Text { .. } => text_hit_test(node, local),
                #[cfg(feature = "cpu-scene-render")]
                SceneNodeKind::Image { resource_id } => {
                    runtime
                        .resources()
                        .get(*resource_id)
                        .and_then(|resource| image::load_from_memory(&resource.bytes).ok())
                        .and_then(|image| {
                            Rect::from_origin_size(
                                Vec2::ZERO,
                                Vec2::new(image.width() as f64, image.height() as f64),
                            )
                        })
                        .is_some_and(|bounds| bounds.contains(local))
                        || text_hit_test(node, local)
                }
                #[cfg(not(feature = "cpu-scene-render"))]
                SceneNodeKind::Image { .. } => text_hit_test(node, local),
            };
            hit.then_some(node.id)
        });
        self.drag = None;
        runtime.select_scene_nodes(hit.into_iter().collect())?;
        if let Some(id) = hit {
            let node = runtime
                .scene()
                .get(id)
                .ok_or(SceneCanvasError::StaleRuntime)?;
            self.drag = Some(Drag {
                id,
                pointer_start: world,
                original_transform: node.transform,
                preview_transform: node.transform,
                expected_revision: runtime.revision(),
            });
        }
        Ok(hit)
    }

    /// Update an absolute transient drag preview from pointer-down, avoiding cumulative drift.
    pub fn pointer_move(
        &mut self,
        runtime: &mut StudioRuntime,
        screen: Vec2,
    ) -> Result<(), SceneCanvasError> {
        let Some(mut drag) = self.drag else {
            return Ok(());
        };
        if runtime.revision() != drag.expected_revision {
            self.drag = None;
            return Err(SceneCanvasError::StaleRuntime);
        }
        let world = self
            .view
            .screen_to_world(screen)
            .ok_or(SceneCanvasError::InvalidView)?;
        let delta = world - drag.pointer_start;
        drag.preview_transform = Mat3::translation(delta.x, delta.y) * drag.original_transform;
        self.drag = Some(drag);
        Ok(())
    }

    /// Commit the preview as one authoritative runtime mutation on release.
    /// Until this call, pointer movement never changes the document revision.
    pub fn pointer_up(&mut self, runtime: &mut StudioRuntime) -> Result<bool, SceneCanvasError> {
        let Some(drag) = self.drag.take() else {
            return Ok(false);
        };
        if runtime.revision() != drag.expected_revision {
            return Err(SceneCanvasError::StaleRuntime);
        }
        if drag.preview_transform != drag.original_transform {
            runtime.set_scene_node_transform(drag.id, drag.preview_transform)?;
        }
        Ok(true)
    }

    /// Discard the transient preview without mutating the runtime.
    pub fn cancel_gesture(&mut self) -> bool {
        self.drag.take().is_some()
    }
}

/// Hit-test flattened vector contours in node-local coordinates. Fill uses the
/// even-odd rule; stroke uses the nearest segment with a half-width tolerance.
fn vector_path_hit(
    path: &crate::vector_path::VectorPath,
    point: Vec2,
    has_fill: bool,
    stroke_width: Option<f64>,
    tolerance: f64,
) -> bool {
    let Ok(contours) = path.flatten(tolerance.max(0.05), 16) else {
        return false;
    };
    for contour in &contours {
        if has_fill && point_in_contour(point, contour) {
            return true;
        }
        if let Some(width) = stroke_width {
            if contour.windows(2).any(|segment| {
                point_segment_distance(point, segment[0], segment[1]) <= width * 0.5 + 2.0
            }) {
                return true;
            }
        }
    }
    false
}

fn point_in_contour(point: Vec2, contour: &[Vec2]) -> bool {
    if contour.len() < 3 {
        return false;
    }
    let mut inside = false;
    for edge in contour.windows(2) {
        let (a, b) = (edge[0], edge[1]);
        if (a.y > point.y) != (b.y > point.y) {
            let crossing = (b.x - a.x) * (point.y - a.y) / (b.y - a.y) + a.x;
            if point.x < crossing {
                inside = !inside;
            }
        }
    }
    inside
}

fn point_segment_distance(point: Vec2, start: Vec2, end: Vec2) -> f64 {
    let segment = end - start;
    let length_squared = segment.length_squared();
    if length_squared <= f64::EPSILON {
        return point.distance(start);
    }
    let t = ((point - start).dot(segment) / length_squared).clamp(0.0, 1.0);
    point.distance(start + segment * t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        colour::Rgba,
        editor::{Document, Geometry},
        math::Vec2,
        runtime::StudioRuntime,
        scene::{SceneNode, SceneNodeKind},
    };

    fn runtime() -> StudioRuntime {
        StudioRuntime::new(Document::new(100, 100).unwrap()).unwrap()
    }
    fn add_shape(runtime: &mut StudioRuntime) -> SceneNodeId {
        let id = SceneNodeId(1);
        runtime
            .add_scene_node(
                SceneNode {
                    id,
                    name: "canvas shape".into(),
                    transform: Mat3::IDENTITY,
                    visible: true,
                    locked: false,
                    opacity: 1.0,
                    kind: SceneNodeKind::Shape {
                        geometry: Geometry::Rectangle(
                            Rect::from_origin_size(Vec2::new(10.0, 10.0), Vec2::new(20.0, 20.0))
                                .unwrap(),
                        ),
                        fill: Some(Rgba {
                            r: 1.0,
                            g: 0.0,
                            b: 0.0,
                            a: 1.0,
                        }),
                        stroke: None,
                    },
                },
                0,
            )
            .unwrap();
        id
    }

    #[test]
    fn pointer_selects_and_drags_authoritative_runtime_scene() {
        let mut runtime = runtime();
        let id = add_shape(&mut runtime);
        let mut canvas = SceneCanvasAdapter::default();
        assert_eq!(
            canvas
                .pointer_down(&mut runtime, Vec2::new(15.0, 15.0))
                .unwrap(),
            Some(id)
        );
        let revision_before_preview = runtime.revision();
        canvas
            .pointer_move(&mut runtime, Vec2::new(25.0, 20.0))
            .unwrap();
        assert_eq!(runtime.revision(), revision_before_preview);
        assert_eq!(
            canvas.preview_transform(),
            Some((id, Mat3::translation(10.0, 5.0)))
        );
        assert!(canvas.pointer_up(&mut runtime).unwrap());
        assert_eq!(
            runtime.scene().get(id).unwrap().transform,
            Mat3::translation(10.0, 5.0)
        );
    }

    #[test]
    fn pointer_uses_pan_and_zoom_and_ignores_locked_nodes() {
        let mut runtime = runtime();
        let id = add_shape(&mut runtime);
        runtime
            .execute_scene_action(
                runtime.revision(),
                crate::runtime::SceneRuntimeAction::SetState {
                    id,
                    visible: true,
                    locked: true,
                    opacity: 1.0,
                },
            )
            .unwrap();
        let mut canvas = SceneCanvasAdapter {
            view: SceneCanvasView {
                pan: Vec2::new(5.0, 5.0),
                zoom: 2.0,
            },
            drag: None,
        };
        assert_eq!(
            canvas
                .pointer_down(&mut runtime, Vec2::new(35.0, 35.0))
                .unwrap(),
            None
        );
        assert!(runtime.scene_selection().is_empty());
        assert!(runtime.scene().get(id).is_some());
    }

    #[test]
    fn host_text_metrics_can_select_text_in_local_coordinates() {
        let mut runtime = runtime();
        let id = SceneNodeId(12);
        runtime
            .add_scene_node(
                SceneNode {
                    id,
                    name: "label".into(),
                    transform: Mat3::translation(10.0, 20.0),
                    visible: true,
                    locked: false,
                    opacity: 1.0,
                    kind: SceneNodeKind::Text {
                        content: "Accessible text".into(),
                        font_family: Some("Host Sans".into()),
                        font_size: 20.0,
                        line_height: 24.0,
                        align: crate::text_layout::TextAlign::Left,
                        color: Rgba {
                            r: 1.0,
                            g: 1.0,
                            b: 1.0,
                            a: 1.0,
                        },
                    },
                },
                0,
            )
            .unwrap();
        let mut canvas = SceneCanvasAdapter::default();
        let selected = canvas
            .pointer_down_with_text_hit_test(
                &mut runtime,
                Vec2::new(25.0, 28.0),
                |node, local| {
                    matches!(&node.kind, SceneNodeKind::Text { content, .. } if content == "Accessible text")
                        && local.x >= 0.0
                        && local.x <= 80.0
                        && local.y >= 0.0
                        && local.y <= 24.0
                },
            )
            .unwrap();
        assert_eq!(selected, Some(id));
    }

    #[test]
    fn vector_path_fill_is_selectable_inside_its_contour() {
        let mut runtime = runtime();
        let id = SceneNodeId(9);
        runtime
            .add_scene_node(
                SceneNode {
                    id,
                    name: "path".into(),
                    transform: Mat3::IDENTITY,
                    visible: true,
                    locked: false,
                    opacity: 1.0,
                    kind: SceneNodeKind::VectorPath {
                        path: crate::vector_path::VectorPath {
                            commands: vec![
                                crate::vector_path::PathCommand::MoveTo(Vec2::new(10.0, 10.0)),
                                crate::vector_path::PathCommand::LineTo(Vec2::new(40.0, 10.0)),
                                crate::vector_path::PathCommand::LineTo(Vec2::new(40.0, 40.0)),
                                crate::vector_path::PathCommand::LineTo(Vec2::new(10.0, 40.0)),
                                crate::vector_path::PathCommand::Close,
                            ],
                        },
                        fill: Some(Rgba {
                            r: 0.2,
                            g: 0.3,
                            b: 0.4,
                            a: 1.0,
                        }),
                        stroke: None,
                        tolerance: 0.5,
                    },
                },
                0,
            )
            .unwrap();
        let mut canvas = SceneCanvasAdapter::default();
        assert_eq!(
            canvas
                .pointer_down(&mut runtime, Vec2::new(20.0, 20.0))
                .unwrap(),
            Some(id)
        );
    }

    #[test]
    fn cancel_discards_preview_without_changing_runtime_or_revision() {
        let mut runtime = runtime();
        let id = add_shape(&mut runtime);
        let mut canvas = SceneCanvasAdapter::default();
        canvas
            .pointer_down(&mut runtime, Vec2::new(15.0, 15.0))
            .unwrap();
        let revision = runtime.revision();
        canvas
            .pointer_move(&mut runtime, Vec2::new(35.0, 25.0))
            .unwrap();
        assert!(canvas.preview_transform().is_some());
        assert!(canvas.cancel_gesture());
        assert_eq!(runtime.revision(), revision);
        assert_eq!(runtime.scene().get(id).unwrap().transform, Mat3::IDENTITY);
        assert!(canvas.preview_transform().is_none());
    }

    #[test]
    fn external_runtime_mutation_invalidates_active_drag() {
        let mut runtime = runtime();
        let id = add_shape(&mut runtime);
        let mut canvas = SceneCanvasAdapter::default();
        canvas
            .pointer_down(&mut runtime, Vec2::new(15.0, 15.0))
            .unwrap();
        runtime
            .set_scene_node_transform(id, Mat3::translation(1.0, 0.0))
            .unwrap();
        assert_eq!(
            canvas.pointer_move(&mut runtime, Vec2::new(20.0, 20.0)),
            Err(SceneCanvasError::StaleRuntime)
        );
        assert!(!canvas.is_dragging());
    }
}
