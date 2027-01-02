//! Optional SVG rasterization adapter backed by resvg.
//!
//! The canonical document model remains owned by this crate. This module accepts
//! bounded SVG bytes and returns a normal RGBA image without fetching external
//! resources or changing document state. SVG text/font loading is intentionally
//! left to a future host-provided font resolver; convert text to paths for now.
use crate::image_pipeline::RgbaImage;

/// Maximum accepted SVG source size (16 MiB).
pub const MAX_SVG_BYTES: usize = 16 * 1024 * 1024;
/// Maximum output edge length.
pub const MAX_SVG_EDGE: u32 = 8_192;
/// Maximum output pixel count (16 megapixels).
pub const MAX_SVG_PIXELS: u64 = 16 * 1024 * 1024;

/// Errors returned by the optional SVG rasterizer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SvgRasterError {
    EmptyInput,
    InputTooLarge,
    InvalidDimensions,
    InvalidSvg,
    AllocationFailed,
}

/// Rasterize an SVG into straight-alpha RGBA pixels.
///
/// SVG dimensions are scaled to the requested output size. The parser uses
/// `Tree::from_data_nested`, so external file references are ignored; no network
/// or filesystem resource loading is performed by this adapter. Raster output is
/// bounded to 16 megapixels and the source is bounded to 16 MiB.
pub fn rasterize_svg(source: &[u8], width: u32, height: u32) -> Result<RgbaImage, SvgRasterError> {
    if source.is_empty() {
        return Err(SvgRasterError::EmptyInput);
    }
    if source.len() > MAX_SVG_BYTES {
        return Err(SvgRasterError::InputTooLarge);
    }
    let pixels = u64::from(width)
        .checked_mul(u64::from(height))
        .ok_or(SvgRasterError::InvalidDimensions)?;
    if width == 0
        || height == 0
        || width > MAX_SVG_EDGE
        || height > MAX_SVG_EDGE
        || pixels > MAX_SVG_PIXELS
    {
        return Err(SvgRasterError::InvalidDimensions);
    }

    let options = resvg::usvg::Options::default();
    let resolvers = resvg::usvg::Resolvers::default();
    let tree = resvg::usvg::Tree::from_data_nested(source, &options, &resolvers)
        .map_err(|_| SvgRasterError::InvalidSvg)?;
    let size = tree.size();
    let source_width = size.width();
    let source_height = size.height();
    if !source_width.is_finite()
        || !source_height.is_finite()
        || source_width <= 0.0
        || source_height <= 0.0
    {
        return Err(SvgRasterError::InvalidSvg);
    }

    let scale_x = width as f32 / source_width;
    let scale_y = height as f32 / source_height;
    if !scale_x.is_finite() || !scale_y.is_finite() {
        return Err(SvgRasterError::InvalidDimensions);
    }

    let mut pixmap =
        resvg::tiny_skia::Pixmap::new(width, height).ok_or(SvgRasterError::AllocationFailed)?;
    let transform = resvg::tiny_skia::Transform::from_scale(scale_x, scale_y);
    resvg::render(&tree, transform, &mut pixmap.as_mut());

    // tiny-skia stores premultiplied sRGB. The engine's RgbaImage contract is
    // straight-alpha RGBA, so convert explicitly at this boundary.
    let mut rgba = Vec::with_capacity((pixels as usize).saturating_mul(4));
    for pixel in pixmap.data().as_chunks::<4>().0 {
        let alpha = u16::from(pixel[3]);
        if alpha == 0 {
            rgba.extend_from_slice(&[0, 0, 0, 0]);
        } else {
            let unpremultiply = |channel: u8| -> u8 {
                ((u16::from(channel) * 255 + alpha / 2) / alpha).min(255) as u8
            };
            rgba.extend_from_slice(&[
                unpremultiply(pixel[0]),
                unpremultiply(pixel[1]),
                unpremultiply(pixel[2]),
                pixel[3],
            ]);
        }
    }

    RgbaImage::new(width as usize, height as usize, rgba).ok_or(SvgRasterError::AllocationFailed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rasterizes_basic_svg_into_straight_alpha_rgba() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8">
            <rect width="8" height="8" fill="#ff0000"/>
        </svg>"##;
        let image = rasterize_svg(svg, 8, 8).unwrap();
        assert_eq!(image.pixel(4, 4), Some([255, 0, 0, 255]));
    }

    #[test]
    fn rejects_empty_invalid_and_unbounded_inputs() {
        assert_eq!(rasterize_svg(&[], 8, 8), Err(SvgRasterError::EmptyInput));
        assert_eq!(
            rasterize_svg(b"<not-svg", 8, 8),
            Err(SvgRasterError::InvalidSvg)
        );
        assert_eq!(
            rasterize_svg(b"<svg/>", 0, 8),
            Err(SvgRasterError::InvalidDimensions)
        );
        assert_eq!(
            rasterize_svg(b"<svg/>", MAX_SVG_EDGE + 1, 8),
            Err(SvgRasterError::InvalidDimensions)
        );
        assert_eq!(
            rasterize_svg(&vec![b'x'; MAX_SVG_BYTES + 1], 8, 8),
            Err(SvgRasterError::InputTooLarge)
        );
    }
}
