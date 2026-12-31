//! Narrow, revision-checked WebAssembly facade for the Creative Studio scene runtime.
//!
//! This module deliberately exposes stable operations rather than Rust internals.
//! The browser host can mirror scene snapshots while the Rust runtime remains the
//! authoritative source of truth.
use wasm_bindgen::prelude::*;

use crate::{
    colour::Rgba,
    editor::{Document, Geometry},
    geometry::Rect,
    math::{Mat3, Vec2},
    resource_store::{ResourceId, ResourceKind},
    runtime::{SceneRuntimeAction, StudioRuntime},
    scene_canvas::SceneCanvasAdapter,
    scene::{SceneNode, SceneNodeId, SceneNodeKind},
    text_layout::TextAlign,
};

#[wasm_bindgen]
pub struct CreativeStudioRuntime {
    runtime: StudioRuntime,
    canvas: SceneCanvasAdapter,
    next_node_id: u64,
}

#[wasm_bindgen]
impl CreativeStudioRuntime {
    #[wasm_bindgen(constructor)]
    pub fn new(width: u32, height: u32) -> Result<CreativeStudioRuntime, JsValue> {
        let document = Document::new(width, height)
            .ok_or_else(|| JsValue::from_str("Canvas dimensions must be positive."))?;
        let runtime = StudioRuntime::new(document)
            .map_err(|error| js_error("Could not create project", error))?;
        Ok(Self {
            runtime,
            canvas: SceneCanvasAdapter::default(),
            next_node_id: 1,
        })
    }

    #[wasm_bindgen(js_name = fromArchive)]
    pub fn from_archive(bytes: &[u8]) -> Result<CreativeStudioRuntime, JsValue> {
        let runtime = StudioRuntime::load_project(bytes)
            .map_err(|error| js_error("Could not open project archive", error))?;
        let next_node_id = runtime
            .scene()
            .nodes
            .iter()
            .map(|node| node.id.0)
            .max()
            .unwrap_or(0)
            .checked_add(1)
            .ok_or_else(|| JsValue::from_str("Scene node ID space is exhausted."))?;
        Ok(Self {
            runtime,
            canvas: SceneCanvasAdapter::default(),
            next_node_id,
        })
    }

    pub fn revision(&self) -> u64 {
        self.runtime.revision()
    }

    #[wasm_bindgen(js_name = sceneSnapshot)]
    pub fn scene_snapshot(&self) -> String {
        let nodes = self
            .runtime
            .scene()
            .nodes
            .iter()
            .map(node_json)
            .collect::<Vec<_>>()
            .join(",");
        format!(
            "{{\"width\":{},\"height\":{},\"revision\":{},\"nodes\":[{}]}}",
            self.runtime.scene().width,
            self.runtime.scene().height,
            self.runtime.revision(),
            nodes
        )
    }

    #[wasm_bindgen(js_name = addRectangle)]
    pub fn add_rectangle(
        &mut self,
        name: &str,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        fill: &str,
    ) -> Result<u64, JsValue> {
        let geometry = Geometry::Rectangle(
            Rect::from_origin_size(Vec2::ZERO, Vec2::new(width, height))
                .ok_or_else(|| JsValue::from_str("Rectangle dimensions are invalid."))?,
        );
        self.add_node(
            name,
            Mat3::translation(x, y),
            SceneNodeKind::Shape {
                geometry,
                fill: Some(parse_color(fill)?),
                stroke: None,
            },
        )
    }

    #[wasm_bindgen(js_name = addEllipse)]
    pub fn add_ellipse(
        &mut self,
        name: &str,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        fill: &str,
    ) -> Result<u64, JsValue> {
        let geometry = Geometry::Ellipse(
            Rect::from_origin_size(Vec2::ZERO, Vec2::new(width, height))
                .ok_or_else(|| JsValue::from_str("Ellipse dimensions are invalid."))?,
        );
        self.add_node(
            name,
            Mat3::translation(x, y),
            SceneNodeKind::Shape {
                geometry,
                fill: Some(parse_color(fill)?),
                stroke: None,
            },
        )
    }

