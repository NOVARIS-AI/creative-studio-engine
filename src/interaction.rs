//! Pointer-driven canvas interaction state machine.
//!
//! UI adapters translate native pointer events into these platform-neutral calls.
//! Drag previews are transient; pointer-up commits one undoable batch.
use crate::{
    editor::{EditCommand, EditError, EditorState, ObjectId},
    geometry::Rect,
    math::{Mat3, Vec2},
    snapping::SnapSettings,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CanvasView {
    pub pan: Vec2,
    pub zoom: f64,
}
impl Default for CanvasView {
    fn default() -> Self {
        Self {
            pan: Vec2::ZERO,
            zoom: 1.0,
        }
    }
}
impl CanvasView {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResizeHandle {
    NorthWest,
    North,
    NorthEast,
    East,
    SouthEast,
    South,
    SouthWest,
    West,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ActiveTool {
    Select,
}
#[derive(Debug, Clone, PartialEq)]
enum DragMode {
    Move {
        start: Vec2,
        bounds: Rect,
    },
    Resize {
        start: Vec2,
        handle: ResizeHandle,
        bounds: Rect,
    },
    Rotate {
        start_angle: f64,
        centre: Vec2,
    },
}
#[derive(Debug, Clone, PartialEq)]
struct DragSession {
    mode: DragMode,
    originals: Vec<(ObjectId, Mat3)>,
    preview_delta: Mat3,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InteractionError {
    InvalidPointer,
    InvalidView,
    NoSelection,
    LockedSelection,
    Edit(EditError),
}
impl From<EditError> for InteractionError {
    fn from(value: EditError) -> Self {
        Self::Edit(value)
    }
}

/// Canvas interaction controller shared by mouse, pen and touch frontends.
#[derive(Debug, Clone, PartialEq)]
pub struct CanvasInteraction {
    pub view: CanvasView,
    pub tool: ActiveTool,
    pub snapping: SnapSettings,
    pub handle_radius_screen: f64,
    pub rotation_handle_offset_screen: f64,
    drag: Option<DragSession>,
}
impl Default for CanvasInteraction {
    fn default() -> Self {
        Self {
            view: CanvasView::default(),
            tool: ActiveTool::Select,
            snapping: SnapSettings::default(),
            handle_radius_screen: 7.0,
            rotation_handle_offset_screen: 24.0,
            drag: None,
        }
    }
}
impl CanvasInteraction {
    pub fn is_dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// Begin a pointer gesture. Shift toggles the hit object in the selection.
    pub fn pointer_down(
        &mut self,
        editor: &mut EditorState,
        screen: Vec2,
        shift: bool,
    ) -> Result<Option<ObjectId>, InteractionError> {
        if !screen.is_finite() {
            return Err(InteractionError::InvalidPointer);
        }
        let world = self
            .view
            .screen_to_world(screen)
            .ok_or(InteractionError::InvalidView)?;

        if !shift {
            if let Some(bounds) = editor.document.selection_bounds(&editor.selection) {
                if let Some(mode) = self.handle_mode(screen, bounds) {
                    self.begin_drag(editor, mode)?;
                    return Ok(editor.selection.last().copied());
                }
            }
        }

        let hit = editor.document.hit_test(world);
        if shift {
            if let Some(id) = hit {
                let mut selected = editor.selection.clone();
                if let Some(index) = selected.iter().position(|value| *value == id) {
                    selected.remove(index);
                } else {
                    selected.push(id);
                }
                editor.select(selected);
            }
        } else if let Some(id) = hit {
            editor.select(vec![id]);
        } else {
            editor.select(Vec::new());
        }

        if hit.is_some() && !shift {
            let bounds = editor
                .document
                .selection_bounds(&editor.selection)
                .ok_or(InteractionError::NoSelection)?;
            self.begin_drag(
                editor,
                DragMode::Move {
                    start: world,
                    bounds,
                },
            )?;
        }
        Ok(hit)
    }

    /// Update a transient drag preview. No undo entry is created until pointer_up.
    pub fn pointer_move(
        &mut self,
        editor: &mut EditorState,
        screen: Vec2,
    ) -> Result<(), InteractionError> {
        let Some(session) = self.drag.clone() else {
            return Ok(());
        };
        let world = self
            .view
            .screen_to_world(screen)
            .ok_or(InteractionError::InvalidView)?;
        let delta = match session.mode {
            DragMode::Move { start, bounds } => {
                let mut movement = world - start;
                let target = self
                    .snapping
                    .snap(bounds.min + movement)
                    .ok_or(InteractionError::InvalidPointer)?
                    .point;
                movement = target - bounds.min;
                Mat3::translation(movement.x, movement.y)
            }
            DragMode::Resize {
                start,
                handle,
                bounds,
            } => resize_delta(start, world, handle, bounds)?,
            DragMode::Rotate {
                start_angle,
                centre,
            } => {
                let current = world - centre;
                if current.length_squared() <= f64::EPSILON {
                    return Ok(());
                }
                let angle = current.y.atan2(current.x) - start_angle;
                Mat3::translation(centre.x, centre.y)
                    * Mat3::rotation(angle)
                    * Mat3::translation(-centre.x, -centre.y)
            }
        };
        if !delta.is_finite() {
            return Err(InteractionError::InvalidPointer);
        }
        self.apply_preview(editor, &session.originals, delta)?;
        if let Some(active) = self.drag.as_mut() {
            active.preview_delta = delta;
        }
        Ok(())
    }

    /// Commit the gesture as one undoable edit. Returns false if nothing changed.
    pub fn pointer_up(&mut self, editor: &mut EditorState) -> Result<bool, InteractionError> {
        let Some(session) = self.drag.take() else {
            return Ok(false);
        };
        restore_originals(editor, &session.originals)?;
        if session.preview_delta == Mat3::IDENTITY {
            return Ok(false);
        }
        let commands = session
            .originals
            .iter()
            .map(|(id, original)| EditCommand::Transform {
                id: *id,
                transform: session.preview_delta * *original,
            })
            .collect();
        editor.execute(EditCommand::Batch(commands))?;
        Ok(true)
    }

    pub fn cancel_gesture(&mut self, editor: &mut EditorState) -> Result<bool, InteractionError> {
        let Some(session) = self.drag.take() else {
            return Ok(false);
        };
        restore_originals(editor, &session.originals)?;
        Ok(true)
    }

    fn begin_drag(&mut self, editor: &EditorState, mode: DragMode) -> Result<(), InteractionError> {
        if editor.selection.is_empty() {
            return Err(InteractionError::NoSelection);
        }
        let mut originals = Vec::with_capacity(editor.selection.len());
        for id in &editor.selection {
            let object = editor
                .document
                .get(*id)
                .ok_or(InteractionError::NoSelection)?;
            if object.locked {
                return Err(InteractionError::LockedSelection);
            }
            originals.push((*id, object.transform));
        }
        self.drag = Some(DragSession {
            mode,
            originals,
            preview_delta: Mat3::IDENTITY,
        });
        Ok(())
    }

    fn apply_preview(
        &self,
        editor: &mut EditorState,
        originals: &[(ObjectId, Mat3)],
        delta: Mat3,
    ) -> Result<(), InteractionError> {
        for (id, original) in originals {
            let object = editor
                .document
                .get_mut(*id)
                .ok_or(InteractionError::NoSelection)?;
            object.transform = delta * *original;
        }
        Ok(())
    }

    fn handle_mode(&self, screen: Vec2, bounds: Rect) -> Option<DragMode> {
        let handles = handle_points(bounds).map(|(handle, point)| {
            (
                handle,
                self.view
                    .world_to_screen(point)
                    .unwrap_or(Vec2::new(f64::INFINITY, f64::INFINITY)),
            )
        });
        for (handle, point) in handles {
            if point.distance(screen) <= self.handle_radius_screen {
                return Some(DragMode::Resize {
                    start: self.view.screen_to_world(screen)?,
                    handle,
                    bounds,
                });
            }
        }
        let centre = (bounds.min + bounds.max) * 0.5;
        let rotate_world = Vec2::new(
            centre.x,
            bounds.min.y - self.rotation_handle_offset_screen / self.view.zoom,
        );
        let rotate_screen = self.view.world_to_screen(rotate_world)?;
        if rotate_screen.distance(screen) <= self.handle_radius_screen {
            let point = self.view.screen_to_world(screen)? - centre;
            return Some(DragMode::Rotate {
                start_angle: point.y.atan2(point.x),
                centre,
            });
        }
        None
    }
}

fn handle_points(bounds: Rect) -> [(ResizeHandle, Vec2); 8] {
    let c = (bounds.min + bounds.max) * 0.5;
    [
        (ResizeHandle::NorthWest, bounds.min),
        (ResizeHandle::North, Vec2::new(c.x, bounds.min.y)),
        (
            ResizeHandle::NorthEast,
            Vec2::new(bounds.max.x, bounds.min.y),
        ),
        (ResizeHandle::East, Vec2::new(bounds.max.x, c.y)),
        (ResizeHandle::SouthEast, bounds.max),
        (ResizeHandle::South, Vec2::new(c.x, bounds.max.y)),
        (
            ResizeHandle::SouthWest,
            Vec2::new(bounds.min.x, bounds.max.y),
        ),
        (ResizeHandle::West, Vec2::new(bounds.min.x, c.y)),
    ]
}

fn resize_delta(
    start: Vec2,
    current: Vec2,
    handle: ResizeHandle,
    bounds: Rect,
) -> Result<Mat3, InteractionError> {
    let (anchor, moving) = match handle {
        ResizeHandle::NorthWest => (bounds.max, Vec2::new(bounds.min.x, bounds.min.y)),
        ResizeHandle::North => (
            Vec2::new(bounds.min.x, bounds.max.y),
            Vec2::new((bounds.min.x + bounds.max.x) * 0.5, bounds.min.y),
        ),
        ResizeHandle::NorthEast => (
            Vec2::new(bounds.min.x, bounds.max.y),
            Vec2::new(bounds.max.x, bounds.min.y),
        ),
        ResizeHandle::East => (
            Vec2::new(bounds.min.x, bounds.min.y),
            Vec2::new(bounds.max.x, (bounds.min.y + bounds.max.y) * 0.5),
        ),
        ResizeHandle::SouthEast => (bounds.min, bounds.max),
        ResizeHandle::South => (
            Vec2::new(bounds.min.x, bounds.min.y),
            Vec2::new((bounds.min.x + bounds.max.x) * 0.5, bounds.max.y),
        ),
        ResizeHandle::SouthWest => (
            Vec2::new(bounds.max.x, bounds.min.y),
            Vec2::new(bounds.min.x, bounds.max.y),
        ),
        ResizeHandle::West => (
            Vec2::new(bounds.max.x, bounds.min.y),
            Vec2::new(bounds.min.x, (bounds.min.y + bounds.max.y) * 0.5),
        ),
    };
    // Preserve the pointer's original offset from the handle to avoid a jump
    // when the user presses near (rather than exactly on) the handle centre.
    let current = current + (moving - start);
    let mut sx = 1.0;
    let mut sy = 1.0;
    if matches!(
        handle,
        ResizeHandle::NorthWest
            | ResizeHandle::NorthEast
            | ResizeHandle::SouthEast
            | ResizeHandle::SouthWest
            | ResizeHandle::East
            | ResizeHandle::West
    ) {
        let width = moving.x - anchor.x;
        let next = current.x - anchor.x;
        if width.abs() > 1e-9 {
            sx = next / width;
        }
    }
    if matches!(
        handle,
        ResizeHandle::NorthWest
            | ResizeHandle::NorthEast
            | ResizeHandle::SouthEast
            | ResizeHandle::SouthWest
            | ResizeHandle::North
            | ResizeHandle::South
    ) {
        let height = moving.y - anchor.y;
        let next = current.y - anchor.y;
        if height.abs() > 1e-9 {
            sy = next / height;
        }
    }
    if !sx.is_finite() || !sy.is_finite() || sx.abs() < 1e-4 || sy.abs() < 1e-4 {
        return Err(InteractionError::InvalidPointer);
    }
    Ok(Mat3::translation(anchor.x, anchor.y)
        * Mat3::scale(sx, sy)
        * Mat3::translation(-anchor.x, -anchor.y))
}

fn restore_originals(
    editor: &mut EditorState,
    originals: &[(ObjectId, Mat3)],
) -> Result<(), InteractionError> {
    for (id, transform) in originals {
        editor
            .document
            .get_mut(*id)
            .ok_or(InteractionError::NoSelection)?
            .transform = *transform;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        editor::{Document, EditorState, Geometry, GraphicObject},
        geometry::Rect,
    };

    fn state() -> (EditorState, ObjectId) {
        let mut editor = EditorState::new(Document::new(200, 200).unwrap());
        let id = editor.document.allocate_id();
        let object = GraphicObject::new(
            id,
            "box",
            Geometry::Rectangle(
                Rect::from_origin_size(Vec2::new(20.0, 20.0), Vec2::new(40.0, 30.0)).unwrap(),
            ),
        )
        .unwrap();
        editor.execute(EditCommand::Add(object)).unwrap();
        (editor, id)
    }

    #[test]
    fn view_round_trip() {
        let view = CanvasView {
            pan: Vec2::new(10.0, 15.0),
            zoom: 2.0,
        };
        let p = Vec2::new(30.0, 40.0);
        assert_eq!(
            view.screen_to_world(view.world_to_screen(p).unwrap()),
            Some(p)
        );
    }

    #[test]
    fn pointer_drag_moves_object_and_commits_single_undo() {
        let (mut editor, id) = state();
        let mut input = CanvasInteraction::default();
        input.snapping.enabled = false;
        assert_eq!(
            input
                .pointer_down(&mut editor, Vec2::new(30.0, 30.0), false)
                .unwrap(),
            Some(id)
        );
        input
            .pointer_move(&mut editor, Vec2::new(45.0, 38.0))
            .unwrap();
        assert_eq!(
            editor.document.get(id).unwrap().world_bounds().unwrap().min,
            Vec2::new(35.0, 28.0)
        );
        assert!(input.pointer_up(&mut editor).unwrap());
        assert!(editor.undo().unwrap());
        assert_eq!(
            editor.document.get(id).unwrap().world_bounds().unwrap().min,
            Vec2::new(20.0, 20.0)
        );
    }

    #[test]
    fn cancel_restores_preview_without_history_entry() {
        let (mut editor, id) = state();
        let mut input = CanvasInteraction::default();
        input.snapping.enabled = false;
        input
            .pointer_down(&mut editor, Vec2::new(30.0, 30.0), false)
            .unwrap();
        input
            .pointer_move(&mut editor, Vec2::new(50.0, 50.0))
            .unwrap();
        input.cancel_gesture(&mut editor).unwrap();
        assert_eq!(
            editor.document.get(id).unwrap().world_bounds().unwrap().min,
            Vec2::new(20.0, 20.0)
        );
        assert!(editor.undo().unwrap());
        assert!(editor.document.get(id).is_none());
        assert!(!editor.undo().unwrap());
    }

    #[test]
    fn resize_from_south_east_handle_changes_bounds() {
        let (mut editor, id) = state();
        let mut input = CanvasInteraction::default();
        input
            .pointer_down(&mut editor, Vec2::new(30.0, 30.0), false)
            .unwrap();
        input.pointer_up(&mut editor).unwrap();
        input
            .pointer_down(&mut editor, Vec2::new(60.0, 50.0), false)
            .unwrap();
        input
            .pointer_move(&mut editor, Vec2::new(80.0, 70.0))
            .unwrap();
        input.pointer_up(&mut editor).unwrap();
        let bounds = editor.document.get(id).unwrap().world_bounds().unwrap();
        assert_eq!(bounds.max, Vec2::new(80.0, 70.0));
    }

    #[test]
    fn resize_preserves_pointer_offset_from_handle_centre() {
        let (mut editor, id) = state();
        let mut input = CanvasInteraction::default();
        input
            .pointer_down(&mut editor, Vec2::new(30.0, 30.0), false)
            .unwrap();
        input.pointer_up(&mut editor).unwrap();
        // Start four pixels inside and three pixels above the south-east handle.
        input
            .pointer_down(&mut editor, Vec2::new(56.0, 53.0), false)
            .unwrap();
        input
            .pointer_move(&mut editor, Vec2::new(76.0, 63.0))
            .unwrap();
        input.pointer_up(&mut editor).unwrap();
        let bounds = editor.document.get(id).unwrap().world_bounds().unwrap();
        assert!((bounds.max.x - 80.0).abs() < 1e-9);
        assert!((bounds.max.y - 60.0).abs() < 1e-9);
    }

    #[test]
    fn repeated_move_previews_are_relative_to_original_pointer_down() {
        let (mut editor, id) = state();
        let mut input = CanvasInteraction::default();
        input.snapping.enabled = false;
        input
            .pointer_down(&mut editor, Vec2::new(30.0, 30.0), false)
            .unwrap();
        input
            .pointer_move(&mut editor, Vec2::new(40.0, 30.0))
            .unwrap();
        input
            .pointer_move(&mut editor, Vec2::new(50.0, 30.0))
            .unwrap();
        assert_eq!(
            editor.document.get(id).unwrap().world_bounds().unwrap().min,
            Vec2::new(40.0, 20.0)
        );
        input.pointer_up(&mut editor).unwrap();
        assert!(editor.undo().unwrap());
        assert_eq!(
            editor.document.get(id).unwrap().world_bounds().unwrap().min,
            Vec2::new(20.0, 20.0)
        );
    }

    #[test]
    fn invalid_zoom_is_rejected() {
        let view = CanvasView {
            pan: Vec2::ZERO,
            zoom: 0.0,
        };
        assert!(view.screen_to_world(Vec2::ZERO).is_none());
    }
}
