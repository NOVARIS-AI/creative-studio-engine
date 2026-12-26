# Creative Studio Engine — 208-tool roadmap

The approved product roadmap contains **208 genuine executable operations across 18 categories**. These are operations a designer or an authorized AI agent can invoke. Colours, shapes, palettes, presets, templates, fonts, file formats and other selectable content are not counted as tools.

## Category allocation

| # | Category | Tool operations |
|---:|---|---:|
| 1 | Canvas and navigation | 10 |
| 2 | Selection and transformation | 12 |
| 3 | Shapes and vector geometry | 16 |
| 4 | Drawing and vector paths | 12 |
| 5 | Colour and painting operations | 12 |
| 6 | Image editing | 18 |
| 7 | Effects and compositing | 14 |
| 8 | Layout and design systems | 14 |
| 9 | Layers and components | 12 |
| 10 | Documents and publishing | 12 |
| 11 | Illustration and brushes | 10 |
| 12 | Photo retouching | 10 |
| 13 | AI creation and assistance | 12 |
| 14 | Branding and content operations | 8 |
| 15 | Collaboration and version control | 8 |
| 16 | Automation and workflows | 8 |
| 17 | Accessibility and quality control | 8 |
| 18 | Integration and interoperability | 12 |
| | **Total** | **208** |

The sum is enforced by `src/tool_roadmap.rs` at compile time and covered by tests.

## Implementation status

The existing `src/tool_registry.rs` is an **initial 100-entry implementation tranche**, not the full product target. It currently distinguishes implemented entries from planned entries; the 208-slot roadmap is the authoritative scope. The 100-entry registry must be expanded in controlled batches with stable IDs, typed input/output schemas, validation, permissions, real engine execution and tests before entries are marked implemented.

The roadmap taxonomy does not invent missing tool names. Individual operation IDs are added only when their operation contract is specified and implemented. This avoids treating content items as tools or manufacturing a false 208-entry completion claim.

## Execution requirements

Every executable operation must have:
- A stable namespaced ID and a single documented purpose.
- Typed input and output contracts with bounds and validation.
- Capability checks for document reads/writes, GPU access and external providers.
- Transactional document mutation through the unified runtime, preserving revisions and undo/redo.
- Deterministic unit tests, negative tests and integration tests for its real engine adapter.
- A clear status: planned, implemented, or unavailable because a required backend is not configured.


## Engine-first implementation architecture

The engine layer is established before tool assignment. The 208 operations are grouped under 18 domain engines, one per roadmap category. Each engine owns its domain boundary and declares the existing foundation modules it composes, its maturity, and its operation capacity.

The initial engine layer lives under `src/engines/`:
- Each domain has a separate module and stable engine ID.
- `EngineCatalog` is the canonical discovery and preparation surface.
- `EngineContext` carries document revision, bounded input size and granted capabilities.
- Preparation rejects unknown engines, missing capabilities and oversized inputs.
- Engine capacity totals are checked against the 208-operation roadmap.

**Sequencing rule:** this phase creates the 18 domain-engine foundations and shared engine host. It intentionally does not assign tool IDs or mark the 208 tools executable. The next phase will define each tool's typed contract and attach it to exactly one responsible engine. Engine maturity is explicit: existing primitives are not confused with a complete engine implementation, and AI, collaboration and automation remain backend-dependent until their real services exist.


## 208 contract catalogue and engine dispatch gate

The canonical `src/tool_contracts.rs` catalogue defines all 208 stable operation IDs and assigns every operation to exactly one of the 18 domain engines. Each contract declares a domain-specific typed input payload family, output payload family, required capability and implementation status. Tests enforce unique IDs, the exact 208 count, engine ownership and per-engine capacity matching.

The domain-engine trait exposes a shared `prepare_tool` entry point. `EngineCatalog::prepare_tool` checks the requested engine, contract ID, single-engine ownership, implementation status, required capability and input budget. Unknown, misrouted and still-planned operations are rejected before execution. The `EngineContext` capability slice now uses a normal borrow lifetime rather than requiring a static array.

**Honest implementation boundary:** all 208 contracts are defined and assigned, but they remain `Planned` until each operation has its field-level request/response schema, real engine executor, validation, permissions and tests. The existing 100-entry registry and its already implemented subset remain intact; they are not silently re-labelled as 208 working tools.


## Stage 3 — operational domain-engine foundations

The 18 engine modules now expose concrete, deterministic operations where the repository already has a local implementation:

