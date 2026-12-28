//! Optional antialiased CPU scene rasterizer powered by tiny-skia.
//! Shapes use tiny-skia's coverage rasterizer; non-shape nodes retain the
//! engine's built-in/host adapter path so this backend never fabricates assets.
use crate::{
    colour::Rgba,
    editor::Geometry,
    math::Vec2,
    render::{Pixel, RenderTarget},
    resource_store::ResourceStore,
    scene::{SceneNode, SceneNodeKind},
    scene_render::{BuiltinRasterError, BuiltinSceneRasterizer, SceneNodeRasterizer},
};

pub struct TinySkiaSceneRasterizer<'a> {
    fallback: BuiltinSceneRasterizer<'a>,
}

impl<'a> TinySkiaSceneRasterizer<'a> {
    pub fn new(resources: &'a ResourceStore) -> Self {
        Self {
            fallback: BuiltinSceneRasterizer::new(resources),
        }
    }

    fn transformed(node: &SceneNode, point: Vec2) -> Result<tiny_skia::Point, BuiltinRasterError> {
        let point = node.transform.transform_point(point);
        if !point.is_finite()
            || point.x.abs() > f64::from(f32::MAX)
            || point.y.abs() > f64::from(f32::MAX)
        {
            return Err(BuiltinRasterError::InvalidAsset);
        }
        Ok(tiny_skia::Point::from_xy(point.x as f32, point.y as f32))
    }

    fn shape_path(
        node: &SceneNode,
        geometry: &Geometry,
    ) -> Result<tiny_skia::Path, BuiltinRasterError> {
        let mut builder = tiny_skia::PathBuilder::new();
        match geometry {
            Geometry::Rectangle(rect) => {
                let points = [
                    rect.min,
                    Vec2::new(rect.max.x, rect.min.y),
                    rect.max,
                    Vec2::new(rect.min.x, rect.max.y),
                ];
                let first = Self::transformed(node, points[0])?;
                builder.move_to(first.x, first.y);
                for point in points.iter().skip(1) {
                    let p = Self::transformed(node, *point)?;
                    builder.line_to(p.x, p.y);
                }
                builder.close();
            }
            Geometry::Ellipse(rect) => {
                let center = (rect.min + rect.max) * 0.5;
                let rx = rect.width() * 0.5;
                let ry = rect.height() * 0.5;
                if rx <= 0.0 || ry <= 0.0 {
                    return Err(BuiltinRasterError::InvalidAsset);
                }
                let k = 0.552_284_749_8;
                let points = [
                    center + Vec2::new(rx, 0.0),
                    center + Vec2::new(0.0, ry),
                    center + Vec2::new(-rx, 0.0),
                    center + Vec2::new(0.0, -ry),
                ];
                let p0 = Self::transformed(node, points[0])?;
                let p1 = Self::transformed(node, points[1])?;
                let p2 = Self::transformed(node, points[2])?;
                let p3 = Self::transformed(node, points[3])?;
                let c0 = Self::transformed(node, center + Vec2::new(rx, k * ry))?;
                let c1 = Self::transformed(node, center + Vec2::new(k * rx, ry))?;
                let c2 = Self::transformed(node, center + Vec2::new(-k * rx, ry))?;
                let c3 = Self::transformed(node, center + Vec2::new(-rx, k * ry))?;
                let c4 = Self::transformed(node, center + Vec2::new(-rx, -k * ry))?;
                let c5 = Self::transformed(node, center + Vec2::new(-k * rx, -ry))?;
                let c6 = Self::transformed(node, center + Vec2::new(k * rx, -ry))?;
                let c7 = Self::transformed(node, center + Vec2::new(rx, -k * ry))?;
                builder.move_to(p0.x, p0.y);
                builder.cubic_to(c0.x, c0.y, c1.x, c1.y, p1.x, p1.y);
                builder.cubic_to(c2.x, c2.y, c3.x, c3.y, p2.x, p2.y);
                builder.cubic_to(c4.x, c4.y, c5.x, c5.y, p3.x, p3.y);
                builder.cubic_to(c6.x, c6.y, c7.x, c7.y, p0.x, p0.y);
                builder.close();
            }
            Geometry::Polygon(points) => {
                let Some(first) = points.first() else {
                    return Err(BuiltinRasterError::InvalidAsset);
                };
                let first = Self::transformed(node, *first)?;
                builder.move_to(first.x, first.y);
                for point in points.iter().skip(1) {
                    let p = Self::transformed(node, *point)?;
                    builder.line_to(p.x, p.y);
                }
                builder.close();
            }
        }
        builder.finish().ok_or(BuiltinRasterError::InvalidAsset)
    }

