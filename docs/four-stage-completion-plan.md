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

- Render every scene-node kind through one ordered pipeline.
- Apply each node's shared transform and visual state consistently.
- Resolve raster/SVG resources, shape geometry, vector paths and host-shaped text.
- Preserve CPU reference rendering and optional GPU acceleration with full CPU fallback.
- Add pixel-level conformance tests for mixed scenes and effects.

## Stage 4 — App integration and release acceptance

- Expose stable scene operations and rendering through the app-facing runtime boundary.
- Connect the app canvas/editor adapters to the same scene state used by automation and AI commands.
- Verify save/load, editing, selection, rendering, export and failure recovery end-to-end.
- Complete compatibility, performance, accessibility and release checks.

**Finish condition:** Stage 4 is complete only when its end-to-end acceptance checks pass. At that point this four-stage app workstream is considered done; no extra stage is implied.
