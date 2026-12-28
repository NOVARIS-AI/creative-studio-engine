# Third-party dependency notices

The project remains MIT-licensed. Optional integrations are consumed as Cargo dependencies; their source is not vendored or copied into this repository.

| Dependency | Version constraint | Upstream license | Feature |
|---|---:|---|---|
| resvg | 0.51.0 | Apache-2.0 OR MIT | `resvg-backend` |
| lyon | 1.0.19 | MIT OR Apache-2.0 OR MPL-2.0 | `lyon-backend` |
| tiny-skia | 0.12.0 | BSD-3-Clause | `tiny-skia-scene-render` |

The tiny-skia adapter uses the CPU coverage rasterizer for antialiased scene shapes and converts its premultiplied pixel output back to the engine's straight-alpha RenderTarget. It is optional and enforces a 16-megapixel scene-raster budget. The resvg adapter disables the upstream default feature set and explicitly enables raster-image decoding. It does not enable SVGZ decompression or automatic system-font discovery. SVG text/font loading is not included in this lean adapter; text should be converted to paths until a host-provided font resolver is implemented. The parser is called through its nested-document entry point to prevent external resource resolution.

This is a direct-dependency notice, not a complete transitive license audit. Before a release, generate and review the full resolved dependency license inventory (including transitive dependencies) and preserve all upstream notices required by the selected package versions.