    #[wasm_bindgen(js_name = addText)]
    pub fn add_text(
        &mut self,
        name: &str,
        content: &str,
        x: f64,
        y: f64,
        font_size: f64,
        color: &str,
    ) -> Result<u64, JsValue> {
        if content.len() > 1_048_576
            || !font_size.is_finite()
            || !(1.0..=4096.0).contains(&font_size)
        {
            return Err(JsValue::from_str(
                "Text content or font size is outside the supported bounds.",
            ));
        }
        self.add_node(
            name,
            Mat3::translation(x, y),
            SceneNodeKind::Text {
                content: content.to_owned(),
                font_family: Some("sans-serif".to_owned()),
                font_size,
                line_height: font_size * 1.2,
                align: TextAlign::Left,
                color: parse_color(color)?,
            },
        )
    }

    #[wasm_bindgen(js_name = addImage)]
    #[allow(clippy::too_many_arguments)] // Mirrors the browser bridge's explicit image-placement arguments.
    pub fn add_image(
        &mut self,
        name: &str,
        mime_type: &str,
        bytes: &[u8],
        x: f64,
        y: f64,
        scale_x: f64,
        scale_y: f64,
    ) -> Result<u64, JsValue> {
        let mime = mime_type.to_ascii_lowercase();
        if !matches!(mime.as_str(), "image/png" | "image/jpeg" | "image/webp")
            || bytes.is_empty()
            || bytes.len() > 12 * 1024 * 1024
            || ![x, y, scale_x, scale_y]
                .iter()
                .all(|value| value.is_finite())
            || scale_x <= 0.0
            || scale_y <= 0.0
        {
            return Err(JsValue::from_str(
                "Image type, size or placement is invalid.",
            ));
        }
        let resource_id = self
            .runtime
            .insert_resource(ResourceKind::RasterImage, mime, bytes.to_vec())
            .map_err(|error| js_error("Could not store image", error))?;
        let transform = Mat3::translation(x, y) * Mat3::scale(scale_x, scale_y);
        match self.add_node(name, transform, SceneNodeKind::Image { resource_id }) {
            Ok(id) => Ok(id),
            Err(error) => {
                let _ = self.runtime.remove_resource(resource_id);
                Err(error)
            }
        }
    }

    #[wasm_bindgen(js_name = setNodeTransform)]
    pub fn set_node_transform(
        &mut self,
        id: u64,
        x: f64,
        y: f64,
        scale_x: f64,
        scale_y: f64,
        rotation_radians: f64,
    ) -> Result<(), JsValue> {
        if ![x, y, scale_x, scale_y, rotation_radians]
            .iter()
            .all(|value| value.is_finite())
            || scale_x.abs() < 1e-6
            || scale_y.abs() < 1e-6
        {
            return Err(JsValue::from_str("Transform values are invalid."));
        }
        let transform = Mat3::translation(x, y)
            * Mat3::rotation(rotation_radians)
            * Mat3::scale(scale_x, scale_y);
        self.apply(SceneRuntimeAction::Transform {
            id: SceneNodeId(id),
            transform,
        })
    }

    #[wasm_bindgen(js_name = setNodeState)]
    pub fn set_node_state(
        &mut self,
        id: u64,
        visible: bool,
        locked: bool,
        opacity: f64,
    ) -> Result<(), JsValue> {
        self.apply(SceneRuntimeAction::SetState {
            id: SceneNodeId(id),
            visible,
            locked,
            opacity,
        })
    }

    #[wasm_bindgen(js_name = setNodeFill)]
    pub fn set_node_fill(&mut self, id: u64, fill: &str) -> Result<(), JsValue> {
        let color = parse_color(fill)?;
        self.mutate_node(id, |node| {
            match &mut node.kind {
                SceneNodeKind::Shape { fill, .. } | SceneNodeKind::VectorPath { fill, .. } => {
                    *fill = Some(color)
                }
                SceneNodeKind::Text {
                    color: text_color, ..
                } => *text_color = color,
                _ => {
                    return Err(JsValue::from_str(
                        "This node does not support a fill colour.",
                    ))
                }
            }
            Ok(())
        })
    }

