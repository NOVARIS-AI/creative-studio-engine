//! Platform-neutral first-class scene nodes for mixed creative documents.
use crate::{
    asset_render::{PathStroke, SvgPlacement},
    colour::Rgba,
    editor::Geometry,
    math::Mat3,
    resource_store::ResourceId,
    text_layout::TextAlign,
    vector_path::VectorPath,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SceneNodeId(pub u64);

#[derive(Debug, Clone, PartialEq)]
pub enum SceneNodeKind {
    Image {
        resource_id: ResourceId,
    },
    Text {
        content: String,
        font_family: Option<String>,
        font_size: f64,
        line_height: f64,
        align: TextAlign,
        color: Rgba,
    },
    Shape {
        geometry: Geometry,
        fill: Option<Rgba>,
        stroke: Option<PathStroke>,
    },
    Svg {
        resource_id: ResourceId,
        placement: SvgPlacement,
    },
    VectorPath {
        path: VectorPath,
        fill: Option<Rgba>,
        stroke: Option<PathStroke>,
        tolerance: f32,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct SceneNode {
    pub id: SceneNodeId,
    pub name: String,
    /// Local-to-scene affine transform shared by every node kind.
    pub transform: Mat3,
    pub visible: bool,
    pub locked: bool,
    pub opacity: f64,
    pub kind: SceneNodeKind,
}

impl SceneNode {
    pub fn validate(&self) -> bool {
        if self.name.len() > 4096
            || !self.transform.is_finite()
            || self.transform.m[2][0].abs() > 1e-12
            || self.transform.m[2][1].abs() > 1e-12
            || (self.transform.m[2][2] - 1.0).abs() > 1e-12
            || !self.opacity.is_finite()
            || !(0.0..=1.0).contains(&self.opacity)
        {
            return false;
        }

        match &self.kind {
            SceneNodeKind::Image { .. } => true,
            SceneNodeKind::Text {
                content,
                font_family,
                font_size,
                line_height,
                color,
                ..
            } => {
                content.len() <= 1_048_576
                    && font_family
                        .as_ref()
                        .is_none_or(|family| family.len() <= 1024)
                    && font_size.is_finite()
                    && (0.0..=4096.0).contains(font_size)
                    && line_height.is_finite()
                    && (0.0..=16384.0).contains(line_height)
                    && valid_color(*color)
            }
            SceneNodeKind::Shape {
                geometry,
                fill,
                stroke,
            } => {
                geometry.validate()
                    && fill.is_none_or(valid_color)
                    && stroke.is_none_or(valid_stroke)
                    && (fill.is_some() || stroke.is_some())
            }
            SceneNodeKind::Svg { placement, .. } => placement.validate(),
            SceneNodeKind::VectorPath {
                path,
                fill,
                stroke,
                tolerance,
            } => {
                path.validate().is_ok()
                    && fill.is_none_or(valid_color)
                    && stroke.is_none_or(valid_stroke)
                    && (fill.is_some() || stroke.is_some())
                    && tolerance.is_finite()
                    && *tolerance > 0.0
                    && *tolerance <= 10_000.0
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Scene {
    pub width: u32,
    pub height: u32,
    /// Bottom-to-top painter order. This vector is the canonical stacking order.
    pub nodes: Vec<SceneNode>,
}

impl Scene {
    pub fn new(width: u32, height: u32) -> Option<Self> {
        if width == 0 || height == 0 {
            return None;
        }
        Some(Self {
            width,
            height,
            nodes: Vec::new(),
        })
    }

    pub fn validate(&self) -> bool {
        self.width > 0
            && self.height > 0
            && self.nodes.iter().all(SceneNode::validate)
            && self
                .nodes
                .iter()
                .enumerate()
                .all(|(index, node)| self.nodes[..index].iter().all(|prior| prior.id != node.id))
    }

    pub fn get(&self, id: SceneNodeId) -> Option<&SceneNode> {
        self.nodes.iter().find(|node| node.id == id)
    }

    pub fn insert(&mut self, node: SceneNode, index: usize) -> Result<(), SceneError> {
        if !node.validate() {
            return Err(SceneError::InvalidNode);
        }
        if self.get(node.id).is_some() {
            return Err(SceneError::DuplicateId);
        }
        if index > self.nodes.len() {
            return Err(SceneError::InvalidIndex);
        }
        self.nodes.insert(index, node);
        Ok(())
    }

    pub fn remove(&mut self, id: SceneNodeId) -> Result<SceneNode, SceneError> {
        let index = self
            .nodes
            .iter()
            .position(|node| node.id == id)
            .ok_or(SceneError::MissingNode)?;
        Ok(self.nodes.remove(index))
    }

    pub fn reorder(&mut self, id: SceneNodeId, index: usize) -> Result<(), SceneError> {
        let old = self
            .nodes
            .iter()
            .position(|node| node.id == id)
            .ok_or(SceneError::MissingNode)?;
        if index >= self.nodes.len() {
            return Err(SceneError::InvalidIndex);
        }
        let node = self.nodes.remove(old);
        self.nodes.insert(index, node);
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SceneError {
    InvalidNode,
    DuplicateId,
    MissingNode,
    InvalidIndex,
}

fn valid_color(color: Rgba) -> bool {
    [color.r, color.g, color.b, color.a]
        .iter()
        .all(|value| value.is_finite() && (0.0..=1.0).contains(value))
}

fn valid_stroke(stroke: PathStroke) -> bool {
    valid_color(stroke.color)
        && stroke.width.is_finite()
        && stroke.width > 0.0
        && stroke.width <= 100_000.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{geometry::Rect, math::Vec2};

    fn shape(id: u64) -> SceneNode {
        SceneNode {
            id: SceneNodeId(id),
            name: format!("shape-{id}"),
            transform: Mat3::IDENTITY,
            visible: true,
            locked: false,
            opacity: 1.0,
            kind: SceneNodeKind::Shape {
                geometry: Geometry::Rectangle(
                    Rect::from_origin_size(Vec2::ZERO, Vec2::new(20.0, 10.0)).unwrap(),
                ),
                fill: Some(Rgba {
                    r: 0.2,
                    g: 0.4,
                    b: 0.8,
                    a: 1.0,
                }),
                stroke: None,
            },
        }
    }

    #[test]
    fn mixed_node_kinds_share_transform_visibility_and_opacity() {
        let node = SceneNode {
            id: SceneNodeId(2),
            name: "caption".into(),
            transform: Mat3::translation(4.0, 8.0),
            visible: true,
            locked: false,
            opacity: 0.75,
            kind: SceneNodeKind::Text {
                content: "Hello scene".into(),
                font_family: Some("sans-serif".into()),
                font_size: 24.0,
                line_height: 30.0,
                align: TextAlign::Left,
                color: Rgba {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                    a: 1.0,
                },
            },
        };
        assert!(node.validate());
        assert_eq!(node.opacity, 0.75);
        assert_eq!(node.transform, Mat3::translation(4.0, 8.0));
    }

    #[test]
    fn scene_keeps_stable_ids_and_bottom_to_top_order() {
        let mut scene = Scene::new(640, 480).unwrap();
        scene.insert(shape(1), 0).unwrap();
        scene.insert(shape(2), 1).unwrap();
        scene.reorder(SceneNodeId(1), 1).unwrap();
        assert_eq!(
            scene.nodes.iter().map(|node| node.id.0).collect::<Vec<_>>(),
            vec![2, 1]
        );
        assert!(scene.validate());
    }

    #[test]
    fn rejects_duplicate_ids_invalid_opacity_and_bad_geometry() {
        let mut scene = Scene::new(100, 100).unwrap();
        scene.insert(shape(1), 0).unwrap();
        assert_eq!(scene.insert(shape(1), 0), Err(SceneError::DuplicateId));
        let mut invalid = shape(2);
        invalid.opacity = f64::NAN;
        assert_eq!(scene.insert(invalid, 1), Err(SceneError::InvalidNode));
    }

    #[test]
    fn rejects_zero_sized_scene() {
        assert!(Scene::new(0, 100).is_none());
    }
}
