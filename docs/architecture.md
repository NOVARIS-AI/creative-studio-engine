# Architecture and engineering plan

## Product boundary

Creative Studio is a cross-platform design editor and engine, not merely a toolbar collection. Web, Android, and Desktop clients will share a versioned document format and the same editing semantics.

## Core layers

1. Mathematics and geometry: vectors, matrices, coordinate spaces, curves, bounds, intersections, numerical tolerances.
2. Document model: stable object identifiers, scene graph, layers, groups, text/vector/image objects, resources, effects, animation, and export settings.
3. Command system: validated operations, transactions, undo/redo, deterministic replay, and conflict-aware document updates.
4. Rendering: resource resolution, geometry, text shaping, rasterization, effects, compositing, and presentation. CPU fallback remains available when GPU features are unavailable.
5. Platform clients: shared engine semantics exposed to Web, Android, and Desktop.
6. Creative intelligence: natural-language intent translated into validated engine commands. AI and manual controls must edit the same document state.

## Initial mathematical conventions

- 2D points and vectors use f64 in the foundational CPU math layer.
- Affine transforms use 3x3 homogeneous matrices.
- Matrix composition is explicit: A * B applies B first, then A.
- Rectangles are axis-aligned and use inclusive edge containment.
- Public constructors reject non-finite or invalid geometry where applicable.

## Rendering strategy

Use CPU implementations as the correctness reference. Add GPU acceleration only behind tested interfaces, with a CPU fallback and visual regression fixtures. Candidate libraries require licence, maintenance, platform, and performance review before adoption.

## Document and command invariants

- Every persistent object has a stable ID.
- Edits are represented as validated commands.
- A command either commits completely or leaves the document unchanged.
- Undo reverses committed commands; redo reapplies them.
- AI-generated edits pass the same validation and execution path as manual edits.
- Rendered previews are derived artifacts, not the only copy of editable source data.

## Quality gates

Each feature needs unit tests, integration tests where it crosses subsystem boundaries, visual regression tests for rendering, and end-to-end acceptance checks in supported clients. Tool-count targets do not override correctness or accessibility.

## Milestones

1. Core foundations: Rust crate, math, geometry, document primitives, command history, tests, benchmarks.
2. Document and rendering: scene graph, vector/raster resources, layers, CPU renderer, compositing.
3. Editing systems: selection, transforms, typography, colour, effects, layout, undo/redo.
4. Tool expansion: implement and verify the planned 160-tool inventory in coherent groups.
5. Creative intelligence: planning, validation, execution, and result verification.
6. Clients: Web, Android, Desktop, sharing one document and command model.
7. Services: uploads, project storage, collaboration, publishing, and background processing.
8. Release validation: performance, compatibility, accessibility, security, and export fidelity.

## Dependency policy

Third-party components are candidates, not automatic dependencies. Review licence compatibility, security posture, maintenance activity, platform support, API stability, and measurable benefit before integration. Keep core document semantics and critical editing behavior under this project's control.


## Versioned document persistence and nested groups

The document runtime now treats the nested layer tree, object assignments and bounded resource store as part of the editable project state. Nodes with children act as groups; group deletion removes the subtree atomically and clears assignments into that subtree. Tree validation is iterative and depth-bounded so malformed deeply nested archives cannot exhaust the call stack.

Projects use the versioned `NVCSAR01` binary archive described in [project archive format](project-archive-format.md). The archive stores document objects in stacking order, stable layer/group IDs and child order, root order, object-to-layer assignments, resource metadata and embedded resource bytes. Loading validates IDs, geometry, transforms, layer edges, references and resource budgets before rebuilding derived runtime indexes.

Version 1 deliberately does not serialize transient selection state, GPU caches, spatial indexes, collaboration sessions or historical undo stacks. A loaded project starts a fresh history at the restored document state.

## Platform-neutral canvas interaction layer

The Rust engine exposes a pointer-driven interaction controller for native UI adapters. It maps screen coordinates through a pan/zoom view, supports click selection and shift-toggle selection, previews object movement, resizes through eight selection handles, and rotates around the selection centre. Drag previews are transient and pointer-up commits one batch command so a complete gesture is one undo step; cancellation restores the original transforms. Movement can use the existing grid/alignment snapping settings.

This is an input/state layer, not a rendered graphical canvas widget. Web, Android and Desktop frontends still need to forward pointer/touch events, draw selection bounds and handles, and present the renderer output.

## Bounded four-stage scene-system completion

The unified scene and asset system follows the [four-stage completion plan](four-stage-completion-plan.md). Stage 1 introduces the shared typed scene model; stages 2–4 integrate persistence/runtime, rendering, and app-facing release acceptance. Stage 4 is the explicit finish line for this workstream.


## First-class scene runtime integration

`StudioRuntime` now owns a mixed-asset `Scene` alongside the legacy document/layer model. Scene insert/remove/reorder and full-scene replacement validate before commit and advance the shared runtime revision. Raster and SVG nodes must reference compatible stored resources; referenced resources cannot be removed. Project archive version 3 persists all five first-class scene node kinds in canonical painter order. Versions 1 and 2 remain readable and migrate to an empty scene matching the archived document dimensions. Raster and SVG scene resource references are validated during archive encode/decode.
