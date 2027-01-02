# Creative Studio Engine

An independent, cross-platform creative design and editing platform built around a shared document model and a mathematically grounded rendering engine.

## Project direction

Creative Studio targets Web, Android and Desktop. It combines an original core engine with carefully reviewed open-source components. Manual editing and AI-assisted editing will operate on the same document and command system.

The planned 160-tool inventory is a target, not a claim of completed functionality. A tool is counted only when its operation, UI integration, state handling, tests and acceptance checks are complete.

## Current milestone

**Foundation, editor and rendering milestones — implemented core**

The repository has progressed from the initial maths plan into a tested headless editor and a concrete CPU/WebGPU rendering engine.

Implemented mathematical systems include:
- 2D vectors, affine/projective transforms, homography fitting and matrix inversion.
- Robust computational geometry: convex hulls, clipping, triangulation, orientation, point classification and segment intersections.
- Calculus, Newton root finding, adaptive integration, automatic differentiation and numerical optimisation.
- Image convolution, bilinear resampling, 1D/2D FFT and grayscale morphology.
- Colour-space conversion, linear-light alpha compositing, CIE76 and CIEDE2000 colour difference.
- Typography metrics, baseline and line-layout primitives.
- 3D vectors, matrices, quaternion rotations, camera look-at and projection transforms.

Additional foundation engines delivered in the second-stage milestone:
- Adaptive vector-path validation and Bézier flattening.
- Immutable BVH spatial queries for point and rectangle selection.
- Multi-channel RGBA crop, linear-light premultiplied resize, convolution and Sobel edge magnitude.
- Weighted linear constraint projection with explicit residual/convergence reporting.
- Scalar keyframe animation with deterministic easing.
- Line wrapping and positioning for pre-shaped glyph runs (font shaping remains a host integration).
- Hierarchical layers/groups with inherited state and cycle-safe reparenting.
- Bounded typed resource storage with revision-checked replacement.
- SVG export for document rectangles, ellipses and polygons with transforms and XML escaping.
- In-memory document snapshots and structural version diffs.

See [Foundation Engines v2](docs/engine-foundations-v2.md) for exact boundaries and remaining work. These additions are reusable engine foundations, not a claim that every corresponding user-facing tool is fully integrated.

Implemented editing and rendering systems include:
- A headless document/object model with stable IDs, transforms, visibility, locking, bounds and hit testing.
- Atomic edit commands, batch transforms, undo/redo, selection and grid/alignment snapping.
- A platform-neutral canvas interaction controller for pan/zoom, selection, drag, resize, rotation, preview and cancellation.
- A deterministic CPU raster renderer for rectangles, ellipses, polygons, gradients, opacity, antialiasing, strokes, Bézier paths, shadows, blur and blend modes.
- A concrete optional WebGPU backend with GPU compositing, triangle-based document rasterization, transformed shapes, tessellated polygons/ellipses, gradients, strokes and multisample coverage.
- Standalone GPU Gaussian blur, seven GPU blend modes and a three-pass GPU drop-shadow compositor.

See [the mathematical foundation](docs/mathematical-foundation.md) for the broader research and implementation programme. The document distinguishes implemented code from future work.

## GPU compute backend

The optional `wgpu-backend` feature provides a concrete WebGPU compute device and
source-over compositing pipeline. It requests a high-performance adapter and then
tries a fallback/software adapter, validates image dimensions and premultiplied
RGBA inputs, dispatches the WGSL kernel, and reads the RGBA32F result back.

    cargo test --all-targets --all-features
    cargo run --features wgpu-backend --example gpu_composite

The backend now also includes a first GPU-native primitive rasterizer for
axis-aligned rectangles and ellipses. It composites ordered shapes in linear-light,
premultiplied RGBA, initializes from a supplied background, and reads the result
back into the engine's `RenderTarget`.

Example API (inside a program built with `wgpu-backend`):

    let gpu = WgpuCompositor::new_blocking()?;
    let frame = gpu.rasterize_primitives(
        640,
        480,
        Rgba { r: 1.0, g: 1.0, b: 1.0, a: 1.0 },
        &[
            GpuPrimitive::rectangle([40.0, 40.0, 300.0, 220.0], [0.1, 0.4, 0.9, 1.0]),
            GpuPrimitive::ellipse([180.0, 100.0, 420.0, 340.0], [0.9, 0.2, 0.3, 0.8]),
        ],
    )?;

