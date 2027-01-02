# Browser editor and runtime integration boundary

## Current browser application

The static app under `web/` is an installable PWA shell with a local SVG-backed editor. It supports shape, text and image placement, selection/dragging, object properties, visibility/order, undo/redo, JSON project import/export and PNG export. It has no required backend or API key and can launch offline after its first successful load.

## Rust/WebAssembly facade

Implemented behind the optional `wasm-api` Cargo feature:

- `CreativeStudioRuntime` creates a runtime and loads/saves the native versioned project archive.
- Scene snapshots expose stable IDs and node properties.
- Revision-checked create, select, transform, state, reorder and remove operations.
- Fill, text and rectangle/ellipse geometry edits.
- Bounded raster resource insertion and resource-byte access.
- Typed JavaScript wrapper in `web/engine-bridge.js`.
- Build command: `sh web/build-wasm.sh`.
- Rust CI checks `wasm32-unknown-unknown` compilation and native facade tests.

## Remaining Stage 4 integration

1. [x] Add the `wasm32-unknown-unknown` build target and a narrow `wasm-bindgen` runtime facade.
2. [x] Expose scene snapshots, add/remove/reorder, selection, transforms, visibility/lock/opacity, fill/text/geometry edits, resource bytes and native project archive save/load.
3. [x] Add a typed JavaScript adapter around the WASM module.
4. [ ] Connect the visible editor controls to this adapter and remove the duplicate local document model from the UI.
5. [ ] Use Rust `SceneCanvasAdapter` semantics for preview/commit/cancel and stale-revision recovery.
6. [ ] Add browser integration tests for create/edit/save/reopen/export and stale revision errors.
7. [ ] Verify install and input behavior on Android Chrome and desktop Chromium/Firefox; add native packaging only if native application delivery is required.

## Honest delivery boundary

The current `app.js` editor still uses its local SVG-backed state; it does not yet call the WASM bridge. The PWA provides a browser-based install route for supported Android and desktop browsers, not a native Android APK or native desktop installer. Stage 4 remains open until UI command routing and end-to-end acceptance pass.