- **Canvas/navigation:** validated pan, anchor-preserving zoom, viewport assignment and bounds fitting.
- **Selection/transformation:** selection filtering, selection bounds and atomic editor-state transforms.
- **Shapes/vector geometry:** convex hull, convex clipping and simple-polygon triangulation.
- **Drawing/vector paths:** path validation and adaptive flattening.
- **Colour/painting and effects/compositing:** perceptual colour differences, validated pixel blending, stroke/shadow validation.
- **Image editing and photo retouching:** crop, resize, convolution, Sobel edge magnitude, box blur and sharpen.
- **Layout/design systems:** linear constraint solving and deterministic even distribution.
- **Layers/components:** safe tree insertion, reparenting, inherited state and validated opacity.
- **Documents/publishing:** document validation and deterministic SVG export.
- **Illustration/brushes:** adaptive Bezier stroke flattening and stroke hit testing.
- **Branding/content and accessibility:** palette validation, WCAG contrast classification and alt-text checks.
- **Collaboration/version control:** document snapshot comparison and restoration.
- **Automation/workflows:** deterministic dependency ordering with missing-dependency and cycle rejection.
- **AI creation assistance:** provider-neutral request/result validation; actual generation still requires a connected model backend.
- **Integration/interoperability:** plugin manifest validation only; third-party plugin loading/execution remains outside this local foundation.

These are engine-level capabilities, not a declaration that every similarly named operation in the 208 catalogue is live. The 208 tool contracts remain Planned until each individual tool has its own field-level contract, permission mapping, runtime dispatcher and tests. No external AI, plugin, collaboration server or scheduler is simulated.


## Stage 4 — first executable tool tranche

The new `src/engines/dispatch.rs` is the permission-aware execution boundary for stable catalogue IDs. It accepts typed Rust payloads, verifies the engine owner and contract status through `EngineCatalog::prepare_tool`, checks the caller's capability grants and input budget, and rejects payload/ID mismatches before dispatch.

**23 of 208 operations are now marked Implemented** and routed to real domain-engine operations: four viewport controls; selection and movement; geometry measurement; pen-path validation/creation; CIEDE2000 colour difference; image crop, resize and convolution; full-raster blend modes; object distribution; layer create/reparent/visibility; document validation and SVG export; version comparison; WCAG contrast and alt-text checks; and plugin-manifest validation.

The remaining **185 operations stay Planned**. This is intentional: the engine dispatcher is not yet the full public StudioRuntime/API integration, and external AI generation, plugin execution, live collaboration transport and scheduled job execution still need their real backends. Each remaining tool will be promoted only after its own typed fields, permission mapping, executor and tests are complete.


## Stage 5 — StudioRuntime engine gateway

`StudioRuntime::dispatch_engine_operation` now exposes the typed 18-engine dispatcher through the main runtime boundary. It checks that the adapter's document revision matches the current runtime revision before dispatch, then delegates to the engine catalogue's ownership, implementation-status, capability and input-budget checks.

This is an integration gateway for typed engine adapters. The operation payload remains an explicit typed input supplied by the caller; editor mutations that affect the authoritative document must continue through the runtime's transactional edit APIs so document history, spatial indexing and revision tracking stay coherent. The first gateway tests cover successful viewport dispatch and stale-revision rejection.

The typed dispatcher is reachable from StudioRuntime; this does **not** mean every implemented operation is mapped to authoritative runtime-owned document state or exposed through a network API. That is the next integration boundary. Current catalogue status is 31 Implemented and 177 Planned.


## Stage 6 — second executable selection/navigation tranche

The verified dispatcher now includes eight additional operations beyond the first 23:
- Selection set operations: add to selection, remove from selection, toggle selection, select all and marquee selection.
- Canvas centering and navigation to a specific object.
- Selection by geometry type (rectangle, ellipse or polygon).

Each operation has a stable contract, explicit capability gate, typed dispatcher variant and execution tests. The canonical catalogue now reports **31 Implemented / 177 Planned / 0 BackendRequired** out of 208. The catalogue count assertion is updated to match. These operations currently act on explicitly supplied typed editor/view adapters; full authoritative StudioRuntime-owned mutation routing and the public API remain separate integration work.


## Stage 7 — selection transforms

Two additional selection tools now have concrete executors: rotation around the selected objects' aggregate bounds centre, and horizontal/vertical flipping around that same centre. Both validate their inputs, use the existing affine transform pipeline, preserve the selected object set and have dispatcher-level tests. The catalogue now reports **33 Implemented / 175 Planned / 0 BackendRequired**.

## Stage 8 — validated vector shape creation

Four catalogue operations now have typed, permission-gated dispatcher paths and deterministic tests:
- `shapes_vector_geometry.create_rectangle`
- `shapes_vector_geometry.create_ellipse`
- `shapes_vector_geometry.create_polygon`
- `shapes_vector_geometry.create_star`

The shape engine validates finite coordinates, positive ellipse dimensions, non-degenerate polygon area and simple-polygon triangulability. Star generation bounds the point count and validates both radii before producing a polygon. The separate line-segment constructor is available as an engine primitive but is not counted as a live catalogue tool because the current document geometry model does not yet represent open line geometry.

Catalogue status after this tranche: **37 Implemented / 171 Planned / 0 BackendRequired**.

## Stage 9 — selection-aware viewport fitting

