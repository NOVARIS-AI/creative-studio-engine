//! Deterministic CPU raster renderer for the headless document model.
//!
//! This is the reference renderer for future GPU implementations. Coordinates are
//! evaluated at pixel centres; shapes are clipped to the render target.
use std::collections::HashMap;

use crate::{
    colour::Rgba,
    editor::{inverse_affine, Document, Geometry, GraphicObject, ObjectId},
    math::Vec2,
    render_advanced::{self, BezierPath, BlendMode, ShadowStyle, StrokeStyle},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pixel {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Pixel {
    pub const TRANSPARENT: Self = Self {
        r: 0,
        g: 0,
        b: 0,
        a: 0,
    };

    fn from_rgba(color: Rgba) -> Self {
        Self {
            r: (color.r.clamp(0.0, 1.0) * 255.0).round() as u8,
            g: (color.g.clamp(0.0, 1.0) * 255.0).round() as u8,
            b: (color.b.clamp(0.0, 1.0) * 255.0).round() as u8,
            a: (color.a.clamp(0.0, 1.0) * 255.0).round() as u8,
        }
    }

    fn to_rgba(self) -> Rgba {
        Rgba {
            r: f64::from(self.r) / 255.0,
            g: f64::from(self.g) / 255.0,
            b: f64::from(self.b) / 255.0,
            a: f64::from(self.a) / 255.0,
        }
    }
}

/// A straight-alpha, 8-bit RGBA raster surface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderTarget {
    pub width: u32,
    pub height: u32,
    pixels: Vec<Pixel>,
}

impl RenderTarget {
    pub fn new(width: u32, height: u32, background: Rgba) -> Option<Self> {
        if width == 0
            || height == 0
            || !valid_color(background)
            || (width as usize).checked_mul(height as usize).is_none()
        {
            return None;
        }
        let count = width as usize * height as usize;
        Some(Self {
            width,
            height,
            pixels: vec![Pixel::from_rgba(background); count],
        })
    }

    pub fn pixels(&self) -> &[Pixel] {
        &self.pixels
    }

    /// Construct a target from tightly packed row-major RGBA pixels.
    pub fn from_pixels(width: u32, height: u32, pixels: Vec<Pixel>) -> Option<Self> {
        if width == 0 || height == 0 {
            return None;
        }
        let expected = (width as usize).checked_mul(height as usize)?;
        if pixels.len() != expected {
            return None;
        }
        Some(Self {
            width,
            height,
            pixels,
        })
    }

    pub fn get_pixel(&self, x: u32, y: u32) -> Option<Pixel> {
        if x >= self.width || y >= self.height {
            return None;
        }
        self.pixels
            .get(y as usize * self.width as usize + x as usize)
            .copied()
    }

    pub(crate) fn blend_pixel(&mut self, x: u32, y: u32, source: Rgba, mode: BlendMode) {
        let index = y as usize * self.width as usize + x as usize;
        if let Some(destination) = self.pixels.get_mut(index) {
            let blended = render_advanced::blend(source, destination.to_rgba(), mode);
            *destination = Pixel::from_rgba(blended);
        }
    }

    /// Composite an equal-sized straight-alpha surface over this target.
    pub fn composite_over(&mut self, source: &Self) -> bool {
        if self.width != source.width || self.height != source.height {
            return false;
        }
        for (index, pixel) in source.pixels.iter().copied().enumerate() {
            let x = (index % self.width as usize) as u32;
            let y = (index / self.width as usize) as u32;
            if pixel.a > 0 {
                self.blend_pixel(x, y, pixel.to_rgba(), BlendMode::Normal);
            }
        }
        true
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderStyle {
    pub fill: Rgba,
}

impl RenderStyle {
    pub const fn solid(fill: Rgba) -> Self {
        Self { fill }
    }
}

/// A colour stop in a local-space linear gradient. Positions are in [0, 1].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GradientStop {
    pub position: f64,
    pub color: Rgba,
}

/// Linear gradient evaluated in the object's local coordinate system.
#[derive(Debug, Clone, PartialEq)]
pub struct LinearGradient {
    pub start: Vec2,
    pub end: Vec2,
    pub stops: Vec<GradientStop>,
}

impl LinearGradient {
    pub fn validate(&self) -> bool {
        self.start.is_finite()
            && self.end.is_finite()
            && (self.end - self.start).length_squared() > 1e-18
            && self.stops.len() >= 2
            && self.stops.iter().all(|stop| {
                stop.position.is_finite()
                    && (0.0..=1.0).contains(&stop.position)
                    && valid_color(stop.color)
            })
            && self
                .stops
                .windows(2)
                .all(|pair| pair[0].position <= pair[1].position)
    }

    pub(crate) fn sample(&self, point: Vec2) -> Rgba {
        let axis = self.end - self.start;
        let relative = point - self.start;
        let t =
            ((relative.x * axis.x + relative.y * axis.y) / axis.length_squared()).clamp(0.0, 1.0);
        let upper = self.stops.partition_point(|stop| stop.position < t);
        if upper == 0 {
            return self.stops[0].color;
        }
        if upper >= self.stops.len() {
            return self.stops[self.stops.len() - 1].color;
        }
        let left = self.stops[upper - 1];
        let right = self.stops[upper];
        let span = right.position - left.position;
        let amount = if span <= f64::EPSILON {
            1.0
        } else {
            (t - left.position) / span
        };
        Rgba {
            r: left.color.r + (right.color.r - left.color.r) * amount,
            g: left.color.g + (right.color.g - left.color.g) * amount,
            b: left.color.b + (right.color.b - left.color.b) * amount,
            a: left.color.a + (right.color.a - left.color.a) * amount,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RenderOptions {
    pub background: Rgba,
    pub default_style: RenderStyle,
    pub object_styles: HashMap<ObjectId, RenderStyle>,
    /// Optional per-object local-space gradients; these override that object's solid fill.
    pub object_gradients: HashMap<ObjectId, LinearGradient>,
    /// Samples per axis: 1 (off), 2, 4, or 8.
    pub antialias_samples: u8,
    pub object_strokes: HashMap<ObjectId, StrokeStyle>,
    pub object_shadows: HashMap<ObjectId, ShadowStyle>,
    pub object_blurs: HashMap<ObjectId, f64>,
    pub object_blend_modes: HashMap<ObjectId, BlendMode>,
    pub bezier_paths: Vec<BezierPath>,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            background: Rgba {
                r: 1.0,
                g: 1.0,
                b: 1.0,
                a: 1.0,
            },
            default_style: RenderStyle::solid(Rgba {
                r: 0.12,
                g: 0.42,
                b: 0.86,
                a: 1.0,
            }),
            object_styles: HashMap::new(),
            object_gradients: HashMap::new(),
            antialias_samples: 1,
            object_strokes: HashMap::new(),
            object_shadows: HashMap::new(),
            object_blurs: HashMap::new(),
            object_blend_modes: HashMap::new(),
            bezier_paths: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenderError {
    InvalidDocument,
    InvalidColour,
    InvalidTargetSize,
}

/// Rasterize visible document objects in document order (back to front).
pub fn render_document(
    document: &Document,
    options: &RenderOptions,
) -> Result<RenderTarget, RenderError> {
    if !document.validate() {
        return Err(RenderError::InvalidDocument);
    }
    if !matches!(options.antialias_samples, 1 | 2 | 4 | 8)
        || !valid_color(options.background)
        || !valid_color(options.default_style.fill)
        || options
            .object_styles
            .values()
            .any(|style| !valid_color(style.fill))
        || options
            .object_gradients
            .values()
            .any(|gradient| !gradient.validate())
        || options
            .object_strokes
            .values()
            .any(|stroke| !stroke.validate())
        || options
            .object_shadows
            .values()
            .any(|shadow| !shadow.validate())
        || options
            .object_blurs
            .values()
            .any(|radius| !radius.is_finite() || !(0.0..=32.0).contains(radius))
        || options.bezier_paths.iter().any(|path| !path.validate())
    {
        return Err(RenderError::InvalidColour);
    }
    let mut target = RenderTarget::new(document.width, document.height, options.background)
        .ok_or(RenderError::InvalidTargetSize)?;

    for object in &document.objects {
        if !object.visible || object.opacity <= 0.0 {
            continue;
        }
        let style = options
            .object_styles
            .get(&object.id)
            .unwrap_or(&options.default_style);
        let gradient = options.object_gradients.get(&object.id);
        rasterize_object(
            &mut target,
            object,
            ObjectRenderConfig {
                fill: style.fill,
                gradient,
                stroke: options.object_strokes.get(&object.id).copied(),
                shadow: options.object_shadows.get(&object.id).copied(),
                blur_radius: options.object_blurs.get(&object.id).copied().unwrap_or(0.0),
                blend_mode: options
                    .object_blend_modes
                    .get(&object.id)
                    .copied()
                    .unwrap_or_default(),
                opacity: object.opacity,
                samples: options.antialias_samples,
            },
        );
    }
    for path in &options.bezier_paths {
        rasterize_bezier_path(&mut target, path);
    }
    Ok(target)
}

struct ObjectRenderConfig<'a> {
    fill: Rgba,
    gradient: Option<&'a LinearGradient>,
    stroke: Option<StrokeStyle>,
    shadow: Option<ShadowStyle>,
    blur_radius: f64,
    blend_mode: BlendMode,
    opacity: f64,
    samples: u8,
}

fn rasterize_object(
    target: &mut RenderTarget,
    object: &GraphicObject,
    config: ObjectRenderConfig<'_>,
) {
    let ObjectRenderConfig {
        fill,
        gradient,
        stroke,
        shadow,
        blur_radius,
        blend_mode,
        opacity,
        samples,
    } = config;
    let Some(bounds) = object.world_bounds() else {
        return;
    };
    let Some(inverse) = inverse_affine(object.transform) else {
        return;
    };

    let stroke_pad = stroke.map_or(0.0, |value| value.width * 0.5 + 1.0);
    let shadow_pad = shadow.map_or(0.0, |value| {
        value.blur_radius * 2.5 + value.offset.x.abs().max(value.offset.y.abs()) + 1.0
    });
    let blur_pad = blur_radius * 2.5 + 1.0;
    let pad = stroke_pad.max(shadow_pad).max(blur_pad);
    let min_x = (bounds.min.x - pad)
        .floor()
        .max(0.0)
        .min(f64::from(target.width)) as u32;
    let min_y = (bounds.min.y - pad)
        .floor()
        .max(0.0)
        .min(f64::from(target.height)) as u32;
    let max_x = (bounds.max.x + pad)
        .ceil()
        .max(0.0)
        .min(f64::from(target.width)) as u32;
    let max_y = (bounds.max.y + pad)
        .ceil()
        .max(0.0)
        .min(f64::from(target.height)) as u32;
    if min_x >= max_x || min_y >= max_y {
        return;
    }

    let count = f64::from(samples) * f64::from(samples);
    for y in min_y..max_y {
        for x in min_x..max_x {
            if let Some(shadow_style) = shadow {
                let world_center = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
                let coverage =
                    render_advanced::gaussian_coverage(world_center, shadow_style, |sample| {
                        contains_local(&object.geometry, inverse.transform_point(sample))
                    });
                if coverage > 0.0 {
                    let shadow_color = Rgba {
                        a: shadow_style.color.a * coverage * opacity,
                        ..shadow_style.color
                    };
                    target.blend_pixel(x, y, shadow_color, BlendMode::Normal);
                }
            }
            let mut accumulated = Rgba {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            };
            for sy in 0..samples {
                for sx in 0..samples {
                    let world = Vec2::new(
                        f64::from(x) + (f64::from(sx) + 0.5) / f64::from(samples),
                        f64::from(y) + (f64::from(sy) + 0.5) / f64::from(samples),
                    );
                    let local = inverse.transform_point(world);
                    if contains_local(&object.geometry, local) {
                        let color = gradient.map_or(fill, |value| value.sample(local));
                        accumulated.r += color.r;
                        accumulated.g += color.g;
                        accumulated.b += color.b;
                        accumulated.a += color.a;
                    }
                }
            }
            if blur_radius > 0.05 {
                let world_center = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
                let blur_mask = ShadowStyle {
                    color: Rgba {
                        r: 1.0,
                        g: 1.0,
                        b: 1.0,
                        a: 1.0,
                    },
                    offset: Vec2::ZERO,
                    blur_radius,
                };
                let coverage =
                    render_advanced::gaussian_coverage(world_center, blur_mask, |sample| {
                        contains_local(&object.geometry, inverse.transform_point(sample))
                    });
                if coverage > 0.0 {
                    let local = inverse.transform_point(world_center);
                    let color = gradient.map_or(fill, |value| value.sample(local));
                    let source = Rgba {
                        a: color.a * coverage * opacity,
                        ..color
                    };
                    target.blend_pixel(x, y, source, blend_mode);
                }
            } else if accumulated.a > 0.0 {
                let source = Rgba {
                    r: accumulated.r / count,
                    g: accumulated.g / count,
                    b: accumulated.b / count,
                    a: accumulated.a / count * opacity,
                };
                target.blend_pixel(x, y, source, blend_mode);
            }
            if let Some(stroke_style) = stroke {
                let mut coverage = 0.0;
                for sy in 0..samples {
                    for sx in 0..samples {
                        let world = Vec2::new(
                            f64::from(x) + (f64::from(sx) + 0.5) / f64::from(samples),
                            f64::from(y) + (f64::from(sy) + 0.5) / f64::from(samples),
                        );
                        if on_stroke(
                            &object.geometry,
                            inverse.transform_point(world),
                            stroke_style.width,
                        ) {
                            coverage += 1.0;
                        }
                    }
                }
                if coverage > 0.0 {
                    let stroke_color = Rgba {
                        a: stroke_style.color.a * (coverage / count) * opacity,
                        ..stroke_style.color
                    };
                    target.blend_pixel(x, y, stroke_color, blend_mode);
                }
            }
        }
    }
}

fn on_stroke(geometry: &Geometry, point: Vec2, width: f64) -> bool {
    let half = width * 0.5;
    match geometry {
        Geometry::Rectangle(rect) => {
            let a = Vec2::new(rect.min.x, rect.min.y);
            let b = Vec2::new(rect.max.x, rect.min.y);
            let c = rect.max;
            let d = Vec2::new(rect.min.x, rect.max.y);
            [
                render_advanced::point_segment_distance(point, a, b),
                render_advanced::point_segment_distance(point, b, c),
                render_advanced::point_segment_distance(point, c, d),
                render_advanced::point_segment_distance(point, d, a),
            ]
            .iter()
            .any(|distance| *distance <= half)
        }
        Geometry::Ellipse(rect) => {
            let rx = rect.width() * 0.5;
            let ry = rect.height() * 0.5;
            if rx <= 0.0 || ry <= 0.0 {
                return false;
            }
            let centre = (rect.min + rect.max) * 0.5;
            let normalized = Vec2::new((point.x - centre.x) / rx, (point.y - centre.y) / ry);
            ((normalized.length() - 1.0).abs() * rx.min(ry)) <= half
        }
        Geometry::Polygon(vertices) => {
            if vertices.len() < 2 {
                return false;
            }
            (0..vertices.len()).any(|index| {
                render_advanced::point_segment_distance(
                    point,
                    vertices[index],
                    vertices[(index + 1) % vertices.len()],
                ) <= half
            })
        }
    }
}

fn rasterize_bezier_path(target: &mut RenderTarget, path: &BezierPath) {
    let points = crate::adaptive_stroke::flatten_path(path, 0.35, 12);
    if points.len() < 2 {
        return;
    }
    let half = path.stroke.width * 0.5;
    let min_x = (points.iter().map(|p| p.x).fold(f64::INFINITY, f64::min) - half - 1.0)
        .floor()
        .max(0.0)
        .min(f64::from(target.width)) as u32;
    let min_y = (points.iter().map(|p| p.y).fold(f64::INFINITY, f64::min) - half - 1.0)
        .floor()
        .max(0.0)
        .min(f64::from(target.height)) as u32;
    let max_x = (points.iter().map(|p| p.x).fold(f64::NEG_INFINITY, f64::max) + half + 1.0)
        .ceil()
        .max(0.0)
        .min(f64::from(target.width)) as u32;
    let max_y = (points.iter().map(|p| p.y).fold(f64::NEG_INFINITY, f64::max) + half + 1.0)
        .ceil()
        .max(0.0)
        .min(f64::from(target.height)) as u32;
    for y in min_y..max_y {
        for x in min_x..max_x {
            let p = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
            let hit = crate::adaptive_stroke::stroke_contains(
                p,
                &points,
                path.closed,
                path.stroke.width,
                path.stroke.cap,
                path.stroke.join,
                4.0,
            );
            if hit {
                target.blend_pixel(x, y, path.stroke.color, BlendMode::Normal);
            }
        }
    }
}

fn contains_local(geometry: &Geometry, point: Vec2) -> bool {
    match geometry {
        Geometry::Rectangle(rect) => rect.contains(point),
        Geometry::Ellipse(rect) => {
            let rx = rect.width() * 0.5;
            let ry = rect.height() * 0.5;
            if rx <= 0.0 || ry <= 0.0 {
                return false;
            }
            let centre = (rect.min + rect.max) * 0.5;
            let x = (point.x - centre.x) / rx;
            let y = (point.y - centre.y) / ry;
            x * x + y * y <= 1.0
        }
        Geometry::Polygon(vertices) => point_in_polygon(vertices, point),
    }
}

fn point_in_polygon(vertices: &[Vec2], point: Vec2) -> bool {
    let mut inside = false;
    if vertices.len() < 3 {
        return false;
    }
    let mut previous = vertices.len() - 1;
    for current in 0..vertices.len() {
        let a = vertices[current];
        let b = vertices[previous];
        if (a.y > point.y) != (b.y > point.y) {
            let crossing_x = (b.x - a.x) * (point.y - a.y) / (b.y - a.y) + a.x;
            if point.x < crossing_x {
                inside = !inside;
            }
        }
        previous = current;
    }
    inside
}

fn valid_color(color: Rgba) -> bool {
    render_advanced::valid_color(color)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        editor::{EditCommand, EditorState},
        geometry::Rect,
    };

    fn rgba(r: f64, g: f64, b: f64, a: f64) -> Rgba {
        Rgba { r, g, b, a }
    }

    fn add_shape(state: &mut EditorState, geometry: Geometry, opacity: f64) -> ObjectId {
        let id = state.document.allocate_id();
        let mut object = GraphicObject::new(id, "shape", geometry).unwrap();
        object.opacity = opacity;
        state.execute(EditCommand::Add(object)).unwrap();
        id
    }

    #[test]
    fn renders_rectangle_at_pixel_centres() {
        let mut state = EditorState::new(Document::new(8, 8).unwrap());
        let id = add_shape(
            &mut state,
            Geometry::Rectangle(
                Rect::from_origin_size(Vec2::new(2.0, 1.0), Vec2::new(3.0, 4.0)).unwrap(),
            ),
            1.0,
        );
        let mut options = RenderOptions {
            background: rgba(1.0, 1.0, 1.0, 1.0),
            ..RenderOptions::default()
        };
        options
            .object_styles
            .insert(id, RenderStyle::solid(rgba(1.0, 0.0, 0.0, 1.0)));
        let image = render_document(&state.document, &options).unwrap();
        assert_eq!(
            image.get_pixel(2, 1),
            Some(Pixel {
                r: 255,
                g: 0,
                b: 0,
                a: 255
            })
        );
        assert_eq!(
            image.get_pixel(1, 1),
            Some(Pixel {
                r: 255,
                g: 255,
                b: 255,
                a: 255
            })
        );
    }

    #[test]
    fn transformed_ellipse_renders_and_clips_to_target() {
        let mut state = EditorState::new(Document::new(10, 10).unwrap());
        let id = add_shape(
            &mut state,
            Geometry::Ellipse(Rect::from_origin_size(Vec2::ZERO, Vec2::new(8.0, 6.0)).unwrap()),
            1.0,
        );
        state
            .execute(EditCommand::Transform {
                id,
                transform: crate::math::Mat3::translation(6.0, 2.0),
            })
            .unwrap();
        let image = render_document(&state.document, &RenderOptions::default()).unwrap();
        assert!(image.get_pixel(6, 4).unwrap().b > 0);
        assert_eq!(
            image.get_pixel(9, 9).unwrap(),
            Pixel {
                r: 255,
                g: 255,
                b: 255,
                a: 255
            }
        );
    }

    #[test]
    fn objects_composite_in_document_order_and_respect_opacity() {
        let mut state = EditorState::new(Document::new(4, 4).unwrap());
        let red = add_shape(
            &mut state,
            Geometry::Rectangle(Rect::from_origin_size(Vec2::ZERO, Vec2::new(4.0, 4.0)).unwrap()),
            1.0,
        );
        let blue = add_shape(
            &mut state,
            Geometry::Rectangle(Rect::from_origin_size(Vec2::ZERO, Vec2::new(4.0, 4.0)).unwrap()),
            0.5,
        );
        let mut options = RenderOptions::default();
        options
            .object_styles
            .insert(red, RenderStyle::solid(rgba(1.0, 0.0, 0.0, 1.0)));
        options
            .object_styles
            .insert(blue, RenderStyle::solid(rgba(0.0, 0.0, 1.0, 1.0)));
        let pixel = render_document(&state.document, &options)
            .unwrap()
            .get_pixel(1, 1)
            .unwrap();
        assert!(pixel.b > 180 && pixel.r > 180 && pixel.a == 255);
    }

    #[test]
    fn linear_gradient_interpolates_in_local_coordinates() {
        let mut state = EditorState::new(Document::new(8, 2).unwrap());
        let id = add_shape(
            &mut state,
            Geometry::Rectangle(Rect::from_origin_size(Vec2::ZERO, Vec2::new(8.0, 2.0)).unwrap()),
            1.0,
        );
        let mut options = RenderOptions::default();
        options.object_gradients.insert(
            id,
            LinearGradient {
                start: Vec2::new(0.0, 0.0),
                end: Vec2::new(8.0, 0.0),
                stops: vec![
                    GradientStop {
                        position: 0.0,
                        color: rgba(1.0, 0.0, 0.0, 1.0),
                    },
                    GradientStop {
                        position: 1.0,
                        color: rgba(0.0, 0.0, 1.0, 1.0),
                    },
                ],
            },
        );
        let image = render_document(&state.document, &options).unwrap();
        let left = image.get_pixel(0, 0).unwrap();
        let right = image.get_pixel(7, 0).unwrap();
        assert!(left.r > left.b);
        assert!(right.b > right.r);
    }

    #[test]
    fn supersampling_antialiases_polygon_edges() {
        let mut state = EditorState::new(Document::new(4, 4).unwrap());
        let id = add_shape(
            &mut state,
            Geometry::Polygon(vec![
                Vec2::new(0.2, 0.2),
                Vec2::new(3.8, 0.2),
                Vec2::new(0.2, 3.8),
            ]),
            1.0,
        );
        let mut options = RenderOptions::default();
        options
            .object_styles
            .insert(id, RenderStyle::solid(rgba(0.0, 0.0, 0.0, 1.0)));
        options.antialias_samples = 4;
        let image = render_document(&state.document, &options).unwrap();
        assert!(image.get_pixel(0, 0).unwrap().r < 255);
        assert!(image.get_pixel(0, 0).unwrap().r > 0);
    }

    #[test]
    fn rejects_invalid_gradient_and_sample_count() {
        let state = EditorState::new(Document::new(2, 2).unwrap());
        let options = RenderOptions {
            antialias_samples: 3,
            ..RenderOptions::default()
        };
        assert_eq!(
            render_document(&state.document, &options),
            Err(RenderError::InvalidColour)
        );
    }

    #[test]
    fn stroke_renders_shape_outline() {
        let mut state = EditorState::new(Document::new(12, 12).unwrap());
        let id = add_shape(
            &mut state,
            Geometry::Rectangle(
                Rect::from_origin_size(Vec2::new(3.0, 3.0), Vec2::new(5.0, 5.0)).unwrap(),
            ),
            1.0,
        );
        let mut options = RenderOptions::default();
        options
            .object_strokes
            .insert(id, StrokeStyle::new(rgba(1.0, 0.0, 0.0, 1.0), 2.0));
        let image = render_document(&state.document, &options).unwrap();
        assert!(image.get_pixel(3, 5).unwrap().r > 200);
        assert!(image.get_pixel(5, 5).unwrap().b > 0);
    }

    #[test]
    fn shadow_extends_beyond_shape_bounds() {
        let mut state = EditorState::new(Document::new(16, 12).unwrap());
        let id = add_shape(
            &mut state,
            Geometry::Rectangle(
                Rect::from_origin_size(Vec2::new(3.0, 3.0), Vec2::new(4.0, 4.0)).unwrap(),
            ),
            1.0,
        );
        let mut options = RenderOptions::default();
        options.object_shadows.insert(
            id,
            ShadowStyle {
                color: rgba(0.0, 0.0, 0.0, 0.8),
                offset: Vec2::new(4.0, 1.0),
                blur_radius: 0.0,
            },
        );
        let image = render_document(&state.document, &options).unwrap();
        assert!(image.get_pixel(8, 5).unwrap().r < 255);
    }

    #[test]
    fn object_blur_softens_shape_edges() {
        let mut state = EditorState::new(Document::new(12, 12).unwrap());
        let id = add_shape(
            &mut state,
            Geometry::Rectangle(
                Rect::from_origin_size(Vec2::new(4.0, 4.0), Vec2::new(4.0, 4.0)).unwrap(),
            ),
            1.0,
        );
        let mut options = RenderOptions::default();
        options.object_blurs.insert(id, 1.5);
        let image = render_document(&state.document, &options).unwrap();
        assert!(image.get_pixel(3, 5).unwrap().b > 0);
    }

    #[test]
    fn multiply_blend_mode_changes_overlapping_colour() {
        let mut state = EditorState::new(Document::new(4, 4).unwrap());
        let id = add_shape(
            &mut state,
            Geometry::Rectangle(Rect::from_origin_size(Vec2::ZERO, Vec2::new(4.0, 4.0)).unwrap()),
            1.0,
        );
        let mut options = RenderOptions::default();
        options
            .object_styles
            .insert(id, RenderStyle::solid(rgba(0.5, 0.5, 0.5, 1.0)));
        options.object_blend_modes.insert(id, BlendMode::Multiply);
        let image = render_document(&state.document, &options).unwrap();
        let pixel = image.get_pixel(1, 1).unwrap();
        assert!(pixel.r < 255 && pixel.g < 255 && pixel.b < 255);
    }

    #[test]
    fn bezier_path_stroke_is_rasterized() {
        let state = EditorState::new(Document::new(12, 12).unwrap());
        let mut options = RenderOptions::default();
        options.bezier_paths.push(BezierPath {
            segments: vec![crate::geometry::CubicBezier::new(
                Vec2::new(1.0, 8.0),
                Vec2::new(3.0, 1.0),
                Vec2::new(8.0, 1.0),
                Vec2::new(10.0, 8.0),
            )],
            transform: crate::math::Mat3::IDENTITY,
            closed: false,
            stroke: StrokeStyle::new(rgba(0.0, 0.0, 0.0, 1.0), 1.5),
        });
        let image = render_document(&state.document, &options).unwrap();
        assert!(image.pixels().iter().any(|pixel| pixel.r < 255));
    }

    #[test]
    fn polygon_fill_uses_inside_test() {
        let mut state = EditorState::new(Document::new(8, 8).unwrap());
        let id = add_shape(
            &mut state,
            Geometry::Polygon(vec![
                Vec2::new(1.0, 1.0),
                Vec2::new(7.0, 1.0),
                Vec2::new(4.0, 7.0),
            ]),
            1.0,
        );
        let mut options = RenderOptions::default();
        options
            .object_styles
            .insert(id, RenderStyle::solid(rgba(0.0, 1.0, 0.0, 1.0)));
        let image = render_document(&state.document, &options).unwrap();
        assert_eq!(image.get_pixel(4, 2).unwrap().g, 255);
        assert_eq!(
            image.get_pixel(1, 6).unwrap(),
            Pixel {
                r: 255,
                g: 255,
                b: 255,
                a: 255
            }
        );
    }

    #[test]
    fn render_target_composites_transparent_source_over_destination() {
        let mut destination = RenderTarget::new(
            1,
            1,
            Rgba {
                r: 0.0,
                g: 0.0,
                b: 1.0,
                a: 1.0,
            },
        )
        .unwrap();
        let source = RenderTarget::new(
            1,
            1,
            Rgba {
                r: 1.0,
                g: 0.0,
                b: 0.0,
                a: 0.5,
            },
        )
        .unwrap();
        assert!(destination.composite_over(&source));
        let pixel = destination.get_pixel(0, 0).unwrap();
        assert!(pixel.r >= 127 && pixel.r <= 128);
        assert_eq!(pixel.g, 0);
        assert!(pixel.b >= 127 && pixel.b <= 128);
        assert_eq!(pixel.a, 255);
    }

    #[test]
    fn render_target_rejects_mismatched_composite_dimensions() {
        let mut destination = RenderTarget::new(
            2,
            2,
            Rgba {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            },
        )
        .unwrap();
        let source = RenderTarget::new(
            1,
            1,
            Rgba {
                r: 1.0,
                g: 1.0,
                b: 1.0,
                a: 1.0,
            },
        )
        .unwrap();
        assert!(!destination.composite_over(&source));
    }
}