The triangle scene path now also supports transformed rectangles, tessellated
ellipses, simple concave polygons (ear-clipped), local linear-gradient vertex
colour interpolation, multisample antialiasing, object opacity, object outline
strokes and flattened Bézier-path strokes. It converts scene geometry into a
triangle list, then performs coverage, interpolation and source-over compositing
in the GPU compute shader.

The GPU scene API is intentionally named `render_document_basic` because it
does not yet replace every CPU renderer feature. Per-object shadows, blur and
non-normal blend modes are explicitly rejected with `UnsupportedEffect`
rather than silently ignored. The CPU renderer remains the complete reference
path for those effects, including text/image resources and advanced stroke joins.
The WebGPU compositor implements the shared `GpuRenderBackend`
contract, so hosts can use the existing `render_with_fallback` policy: try the
GPU when its capabilities fit, then fall back to the deterministic CPU renderer
if GPU submission fails. A hardware-conditional CPU/GPU parity test covers the
solid axis-aligned document path. The current GPU triangle path still uses
CPU-side geometry preparation and readback; native Web/Android/Desktop surface
presentation and a persistent GPU-resident scene graph remain future integration
work.


## 100-tool registry

The engine now exposes a canonical, stable-ID catalogue through `tool_registry`.
The registry contains exactly 100 entries across canvas, shapes, paths, colour,
typography, image, effects, layout, document, AI and automation categories.

The catalogue distinguishes executable capabilities from roadmap entries:
- `ToolStatus::Implemented` entries carry an operation key and refer to an existing engine capability.
- `ToolStatus::Planned` entries have no operation key and must not be presented as callable tools.
- `find_tool`, `tools_in_category`, `implemented_tools` and `registry_counts`
  provide lookup, discovery and readiness reporting.

Example:

    use creative_studio_engine::tool_registry::{
        find_tool, registry_counts, ToolStatus, TOOL_REGISTRY,
    };

    let tool = find_tool("effect.gpu_shadow").expect("known tool");
    assert_eq!(tool.status, ToolStatus::Implemented);
    let (total, implemented, planned) = registry_counts();

The complete category-by-category catalogue is documented in [docs/100-tool-registry.md](docs/100-tool-registry.md). The registry is metadata and discovery infrastructure, not a claim that all 100 operations are complete. Planned entries become callable only after their engine
operation, validation, UI/API integration and acceptance tests are delivered.

## 208-operation engine contract catalogue

The canonical domain-engine catalogue contains 208 stable operation contracts across 18 engines. The current verified Rust dispatcher has 78 executable contracts; the remaining 130 are explicitly planned and rejected by runtime dispatch. Catalogue tests check unique IDs, engine ownership, per-engine capacity, and that every implemented contract has a concrete dispatcher arm while planned contracts do not.

The separate 100-entry discovery registry is a UI-facing catalogue and is not a replacement for the 208-operation engine contract system. Neither catalogue entry count is a claim that all tools are integrated into a finished end-user editor.

## Versioned project documents

The document runtime supports nested layer/group trees, object-to-layer assignments and bounded embedded resources. Projects can be saved and restored through `StudioRuntime::save_project()` and `StudioRuntime::load_project(bytes)`. The version 1 `NVCSAR01` format is specified in [docs/project-archive-format.md](docs/project-archive-format.md).

## Open-source integration strategy

The engine uses reviewed external components through optional adapters rather than importing entire editor applications. The candidate shortlist, license checks, integration order and acceptance gates are documented in [Open-source integration plan](docs/open-source-integration-plan.md). In particular, GPL-3.0-only editor code is not copied into this MIT-licensed repository.

## Optional open-source renderer adapters

The engine now has two opt-in integrations that preserve the native document and path models:

- `resvg-backend`: bounded SVG-to-RGBA rasterization through `svg_raster::rasterize_svg`. Source is capped at 16 MiB, output at 16 megapixels and 8,192 pixels per edge. External resource loading and SVGZ decoding are disabled. SVG text/font loading is not included in this lean adapter; convert text to paths until a host font resolver is supplied.
- `lyon-backend`: indexed triangle meshes from existing `VectorPath` values through `lyon_tessellation::tessellate_fill` and `tessellate_stroke`.

