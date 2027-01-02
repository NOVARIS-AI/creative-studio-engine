//! Ordered rendering boundary and built-in CPU scene rasterization.
use crate::{
    colour::Rgba,
    editor::Geometry,
    math::Vec2,
    render::{Pixel, RenderTarget},
    resource_store::{ResourceKind, ResourceStore},
    scene::{Scene, SceneNode, SceneNodeKind},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SceneRenderError<E> {
    InvalidScene,
    InvalidTarget,
    Node { id: u64, source: E },
}

pub trait SceneNodeRasterizer {
    type Error;
    /// Return a document-sized transparent surface. Apply node.transform here;
    /// the ordered compositor applies node.opacity exactly once.
    fn rasterize_node(
        &mut self,
        node: &SceneNode,
        width: u32,
        height: u32,
    ) -> Result<Option<RenderTarget>, Self::Error>;
}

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
            .map_err(|source| SceneRenderError::Node {
                id: node.id.0,
                source,
            })?
        else {
            continue;
        };
        if layer.width != scene.width || layer.height != scene.height {
            return Err(SceneRenderError::InvalidTarget);
        }
        let mut pixels = Vec::with_capacity(layer.pixels().len());
        for pixel in layer.pixels() {
            pixels.push(Pixel {
                r: pixel.r,
                g: pixel.g,
                b: pixel.b,
                a: (f64::from(pixel.a) * node.opacity)
                    .round()
                    .clamp(0.0, 255.0) as u8,
            });
        }
        let isolated = RenderTarget::from_pixels(scene.width, scene.height, pixels)
            .ok_or(SceneRenderError::InvalidTarget)?;
        if !output.composite_over(&isolated) {
            return Err(SceneRenderError::InvalidTarget);
        }
    }
    Ok(output)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuiltinRasterError {
    SingularTransform,
    MissingResource,
    UnsupportedImageEncoding,
    TextRequiresHostRasterizer,
    SvgUnavailable,
    InvalidAsset,
}

/// CPU rasterizer for geometric scene nodes. SVG and vector support are enabled
/// by their respective optional features. Raster image decoding and text glyph
/// rasterization remain explicit host responsibilities; no fake placeholder is
/// emitted for either kind.
pub struct BuiltinSceneRasterizer<'a> {
    resources: &'a ResourceStore,
}
impl<'a> BuiltinSceneRasterizer<'a> {
    pub fn new(resources: &'a ResourceStore) -> Self {
        Self { resources }
    }
}

impl SceneNodeRasterizer for BuiltinSceneRasterizer<'_> {
    type Error = BuiltinRasterError;
    fn rasterize_node(
        &mut self,
        node: &SceneNode,
        width: u32,
        height: u32,
    ) -> Result<Option<RenderTarget>, Self::Error> {
        let inverse = crate::editor::inverse_affine(node.transform)
            .ok_or(BuiltinRasterError::SingularTransform)?;
        match &node.kind {
            SceneNodeKind::Shape {
                geometry,
                fill,
                stroke,
            } => rasterize_shape(width, height, inverse, geometry, *fill, *stroke),
            SceneNodeKind::Image { resource_id } => {
                let resource = self
                    .resources
                    .get(*resource_id)
                    .ok_or(BuiltinRasterError::MissingResource)?;
                if resource.kind != ResourceKind::RasterImage {
                    return Err(BuiltinRasterError::InvalidAsset);
                }
                Err(BuiltinRasterError::UnsupportedImageEncoding)
            }
            SceneNodeKind::Text { .. } => Err(BuiltinRasterError::TextRequiresHostRasterizer),
            SceneNodeKind::Svg {
                resource_id,
                placement,
            } => {
                let resource = self
                    .resources
                    .get(*resource_id)
                    .ok_or(BuiltinRasterError::MissingResource)?;
                if resource.kind != ResourceKind::VectorImage
                    || !resource.mime_type.eq_ignore_ascii_case("image/svg+xml")
                {
                    return Err(BuiltinRasterError::InvalidAsset);
                }
                #[cfg(feature = "resvg-backend")]
                {
                    let sw = placement.size.x.round().max(1.0) as u32;
                    let sh = placement.size.y.round().max(1.0) as u32;
                    let image = crate::svg_raster::rasterize_svg(&resource.bytes, sw, sh)
                        .map_err(|_| BuiltinRasterError::InvalidAsset)?;
                    let mut layer = RenderTarget::new(
                        width,
                        height,
                        Rgba {
                            r: 0.0,
                            g: 0.0,
                            b: 0.0,
                            a: 0.0,
                        },
                    )
                    .ok_or(BuiltinRasterError::InvalidAsset)?;
                    blit_transformed(
                        &mut layer,
                        &image,
                        inverse,
                        placement.origin,
                        placement.opacity,
                    )?;
                    Ok(Some(layer))
                }
                #[cfg(not(feature = "resvg-backend"))]
                {
                    let _ = placement;
                    Err(BuiltinRasterError::SvgUnavailable)
                }
            }
            SceneNodeKind::VectorPath {
                path,
                fill,
                stroke,
                tolerance,
            } => {
                #[cfg(feature = "lyon-backend")]
                {
                    let placement = crate::asset_render::VectorPathPlacement {
                        path: path.clone(),
                        transform: node.transform,
                        fill: *fill,
                        stroke: *stroke,
                        opacity: 1.0,
                        tolerance: *tolerance,
                    };
                    let mut layer = RenderTarget::new(
                        width,
                        height,
                        Rgba {
                            r: 0.0,
                            g: 0.0,
                            b: 0.0,
                            a: 0.0,
                        },
                    )
                    .ok_or(BuiltinRasterError::InvalidAsset)?;
                    crate::asset_render::composite_vector_path(&mut layer, &placement)
                        .map_err(|_| BuiltinRasterError::InvalidAsset)?;
                    Ok(Some(layer))
                }
                #[cfg(not(feature = "lyon-backend"))]
                {
                    let _ = (path, fill, stroke, tolerance);
                    Err(BuiltinRasterError::InvalidAsset)
                }
            }
        }
    }
}

