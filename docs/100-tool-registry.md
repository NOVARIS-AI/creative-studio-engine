# Creative Studio Engine — 100-tool registry

Canonical human-readable catalogue generated from `src/tool_registry.rs`. IDs are stable identifiers. `Implemented` means a corresponding engine capability exists; it does not imply a finished platform UI, API dispatcher or end-to-end user workflow. `Planned` entries are not callable.

## Readiness summary

- Total: **100**
- Implemented engine capabilities: **32**
- Planned: **68**
- Categories: **11**

## Canvas

| Stable ID | Tool | Description | Status | Operation key |
|---|---|---|---|---|
| `canvas.pan_zoom` | Pan and zoom canvas | Convert screen and world coordinates and update the canvas view. | Implemented | `interaction.canvas_view` |
| `canvas.select` | Select objects | Select objects by stable object ID. | Implemented | `editor.select` |
| `canvas.hit_test` | Hit test objects | Find the topmost visible object at a world-space point. | Implemented | `document.hit_test` |
| `canvas.multi_select` | Multi-select objects | Select multiple objects with additive and range selection. | Planned | — |
| `canvas.marquee_select` | Marquee selection | Select objects intersecting a drag selection rectangle. | Planned | — |
| `canvas.move` | Move selection | Move selected objects through an undoable transform command. | Implemented | `editor.transform_selection` |
| `canvas.resize` | Resize selection | Resize selected objects from canvas handles. | Planned | — |
| `canvas.rotate` | Rotate selection | Rotate selected objects around a shared pivot. | Planned | — |
| `canvas.align` | Align selection | Align selected objects by edges or centres. | Planned | — |
| `canvas.snap` | Snap to guides and grid | Resolve positions against grid and alignment guides. | Implemented | `snapping.snap` |

## Shapes

| Stable ID | Tool | Description | Status | Operation key |
|---|---|---|---|---|
| `shape.rectangle` | Create rectangle | Create a rectangle geometry object. | Implemented | `geometry.rectangle` |
| `shape.ellipse` | Create ellipse | Create an ellipse geometry object. | Implemented | `geometry.ellipse` |
| `shape.polygon` | Create polygon | Create a polygon geometry object. | Implemented | `geometry.polygon` |
| `shape.bounds` | Calculate object bounds | Calculate local and transformed world bounds. | Implemented | `geometry.bounds` |
| `shape.transform` | Transform geometry | Apply affine transforms to document geometry. | Implemented | `geometry.affine_transform` |
| `shape.star` | Create star | Create configurable star polygons. | Planned | — |
| `shape.boolean_union` | Boolean union | Combine overlapping vector paths into a union. | Planned | — |
| `shape.boolean_subtract` | Boolean subtract | Subtract one vector region from another. | Planned | — |
| `shape.boolean_intersect` | Boolean intersect | Calculate the intersection of vector regions. | Planned | — |
| `shape.offset_path` | Offset path | Create an inset or outset path with controlled joins. | Planned | — |

## Paths

| Stable ID | Tool | Description | Status | Operation key |
|---|---|---|---|---|
| `path.pen` | Pen tool | Create and edit vector paths using anchor points. | Planned | — |
| `path.node_edit` | Node editor | Move anchors and Bézier handles independently. | Planned | — |
| `path.freehand` | Freehand pencil | Capture pointer samples as a smoothed vector path. | Planned | — |
| `path.flatten_bezier` | Flatten Bézier path | Convert cubic Bézier segments into bounded line samples. | Implemented | `curves.flatten_bezier` |
| `path.stroke_expand` | Expand stroke | Convert a styled stroke into a filled outline. | Planned | — |
| `path.simplify` | Simplify path | Reduce path points while preserving shape within tolerance. | Planned | — |
| `path.close` | Close path | Close an open vector path. | Planned | — |
| `path.reverse` | Reverse path | Reverse path segment and control-point order. | Planned | — |
| `path.boolean_compound` | Compound path | Create compound paths with configurable fill rules. | Planned | — |
| `path.measure` | Measure path | Calculate path length, area and bounds. | Planned | — |

## Color

