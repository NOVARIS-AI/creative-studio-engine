# Creative Studio — Mathematical Foundation

The mathematics programme is a first-class engine workstream. Every area advances through formal definitions, numerical contracts, reference tests, adversarial cases, benchmarks and real editor integration. Implemented primitives are distinguished from future research.

## Implemented modules on this branch
- 2D vectors, affine matrices, cubic Bézier evaluation and curve subdivision.
- Numerical tolerances, stable quadratic roots, compensated summation and composite Simpson integration.
- Polygon metrics, containment, segment intersection, convex hull, convex clipping and simple-polygon ear clipping.
- Four-point 2D homography fitting and projective point mapping.
- Finite-difference derivatives, Newton root finding and adaptive Simpson integration.
- Box-constrained projected gradient descent and even distribution of layout items.
- Single-channel image-plane convolution, bilinear resampling and radix-2 1D FFT.
- sRGB/linear RGB, XYZ D65, CIELAB, HSL, source-over compositing and CIE76 colour difference.
- Font metric scaling, glyph-advance line breaking and baseline generation.
- 3D vectors, 4x4 transforms, quaternions, look-at view matrix, perspective and orthographic projection.

## Eight workstreams and their next layers

### 1. Projective mathematics
Implemented: four-correspondence homography solve, projective mapping and inverse.
Next: overdetermined least-squares fitting, conditioning diagnostics, camera calibration, vanishing points and image warping.

### 2. Computational geometry
Implemented: convex hull, convex polygon clipping and ear clipping for simple polygons.
Next: robust adaptive predicates, polygon Boolean operations with holes, constrained triangulation, Voronoi/Delaunay, offsets and R-tree/BVH spatial indexes. Current clipping is convex-only; triangulation assumes a simple non-self-intersecting contour.

### 3. Calculus and numerical methods
Implemented: finite-difference first/second derivatives, Newton iteration and adaptive Simpson quadrature.
Next: automatic differentiation, bracketed root solvers, least squares, iterative linear systems, conditioning and uncertainty propagation.

### 4. Optimisation and design intelligence
Implemented: box constraints, projected gradient descent and equal distribution.
Next: general constraint graphs, linear/quadratic programming, packing, snapping, responsive layout and multi-objective Pareto methods. Current optimiser is a basic primitive, not a general solver.

### 5. Image and signal mathematics
Implemented: single-channel convolution with clamped edges, bilinear resampling and radix-2 1D FFT.
Next: 2D/multi-channel FFT, morphology, mipmaps, Lanczos reconstruction, denoising, edge operators, integral images and colour-managed filtering.

### 6. Colour science
Implemented: sRGB transfer, XYZ D65, CIELAB, HSL, CIE76 and XYZ-to-linear-sRGB conversion.
Next: CIEDE2000, chromatic adaptation, ICC profile transforms, HDR transfer functions and perceptual gamut mapping. Channel clipping is only a preview utility, not perceptual gamut mapping.

### 7. Typography mathematics
Implemented: font-unit scaling, ascender/descender/line-height calculation, glyph-advance wrapping and baselines.
Next: Unicode shaping integration, kerning tables, language-aware line breaking, hyphenation, paragraph composition, text-on-path and optical alignment. Current wrapping assumes pre-shaped glyph advances.

### 8. 3D and spatial mathematics
Implemented: 3D vectors, 4x4 homogeneous transforms, quaternion rotation, look-at view matrix, perspective and orthographic projections.
Next: ray casting, frustum extraction, mesh topology, normals/tangents, lighting and physically based shading.

## Advanced second-layer primitives
- Scale-aware orientation, point-on-segment, winding-number point location and segment intersection predicates. These are floating-point predicates with scale-aware tolerances, not exact-arithmetic guarantees.
- Forward-mode automatic differentiation with dual numbers and elementary derivative operations.
- Separable 2D radix-2 FFT built on the 1D reference transform, plus rectangular grayscale erosion and dilation.
- CIEDE2000 perceptual colour difference with a published reference-pair regression test; callers must supply Lab values in a consistent adapted reference-white space.