`canvas_navigation.fit_selection` now resolves the editor's current selection bounds and fits those bounds into the requested viewport using the same finite-input and padding validation as Fit Canvas. The operation has a typed dispatcher variant, remains read-only at the capability boundary, and rejects empty selections or invalid viewport geometry. Catalogue status: **38 Implemented / 170 Planned / 0 BackendRequired**. The next planned tranche remains subject to real typed dispatch and tests; no batch status promotion is used.


## Stage 10 — lasso selection and selection resizing

Two more selection operations now have validated typed dispatch:
- `selection_transformation.lasso_select` selects objects whose world-bounds centres fall inside a finite, non-degenerate lasso polygon. The centre-based hit rule is explicit and deterministic.
- `selection_transformation.resize_selection` scales the selected group around its aggregate centre to the requested positive width and height, rejecting non-finite or degenerate inputs.

Both operations require write capability and have dispatcher-level tests. Catalogue status: **40 Implemented / 168 Planned / 0 BackendRequired**.


## Stage 11 — raster rotation and flipping

Two image-editing operations now have complete typed execution paths:
- `image_editing.rotate_image` rotates an RGBA raster by zero to three clockwise quarter-turns, swaps dimensions for odd quarter-turn counts, and preserves exact pixel bytes.
- `image_editing.flip_image` mirrors a raster horizontally or vertically without resampling.

Both operations require resource-write capability, reject mismatched operation payloads through the dispatcher, and have pixel-level engine tests plus permission-gated dispatcher tests. Catalogue status: **42 Implemented / 166 Planned / 0 BackendRequired**.


## Stage 12 — frequency-domain and morphology image tools

Two image-processing contracts now have concrete, bounded execution paths:
- `image_editing.run_image_fft` performs a separable 2D radix-2 FFT or inverse FFT over caller-provided real and imaginary planes. It validates matching sample counts, power-of-two dimensions through the FFT kernel, maximum dimensions of 4096, and a one-million-sample execution ceiling.
- `image_editing.apply_morphology` performs rectangular grayscale dilation (maximum filter) or erosion (minimum filter) on a validated finite grayscale plane. Kernel radii are capped at 64 pixels per axis.

Both operations route through the image-editing engine and typed dispatcher, require resource-write capability, reject invalid dimensions/inputs, and have dispatcher tests. Catalogue status: **44 Implemented / 164 Planned / 0 BackendRequired**.


## Stage 13 — raster resampling and colour conversion

Two further tools now have executable typed paths:
- `image_editing.resample_image` performs nearest-neighbour RGBA resampling, preserving exact source pixel values without interpolation. The existing `resize_image` remains the bilinear interpolation path.
- `colour_painting.convert_colour_space` converts finite XYZ D65 input values to linear sRGB using the existing colour-science matrix. Out-of-gamut results are retained rather than silently clipped.

Both operations are dispatched through their owning domain engines, require the relevant write capability, and have dispatcher tests. Catalogue status: **46 Implemented / 162 Planned / 0 BackendRequired**.


## Verified implementation tranche — 59 of 208

The typed engine catalogue currently marks 59 contracts implemented and 149 planned. The latest ten-tool tranche adds:
- Vector paths: freehand path construction, path reversal, path smoothing, path simplification and contour splitting.
- Image editing: luminance-derived alpha masks, bounded sharpening, median denoising, input/output level adjustment and piecewise tone curves.

Each operation has a stable contract ID, typed dispatch variant, capability gate through the catalogue, and focused engine/dispatcher tests. The current CI run caught formatting differences before tests and Clippy could execute; these ten operations are implemented but not yet CI-verified.


## Stage 14 — layer management tranche

Five additional layer operations now have typed engine methods, catalogue permission checks and dispatcher coverage: rename a layer (with non-empty bounded names), delete a leaf layer without orphaning descendants, reorder a layer within its current sibling list, set lock state, and set local opacity with the existing 0–1 validation. The dispatcher test exercises all five operations and verifies tree integrity after deletion. Catalogue status: **64 Implemented / 144 Planned / 0 BackendRequired**. The earlier formatting failure still needs resolution before this tranche can be CI-verified.


## Stage 15 — canvas, effects, retouching, path editing and accessibility

A further fourteen catalogue operations have typed executors and dispatcher tests:
- Canvas display: toggle rulers, guides and grid state.
- Effects: bounded Gaussian blur and directional motion blur using validated convolution kernels.
- Photo retouching: median noise reduction, bounded white-balance channel adjustment, and localized dodge/burn exposure brushes.
- Vector paths: join validated paths, edit an anchor endpoint, and edit cubic Bézier control handles.
- Accessibility: identify objects fully outside the canvas and objects whose bounds overflow the canvas.

The implementations use deterministic local CPU operations; they do not claim AI background removal, model-based retouching, or a connected rendering service. Catalogue status: **78 Implemented / 130 Planned / 0 BackendRequired**. Full CI verification is still pending because the earlier Rust formatting gate failed before tests and Clippy ran.

The formatting diffs reported by the latest CI run have been applied to the affected Rust files. A fresh CI run is required to confirm the formatter gate and proceed to tests and Clippy.
