//! Permission-aware dispatch from stable 208-catalogue operation IDs to
//! concrete domain-engine implementations. Only contracts marked Implemented
//! are executable through this boundary.
use crate::{
    colour::{Lab, Rgb, Rgba, Xyz},
    document_history::{DocumentDiff, DocumentHistory, HistoryError, VersionId},
    document_tree::{LayerError, LayerId, LayerNode, LayerTree},
    editor::{Document, EditError, EditorState, Geometry, ObjectId},
    engines::{
        accessibility_quality::{AccessibilityQualityEngine, ContrastAudit},
        canvas_navigation::{CanvasDisplayOptions, CanvasNavigationEngine},
        collaboration_version_control::CollaborationVersionControlEngine,
        colour_painting::ColourPaintingEngine,
        documents_publishing::DocumentsPublishingEngine,
        drawing_vector_paths::{DrawingVectorPathsEngine, PathMetrics},
        effects_compositing::EffectsCompositingEngine,
        image_editing::ImageEditingEngine,
        integration_interoperability::{IntegrationInteroperabilityEngine, PluginManifest},
        layers_components::LayersComponentsEngine,
        layout_design_systems::LayoutDesignSystemsEngine,
        photo_retouching::PhotoRetouchingEngine,
        selection_transformation::{FlipAxis, SelectGeometryKind, SelectionTransformationEngine},
        shapes_vector_geometry::ShapesVectorGeometryEngine,
        EngineCatalog, EngineContext, EngineError,
    },
    geometry::Rect,
    image_math::Plane,
    image_pipeline::{ImageRect, RgbaImage},
    interaction::CanvasView,
    math::{Mat3, Vec2},
    optimisation::LayoutItem,
    render_advanced::BlendMode,
    vector_path::VectorPath,
};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DispatchError {
    Engine(EngineError),
    OperationMismatch,
    InvalidInput,
    Edit(EditError),
    Layer(LayerError),
    History(HistoryError),
}
impl From<EngineError> for DispatchError {
    fn from(value: EngineError) -> Self {
        Self::Engine(value)
    }
}
impl From<EditError> for DispatchError {
    fn from(value: EditError) -> Self {
        Self::Edit(value)
    }
}
impl From<LayerError> for DispatchError {
    fn from(value: LayerError) -> Self {
        Self::Layer(value)
    }
}
impl From<HistoryError> for DispatchError {
    fn from(value: HistoryError) -> Self {
        Self::History(value)
    }
}

/// Typed operation inputs. Frontends deserialize and validate into these types;
/// arbitrary JSON never reaches the domain engines directly.
pub enum EngineOperation<'a> {
    FreehandPath {
        points: &'a [Vec2],
    },
    ReversePath {
        path: &'a VectorPath,
    },
    SimplifyPath {
        path: &'a VectorPath,
        tolerance: f64,
    },
    SmoothPath {
        path: &'a VectorPath,
        strength: f64,
    },
    SplitPath {
        path: &'a VectorPath,
    },
    CreateAlphaMask {
        image: &'a RgbaImage,
    },
    SharpenImage {
        image: &'a RgbaImage,
        amount: f32,
    },
    DenoiseImage {
        image: &'a RgbaImage,
        radius: usize,
    },
    AdjustImageLevels {
        image: &'a RgbaImage,
        black: f64,
        white: f64,
        gamma: f64,
    },
    AdjustImageCurves {
        image: &'a RgbaImage,
        points: &'a [(u8, u8)],
    },
    JoinPaths {
        paths: &'a [VectorPath],
    },
    EditAnchorPoint {
        path: &'a VectorPath,
        command_index: usize,
        point: Vec2,
    },
    EditBezierHandles {
        path: &'a VectorPath,
        command_index: usize,
        control1: Vec2,
        control2: Vec2,
    },
    ClosePath {
        path: &'a VectorPath,
    },
    MeasurePath {
        path: &'a VectorPath,
        tolerance: f64,
        max_depth: u8,
    },
    GenerateColourHarmony {
        colour: Rgb,
        kind: crate::engines::colour_painting::HarmonyKind,
    },
    ToggleRulers {
        options: &'a mut CanvasDisplayOptions,
        enabled: bool,
    },
    ToggleGuides {
        options: &'a mut CanvasDisplayOptions,
        enabled: bool,
    },
    ToggleGrid {
        options: &'a mut CanvasDisplayOptions,
        enabled: bool,
    },
    PanView {
        view: &'a mut CanvasView,
        delta: Vec2,
    },
    ZoomView {
        view: &'a mut CanvasView,
        anchor: Vec2,
        factor: f64,
    },
    SetViewport {
        view: &'a mut CanvasView,
        pan: Vec2,
        zoom: f64,
    },
    CenterCanvas {
        view: &'a mut CanvasView,
        bounds: Rect,
        viewport: Rect,
    },
    NavigateToObject {
        view: &'a mut CanvasView,
        object: &'a crate::editor::GraphicObject,
        viewport: Rect,
    },
    FitCanvas {
        view: &'a mut CanvasView,
        bounds: Rect,
        viewport: Rect,
        padding: f64,
    },
    FitSelection {
        view: &'a mut CanvasView,
        editor: &'a EditorState,
        viewport: Rect,
        padding: f64,
    },
    SelectObjects {
        editor: &'a mut EditorState,
        ids: &'a [ObjectId],
    },
    AddToSelection {
        editor: &'a mut EditorState,
        ids: &'a [ObjectId],
    },
    RemoveFromSelection {
        editor: &'a mut EditorState,
        ids: &'a [ObjectId],
    },
    ToggleSelection {
        editor: &'a mut EditorState,
        ids: &'a [ObjectId],
    },
    SelectByType {
        editor: &'a mut EditorState,
        kind: SelectGeometryKind,
    },
    SelectAll {
        editor: &'a mut EditorState,
    },
    MarqueeSelect {
        editor: &'a mut EditorState,
        bounds: Rect,
    },
    LassoSelect {
        editor: &'a mut EditorState,
        points: &'a [Vec2],
    },
    ResizeSelection {
        editor: &'a mut EditorState,
        width: f64,
        height: f64,
    },
    RotateSelection {
        editor: &'a mut EditorState,
        radians: f64,
    },
    FlipSelection {
        editor: &'a mut EditorState,
        axis: FlipAxis,
    },
    MoveSelection {
        editor: &'a mut EditorState,
        delta: Vec2,
    },
    CreateRectangle {
        origin: Vec2,
        size: Vec2,
    },
    CreateEllipse {
        origin: Vec2,
        size: Vec2,
    },
    CreatePolygon {
        points: &'a [Vec2],
    },
    CreateStar {
        centre: Vec2,
        outer_radius: f64,
        inner_radius: f64,
        points: usize,
        rotation: f64,
    },
    MeasureGeometry {
        geometry: &'a Geometry,
    },
    CreatePenPath {
        path: &'a VectorPath,
    },
    CalculateColourDifference {
        a: Lab,
        b: Lab,
    },
    CropImage {
        image: &'a RgbaImage,
        rect: ImageRect,
    },
    ResizeImage {
        image: &'a RgbaImage,
        width: usize,
        height: usize,
    },
    ConvolveImage {
        image: &'a RgbaImage,
        kernel: &'a [f32],
        width: usize,
        height: usize,
    },
    RotateImage {
        image: &'a RgbaImage,
        clockwise_quarter_turns: u8,
    },
    FlipImage {
        image: &'a RgbaImage,
        horizontal: bool,
    },
    ResampleImage {
        image: &'a RgbaImage,
        width: usize,
        height: usize,
    },
    ConvertColourSpace {
        xyz: Xyz,
    },
    RunImageFft {
        real: &'a [f64],
        imag: &'a [f64],
        width: usize,
        height: usize,
        inverse: bool,
    },
    ApplyMorphology {
        plane: &'a Plane,
        radius_x: usize,
        radius_y: usize,
        dilate: bool,
    },
    ReduceImageNoise {
        image: &'a RgbaImage,
        radius: usize,
    },
    AdjustWhiteBalance {
        image: &'a RgbaImage,
        temperature: f64,
        tint: f64,
    },
    DodgeImageRegion {
        image: &'a RgbaImage,
        centre: Vec2,
        radius: f64,
        strength: f64,
    },
    BurnImageRegion {
        image: &'a RgbaImage,
        centre: Vec2,
        radius: f64,
        strength: f64,
    },
    GaussianBlur {
        image: &'a RgbaImage,
        sigma: f64,
    },
    MotionBlur {
        image: &'a RgbaImage,
        angle_radians: f64,
        length: usize,
    },
    ApplyBlendMode {
        source: &'a RgbaImage,
        destination: &'a RgbaImage,
        mode: BlendMode,
    },
    DistributeObjects {
        items: &'a [LayoutItem],
        start: f64,
        end: f64,
    },
    CreateLayer {
        tree: &'a mut LayerTree,
        node: LayerNode,
        index: usize,
    },
    ReparentLayer {
        tree: &'a mut LayerTree,
        id: LayerId,
        parent: Option<LayerId>,
        index: usize,
    },
    SetLayerVisibility {
        tree: &'a mut LayerTree,
        id: LayerId,
        visible: bool,
    },
    RenameLayer {
        tree: &'a mut LayerTree,
        id: LayerId,
        name: String,
    },
    DeleteLayer {
        tree: &'a mut LayerTree,
        id: LayerId,
    },
    ReorderLayer {
        tree: &'a mut LayerTree,
        id: LayerId,
        index: usize,
    },
    SetLayerLock {
        tree: &'a mut LayerTree,
        id: LayerId,
        locked: bool,
    },
    SetLayerOpacity {
        tree: &'a mut LayerTree,
        id: LayerId,
        opacity: f64,
    },
    ValidateDocument {
        document: &'a Document,
    },
    ExportSvg {
        document: &'a Document,
        styles: &'a HashMap<ObjectId, Rgba>,
    },
    CompareDocumentVersions {
        history: &'a DocumentHistory,
        base: VersionId,
        head: VersionId,
    },
    FindOffCanvasObjects {
        document: &'a Document,
    },
    FindOverflowContent {
        document: &'a Document,
    },
    InspectColourContrast {
        foreground: Rgba,
        background: Rgba,
        large_text: bool,
    },
    AuditMissingAltText {
        alt_text: Option<&'a str>,
    },
    ValidatePluginManifest {
        manifest: &'a PluginManifest,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum EngineOperationOutput {
    Viewport(CanvasView),
    CanvasDisplay(CanvasDisplayOptions),
    Selection(Vec<ObjectId>),
    GeometryBounds(Option<Rect>),
    Geometry(Geometry),
    ValidatedPath(VectorPath),
    PathMetrics(PathMetrics),
    Paths(Vec<VectorPath>),
    ColourHarmony(Vec<Rgb>),
    ColourDifference(f64),
    LinearRgb(Rgb),
    Raster(RgbaImage),
    GrayscalePlane(Plane),
    Spectrum {
        real: Vec<f64>,
        imag: Vec<f64>,
        width: usize,
        height: usize,
    },
    LayoutPositions(Vec<f64>),
    LayerCreated(LayerId),
    LayerDeleted(LayerId),
    LayerState((bool, bool, f64)),
    DocumentValid(bool),
    Svg(String),
    DocumentDiff(DocumentDiff),
    Contrast(ContrastAudit),
    AltTextValid(bool),
    PluginManifestValid,
}

