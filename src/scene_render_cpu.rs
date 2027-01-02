//! In-tree CPU host services for raster image decoding and glyph rasterization.
//! Enable with `cpu-scene-render`. Font bytes are registered explicitly by the host.
use crate::{
    colour::Rgba,
    render::RenderTarget,
    resource_store::{Resource, ResourceKind},
    scene::{SceneNode, SceneNodeKind},
    scene_render::SceneHostServices,
};
use std::collections::BTreeMap;

pub const MAX_DECODED_IMAGE_PIXELS: u64 = 16 * 1024 * 1024;
pub const MAX_ENCODED_IMAGE_BYTES: usize = 32 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CpuHostError {
    WrongResourceKind,
    UnsupportedImage,
    ImageTooLarge,
    MissingFont,
    InvalidFont,
    InvalidTransform,
    InvalidSurface,
}

pub struct CpuSceneHostServices {
    fonts: BTreeMap<String, fontdue::Font>,
    default_font: Option<String>,
}
impl CpuSceneHostServices {
    pub fn new() -> Self {
        Self {
            fonts: BTreeMap::new(),
            default_font: None,
        }
    }
    pub fn register_font(
        &mut self,
        family: impl Into<String>,
        bytes: &[u8],
        make_default: bool,
    ) -> Result<(), CpuHostError> {
        let family = family.into();
        if family.trim().is_empty() {
            return Err(CpuHostError::InvalidFont);
        }
        let font = fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default())
            .map_err(|_| CpuHostError::InvalidFont)?;
        if make_default || self.default_font.is_none() {
            self.default_font = Some(family.clone())
        }
        self.fonts.insert(family, font);
        Ok(())
    }
    fn font_for(&self, family: Option<&str>) -> Result<&fontdue::Font, CpuHostError> {
        family
            .and_then(|n| self.fonts.get(n))
            .or_else(|| self.default_font.as_ref().and_then(|n| self.fonts.get(n)))
            .ok_or(CpuHostError::MissingFont)
    }
}
impl Default for CpuSceneHostServices {
    fn default() -> Self {
        Self::new()
    }
}