| Stable ID | Tool | Description | Status | Operation key |
|---|---|---|---|---|
| `color.solid_fill` | Solid fill | Apply a solid colour fill to selected objects. | Planned | — |
| `color.linear_gradient` | Linear gradient sampling | Sample local-coordinate linear gradients. | Implemented | `render.linear_gradient` |
| `color.radial_gradient` | Radial gradient | Create and render radial colour gradients. | Planned | — |
| `color.palette` | Palette generator | Generate coordinated colour palettes. | Planned | — |
| `color.delta_e_76` | CIE76 colour difference | Calculate Euclidean colour difference in CIE Lab. | Implemented | `colour.delta_e_76` |
| `color.delta_e_2000` | Colour difference ΔE00 | Calculate perceptual CIEDE2000 colour difference. | Implemented | `colour.delta_e_2000` |
| `color.harmony` | Colour harmony | Generate complementary, analogous and triadic colours. | Planned | — |
| `color.replace` | Replace colour | Replace matching colours across selected document resources. | Planned | — |
| `color.profile_convert` | Colour profile conversion | Convert document colours between ICC profiles. | Planned | — |
| `color.sample` | Eyedropper | Sample a colour from a rendered canvas. | Planned | — |

## Typography

| Stable ID | Tool | Description | Status | Operation key |
|---|---|---|---|---|
| `type.metrics` | Font metric scaling | Scale font metrics and baseline values. | Implemented | `typography.scale_metrics` |
| `type.line_break` | Shape-aware line breaking | Wrap shaped glyph advances into line ranges. | Implemented | `typography.line_break` |
| `type.insert` | Insert text | Create editable text objects in the document. | Planned | — |
| `type.shape` | Shape text | Shape Unicode text into positioned glyph runs. | Planned | — |
| `type.font_fallback` | Font fallback | Resolve missing glyphs through a fallback font chain. | Planned | — |
| `type.kerning` | Kerning controls | Adjust pair positioning and tracking. | Planned | — |
| `type.path_text` | Text on path | Place shaped glyphs along a vector path. | Planned | — |
| `type.outline` | Convert text to outlines | Convert glyph outlines into editable vector geometry. | Planned | — |
| `type.paragraph` | Paragraph layout | Apply paragraph spacing, alignment and indentation. | Planned | — |
| `type.variable_axes` | Variable font axes | Set and interpolate supported variable font axes. | Planned | — |

## Image

| Stable ID | Tool | Description | Status | Operation key |
|---|---|---|---|---|
| `image.convolve` | Image convolution | Apply a validated convolution kernel to an image plane. | Implemented | `image.convolve` |
| `image.resample` | Bilinear resampling | Resample image planes using bilinear interpolation. | Implemented | `image.bilinear_resample` |
| `image.fft` | Image FFT | Run two-dimensional radix-2 FFT operations. | Implemented | `image.fft2d` |
| `image.morphology` | Grayscale morphology | Apply grayscale morphological operations. | Implemented | `image.morphology` |
| `image.import` | Import image | Decode an image resource and add it to the document. | Planned | — |
| `image.crop` | Crop image | Crop an image resource non-destructively. | Planned | — |
| `image.mask` | Image mask | Create and edit alpha and vector masks. | Planned | — |
| `image.remove_background` | Background removal | Generate a subject mask using an image segmentation model. | Planned | — |
| `image.upscale` | AI image upscale | Upscale image resources using a selected inference backend. | Planned | — |
| `image.export` | Export image | Encode a document or image resource to a selected format. | Planned | — |

## Effects

| Stable ID | Tool | Description | Status | Operation key |
|---|---|---|---|---|
| `effect.cpu_shadow` | CPU drop shadow | Render validated per-object Gaussian drop shadows on CPU. | Implemented | `render.cpu_shadow` |
| `effect.cpu_blur` | CPU object blur | Apply per-object blur in the CPU reference renderer. | Implemented | `render.cpu_blur` |
| `effect.cpu_blend` | CPU blend modes | Composite objects with supported alpha-aware blend modes. | Implemented | `render.cpu_blend` |
| `effect.gpu_blur` | GPU Gaussian blur | Apply standalone separable Gaussian blur to a render target. | Implemented | `gpu.gaussian_blur` |
| `effect.gpu_blend` | GPU blend compositor | Blend render targets using seven GPU blend modes. | Implemented | `gpu.blend_render_targets` |
| `effect.gpu_shadow` | GPU drop shadow | Generate a blurred alpha-mask shadow and composite foreground. | Implemented | `gpu.render_drop_shadow` |
| `effect.document_gpu_shadow` | GPU document shadows | Integrate per-object shadows into ordered GPU scene rendering. | Planned | — |
| `effect.document_gpu_blur` | GPU document blur | Integrate per-object blur into ordered GPU scene rendering. | Planned | — |
| `effect.document_gpu_blend` | GPU document blend modes | Integrate per-object blend modes into ordered GPU scene rendering. | Planned | — |
| `effect.filters` | Effect stack | Compose non-destructive effects with editable parameters. | Planned | — |