/// Execute one implemented operation after verifying catalogue ownership,
/// capability grants and input budget. The stable tool ID selects the exact
/// typed variant; mismatched payloads are rejected.
pub fn execute(
    engine_id: &str,
    tool_id: &str,
    operation: EngineOperation<'_>,
    context: EngineContext<'_>,
) -> Result<EngineOperationOutput, DispatchError> {
    let prepared = EngineCatalog::prepare_tool(engine_id, tool_id, context)?;
    let id = prepared.tool_id.ok_or(DispatchError::InvalidInput)?;
    let output = match (id, operation) {
        ("canvas_navigation.toggle_rulers", EngineOperation::ToggleRulers { options, enabled }) => {
            CanvasNavigationEngine.toggle_rulers(options, enabled);
            EngineOperationOutput::CanvasDisplay(*options)
        }
        ("canvas_navigation.toggle_guides", EngineOperation::ToggleGuides { options, enabled }) => {
            CanvasNavigationEngine.toggle_guides(options, enabled);
            EngineOperationOutput::CanvasDisplay(*options)
        }
        ("canvas_navigation.toggle_grid", EngineOperation::ToggleGrid { options, enabled }) => {
            CanvasNavigationEngine.toggle_grid(options, enabled);
            EngineOperationOutput::CanvasDisplay(*options)
        }
        ("canvas_navigation.pan_view", EngineOperation::PanView { view, delta }) => {
            if !CanvasNavigationEngine.pan_by(view, delta) {
                return Err(DispatchError::InvalidInput);
            }
            EngineOperationOutput::Viewport(*view)
        }
        (
            "canvas_navigation.zoom_view",
            EngineOperation::ZoomView {
                view,
                anchor,
                factor,
            },
        ) => {
            if !CanvasNavigationEngine.zoom_at(view, anchor, factor) {
                return Err(DispatchError::InvalidInput);
            }
            EngineOperationOutput::Viewport(*view)
        }
        ("canvas_navigation.set_viewport", EngineOperation::SetViewport { view, pan, zoom }) => {
            if !CanvasNavigationEngine.set_view(view, pan, zoom) {
                return Err(DispatchError::InvalidInput);
            }
            EngineOperationOutput::Viewport(*view)
        }
        (
            "canvas_navigation.center_canvas",
            EngineOperation::CenterCanvas {
                view,
                bounds,
                viewport,
            },
        ) => {
            if !CanvasNavigationEngine.center_bounds(view, bounds, viewport) {
                return Err(DispatchError::InvalidInput);
            }
            EngineOperationOutput::Viewport(*view)
        }
        (
            "canvas_navigation.fit_selection",
            EngineOperation::FitSelection {
                view,
                editor,
                viewport,
                padding,
            },
        ) => {
            if !CanvasNavigationEngine.fit_selection(view, editor, viewport, padding) {
                return Err(DispatchError::InvalidInput);
            }
            EngineOperationOutput::Viewport(*view)
        }
        (
            "canvas_navigation.navigate_to_object",
            EngineOperation::NavigateToObject {
                view,
                object,
                viewport,
            },
        ) => {
            if !CanvasNavigationEngine.navigate_to_object(view, object, viewport) {
                return Err(DispatchError::InvalidInput);
            }
            EngineOperationOutput::Viewport(*view)
        }
        (
            "canvas_navigation.fit_canvas",
            EngineOperation::FitCanvas {
                view,
                bounds,
                viewport,
                padding,
            },
        ) => {
            if !CanvasNavigationEngine.fit_bounds(view, bounds, viewport, padding) {
                return Err(DispatchError::InvalidInput);
            }
            EngineOperationOutput::Viewport(*view)
        }
        (
            "selection_transformation.select_objects",
            EngineOperation::SelectObjects { editor, ids },
        ) => EngineOperationOutput::Selection(
            SelectionTransformationEngine.select_existing(editor, ids),
        ),
        (
            "selection_transformation.add_to_selection",
            EngineOperation::AddToSelection { editor, ids },
        ) => EngineOperationOutput::Selection(
            SelectionTransformationEngine.add_to_selection(editor, ids),
        ),
        (
            "selection_transformation.remove_from_selection",
            EngineOperation::RemoveFromSelection { editor, ids },
        ) => EngineOperationOutput::Selection(
            SelectionTransformationEngine.remove_from_selection(editor, ids),
        ),
        (
            "selection_transformation.toggle_selection",
            EngineOperation::ToggleSelection { editor, ids },
        ) => EngineOperationOutput::Selection(
            SelectionTransformationEngine.toggle_selection(editor, ids),
        ),
        (
            "selection_transformation.select_by_type",
            EngineOperation::SelectByType { editor, kind },
        ) => EngineOperationOutput::Selection(
            SelectionTransformationEngine.select_by_type(editor, kind),
        ),
        ("selection_transformation.select_all", EngineOperation::SelectAll { editor }) => {
            EngineOperationOutput::Selection(SelectionTransformationEngine.select_all(editor))
        }
        (
            "selection_transformation.marquee_select",
            EngineOperation::MarqueeSelect { editor, bounds },
        ) => EngineOperationOutput::Selection(
            SelectionTransformationEngine.marquee_select(editor, bounds),
        ),
        (
            "selection_transformation.lasso_select",
            EngineOperation::LassoSelect { editor, points },
        ) => EngineOperationOutput::Selection(
            SelectionTransformationEngine
                .lasso_select(editor, points)
                .ok_or(DispatchError::InvalidInput)?,
        ),
        (
            "selection_transformation.resize_selection",
            EngineOperation::ResizeSelection {
                editor,
                width,
                height,
            },
        ) => {
            SelectionTransformationEngine.resize_selection(editor, width, height)?;
            EngineOperationOutput::Selection(editor.selection.clone())
        }
        (
            "selection_transformation.rotate_selection",
            EngineOperation::RotateSelection { editor, radians },
        ) => {
            SelectionTransformationEngine.rotate_selection(editor, radians)?;
            EngineOperationOutput::Selection(editor.selection.clone())
        }
        (
            "selection_transformation.flip_selection",
            EngineOperation::FlipSelection { editor, axis },
        ) => {
            SelectionTransformationEngine.flip_selection(editor, axis)?;
            EngineOperationOutput::Selection(editor.selection.clone())
        }
        (
            "selection_transformation.move_selection",
            EngineOperation::MoveSelection { editor, delta },
        ) => {
            SelectionTransformationEngine
                .transform_selection(editor, Mat3::translation(delta.x, delta.y))?;
            EngineOperationOutput::Selection(editor.selection.clone())
        }
        (
            "shapes_vector_geometry.create_rectangle",
            EngineOperation::CreateRectangle { origin, size },
        ) => EngineOperationOutput::Geometry(
            ShapesVectorGeometryEngine
                .create_rectangle(origin, size)
                .ok_or(DispatchError::InvalidInput)?,
        ),
        (
            "shapes_vector_geometry.create_ellipse",
            EngineOperation::CreateEllipse { origin, size },
        ) => EngineOperationOutput::Geometry(
            ShapesVectorGeometryEngine
                .create_ellipse(origin, size)
                .ok_or(DispatchError::InvalidInput)?,
        ),
        ("shapes_vector_geometry.create_polygon", EngineOperation::CreatePolygon { points }) => {
            EngineOperationOutput::Geometry(
                ShapesVectorGeometryEngine
                    .create_polygon(points)
                    .ok_or(DispatchError::InvalidInput)?,
            )
        }
        (
            "shapes_vector_geometry.create_star",
            EngineOperation::CreateStar {
                centre,
                outer_radius,
                inner_radius,
                points,
                rotation,
            },
        ) => EngineOperationOutput::Geometry(
            ShapesVectorGeometryEngine
                .create_star(centre, outer_radius, inner_radius, points, rotation)
                .ok_or(DispatchError::InvalidInput)?,
        ),
        (
            "shapes_vector_geometry.measure_geometry",
            EngineOperation::MeasureGeometry { geometry },
        ) => EngineOperationOutput::GeometryBounds(geometry.bounds()),
        ("drawing_vector_paths.freehand_path", EngineOperation::FreehandPath { points }) => {
            EngineOperationOutput::ValidatedPath(
                DrawingVectorPathsEngine
                    .freehand_path(points)
                    .map_err(|_| DispatchError::InvalidInput)?,
            )
        }
        ("drawing_vector_paths.reverse_path", EngineOperation::ReversePath { path }) => {
            EngineOperationOutput::ValidatedPath(
                DrawingVectorPathsEngine
                    .reverse_path(path)
                    .map_err(|_| DispatchError::InvalidInput)?,
            )
        }
        (
            "drawing_vector_paths.simplify_path",
            EngineOperation::SimplifyPath { path, tolerance },
        ) => EngineOperationOutput::ValidatedPath(
            DrawingVectorPathsEngine
                .simplify_path(path, tolerance)
                .map_err(|_| DispatchError::InvalidInput)?,
        ),
        ("drawing_vector_paths.smooth_path", EngineOperation::SmoothPath { path, strength }) => {
            EngineOperationOutput::ValidatedPath(
                DrawingVectorPathsEngine
                    .smooth_path(path, strength)
                    .map_err(|_| DispatchError::InvalidInput)?,
            )
        }
        ("drawing_vector_paths.split_path", EngineOperation::SplitPath { path }) => {
            EngineOperationOutput::Paths(
                DrawingVectorPathsEngine
                    .split_path(path)
                    .map_err(|_| DispatchError::InvalidInput)?,
            )
        }
        ("image_editing.create_alpha_mask", EngineOperation::CreateAlphaMask { image }) => {
            EngineOperationOutput::Raster(
                ImageEditingEngine
                    .create_alpha_mask(image)
                    .ok_or(DispatchError::InvalidInput)?,
            )
        }
        ("image_editing.sharpen_image", EngineOperation::SharpenImage { image, amount }) => {
            EngineOperationOutput::Raster(
                ImageEditingEngine
                    .sharpen(image, amount)
                    .ok_or(DispatchError::InvalidInput)?,
            )
        }
        ("image_editing.denoise_image", EngineOperation::DenoiseImage { image, radius }) => {
            EngineOperationOutput::Raster(
                ImageEditingEngine
                    .denoise(image, radius)
                    .ok_or(DispatchError::InvalidInput)?,
            )
        }
        (
            "image_editing.adjust_image_levels",
            EngineOperation::AdjustImageLevels {
                image,
                black,
                white,
                gamma,
            },
        ) => EngineOperationOutput::Raster(
            ImageEditingEngine
                .adjust_levels(image, black, white, gamma)
                .ok_or(DispatchError::InvalidInput)?,
        ),
        (
            "image_editing.adjust_image_curves",
            EngineOperation::AdjustImageCurves { image, points },
        ) => EngineOperationOutput::Raster(
            ImageEditingEngine
                .adjust_curves(image, points)
                .ok_or(DispatchError::InvalidInput)?,
        ),
        ("drawing_vector_paths.join_paths", EngineOperation::JoinPaths { paths }) => {
            EngineOperationOutput::ValidatedPath(
                DrawingVectorPathsEngine
                    .join_paths(paths)
                    .map_err(|_| DispatchError::InvalidInput)?,
            )
        }
        (
            "drawing_vector_paths.edit_anchor_points",
            EngineOperation::EditAnchorPoint {
                path,
                command_index,
                point,
            },
        ) => EngineOperationOutput::ValidatedPath(
            DrawingVectorPathsEngine
                .edit_anchor(path, command_index, point)
                .map_err(|_| DispatchError::InvalidInput)?,
        ),
        (
            "drawing_vector_paths.edit_bezier_handles",
            EngineOperation::EditBezierHandles {
                path,
                command_index,
                control1,
                control2,
            },
        ) => EngineOperationOutput::ValidatedPath(
            DrawingVectorPathsEngine
                .edit_bezier_handles(path, command_index, control1, control2)
                .map_err(|_| DispatchError::InvalidInput)?,
        ),
        ("drawing_vector_paths.close_path", EngineOperation::ClosePath { path }) => {
            EngineOperationOutput::ValidatedPath(
                DrawingVectorPathsEngine
                    .close_path(path)
                    .map_err(|_| DispatchError::InvalidInput)?,
            )
        }
        (
            "drawing_vector_paths.measure_path",
            EngineOperation::MeasurePath {
                path,
                tolerance,
                max_depth,
            },
        ) => EngineOperationOutput::PathMetrics(
            DrawingVectorPathsEngine
                .measure_path(path, tolerance, max_depth)
                .map_err(|_| DispatchError::InvalidInput)?,
        ),
        ("drawing_vector_paths.create_pen_path", EngineOperation::CreatePenPath { path }) => {
            DrawingVectorPathsEngine
                .validate(path)
                .map_err(|_| DispatchError::InvalidInput)?;
            EngineOperationOutput::ValidatedPath(path.clone())
        }
        (
            "colour_painting.generate_colour_harmony",
            EngineOperation::GenerateColourHarmony { colour, kind },
        ) => EngineOperationOutput::ColourHarmony(
            ColourPaintingEngine
                .generate_harmony(colour, kind)
                .ok_or(DispatchError::InvalidInput)?,
        ),
        (
            "colour_painting.calculate_colour_difference",
            EngineOperation::CalculateColourDifference { a, b },
        ) => EngineOperationOutput::ColourDifference(
            ColourPaintingEngine
                .difference_2000(a, b)
                .ok_or(DispatchError::InvalidInput)?,
        ),
        ("image_editing.crop_image", EngineOperation::CropImage { image, rect }) => {
            EngineOperationOutput::Raster(
                ImageEditingEngine
                    .crop(image, rect)
                    .ok_or(DispatchError::InvalidInput)?,
            )
        }
        (
            "image_editing.resize_image",
            EngineOperation::ResizeImage {
                image,
                width,
                height,
            },
        ) => EngineOperationOutput::Raster(
            ImageEditingEngine
                .resize(image, width, height)
                .ok_or(DispatchError::InvalidInput)?,
        ),
        (
            "image_editing.convolve_image",
            EngineOperation::ConvolveImage {
                image,
                kernel,
                width,
                height,
            },
        ) => EngineOperationOutput::Raster(
            ImageEditingEngine
                .convolve(image, kernel, width, height)
                .ok_or(DispatchError::InvalidInput)?,
        ),
        (
            "image_editing.rotate_image",
            EngineOperation::RotateImage {
                image,
                clockwise_quarter_turns,
            },
        ) => EngineOperationOutput::Raster(
            ImageEditingEngine
                .rotate(image, clockwise_quarter_turns)
                .ok_or(DispatchError::InvalidInput)?,
        ),
        ("image_editing.flip_image", EngineOperation::FlipImage { image, horizontal }) => {
            EngineOperationOutput::Raster(
                ImageEditingEngine
                    .flip(image, horizontal)
                    .ok_or(DispatchError::InvalidInput)?,
            )
        }
        (
            "image_editing.resample_image",
            EngineOperation::ResampleImage {
                image,
                width,
                height,
            },
        ) => EngineOperationOutput::Raster(
            ImageEditingEngine
                .resample_nearest(image, width, height)
                .ok_or(DispatchError::InvalidInput)?,
        ),
        ("colour_painting.convert_colour_space", EngineOperation::ConvertColourSpace { xyz }) => {
            EngineOperationOutput::LinearRgb(
                ColourPaintingEngine
                    .xyz_to_linear_srgb(xyz)
                    .ok_or(DispatchError::InvalidInput)?,
            )
        }
        (
            "image_editing.run_image_fft",
            EngineOperation::RunImageFft {
                real,
                imag,
                width,
                height,
                inverse,
            },
        ) => {
            if real.len() != imag.len()
                || width > 4096
                || height > 4096
                || width.checked_mul(height) != Some(real.len())
                || real.len() > 1_048_576
            {
                return Err(DispatchError::InvalidInput);
            }
            let mut real = real.to_vec();
            let mut imag = imag.to_vec();
            ImageEditingEngine
                .fft2d(&mut real, &mut imag, width, height, inverse)
                .ok_or(DispatchError::InvalidInput)?;
            EngineOperationOutput::Spectrum {
                real,
                imag,
                width,
                height,
            }
        }
        (
            "image_editing.apply_morphology",
            EngineOperation::ApplyMorphology {
                plane,
                radius_x,
                radius_y,
                dilate,
            },
        ) => EngineOperationOutput::GrayscalePlane(
            ImageEditingEngine
                .morphology(plane, radius_x, radius_y, dilate)
                .ok_or(DispatchError::InvalidInput)?,
        ),
        (
            "photo_retouching.reduce_image_noise",
            EngineOperation::ReduceImageNoise { image, radius },
        ) => EngineOperationOutput::Raster(
            PhotoRetouchingEngine
                .reduce_noise(image, radius)
                .ok_or(DispatchError::InvalidInput)?,
        ),
        (
            "photo_retouching.adjust_white_balance",
            EngineOperation::AdjustWhiteBalance {
                image,
                temperature,
                tint,
            },
        ) => EngineOperationOutput::Raster(
            PhotoRetouchingEngine
                .adjust_white_balance(image, temperature, tint)
                .ok_or(DispatchError::InvalidInput)?,
        ),
        (
            "photo_retouching.dodge_image_region",
            EngineOperation::DodgeImageRegion {
                image,
                centre,
                radius,
                strength,
            },
        ) => EngineOperationOutput::Raster(
            PhotoRetouchingEngine
                .dodge(image, centre, radius, strength)
                .ok_or(DispatchError::InvalidInput)?,
        ),
        (
            "photo_retouching.burn_image_region",
            EngineOperation::BurnImageRegion {
                image,
                centre,
                radius,
                strength,
            },
        ) => EngineOperationOutput::Raster(
            PhotoRetouchingEngine
                .burn(image, centre, radius, strength)
                .ok_or(DispatchError::InvalidInput)?,
        ),
        (
            "effects_compositing.apply_gaussian_blur",
            EngineOperation::GaussianBlur { image, sigma },
        ) => EngineOperationOutput::Raster(
            EffectsCompositingEngine
                .gaussian_blur(image, sigma)
                .ok_or(DispatchError::InvalidInput)?,
        ),
        (
            "effects_compositing.apply_motion_blur",
            EngineOperation::MotionBlur {
                image,
                angle_radians,
                length,
            },
        ) => EngineOperationOutput::Raster(
            EffectsCompositingEngine
                .motion_blur(image, angle_radians, length)
                .ok_or(DispatchError::InvalidInput)?,
        ),
        (
            "effects_compositing.apply_blend_mode",
            EngineOperation::ApplyBlendMode {
                source,
                destination,
                mode,
            },
        ) => EngineOperationOutput::Raster(
            EffectsCompositingEngine
                .blend_images(source, destination, mode)
                .ok_or(DispatchError::InvalidInput)?,
        ),
        (
            "layout_design_systems.distribute_objects",
            EngineOperation::DistributeObjects { items, start, end },
        ) => EngineOperationOutput::LayoutPositions(
            LayoutDesignSystemsEngine
                .distribute(items, start, end)
                .ok_or(DispatchError::InvalidInput)?,
        ),
        ("layers_components.create_layer", EngineOperation::CreateLayer { tree, node, index }) => {
            let id = node.id;
            LayersComponentsEngine.create_layer(tree, node, index)?;
            EngineOperationOutput::LayerCreated(id)
        }
        (
            "layers_components.reparent_layer",
            EngineOperation::ReparentLayer {
                tree,
                id,
                parent,
                index,
            },
        ) => {
            LayersComponentsEngine.move_layer(tree, id, parent, index)?;
            EngineOperationOutput::LayerState(
                tree.effective_state(id)
                    .ok_or(DispatchError::InvalidInput)?,
            )
        }
        (
            "layers_components.set_layer_visibility",
            EngineOperation::SetLayerVisibility { tree, id, visible },
        ) => {
            let node = tree.get(id).ok_or(DispatchError::InvalidInput)?;
            let (locked, opacity) = (node.locked, node.opacity);
            LayersComponentsEngine.set_layer_state(tree, id, visible, locked, opacity)?;
            EngineOperationOutput::LayerState(
                tree.effective_state(id)
                    .ok_or(DispatchError::InvalidInput)?,
            )
        }
        ("layers_components.rename_layer", EngineOperation::RenameLayer { tree, id, name }) => {
            LayersComponentsEngine.rename_layer(tree, id, name)?;
            EngineOperationOutput::LayerState(
                tree.effective_state(id)
                    .ok_or(DispatchError::InvalidInput)?,
            )
        }
        ("layers_components.delete_layer", EngineOperation::DeleteLayer { tree, id }) => {
            LayersComponentsEngine.delete_leaf_layer(tree, id)?;
            EngineOperationOutput::LayerDeleted(id)
        }
        ("layers_components.reorder_layer", EngineOperation::ReorderLayer { tree, id, index }) => {
            LayersComponentsEngine.reorder_layer(tree, id, index)?;
            EngineOperationOutput::LayerState(
                tree.effective_state(id)
                    .ok_or(DispatchError::InvalidInput)?,
            )
        }
        (
            "layers_components.set_layer_lock",
            EngineOperation::SetLayerLock { tree, id, locked },
        ) => {
            LayersComponentsEngine.set_layer_lock(tree, id, locked)?;
            EngineOperationOutput::LayerState(
                tree.effective_state(id)
                    .ok_or(DispatchError::InvalidInput)?,
            )
        }
        (
            "layers_components.set_layer_opacity",
            EngineOperation::SetLayerOpacity { tree, id, opacity },
        ) => {
            LayersComponentsEngine.set_layer_opacity(tree, id, opacity)?;
            EngineOperationOutput::LayerState(
                tree.effective_state(id)
                    .ok_or(DispatchError::InvalidInput)?,
            )
        }
        (
            "documents_publishing.validate_document",
            EngineOperation::ValidateDocument { document },
        ) => EngineOperationOutput::DocumentValid(
            DocumentsPublishingEngine.validate_document(document),
        ),
        ("documents_publishing.export_svg", EngineOperation::ExportSvg { document, styles }) => {
            EngineOperationOutput::Svg(
                DocumentsPublishingEngine
                    .export_svg(document, styles)
                    .ok_or(DispatchError::InvalidInput)?,
            )
        }
        (
            "collaboration_version_control.compare_document_versions",
            EngineOperation::CompareDocumentVersions {
                history,
                base,
                head,
            },
        ) => EngineOperationOutput::DocumentDiff(
            CollaborationVersionControlEngine.compare_versions(history, base, head)?,
        ),
        (
            "accessibility_quality.find_off_canvas_objects",
            EngineOperation::FindOffCanvasObjects { document },
        ) => EngineOperationOutput::Selection(
            AccessibilityQualityEngine.find_off_canvas_objects(document),
        ),
        (
            "accessibility_quality.find_overflow_content",
            EngineOperation::FindOverflowContent { document },
        ) => EngineOperationOutput::Selection(
            AccessibilityQualityEngine.find_overflow_objects(document),
        ),
        (
            "accessibility_quality.inspect_colour_contrast",
            EngineOperation::InspectColourContrast {
                foreground,
                background,
                large_text,
            },
        ) => EngineOperationOutput::Contrast(
            AccessibilityQualityEngine
                .contrast_audit(foreground, background, large_text)
                .ok_or(DispatchError::InvalidInput)?,
        ),
        (
            "accessibility_quality.audit_missing_alt_text",
            EngineOperation::AuditMissingAltText { alt_text },
        ) => EngineOperationOutput::AltTextValid(AccessibilityQualityEngine.has_alt_text(alt_text)),
        (
            "integration_interoperability.validate_plugin_manifest",
            EngineOperation::ValidatePluginManifest { manifest },
        ) => {
            IntegrationInteroperabilityEngine
                .validate_manifest(manifest)
                .map_err(|_| DispatchError::InvalidInput)?;
            EngineOperationOutput::PluginManifestValid
        }
        _ => return Err(DispatchError::OperationMismatch),
    };
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engines::EngineCapability;

    #[test]
    fn dispatches_five_layer_management_operations() {
        use crate::document_tree::{LayerId, LayerNode, LayerTree};
        let mut tree = LayerTree::default();
        for (id, name) in [(1, "Background"), (2, "Artwork")] {
            tree.insert(
                LayerNode {
                    id: LayerId(id),
                    name: name.into(),
                    parent: None,
                    children: vec![],
                    visible: true,
                    locked: false,
                    opacity: 1.0,
                },
                id as usize - 1,
            )
            .unwrap();
        }
        let granted = [EngineCapability::WriteDocument];
        let context = EngineContext {
            document_revision: 0,
            input_bytes: 0,
            max_input_bytes: 256,
            required_capability: EngineCapability::WriteDocument,
            granted_capabilities: &granted,
        };
        assert!(matches!(
            execute(
                "layers_components",
                "layers_components.rename_layer",
                EngineOperation::RenameLayer {
                    tree: &mut tree,
                    id: LayerId(1),
                    name: "Backdrop".into()
                },
                context
            ),
            Ok(EngineOperationOutput::LayerState(_))
        ));
        assert_eq!(tree.get(LayerId(1)).unwrap().name, "Backdrop");
        assert!(matches!(
            execute(
                "layers_components",
                "layers_components.set_layer_lock",
                EngineOperation::SetLayerLock {
                    tree: &mut tree,
                    id: LayerId(1),
                    locked: true
                },
                context
            ),
            Ok(EngineOperationOutput::LayerState((true, true, 1.0)))
        ));
        assert!(matches!(
            execute(
                "layers_components",
                "layers_components.set_layer_opacity",
                EngineOperation::SetLayerOpacity {
                    tree: &mut tree,
                    id: LayerId(1),
                    opacity: 0.5
                },
                context
            ),
            Ok(EngineOperationOutput::LayerState((true, true, 0.5)))
        ));
        assert!(matches!(
            execute(
                "layers_components",
                "layers_components.reorder_layer",
                EngineOperation::ReorderLayer {
                    tree: &mut tree,
                    id: LayerId(2),
                    index: 0
                },
                context
            ),
            Ok(EngineOperationOutput::LayerState(_))
        ));
        assert_eq!(tree.roots(), &[LayerId(2), LayerId(1)]);
        assert!(matches!(
            execute(
                "layers_components",
                "layers_components.delete_layer",
                EngineOperation::DeleteLayer {
                    tree: &mut tree,
                    id: LayerId(2)
                },
                context
            ),
            Ok(EngineOperationOutput::LayerDeleted(LayerId(2)))
        ));
        assert!(tree.validate());
    }

    #[test]
    fn dispatches_canvas_ruler_guide_and_grid_toggles() {
        let granted = [EngineCapability::ReadDocument];
        let context = EngineContext {
            document_revision: 0,
            input_bytes: 0,
            max_input_bytes: 64,
            required_capability: EngineCapability::ReadDocument,
            granted_capabilities: &granted,
        };
        let mut options = CanvasDisplayOptions::default();
        assert!(matches!(
            execute(
                "canvas_navigation",
                "canvas_navigation.toggle_rulers",
                EngineOperation::ToggleRulers {
                    options: &mut options,
                    enabled: true
                },
                context
            ),
            Ok(EngineOperationOutput::CanvasDisplay(CanvasDisplayOptions {
                rulers: true,
                ..
            }))
        ));
        assert!(matches!(
            execute(
                "canvas_navigation",
                "canvas_navigation.toggle_guides",
                EngineOperation::ToggleGuides {
                    options: &mut options,
                    enabled: true
                },
                context
            ),
            Ok(EngineOperationOutput::CanvasDisplay(CanvasDisplayOptions {
                guides: true,
                ..
            }))
        ));
        assert!(matches!(
            execute(
                "canvas_navigation",
                "canvas_navigation.toggle_grid",
                EngineOperation::ToggleGrid {
                    options: &mut options,
                    enabled: true
                },
                context
            ),
            Ok(EngineOperationOutput::CanvasDisplay(CanvasDisplayOptions {
                grid: true,
                ..
            }))
        ));
    }

    #[test]
    fn dispatches_bounded_gaussian_and_motion_blur_filters() {
        let image = RgbaImage::new(
            3,
            3,
            vec![
                255, 0, 0, 255, 0, 0, 0, 255, 0, 0, 0, 255, 0, 0, 0, 255, 0, 255, 0, 255, 0, 0, 0,
                255, 0, 0, 0, 255, 0, 0, 255, 255, 0, 0, 0, 255,
            ],
        )
        .unwrap();
        let granted = [EngineCapability::WriteResources];
        let context = EngineContext {
            document_revision: 0,
            input_bytes: 36,
            max_input_bytes: 256,
            required_capability: EngineCapability::WriteResources,
            granted_capabilities: &granted,
        };
        assert!(
            matches!(execute("effects_compositing", "effects_compositing.apply_gaussian_blur",
            EngineOperation::GaussianBlur { image: &image, sigma: 1.0 }, context),
            Ok(EngineOperationOutput::Raster(ref output)) if output.width == 3 && output.height == 3)
        );
        assert!(
            matches!(execute("effects_compositing", "effects_compositing.apply_motion_blur",
            EngineOperation::MotionBlur { image: &image, angle_radians: 0.0, length: 2 }, context),
            Ok(EngineOperationOutput::Raster(ref output)) if output.width == 3 && output.height == 3)
        );
        assert_eq!(
            execute(
                "effects_compositing",
                "effects_compositing.apply_gaussian_blur",
                EngineOperation::GaussianBlur {
                    image: &image,
                    sigma: 20.0
                },
                context
            ),
            Err(DispatchError::InvalidInput)
        );
    }

    #[test]
    fn dispatches_four_photo_retouching_operations() {
        let image = RgbaImage::new(
            2,
            2,
            vec![
                100, 100, 100, 255, 100, 100, 100, 255, 100, 100, 100, 255, 100, 100, 100, 255,
            ],
        )
        .unwrap();
        let granted = [EngineCapability::WriteResources];
        let context = EngineContext {
            document_revision: 0,
            input_bytes: 16,
            max_input_bytes: 128,
            required_capability: EngineCapability::WriteResources,
            granted_capabilities: &granted,
        };
        let balanced = execute(
            "photo_retouching",
            "photo_retouching.adjust_white_balance",
            EngineOperation::AdjustWhiteBalance {
                image: &image,
                temperature: 0.3,
                tint: 0.1,
            },
            context,
        )
        .unwrap();
        assert!(
            matches!(balanced, EngineOperationOutput::Raster(ref result) if result.pixels != image.pixels)
        );
        let reduced = execute(
            "photo_retouching",
            "photo_retouching.reduce_image_noise",
            EngineOperation::ReduceImageNoise {
                image: &image,
                radius: 1,
            },
            context,
        )
        .unwrap();
        assert!(matches!(reduced, EngineOperationOutput::Raster(_)));
        let dodged = execute(
            "photo_retouching",
            "photo_retouching.dodge_image_region",
            EngineOperation::DodgeImageRegion {
                image: &image,
                centre: Vec2::new(0.5, 0.5),
                radius: 2.0,
                strength: 0.5,
            },
            context,
        )
        .unwrap();
        assert!(
            matches!(dodged, EngineOperationOutput::Raster(ref result) if result.pixels[0] > image.pixels[0])
        );
        let burned = execute(
            "photo_retouching",
            "photo_retouching.burn_image_region",
            EngineOperation::BurnImageRegion {
                image: &image,
                centre: Vec2::new(0.5, 0.5),
                radius: 2.0,
                strength: 0.5,
            },
            context,
        )
        .unwrap();
        assert!(
            matches!(burned, EngineOperationOutput::Raster(ref result) if result.pixels[0] < image.pixels[0])
        );
    }

    #[test]
    fn dispatches_path_join_anchor_and_bezier_handle_edits() {
        let path = VectorPath {
            commands: vec![
                crate::vector_path::PathCommand::MoveTo(Vec2::ZERO),
                crate::vector_path::PathCommand::CubicTo {
                    control1: Vec2::new(1.0, 2.0),
                    control2: Vec2::new(3.0, 2.0),
                    to: Vec2::new(4.0, 0.0),
                },
            ],
        };
        let paths = [path.clone(), path.clone()];
        let granted = [EngineCapability::WriteDocument];
        let context = EngineContext {
            document_revision: 0,
            input_bytes: 0,
            max_input_bytes: 256,
            required_capability: EngineCapability::WriteDocument,
            granted_capabilities: &granted,
        };
        assert!(matches!(
            execute(
                "drawing_vector_paths",
                "drawing_vector_paths.join_paths",
                EngineOperation::JoinPaths { paths: &paths },
                context
            ),
            Ok(EngineOperationOutput::ValidatedPath(_))
        ));
        assert!(matches!(
            execute(
                "drawing_vector_paths",
                "drawing_vector_paths.edit_anchor_points",
                EngineOperation::EditAnchorPoint {
                    path: &path,
                    command_index: 1,
                    point: Vec2::new(5.0, 1.0)
                },
                context
            ),
            Ok(EngineOperationOutput::ValidatedPath(_))
        ));
        assert!(matches!(
            execute(
                "drawing_vector_paths",
                "drawing_vector_paths.edit_bezier_handles",
                EngineOperation::EditBezierHandles {
                    path: &path,
                    command_index: 1,
                    control1: Vec2::new(1.0, 3.0),
                    control2: Vec2::new(3.0, 3.0)
                },
                context
            ),
            Ok(EngineOperationOutput::ValidatedPath(_))
        ));
    }

    #[test]
    fn dispatches_off_canvas_and_overflow_audits() {
        use crate::editor::{Document, Geometry, GraphicObject, ObjectId};
        let mut document = Document::new(100, 100).unwrap();
        for (id, x) in [(1, 120.0), (2, 90.0), (3, 10.0)] {
            let rect = Rect::from_origin_size(Vec2::new(x, 10.0), Vec2::new(20.0, 20.0)).unwrap();
            document.objects.push(
                GraphicObject::new(ObjectId(id), "shape", Geometry::Rectangle(rect)).unwrap(),
            );
        }
        let granted = [EngineCapability::ReadDocument];
        let context = EngineContext {
            document_revision: 0,
            input_bytes: 0,
            max_input_bytes: 256,
            required_capability: EngineCapability::ReadDocument,
            granted_capabilities: &granted,
        };
        let off = execute(
            "accessibility_quality",
            "accessibility_quality.find_off_canvas_objects",
            EngineOperation::FindOffCanvasObjects {
                document: &document,
            },
            context,
        )
        .unwrap();
        assert_eq!(off, EngineOperationOutput::Selection(vec![ObjectId(1)]));
        let overflow = execute(
            "accessibility_quality",
            "accessibility_quality.find_overflow_content",
            EngineOperation::FindOverflowContent {
                document: &document,
            },
            context,
        )
        .unwrap();
        assert_eq!(
            overflow,
            EngineOperationOutput::Selection(vec![ObjectId(1), ObjectId(2)])
        );
    }

    #[test]
    fn selection_dispatch_supports_add_remove_toggle_all_and_marquee() {
        use crate::editor::{Document, EditorState, Geometry, GraphicObject, ObjectId};

        let mut document = Document::new(100, 100).unwrap();
        let make = |id, x| {
            GraphicObject::new(
                ObjectId(id),
                format!("object-{id}"),
                Geometry::Rectangle(
                    Rect::from_origin_size(Vec2::new(x, 0.0), Vec2::new(10.0, 10.0)).unwrap(),
                ),
            )
            .unwrap()
        };
        document.objects.push(make(1, 0.0));
        document.objects.push(make(2, 30.0));
        let mut editor = EditorState::new(document);
        let granted = [EngineCapability::WriteDocument];
        let context = EngineContext {
            document_revision: 0,
            input_bytes: 0,
            max_input_bytes: 128,
            required_capability: EngineCapability::WriteDocument,
            granted_capabilities: &granted,
        };

        execute(
            "selection_transformation",
            "selection_transformation.add_to_selection",
            EngineOperation::AddToSelection {
                editor: &mut editor,
                ids: &[ObjectId(1), ObjectId(99)],
            },
            context,
        )
        .unwrap();
        assert_eq!(editor.selection, vec![ObjectId(1)]);

        execute(
            "selection_transformation",
            "selection_transformation.toggle_selection",
            EngineOperation::ToggleSelection {
                editor: &mut editor,
                ids: &[ObjectId(1), ObjectId(2)],
            },
            context,
        )
        .unwrap();
        assert_eq!(editor.selection, vec![ObjectId(2)]);

        execute(
            "selection_transformation",
            "selection_transformation.remove_from_selection",
            EngineOperation::RemoveFromSelection {
                editor: &mut editor,
                ids: &[ObjectId(2)],
            },
            context,
        )
        .unwrap();
        assert!(editor.selection.is_empty());

        execute(
            "selection_transformation",
            "selection_transformation.select_all",
            EngineOperation::SelectAll {
                editor: &mut editor,
            },
            context,
        )
        .unwrap();
        assert_eq!(editor.selection, vec![ObjectId(1), ObjectId(2)]);

        execute(
            "selection_transformation",
            "selection_transformation.marquee_select",
            EngineOperation::MarqueeSelect {
                editor: &mut editor,
                bounds: Rect::from_origin_size(Vec2::ZERO, Vec2::new(15.0, 15.0)).unwrap(),
            },
            context,
        )
        .unwrap();
        assert_eq!(editor.selection, vec![ObjectId(1)]);
    }

    #[test]
    fn dispatches_canvas_centering_navigation_and_type_selection() {
        use crate::editor::{Document, EditorState, Geometry, GraphicObject, ObjectId};

        let read = [EngineCapability::ReadDocument];
        let read_context = EngineContext {
            document_revision: 0,
            input_bytes: 0,
            max_input_bytes: 128,
            required_capability: EngineCapability::ReadDocument,
            granted_capabilities: &read,
        };
        let viewport = Rect::from_origin_size(Vec2::ZERO, Vec2::new(200.0, 100.0)).unwrap();
        let bounds = Rect::from_origin_size(Vec2::new(20.0, 10.0), Vec2::new(40.0, 20.0)).unwrap();
        let mut view = CanvasView::default();

        execute(
            "canvas_navigation",
            "canvas_navigation.center_canvas",
            EngineOperation::CenterCanvas {
                view: &mut view,
                bounds,
                viewport,
            },
            read_context,
        )
        .unwrap();
        assert_eq!(view.pan, Vec2::new(60.0, 30.0));

        let object =
            GraphicObject::new(ObjectId(7), "target", Geometry::Rectangle(bounds)).unwrap();
        execute(
            "canvas_navigation",
            "canvas_navigation.navigate_to_object",
            EngineOperation::NavigateToObject {
                view: &mut view,
                object: &object,
                viewport,
            },
            read_context,
        )
        .unwrap();
        assert_eq!(view.pan, Vec2::new(60.0, 30.0));

        let mut document = Document::new(100, 100).unwrap();
        document.objects.push(
            GraphicObject::new(ObjectId(1), "rectangle", Geometry::Rectangle(bounds)).unwrap(),
        );
        document
            .objects
            .push(GraphicObject::new(ObjectId(2), "ellipse", Geometry::Ellipse(bounds)).unwrap());
        let mut editor = EditorState::new(document);
        let write = [EngineCapability::WriteDocument];
        let write_context = EngineContext {
            required_capability: EngineCapability::WriteDocument,
            granted_capabilities: &write,
            ..read_context
        };
        execute(
            "selection_transformation",
            "selection_transformation.select_by_type",
            EngineOperation::SelectByType {
                editor: &mut editor,
                kind: SelectGeometryKind::Ellipse,
            },
            write_context,
        )
        .unwrap();
        assert_eq!(editor.selection, vec![ObjectId(2)]);
    }

    #[test]
    fn dispatches_selection_rotation_and_flip_about_selection_centre() {
        use crate::editor::{Document, EditorState, Geometry, GraphicObject, ObjectId};

        let bounds = Rect::from_origin_size(Vec2::ZERO, Vec2::new(10.0, 20.0)).unwrap();
        let mut document = Document::new(100, 100).unwrap();
        document
            .objects
            .push(GraphicObject::new(ObjectId(4), "shape", Geometry::Rectangle(bounds)).unwrap());
        let mut editor = EditorState::new(document);
        editor.select(vec![ObjectId(4)]);
        let granted = [EngineCapability::WriteDocument];
        let context = EngineContext {
            document_revision: 0,
            input_bytes: 0,
            max_input_bytes: 128,
            required_capability: EngineCapability::WriteDocument,
            granted_capabilities: &granted,
        };

        execute(
            "selection_transformation",
            "selection_transformation.rotate_selection",
            EngineOperation::RotateSelection {
                editor: &mut editor,
                radians: core::f64::consts::FRAC_PI_2,
            },
            context,
        )
        .unwrap();
        let rotated = editor
            .document
            .get(ObjectId(4))
            .unwrap()
            .world_bounds()
            .unwrap();
        assert!((rotated.width() - 20.0).abs() < 1e-9);
        assert!((rotated.height() - 10.0).abs() < 1e-9);
        assert!((rotated.min.x + rotated.max.x - 10.0).abs() < 1e-9);
        assert!((rotated.min.y + rotated.max.y - 20.0).abs() < 1e-9);

        execute(
            "selection_transformation",
            "selection_transformation.flip_selection",
            EngineOperation::FlipSelection {
                editor: &mut editor,
                axis: FlipAxis::Horizontal,
            },
            context,
        )
        .unwrap();
        let flipped = editor
            .document
            .get(ObjectId(4))
            .unwrap()
            .world_bounds()
            .unwrap();
        assert!((flipped.width() - rotated.width()).abs() < 1e-9);
        assert!((flipped.height() - rotated.height()).abs() < 1e-9);
    }

    #[test]
    fn dispatches_path_close_measure_and_colour_harmony() {
        let granted = [EngineCapability::WriteDocument];
        let context = EngineContext {
            document_revision: 0,
            input_bytes: 0,
            max_input_bytes: 512,
            required_capability: EngineCapability::WriteDocument,
            granted_capabilities: &granted,
        };
        let path = VectorPath {
            commands: vec![
                crate::vector_path::PathCommand::MoveTo(Vec2::ZERO),
                crate::vector_path::PathCommand::LineTo(Vec2::new(3.0, 4.0)),
            ],
        };
        let closed = execute(
            "drawing_vector_paths",
            "drawing_vector_paths.close_path",
            EngineOperation::ClosePath { path: &path },
            context,
        )
        .unwrap();
        assert!(
            matches!(closed, EngineOperationOutput::ValidatedPath(ref p) if p.commands.last() == Some(&crate::vector_path::PathCommand::Close))
        );
        let measured = execute(
            "drawing_vector_paths",
            "drawing_vector_paths.measure_path",
            EngineOperation::MeasurePath {
                path: &path,
                tolerance: 0.1,
                max_depth: 8,
            },
            context,
        )
        .unwrap();
        assert!(
            matches!(measured, EngineOperationOutput::PathMetrics(ref m) if (m.length - 5.0).abs() < 1e-9)
        );
        let harmony = execute(
            "colour_painting",
            "colour_painting.generate_colour_harmony",
            EngineOperation::GenerateColourHarmony {
                colour: Rgb {
                    r: 1.0,
                    g: 0.0,
                    b: 0.0,
                },
                kind: crate::engines::colour_painting::HarmonyKind::Triadic,
            },
            context,
        )
        .unwrap();
        assert!(
            matches!(harmony, EngineOperationOutput::ColourHarmony(ref colours) if colours.len() == 3)
        );
    }

    #[test]
    fn dispatches_five_path_and_five_image_editing_tools() {
        let dg = [EngineCapability::WriteDocument];
        let dc = EngineContext {
            document_revision: 0,
            input_bytes: 0,
            max_input_bytes: 1024,
            required_capability: EngineCapability::WriteDocument,
            granted_capabilities: &dg,
        };
        let path = VectorPath {
            commands: vec![
                crate::vector_path::PathCommand::MoveTo(Vec2::ZERO),
                crate::vector_path::PathCommand::LineTo(Vec2::new(1.0, 0.1)),
                crate::vector_path::PathCommand::LineTo(Vec2::new(2.0, 0.0)),
                crate::vector_path::PathCommand::MoveTo(Vec2::new(4.0, 0.0)),
                crate::vector_path::PathCommand::LineTo(Vec2::new(5.0, 0.0)),
            ],
        };
        assert!(matches!(
            execute(
                "drawing_vector_paths",
                "drawing_vector_paths.freehand_path",
                EngineOperation::FreehandPath {
                    points: &[Vec2::ZERO, Vec2::new(2.0, 2.0)]
                },
                dc
            ),
            Ok(EngineOperationOutput::ValidatedPath(_))
        ));
        assert!(matches!(
            execute(
                "drawing_vector_paths",
                "drawing_vector_paths.reverse_path",
                EngineOperation::ReversePath { path: &path },
                dc
            ),
            Ok(EngineOperationOutput::ValidatedPath(_))
        ));
        assert!(matches!(
            execute(
                "drawing_vector_paths",
                "drawing_vector_paths.smooth_path",
                EngineOperation::SmoothPath {
                    path: &path,
                    strength: 0.4
                },
                dc
            ),
            Ok(EngineOperationOutput::ValidatedPath(_))
        ));
        assert!(matches!(
            execute(
                "drawing_vector_paths",
                "drawing_vector_paths.simplify_path",
                EngineOperation::SimplifyPath {
                    path: &path,
                    tolerance: 0.5
                },
                dc
            ),
            Ok(EngineOperationOutput::ValidatedPath(_))
        ));
        assert!(
            matches!(execute("drawing_vector_paths","drawing_vector_paths.split_path",EngineOperation::SplitPath{path:&path},dc),Ok(EngineOperationOutput::Paths(ref paths)) if paths.len()==2)
        );
        let image = RgbaImage::new(2, 1, vec![0, 0, 0, 255, 255, 255, 255, 255]).unwrap();
        let rg = [EngineCapability::WriteResources];
        let ic = EngineContext {
            document_revision: 0,
            input_bytes: 8,
            max_input_bytes: 1024,
            required_capability: EngineCapability::WriteResources,
            granted_capabilities: &rg,
        };
        assert!(matches!(
            execute(
                "image_editing",
                "image_editing.create_alpha_mask",
                EngineOperation::CreateAlphaMask { image: &image },
                ic
            ),
            Ok(EngineOperationOutput::Raster(_))
        ));
        assert!(matches!(
            execute(
                "image_editing",
                "image_editing.sharpen_image",
                EngineOperation::SharpenImage {
                    image: &image,
                    amount: 0.5
                },
                ic
            ),
            Ok(EngineOperationOutput::Raster(_))
        ));
        assert!(matches!(
            execute(
                "image_editing",
                "image_editing.denoise_image",
                EngineOperation::DenoiseImage {
                    image: &image,
                    radius: 1
                },
                ic
            ),
            Ok(EngineOperationOutput::Raster(_))
        ));
        assert!(matches!(
            execute(
                "image_editing",
                "image_editing.adjust_image_levels",
                EngineOperation::AdjustImageLevels {
                    image: &image,
                    black: 0.0,
                    white: 255.0,
                    gamma: 1.0
                },
                ic
            ),
            Ok(EngineOperationOutput::Raster(_))
        ));
        assert!(matches!(
            execute(
                "image_editing",
                "image_editing.adjust_image_curves",
                EngineOperation::AdjustImageCurves {
                    image: &image,
                    points: &[(0, 0), (128, 160), (255, 255)]
                },
                ic
            ),
            Ok(EngineOperationOutput::Raster(_))
        ));
    }

    #[test]
    fn dispatch_checks_contract_and_runs_typed_viewport_operation() {
        let granted = [EngineCapability::ReadDocument];
        let context = EngineContext {
            document_revision: 3,
            input_bytes: 0,
            max_input_bytes: 128,
            required_capability: EngineCapability::ReadDocument,
            granted_capabilities: &granted,
        };
        let mut view = CanvasView::default();
        let result = execute(
            "canvas_navigation",
            "canvas_navigation.zoom_view",
            EngineOperation::ZoomView {
                view: &mut view,
                anchor: Vec2::new(20.0, 10.0),
                factor: 2.0,
            },
            context,
        )
        .unwrap();
        assert!(matches!(result, EngineOperationOutput::Viewport(_)));
        assert_eq!(view.zoom, 2.0);
    }

    #[test]
    fn dispatch_rejects_payload_mismatch() {
        let granted = [EngineCapability::ReadDocument];
        let context = EngineContext {
            document_revision: 0,
            input_bytes: 0,
            max_input_bytes: 128,
            required_capability: EngineCapability::ReadDocument,
            granted_capabilities: &granted,
        };
        let mut view = CanvasView::default();
        assert_eq!(
            execute(
                "canvas_navigation",
                "canvas_navigation.pan_view",
                EngineOperation::ZoomView {
                    view: &mut view,
                    anchor: Vec2::ZERO,
                    factor: 2.0
                },
                context,
            ),
            Err(DispatchError::OperationMismatch)
        );
    }
    #[test]
    fn dispatches_validated_vector_shape_constructors() {
        let granted = [EngineCapability::WriteDocument];
        let context = EngineContext {
            document_revision: 0,
            input_bytes: 0,
            max_input_bytes: 256,
            required_capability: EngineCapability::WriteDocument,
            granted_capabilities: &granted,
        };
        let rectangle = execute(
            "shapes_vector_geometry",
            "shapes_vector_geometry.create_rectangle",
            EngineOperation::CreateRectangle {
                origin: Vec2::ZERO,
                size: Vec2::new(20.0, 10.0),
            },
            context,
        )
        .unwrap();
        assert!(matches!(
            rectangle,
            EngineOperationOutput::Geometry(Geometry::Rectangle(_))
        ));
        let ellipse = execute(
            "shapes_vector_geometry",
            "shapes_vector_geometry.create_ellipse",
            EngineOperation::CreateEllipse {
                origin: Vec2::ZERO,
                size: Vec2::new(20.0, 10.0),
            },
            context,
        )
        .unwrap();
        assert!(matches!(
            ellipse,
            EngineOperationOutput::Geometry(Geometry::Ellipse(_))
        ));
        let polygon_points = [Vec2::ZERO, Vec2::new(10.0, 0.0), Vec2::new(5.0, 8.0)];
        let polygon = execute(
            "shapes_vector_geometry",
            "shapes_vector_geometry.create_polygon",
            EngineOperation::CreatePolygon {
                points: &polygon_points,
            },
            context,
        )
        .unwrap();
        assert!(matches!(
            polygon,
            EngineOperationOutput::Geometry(Geometry::Polygon(_))
        ));
        let star = execute(
            "shapes_vector_geometry",
            "shapes_vector_geometry.create_star",
            EngineOperation::CreateStar {
                centre: Vec2::ZERO,
                outer_radius: 10.0,
                inner_radius: 4.0,
                points: 5,
                rotation: 0.0,
            },
            context,
        )
        .unwrap();
        assert!(
            matches!(star, EngineOperationOutput::Geometry(Geometry::Polygon(points)) if points.len() == 10)
        );
    }
    #[test]
    fn dispatches_image_rotation_and_flip() {
        let image = RgbaImage::new(2, 1, vec![255, 0, 0, 255, 0, 255, 0, 255]).unwrap();
        let granted = [EngineCapability::WriteResources];
        let context = EngineContext {
            document_revision: 0,
            input_bytes: 8,
            max_input_bytes: 64,
            required_capability: EngineCapability::WriteResources,
            granted_capabilities: &granted,
        };
        let rotated = execute(
            "image_editing",
            "image_editing.rotate_image",
            EngineOperation::RotateImage {
                image: &image,
                clockwise_quarter_turns: 1,
            },
            context,
        )
        .unwrap();
        assert!(
            matches!(rotated, EngineOperationOutput::Raster(ref output) if output.width == 1 && output.height == 2)
        );
        let flipped = execute(
            "image_editing",
            "image_editing.flip_image",
            EngineOperation::FlipImage {
                image: &image,
                horizontal: true,
            },
            context,
        )
        .unwrap();
        assert!(
            matches!(flipped, EngineOperationOutput::Raster(ref output) if output.pixel(0, 0) == Some([0, 255, 0, 255]))
        );
    }
    #[test]
    fn dispatches_nearest_resampling_and_colour_conversion() {
        let granted = [
            EngineCapability::WriteResources,
            EngineCapability::WriteDocument,
        ];
        let image_context = EngineContext {
            document_revision: 0,
            input_bytes: 8,
            max_input_bytes: 128,
            required_capability: EngineCapability::WriteResources,
            granted_capabilities: &granted,
        };
        let image = RgbaImage::new(2, 1, vec![10, 20, 30, 255, 200, 210, 220, 255]).unwrap();
        let output = execute(
            "image_editing",
            "image_editing.resample_image",
            EngineOperation::ResampleImage {
                image: &image,
                width: 4,
                height: 1,
            },
            image_context,
        )
        .unwrap();
        assert!(matches!(
            output,
            EngineOperationOutput::Raster(ref result) if result.width == 4 && result.pixel(3, 0) == Some([200, 210, 220, 255])
        ));
        let colour_context = EngineContext {
            required_capability: EngineCapability::WriteDocument,
            ..image_context
        };
        let converted = execute(
            "colour_painting",
            "colour_painting.convert_colour_space",
            EngineOperation::ConvertColourSpace {
                xyz: Xyz {
                    x: 0.95047,
                    y: 1.0,
                    z: 1.08883,
                },
            },
            colour_context,
        )
        .unwrap();
        assert!(matches!(
            converted,
            EngineOperationOutput::LinearRgb(rgb) if (rgb.r - 1.0).abs() < 1e-4 && (rgb.g - 1.0).abs() < 1e-4 && (rgb.b - 1.0).abs() < 1e-4
        ));
    }
    #[test]
    fn dispatches_image_fft_and_grayscale_morphology() {
        let granted = [EngineCapability::WriteResources];
        let context = EngineContext {
            document_revision: 0,
            input_bytes: 36,
            max_input_bytes: 256,
            required_capability: EngineCapability::WriteResources,
            granted_capabilities: &granted,
        };
        let real = [1.0, 2.0, 3.0, 4.0];
        let imag = [0.0; 4];
        let spectrum = execute(
            "image_editing",
            "image_editing.run_image_fft",
            EngineOperation::RunImageFft {
                real: &real,
                imag: &imag,
                width: 2,
                height: 2,
                inverse: false,
            },
            context,
        )
        .unwrap();
        assert!(matches!(
            spectrum,
            EngineOperationOutput::Spectrum {
                width: 2,
                height: 2,
                ..
            }
        ));
        let plane = Plane::new(3, 3, vec![0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0]).unwrap();
        let dilated = execute(
            "image_editing",
            "image_editing.apply_morphology",
            EngineOperation::ApplyMorphology {
                plane: &plane,
                radius_x: 1,
                radius_y: 1,
                dilate: true,
            },
            context,
        )
        .unwrap();
        assert!(matches!(
            dilated,
            EngineOperationOutput::GrayscalePlane(ref output) if output.data == vec![1.0; 9]
        ));
        assert_eq!(
            execute(
                "image_editing",
                "image_editing.run_image_fft",
                EngineOperation::RunImageFft {
                    real: &real,
                    imag: &imag,
                    width: 3,
                    height: 2,
                    inverse: false,
                },
                context,
            ),
            Err(DispatchError::InvalidInput)
        );
    }
    #[test]
    fn dispatches_fit_selection_into_viewport() {
        use crate::editor::{Document, EditorState, Geometry, GraphicObject, ObjectId};
        let shape = Rect::from_origin_size(Vec2::new(10.0, 20.0), Vec2::new(40.0, 20.0)).unwrap();
        let mut document = Document::new(100, 100).unwrap();
        document
            .objects
            .push(GraphicObject::new(ObjectId(9), "selected", Geometry::Rectangle(shape)).unwrap());
        let mut editor = EditorState::new(document);
        editor.select(vec![ObjectId(9)]);
        let mut view = CanvasView::default();
        let viewport = Rect::from_origin_size(Vec2::ZERO, Vec2::new(400.0, 300.0)).unwrap();
        let granted = [EngineCapability::ReadDocument];
        let context = EngineContext {
            document_revision: 0,
            input_bytes: 0,
            max_input_bytes: 128,
            required_capability: EngineCapability::ReadDocument,
            granted_capabilities: &granted,
        };
        let output = execute(
            "canvas_navigation",
            "canvas_navigation.fit_selection",
            EngineOperation::FitSelection {
                view: &mut view,
                editor: &editor,
                viewport,
                padding: 20.0,
            },
            context,
        )
        .unwrap();
        assert!(matches!(output, EngineOperationOutput::Viewport(_)));
        assert!((view.zoom - 9.0).abs() < 1e-9);
    }
    #[test]
    fn dispatches_lasso_selection_and_resize() {
        use crate::editor::{Document, EditorState, Geometry, GraphicObject, ObjectId};
        let mut document = Document::new(200, 200).unwrap();
        for (id, x) in [(1, 10.0), (2, 100.0)] {
            let rect = Rect::from_origin_size(Vec2::new(x, 10.0), Vec2::new(20.0, 20.0)).unwrap();
            document.objects.push(
                GraphicObject::new(ObjectId(id), "shape", Geometry::Rectangle(rect)).unwrap(),
            );
        }
        let mut editor = EditorState::new(document);
        let polygon = [
            Vec2::ZERO,
            Vec2::new(60.0, 0.0),
            Vec2::new(60.0, 60.0),
            Vec2::new(0.0, 60.0),
        ];
        let granted = [EngineCapability::WriteDocument];
        let context = EngineContext {
            document_revision: 0,
            input_bytes: 0,
            max_input_bytes: 512,
            required_capability: EngineCapability::WriteDocument,
            granted_capabilities: &granted,
        };
        let result = execute(
            "selection_transformation",
            "selection_transformation.lasso_select",
            EngineOperation::LassoSelect {
                editor: &mut editor,
                points: &polygon,
            },
            context,
        )
        .unwrap();
        assert_eq!(result, EngineOperationOutput::Selection(vec![ObjectId(1)]));
        execute(
            "selection_transformation",
            "selection_transformation.resize_selection",
            EngineOperation::ResizeSelection {
                editor: &mut editor,
                width: 40.0,
                height: 30.0,
            },
            context,
        )
        .unwrap();
        let bounds = editor.document.selection_bounds(&editor.selection).unwrap();
        assert!((bounds.width() - 40.0).abs() < 1e-9);
        assert!((bounds.height() - 30.0).abs() < 1e-9);
    }
}