impl SceneHostServices for CpuSceneHostServices {
    type Error = CpuHostError;
    fn rasterize_image(
        &mut self,
        resource: &Resource,
        node: &SceneNode,
        width: u32,
        height: u32,
    ) -> Result<RenderTarget, Self::Error> {
        if resource.kind != ResourceKind::RasterImage {
            return Err(CpuHostError::WrongResourceKind);
        }
        if resource.bytes.len() > MAX_ENCODED_IMAGE_BYTES {
            return Err(CpuHostError::ImageTooLarge);
        }
        let image = image::load_from_memory(&resource.bytes)
            .map_err(|_| CpuHostError::UnsupportedImage)?
            .to_rgba8();
        let (iw, ih) = image.dimensions();
        if iw == 0 || ih == 0 || u64::from(iw) * u64::from(ih) > MAX_DECODED_IMAGE_PIXELS {
            return Err(CpuHostError::ImageTooLarge);
        }
        let inverse =
            crate::editor::inverse_affine(node.transform).ok_or(CpuHostError::InvalidTransform)?;
        let mut out = RenderTarget::new(
            width,
            height,
            Rgba {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            },
        )
        .ok_or(CpuHostError::InvalidSurface)?;
        for y in 0..height {
            for x in 0..width {
                let p = inverse.transform_point(crate::math::Vec2::new(
                    f64::from(x) + 0.5,
                    f64::from(y) + 0.5,
                ));
                let sx = p.x.floor() as i64;
                let sy = p.y.floor() as i64;
                if sx >= 0 && sy >= 0 && (sx as u32) < iw && (sy as u32) < ih {
                    let c = image.get_pixel(sx as u32, sy as u32).0;
                    if c[3] > 0 {
                        out.blend_pixel(
                            x,
                            y,
                            Rgba {
                                r: f64::from(c[0]) / 255.0,
                                g: f64::from(c[1]) / 255.0,
                                b: f64::from(c[2]) / 255.0,
                                a: f64::from(c[3]) / 255.0,
                            },
                            crate::render_advanced::BlendMode::Normal,
                        )
                    }
                }
            }
        }
        Ok(out)
    }
    fn rasterize_text(
        &mut self,
        node: &SceneNode,
        width: u32,
        height: u32,
    ) -> Result<RenderTarget, Self::Error> {
        let SceneNodeKind::Text {
            content,
            font_family,
            font_size,
            line_height,
            align,
            color,
        } = &node.kind
        else {
            return Err(CpuHostError::InvalidSurface);
        };
        let font = self.font_for(font_family.as_deref())?;
        let mut out = RenderTarget::new(
            width,
            height,
            Rgba {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            },
        )
        .ok_or(CpuHostError::InvalidSurface)?;
        if *font_size <= 0.0 || content.is_empty() {
            return Ok(out);
        }
        let transform = node.transform;
        let size = font_size.min(512.0) as f32;
        let max_width = f64::from(width);
        let mut pen_x = 0.0f64;
        let mut baseline = *font_size;
        let mut line_width = 0.0f64;
        for ch in content.chars() {
            if ch == '\n' {
                pen_x = 0.0;
                baseline += *line_height;
                line_width = 0.0;
                continue;
            }
            let (metrics, bitmap) = font.rasterize(ch, size);
            if pen_x + f64::from(metrics.advance_width) > max_width && pen_x > 0.0 {
                pen_x = 0.0;
                baseline += *line_height;
                line_width = 0.0
            }
            let align_offset = match align {
                crate::text_layout::TextAlign::Center => {
                    (max_width - line_width - f64::from(metrics.advance_width)).max(0.0) / 2.0
                }
                crate::text_layout::TextAlign::Right => {
                    (max_width - line_width - f64::from(metrics.advance_width)).max(0.0)
                }
                _ => 0.0,
            };
            for gy in 0..metrics.height {
                for gx in 0..metrics.width {
                    let coverage = bitmap[gy * metrics.width + gx];
                    if coverage == 0 {
                        continue;
                    }
                    let local = crate::math::Vec2::new(
                        pen_x + align_offset + f64::from(metrics.xmin) + gx as f64 + 0.5,
                        baseline - f64::from(metrics.ymin) - metrics.height as f64
                            + gy as f64
                            + 0.5,
                    );
                    let doc = transform.transform_point(local);
                    let dx = doc.x.floor() as i64;
                    let dy = doc.y.floor() as i64;
                    if dx >= 0 && dy >= 0 && (dx as u32) < width && (dy as u32) < height {
                        out.blend_pixel(
                            dx as u32,
                            dy as u32,
                            Rgba {
                                r: color.r,
                                g: color.g,
                                b: color.b,
                                a: color.a * f64::from(coverage) / 255.0,
                            },
                            crate::render_advanced::BlendMode::Normal,
                        )
                    }
                }
            }
            pen_x += f64::from(metrics.advance_width);
            line_width = pen_x;
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_oversized_encoded_image_before_decode() {
        let mut host = CpuSceneHostServices::new();
        let node = SceneNode {
            id: crate::scene::SceneNodeId(1),
            name: "img".into(),
            transform: crate::math::Mat3::IDENTITY,
            visible: true,
            locked: false,
            opacity: 1.0,
            kind: SceneNodeKind::Image {
                resource_id: crate::resource_store::ResourceId(1),
            },
        };
        let resource = Resource {
            id: crate::resource_store::ResourceId(1),
            kind: ResourceKind::RasterImage,
            mime_type: "image/png".into(),
            bytes: vec![0; MAX_ENCODED_IMAGE_BYTES + 1],
            revision: 1,
        };
        assert_eq!(
            host.rasterize_image(&resource, &node, 1, 1),
            Err(CpuHostError::ImageTooLarge)
        );
    }
}