    fn paint(color: Rgba) -> Result<tiny_skia::Paint<'static>, BuiltinRasterError> {
        let color = tiny_skia::Color::from_rgba(
            color.r.clamp(0.0, 1.0) as f32,
            color.g.clamp(0.0, 1.0) as f32,
            color.b.clamp(0.0, 1.0) as f32,
            color.a.clamp(0.0, 1.0) as f32,
        )
        .ok_or(BuiltinRasterError::InvalidAsset)?;
        Ok(tiny_skia::Paint {
            shader: tiny_skia::Shader::SolidColor(color),
            anti_alias: true,
            ..Default::default()
        })
    }

    fn to_target(pixmap: tiny_skia::Pixmap) -> Result<RenderTarget, BuiltinRasterError> {
        let pixels = pixmap
            .data()
            .as_chunks::<4>()
            .0
            .iter()
            .map(|rgba| {
                let alpha = u16::from(rgba[3]);
                if alpha == 0 {
                    Pixel::TRANSPARENT
                } else {
                    let unpremultiply = |channel: u8| {
                        ((u16::from(channel) * 255 + alpha / 2) / alpha).min(255) as u8
                    };
                    Pixel {
                        r: unpremultiply(rgba[0]),
                        g: unpremultiply(rgba[1]),
                        b: unpremultiply(rgba[2]),
                        a: rgba[3],
                    }
                }
            })
            .collect();
        RenderTarget::from_pixels(pixmap.width(), pixmap.height(), pixels)
            .ok_or(BuiltinRasterError::InvalidAsset)
    }
}

impl SceneNodeRasterizer for TinySkiaSceneRasterizer<'_> {
    type Error = BuiltinRasterError;

    fn rasterize_node(
        &mut self,
        node: &SceneNode,
        width: u32,
        height: u32,
    ) -> Result<Option<RenderTarget>, Self::Error> {
        let SceneNodeKind::Shape {
            geometry,
            fill,
            stroke,
        } = &node.kind
        else {
            return self.fallback.rasterize_node(node, width, height);
        };
        let pixel_count = u64::from(width) * u64::from(height);
        if width == 0 || height == 0 || pixel_count > 16 * 1024 * 1024 {
            return Err(BuiltinRasterError::InvalidAsset);
        }
        let path = Self::shape_path(node, geometry)?;
        let mut pixmap =
            tiny_skia::Pixmap::new(width, height).ok_or(BuiltinRasterError::InvalidAsset)?;
        if let Some(fill) = fill {
            pixmap.fill_path(
                &path,
                &Self::paint(*fill)?,
                tiny_skia::FillRule::Winding,
                tiny_skia::Transform::identity(),
                None,
            );
        }
        if let Some(stroke) = stroke {
            pixmap.stroke_path(
                &path,
                &Self::paint(stroke.color)?,
                &tiny_skia::Stroke {
                    width: stroke.width as f32,
                    ..Default::default()
                },
                tiny_skia::Transform::identity(),
                None,
            );
        }
        Ok(Some(Self::to_target(pixmap)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        geometry::Rect,
        math::{Mat3, Vec2},
        scene::{Scene, SceneNodeId},
        scene_render,
    };

    #[test]
    fn antialiased_shape_renderer_produces_coverage_at_fractional_edges() {
        let mut scene = Scene::new(4, 4).unwrap();
        scene
            .insert(
                SceneNode {
                    id: SceneNodeId(1),
                    name: "fractional rectangle".into(),
                    transform: Mat3::IDENTITY,
                    visible: true,
                    locked: false,
                    opacity: 1.0,
                    kind: SceneNodeKind::Shape {
                        geometry: Geometry::Rectangle(
                            Rect::from_origin_size(Vec2::new(0.25, 0.25), Vec2::new(2.5, 2.5))
                                .unwrap(),
                        ),
                        fill: Some(Rgba {
                            r: 1.0,
                            g: 0.0,
                            b: 0.0,
                            a: 1.0,
                        }),
                        stroke: None,
                    },
                },
                0,
            )
            .unwrap();
        let resources = ResourceStore::new(1024).unwrap();
        let mut rasterizer = TinySkiaSceneRasterizer::new(&resources);
        let target = scene_render::render_scene(
            &scene,
            Rgba {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            },
            &mut rasterizer,
        )
        .unwrap();
        let edge = target.get_pixel(0, 0).unwrap();
        let center = target.get_pixel(1, 1).unwrap();
        assert!(edge.a > 0 && edge.a < 255);
        assert_eq!(center.a, 255);
    }
}
