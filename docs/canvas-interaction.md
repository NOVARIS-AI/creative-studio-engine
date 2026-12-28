# Canvas interaction adapter contract

The shared Rust engine exposes `CanvasInteraction` as a platform-neutral input state machine.

## Event flow

1. Convert native pointer coordinates into `Vec2` screen coordinates.
2. Call `pointer_down(editor, point, shift)` on press.
3. Call `pointer_move(editor, point)` as the pointer moves.
4. Call `pointer_up(editor)` on release, or `cancel_gesture(editor)` to discard the preview.

## Supported interactions

- Select the topmost unlocked object by hit testing.
- Shift-toggle objects in the current selection.
- Drag selected objects with optional grid/alignment snapping.
- Resize from eight selection handles.
- Rotate around the selection centre using the rotation handle.
- Convert screen/world coordinates using the pan-and-zoom `CanvasView`.
- Preview continuously but commit one undoable batch at release.

## Frontend responsibilities

Web, Android and Desktop adapters remain responsible for native pointer/touch event capture, drawing selection outlines and handles, updating the viewport, and presenting the CPU renderer output. This module does not create a graphical widget or platform UI by itself.

## Gesture history

The controller stores original transforms at pointer-down. Each preview is recomputed from those originals rather than accumulated from the previous frame. Releasing commits one batch to editor history; cancellation restores original transforms without creating a history entry.


## First-class mixed-scene runtime adapter

The `scene_canvas` module provides a runtime-backed pointer adapter for the
versioned `StudioRuntime` scene. A frontend can pass screen-space pointer
coordinates to `pointer_down`, `pointer_move` and `pointer_up`; the adapter
handles pan/zoom conversion, topmost visible/unlocked shape and SVG selection,
and absolute drag transforms. Every accepted transform is written to the
authoritative runtime and advances its revision. A concurrent runtime mutation
invalidates the active gesture instead of silently overwriting newer state.

The current hit-region contract intentionally covers geometric shapes and SVG
placements, whose bounds are available in the engine. Text metrics, decoded
raster dimensions and arbitrary vector-path hit testing remain host-specific
and are not approximated as clickable rectangles. Native frontends still own
pointer capture, selection-handle painting, accessibility and visual viewport
presentation.
