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

The current GPU implementation accelerates the RGBA compositing primitive only.
The document's shape rasterization, gradients, strokes, shadows, blur and other
scene operations still use the deterministic CPU renderer. A complete GPU scene
renderer and platform surface presentation remain future work.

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