fn rasterize_shape(
    width: u32,
    height: u32,
    inverse: crate::math::Mat3,
    geometry: &Geometry,
    fill: Option<Rgba>,
    stroke: Option<crate::asset_render::PathStroke>,
) -> Result<Option<RenderTarget>, BuiltinRasterError> {
    let mut layer = RenderTarget::new(
        width,
        height,
        Rgba {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.0,
        },
    )
    .ok_or(BuiltinRasterError::InvalidAsset)?;
    for y in 0..height {
        for x in 0..width {
            let p = inverse.transform_point(Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5));
            let inside = shape_contains(geometry, p);
            let edge = stroke.is_some_and(|s| shape_edge(geometry, p, s.width * 0.5));
            let color = if edge {
                stroke.map(|s| s.color)
            } else if inside {
                fill
            } else {
                None
            };
            if let Some(color) = color {
                layer.blend_pixel(x, y, color, crate::render_advanced::BlendMode::Normal);
            }
        }
    }
    Ok(Some(layer))
}

fn shape_contains(g: &Geometry, p: Vec2) -> bool {
    match g {
        Geometry::Rectangle(r) => r.contains(p),
        Geometry::Ellipse(r) => {
            let rx = r.width() * 0.5;
            let ry = r.height() * 0.5;
            if rx <= 0.0 || ry <= 0.0 {
                return false;
            }
            let c = (r.min + r.max) * 0.5;
            let x = (p.x - c.x) / rx;
            let y = (p.y - c.y) / ry;
            x * x + y * y <= 1.0
        }
        Geometry::Polygon(points) => {
            let mut inside = false;
            let mut j = points.len() - 1;
            for i in 0..points.len() {
                let a = points[i];
                let b = points[j];
                if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x
                {
                    inside = !inside
                }
                j = i;
            }
            inside
        }
    }
}
fn shape_edge(g: &Geometry, p: Vec2, r: f64) -> bool {
    if r <= 0.0 {
        return false;
    }
    match g {
        Geometry::Rectangle(b) => {
            let outer = crate::geometry::Rect {
                min: Vec2::new(b.min.x - r, b.min.y - r),
                max: Vec2::new(b.max.x + r, b.max.y + r),
            };
            let inner = crate::geometry::Rect {
                min: Vec2::new(b.min.x + r, b.min.y + r),
                max: Vec2::new(b.max.x - r, b.max.y - r),
            };
            outer.contains(p) && !inner.contains(p)
        }
        Geometry::Ellipse(b) => {
            let rx = b.width() * 0.5;
            let ry = b.height() * 0.5;
            if rx <= 0.0 || ry <= 0.0 {
                return false;
            }
            let c = (b.min + b.max) * 0.5;
            let q = ((p.x - c.x) / rx).powi(2) + ((p.y - c.y) / ry).powi(2);
            let band = r / rx.max(ry);
            (q - 1.0).abs() <= band * 2.0
        }
        Geometry::Polygon(points) => points.iter().enumerate().any(|(i, a)| {
            let b = points[(i + 1) % points.len()];
            let d = b - *a;
            let len = d.length_squared();
            if len <= f64::EPSILON {
                return p.distance(*a) <= r;
            }
            let t = ((p - *a).dot(d) / len).clamp(0.0, 1.0);
            p.distance(*a + d * t) <= r
        }),
    }
}

