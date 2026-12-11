# Creative Studio Engine

An independent, cross-platform creative design and editing platform built around a shared document model and a mathematically grounded rendering engine.

## Project direction

Creative Studio is intended for Web, Android, and Desktop. It combines an original core engine with carefully reviewed open-source components. Manual editing and AI-assisted editing will operate on the same document and command system.

The planned tool inventory is a target, not a claim of completed functionality. A tool is counted as implemented only when its operation, UI integration, state handling, tests, and acceptance checks are complete.

## Current milestone

**Milestone 001 — Core foundations**

- Establish a Rust workspace and reusable engine crate.
- Implement foundational 2D mathematics and geometry.
- Define the initial document and command architecture.
- Add automated tests and a benchmark foundation.
- Record architecture and dependency decisions.

## Development

Requires a stable Rust toolchain.

    cargo test
    cargo fmt --check
    cargo clippy --all-targets --all-features -- -D warnings

## Engineering principles

1. Correctness before feature count.
2. Non-destructive, versioned document editing.
3. Deterministic commands with undo/redo.
4. CPU fallback for rendering paths that use GPU acceleration.
5. Explicit validation and tests for every released tool.
6. Dependency and licence review before integrating third-party code.
7. AI must use the same validated command engine as manual editing.

## Status

This repository is at the foundation stage. The roadmap describes intended work; it does not imply that unimplemented systems already exist.
