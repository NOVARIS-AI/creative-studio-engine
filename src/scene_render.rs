//! Ordered rendering boundary for first-class mixed-asset scenes.
//!
//! Platform adapters provide decoding, font shaping/rasterization and optional
//! vector backends through SceneNodeRasterizer. This module owns validation,
//! painter order, visibility and node opacity so every adapter follows the same
//! scene semantics. A rasterizer must return a document-sized transparent layer
//! with the node's local-to-scene transform already applied; it must not apply
//! node.opacity (the compositor applies that exactly once).
use crate::{
    colour::Rgba,
    render::{Pixel, RenderTarget},
    scene::{Scene, SceneNode},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SceneRenderError<E> {
    InvalidScene,
    InvalidTarget,
    Node { id: u64, source: E },
}

/// Host boundary for operations that depend on platform facilities.
///
/// Implementations should resolve image bytes from the project resource store,
/// rasterize SVG/vector geometry, and use the host's text shaping and font
/// rasterizer for text. Return None only when the node is intentionally empty.
pub trait SceneNodeRasterizer {
    type Error;
    fn rasterize_node(
        &mut self,
        node: &SceneNode,
        width: u32,
        height: u32,
    ) -> Result<Option<RenderTarget>, Self::Error>;
}

/// Render a scene in its canonical bottom-to-top order.
pub fn render_scene<R: SceneNodeRasterizer>(
    scene: &Scene,
    background: Rgba,
    rasterizer: &mut R,
) -> Result<RenderTarget, SceneRenderError<R::Error>> {
    if !scene.validate() {
        return Err(SceneRenderError::InvalidScene);
    }
    let mut output = RenderTarget::new(scene.width, scene.height, background)
        .ok_or(SceneRenderError::InvalidTarget)?;
    for node in &scene.nodes {
        if !node.visible || node.opacity <= 0.0 {
            continue;
        }
        let Some(layer) = rasterizer
            .rasterize_node(node, scene.width, scene.height)
            .map_err(|source| SceneRenderError::Node { id: node.id.0, source })?
        else {
            continue;
        };
        if layer.width != scene.width || layer.height != scene.height {
            return Err(SceneRenderError::InvalidTarget);
        }
        let mut pixels = Vec::with_capacity((scene.width as usize) * (scene.height as usize));
        for y in 0..scene.height {
            for x in 0..scene.width {
                let pixel = layer.get_pixel(x, y)
                    .ok_or(SceneRenderError::InvalidTarget)?;
                pixels.push(Pixel {
                    r: pixel.r,
                    g: pixel.g,
                    b: pixel.b,
                    a: (f64::from(pixel.a) * node.opacity).round().clamp(0.0, 255.0) as u8,
                });
            }
        }
        let isolated = RenderTarget::from_pixels(scene.width, scene.height, pixels)
            .ok_or(SceneRenderError::InvalidTarget)?;
        if !output.composite_over(&isolated) {
            return Err(SceneRenderError::InvalidTarget);
        }
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{math::Mat3, scene::{SceneNodeId, SceneNodeKind}};

    struct SolidRasterizer;
    impl SceneNodeRasterizer for SolidRasterizer {
        type Error = ();
        fn rasterize_node(&mut self, _: &SceneNode, width: u32, height: u32)
            -> Result<Option<RenderTarget>, Self::Error>
        {
            let pixels = vec![Pixel { r: 255, g: 0, b: 0, a: 255 }; (width * height) as usize];
            Ok(RenderTarget::from_pixels(width, height, pixels))
        }
    }

    fn node(id: u64, opacity: f64, visible: bool) -> SceneNode {
        SceneNode {
            id: SceneNodeId(id),
            name: format!("node-{id}"),
            transform: Mat3::IDENTITY,
            visible,
            locked: false,
            opacity,
            kind: SceneNodeKind::Shape {
                geometry: crate::editor::Geometry::Rectangle(
                    crate::geometry::Rect::from_origin_size(
                        crate::math::Vec2::ZERO,
                        crate::math::Vec2::new(2.0, 2.0),
                    ).unwrap(),
                ),
                fill: Some(Rgba { r: 1.0, g: 0.0, b: 0.0, a: 1.0 }),
                stroke: None,
            },
        }
    }

    #[test]
    fn skips_hidden_nodes_and_applies_opacity_once() {
        let mut scene = Scene::new(2, 2).unwrap();
        scene.insert(node(1, 0.0, true), 0).unwrap();
        scene.insert(node(2, 0.5, true), 1).unwrap();
        scene.insert(node(3, 1.0, false), 2).unwrap();
        let mut rasterizer = SolidRasterizer;
        let output = render_scene(&scene, Rgba { r: 0.0, g: 0.0, b: 0.0, a: 0.0 }, &mut rasterizer).unwrap();
        assert_eq!(output.get_pixel(0, 0).unwrap().a, 128);
    }
}
