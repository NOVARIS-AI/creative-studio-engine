//! Stable catalogue for the Creative Studio Engine's 100-tool roadmap.
//!
//! Registry entries describe discoverable capabilities; they do not imply that
//! planned tools are executable. Only entries with `Implemented` status expose
//! an operation identifier. Keep IDs stable once published.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolStatus {
    Implemented,
    Planned,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToolDefinition {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub description: &'static str,
    pub status: ToolStatus,
    /// Stable engine operation key; present only when an implementation exists.
    pub operation: Option<&'static str>,
}

macro_rules! ready {
    ($id:literal, $name:literal, $category:literal, $description:literal, $operation:literal) => {
        ToolDefinition {
            id: $id,
            name: $name,
            category: $category,
            description: $description,
            status: ToolStatus::Implemented,
            operation: Some($operation),
        }
    };
}
macro_rules! planned {
    ($id:literal, $name:literal, $category:literal, $description:literal) => {
        ToolDefinition {
            id: $id,
            name: $name,
            category: $category,
            description: $description,
            status: ToolStatus::Planned,
            operation: None,
        }
    };
}

/// The canonical 100-entry tool catalogue. IDs are permanent API identifiers.
pub static TOOL_REGISTRY: &[ToolDefinition] = &[
    // Canvas, selection and transforms (10)
    ready!(
        "canvas.pan_zoom",
        "Pan and zoom canvas",
        "canvas",
        "Convert screen and world coordinates and update the canvas view.",
        "interaction.canvas_view"
    ),
    ready!(
        "canvas.select",
        "Select objects",
        "canvas",
        "Select objects by stable object ID.",
        "editor.select"
    ),
    ready!(
        "canvas.hit_test",
        "Hit test objects",
        "canvas",
        "Find the topmost visible object at a world-space point.",
        "document.hit_test"
    ),
    planned!(
        "canvas.multi_select",
        "Multi-select objects",
        "canvas",
        "Select multiple objects with additive and range selection."
    ),
    planned!(
        "canvas.marquee_select",
        "Marquee selection",
        "canvas",
        "Select objects intersecting a drag selection rectangle."
    ),
    ready!(
        "canvas.move",
        "Move selection",
        "canvas",
        "Move selected objects through an undoable transform command.",
        "editor.transform_selection"
    ),
    planned!(
        "canvas.resize",
        "Resize selection",
        "canvas",
        "Resize selected objects from canvas handles."
    ),
    planned!(
        "canvas.rotate",
        "Rotate selection",
        "canvas",
        "Rotate selected objects around a shared pivot."
    ),
    planned!(
        "canvas.align",
        "Align selection",
        "canvas",
        "Align selected objects by edges or centres."
    ),
    ready!(
        "canvas.snap",
        "Snap to guides and grid",
        "canvas",
        "Resolve positions against grid and alignment guides.",
        "snapping.snap"
    ),
    // Shapes and geometry (10)
    ready!(
        "shape.rectangle",
        "Create rectangle",
        "shapes",
        "Create a rectangle geometry object.",
        "geometry.rectangle"
    ),
    ready!(
        "shape.ellipse",
        "Create ellipse",
        "shapes",
        "Create an ellipse geometry object.",
        "geometry.ellipse"
    ),
    ready!(
        "shape.polygon",
        "Create polygon",
        "shapes",
        "Create a polygon geometry object.",
        "geometry.polygon"
    ),
    ready!(
        "shape.bounds",
        "Calculate object bounds",
        "shapes",
        "Calculate local and transformed world bounds.",
        "geometry.bounds"
    ),
    ready!(
        "shape.transform",
        "Transform geometry",
        "shapes",
        "Apply affine transforms to document geometry.",
        "geometry.affine_transform"
    ),
    planned!(
        "shape.star",
        "Create star",
        "shapes",
        "Create configurable star polygons."
    ),
    planned!(
        "shape.boolean_union",
        "Boolean union",
        "shapes",
        "Combine overlapping vector paths into a union."
    ),
    planned!(
        "shape.boolean_subtract",
        "Boolean subtract",
        "shapes",
        "Subtract one vector region from another."
    ),
    planned!(
        "shape.boolean_intersect",
        "Boolean intersect",
        "shapes",
        "Calculate the intersection of vector regions."
    ),
    planned!(
        "shape.offset_path",
        "Offset path",
        "shapes",
        "Create an inset or outset path with controlled joins."
    ),
    // Paths and drawing (10)
    planned!(
        "path.pen",
        "Pen tool",
        "paths",
        "Create and edit vector paths using anchor points."
    ),
    planned!(
        "path.node_edit",
        "Node editor",
        "paths",
        "Move anchors and Bézier handles independently."
    ),
    planned!(
        "path.freehand",
        "Freehand pencil",
        "paths",
        "Capture pointer samples as a smoothed vector path."
    ),
    ready!(
        "path.flatten_bezier",
        "Flatten Bézier path",
        "paths",
        "Convert cubic Bézier segments into bounded line samples.",
        "curves.flatten_bezier"
    ),
    planned!(
        "path.stroke_expand",
        "Expand stroke",
        "paths",
        "Convert a styled stroke into a filled outline."
    ),
    planned!(
        "path.simplify",
        "Simplify path",
        "paths",
        "Reduce path points while preserving shape within tolerance."
    ),
    planned!(
        "path.close",
        "Close path",
        "paths",
        "Close an open vector path."
    ),
    planned!(
        "path.reverse",
        "Reverse path",
        "paths",
        "Reverse path segment and control-point order."
    ),
    planned!(
        "path.boolean_compound",
        "Compound path",
        "paths",
        "Create compound paths with configurable fill rules."
    ),
    planned!(
        "path.measure",
        "Measure path",
        "paths",
        "Calculate path length, area and bounds."
    ),
    // Colour and fills (10)
    planned!(
        "color.solid_fill",
        "Solid fill",
        "color",
        "Apply a solid colour fill to selected objects."
    ),
    ready!(
        "color.linear_gradient",
        "Linear gradient sampling",
        "color",
        "Sample local-coordinate linear gradients.",
        "render.linear_gradient"
    ),
    planned!(
        "color.radial_gradient",
        "Radial gradient",
        "color",
        "Create and render radial colour gradients."
    ),
    planned!(
        "color.palette",
        "Palette generator",
        "color",
        "Generate coordinated colour palettes."
    ),
    ready!(
        "color.delta_e_76",
        "CIE76 colour difference",
        "color",
        "Calculate Euclidean colour difference in CIE Lab.",
        "colour.delta_e_76"
    ),
    ready!(
        "color.delta_e_2000",
        "Colour difference ΔE00",
        "color",
        "Calculate perceptual CIEDE2000 colour difference.",
        "colour.delta_e_2000"
    ),
    planned!(
        "color.harmony",
        "Colour harmony",
        "color",
        "Generate complementary, analogous and triadic colours."
    ),
    planned!(
        "color.replace",
        "Replace colour",
        "color",
        "Replace matching colours across selected document resources."
    ),
    planned!(
        "color.profile_convert",
        "Colour profile conversion",
        "color",
        "Convert document colours between ICC profiles."
    ),
    planned!(
        "color.sample",
        "Eyedropper",
        "color",
        "Sample a colour from a rendered canvas."
    ),
    // Typography (10)
    ready!(
        "type.metrics",
        "Font metric scaling",
        "typography",
        "Scale font metrics and baseline values.",
        "typography.scale_metrics"
    ),
    ready!(
        "type.line_break",
        "Shape-aware line breaking",
        "typography",
        "Wrap shaped glyph advances into line ranges.",
        "typography.line_break"
    ),
    planned!(
        "type.insert",
        "Insert text",
        "typography",
        "Create editable text objects in the document."
    ),
    planned!(
        "type.shape",
        "Shape text",
        "typography",
        "Shape Unicode text into positioned glyph runs."
    ),
    planned!(
        "type.font_fallback",
        "Font fallback",
        "typography",
        "Resolve missing glyphs through a fallback font chain."
    ),
    planned!(
        "type.kerning",
        "Kerning controls",
        "typography",
        "Adjust pair positioning and tracking."
    ),
    planned!(
        "type.path_text",
        "Text on path",
        "typography",
        "Place shaped glyphs along a vector path."
    ),
    planned!(
        "type.outline",
        "Convert text to outlines",
        "typography",
        "Convert glyph outlines into editable vector geometry."
    ),
    planned!(
        "type.paragraph",
        "Paragraph layout",
        "typography",
        "Apply paragraph spacing, alignment and indentation."
    ),
    planned!(
        "type.variable_axes",
        "Variable font axes",
        "typography",
        "Set and interpolate supported variable font axes."
    ),
    // Image processing (10)
    ready!(
        "image.convolve",
        "Image convolution",
        "image",
        "Apply a validated convolution kernel to an image plane.",
        "image.convolve"
    ),
    ready!(
        "image.resample",
        "Bilinear resampling",
        "image",
        "Resample image planes using bilinear interpolation.",
        "image.bilinear_resample"
    ),
    ready!(
        "image.fft",
        "Image FFT",
        "image",
        "Run two-dimensional radix-2 FFT operations.",
        "image.fft2d"
    ),
    ready!(
        "image.morphology",
        "Grayscale morphology",
        "image",
        "Apply grayscale morphological operations.",
        "image.morphology"
    ),
    planned!(
        "image.import",
        "Import image",
        "image",
        "Decode an image resource and add it to the document."
    ),
    planned!(
        "image.crop",
        "Crop image",
        "image",
        "Crop an image resource non-destructively."
    ),
    planned!(
        "image.mask",
        "Image mask",
        "image",
        "Create and edit alpha and vector masks."
    ),
    planned!(
        "image.remove_background",
        "Background removal",
        "image",
        "Generate a subject mask using an image segmentation model."
    ),
    planned!(
        "image.upscale",
        "AI image upscale",
        "image",
        "Upscale image resources using a selected inference backend."
    ),
    planned!(
        "image.export",
        "Export image",
        "image",
        "Encode a document or image resource to a selected format."
    ),
    // Effects and compositing (10)
    ready!(
        "effect.cpu_shadow",
        "CPU drop shadow",
        "effects",
        "Render validated per-object Gaussian drop shadows on CPU.",
        "render.cpu_shadow"
    ),
    ready!(
        "effect.cpu_blur",
        "CPU object blur",
        "effects",
        "Apply per-object blur in the CPU reference renderer.",
        "render.cpu_blur"
    ),
    ready!(
        "effect.cpu_blend",
        "CPU blend modes",
        "effects",
        "Composite objects with supported alpha-aware blend modes.",
        "render.cpu_blend"
    ),
    ready!(
        "effect.gpu_blur",
        "GPU Gaussian blur",
        "effects",
        "Apply standalone separable Gaussian blur to a render target.",
        "gpu.gaussian_blur"
    ),
    ready!(
        "effect.gpu_blend",
        "GPU blend compositor",
        "effects",
        "Blend render targets using seven GPU blend modes.",
        "gpu.blend_render_targets"
    ),
    ready!(
        "effect.gpu_shadow",
        "GPU drop shadow",
        "effects",
        "Generate a blurred alpha-mask shadow and composite foreground.",
        "gpu.render_drop_shadow"
    ),
    planned!(
        "effect.document_gpu_shadow",
        "GPU document shadows",
        "effects",
        "Integrate per-object shadows into ordered GPU scene rendering."
    ),
    planned!(
        "effect.document_gpu_blur",
        "GPU document blur",
        "effects",
        "Integrate per-object blur into ordered GPU scene rendering."
    ),
    planned!(
        "effect.document_gpu_blend",
        "GPU document blend modes",
        "effects",
        "Integrate per-object blend modes into ordered GPU scene rendering."
    ),
    planned!(
        "effect.filters",
        "Effect stack",
        "effects",
        "Compose non-destructive effects with editable parameters."
    ),
    // Layout and constraints (10)
    ready!(
        "layout.distribute",
        "Distribute layout items",
        "layout",
        "Distribute dimensions and gaps under interval constraints.",
        "optimisation.distribute"
    ),
    ready!(
        "layout.projected_gradient",
        "Constraint optimisation",
        "layout",
        "Optimise layout values using projected gradient descent.",
        "optimisation.projected_gradient_descent"
    ),
    planned!(
        "layout.auto_layout",
        "Auto layout",
        "layout",
        "Arrange child objects using stack and wrap constraints."
    ),
    planned!(
        "layout.smart_guides",
        "Smart guides",
        "layout",
        "Generate contextual alignment and spacing guides."
    ),
    planned!(
        "layout.grid",
        "Layout grid",
        "layout",
        "Define and render column, row and baseline grids."
    ),
    planned!(
        "layout.constraints",
        "Responsive constraints",
        "layout",
        "Attach size and position constraints to document objects."
    ),
    planned!(
        "layout.padding",
        "Padding and spacing",
        "layout",
        "Apply consistent inset and inter-object spacing."
    ),
    planned!(
        "layout.frames",
        "Frames and containers",
        "layout",
        "Create nested frames with clipping and layout behaviour."
    ),
    planned!(
        "layout.components",
        "Reusable components",
        "layout",
        "Create linked reusable design components."
    ),
    planned!(
        "layout.responsive",
        "Responsive variants",
        "layout",
        "Generate and manage responsive layout variants."
    ),
    // Document, layers and export (10)
    ready!(
        "document.create",
        "Create document",
        "document",
        "Create a validated document with dimensions.",
        "document.create"
    ),
    ready!(
        "document.validate",
        "Validate document",
        "document",
        "Validate document object IDs and geometry invariants.",
        "document.validate"
    ),
    ready!(
        "document.undo_redo",
        "Undo and redo",
        "document",
        "Apply inverse edit commands and replay history.",
        "editor.undo_redo"
    ),
    ready!(
        "document.reorder",
        "Reorder objects",
        "document",
        "Change object stacking order through edit commands.",
        "editor.reorder"
    ),
    planned!(
        "document.layers",
        "Layer management",
        "document",
        "Create, rename, lock and reorder layers."
    ),
    planned!(
        "document.groups",
        "Group and ungroup",
        "document",
        "Create nested groups and ungroup selected objects."
    ),
    planned!(
        "document.save",
        "Save document",
        "document",
        "Serialize document state and linked resources."
    ),
    planned!(
        "document.load",
        "Load document",
        "document",
        "Load and validate a saved document package."
    ),
    planned!(
        "document.export_pdf",
        "Export PDF",
        "document",
        "Render and package document pages into PDF."
    ),
    planned!(
        "document.export_svg",
        "Export SVG",
        "document",
        "Serialize supported vector objects to SVG."
    ),
    // AI assistance and automation (5)
    planned!(
        "ai.prompt_to_design",
        "Prompt to design",
        "ai",
        "Translate a natural-language brief into validated edit commands."
    ),
    planned!(
        "ai.design_review",
        "Design review",
        "ai",
        "Inspect a design against configurable visual criteria."
    ),
    planned!(
        "ai.generate_assets",
        "Generate assets",
        "ai",
        "Request generated visual assets from a configured provider."
    ),
    planned!(
        "ai.rewrite_copy",
        "Rewrite design copy",
        "ai",
        "Suggest revised text while preserving document structure."
    ),
    planned!(
        "ai.layout_assist",
        "AI layout assistant",
        "ai",
        "Suggest layout changes as previewable edit commands."
    ),
    // automation (5)
    planned!(
        "automation.batch_edit",
        "Batch edit",
        "automation",
        "Apply a validated sequence of document commands atomically."
    ),
    planned!(
        "automation.export_queue",
        "Export queue",
        "automation",
        "Queue document exports with progress and cancellation."
    ),
    planned!(
        "automation.version_history",
        "Version history",
        "automation",
        "Record and restore named document revisions."
    ),
    planned!(
        "automation.plugin_bridge",
        "Plugin bridge",
        "automation",
        "Expose approved engine operations through a permissioned API."
    ),
    planned!(
        "automation.workflow",
        "Design workflow",
        "automation",
        "Run repeatable design workflows with explicit checkpoints."
    ),
];

