# Creative Studio Engine

An independent, cross-platform creative design and editing platform built around a shared document model and a mathematically grounded rendering engine.

## Project direction

Creative Studio targets Web, Android and Desktop. It combines an original core engine with carefully reviewed open-source components. Manual editing and AI-assisted editing will operate on the same document and command system.

The planned 160-tool inventory is a target, not a claim of completed functionality. A tool is counted only when its operation, UI integration, state handling, tests and acceptance checks are complete.

## Current milestone

**Milestone 002 — Expanded mathematical core**

Implemented modules currently include:
- 2D vectors, affine transforms and cubic Bézier base primitives.
- Numerical tolerances, stable quadratic roots, compensated summation and Simpson integration.
- Polygon area, centroid, bounds, convexity, point containment and segment intersection.
- Cubic Bézier subdivision, tight bounds and sampled arc-length estimation.
- sRGB/linear RGB, XYZ D65, CIELAB, HSL and linear-light alpha compositing.
- 3D vectors, homogeneous 4x4 transforms, matrix inversion and quaternion rotation.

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

1. Robust 2D matrix inversion/decomposition and projective homographies.
2. Polygon clipping, Boolean operations and triangulation.
3. Adaptive curve flattening and arc-length parameterization.
4. Image convolution, resampling and colour-profile management.
5. Constraint solving for layout, snapping and smart spacing.
6. Typography metrics and line-layout primitives.
7. Camera/projection mathematics and deeper 3D capabilities.
8. Benchmarks, adversarial numeric tests and reference fixtures.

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
