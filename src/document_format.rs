//! Versioned, deterministic project serialization for Creative Studio.
//!
//! The archive is deliberately bounded and validates every decoded object,
//! layer edge, resource budget and object-to-layer assignment before returning.
use std::collections::BTreeMap;

use crate::{
    asset_render::{ArchivedAsset, PathStroke, SvgPlacement, VectorPathPlacement},
    colour::Rgba,
    document_tree::{LayerId, LayerNode, LayerTree},
    editor::{Document, EditCommand, Geometry, GraphicObject, ObjectId},
    math::{Mat3, Vec2},
    resource_store::{Resource, ResourceError, ResourceId, ResourceKind, ResourceStore},
    scene::{Scene, SceneNode, SceneNodeId, SceneNodeKind},
    text_layout::TextAlign,
    vector_path::{PathCommand, VectorPath},
};

const MAGIC: &[u8; 8] = b"NVCSAR01";
const VERSION: u16 = 3;
const MAX_SCENE_NODES: usize = 100_000;
const MAX_ARCHIVE_BYTES: usize = 256 * 1024 * 1024;
const MAX_OBJECTS: usize = 1_000_000;
const MAX_LAYERS: usize = 100_000;
const MAX_RESOURCES: usize = 16_384;
const MAX_POINTS: usize = 1_000_000;
const MAX_ASSETS: usize = 100_000;
const MAX_PATH_COMMANDS: usize = 1_000_000;
const MAX_STRING_BYTES: usize = 1_048_576;