    #[wasm_bindgen(js_name = setNodeName)]
    pub fn set_node_name(&mut self, id: u64, name: &str) -> Result<(), JsValue> {
        if name.len() > 4096 {
            return Err(JsValue::from_str("Layer name is too long."));
        }
        self.mutate_node(id, |node| {
            node.name = name.to_owned();
            Ok(())
        })
    }

    #[wasm_bindgen(js_name = setTextFontSize)]
    pub fn set_text_font_size(&mut self, id: u64, font_size: f64) -> Result<(), JsValue> {
        if !font_size.is_finite() || !(1.0..=4096.0).contains(&font_size) {
            return Err(JsValue::from_str(
                "Font size is outside the supported range.",
            ));
        }
        self.mutate_node(id, |node| {
            if let SceneNodeKind::Text {
                font_size: current,
                line_height,
                ..
            } = &mut node.kind
            {
                *current = font_size;
                *line_height = font_size * 1.2;
                Ok(())
            } else {
                Err(JsValue::from_str("The selected node is not text."))
            }
        })
    }

    #[wasm_bindgen(js_name = setText)]
    pub fn set_text(&mut self, id: u64, content: &str) -> Result<(), JsValue> {
        if content.len() > 1_048_576 {
            return Err(JsValue::from_str("Text content is too long."));
        }
        self.mutate_node(id, |node| {
            if let SceneNodeKind::Text {
                content: current, ..
            } = &mut node.kind
            {
                *current = content.to_owned();
                Ok(())
            } else {
                Err(JsValue::from_str("The selected node is not text."))
            }
        })
    }

    #[wasm_bindgen(js_name = setNodeGeometry)]
    pub fn set_node_geometry(&mut self, id: u64, width: f64, height: f64) -> Result<(), JsValue> {
        let rect = Rect::from_origin_size(Vec2::ZERO, Vec2::new(width, height))
            .ok_or_else(|| JsValue::from_str("Object dimensions are invalid."))?;
        self.mutate_node(id, |node| {
            match &mut node.kind {
                SceneNodeKind::Shape {
                    geometry: Geometry::Rectangle(current),
                    ..
                } => *current = rect,
                SceneNodeKind::Shape {
                    geometry: Geometry::Ellipse(current),
                    ..
                } => *current = rect,
                _ => {
                    return Err(JsValue::from_str(
                        "Only rectangle and ellipse geometry can be resized here.",
                    ))
                }
            }
            Ok(())
        })
    }

    pub fn select(&mut self, id: u64) -> Result<(), JsValue> {
        self.apply(SceneRuntimeAction::Select {
            ids: vec![SceneNodeId(id)],
        })
    }

    #[wasm_bindgen(js_name = clearSelection)]
    pub fn clear_selection(&mut self) -> Result<(), JsValue> {
        self.apply(SceneRuntimeAction::Select { ids: Vec::new() })
    }

    pub fn reorder(&mut self, id: u64, index: usize) -> Result<(), JsValue> {
        self.apply(SceneRuntimeAction::Reorder {
            id: SceneNodeId(id),
            index,
        })
    }

    pub fn remove(&mut self, id: u64) -> Result<(), JsValue> {
        self.apply(SceneRuntimeAction::Remove {
            id: SceneNodeId(id),
        })
    }

    /// Start a host-captured pointer gesture. The host passes the scene-node ID
    /// whose native text/image bounds were hit; zero means no host-only hit.
    #[wasm_bindgen(js_name = pointerDown)]
    pub fn pointer_down(
        &mut self,
        x: f64,
        y: f64,
        host_hit_node_id: u64,
    ) -> Result<u64, JsValue> {
        self.canvas
            .pointer_down_with_text_hit_test(
                &mut self.runtime,
                Vec2::new(x, y),
                |node, _local| host_hit_node_id != 0 && node.id.0 == host_hit_node_id,
            )
            .map(|id| id.map(|value| value.0).unwrap_or(0))
            .map_err(|error| js_error("Canvas pointer-down was rejected", error))
    }

