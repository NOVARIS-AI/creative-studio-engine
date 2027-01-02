//! Unified runtime coordinating document edits, layers, spatial queries,
//! rendering and revision snapshots behind stable tool IDs.
use std::collections::{BTreeMap, HashSet};

use crate::{
    animation::ScalarTrack,
    asset_render::ArchivedAsset,
    colour::Rgba,
    document_format::{self, ArchiveError, ProjectArchive},
    document_history::{DocumentDiff, DocumentHistory, HistoryError, VersionId},
    document_tree::{LayerError, LayerId, LayerNode, LayerTree},
    editor::{Document, EditCommand, EditError, EditorState, Geometry, GraphicObject, ObjectId},
    engines::{
        dispatch::{self, DispatchError, EngineOperation, EngineOperationOutput},
        EngineContext,
    },
    geometry::Rect,
    image_pipeline::{ImageRect, RgbaImage},
    layout_solver::{self, LinearConstraint, SolveReport},
    math::{Mat3, Vec2},
    render::{self, RenderError, RenderOptions, RenderTarget},
    resource_store::{Resource, ResourceError, ResourceId, ResourceKind, ResourceStore},
    scene::{Scene, SceneError, SceneNode, SceneNodeId},
    scene_render::{self, SceneNodeRasterizer, SceneRenderError},
    spatial_index::{SpatialEntry, SpatialIndex},
    svg_export,
    text_layout::{self, ShapedGlyph, TextAlign, TextLayout},
    tool_registry::{find_tool, ToolStatus},
};