#[derive(Debug, Clone, PartialEq)]
pub struct ProjectArchive {
    pub document: Document,
    pub layers: LayerTree,
    pub object_layers: BTreeMap<ObjectId, LayerId>,
    pub resource_budget_bytes: usize,
    pub resources: Vec<Resource>,
    /// Ordered SVG and editable vector assets with persistent placement metadata.
    pub assets: Vec<ArchivedAsset>,
    /// Canonical mixed-asset scene, persisted from archive version 3 onward.
    pub scene: Scene,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArchiveError {
    InvalidDocument,
    InvalidLayerTree,
    InvalidAssignment,
    InvalidResource(ResourceError),
    UnsupportedVersion,
    Truncated,
    InvalidData,
    SizeLimit,
    TrailingData,
}

impl From<ResourceError> for ArchiveError {
    fn from(value: ResourceError) -> Self {
        Self::InvalidResource(value)
    }
}

pub fn encode_project(project: &ProjectArchive) -> Result<Vec<u8>, ArchiveError> {
    validate_project(project)?;
    let mut w = Writer::default();
    w.bytes.extend_from_slice(MAGIC);
    w.u16(VERSION);
    w.u32(project.document.width);
    w.u32(project.document.height);

    w.count(project.document.objects.len(), MAX_OBJECTS)?;
    for object in &project.document.objects {
        encode_object(&mut w, object)?;
    }

    let (nodes, roots) = project.layers.snapshot();
    w.count(nodes.len(), MAX_LAYERS)?;
    for node in &nodes {
        w.u64(node.id.0);
        w.string(&node.name)?;
        w.option_u64(node.parent.map(|id| id.0));
        w.count(node.children.len(), MAX_LAYERS)?;
        for child in &node.children {
            w.u64(child.0);
        }
        w.bool(node.visible);
        w.bool(node.locked);
        w.f64(node.opacity);
    }
    w.count(roots.len(), MAX_LAYERS)?;
    for root in roots {
        w.u64(root.0);
    }

    w.count(project.object_layers.len(), MAX_OBJECTS)?;
    for (object, layer) in &project.object_layers {
        w.u64(object.0);
        w.u64(layer.0);
    }

    w.usize(project.resource_budget_bytes)?;
    w.count(project.resources.len(), MAX_RESOURCES)?;
    for resource in &project.resources {
        w.u64(resource.id.0);
        w.u8(match resource.kind {
            ResourceKind::RasterImage => 0,
            ResourceKind::VectorImage => 1,
            ResourceKind::Font => 2,
            ResourceKind::EmbeddedDocument => 3,
            ResourceKind::Other => 4,
        });
        w.string(&resource.mime_type)?;
        w.u64(resource.revision);
        w.blob(&resource.bytes)?;
    }

    w.count(project.assets.len(), MAX_ASSETS)?;
    for asset in &project.assets {
        encode_asset(&mut w, asset)?;
    }
    encode_scene(&mut w, &project.scene)?;

    if w.bytes.len() > MAX_ARCHIVE_BYTES {
        return Err(ArchiveError::SizeLimit);
    }
    Ok(w.bytes)
}

pub fn decode_project(bytes: &[u8]) -> Result<ProjectArchive, ArchiveError> {
    if bytes.len() > MAX_ARCHIVE_BYTES {
        return Err(ArchiveError::SizeLimit);
    }
    let mut r = Reader { bytes, offset: 0 };
    if r.take(8)? != MAGIC.as_slice() {
        return Err(ArchiveError::InvalidData);
    }
    let version = r.u16()?;
    if version != 1 && version != 2 && version != VERSION {
        return Err(ArchiveError::UnsupportedVersion);
    }
    let width = r.u32()?;
    let height = r.u32()?;
    let mut document = Document::new(width, height).ok_or(ArchiveError::InvalidDocument)?;

    let object_count = r.count(MAX_OBJECTS)?;
    for _ in 0..object_count {
        let object = decode_object(&mut r)?;
        document
            .apply(EditCommand::Add(object))
            .map_err(|_| ArchiveError::InvalidDocument)?;
    }
    if !document.validate() {
        return Err(ArchiveError::InvalidDocument);
    }

    let layer_count = r.count(MAX_LAYERS)?;
    let mut nodes = Vec::with_capacity(layer_count);
    for _ in 0..layer_count {
        let id = LayerId(r.u64()?);
        let name = r.string()?;
        let parent = r.option_u64()?.map(LayerId);
        let child_count = r.count(MAX_LAYERS)?;
        let mut children = Vec::with_capacity(child_count);
        for _ in 0..child_count {
            children.push(LayerId(r.u64()?));
        }
        nodes.push(LayerNode {
            id,
            name,
            parent,
            children,
            visible: r.bool()?,
            locked: r.bool()?,
            opacity: r.f64()?,
        });
    }
    let root_count = r.count(MAX_LAYERS)?;
    let mut roots = Vec::with_capacity(root_count);
    for _ in 0..root_count {
        roots.push(LayerId(r.u64()?));
    }
    let layers =
        LayerTree::from_snapshot(nodes, roots).map_err(|_| ArchiveError::InvalidLayerTree)?;

    let assignment_count = r.count(MAX_OBJECTS)?;
    let mut object_layers = BTreeMap::new();
    for _ in 0..assignment_count {
        let object = ObjectId(r.u64()?);
        let layer = LayerId(r.u64()?);
        if object_layers.insert(object, layer).is_some() {
            return Err(ArchiveError::InvalidAssignment);
        }
    }

    let resource_budget_bytes = r.usize()?;
    let resource_count = r.count(MAX_RESOURCES)?;
    let mut resources = Vec::with_capacity(resource_count);
    for _ in 0..resource_count {
        let id = ResourceId(r.u64()?);
        let kind = match r.u8()? {
            0 => ResourceKind::RasterImage,
            1 => ResourceKind::VectorImage,
            2 => ResourceKind::Font,
            3 => ResourceKind::EmbeddedDocument,
            4 => ResourceKind::Other,
            _ => return Err(ArchiveError::InvalidData),
        };
        let mime_type = r.string()?;
        let revision = r.u64()?;
        let data = r.blob()?;
        resources.push(Resource {
            id,
            kind,
            mime_type,
            bytes: data,
            revision,
        });
    }
    let mut assets = Vec::new();
    if version >= 2 {
        let asset_count = r.count(MAX_ASSETS)?;
        assets.reserve(asset_count);
        for _ in 0..asset_count {
            assets.push(decode_asset(&mut r)?);
        }
    }
    let scene = if version >= 3 {
        decode_scene(&mut r)?
    } else {
        Scene::new(width, height).ok_or(ArchiveError::InvalidDocument)?
    };
    if r.offset != bytes.len() {
        return Err(ArchiveError::TrailingData);
    }

    let project = ProjectArchive {
        document,
        layers,
        object_layers,
        resource_budget_bytes,
        resources,
        assets,
        scene,
    };
    validate_project(&project)?;
    Ok(project)
}

fn validate_project(project: &ProjectArchive) -> Result<(), ArchiveError> {
    if !project.document.validate() {
        return Err(ArchiveError::InvalidDocument);
    }
    if !project.layers.validate() {
        return Err(ArchiveError::InvalidLayerTree);
    }
    for (object, layer) in &project.object_layers {
        if project.document.get(*object).is_none() || project.layers.get(*layer).is_none() {
            return Err(ArchiveError::InvalidAssignment);
        }
    }
    ResourceStore::from_resources(project.resource_budget_bytes, project.resources.clone())?;
    if project.scene.width != project.document.width
        || project.scene.height != project.document.height
        || !project.scene.validate()
    {
        return Err(ArchiveError::InvalidDocument);
    }
    for node in &project.scene.nodes {
        match &node.kind {
            SceneNodeKind::Image { resource_id } => {
                let resource = project
                    .resources
                    .iter()
                    .find(|item| item.id == *resource_id)
                    .ok_or(ArchiveError::InvalidResource(
                        ResourceError::MissingResource,
                    ))?;
                if resource.kind != ResourceKind::RasterImage {
                    return Err(ArchiveError::InvalidData);
                }
            }
            SceneNodeKind::Svg { resource_id, .. } => {
                let resource = project
                    .resources
                    .iter()
                    .find(|item| item.id == *resource_id)
                    .ok_or(ArchiveError::InvalidResource(
                        ResourceError::MissingResource,
                    ))?;
                if resource.kind != ResourceKind::VectorImage
                    || !resource.mime_type.eq_ignore_ascii_case("image/svg+xml")
                {
                    return Err(ArchiveError::InvalidData);
                }
            }
            _ => {}
        }
    }
    for asset in &project.assets {
        match asset {
            ArchivedAsset::Svg {
                resource_id,
                placement,
            } => {
                let resource = project
                    .resources
                    .iter()
                    .find(|item| item.id == *resource_id)
                    .ok_or(ArchiveError::InvalidResource(
                        ResourceError::MissingResource,
                    ))?;
                if resource.kind != ResourceKind::VectorImage
                    || !resource.mime_type.eq_ignore_ascii_case("image/svg+xml")
                    || !placement.validate()
                {
                    return Err(ArchiveError::InvalidData);
                }
            }
            ArchivedAsset::VectorPath(placement) => {
                if !placement.validate() {
                    return Err(ArchiveError::InvalidData);
                }
            }
        }
    }
    Ok(())
}

fn encode_scene(w: &mut Writer, scene: &Scene) -> Result<(), ArchiveError> {
    if !scene.validate() {
        return Err(ArchiveError::InvalidDocument);
    }
    w.u32(scene.width);
    w.u32(scene.height);
    w.count(scene.nodes.len(), MAX_SCENE_NODES)?;
    for node in &scene.nodes {
        w.u64(node.id.0);
        w.string(&node.name)?;
        for row in node.transform.m {
            for value in row {
                w.f64(value);
            }
        }
        w.bool(node.visible);
        w.bool(node.locked);
        w.f64(node.opacity);
        match &node.kind {
            SceneNodeKind::Image { resource_id } => {
                w.u8(0);
                w.u64(resource_id.0);
            }
            SceneNodeKind::Text {
                content,
                font_family,
                font_size,
                line_height,
                align,
                color,
            } => {
                w.u8(1);
                w.string(content)?;
                w.bool(font_family.is_some());
                if let Some(family) = font_family {
                    w.string(family)?;
                }
                w.f64(*font_size);
                w.f64(*line_height);
                w.u8(match align {
                    TextAlign::Left => 0,
                    TextAlign::Center => 1,
                    TextAlign::Right => 2,
                    TextAlign::Justify => 3,
                });
                encode_color(w, *color);
            }
            SceneNodeKind::Shape {
                geometry,
                fill,
                stroke,
            } => {
                w.u8(2);
                encode_geometry(w, geometry)?;
                encode_optional_color(w, *fill);
                encode_stroke(w, *stroke);
            }
            SceneNodeKind::Svg {
                resource_id,
                placement,
            } => {
                w.u8(3);
                w.u64(resource_id.0);
                w.vec2(placement.origin);
                w.vec2(placement.size);
                w.f64(placement.opacity);
            }
            SceneNodeKind::VectorPath {
                path,
                fill,
                stroke,
                tolerance,
            } => {
                w.u8(4);
                encode_path(w, path)?;
                encode_optional_color(w, *fill);
                encode_stroke(w, *stroke);
                w.f32(*tolerance);
            }
        }
    }
    Ok(())
}
fn decode_scene(r: &mut Reader<'_>) -> Result<Scene, ArchiveError> {
    let width = r.u32()?;
    let height = r.u32()?;
    let count = r.count(MAX_SCENE_NODES)?;
    let mut scene = Scene::new(width, height).ok_or(ArchiveError::InvalidDocument)?;
    for _ in 0..count {
        let id = SceneNodeId(r.u64()?);
        let name = r.string()?;
        let mut matrix = [[0.0; 3]; 3];
        for row in &mut matrix {
            for value in row {
                *value = r.f64()?;
            }
        }
        let transform = Mat3::new(matrix);
        let visible = r.bool()?;
        let locked = r.bool()?;
        let opacity = r.f64()?;
        let kind = match r.u8()? {
            0 => SceneNodeKind::Image {
                resource_id: ResourceId(r.u64()?),
            },
            1 => {
                let content = r.string()?;
                let font_family = if r.bool()? { Some(r.string()?) } else { None };
                let font_size = r.f64()?;
                let line_height = r.f64()?;
                let align = match r.u8()? {
                    0 => TextAlign::Left,
                    1 => TextAlign::Center,
                    2 => TextAlign::Right,
                    3 => TextAlign::Justify,
                    _ => return Err(ArchiveError::InvalidData),
                };
                SceneNodeKind::Text {
                    content,
                    font_family,
                    font_size,
                    line_height,
                    align,
                    color: decode_color(r)?,
                }
            }
            2 => SceneNodeKind::Shape {
                geometry: decode_geometry(r)?,
                fill: decode_optional_color(r)?,
                stroke: decode_stroke(r)?,
            },
            3 => SceneNodeKind::Svg {
                resource_id: ResourceId(r.u64()?),
                placement: SvgPlacement {
                    origin: r.vec2()?,
                    size: r.vec2()?,
                    opacity: r.f64()?,
                },
            },
            4 => SceneNodeKind::VectorPath {
                path: decode_path(r)?,
                fill: decode_optional_color(r)?,
                stroke: decode_stroke(r)?,
                tolerance: r.f32()?,
            },
            _ => return Err(ArchiveError::InvalidData),
        };
        let node = SceneNode {
            id,
            name,
            transform,
            visible,
            locked,
            opacity,
            kind,
        };
        if !node.validate() {
            return Err(ArchiveError::InvalidDocument);
        }
        let index = scene.nodes.len();
        scene
            .insert(node, index)
            .map_err(|_| ArchiveError::InvalidDocument)?;
    }
    Ok(scene)
}
fn encode_geometry(w: &mut Writer, g: &Geometry) -> Result<(), ArchiveError> {
    match g {
        Geometry::Rectangle(rect) => {
            w.u8(0);
            encode_rect(w, *rect);
        }
        Geometry::Ellipse(rect) => {
            w.u8(1);
            encode_rect(w, *rect);
        }
        Geometry::Polygon(points) => {
            w.u8(2);
            w.count(points.len(), MAX_POINTS)?;
            for p in points {
                w.vec2(*p);
            }
        }
    }
    Ok(())
}
fn decode_geometry(r: &mut Reader<'_>) -> Result<Geometry, ArchiveError> {
    match r.u8()? {
        0 => Ok(Geometry::Rectangle(decode_rect(r)?)),
        1 => Ok(Geometry::Ellipse(decode_rect(r)?)),
        2 => {
            let n = r.count(MAX_POINTS)?;
            if n < 3 {
                return Err(ArchiveError::InvalidDocument);
            }
            let mut points = Vec::with_capacity(n);
            for _ in 0..n {
                points.push(r.vec2()?);
            }
            Ok(Geometry::Polygon(points))
        }
        _ => Err(ArchiveError::InvalidData),
    }
}
fn encode_stroke(w: &mut Writer, s: Option<PathStroke>) {
    w.bool(s.is_some());
    if let Some(v) = s {
        encode_color(w, v.color);
        w.f64(v.width);
    }
}
fn decode_stroke(r: &mut Reader<'_>) -> Result<Option<PathStroke>, ArchiveError> {
    if r.bool()? {
        Ok(Some(PathStroke {
            color: decode_color(r)?,
            width: r.f64()?,
        }))
    } else {
        Ok(None)
    }
}
fn encode_path(w: &mut Writer, path: &VectorPath) -> Result<(), ArchiveError> {
    if path.validate().is_err() {
        return Err(ArchiveError::InvalidData);
    }
    w.count(path.commands.len(), MAX_PATH_COMMANDS)?;
    for c in &path.commands {
        match *c {
            PathCommand::MoveTo(p) => {
                w.u8(0);
                w.vec2(p);
            }
            PathCommand::LineTo(p) => {
                w.u8(1);
                w.vec2(p);
            }
            PathCommand::CubicTo {
                control1,
                control2,
                to,
            } => {
                w.u8(2);
                w.vec2(control1);
                w.vec2(control2);
                w.vec2(to);
            }
            PathCommand::Close => w.u8(3),
        }
    }
    Ok(())
}
fn decode_path(r: &mut Reader<'_>) -> Result<VectorPath, ArchiveError> {
    let n = r.count(MAX_PATH_COMMANDS)?;
    let mut commands = Vec::with_capacity(n);
    for _ in 0..n {
        commands.push(match r.u8()? {
            0 => PathCommand::MoveTo(r.vec2()?),
            1 => PathCommand::LineTo(r.vec2()?),
            2 => PathCommand::CubicTo {
                control1: r.vec2()?,
                control2: r.vec2()?,
                to: r.vec2()?,
            },
            3 => PathCommand::Close,
            _ => return Err(ArchiveError::InvalidData),
        });
    }
    let path = VectorPath { commands };
    if path.validate().is_err() {
        return Err(ArchiveError::InvalidData);
    }
    Ok(path)
}

fn encode_asset(w: &mut Writer, asset: &ArchivedAsset) -> Result<(), ArchiveError> {
    match asset {
        ArchivedAsset::Svg {
            resource_id,
            placement,
        } => {
            if !placement.validate() {
                return Err(ArchiveError::InvalidData);
            }
            w.u8(0);
            w.u64(resource_id.0);
            w.vec2(placement.origin);
            w.vec2(placement.size);
            w.f64(placement.opacity);
        }
        ArchivedAsset::VectorPath(placement) => {
            if !placement.validate() {
                return Err(ArchiveError::InvalidData);
            }
            w.u8(1);
            w.count(placement.path.commands.len(), MAX_PATH_COMMANDS)?;
            for command in &placement.path.commands {
                match *command {
                    PathCommand::MoveTo(point) => {
                        w.u8(0);
                        w.vec2(point);
                    }
                    PathCommand::LineTo(point) => {
                        w.u8(1);
                        w.vec2(point);
                    }
                    PathCommand::CubicTo {
                        control1,
                        control2,
                        to,
                    } => {
                        w.u8(2);
                        w.vec2(control1);
                        w.vec2(control2);
                        w.vec2(to);
                    }
                    PathCommand::Close => w.u8(3),
                }
            }
            for row in placement.transform.m {
                for value in row {
                    w.f64(value);
                }
            }
            encode_optional_color(w, placement.fill);
            match placement.stroke {
                Some(stroke) => {
                    w.bool(true);
                    encode_color(w, stroke.color);
                    w.f64(stroke.width);
                }
                None => w.bool(false),
            }
            w.f64(placement.opacity);
            w.f32(placement.tolerance);
        }
    }
    Ok(())
}

fn decode_asset(r: &mut Reader<'_>) -> Result<ArchivedAsset, ArchiveError> {
    match r.u8()? {
        0 => Ok(ArchivedAsset::Svg {
            resource_id: ResourceId(r.u64()?),
            placement: SvgPlacement {
                origin: r.vec2()?,
                size: r.vec2()?,
                opacity: r.f64()?,
            },
        }),
        1 => {
            let count = r.count(MAX_PATH_COMMANDS)?;
            let mut commands = Vec::with_capacity(count);
            for _ in 0..count {
                commands.push(match r.u8()? {
                    0 => PathCommand::MoveTo(r.vec2()?),
                    1 => PathCommand::LineTo(r.vec2()?),
                    2 => PathCommand::CubicTo {
                        control1: r.vec2()?,
                        control2: r.vec2()?,
                        to: r.vec2()?,
                    },
                    3 => PathCommand::Close,
                    _ => return Err(ArchiveError::InvalidData),
                });
            }
            let mut matrix = [[0.0; 3]; 3];
            for row in &mut matrix {
                for value in row {
                    *value = r.f64()?;
                }
            }
            let fill = decode_optional_color(r)?;
            let stroke = if r.bool()? {
                Some(PathStroke {
                    color: decode_color(r)?,
                    width: r.f64()?,
                })
            } else {
                None
            };
            Ok(ArchivedAsset::VectorPath(VectorPathPlacement {
                path: VectorPath { commands },
                transform: Mat3::new(matrix),
                fill,
                stroke,
                opacity: r.f64()?,
                tolerance: r.f32()?,
            }))
        }
        _ => Err(ArchiveError::InvalidData),
    }
}

fn encode_color(w: &mut Writer, color: Rgba) {
    w.f64(color.r);
    w.f64(color.g);
    w.f64(color.b);
    w.f64(color.a);
}
fn encode_optional_color(w: &mut Writer, color: Option<Rgba>) {
    w.bool(color.is_some());
    if let Some(value) = color {
        encode_color(w, value);
    }
}
fn decode_color(r: &mut Reader<'_>) -> Result<Rgba, ArchiveError> {
    Ok(Rgba {
        r: r.f64()?,
        g: r.f64()?,
        b: r.f64()?,
        a: r.f64()?,
    })
}
fn decode_optional_color(r: &mut Reader<'_>) -> Result<Option<Rgba>, ArchiveError> {
    if r.bool()? {
        Ok(Some(decode_color(r)?))
    } else {
        Ok(None)
    }
}

fn encode_object(w: &mut Writer, object: &GraphicObject) -> Result<(), ArchiveError> {
    if !object.validate() {
        return Err(ArchiveError::InvalidDocument);
    }
    w.u64(object.id.0);
    w.string(&object.name)?;
    match &object.geometry {
        Geometry::Rectangle(rect) => {
            w.u8(0);
            encode_rect(w, *rect);
        }
        Geometry::Ellipse(rect) => {
            w.u8(1);
            encode_rect(w, *rect);
        }
        Geometry::Polygon(points) => {
            w.u8(2);
            w.count(points.len(), MAX_POINTS)?;
            for point in points {
                w.vec2(*point);
            }
        }
    }
    for row in object.transform.m {
        for value in row {
            w.f64(value);
        }
    }
    w.bool(object.visible);
    w.bool(object.locked);
    w.f64(object.opacity);
    Ok(())
}

fn decode_object(r: &mut Reader<'_>) -> Result<GraphicObject, ArchiveError> {
    let id = ObjectId(r.u64()?);
    let name = r.string()?;
    let geometry = match r.u8()? {
        0 => Geometry::Rectangle(decode_rect(r)?),
        1 => Geometry::Ellipse(decode_rect(r)?),
        2 => {
            let count = r.count(MAX_POINTS)?;
            if count < 3 {
                return Err(ArchiveError::InvalidDocument);
            }
            let mut points = Vec::with_capacity(count);
            for _ in 0..count {
                points.push(r.vec2()?);
            }
            Geometry::Polygon(points)
        }
        _ => return Err(ArchiveError::InvalidData),
    };
    let mut matrix = [[0.0; 3]; 3];
    for row in &mut matrix {
        for value in row {
            *value = r.f64()?;
        }
    }
    let object = GraphicObject {
        id,
        name,
        geometry,
        transform: Mat3::new(matrix),
        visible: r.bool()?,
        locked: r.bool()?,
        opacity: r.f64()?,
    };
    if !object.validate() {
        return Err(ArchiveError::InvalidDocument);
    }
    Ok(object)
}

fn encode_rect(w: &mut Writer, rect: crate::geometry::Rect) {
    w.vec2(rect.min);
    w.vec2(rect.max);
}
fn decode_rect(r: &mut Reader<'_>) -> Result<crate::geometry::Rect, ArchiveError> {
    crate::geometry::Rect::new(r.vec2()?, r.vec2()?).ok_or(ArchiveError::InvalidDocument)
}

#[derive(Default)]
struct Writer {
    bytes: Vec<u8>,
}
impl Writer {
    fn bytes(&mut self, value: &[u8]) {
        self.bytes.extend_from_slice(value);
    }
    fn u8(&mut self, value: u8) {
        self.bytes.push(value);
    }
    fn bool(&mut self, value: bool) {
        self.u8(u8::from(value));
    }
    fn u16(&mut self, value: u16) {
        self.bytes(&value.to_le_bytes());
    }
    fn u32(&mut self, value: u32) {
        self.bytes(&value.to_le_bytes());
    }
    fn u64(&mut self, value: u64) {
        self.bytes(&value.to_le_bytes());
    }
    fn f32(&mut self, value: f32) {
        self.u32(value.to_bits());
    }
    fn f64(&mut self, value: f64) {
        self.u64(value.to_bits());
    }
    fn vec2(&mut self, value: Vec2) {
        self.f64(value.x);
        self.f64(value.y);
    }
    fn count(&mut self, value: usize, max: usize) -> Result<(), ArchiveError> {
        if value > max {
            return Err(ArchiveError::SizeLimit);
        }
        self.u32(u32::try_from(value).map_err(|_| ArchiveError::SizeLimit)?);
        Ok(())
    }
    fn usize(&mut self, value: usize) -> Result<(), ArchiveError> {
        self.u64(u64::try_from(value).map_err(|_| ArchiveError::SizeLimit)?);
        Ok(())
    }
    fn string(&mut self, value: &str) -> Result<(), ArchiveError> {
        if value.len() > MAX_STRING_BYTES {
            return Err(ArchiveError::SizeLimit);
        }
        self.count(value.len(), MAX_STRING_BYTES)?;
        self.bytes(value.as_bytes());
        Ok(())
    }
    fn blob(&mut self, value: &[u8]) -> Result<(), ArchiveError> {
        self.count(value.len(), MAX_ARCHIVE_BYTES)?;
        self.bytes(value);
        Ok(())
    }
    fn option_u64(&mut self, value: Option<u64>) {
        match value {
            Some(v) => {
                self.bool(true);
                self.u64(v);
            }
            None => self.bool(false),
        }
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    offset: usize,
}
impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8], ArchiveError> {
        let end = self
            .offset
            .checked_add(count)
            .ok_or(ArchiveError::SizeLimit)?;
        let part = self
            .bytes
            .get(self.offset..end)
            .ok_or(ArchiveError::Truncated)?;
        self.offset = end;
        Ok(part)
    }
    fn u8(&mut self) -> Result<u8, ArchiveError> {
        Ok(self.take(1)?[0])
    }
    fn bool(&mut self) -> Result<bool, ArchiveError> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(ArchiveError::InvalidData),
        }
    }
    fn u16(&mut self) -> Result<u16, ArchiveError> {
        Ok(u16::from_le_bytes(
            self.take(2)?
                .try_into()
                .map_err(|_| ArchiveError::Truncated)?,
        ))
    }
    fn u32(&mut self) -> Result<u32, ArchiveError> {
        Ok(u32::from_le_bytes(
            self.take(4)?
                .try_into()
                .map_err(|_| ArchiveError::Truncated)?,
        ))
    }
    fn u64(&mut self) -> Result<u64, ArchiveError> {
        Ok(u64::from_le_bytes(
            self.take(8)?
                .try_into()
                .map_err(|_| ArchiveError::Truncated)?,
        ))
    }
    fn f32(&mut self) -> Result<f32, ArchiveError> {
        Ok(f32::from_bits(self.u32()?))
    }
    fn f64(&mut self) -> Result<f64, ArchiveError> {
        Ok(f64::from_bits(self.u64()?))
    }
    fn vec2(&mut self) -> Result<Vec2, ArchiveError> {
        Ok(Vec2::new(self.f64()?, self.f64()?))
    }
    fn count(&mut self, max: usize) -> Result<usize, ArchiveError> {
        let count = self.u32()? as usize;
        if count > max {
            return Err(ArchiveError::SizeLimit);
        }
        Ok(count)
    }
    fn usize(&mut self) -> Result<usize, ArchiveError> {
        usize::try_from(self.u64()?).map_err(|_| ArchiveError::SizeLimit)
    }
    fn string(&mut self) -> Result<String, ArchiveError> {
        let count = self.count(MAX_STRING_BYTES)?;
        String::from_utf8(self.take(count)?.to_vec()).map_err(|_| ArchiveError::InvalidData)
    }
    fn blob(&mut self) -> Result<Vec<u8>, ArchiveError> {
        let count = self.count(MAX_ARCHIVE_BYTES)?;
        Ok(self.take(count)?.to_vec())
    }
    fn option_u64(&mut self) -> Result<Option<u64>, ArchiveError> {
        if self.bool()? {
            Ok(Some(self.u64()?))
        } else {
            Ok(None)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::asset_render::{ArchivedAsset, PathStroke, SvgPlacement, VectorPathPlacement};
    use crate::colour::Rgba;
    use crate::vector_path::{PathCommand, VectorPath};
    use crate::{geometry::Rect, math::Vec2};

    fn fixture() -> ProjectArchive {
        let mut document = Document::new(320, 200).unwrap();
        let object = GraphicObject::new(
            ObjectId(7),
            "Rounded concept",
            Geometry::Rectangle(
                Rect::from_origin_size(Vec2::new(4.0, 8.0), Vec2::new(80.0, 40.0)).unwrap(),
            ),
        )
        .unwrap();
        document.apply(EditCommand::Add(object)).unwrap();

        let mut layers = LayerTree::default();
        layers
            .insert(
                LayerNode {
                    id: LayerId(1),
                    name: "Artwork".into(),
                    parent: None,
                    children: vec![],
                    visible: true,
                    locked: false,
                    opacity: 0.8,
                },
                0,
            )
            .unwrap();
        let mut object_layers = BTreeMap::new();
        object_layers.insert(ObjectId(7), LayerId(1));
        ProjectArchive {
            document,
            layers,
            object_layers,
            resource_budget_bytes: 1024,
            resources: vec![Resource {
                id: ResourceId(1),
                kind: ResourceKind::RasterImage,
                mime_type: "image/png".into(),
                bytes: vec![1, 2, 3],
                revision: 1,
            }],
            assets: Vec::new(),
            scene: Scene::new(320, 200).unwrap(),
        }
    }

    #[test]
    fn project_round_trip_preserves_document_layers_and_resources() {
        let project = fixture();
        let bytes = encode_project(&project).unwrap();
        let restored = decode_project(&bytes).unwrap();
        assert_eq!(restored, project);
    }

    #[test]
    fn version_two_round_trip_preserves_svg_and_editable_vector_placements() {
        let mut project = fixture();
        project.resources.push(Resource {
            id: ResourceId(2),
            kind: ResourceKind::VectorImage,
            mime_type: "image/svg+xml".into(),
            bytes: br#"<svg xmlns="http://www.w3.org/2000/svg"/>"#.to_vec(),
            revision: 1,
        });
        project.assets.push(ArchivedAsset::Svg {
            resource_id: ResourceId(2),
            placement: SvgPlacement {
                origin: Vec2::new(12.0, 18.0),
                size: Vec2::new(96.0, 72.0),
                opacity: 0.75,
            },
        });
        project
            .assets
            .push(ArchivedAsset::VectorPath(VectorPathPlacement {
                path: VectorPath {
                    commands: vec![
                        PathCommand::MoveTo(Vec2::new(0.0, 0.0)),
                        PathCommand::CubicTo {
                            control1: Vec2::new(4.0, 12.0),
                            control2: Vec2::new(16.0, 12.0),
                            to: Vec2::new(20.0, 0.0),
                        },
                        PathCommand::LineTo(Vec2::new(0.0, 0.0)),
                        PathCommand::Close,
                    ],
                },
                transform: Mat3::translation(30.0, 40.0),
                fill: Some(Rgba {
                    r: 0.2,
                    g: 0.4,
                    b: 0.8,
                    a: 1.0,
                }),
                stroke: Some(PathStroke {
                    color: Rgba {
                        r: 0.0,
                        g: 0.0,
                        b: 0.0,
                        a: 1.0,
                    },
                    width: 2.5,
                }),
                opacity: 0.9,
                tolerance: 0.25,
            }));
        let bytes = encode_project(&project).unwrap();
        assert_eq!(u16::from_le_bytes([bytes[8], bytes[9]]), 3);
        assert_eq!(decode_project(&bytes).unwrap(), project);
    }

    #[test]
    fn version_one_archives_load_with_no_placed_assets() {
        let mut bytes = encode_project(&fixture()).unwrap();
        // Remove the v3 scene header and v2 asset count to recreate a v1 archive.
        bytes.truncate(bytes.len() - 16);
        bytes[8..10].copy_from_slice(&1_u16.to_le_bytes());
        let restored = decode_project(&bytes).unwrap();
        assert!(restored.assets.is_empty());
        assert_eq!(restored.document.width, 320);
    }

    #[test]
    fn version_three_round_trip_preserves_every_first_class_scene_node() {
        let mut project = fixture();
        project.resources.push(Resource {
            id: ResourceId(2),
            kind: ResourceKind::VectorImage,
            mime_type: "image/svg+xml".into(),
            bytes: br#"<svg xmlns="http://www.w3.org/2000/svg"/>"#.to_vec(),
            revision: 1,
        });
        let mut scene = Scene::new(320, 200).unwrap();
        let color = Rgba {
            r: 0.2,
            g: 0.4,
            b: 0.8,
            a: 1.0,
        };
        scene
            .insert(
                SceneNode {
                    id: SceneNodeId(1),
                    name: "raster".into(),
                    transform: Mat3::translation(2.0, 3.0),
                    visible: true,
                    locked: false,
                    opacity: 0.9,
                    kind: SceneNodeKind::Image {
                        resource_id: ResourceId(1),
                    },
                },
                0,
            )
            .unwrap();
        scene
            .insert(
                SceneNode {
                    id: SceneNodeId(2),
                    name: "caption".into(),
                    transform: Mat3::IDENTITY,
                    visible: true,
                    locked: false,
                    opacity: 1.0,
                    kind: SceneNodeKind::Text {
                        content: "hello".into(),
                        font_family: Some("sans".into()),
                        font_size: 18.0,
                        line_height: 22.0,
                        align: TextAlign::Center,
                        color,
                    },
                },
                1,
            )
            .unwrap();
        scene
            .insert(
                SceneNode {
                    id: SceneNodeId(3),
                    name: "box".into(),
                    transform: Mat3::IDENTITY,
                    visible: true,
                    locked: false,
                    opacity: 1.0,
                    kind: SceneNodeKind::Shape {
                        geometry: Geometry::Rectangle(
                            crate::geometry::Rect::from_origin_size(
                                Vec2::ZERO,
                                Vec2::new(10.0, 8.0),
                            )
                            .unwrap(),
                        ),
                        fill: Some(color),
                        stroke: None,
                    },
                },
                2,
            )
            .unwrap();
        scene
            .insert(
                SceneNode {
                    id: SceneNodeId(4),
                    name: "svg".into(),
                    transform: Mat3::IDENTITY,
                    visible: true,
                    locked: false,
                    opacity: 1.0,
                    kind: SceneNodeKind::Svg {
                        resource_id: ResourceId(2),
                        placement: SvgPlacement {
                            origin: Vec2::new(2.0, 2.0),
                            size: Vec2::new(20.0, 20.0),
                            opacity: 0.8,
                        },
                    },
                },
                3,
            )
            .unwrap();
        scene
            .insert(
                SceneNode {
                    id: SceneNodeId(5),
                    name: "path".into(),
                    transform: Mat3::IDENTITY,
                    visible: true,
                    locked: false,
                    opacity: 0.7,
                    kind: SceneNodeKind::VectorPath {
                        path: VectorPath {
                            commands: vec![
                                PathCommand::MoveTo(Vec2::ZERO),
                                PathCommand::LineTo(Vec2::new(10.0, 0.0)),
                                PathCommand::LineTo(Vec2::new(10.0, 10.0)),
                                PathCommand::Close,
                            ],
                        },
                        fill: Some(color),
                        stroke: None,
                        tolerance: 0.2,
                    },
                },
                4,
            )
            .unwrap();
        project.scene = scene;
        let bytes = encode_project(&project).unwrap();
        assert_eq!(decode_project(&bytes).unwrap(), project);
    }

    #[test]
    fn version_two_archive_migrates_with_empty_scene() {
        let mut bytes = encode_project(&fixture()).unwrap();
        bytes.truncate(bytes.len() - 12);
        bytes[8..10].copy_from_slice(&2_u16.to_le_bytes());
        let restored = decode_project(&bytes).unwrap();
        assert!(restored.scene.nodes.is_empty());
        assert_eq!((restored.scene.width, restored.scene.height), (320, 200));
    }

    #[test]
    fn rejects_scene_resource_type_mismatch_and_missing_resource() {
        let mut project = fixture();
        project
            .scene
            .insert(
                SceneNode {
                    id: SceneNodeId(8),
                    name: "bad image".into(),
                    transform: Mat3::IDENTITY,
                    visible: true,
                    locked: false,
                    opacity: 1.0,
                    kind: SceneNodeKind::Image {
                        resource_id: ResourceId(999),
                    },
                },
                0,
            )
            .unwrap();
        assert_eq!(
            encode_project(&project),
            Err(ArchiveError::InvalidResource(
                ResourceError::MissingResource
            ))
        );
        if let SceneNodeKind::Image { resource_id } = &mut project.scene.nodes[0].kind {
            *resource_id = ResourceId(1);
        }
        project.resources[0].kind = ResourceKind::Other;
        assert_eq!(encode_project(&project), Err(ArchiveError::InvalidData));
    }

    #[test]
    fn rejects_dangling_svg_asset_resource_reference() {
        let mut project = fixture();
        project.assets.push(ArchivedAsset::Svg {
            resource_id: ResourceId(999),
            placement: SvgPlacement {
                origin: Vec2::ZERO,
                size: Vec2::new(8.0, 8.0),
                opacity: 1.0,
            },
        });
        assert_eq!(
            encode_project(&project),
            Err(ArchiveError::InvalidResource(
                ResourceError::MissingResource
            ))
        );
    }

    #[test]
    fn rejects_truncation_trailing_data_and_bad_magic() {
        let bytes = encode_project(&fixture()).unwrap();
        assert_eq!(
            decode_project(&bytes[..bytes.len() - 1]),
            Err(ArchiveError::Truncated)
        );
        let mut trailing = bytes.clone();
        trailing.push(0);
        assert_eq!(decode_project(&trailing), Err(ArchiveError::TrailingData));
        let mut bad = bytes;
        bad[0] = 0;
        assert_eq!(decode_project(&bad), Err(ArchiveError::InvalidData));
    }

    #[test]
    fn rejects_invalid_object_layer_references() {
        let mut project = fixture();
        project.object_layers.insert(ObjectId(999), LayerId(1));
        assert_eq!(
            encode_project(&project),
            Err(ArchiveError::InvalidAssignment)
        );
    }
}