    /// Update the transient drag preview using host canvas coordinates.
    #[wasm_bindgen(js_name = pointerMove)]
    pub fn pointer_move(&mut self, x: f64, y: f64) -> Result<(), JsValue> {
        self.canvas
            .pointer_move(&mut self.runtime, Vec2::new(x, y))
            .map_err(|error| js_error("Canvas pointer-move was rejected", error))
    }

    /// Commit the active pointer gesture as one runtime revision.
    #[wasm_bindgen(js_name = pointerUp)]
    pub fn pointer_up(&mut self) -> Result<bool, JsValue> {
        self.canvas
            .pointer_up(&mut self.runtime)
            .map_err(|error| js_error("Canvas pointer-up was rejected", error))
    }

    /// Cancel an active gesture without committing its preview.
    #[wasm_bindgen(js_name = cancelPointer)]
    pub fn cancel_pointer(&mut self) -> bool {
        self.canvas.cancel_gesture()
    }

    #[wasm_bindgen(js_name = resourceBytes)]
    pub fn resource_bytes(&self, id: u64) -> Result<Vec<u8>, JsValue> {
        self.runtime
            .resources()
            .get(ResourceId(id))
            .map(|resource| resource.bytes.clone())
            .ok_or_else(|| JsValue::from_str("Resource does not exist."))
    }

    #[wasm_bindgen(js_name = resourceMime)]
    pub fn resource_mime(&self, id: u64) -> Result<String, JsValue> {
        self.runtime
            .resources()
            .get(ResourceId(id))
            .map(|resource| resource.mime_type.clone())
            .ok_or_else(|| JsValue::from_str("Resource does not exist."))
    }

    #[wasm_bindgen(js_name = saveProject)]
    pub fn save_project(&self) -> Result<Vec<u8>, JsValue> {
        self.runtime
            .save_project()
            .map_err(|error| js_error("Could not save project", error))
    }
}

impl CreativeStudioRuntime {
    fn mutate_node(
        &mut self,
        id: u64,
        update: impl FnOnce(&mut SceneNode) -> Result<(), JsValue>,
    ) -> Result<(), JsValue> {
        let mut scene = self.runtime.scene().clone();
        let node = scene
            .nodes
            .iter_mut()
            .find(|node| node.id == SceneNodeId(id))
            .ok_or_else(|| JsValue::from_str("Scene node does not exist."))?;
        update(node)?;
        if !node.validate() {
            return Err(JsValue::from_str(
                "The requested change violates scene validation.",
            ));
        }
        self.runtime
            .replace_scene(scene)
            .map_err(|error| js_error("Scene update was rejected", error))
    }

    fn add_node(
        &mut self,
        name: &str,
        transform: Mat3,
        kind: SceneNodeKind,
    ) -> Result<u64, JsValue> {
        if name.len() > 4096 {
            return Err(JsValue::from_str("Layer name is too long."));
        }
        let id = self.next_node_id;
        let next = id
            .checked_add(1)
            .ok_or_else(|| JsValue::from_str("Scene node ID space is exhausted."))?;
        let node = SceneNode {
            id: SceneNodeId(id),
            name: name.to_owned(),
            transform,
            visible: true,
            locked: false,
            opacity: 1.0,
            kind,
        };
        let index = self.runtime.scene().nodes.len();
        self.apply(SceneRuntimeAction::Add { node, index })?;
        self.next_node_id = next;
        Ok(id)
    }

    fn apply(&mut self, action: SceneRuntimeAction) -> Result<(), JsValue> {
        let revision = self.runtime.revision();
        self.runtime
            .execute_scene_action(revision, action)
            .map(|_| ())
            .map_err(|error| js_error("Scene operation was rejected", error))
    }
}

fn parse_color(value: &str) -> Result<Rgba, JsValue> {
    let raw = value.strip_prefix('#').unwrap_or(value);
    if raw.len() != 6 || !raw.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(JsValue::from_str(
            "Colour must be a six-digit hexadecimal value.",
        ));
    }
    let channel =
        |start| u8::from_str_radix(&raw[start..start + 2], 16).map(|v| f64::from(v) / 255.0);
    Ok(Rgba {
        r: channel(0).map_err(|_| JsValue::from_str("Invalid red channel."))?,
        g: channel(2).map_err(|_| JsValue::from_str("Invalid green channel."))?,
        b: channel(4).map_err(|_| JsValue::from_str("Invalid blue channel."))?,
        a: 1.0,
    })
}

