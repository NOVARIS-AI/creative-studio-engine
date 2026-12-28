# Browser editor and runtime integration boundary

## Current browser application

The static app under `web/` is an installable PWA shell with a local SVG-backed editor. It supports shape, text and image placement, selection/dragging, object properties, visibility/order, undo/redo, JSON project import/export and PNG export. It has no required backend or API key and can launch offline after its first successful load.

## Current limitations

The browser app's in-memory model is a first-slice UI model. It does not yet instantiate or mutate Rust `StudioRuntime`, use the Rust archive format, or call `SceneCanvasAdapter`. A PWA is not a native Android APK or desktop installer.

## Required Stage 4 integration

1. Add a `wasm32-unknown-unknown` build target and a small `wasm-bindgen` host API around a deliberately narrow, versioned runtime facade.
2. Expose scene snapshot, add/remove/reorder, select, transform, visibility, lock, opacity, project save/load and render/export methods. Keep revision checks in Rust.
3. [x] Add a typed JavaScript adapter that sends commands and consumes snapshots.\n4. Wire the visible editor controls to this adapter and remove the duplicate authoritative document model from the UI.
5. Use Rust `SceneCanvasAdapter` semantics for preview/commit/cancel and stale-revision recovery.
6. Add browser integration tests for create/edit/save/reopen/export and stale revision errors.
7. Verify install and input behavior on Android Chrome and desktop Chromium/Firefox; add native packaging only if native application delivery is required.

The current local editor is useful and runnable, but Stage 4 remains open until this bridge and acceptance suite pass.