#[derive(Debug, Clone, PartialEq)]
pub enum ImageOperation {
    Crop(ImageRect),
    Resize {
        width: usize,
        height: usize,
    },
    Convolve {
        kernel: Vec<f32>,
        width: usize,
        height: usize,
    },
    Sobel,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ImageResult {
    Raster(RgbaImage),
    EdgeMagnitude(Vec<f32>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum RuntimeAction {
    AddObject(GraphicObject),
    Select(Vec<ObjectId>),
    TransformSelection(Mat3),
    ReorderObject { id: ObjectId, index: usize },
    HitTest(Vec2),
}

#[derive(Debug, Clone, PartialEq)]
pub enum RuntimeResult {
    Applied { revision: u64 },
    Selected { ids: Vec<ObjectId> },
    HitTest(Option<ObjectId>),
}

/// Stable scene actions shared by canvas adapters, automation and AI tool dispatch.
#[derive(Debug, Clone, PartialEq)]
pub enum SceneRuntimeAction {
    Add {
        node: SceneNode,
        index: usize,
    },
    Select {
        ids: Vec<SceneNodeId>,
    },
    Transform {
        id: SceneNodeId,
        transform: Mat3,
    },
    SetState {
        id: SceneNodeId,
        visible: bool,
        locked: bool,
        opacity: f64,
    },
    Reorder {
        id: SceneNodeId,
        index: usize,
    },
    Remove {
        id: SceneNodeId,
    },
}
#[derive(Debug, Clone, PartialEq)]
pub enum SceneRuntimeResult {
    Applied { revision: u64 },
    Selected { ids: Vec<SceneNodeId> },
    Removed { id: SceneNodeId },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuntimeError {
    UnknownTool,
    ToolNotImplemented,
    ToolActionMismatch,
    InvalidDocument,
    Edit(EditError),
    Layer(LayerError),
    History(HistoryError),
    Render(RenderError),
    RevisionOverflow,
    InvalidLayerAssignment,
    Resource(ResourceError),
    Archive(ArchiveError),
    EngineDispatch(DispatchError),
    StaleEngineContext { expected: u64, actual: u64 },
    Scene(SceneError),
}

impl From<ArchiveError> for RuntimeError {
    fn from(value: ArchiveError) -> Self {
        Self::Archive(value)
    }
}

impl From<DispatchError> for RuntimeError {
    fn from(value: DispatchError) -> Self {
        Self::EngineDispatch(value)
    }
}

impl From<EditError> for RuntimeError {
    fn from(value: EditError) -> Self {
        Self::Edit(value)
    }
}
impl From<LayerError> for RuntimeError {
    fn from(value: LayerError) -> Self {
        Self::Layer(value)
    }
}
impl From<HistoryError> for RuntimeError {
    fn from(value: HistoryError) -> Self {
        Self::History(value)
    }
}
impl From<RenderError> for RuntimeError {
    fn from(value: RenderError) -> Self {
        Self::Render(value)
    }
}

/// The single orchestration boundary used by manual editors and AI/API adapters.
/// The runtime owns the authoritative editor document; derived indexes are rebuilt
/// after committed edits and never treated as source-of-truth state.
#[derive(Debug, Clone, PartialEq)]
pub struct StudioRuntime {
    editor: EditorState,
    layers: LayerTree,
    object_layers: BTreeMap<ObjectId, LayerId>,
    spatial: SpatialIndex,
    resources: ResourceStore,
    assets: Vec<ArchivedAsset>,
    scene: Scene,
    scene_selection: Vec<SceneNodeId>,
    history: DocumentHistory,
    revision: u64,
    next_layer_id: u64,
}

impl StudioRuntime {
    pub fn new(document: Document) -> Result<Self, RuntimeError> {
        if !document.validate() {
            return Err(RuntimeError::InvalidDocument);
        }
        let spatial = build_spatial_index(&document)?;
        let mut history = DocumentHistory::new();
        history.record(&document)?;
        let scene =
            Scene::new(document.width, document.height).ok_or(RuntimeError::InvalidDocument)?;
        Ok(Self {
            editor: EditorState::new(document),
            layers: LayerTree::default(),
            object_layers: BTreeMap::new(),
            spatial,
            resources: ResourceStore::new(32 * 1024 * 1024).expect("nonzero resource budget"),
            assets: Vec::new(),
            scene,
            scene_selection: Vec::new(),
            history,
            revision: 0,
            next_layer_id: 1,
        })
    }

    pub fn document(&self) -> &Document {
        &self.editor.document
    }
    pub fn selection(&self) -> &[ObjectId] {
        &self.editor.selection
    }
    pub fn layers(&self) -> &LayerTree {
        &self.layers
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn resources(&self) -> &ResourceStore {
        &self.resources
    }

    /// Read the first-class mixed-asset scene owned by this runtime.
    pub fn scene(&self) -> &Scene {
        &self.scene
    }

    /// Current selection in the first-class scene, shared by canvas and automation adapters.
    pub fn scene_selection(&self) -> &[SceneNodeId] {
        &self.scene_selection
    }

    /// Select existing, visible and unlocked scene nodes without mutating document revision.
    pub fn select_scene_nodes(&mut self, ids: Vec<SceneNodeId>) -> Result<(), RuntimeError> {
        let mut unique = HashSet::new();
        for id in &ids {
            let node = self
                .scene
                .get(*id)
                .ok_or(RuntimeError::Scene(SceneError::MissingNode))?;
            if !node.visible || node.locked || !unique.insert(*id) {
                return Err(RuntimeError::InvalidDocument);
            }
        }
        self.scene_selection = ids;
        Ok(())
    }

    /// Set the authoritative transform for a scene node as one revisioned mutation.
    pub fn set_scene_node_transform(
        &mut self,
        id: SceneNodeId,
        transform: Mat3,
    ) -> Result<(), RuntimeError> {
        if crate::editor::inverse_affine(transform).is_none() {
            return Err(RuntimeError::InvalidDocument);
        }
        let next = self.next_revision()?;
        let node = self
            .scene
            .nodes
            .iter_mut()
            .find(|node| node.id == id)
            .ok_or(RuntimeError::Scene(SceneError::MissingNode))?;
        let before = node.transform;
        node.transform = transform;
        if !node.validate() {
            node.transform = before;
            return Err(RuntimeError::InvalidDocument);
        }
        self.revision = next;
        Ok(())
    }

    /// Render the runtime-owned mixed scene through the same ordered compositor used by app adapters.
    pub fn render_mixed_scene<R: SceneNodeRasterizer>(
        &self,
        background: Rgba,
        rasterizer: &mut R,
    ) -> Result<RenderTarget, SceneRenderError<R::Error>> {
        scene_render::render_scene(&self.scene, background, rasterizer)
    }

    /// Render and encode the authoritative mixed scene as PNG (CPU host feature required).
    #[cfg(feature = "cpu-scene-render")]
    pub fn export_mixed_scene_png(
        &self,
        background: Rgba,
        host: crate::scene_render_cpu::CpuSceneHostServices,
    ) -> Result<Vec<u8>, String> {
        let target = self
            .render_mixed_scene_cpu(background, host)
            .map_err(|error| format!("{error:?}"))?;
        let mut rgba = Vec::with_capacity(target.pixels().len() * 4);
        for pixel in target.pixels() {
            rgba.extend_from_slice(&[pixel.r, pixel.g, pixel.b, pixel.a]);
        }
        let image = image::RgbaImage::from_raw(target.width, target.height, rgba)
            .ok_or("invalid scene PNG surface")?;
        let mut cursor = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(image)
            .write_to(&mut cursor, image::ImageFormat::Png)
            .map_err(|error| error.to_string())?;
        Ok(cursor.into_inner())
    }

    /// Built-in optional CPU image/font renderer for hosts that register their own font bytes.
    #[cfg(feature = "cpu-scene-render")]
    pub fn render_mixed_scene_cpu(
        &self,
        background: Rgba,
        host: crate::scene_render_cpu::CpuSceneHostServices,
    ) -> Result<
        RenderTarget,
        SceneRenderError<
            crate::scene_render::HostedRasterError<crate::scene_render_cpu::CpuHostError>,
        >,
    > {
        let mut rasterizer = crate::scene_render::HostedSceneRasterizer::new(&self.resources, host);
        scene_render::render_scene(&self.scene, background, &mut rasterizer)
    }

    /// Revision-checked scene action entry point for AI/automation and interactive canvas clients.
    pub fn execute_scene_action(
        &mut self,
        expected_revision: u64,
        action: SceneRuntimeAction,
    ) -> Result<SceneRuntimeResult, RuntimeError> {
        if expected_revision != self.revision {
            return Err(RuntimeError::StaleEngineContext {
                expected: self.revision,
                actual: expected_revision,
            });
        }
        match action {
            SceneRuntimeAction::Add { node, index } => {
                self.add_scene_node(node, index)?;
                Ok(SceneRuntimeResult::Applied {
                    revision: self.revision,
                })
            }
            SceneRuntimeAction::Select { ids } => {
                self.select_scene_nodes(ids)?;
                Ok(SceneRuntimeResult::Selected {
                    ids: self.scene_selection.clone(),
                })
            }
            SceneRuntimeAction::Transform { id, transform } => {
                self.set_scene_node_transform(id, transform)?;
                Ok(SceneRuntimeResult::Applied {
                    revision: self.revision,
                })
            }
            SceneRuntimeAction::SetState {
                id,
                visible,
                locked,
                opacity,
            } => {
                if !opacity.is_finite() || !(0.0..=1.0).contains(&opacity) {
                    return Err(RuntimeError::InvalidDocument);
                }
                let next = self.next_revision()?;
                let node = self
                    .scene
                    .nodes
                    .iter_mut()
                    .find(|node| node.id == id)
                    .ok_or(RuntimeError::Scene(SceneError::MissingNode))?;
                let before = (node.visible, node.locked, node.opacity);
                node.visible = visible;
                node.locked = locked;
                node.opacity = opacity;
                if !node.validate() {
                    (node.visible, node.locked, node.opacity) = before;
                    return Err(RuntimeError::InvalidDocument);
                }
                if !visible || locked {
                    self.scene_selection.retain(|selected| *selected != id)
                }
                self.revision = next;
                Ok(SceneRuntimeResult::Applied {
                    revision: self.revision,
                })
            }
            SceneRuntimeAction::Reorder { id, index } => {
                self.reorder_scene_node(id, index)?;
                Ok(SceneRuntimeResult::Applied {
                    revision: self.revision,
                })
            }
            SceneRuntimeAction::Remove { id } => {
                self.remove_scene_node(id)?;
                Ok(SceneRuntimeResult::Removed { id })
            }
        }
    }

    /// Insert a scene node atomically and advance the runtime revision.
    pub fn add_scene_node(&mut self, node: SceneNode, index: usize) -> Result<(), RuntimeError> {
        if let crate::scene::SceneNodeKind::Image { resource_id }
        | crate::scene::SceneNodeKind::Svg { resource_id, .. } = &node.kind
        {
            let resource = self
                .resources
                .get(*resource_id)
                .ok_or(RuntimeError::Resource(ResourceError::MissingResource))?;
            let valid_kind = match &node.kind {
                crate::scene::SceneNodeKind::Image { .. } => {
                    resource.kind == ResourceKind::RasterImage
                }
                crate::scene::SceneNodeKind::Svg { .. } => {
                    resource.kind == ResourceKind::VectorImage
                        && resource.mime_type.eq_ignore_ascii_case("image/svg+xml")
                }
                _ => false,
            };
            if !valid_kind {
                return Err(RuntimeError::InvalidDocument);
            }
        }
        let next_revision = self.next_revision()?;
        self.scene
            .insert(node, index)
            .map_err(RuntimeError::Scene)?;
        self.revision = next_revision;
        Ok(())
    }

    /// Replace the full scene as one validated revision, retaining the old scene on failure.
    pub fn replace_scene(&mut self, scene: Scene) -> Result<(), RuntimeError> {
        if scene.width != self.editor.document.width
            || scene.height != self.editor.document.height
            || !scene.validate()
        {
            return Err(RuntimeError::InvalidDocument);
        }
        for node in &scene.nodes {
            match &node.kind {
                crate::scene::SceneNodeKind::Image { resource_id } => {
                    let resource = self
                        .resources
                        .get(*resource_id)
                        .ok_or(RuntimeError::Resource(ResourceError::MissingResource))?;
                    if resource.kind != ResourceKind::RasterImage {
                        return Err(RuntimeError::InvalidDocument);
                    }
                }
                crate::scene::SceneNodeKind::Svg { resource_id, .. } => {
                    let resource = self
                        .resources
                        .get(*resource_id)
                        .ok_or(RuntimeError::Resource(ResourceError::MissingResource))?;
                    if resource.kind != ResourceKind::VectorImage
                        || !resource.mime_type.eq_ignore_ascii_case("image/svg+xml")
                    {
                        return Err(RuntimeError::InvalidDocument);
                    }
                }
                _ => {}
            }
        }
        let next_revision = self.next_revision()?;
        self.scene = scene;
        self.scene_selection
            .retain(|id| self.scene.get(*id).is_some());
        self.revision = next_revision;
        Ok(())
    }

    pub fn remove_scene_node(&mut self, id: SceneNodeId) -> Result<SceneNode, RuntimeError> {
        let next_revision = self.next_revision()?;
        let node = self.scene.remove(id).map_err(RuntimeError::Scene)?;
        self.scene_selection.retain(|selected| *selected != id);
        self.revision = next_revision;
        Ok(node)
    }

    pub fn reorder_scene_node(
        &mut self,
        id: SceneNodeId,
        index: usize,
    ) -> Result<(), RuntimeError> {
        let next_revision = self.next_revision()?;
        self.scene.reorder(id, index).map_err(RuntimeError::Scene)?;
        self.revision = next_revision;
        Ok(())
    }

    pub fn assets(&self) -> &[ArchivedAsset] {
        &self.assets
    }

    pub fn add_asset(&mut self, asset: ArchivedAsset) -> Result<(), RuntimeError> {
        let next_revision = self.next_revision()?;
        self.assets.push(asset);
        self.revision = next_revision;
        Ok(())
    }

    pub fn replace_assets(&mut self, assets: Vec<ArchivedAsset>) -> Result<(), RuntimeError> {
        let next_revision = self.next_revision()?;
        self.assets = assets;
        self.revision = next_revision;
        Ok(())
    }

    /// Serialize the complete editable project state in a versioned, bounded archive.
    pub fn save_project(&self) -> Result<Vec<u8>, ArchiveError> {
        let project = ProjectArchive {
            document: self.editor.document.clone(),
            layers: self.layers.clone(),
            object_layers: self.object_layers.clone(),
            resource_budget_bytes: self.resources.max_bytes(),
            resources: self
                .resources
                .resources()
                .cloned()
                .collect::<Vec<Resource>>(),
            assets: self.assets.clone(),
            scene: self.scene.clone(),
        };
        document_format::encode_project(&project)
    }

    /// Restore a project archive and rebuild all derived runtime indexes.
    pub fn load_project(bytes: &[u8]) -> Result<Self, RuntimeError> {
        let project = document_format::decode_project(bytes)?;
        let mut runtime = Self::new(project.document)?;
        runtime.layers = project.layers;
        runtime.object_layers = project.object_layers;
        runtime.resources =
            ResourceStore::from_resources(project.resource_budget_bytes, project.resources)
                .map_err(RuntimeError::Resource)?;
        runtime.assets = project.assets;
        runtime.scene = project.scene;
        runtime.next_layer_id = runtime
            .layers
            .nodes()
            .map(|node| node.id.0)
            .max()
            .unwrap_or(0)
            .checked_add(1)
            .ok_or(RuntimeError::RevisionOverflow)?;
        Ok(runtime)
    }

    fn next_revision(&self) -> Result<u64, RuntimeError> {
        self.revision
            .checked_add(1)
            .ok_or(RuntimeError::RevisionOverflow)
    }

    /// Reserve a stable object ID and validate a new object before dispatch.
    pub fn make_object(
        &mut self,
        name: impl Into<String>,
        geometry: Geometry,
    ) -> Result<GraphicObject, RuntimeError> {
        if !geometry.validate() {
            return Err(RuntimeError::InvalidDocument);
        }
        let id = self.editor.document.allocate_id();
        GraphicObject::new(id, name, geometry).ok_or(RuntimeError::InvalidDocument)
    }

    pub fn insert_resource(
        &mut self,
        kind: ResourceKind,
        mime_type: impl Into<String>,
        bytes: Vec<u8>,
    ) -> Result<ResourceId, RuntimeError> {
        self.resources
            .insert(kind, mime_type, bytes)
            .map_err(RuntimeError::Resource)
    }

    pub fn replace_resource(
        &mut self,
        id: ResourceId,
        expected_revision: u64,
        bytes: Vec<u8>,
    ) -> Result<u64, RuntimeError> {
        self.resources
            .replace(id, expected_revision, bytes)
            .map_err(RuntimeError::Resource)
    }

    pub fn remove_resource(&mut self, id: ResourceId) -> Result<(), RuntimeError> {
        let scene_uses_resource = self.scene.nodes.iter().any(|node| match &node.kind {
            crate::scene::SceneNodeKind::Image { resource_id }
            | crate::scene::SceneNodeKind::Svg { resource_id, .. } => *resource_id == id,
            _ => false,
        });
        let archived_uses_resource = self.assets.iter().any(
            |asset| matches!(asset, ArchivedAsset::Svg { resource_id, .. } if *resource_id == id),
        );
        if scene_uses_resource || archived_uses_resource {
            return Err(RuntimeError::InvalidDocument);
        }
        self.resources
            .remove(id)
            .map(|_| ())
            .map_err(RuntimeError::Resource)
    }

    pub fn solve_layout(
        &self,
        initial: &[f64],
        constraints: &[LinearConstraint],
        max_iterations: usize,
        tolerance: f64,
    ) -> Option<SolveReport> {
        layout_solver::solve_constraints(initial, constraints, max_iterations, tolerance)
    }

    pub fn layout_text(
        &self,
        glyphs: &[ShapedGlyph],
        width: f64,
        line_height: f64,
        align: TextAlign,
    ) -> Option<TextLayout> {
        text_layout::layout_shaped_glyphs(glyphs, width, line_height, align)
    }

    pub fn sample_animation(&self, track: &ScalarTrack, time: f64) -> Option<f64> {
        track.sample(time)
    }

    pub fn process_image(
        &self,
        image: &RgbaImage,
        operation: ImageOperation,
    ) -> Option<ImageResult> {
        match operation {
            ImageOperation::Crop(rect) => image.crop(rect).map(ImageResult::Raster),
            ImageOperation::Resize { width, height } => image
                .resize_bilinear(width, height)
                .map(ImageResult::Raster),
            ImageOperation::Convolve {
                kernel,
                width,
                height,
            } => image
                .convolve(&kernel, width, height)
                .map(ImageResult::Raster),
            ImageOperation::Sobel => image.sobel_magnitude().map(ImageResult::EdgeMagnitude),
        }
    }

    pub fn export_svg(&self, styles: &std::collections::HashMap<ObjectId, Rgba>) -> Option<String> {
        svg_export::export_svg(&self.editor.document, styles)
    }
    pub fn current_version(&self) -> Option<VersionId> {
        self.history.current().map(|v| v.id)
    }
    pub fn history_diff(&self, a: VersionId, b: VersionId) -> Result<DocumentDiff, RuntimeError> {
        Ok(self.history.diff(a, b)?)
    }

    /// Execute a typed domain-engine operation through the StudioRuntime gateway.
    ///
    /// The caller must bind the operation payload to the current runtime snapshot.
    /// Revision checking prevents stale editor/API adapters from applying work
    /// against a document version that has since changed. Document mutations
    /// that belong to the authoritative editor still use the runtime's
    /// transactional edit methods so spatial indexes, history and revisions
    /// remain coherent.
    pub fn dispatch_engine_operation(
        &self,
        engine_id: &str,
        tool_id: &str,
        operation: EngineOperation<'_>,
        context: EngineContext<'_>,
    ) -> Result<EngineOperationOutput, RuntimeError> {
        if context.document_revision != self.revision {
            return Err(RuntimeError::StaleEngineContext {
                expected: self.revision,
                actual: context.document_revision,
            });
        }
        Ok(dispatch::execute(engine_id, tool_id, operation, context)?)
    }

    /// Execute a typed action only through a registry entry marked implemented.
    /// Registry metadata and runtime dispatch must agree on the operation key.
    pub fn execute_tool(
        &mut self,
        tool_id: &str,
        action: RuntimeAction,
    ) -> Result<RuntimeResult, RuntimeError> {
        let tool = find_tool(tool_id).ok_or(RuntimeError::UnknownTool)?;
        if tool.status != ToolStatus::Implemented {
            return Err(RuntimeError::ToolNotImplemented);
        }
        let operation_matches = match &action {
            RuntimeAction::AddObject(object) => match &object.geometry {
                Geometry::Rectangle(_) => tool.operation == Some("geometry.rectangle"),
                Geometry::Ellipse(_) => tool.operation == Some("geometry.ellipse"),
                Geometry::Polygon(_) => tool.operation == Some("geometry.polygon"),
            },
            RuntimeAction::Select(_) => tool.operation == Some("editor.select"),
            RuntimeAction::TransformSelection(_) => {
                tool.operation == Some("editor.transform_selection")
            }
            RuntimeAction::ReorderObject { .. } => tool.operation == Some("editor.reorder"),
            RuntimeAction::HitTest(_) => tool.operation == Some("document.hit_test"),
        };
        if !operation_matches {
            return Err(RuntimeError::ToolActionMismatch);
        }

        match action {
            RuntimeAction::Select(ids) => {
                self.editor.select(ids);
                Ok(RuntimeResult::Selected {
                    ids: self.editor.selection.clone(),
                })
            }
            RuntimeAction::HitTest(point) => Ok(RuntimeResult::HitTest(self.hit_test(point))),
            RuntimeAction::AddObject(object) => {
                self.commit_edit(EditCommand::Add(object))?;
                Ok(RuntimeResult::Applied {
                    revision: self.revision,
                })
            }
            RuntimeAction::TransformSelection(delta) => {
                let before = self.editor.document.clone();
                let editor_before = self.editor.clone();
                if let Err(error) = self.editor.transform_selection(delta) {
                    self.editor = editor_before;
                    return Err(RuntimeError::Edit(error));
                }
                if let Err(error) = self.finish_mutation(before) {
                    self.editor = editor_before;
                    return Err(error);
                }
                Ok(RuntimeResult::Applied {
                    revision: self.revision,
                })
            }
            RuntimeAction::ReorderObject { id, index } => {
                self.commit_edit(EditCommand::Reorder { id, index })?;
                Ok(RuntimeResult::Applied {
                    revision: self.revision,
                })
            }
        }
    }

    /// Creates a layer/group. A missing parent creates a root layer.
    pub fn create_layer(
        &mut self,
        name: impl Into<String>,
        parent: Option<LayerId>,
    ) -> Result<LayerId, RuntimeError> {
        let id = LayerId(self.next_layer_id);
        let next = self
            .next_layer_id
            .checked_add(1)
            .ok_or(RuntimeError::RevisionOverflow)?;
        let index = match parent {
            Some(parent_id) => self
                .layers
                .get(parent_id)
                .map(|node| node.children.len())
                .ok_or(RuntimeError::InvalidLayerAssignment)?,
            None => self.layers.roots().len(),
        };
        let next_revision = self.next_revision()?;
        let node = LayerNode {
            id,
            name: name.into(),
            parent,
            children: Vec::new(),
            visible: true,
            locked: false,
            opacity: 1.0,
        };
        self.layers.insert(node, index)?;
        if !self.layers.validate() {
            return Err(RuntimeError::InvalidDocument);
        }
        self.next_layer_id = next;
        self.revision = next_revision;
        Ok(id)
    }

    pub fn assign_object_to_layer(
        &mut self,
        object: ObjectId,
        layer: LayerId,
    ) -> Result<(), RuntimeError> {
        if self.editor.document.get(object).is_none() || self.layers.get(layer).is_none() {
            return Err(RuntimeError::InvalidLayerAssignment);
        }
        let next_revision = self.next_revision()?;
        self.object_layers.insert(object, layer);
        self.revision = next_revision;
        Ok(())
    }

    pub fn reparent_layer(
        &mut self,
        layer: LayerId,
        parent: Option<LayerId>,
        index: usize,
    ) -> Result<(), RuntimeError> {
        let next_revision = self.next_revision()?;
        let before = self.layers.clone();
        self.layers.reparent(layer, parent, index)?;
        if !self.layers.validate() {
            self.layers = before;
            return Err(RuntimeError::InvalidDocument);
        }
        self.revision = next_revision;
        Ok(())
    }

    pub fn rename_layer(&mut self, layer: LayerId, name: String) -> Result<(), RuntimeError> {
        let next_revision = self.next_revision()?;
        self.layers.rename(layer, name)?;
        self.revision = next_revision;
        Ok(())
    }

    pub fn reorder_layer(&mut self, layer: LayerId, index: usize) -> Result<(), RuntimeError> {
        let next_revision = self.next_revision()?;
        self.layers.reorder(layer, index)?;
        self.revision = next_revision;
        Ok(())
    }

    pub fn delete_layer_subtree(&mut self, layer: LayerId) -> Result<(), RuntimeError> {
        let next_revision = self.next_revision()?;
        let removed = self.layers.remove_subtree(layer)?;
        let removed_ids: HashSet<LayerId> = removed.into_iter().map(|node| node.id).collect();
        self.object_layers
            .retain(|_, assigned| !removed_ids.contains(assigned));
        self.revision = next_revision;
        Ok(())
    }

    pub fn set_layer_state(
        &mut self,
        layer: LayerId,
        visible: bool,
        locked: bool,
        opacity: f64,
    ) -> Result<(), RuntimeError> {
        let next_revision = self.next_revision()?;
        self.layers.set_state(layer, visible, locked, opacity)?;
        self.revision = next_revision;
        Ok(())
    }

    /// Broad-phase BVH lookup followed by exact geometry hit testing and z-order.
    /// Layer visibility and locks are inherited before an object can be selected.
    pub fn hit_test(&self, point: Vec2) -> Option<ObjectId> {
        let candidates: HashSet<u64> = self.spatial.query_point(point).into_iter().collect();
        self.editor
            .document
            .objects
            .iter()
            .rev()
            .find_map(|object| {
                if !candidates.contains(&object.id.0) || object.locked || !object.hit_test(point) {
                    return None;
                }
                if let Some(layer) = self.object_layers.get(&object.id) {
                    let (visible, locked, _) = self.layers.effective_state(*layer)?;
                    if !visible || locked {
                        return None;
                    }
                }
                Some(object.id)
            })
    }

    /// Returns exact object IDs intersecting a world-space marquee rectangle.
    pub fn query_rect(&self, rect: Rect) -> Vec<ObjectId> {
        let candidates: HashSet<u64> = self.spatial.query_rect(rect).into_iter().collect();
        self.editor
            .document
            .objects
            .iter()
            .filter_map(|object| {
                if !candidates.contains(&object.id.0) || object.locked {
                    return None;
                }
                if let Some(layer) = self.object_layers.get(&object.id) {
                    let (visible, locked, _) = self.layers.effective_state(*layer)?;
                    if !visible || locked {
                        return None;
                    }
                }
                object
                    .world_bounds()
                    .filter(|bounds| bounds.intersects(rect))
                    .map(|_| object.id)
            })
            .collect()
    }

    /// Render with inherited layer visibility and opacity applied to a temporary
    /// document view. The authoritative document is never mutated by rendering.
    pub fn render(&self, options: &RenderOptions) -> Result<RenderTarget, RuntimeError> {
        let mut view = self.editor.document.clone();
        for object in &mut view.objects {
            if let Some(layer) = self.object_layers.get(&object.id) {
                let (visible, _, opacity) = self
                    .layers
                    .effective_state(*layer)
                    .ok_or(RuntimeError::InvalidLayerAssignment)?;
                object.visible &= visible;
                object.opacity *= opacity;
            }
        }
        Ok(render::render_document(&view, options)?)
    }

    pub fn undo(&mut self) -> Result<bool, RuntimeError> {
        let before = self.editor.document.clone();
        let editor_before = self.editor.clone();
        let undone = match self.editor.undo() {
            Ok(value) => value,
            Err(error) => {
                self.editor = editor_before;
                return Err(RuntimeError::Edit(error));
            }
        };
        if !undone {
            return Ok(false);
        }
        if let Err(error) = self.finish_mutation(before) {
            self.editor = editor_before;
            return Err(error);
        }
        Ok(true)
    }

    pub fn redo(&mut self) -> Result<bool, RuntimeError> {
        let before = self.editor.document.clone();
        let editor_before = self.editor.clone();
        let redone = match self.editor.redo() {
            Ok(value) => value,
            Err(error) => {
                self.editor = editor_before;
                return Err(RuntimeError::Edit(error));
            }
        };
        if !redone {
            return Ok(false);
        }
        if let Err(error) = self.finish_mutation(before) {
            self.editor = editor_before;
            return Err(error);
        }
        Ok(true)
    }

    fn commit_edit(&mut self, command: EditCommand) -> Result<(), RuntimeError> {
        let before = self.editor.document.clone();
        let editor_before = self.editor.clone();
        self.editor.execute(command)?;
        if let Err(error) = self.finish_mutation(before) {
            self.editor = editor_before;
            return Err(error);
        }
        Ok(())
    }

    fn finish_mutation(&mut self, before: Document) -> Result<(), RuntimeError> {
        if !self.editor.document.validate() {
            self.editor.document = before;
            return Err(RuntimeError::InvalidDocument);
        }
        let next_revision = self
            .revision
            .checked_add(1)
            .ok_or(RuntimeError::RevisionOverflow)?;
        let next_spatial = match build_spatial_index(&self.editor.document) {
            Ok(index) => index,
            Err(error) => {
                self.editor.document = before;
                return Err(error);
            }
        };
        if let Err(error) = self.history.record(&self.editor.document) {
            self.editor.document = before;
            return Err(RuntimeError::History(error));
        }
        self.spatial = next_spatial;
        self.revision = next_revision;
        Ok(())
    }
}

fn build_spatial_index(document: &Document) -> Result<SpatialIndex, RuntimeError> {
    let entries: Vec<_> = document
        .objects
        .iter()
        .filter_map(|object| {
            object.world_bounds().map(|bounds| SpatialEntry {
                id: object.id.0,
                bounds,
            })
        })
        .collect();
    SpatialIndex::build(&entries, 8).ok_or(RuntimeError::InvalidDocument)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{geometry::Rect, math::Vec2, render::RenderOptions};

    fn runtime() -> StudioRuntime {
        StudioRuntime::new(Document::new(64, 64).unwrap()).unwrap()
    }
    fn rectangle(rt: &mut StudioRuntime, name: &str, x: f64) -> GraphicObject {
        let geometry = Geometry::Rectangle(
            Rect::from_origin_size(Vec2::new(x, 4.0), Vec2::new(12.0, 12.0)).unwrap(),
        );
        GraphicObject::new(rt.editor.document.allocate_id(), name, geometry).unwrap()
    }

    #[test]
    fn scene_nodes_are_revisioned_and_keep_stable_order() {
        use crate::scene::{SceneNode, SceneNodeId, SceneNodeKind};
        let mut rt = runtime();
        let node = SceneNode {
            id: SceneNodeId(40),
            name: "scene shape".into(),
            transform: Mat3::IDENTITY,
            visible: true,
            locked: false,
            opacity: 1.0,
            kind: SceneNodeKind::Shape {
                geometry: Geometry::Rectangle(
                    Rect::from_origin_size(Vec2::ZERO, Vec2::new(8.0, 8.0)).unwrap(),
                ),
                fill: Some(Rgba {
                    r: 1.0,
                    g: 0.0,
                    b: 0.0,
                    a: 1.0,
                }),
                stroke: None,
            },
        };
        rt.add_scene_node(node, 0).unwrap();
        assert_eq!(rt.revision(), 1);
        assert_eq!(rt.scene().nodes[0].id, SceneNodeId(40));
        rt.reorder_scene_node(SceneNodeId(40), 0).unwrap();
        assert_eq!(rt.revision(), 2);
        assert_eq!(
            rt.remove_scene_node(SceneNodeId(40)).unwrap().id,
            SceneNodeId(40)
        );
        assert!(rt.scene().nodes.is_empty());
    }

    #[test]
    fn scene_resource_references_are_checked_and_protected() {
        use crate::scene::{SceneNode, SceneNodeId, SceneNodeKind};
        let mut rt = runtime();
        let id = rt
            .insert_resource(ResourceKind::RasterImage, "image/png", vec![1, 2, 3])
            .unwrap();
        let node = SceneNode {
            id: SceneNodeId(7),
            name: "image".into(),
            transform: Mat3::IDENTITY,
            visible: true,
            locked: false,
            opacity: 1.0,
            kind: SceneNodeKind::Image { resource_id: id },
        };
        rt.add_scene_node(node, 0).unwrap();
        assert_eq!(rt.remove_resource(id), Err(RuntimeError::InvalidDocument));
        assert!(rt.remove_scene_node(SceneNodeId(7)).is_ok());
        assert!(rt.remove_resource(id).is_ok());
    }

    #[test]
    fn replacing_scene_is_atomic_and_requires_document_dimensions() {
        let mut rt = runtime();
        let mut invalid = Scene::new(128, 64).unwrap();
        assert_eq!(
            rt.replace_scene(invalid.clone()),
            Err(RuntimeError::InvalidDocument)
        );
        assert!(rt.scene().nodes.is_empty());
        invalid.width = 64;
        rt.replace_scene(invalid).unwrap();
        assert_eq!(rt.revision(), 1);
    }

    #[test]
    fn runtime_gateway_dispatches_engine_operations_at_current_revision() {
        use crate::engines::{dispatch::EngineOperation, EngineCapability};
        use crate::interaction::CanvasView;

        let rt = runtime();
        let granted = [EngineCapability::ReadDocument];
        let context = EngineContext {
            document_revision: rt.revision(),
            input_bytes: 0,
            max_input_bytes: 128,
            required_capability: EngineCapability::ReadDocument,
            granted_capabilities: &granted,
        };
        let mut view = CanvasView::default();
        let result = rt
            .dispatch_engine_operation(
                "canvas_navigation",
                "canvas_navigation.zoom_view",
                EngineOperation::ZoomView {
                    view: &mut view,
                    anchor: Vec2::new(10.0, 10.0),
                    factor: 2.0,
                },
                context,
            )
            .unwrap();
        assert!(matches!(
            result,
            crate::engines::dispatch::EngineOperationOutput::Viewport(_)
        ));
        assert_eq!(view.zoom, 2.0);
    }

    #[test]
    fn runtime_gateway_rejects_stale_engine_context() {
        use crate::engines::{dispatch::EngineOperation, EngineCapability};
        use crate::interaction::CanvasView;

        let rt = runtime();
        let granted = [EngineCapability::ReadDocument];
        let context = EngineContext {
            document_revision: rt.revision() + 1,
            input_bytes: 0,
            max_input_bytes: 128,
            required_capability: EngineCapability::ReadDocument,
            granted_capabilities: &granted,
        };
        let mut view = CanvasView::default();
        let error = rt.dispatch_engine_operation(
            "canvas_navigation",
            "canvas_navigation.zoom_view",
            EngineOperation::ZoomView {
                view: &mut view,
                anchor: Vec2::ZERO,
                factor: 2.0,
            },
            context,
        );
        assert_eq!(
            error,
            Err(RuntimeError::StaleEngineContext {
                expected: rt.revision(),
                actual: rt.revision() + 1,
            })
        );
        assert_eq!(view.zoom, 1.0);
    }

    #[test]
    fn registry_dispatch_adds_objects_and_rebuilds_spatial_index() {
        let mut rt = runtime();
        let object = rectangle(&mut rt, "box", 2.0);
        let id = object.id;
        let result = rt
            .execute_tool("shape.rectangle", RuntimeAction::AddObject(object))
            .unwrap();
        assert_eq!(result, RuntimeResult::Applied { revision: 1 });
        assert_eq!(rt.hit_test(Vec2::new(5.0, 8.0)), Some(id));
    }

    #[test]
    fn dispatch_rejects_planned_or_mismatched_tools() {
        let mut rt = runtime();
        assert_eq!(
            rt.execute_tool("shape.star", RuntimeAction::Select(vec![])),
            Err(RuntimeError::ToolNotImplemented)
        );
        assert_eq!(
            rt.execute_tool("shape.rectangle", RuntimeAction::Select(vec![])),
            Err(RuntimeError::ToolActionMismatch)
        );
        assert_eq!(
            rt.execute_tool("missing", RuntimeAction::Select(vec![])),
            Err(RuntimeError::UnknownTool)
        );
    }

    #[test]
    fn selection_transform_undo_and_redo_stay_coherent() {
        let mut rt = runtime();
        let object = rectangle(&mut rt, "box", 2.0);
        let id = object.id;
        rt.execute_tool("shape.rectangle", RuntimeAction::AddObject(object))
            .unwrap();
        rt.execute_tool("canvas.select", RuntimeAction::Select(vec![id]))
            .unwrap();
        rt.execute_tool(
            "canvas.move",
            RuntimeAction::TransformSelection(Mat3::translation(20.0, 0.0)),
        )
        .unwrap();
        assert_eq!(rt.hit_test(Vec2::new(25.0, 8.0)), Some(id));
        assert!(rt.undo().unwrap());
        assert_eq!(rt.hit_test(Vec2::new(5.0, 8.0)), Some(id));
        assert!(rt.redo().unwrap());
        assert_eq!(rt.hit_test(Vec2::new(25.0, 8.0)), Some(id));
    }

    #[test]
    fn layer_visibility_and_lock_are_shared_by_queries_and_rendering() {
        let mut rt = runtime();
        let object = rectangle(&mut rt, "box", 2.0);
        let id = object.id;
        rt.execute_tool("shape.rectangle", RuntimeAction::AddObject(object))
            .unwrap();
        let layer = rt.create_layer("Artwork", None).unwrap();
        rt.assign_object_to_layer(id, layer).unwrap();
        assert_eq!(rt.hit_test(Vec2::new(5.0, 8.0)), Some(id));
        rt.set_layer_state(layer, false, false, 1.0).unwrap();
        assert_eq!(rt.hit_test(Vec2::new(5.0, 8.0)), None);
        let transparent = RenderOptions {
            background: crate::colour::Rgba {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            },
            ..RenderOptions::default()
        };
        let target = rt.render(&transparent).unwrap();
        assert_eq!(
            target.get_pixel(5, 8).unwrap(),
            crate::render::Pixel::TRANSPARENT
        );
    }

    #[test]
    fn project_save_and_load_preserve_editable_state() {
        let mut rt = runtime();
        let object = rectangle(&mut rt, "saved shape", 3.0);
        let id = object.id;
        rt.execute_tool("shape.rectangle", RuntimeAction::AddObject(object))
            .unwrap();
        let layer = rt.create_layer("Artwork", None).unwrap();
        rt.assign_object_to_layer(id, layer).unwrap();
        let raster_id = rt
            .insert_resource(ResourceKind::RasterImage, "image/test", vec![1, 2, 3, 4])
            .unwrap();
        rt.add_scene_node(
            SceneNode {
                id: SceneNodeId(41),
                name: "saved raster".into(),
                transform: Mat3::translation(5.0, 6.0),
                visible: true,
                locked: false,
                opacity: 0.85,
                kind: crate::scene::SceneNodeKind::Image {
                    resource_id: raster_id,
                },
            },
            0,
        )
        .unwrap();
        let svg_id = rt
            .insert_resource(
                ResourceKind::VectorImage,
                "image/svg+xml",
                br##"<svg xmlns="http://www.w3.org/2000/svg" width="2" height="2"/>"##.to_vec(),
            )
            .unwrap();
        rt.add_asset(ArchivedAsset::Svg {
            resource_id: svg_id,
            placement: crate::asset_render::SvgPlacement {
                origin: Vec2::new(4.0, 4.0),
                size: Vec2::new(2.0, 2.0),
                opacity: 0.75,
            },
        })
        .unwrap();

        let bytes = rt.save_project().unwrap();
        let restored = StudioRuntime::load_project(&bytes).unwrap();
        assert_eq!(restored.document(), rt.document());
        assert_eq!(restored.layers(), rt.layers());
        assert_eq!(restored.hit_test(Vec2::new(5.0, 8.0)), Some(id));
        assert!(restored.resources().total_bytes() > 4);
        assert_eq!(restored.assets(), rt.assets());
        assert_eq!(restored.scene(), rt.scene());
        assert_eq!(restored.revision(), 0);
    }

    #[test]
    fn deleting_group_removes_descendants_and_clears_object_assignments() {
        let mut rt = runtime();
        let object = rectangle(&mut rt, "child", 2.0);
        let id = object.id;
        rt.execute_tool("shape.rectangle", RuntimeAction::AddObject(object))
            .unwrap();
        let group = rt.create_layer("Group", None).unwrap();
        let child = rt.create_layer("Child", Some(group)).unwrap();
        rt.assign_object_to_layer(id, child).unwrap();
        rt.delete_layer_subtree(group).unwrap();
        assert!(rt.layers().get(group).is_none());
        assert!(rt.layers().get(child).is_none());
        assert_eq!(rt.hit_test(Vec2::new(5.0, 8.0)), Some(id));
    }

    #[test]
    fn marquee_queries_return_only_intersecting_objects() {
        let mut rt = runtime();
        let a = rectangle(&mut rt, "a", 2.0);
        let aid = a.id;
        let b = rectangle(&mut rt, "b", 40.0);
        rt.execute_tool("shape.rectangle", RuntimeAction::AddObject(a))
            .unwrap();
        rt.execute_tool("shape.rectangle", RuntimeAction::AddObject(b))
            .unwrap();
        let r = Rect::from_origin_size(Vec2::ZERO, Vec2::new(20.0, 20.0)).unwrap();
        assert_eq!(rt.query_rect(r), vec![aid]);
    }
    #[test]
    fn scene_canvas_selection_transform_and_render_share_runtime_state() {
        let mut rt = runtime();
        let id = SceneNodeId(77);
        rt.add_scene_node(
            SceneNode {
                id,
                name: "canvas shape".into(),
                transform: Mat3::IDENTITY,
                visible: true,
                locked: false,
                opacity: 1.0,
                kind: crate::scene::SceneNodeKind::Shape {
                    geometry: Geometry::Rectangle(
                        Rect::from_origin_size(Vec2::ZERO, Vec2::new(4.0, 4.0)).unwrap(),
                    ),
                    fill: Some(Rgba {
                        r: 0.0,
                        g: 1.0,
                        b: 0.0,
                        a: 1.0,
                    }),
                    stroke: None,
                },
            },
            0,
        )
        .unwrap();
        rt.select_scene_nodes(vec![id]).unwrap();
        assert_eq!(rt.scene_selection(), &[id]);
        rt.set_scene_node_transform(id, Mat3::translation(6.0, 3.0))
            .unwrap();
        assert_eq!(rt.revision(), 2);
        let mut rasterizer = crate::scene_render::BuiltinSceneRasterizer::new(rt.resources());
        let rendered = rt
            .render_mixed_scene(
                Rgba {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                    a: 0.0,
                },
                &mut rasterizer,
            )
            .unwrap();
        assert_eq!(rendered.get_pixel(6, 3).unwrap().g, 255);
        assert_eq!(
            rendered.get_pixel(0, 0).unwrap(),
            crate::render::Pixel::TRANSPARENT
        );
        rt.remove_scene_node(id).unwrap();
        assert!(rt.scene_selection().is_empty());
    }

    #[test]
    fn scene_selection_rejects_hidden_locked_and_duplicate_nodes() {
        let mut rt = runtime();
        let id = SceneNodeId(78);
        rt.add_scene_node(
            SceneNode {
                id,
                name: "locked".into(),
                transform: Mat3::IDENTITY,
                visible: true,
                locked: true,
                opacity: 1.0,
                kind: crate::scene::SceneNodeKind::Shape {
                    geometry: Geometry::Rectangle(
                        Rect::from_origin_size(Vec2::ZERO, Vec2::new(2.0, 2.0)).unwrap(),
                    ),
                    fill: Some(Rgba {
                        r: 1.0,
                        g: 1.0,
                        b: 1.0,
                        a: 1.0,
                    }),
                    stroke: None,
                },
            },
            0,
        )
        .unwrap();
        assert_eq!(
            rt.select_scene_nodes(vec![id]),
            Err(RuntimeError::InvalidDocument)
        );
        assert!(rt.scene_selection().is_empty());
    }

    #[test]
    fn revision_checked_scene_gateway_rejects_stale_automation_and_updates_state() {
        let mut rt = runtime();
        let id = SceneNodeId(90);
        let node = SceneNode {
            id,
            name: "automation node".into(),
            transform: Mat3::IDENTITY,
            visible: true,
            locked: false,
            opacity: 1.0,
            kind: crate::scene::SceneNodeKind::Shape {
                geometry: Geometry::Rectangle(
                    Rect::from_origin_size(Vec2::ZERO, Vec2::new(3.0, 3.0)).unwrap(),
                ),
                fill: Some(Rgba {
                    r: 1.0,
                    g: 0.0,
                    b: 0.0,
                    a: 1.0,
                }),
                stroke: None,
            },
        };
        let added = rt
            .execute_scene_action(0, SceneRuntimeAction::Add { node, index: 0 })
            .unwrap();
        assert_eq!(added, SceneRuntimeResult::Applied { revision: 1 });
        assert_eq!(
            rt.execute_scene_action(0, SceneRuntimeAction::Select { ids: vec![id] }),
            Err(RuntimeError::StaleEngineContext {
                expected: 1,
                actual: 0
            })
        );
        assert_eq!(
            rt.execute_scene_action(1, SceneRuntimeAction::Select { ids: vec![id] })
                .unwrap(),
            SceneRuntimeResult::Selected { ids: vec![id] }
        );
        rt.execute_scene_action(
            1,
            SceneRuntimeAction::SetState {
                id,
                visible: false,
                locked: false,
                opacity: 0.5,
            },
        )
        .unwrap();
        assert!(rt.scene_selection().is_empty());
        assert_eq!(rt.revision(), 2);
    }

    #[cfg(feature = "cpu-scene-render")]
    #[test]
    fn mixed_scene_png_export_round_trips_rendered_pixels() {
        let mut rt = runtime();
        rt.add_scene_node(
            SceneNode {
                id: SceneNodeId(91),
                name: "export shape".into(),
                transform: Mat3::IDENTITY,
                visible: true,
                locked: false,
                opacity: 1.0,
                kind: crate::scene::SceneNodeKind::Shape {
                    geometry: Geometry::Rectangle(
                        Rect::from_origin_size(Vec2::ZERO, Vec2::new(5.0, 5.0)).unwrap(),
                    ),
                    fill: Some(Rgba {
                        r: 0.0,
                        g: 0.0,
                        b: 1.0,
                        a: 1.0,
                    }),
                    stroke: None,
                },
            },
            0,
        )
        .unwrap();
        let bytes = rt
            .export_mixed_scene_png(
                Rgba {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                    a: 0.0,
                },
                crate::scene_render_cpu::CpuSceneHostServices::new(),
            )
            .unwrap();
        let decoded = image::load_from_memory(&bytes).unwrap().to_rgba8();
        assert_eq!(decoded.get_pixel(2, 2).0, [0, 0, 255, 255]);
        assert_eq!(decoded.dimensions(), (64, 64));
    }
}