fn node_json(node: &SceneNode) -> String {
    let (kind, x, y, width, height, color, content, font_size, resource_id) = match &node.kind {
        SceneNodeKind::Shape { geometry, fill, .. } => {
            let (w, h) = match geometry {
                Geometry::Rectangle(rect) | Geometry::Ellipse(rect) => {
                    (rect.width(), rect.height())
                }
                Geometry::Polygon(points) => {
                    let min_x = points
                        .iter()
                        .map(|point| point.x)
                        .fold(f64::INFINITY, f64::min);
                    let min_y = points
                        .iter()
                        .map(|point| point.y)
                        .fold(f64::INFINITY, f64::min);
                    let max_x = points
                        .iter()
                        .map(|point| point.x)
                        .fold(f64::NEG_INFINITY, f64::max);
                    let max_y = points
                        .iter()
                        .map(|point| point.y)
                        .fold(f64::NEG_INFINITY, f64::max);
                    (max_x - min_x, max_y - min_y)
                }
            };
            let kind = if matches!(geometry, Geometry::Ellipse(_)) {
                "ellipse"
            } else {
                "rect"
            };
            (
                kind,
                node.transform.m[0][2],
                node.transform.m[1][2],
                w,
                h,
                (*fill)
                    .map(color_hex)
                    .unwrap_or_else(|| "#000000".to_owned()),
                String::new(),
                0.0,
                None,
            )
        }
        SceneNodeKind::Text {
            content,
            font_size,
            color,
            ..
        } => (
            "text",
            node.transform.m[0][2],
            node.transform.m[1][2],
            300.0,
            *font_size * 1.4,
            color_hex(*color),
            content.clone(),
            *font_size,
            None,
        ),
        SceneNodeKind::Image { resource_id } => (
            "image",
            node.transform.m[0][2],
            node.transform.m[1][2],
            (node.transform.m[0][0].powi(2) + node.transform.m[1][0].powi(2)).sqrt(),
            (node.transform.m[0][1].powi(2) + node.transform.m[1][1].powi(2)).sqrt(),
            "#ffffff".to_owned(),
            String::new(),
            0.0,
            Some(resource_id.0),
        ),
        SceneNodeKind::Svg {
            resource_id,
            placement,
        } => (
            "svg",
            node.transform.m[0][2],
            node.transform.m[1][2],
            placement.size.x,
            placement.size.y,
            "#ffffff".to_owned(),
            String::new(),
            0.0,
            Some(resource_id.0),
        ),
        SceneNodeKind::VectorPath { .. } => (
            "path",
            node.transform.m[0][2],
            node.transform.m[1][2],
            1.0,
            1.0,
            "#000000".to_owned(),
            String::new(),
            0.0,
            None,
        ),
    };
    let resource = resource_id
        .map(|id| id.to_string())
        .unwrap_or_else(|| "null".to_owned());
    format!(
        "{{\"id\":{},\"type\":{},\"name\":{},\"x\":{},\"y\":{},\"w\":{},\"h\":{},\"fill\":{},\"opacity\":{},\"visible\":{},\"locked\":{},\"text\":{},\"fontSize\":{},\"resourceId\":{}}}",
        node.id.0, json_string(kind), json_string(&node.name), x, y, width, height,
        json_string(&color), node.opacity, node.visible, node.locked, json_string(&content), font_size, resource
    )
}

fn color_hex(color: Rgba) -> String {
    let channel = |value: f64| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!(
        "#{:02x}{:02x}{:02x}",
        channel(color.r),
        channel(color.g),
        channel(color.b)
    )
}