The default build remains dependency-light. Run the optional adapter tests with:

    cargo test --all-targets --features open-source-renderers

The adapters are not yet the default document renderer. The CPU renderer remains the reference path until feature-enabled CI and visual conformance checks pass. See [third-party notices](THIRD_PARTY_NOTICES.md) and the [integration plan](docs/open-source-integration-plan.md).

## Development

Requires a stable Rust toolchain.

    cargo test --all-targets
    cargo fmt --all -- --check
    cargo clippy --all-targets --all-features -- -D warnings

## Engineering principles

1. Correctness before feature count.
2. Non-destructive, versioned document editing.
3. Deterministic commands with undo/redo.
4. CPU reference implementations and GPU fallback.
5. Explicit validation and tests for every released tool.
6. Dependency and licence review before integrating third-party code.
7. AI must use the same validated command engine as manual editing.
8. Numeric conventions, precision limits and colour-space assumptions must be explicit.

## Next milestones

1. Integrate standalone GPU shadows, blur and blend operations into per-object document rendering, preserving explicit CPU fallback and CPU/GPU conformance.
2. Improve GPU stroke join/cap parity and broaden document-rendering conformance fixtures.
3. Add GPU-resident scene buffers, caching and batching to reduce CPU preparation and readback overhead.
4. Connect the engine to real Web, Android and Desktop canvas surfaces and input events.
5. Extend the document model with groups/layers, persistence, serialization and resource management.
6. Add text and image resource pipelines, shaping integration and colour-profile handling.
7. Expand layout constraints, smart spacing and design-specific operations.
8. Add performance benchmarks, adversarial numeric tests and cross-device reference fixtures.

## Status

This repository is in active foundation development. The roadmap describes intended work; it does not imply that unimplemented systems already exist.


### GPU blend-mode compositing
- Added a standalone WebGPU blend compositor for Normal, Multiply, Screen, Overlay, Darken, Lighten and Difference.
- Uses linear-light premultiplied RGBA32F, transparent-pixel-safe channel recovery, and checked dispatch/storage limits.
- This render-target operation is separate from per-object document blend-mode integration.

### GPU image filtering
- Added a separable two-pass Gaussian blur compute pipeline for existing render targets, operating in linear-light premultiplied RGBA to avoid transparent-edge colour fringes.
- The filter validates sigma and GPU buffer limits, clamps samples at image edges, and preserves the source unchanged for a zero-radius request.
- Document-level blur effects are not yet routed through this standalone filter.


### Standalone GPU drop-shadow compositor
- Added a three-pass WebGPU drop-shadow pipeline: horizontal alpha-mask blur, vertical alpha-mask blur, and final foreground/shadow/destination composition.
- Supports shadow colour, opacity, pixel offset and Gaussian sigma up to 8 px; the original foreground is composited above the shadow.
- Uses linear-light premultiplied RGBA32F for colour compositing, transparent-outside image bounds for the shadow mask, and checked dispatch/storage-buffer limits.
- This is a standalone render-target operation. Per-object shadows are still explicitly unsupported by GPU document rendering until scene integration is completed.


## Project-aware rendering

The `render_pipeline` module connects a validated `ProjectArchive` to the deterministic CPU renderer. It applies nested layer visibility and opacity, honours layer stacking and produces tightly packed straight-alpha RGBA output via `render_project_rgba`.


## Imported SVG and editable vector rendering

The optional `resvg-backend` and `lyon-backend` adapters can now be composed directly into the project CPU render target through `asset_render::render_project_with_assets`. Supply ordered `ProjectAsset::Svg` entries for bounded, self-contained SVG bytes and `ProjectAsset::VectorPath` entries for editable `VectorPath` geometry. SVG placements use document-pixel origin/size and opacity; vector paths use an affine transform, optional fill/stroke, opacity, and Lyon tessellation tolerance. Assets are composited in slice order after the document's layer-aware objects. Enable `resvg-backend` for SVG, `lyon-backend` for vector paths, or `open-source-renderers` for both. The SVG adapter does not fetch external resources; SVG text should be converted to paths until a host font resolver is provided.


