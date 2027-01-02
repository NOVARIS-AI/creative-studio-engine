# Open-source integration plan

This project keeps its own document model, command system, stable object IDs, resource store, and tool contracts. External projects are integrated behind narrow adapters; they do not replace the engine's canonical document/runtime model.

## Reviewed candidates

| Project | Reuse area | Integration decision | License / caution |
|---|---|---|---|
| [resvg](https://github.com/linebender/resvg) | SVG parsing and high-fidelity SVG-to-raster export | **Integrated behind `resvg-backend`.** `svg_raster::rasterize_svg` accepts bounded SVG bytes and returns the engine's RGBA image type. External resource loading and SVGZ are disabled. SVG font rendering remains a host integration. | Apache-2.0 OR MIT. Static SVG renderer; no SVG animation. |
| [lyon](https://github.com/nical/lyon) | Robust path fill/stroke tessellation into triangles | **Integrated behind `lyon-backend`.** `lyon_tessellation::tessellate_fill` and `tessellate_stroke` convert the existing validated path type into indexed meshes. | MIT OR Apache-2.0. |
| [tiny-skia](https://github.com/linebender/tiny-skia) | Small CPU raster backend for paths, fills, strokes, gradients and image blending | Candidate for an optional CPU raster adapter and differential tests against our deterministic reference renderer. It is CPU-only and does not provide native text rendering. | BSD-3-Clause. |
| [Vello](https://github.com/linebender/vello) | Accelerated 2D vector rendering | Research candidate for a future renderer backend. Prefer evaluating Vello CPU first for predictable CPU-only devices; evaluate Vello GPU separately behind a feature gate. | Apache-2.0 OR MIT. Renderer maturity differs by backend; compute renderer remains experimental. |
| [Arte-Ogre](https://github.com/visorcraft/Arte-Ogre) | Reference architecture for tiled layers, compositing, selection, non-destructive vector layers, interchange and plugin boundaries | Architecture reference only. Do not copy its implementation into this repository without a deliberate licensing decision. | GPL-3.0-only, while this repository is MIT. Direct code reuse would create a license incompatibility. |

## Integration order

1. **SVG adapter (resvg):** integrated behind `resvg-backend`, with malformed-input and size-limit tests. Follow-up: add host-supplied font resolution and stronger SVG golden-image coverage.
2. **Path tessellation (lyon):** integrated behind `lyon-backend` for fill and stroke meshes. Follow-up: compare output coverage against CPU/GPU golden fixtures and add stroke-cap/join conformance tests.
3. **CPU raster adapter (tiny-skia):** integrated behind `tiny-skia-scene-render`; benchmark antialiased shapes against the deterministic reference and keep it optional until parity and mobile-size checks pass.
4. **Text shaping (cosmic-text):** next candidate for bidi, script shaping, fallback fonts and color emoji. Keep font loading explicit and avoid depending on machine-specific font discovery for reproducible exports.
5. **Architecture research:** Vello is a GPU renderer candidate; AGG.rs is a broader CPU alternative. Evaluate only against a concrete missing capability. Arte-Ogre remains an architecture reference only because its GPL-3.0-only license is incompatible with this MIT repository.

## Connected project renderer

The project-aware render orchestration is now implemented in `src/render_pipeline.rs` and exported from the crate root:

- `render_project` validates the project document, layer tree and object-to-layer assignments before rendering.
- Layer roots and descendants are traversed in deterministic depth-first stacking order.
- Parent visibility and opacity are inherited by descendants; group opacity is multiplied through the hierarchy.
- Objects assigned to the same layer retain their document order. Unassigned objects remain renderable at the back of the scene.
- `render_project_rgba` converts the reference renderer output to tightly packed straight-alpha RGBA bytes for export or host presentation.
- Tests cover nested opacity, hidden parents, layer stacking, RGBA conversion and dangling assignments.

This connects the existing document archive, layer hierarchy and CPU renderer without mutating the canonical project. It does not yet place embedded SVG/raster resources as scene objects: the current document model has no resource-placement geometry or per-resource transform schema. That is a separate model/API milestone, not something this adapter guesses.

## Mandatory acceptance gates

- Check the exact upstream commit, package version, transitive dependency licenses and security advisories before adding a dependency.
- Keep dependencies optional where practical; the default build must remain lightweight and usable on CPU-only/mobile devices.
- No external renderer may mutate the canonical document tree directly. It receives immutable render snapshots and returns pixels/geometry through an adapter.
- Add CPU reference tests, golden-image tests, resource bounds, malformed-input tests and fallback tests before enabling a backend by default.
- Preserve third-party copyright and license notices. Update the dependency/license inventory whenever a dependency is added.
- Do not count an adapter as a completed user-facing tool until its command/API, UI integration, state handling and acceptance tests are all present.

## Current status

The resvg, Lyon and tiny-skia crates are consumed as optional Cargo dependencies; their repositories were not copied into this project. Their adapters are implemented with focused unit tests. The tiny-skia adapter is the newest Stage 4 integration and remains opt-in pending the current all-features CI result. Cosmic-text remains a reviewed candidate, not an integrated dependency. The latest completed CI checkpoint on commit `877ea1b` passed the default tests, optional renderer-feature tests, formatting and Clippy. The newer project-render-pipeline commit is running its own CI now. Keep optional backends disabled by default until renderer parity and mobile build-size checks pass.