## Editor integration layer
The first headless editing slice now connects the math primitives to document operations:
- `editor`: stable object IDs, rectangle/ellipse/polygon geometry, affine transforms, world-space bounds, local-space hit testing, reverse-order topmost selection, object visibility/locking, document validation and selection bounds.
- `EditCommand`: add, delete, transform, visibility, reorder and nested batch edits. Commands return inverse operations; `EditorState` provides selection plus undo/redo history. Batch edits roll back if a member operation fails.
- `snapping`: configurable grid and guide snapping, including alignment guides derived from existing object bounds.
- Selection transforms compose a shared delta with each selected object's transform and fail atomically if a selected object cannot be edited.

This is an engine-level foundation, not a complete visual editor or renderer. The current document model is a flat ordered object list without nested groups/layers, text/image resource management, raster rendering, GPU dispatch, serialization/version migration or UI pointer tools. Ellipse bounds are conservative transformed AABBs; hit testing itself is performed in local coordinates. Those are subsequent integration stages.

### CPU rendering layer
The reference CPU raster renderer now draws visible rectangles, ellipses and polygons from the headless document model into an 8-bit RGBA render target. It applies affine transforms, clips raster work to canvas bounds, respects object order and opacity, and supports per-object solid-fill styles. Pixel-centre sampling and deterministic tests provide a baseline for future GPU implementations. This first renderer does not yet include strokes, gradients, text/image resources, antialiasing, colour-profile management, GPU acceleration or a graphical UI.

## Numerical engineering rules
- Use f64 for authoritative CPU geometry where practical; define explicit conversions at GPU boundaries.
- Use scale-aware tolerances and robust predicates for topology-sensitive operations.
- Keep colour-space and alpha conventions explicit at every API boundary.
- Check GPU implementations against deterministic CPU reference implementations.
- Document algorithm complexity, valid input domain, failure modes and numeric limits.
- Require reference cases, adversarial tests and benchmarks, not merely successful compilation.
- Review dependencies for licence, security, maintenance and platform fit before integration.


### Advanced CPU rendering layer
The reference renderer now supports per-object local-space linear gradients with ordered colour stops and deterministic interpolation. Configurable supersampling (1x, 2x, 4x or 8x per axis) provides coverage antialiasing for transformed shapes and polygon edges. Solid fills remain the default and gradient fills override them only for explicitly configured objects. Invalid gradient definitions and unsupported sample counts are rejected. These additions remain CPU-only; strokes, path resources, shadows, blend modes, colour-profile transforms and GPU acceleration are separate follow-up work.


## Advanced styling and rendering pipeline

The CPU reference renderer now has a second styling layer:
- **Strokes:** per-object stroke colour and width for rectangle, ellipse and polygon outlines. Stroke coverage uses local-space distance tests and the configured supersampling rate.
- **Bézier paths:** ordered cubic segments can be flattened deterministically and rasterized as stroked paths. The path type validates finite control points and connected segment endpoints.
- **Shadows and blur:** per-object colour, offset and bounded Gaussian shadow blur, plus independent per-object Gaussian blur for filled shapes. Masks are evaluated from transformed geometry.
- **Blend modes:** normal, multiply, screen, overlay, darken, lighten and difference use explicit alpha-aware compositing.
- **GPU boundary:** `gpu::GpuRenderBackend` defines a capability-checked host adapter contract and automatic CPU fallback. `shaders/composite.wgsl` supplies a starter compute compositing kernel. The repository does not yet contain a concrete wgpu/WebGPU device adapter, so GPU execution is not claimed as complete.

The renderer remains deterministic and dependency-free on CPU. Bézier flattening currently uses bounded uniform parameter subdivisions; adaptive flatness subdivision, exact cap/join geometry, advanced colour management and a concrete GPU adapter remain follow-up refinements.
