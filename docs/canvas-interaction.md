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

The runtime-backed adapter hit-tests shapes using their actual geometry, SVG
placements using their destination bounds, and vector paths using flattened
contours (even-odd fill and stroke-distance checks). With the optional
`cpu-scene-render` feature, raster images are decoded through the bounded image
stack to obtain their hit bounds. Text and host-rendered raster-image hit testing are supplied through `pointer_down_with_text_hit_test` so the frontend can provide exact glyph/image bounds from its renderer. The WebAssembly facade now exposes `pointerDown`, `pointerMove`, `pointerUp` and `cancelPointer`. The browser host supplies the native SVG hit target's scene-node ID for text and raster-image nodes, so the adapter can reuse the exact text glyph/image bounds that the browser renderer actually hit. Shape geometry continues to use engine-side geometric hit testing.

Drag movement is preview-only: `preview_transform()` exposes the transient
transform for painting, `pointer_up(runtime)` commits it as one revisioned
runtime mutation, and `cancel_gesture()` discards it without changing the scene.
A concurrent runtime mutation invalidates the gesture. Native frontends still
own pointer capture, selection-handle painting, text hit metrics, accessibility,
and visual viewport presentation.


## Browser selection and resize accessibility

The browser editor paints four corner resize handles for the active object. Handles are focusable, labelled controls and support pointer dragging plus arrow-key resizing (hold Shift for larger steps). Layer rows expose button semantics, a selected state and Enter/Space activation. Browser smoke coverage checks keyboard layer selection, pointer resizing and keyboard resizing. Native screen-reader acceptance and text shaping hit metrics remain host-level release checks.

Browser gesture cancellation is rollback-safe: pointer-cancel and Escape restore the original position and dimensions rather than leaving a partially applied preview. The browser smoke test covers this recovery path.


## WebAssembly host pointer bridge

The browser editor forwards captured pointer-down/move/up/cancel events to the WASM `SceneCanvasAdapter`. SVG text and image elements supply their actual hit-tested scene-node ID, while vector shapes are hit-tested by the engine. Dragging updates the Rust adapter's transient preview and commits once on release; Escape and pointer-cancel discard both browser and runtime previews. Native Android and Tauri shells reuse this same browser event path through their embedded WebView.