### Persistent asset placement

Project archives now use format v2 to preserve ordered SVG placements and editable vector paths. SVG assets reference embedded `image/svg+xml` vector-image resources in the archive's bounded resource store; paths preserve their commands, affine transform, fill/stroke, opacity and tessellation tolerance. Use `asset_render::render_archived_project` to render the saved placements directly. Version 1 archives remain readable and load with an empty placed-assets list.

 
### Unified GPU project rendering

The optional `wgpu-backend` now exposes `render_pipeline::render_project_with_gpu_effects`, a single project-level composition path for Gaussian blur, drop shadows and backdrop-aware blend modes. Each visible object is rendered into an isolated transparent layer in authoritative layer order; blur is applied first, shadow generation/composition second, and the selected blend mode is evaluated against the accumulated backdrop last. GPU errors trigger a complete deterministic CPU reference render rather than exposing a partially rendered frame.

For saved projects with embedded SVG and editable vector placements, use `asset_render::render_archived_project_with_gpu_effects`. It runs the same unified document pipeline and then composites persisted SVG/vector assets in archive order. SVG and Lyon adapters remain independently optional, and missing adapters report explicit asset-render errors. Existing focused GPU entry points remain available for hosts that only need blur, shadows or blending individually.

The unified pipeline is a headless render-target API; native Web/Android/Desktop surface presentation, persistent GPU-resident scene caching and batching remain future host-integration work.


## Unified scene foundation

The new `scene` module defines a shared stable-ID model for image, text, shape, SVG and editable vector-path nodes. Every node carries the same affine transform, visibility, lock and opacity state; scene order is bottom-to-top painter order. This is the Stage 1 data-model foundation, not yet a claim that all node kinds are persisted or rendered by the unified pipeline. See [the four-stage completion plan](docs/four-stage-completion-plan.md).


## Unified mixed-scene runtime

StudioRuntime owns a first-class mixed scene in addition to the legacy document/layer model. Canvas adapters and AI/automation callers should use the same revision-checked `execute_scene_action(expected_revision, action)` boundary for scene insertion, selection, transforms, visibility/lock/opacity changes, reordering and removal. `render_mixed_scene` sends that authoritative scene through the ordered compositor; with `cpu-scene-render`, `render_mixed_scene_cpu` and `export_mixed_scene_png` provide the in-tree CPU image/font path and PNG output.

Enable the CPU image/font adapter with:

    cargo test --all-targets --features cpu-scene-render

The host registers font bytes explicitly through `CpuSceneHostServices::register_font`; the engine does not download fonts or resolve external files. Font shaping for complex scripts remains a host responsibility. GPU scene effects are exposed by `scene_effects` and use CPU reference fallbacks when WebGPU is absent or rejects a workload.


## Optional antialiased CPU scene backend

The optional `tiny-skia-scene-render` feature provides an antialiased CPU rasterizer for first-class scene rectangles, ellipses and polygons. It applies the scene transform before rasterization, enforces a 16-megapixel surface limit, and converts tiny-skia's premultiplied output to the engine's straight-alpha `RenderTarget`. Image, text, SVG and editable vector nodes continue through the existing built-in/host adapters.

    cargo test --all-targets --features tiny-skia-scene-render

The backend remains opt-in; the built-in CPU renderer is still the reference fallback. See [third-party notices](THIRD_PARTY_NOTICES.md) and the [open-source integration plan](docs/open-source-integration-plan.md). Cosmic-text has been reviewed as a future multilingual shaping option but is not yet wired into the runtime.


## Creative Studio Web editor

A responsive, static browser editor now lives in [`web/`](web/). Open [`web/index.html`](web/index.html) or serve the directory with `python -m http.server 8080 --directory web`. It includes shape/text/image placement, layer controls, object properties, undo/redo, project JSON import/export and PNG export. The app can be installed as a PWA on supported Android and desktop browsers.

**Integration boundary:** this browser editor slice currently uses its own local SVG document state. It is not yet connected to Rust `StudioRuntime` or `SceneCanvasAdapter`; the WASM/host bridge and end-to-end runtime conformance remain Stage 4 acceptance work. Do not treat the local editor state as engine-authoritative.