fn json_string(value: &str) -> String {
    let mut output = String::with_capacity(value.len() + 2);
    output.push('"');
    for character in value.chars() {
        match character {
            '"' => output.push_str("\\\""),
            '\\' => output.push_str("\\\\"),
            '\n' => output.push_str("\\n"),
            '\r' => output.push_str("\\r"),
            '\t' => output.push_str("\\t"),
            c if c <= '\u{1f}' => output.push_str(&format!("\\u{:04x}", c as u32)),
            c => output.push(c),
        }
    }
    output.push('"');
    output
}

fn js_error(context: &str, error: impl std::fmt::Debug) -> JsValue {
    JsValue::from_str(&format!("{context}: {error:?}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wasm_facade_creates_revisioned_scene_and_round_trips_archive() {
        let mut runtime = CreativeStudioRuntime::new(1200, 800).unwrap();
        runtime
            .add_rectangle("Card", 10.0, 20.0, 200.0, 120.0, "#aabbcc")
            .unwrap();
        assert_eq!(runtime.revision(), 1);
        let snapshot = runtime.scene_snapshot();
        assert!(snapshot.contains(r#""id":1"#));
        assert!(snapshot.contains(r##""fill":"#aabbcc""##));
        let archive = runtime.save_project().unwrap();
        let restored = CreativeStudioRuntime::from_archive(&archive).unwrap();
        assert_eq!(restored.revision(), 0);
        assert_eq!(restored.runtime.scene().nodes.len(), 1);
    }

    #[test]
    fn wasm_facade_updates_text_metadata_and_preserves_image_resource_metadata() {
        let mut runtime = CreativeStudioRuntime::new(1200, 800).unwrap();
        let text_id = runtime
            .add_text("Caption", "Hello", 20.0, 30.0, 32.0, "#112233")
            .unwrap();
        runtime.set_node_name(text_id, "Headline").unwrap();
        runtime.set_text_font_size(text_id, 40.0).unwrap();
        runtime.set_text(text_id, "Updated").unwrap();
        let image_id = runtime
            .add_image("Photo", "image/webp", &[1, 2, 3], 5.0, 6.0, 180.0, 90.0)
            .unwrap();
        let image_resource = runtime
            .runtime
            .scene()
            .nodes
            .iter()
            .find(|node| node.id == SceneNodeId(image_id))
            .and_then(|node| match &node.kind {
                SceneNodeKind::Image { resource_id } => Some(resource_id.0),
                _ => None,
            })
            .unwrap();
        let snapshot = runtime.scene_snapshot();
        assert!(snapshot.contains(r#""name":"Headline""#));
        assert!(snapshot.contains(r#""text":"Updated""#));
        assert!(snapshot.contains(r#""fontSize":40"#));
        assert!(snapshot.contains(r#""w":180"#));
        assert!(snapshot.contains(r#""h":90"#));
        assert_eq!(runtime.resource_mime(image_resource).unwrap(), "image/webp");
    }

    #[test]
    fn wasm_pointer_api_commits_drag_and_uses_host_hit_for_text() {
        let mut runtime = CreativeStudioRuntime::new(120, 100).unwrap();
        let shape = runtime
            .add_rectangle("Card", 10.0, 10.0, 30.0, 30.0, "#aabbcc")
            .unwrap();
        assert_eq!(runtime.pointer_down(15.0, 15.0, 0).unwrap(), shape);
        runtime.pointer_move(25.0, 20.0).unwrap();
        assert!(runtime.pointer_up().unwrap());
        let moved = runtime
            .runtime
            .scene()
            .get(SceneNodeId(shape))
            .unwrap();
        assert_eq!(moved.transform, Mat3::translation(10.0, 5.0));

        let text = runtime
            .add_text("Label", "Host shaped", 50.0, 20.0, 18.0, "#ffffff")
            .unwrap();
        assert_eq!(runtime.pointer_down(200.0, 200.0, text).unwrap(), text);
        assert!(runtime.cancel_pointer());
        assert!(!runtime.pointer_up().unwrap());
    }

    #[test]
    fn color_parser_and_json_escaping_are_deterministic() {
        let color = parse_color("#aabbcc").unwrap();
        assert!((color.r - 170.0 / 255.0).abs() < 1e-12);
        assert_eq!(json_string("hello \"studio\""), r#""hello \"studio\"""#);
    }
}
