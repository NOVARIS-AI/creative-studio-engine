//! Deterministic CPU raster renderer for the headless document model.
//!
//! This is the reference renderer for future GPU implementations. Coordinates are
//! evaluated at pixel centres; shapes are clipped to the render target.
use std::collections::HashMap;

use crate::{
    colour::Rgba,
    editor::{inverse_affine, Document, Geometry, GraphicObject, ObjectId},
    math::Vec2,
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

    pub fn get_pixel(&self, x: u32, y: u32) -> Option<Pixel> {
        if x >= self.width || y >= self.height {
            return None;
        }
        self.pixels
            .get(y as usize * self.width as usize + x as usize)
            .copied()
    }

    fn blend_pixel(&mut self, x: u32, y: u32, source: Rgba) {
        let index = y as usize * self.width as usize + x as usize;
        if let Some(destination) = self.pixels.get_mut(index) {
            let blended = source
                .source_over(destination.to_rgba())
                .unwrap_or(destination.to_rgba());
            *destination = Pixel::from_rgba(blended);
        }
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

#[derive(Debug, Clone, PartialEq)]
pub struct RenderOptions {
    pub background: Rgba,
    pub default_style: RenderStyle,
    pub object_styles: HashMap<ObjectId, RenderStyle>,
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
    if !valid_color(options.background)
        || !valid_color(options.default_style.fill)
        || options
            .object_styles
            .values()
            .any(|style| !valid_color(style.fill))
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
        rasterize_object(&mut target, object, style.fill, object.opacity);
    }
    Ok(target)
}

fn rasterize_object(target: &mut RenderTarget, object: &GraphicObject, fill: Rgba, opacity: f64) {
    let Some(bounds) = object.world_bounds() else {
        return;
    };
    let Some(inverse) = inverse_affine(object.transform) else {
        return;
    };

    let min_x = bounds.min.x.floor().max(0.0).min(f64::from(target.width)) as u32;
    let min_y = bounds.min.y.floor().max(0.0).min(f64::from(target.height)) as u32;
    let max_x = bounds.max.x.ceil().max(0.0).min(f64::from(target.width)) as u32;
    let max_y = bounds.max.y.ceil().max(0.0).min(f64::from(target.height)) as u32;
    if min_x >= max_x || min_y >= max_y {
        return;
    }

    let source = Rgba {
        a: fill.a * opacity,
        ..fill
    };
    for y in min_y..max_y {
        for x in min_x..max_x {
            let world = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
            let local = inverse.transform_point(world);
            if contains_local(&object.geometry, local) {
                target.blend_pixel(x, y, source);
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
    [color.r, color.g, color.b, color.a]
        .iter()
        .all(|channel| channel.is_finite() && (0.0..=1.0).contains(channel))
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
}