## Layout

| Stable ID | Tool | Description | Status | Operation key |
|---|---|---|---|---|
| `layout.distribute` | Distribute layout items | Distribute dimensions and gaps under interval constraints. | Implemented | `optimisation.distribute` |
| `layout.projected_gradient` | Constraint optimisation | Optimise layout values using projected gradient descent. | Implemented | `optimisation.projected_gradient_descent` |
| `layout.auto_layout` | Auto layout | Arrange child objects using stack and wrap constraints. | Planned | — |
| `layout.smart_guides` | Smart guides | Generate contextual alignment and spacing guides. | Planned | — |
| `layout.grid` | Layout grid | Define and render column, row and baseline grids. | Planned | — |
| `layout.constraints` | Responsive constraints | Attach size and position constraints to document objects. | Planned | — |
| `layout.padding` | Padding and spacing | Apply consistent inset and inter-object spacing. | Planned | — |
| `layout.frames` | Frames and containers | Create nested frames with clipping and layout behaviour. | Planned | — |
| `layout.components` | Reusable components | Create linked reusable design components. | Planned | — |
| `layout.responsive` | Responsive variants | Generate and manage responsive layout variants. | Planned | — |

## Document

| Stable ID | Tool | Description | Status | Operation key |
|---|---|---|---|---|
| `document.create` | Create document | Create a validated document with dimensions. | Implemented | `document.create` |
| `document.validate` | Validate document | Validate document object IDs and geometry invariants. | Implemented | `document.validate` |
| `document.undo_redo` | Undo and redo | Apply inverse edit commands and replay history. | Implemented | `editor.undo_redo` |
| `document.reorder` | Reorder objects | Change object stacking order through edit commands. | Implemented | `editor.reorder` |
| `document.layers` | Layer management | Create, rename, lock and reorder layers. | Planned | — |
| `document.groups` | Group and ungroup | Create nested groups and ungroup selected objects. | Planned | — |
| `document.save` | Save document | Serialize document state and linked resources. | Planned | — |
| `document.load` | Load document | Load and validate a saved document package. | Planned | — |
| `document.export_pdf` | Export PDF | Render and package document pages into PDF. | Planned | — |
| `document.export_svg` | Export SVG | Serialize supported vector objects to SVG. | Planned | — |

## Ai

| Stable ID | Tool | Description | Status | Operation key |
|---|---|---|---|---|
| `ai.prompt_to_design` | Prompt to design | Translate a natural-language brief into validated edit commands. | Planned | — |
| `ai.design_review` | Design review | Inspect a design against configurable visual criteria. | Planned | — |
| `ai.generate_assets` | Generate assets | Request generated visual assets from a configured provider. | Planned | — |
| `ai.rewrite_copy` | Rewrite design copy | Suggest revised text while preserving document structure. | Planned | — |
| `ai.layout_assist` | AI layout assistant | Suggest layout changes as previewable edit commands. | Planned | — |

## Automation

| Stable ID | Tool | Description | Status | Operation key |
|---|---|---|---|---|
| `automation.batch_edit` | Batch edit | Apply a validated sequence of document commands atomically. | Planned | — |
| `automation.export_queue` | Export queue | Queue document exports with progress and cancellation. | Planned | — |
| `automation.version_history` | Version history | Record and restore named document revisions. | Planned | — |
| `automation.plugin_bridge` | Plugin bridge | Expose approved engine operations through a permissioned API. | Planned | — |
| `automation.workflow` | Design workflow | Run repeatable design workflows with explicit checkpoints. | Planned | — |