#[cfg(feature = "resvg-backend")]
fn blit_transformed(
    target: &mut RenderTarget,
    image: &crate::image_pipeline::RgbaImage,
    inverse: crate::math::Mat3,
    origin: Vec2,
    opacity: f64,
) -> Result<(), BuiltinRasterError> {
    for y in 0..target.height {
        for x in 0..target.width {
            let local =
                inverse.transform_point(Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5)) - origin;
            let sx = local.x.floor() as i64;
            let sy = local.y.floor() as i64;
            if sx >= 0 && sy >= 0 && (sx as usize) < image.width && (sy as usize) < image.height {
                let [r, g, b, a] = image
                    .pixel(sx as usize, sy as usize)
                    .ok_or(BuiltinRasterError::InvalidAsset)?;
                if a > 0 {
                    target.blend_pixel(
                        x,
                        y,
                        Rgba {
                            r: f64::from(r) / 255.0,
                            g: f64::from(g) / 255.0,
                            b: f64::from(b) / 255.0,
                            a: f64::from(a) / 255.0 * opacity,
                        },
                        crate::render_advanced::BlendMode::Normal,
                    );
                }
            }
        }
    }
    Ok(())
}

/// Platform services for formats that require a host decoder or font engine.
/// The host must apply the supplied node transform and return a full-scene layer.
pub trait SceneHostServices {
    type Error;
    fn rasterize_image(
        &mut self,
        resource: &crate::resource_store::Resource,
        node: &SceneNode,
        width: u32,
        height: u32,
    ) -> Result<RenderTarget, Self::Error>;
    fn rasterize_text(
        &mut self,
        node: &SceneNode,
        width: u32,
        height: u32,
    ) -> Result<RenderTarget, Self::Error>;
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostedRasterError<E> {
    Builtin(BuiltinRasterError),
    Host(E),
    MissingResource,
    InvalidSurface,
}
/// Completes image and text rendering through explicit host services while
/// retaining the built-in CPU shape/SVG/vector implementations.
pub struct HostedSceneRasterizer<'a, H> {
    builtin: BuiltinSceneRasterizer<'a>,
    host: H,
}
impl<'a, H> HostedSceneRasterizer<'a, H> {
    pub fn new(resources: &'a ResourceStore, host: H) -> Self {
        Self {
            builtin: BuiltinSceneRasterizer::new(resources),
            host,
        }
    }
    pub fn host(&self) -> &H {
        &self.host
    }
    pub fn host_mut(&mut self) -> &mut H {
        &mut self.host
    }
}
impl<H: SceneHostServices> SceneNodeRasterizer for HostedSceneRasterizer<'_, H> {
    type Error = HostedRasterError<H::Error>;
    fn rasterize_node(
        &mut self,
        node: &SceneNode,
        width: u32,
        height: u32,
    ) -> Result<Option<RenderTarget>, Self::Error> {
        let surface = match &node.kind {
            SceneNodeKind::Image { resource_id } => {
                let resource = self
                    .builtin
                    .resources
                    .get(*resource_id)
                    .ok_or(HostedRasterError::MissingResource)?;
                self.host
                    .rasterize_image(resource, node, width, height)
                    .map_err(HostedRasterError::Host)?
            }
            SceneNodeKind::Text { .. } => self
                .host
                .rasterize_text(node, width, height)
                .map_err(HostedRasterError::Host)?,
            _ => {
                return self
                    .builtin
                    .rasterize_node(node, width, height)
                    .map_err(HostedRasterError::Builtin)
            }
        };
        if surface.width != width || surface.height != height {
            return Err(HostedRasterError::InvalidSurface);
        }
        Ok(Some(surface))
    }
}

