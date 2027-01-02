# Foundation Engines v2

This milestone adds reusable, tested primitives. The product roadmap is 208 genuine tools across 18 categories; the current 100-entry registry is only an initial tranche, not the complete target.

| Module | Delivered capability | Remaining boundary |
|---|---|---|
| vector_path | Validated move/line/cubic/close paths and adaptive Bézier flattening | Boolean path ops, offsets, fill tessellation |
| spatial_index | Immutable packed BVH with point and rectangle queries | Incremental updates and editor hit-test integration |
| image_pipeline | RGBA storage, crop, linear-light premultiplied resize, convolution, Sobel magnitude | Codecs, ICC transforms, denoising, AI segmentation |
| layout_solver | Weighted projection for linear equalities and inequalities with residual reporting | General LP/QP, priorities and conflict explanations |
| animation | Scalar keyframe tracks with deterministic easing | Multi-track clips, timeline UI and rendering |
| text_layout | Wrapping and positioning of pre-shaped glyph runs | Font parsing, shaping, bidi and hyphenation |
| document_tree | Nested layer hierarchy, cycle-safe reparenting and inherited visibility/lock/opacity | Persistence, resource graph and collaboration |

## Additional work required

1. Robust polygon Boolean operations with holes and filtered predicates.
2. Incremental spatial-index updates and document/editor integration.
3. Image codecs, mipmaps, Lanczos, denoising, ICC/OCIO colour management and GPU filters.
4. General constraint graph solving, responsive layout policies and conflict diagnostics.
5. Font loading, Unicode shaping, bidi, hyphenation and paragraph composition.
6. Document resource ownership, serialization, schema migration, autosave and recovery.
7. GPU scene residency, batching, per-object effect integration and broader CPU/GPU conformance.
8. Multi-track animation, clip editing and deterministic video export.
9. SVG/PDF import/export and print preflight.
10. AI inference adapters and a permissioned executable tool runtime.
11. Collaboration protocol, presence and conflict recovery.
12. Web, Android and desktop canvas/input integration and accessibility.

All numerical inputs are validated. Solvers expose residuals and convergence rather than claiming success for unsatisfied constraints. GPU output must remain checked against the CPU reference renderer.

## Initial test coverage

- Adaptive path flattening preserves endpoints and rejects invalid command ordering.
- BVH queries filter candidates for point and rectangle intersections.
- RGBA crop/resize preserves dimensions and constant opaque colour; Sobel emits one magnitude per pixel.
- Constraint solving reports convergence and rejects invalid dimensions.
- Animation samples interpolation and clamps outside the keyframe interval.
- Text layout wraps pre-shaped glyphs and computes aligned positions.
- Layer hierarchy checks inherited state and prevents ancestor cycles.

## Additional engines added in the follow-up batch

| Module | Delivered capability | Remaining boundary |
|---|---|---|
| `resource_store` | Typed in-memory resource records, byte-budget enforcement, revision-checked replacement and removal | Disk persistence, content hashing, codecs and garbage collection |
| `svg_export` | Deterministic SVG export for document rectangles, ellipses and polygons, including affine transforms, opacity and XML escaping | SVG import, gradients, strokes, filters, embedded raster resources and PDF |
| `document_history` | Immutable document snapshots, redo-branch truncation and structural version diffs | Durable storage, merge semantics and multi-user collaboration |

The AI layer remains an adapter boundary rather than a built-in model: actual image generation, segmentation, inpainting and design reasoning require selected inference providers/models and explicit resource/permission handling.

## Unified runtime milestone

The `runtime` module now coordinates the authoritative editor document, registry-checked typed dispatch, the spatial BVH, inherited layer state, CPU rendering, undo/redo and document snapshots. It rebuilds the derived spatial index after committed document mutations and applies inherited layer visibility/opacity to a temporary render view. The dispatcher rejects unknown, planned and mismatched tool/action combinations.

This is the first integrated execution slice, not a completed 208-tool runtime. Only registry operations explicitly mapped by `RuntimeAction` are dispatchable through this boundary. Image, layout, text shaping, animation, GPU, AI and publishing subsystems still need their own typed operation adapters and end-to-end tests.


## Typed tool execution layer

The new `tool_execution` module adds a typed adapter boundary for deterministic operations. It resolves stable registry IDs, rejects unknown/planned/mismatched tools, enforces explicit execution capabilities and input-element budgets, and returns typed outputs. It currently dispatches:
- Adaptive vector-path flattening.
- CIE76 and CIEDE2000 colour difference.
- Font metric scaling and shaped-glyph line breaking.
- Single-channel image convolution and bilinear resampling.
- Even layout distribution and guide/grid snapping.
- Transformed object bounds inspection.

Document mutations remain in `StudioRuntime` so adapters cannot bypass transactional edits, revision tracking or undo/redo. GPU and external-provider capabilities are represented but are not granted by the default policy. This is a real executable subset, not a claim that all 208 tools are wired; remaining registry entries need operation-specific adapters and integration tests.

 
## Per-object GPU shadow integration

With `wgpu-backend` enabled, `render_pipeline::render_project_with_gpu_shadows` isolates objects in the same inherited layer order as the CPU renderer and applies the WebGPU drop-shadow compositor to each object that has a shadow style. If adapter creation, dispatch, or readback fails for an object, that object is rendered through the CPU reference path instead. Non-normal blend modes remain on the full CPU path because they depend on the accumulated backdrop; this avoids changing blend semantics. Other object effects continue to use the established CPU raster primitives. The public `RenderTarget::composite_over` helper supports deterministic straight-alpha layer composition and validates matching dimensions.


## GPU blur and blend integration

With `wgpu-backend`, `GpuBlurCompositor` performs a two-pass separable Gaussian blur over premultiplied linear-light RGBA. `render_project_with_gpu_blurs` applies it per object while preserving layer order; on dispatch, allocation, or readback failure it falls back to the complete CPU render. `GpuBlendCompositor` is integrated by `render_project_with_gpu_blends`, which composites each non-normal object blend against the current accumulated backdrop. The blend shader uses the same encoded-channel blend equations as the CPU reference and converts at the GPU boundary, so the two paths share the same expected output. GPU shadows remain a separate selectable path. Requests combining unsupported GPU effects use the CPU renderer rather than silently dropping effects.