/// Look up a tool by its stable ID.
pub fn find_tool(id: &str) -> Option<&'static ToolDefinition> {
    TOOL_REGISTRY.iter().find(|tool| tool.id == id)
}

/// Iterate over tools in a category, preserving registry order.
pub fn tools_in_category(category: &str) -> impl Iterator<Item = &'static ToolDefinition> + '_ {
    TOOL_REGISTRY
        .iter()
        .filter(move |tool| tool.category == category)
}

/// Iterate over operations that are currently implemented.
pub fn implemented_tools() -> impl Iterator<Item = &'static ToolDefinition> {
    TOOL_REGISTRY
        .iter()
        .filter(|tool| tool.status == ToolStatus::Implemented)
}

/// Count catalogue entries by implementation state.
pub fn registry_counts() -> (usize, usize, usize) {
    let implemented = implemented_tools().count();
    (
        TOOL_REGISTRY.len(),
        implemented,
        TOOL_REGISTRY.len() - implemented,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn registry_contains_exactly_one_hundred_unique_tools() {
        assert_eq!(TOOL_REGISTRY.len(), 100);
        let ids: HashSet<_> = TOOL_REGISTRY.iter().map(|tool| tool.id).collect();
        assert_eq!(ids.len(), TOOL_REGISTRY.len());
    }

    #[test]
    fn planned_tools_never_claim_an_executable_operation() {
        assert!(TOOL_REGISTRY.iter().all(|tool| match tool.status {
            ToolStatus::Implemented => tool.operation.is_some(),
            ToolStatus::Planned => tool.operation.is_none(),
        }));
    }

    #[test]
    fn category_filter_and_lookup_are_stable() {
        assert_eq!(
            find_tool("effect.gpu_shadow").unwrap().name,
            "GPU drop shadow"
        );
        assert_eq!(tools_in_category("effects").count(), 10);
        assert!(find_tool("not.a.real.tool").is_none());
    }

    #[test]
    fn registry_counts_cover_every_entry() {
        let (total, implemented, planned) = registry_counts();
        assert_eq!(total, 100);
        assert_eq!(implemented + planned, total);
        assert!(implemented > 0);
        assert!(planned > 0);
    }
}