#[cfg(test)]
mod builtin_tests {
    use super::*;
    use crate::{
        geometry::Rect,
        math::{Mat3, Vec2},
        scene::{SceneNodeId, SceneNodeKind},
    };
    fn shape_node(transform: Mat3) -> SceneNode {
        SceneNode {
            id: SceneNodeId(11),
            name: "rect".into(),
            transform,
            visible: true,
            locked: false,
            opacity: 1.0,
            kind: SceneNodeKind::Shape {
                geometry: Geometry::Rectangle(
                    Rect::from_origin_size(Vec2::ZERO, Vec2::new(2.0, 2.0)).unwrap(),
                ),
                fill: Some(Rgba {
                    r: 1.0,
                    g: 0.0,
                    b: 0.0,
                    a: 1.0,
                }),
                stroke: None,
            },
        }
    }
    #[test]
    fn builtin_shape_rasterizer_applies_affine_transform() {
        let resources = ResourceStore::new(1024).unwrap();
        let mut rasterizer = BuiltinSceneRasterizer::new(&resources);
        let layer = rasterizer
            .rasterize_node(&shape_node(Mat3::translation(2.0, 1.0)), 6, 4)
            .unwrap()
            .unwrap();
        assert_eq!(
            layer.get_pixel(2, 1).unwrap(),
            Pixel {
                r: 255,
                g: 0,
                b: 0,
                a: 255
            }
        );
        assert_eq!(layer.get_pixel(0, 0).unwrap(), Pixel::TRANSPARENT);
    }
    #[test]
    fn builtin_shape_rasterizer_handles_ellipse_and_polygon() {
        let resources = ResourceStore::new(1024).unwrap();
        let mut rasterizer = BuiltinSceneRasterizer::new(&resources);
        let mut ellipse = shape_node(Mat3::IDENTITY);
        ellipse.kind = SceneNodeKind::Shape {
            geometry: Geometry::Ellipse(
                Rect::from_origin_size(Vec2::ZERO, Vec2::new(4.0, 4.0)).unwrap(),
            ),
            fill: Some(Rgba {
                r: 0.0,
                g: 1.0,
                b: 0.0,
                a: 1.0,
            }),
            stroke: None,
        };
        let layer = rasterizer.rasterize_node(&ellipse, 4, 4).unwrap().unwrap();
        assert_eq!(layer.get_pixel(0, 0).unwrap(), Pixel::TRANSPARENT);
        assert_eq!(layer.get_pixel(2, 2).unwrap().g, 255);
        let mut polygon = shape_node(Mat3::IDENTITY);
        polygon.kind = SceneNodeKind::Shape {
            geometry: Geometry::Polygon(vec![
                Vec2::new(0.0, 0.0),
                Vec2::new(4.0, 0.0),
                Vec2::new(2.0, 4.0),
            ]),
            fill: Some(Rgba {
                r: 0.0,
                g: 0.0,
                b: 1.0,
                a: 1.0,
            }),
            stroke: None,
        };
        let layer = rasterizer.rasterize_node(&polygon, 4, 4).unwrap().unwrap();
        assert_eq!(layer.get_pixel(2, 1).unwrap().b, 255);
        assert_eq!(layer.get_pixel(0, 3).unwrap(), Pixel::TRANSPARENT);
    }
    #[test]
    fn mixed_scene_composites_bottom_to_top_with_shared_opacity() {
        let mut scene = Scene::new(2, 2).unwrap();
        let mut bottom = shape_node(Mat3::IDENTITY);
        bottom.id = SceneNodeId(1);
        bottom.kind = SceneNodeKind::Shape {
            geometry: Geometry::Rectangle(
                Rect::from_origin_size(Vec2::ZERO, Vec2::new(2.0, 2.0)).unwrap(),
            ),
            fill: Some(Rgba {
                r: 1.0,
                g: 0.0,
                b: 0.0,
                a: 1.0,
            }),
            stroke: None,
        };
        let mut top = shape_node(Mat3::IDENTITY);
        top.id = SceneNodeId(2);
        top.opacity = 0.5;
        top.kind = SceneNodeKind::Shape {
            geometry: Geometry::Rectangle(
                Rect::from_origin_size(Vec2::ZERO, Vec2::new(2.0, 2.0)).unwrap(),
            ),
            fill: Some(Rgba {
                r: 0.0,
                g: 0.0,
                b: 1.0,
                a: 1.0,
            }),
            stroke: None,
        };
        scene.insert(bottom, 0).unwrap();
        scene.insert(top, 1).unwrap();
        let resources = ResourceStore::new(1024).unwrap();
        let mut rasterizer = BuiltinSceneRasterizer::new(&resources);
        let output = render_scene(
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
        let pixel = output.get_pixel(0, 0).unwrap();
        assert!(pixel.r >= 187 && pixel.r <= 189);
        assert!(pixel.b >= 187 && pixel.b <= 189);
        assert_eq!(pixel.a, 255);
    }

    #[test]
    fn mixed_scene_skips_hidden_nodes_and_preserves_empty_background() {
        let mut scene = Scene::new(2, 2).unwrap();
        let mut hidden = shape_node(Mat3::IDENTITY);
        hidden.visible = false;
        scene.insert(hidden, 0).unwrap();
        let resources = ResourceStore::new(1024).unwrap();
        let mut rasterizer = BuiltinSceneRasterizer::new(&resources);
        let background = Rgba {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.0,
        };
        let output = render_scene(&scene, background, &mut rasterizer).unwrap();
        assert_eq!(output.get_pixel(0, 0).unwrap(), Pixel::TRANSPARENT);
    }
}
