# Four-stage Creative Studio completion plan

This is the bounded implementation sequence for completing the unified creative scene and asset system. Stage 4 is the finish line for this workstream; do not add a fifth stage.

## Stage 1 — First-class scene foundation

- One stable-ID scene node model for raster images, editable text, vector shapes, SVG resources and editable vector paths.
- Shared transform, visibility, lock, opacity, name and painter-order semantics.
- Central validation and deterministic insertion, removal and reorder operations.
- Focused unit tests for node validation, duplicate IDs and stacking order.

**Status:** Implemented on `feature/foundation-engines-v2`; CI verification pending.

## Stage 2 — Runtime and durable project integration

- [x] Add a runtime-owned mixed-asset scene alongside the existing document/layer model.
- [x] Add validated scene insertion, removal, reordering and atomic full-scene replacement.
- [x] Validate raster/SVG resource references and prevent removal of referenced resources.
- [x] Advance runtime revisions for scene mutations.
- [x] Persist all five scene node kinds in archive version 3 and migrate version 1/2 archives to dimension-matched empty scenes.
- [x] Add full scene save/load round-trip, resource-reference rejection and legacy migration tests.

**Status:** Stage 2 implementation is complete; CI verification is pending.

## Stage 3 — Complete scene rendering

- [x] Add one ordered scene compositor boundary for all five node kinds; platform rasterizers supply decoded/shaped node surfaces.
- [x] Enforce canonical painter order, visibility and opacity centrally; rasterizer contract requires shared transforms to be applied before compositing.
- [x] Add CPU rectangle/ellipse/polygon rasterization with affine transforms; connect optional resvg SVG and Lyon vector-path backends.
- [x] Add an optional in-tree CPU host adapter: bounded raster-image decoding plus registered-font glyph rasterization; the app supplies font bytes explicitly.
- [x] Add scene-level blur, drop-shadow and blend operations; each attempts its optional WebGPU adapter and falls back to CPU reference processing on adapter/device/limit errors.
- [x] Add pixel-level mixed-scene tests for painter order, opacity, visibility and output-size validation; add CPU effect fallback coverage.

**Status:** Stage 3 implementation is complete on `feature/foundation-engines-v2`: ordered scene composition, CPU shapes, optional SVG/vector backends, optional CPU image/font host services, scene-level blur/shadow/blend with GPU acceleration and CPU fallback, and pixel-level tests. Full CI verification is pending.

## Stage 4 — App integration and release acceptance

- [x] Expose stable scene insertion/removal/reordering, selection, transforms and mixed-scene rendering through the `StudioRuntime` app-facing boundary.
- [x] Add a revision-checked scene action gateway shared by interactive canvas clients and AI/automation adapters.
- [x] Add a platform-neutral `SceneCanvasAdapter` over `StudioRuntime` for geometric selection, pan/zoom conversion, transient drag previews, one-shot revisioned commit, cancellation and stale-revision rejection; optional CPU image hit bounds and vector-path hit testing are included.
- [x] Add the first responsive browser editor UI in `web/` with canvas tools, layers, inspector, local project save/open and PNG export.
- [x] Add an optional `wasm-bindgen` facade and typed browser bridge for revision-checked scene operations and native project archives.
- [x] Connect Web editor creation, transforms, geometry, text, fill, layer naming/state, selection, ordering, deletion and native archive save/open to the Rust runtime bridge; keep transient pointer/history state in the browser and reconcile committed edits into `StudioRuntime`.
- [x] Add WebAssembly build and browser-module syntax checks to the Web editor CI workflow.
- [x] Add an Android WebView shell using AndroidX WebViewAssetLoader and stage the same WASM-backed web editor into generated APK assets.
- [x] Add a Tauri 2 desktop shell with a Vite development server and the same web editor as its frontend.
- [x] Add an Android debug-APK CI workflow and document native build requirements and artifact locations.
- [ ] Verify Android APK and desktop bundles compile successfully in CI; install and exercise both on supported devices/OS targets.
- [x] Add browser canvas corner resize handles with pointer and keyboard-arrow control; expose focusable, labelled resize controls and keyboard-operable, labelled layer selection.
- [x] Add a host-provided text-shaping hit-test callback to the runtime canvas adapter, with local-coordinate contract and unit coverage.
- [x] Wire browser pointer capture/move/release/cancel into the WASM-backed `SceneCanvasAdapter`; pass browser-native SVG text/image hit IDs so host glyph and image bounds drive selection. Android and Tauri WebView shells inherit the same event path.
- [x] Strengthen browser acceptance checks so image/text hit tests first change selection away from the target, wait for Rust runtime synchronization, and verify mouse plus emulated touchscreen drags and touch-cancel rollback through the same WASM pointer bridge.
- [ ] Complete native device pointer/touch testing, host-specific text-layout validation and full assistive-technology acceptance.
- [x] Add engine-level conformance coverage for scene save/load, revision-checked selection/transforms, mixed-scene rendering and PNG export.
- [x] Integrate optional tiny-skia antialiased CPU rasterization for geometric scene nodes, with bounded output surfaces and fallback for other node types.
- [ ] Verify the same flows, including failure recovery, end-to-end against the Rust runtime and supported browser/device targets.
- [ ] Complete compatibility, performance, accessibility and release checks.

**Current integration note:** The responsive Web editor and Rust/WASM command bridge are implemented, including runtime-backed browser pointer gestures, host SVG text/image hit testing, and CI coverage for mouse/touch drags plus touch-cancel rollback. The host exposes a DOM runtime-ID readiness marker so browser tests do not mistake a merely rendered object for a Rust-synchronized object. Android and Tauri desktop shell projects now exist and both package the same editor; Android APK CI has been added. Native build verification, browser end-to-end checks, host-specific text shaping hit metrics, full native event/accessibility acceptance and real-device acceptance remain open. The browser editor now has pointer/keyboard resize handles and keyboard-accessible layer selection; its smoke test exercises these controls.

**Finish condition:** Stage 4 is complete only when its end-to-end acceptance checks pass. At that point this four-stage app workstream is considered done; no extra stage is implied.
