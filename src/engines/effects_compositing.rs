//! Effects and compositing domain-engine foundation.
//!
//! This engine owns the future executable operations in its domain. The
//! foundation layer is established before any individual tool is assigned.
use super::{EngineDescriptor, EngineMaturity};

pub struct EffectsCompositingEngine;

impl super::DomainEngine for EffectsCompositingEngine {
    fn descriptor(&self) -> &'static EngineDescriptor {
        &DEFINITION
    }
}

pub const DEFINITION: EngineDescriptor = EngineDescriptor {
    id: "effects_compositing",
    name: "Effects and compositing",
    roadmap_category: "effects_compositing",
    operation_capacity: 14,
    maturity: EngineMaturity::FoundationPartial,
    foundation_modules: &[
        "render",
        "render_advanced",
        "gpu_compute",
        "gpu_blend",
        "gpu_shadow",
    ],
};

impl EffectsCompositingEngine {
    pub fn gaussian_blur(
        &self,
        image: &crate::image_pipeline::RgbaImage,
        sigma: f64,
    ) -> Option<crate::image_pipeline::RgbaImage> {
        if !sigma.is_finite() || sigma <= 0.0 || sigma > 8.0 {
            return None;
        }
        let radius = (3.0 * sigma).ceil() as usize;
        let side = radius.checked_mul(2)?.checked_add(1)?;
        let mut one_dimensional = Vec::with_capacity(side);
        for offset in -(radius as isize)..=(radius as isize) {
            one_dimensional.push((-(offset as f64).powi(2) / (2.0 * sigma * sigma)).exp());
        }
        let sum: f64 = one_dimensional.iter().sum();
        if !sum.is_finite() || sum <= 0.0 {
            return None;
        }
        for weight in &mut one_dimensional {
            *weight /= sum;
        }
        let mut kernel = Vec::with_capacity(side * side);
        for y in &one_dimensional {
            for x in &one_dimensional {
                kernel.push((x * y) as f32);
            }
        }
        image.convolve(&kernel, side, side)
    }

    pub fn motion_blur(
        &self,
        image: &crate::image_pipeline::RgbaImage,
        angle_radians: f64,
        length: usize,
    ) -> Option<crate::image_pipeline::RgbaImage> {
        if !angle_radians.is_finite() || length == 0 || length > 32 {
            return None;
        }
        let side = length.checked_mul(2)?.checked_add(1)?;
        let mut kernel = vec![0.0f32; side * side];
        let centre = length as isize;
        let dx = angle_radians.cos();
        let dy = angle_radians.sin();
        for step in -(length as isize)..=(length as isize) {
            let x = (centre as f64 + step as f64 * dx).round() as isize;
            let y = (centre as f64 + step as f64 * dy).round() as isize;
            let x = x.clamp(0, side as isize - 1) as usize;
            let y = y.clamp(0, side as isize - 1) as usize;
            kernel[y * side + x] += 1.0;
        }
        let sum: f32 = kernel.iter().sum();
        if sum <= 0.0 {
            return None;
        }
        for weight in &mut kernel {
            *weight /= sum;
        }
        image.convolve(&kernel, side, side)
    }

    pub fn blend_pixel(
        &self,
        source: crate::colour::Rgba,
        destination: crate::colour::Rgba,
        mode: crate::render_advanced::BlendMode,
    ) -> Option<crate::colour::Rgba> {
        if !crate::render_advanced::valid_color(source)
            || !crate::render_advanced::valid_color(destination)
        {
            return None;
        }
        Some(crate::render_advanced::blend(source, destination, mode))
    }
    pub fn validate_shadow(&self, shadow: crate::render_advanced::ShadowStyle) -> bool {
        shadow.validate()
    }
    pub fn validate_stroke(&self, stroke: crate::render_advanced::StrokeStyle) -> bool {
        stroke.validate()
    }
    pub fn blend_images(
        &self,
        source: &crate::image_pipeline::RgbaImage,
        destination: &crate::image_pipeline::RgbaImage,
        mode: crate::render_advanced::BlendMode,
    ) -> Option<crate::image_pipeline::RgbaImage> {
        if source.width != destination.width || source.height != destination.height {
            return None;
        }
        let (source_pixels, source_remainder) = source.pixels.as_chunks::<4>();
        let (destination_pixels, destination_remainder) = destination.pixels.as_chunks::<4>();
        if !source_remainder.is_empty() || !destination_remainder.is_empty() {
            return None;
        }
        let mut pixels = Vec::with_capacity(source.pixels.len());
        for (foreground, background) in source_pixels.iter().zip(destination_pixels.iter()) {
            let to_rgba = |pixel: &[u8; 4]| crate::colour::Rgba {
                r: pixel[0] as f64 / 255.0,
                g: pixel[1] as f64 / 255.0,
                b: pixel[2] as f64 / 255.0,
                a: pixel[3] as f64 / 255.0,
            };
            let blended = self.blend_pixel(to_rgba(foreground), to_rgba(background), mode)?;
            pixels.extend([
                (blended.r * 255.0).round() as u8,
                (blended.g * 255.0).round() as u8,
                (blended.b * 255.0).round() as u8,
                (blended.a * 255.0).round() as u8,
            ]);
        }
        crate::image_pipeline::RgbaImage::new(source.width, source.height, pixels)
    }
}

#[cfg(test)]
mod engine_tests {
    use super::*;
    use crate::colour::Rgba;
    #[test]
    fn compositor_validates_inputs_before_blending() {
        let fg = Rgba {
            r: 0.8,
            g: 0.2,
            b: 0.1,
            a: 1.0,
        };
        let bg = Rgba {
            r: 0.1,
            g: 0.2,
            b: 0.8,
            a: 1.0,
        };
        assert!(EffectsCompositingEngine
            .blend_pixel(fg, bg, crate::render_advanced::BlendMode::Screen)
            .is_some());
        let invalid = Rgba { r: f64::NAN, ..fg };
        assert!(EffectsCompositingEngine
            .blend_pixel(invalid, bg, crate::render_advanced::BlendMode::Normal)
            .is_none());
        let source = crate::image_pipeline::RgbaImage::new(1, 1, vec![255, 0, 0, 255]).unwrap();
        let destination =
            crate::image_pipeline::RgbaImage::new(1, 1, vec![0, 0, 255, 255]).unwrap();
        assert_eq!(
            EffectsCompositingEngine
                .blend_images(
                    &source,
                    &destination,
                    crate::render_advanced::BlendMode::Multiply
                )
                .unwrap()
                .pixels,
            vec![0, 0, 0, 255]
        );
    }
}
