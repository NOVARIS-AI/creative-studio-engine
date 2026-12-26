//! Photo retouching domain-engine foundation.
//!
//! This engine owns the future executable operations in its domain. The
//! foundation layer is established before any individual tool is assigned.
use super::{EngineDescriptor, EngineMaturity};

pub struct PhotoRetouchingEngine;

impl super::DomainEngine for PhotoRetouchingEngine {
    fn descriptor(&self) -> &'static EngineDescriptor {
        &DEFINITION
    }
}

pub const DEFINITION: EngineDescriptor = EngineDescriptor {
    id: "photo_retouching",
    name: "Photo retouching",
    roadmap_category: "photo_retouching",
    operation_capacity: 10,
    maturity: EngineMaturity::FoundationPartial,
    foundation_modules: &["image_pipeline", "image_2d", "colour_science"],
};

impl PhotoRetouchingEngine {
    /// A deterministic 3x3 box blur. This is a local pixel operation, not an AI retouch.
    pub fn box_blur(
        &self,
        image: &crate::image_pipeline::RgbaImage,
    ) -> Option<crate::image_pipeline::RgbaImage> {
        image.convolve(&[1.0 / 9.0; 9], 3, 3)
    }
    /// A conservative unsharp kernel with explicit finite-kernel validation in the image pipeline.
    pub fn sharpen(
        &self,
        image: &crate::image_pipeline::RgbaImage,
    ) -> Option<crate::image_pipeline::RgbaImage> {
        image.convolve(&[0.0, -1.0, 0.0, -1.0, 5.0, -1.0, 0.0, -1.0, 0.0], 3, 3)
    }
    pub fn reduce_noise(
        &self,
        image: &crate::image_pipeline::RgbaImage,
        radius: usize,
    ) -> Option<crate::image_pipeline::RgbaImage> {
        image.denoise_median(radius)
    }

    pub fn adjust_white_balance(
        &self,
        image: &crate::image_pipeline::RgbaImage,
        temperature: f64,
        tint: f64,
    ) -> Option<crate::image_pipeline::RgbaImage> {
        if !temperature.is_finite()
            || !tint.is_finite()
            || !(-1.0..=1.0).contains(&temperature)
            || !(-1.0..=1.0).contains(&tint)
        {
            return None;
        }
        let mut output = image.clone();
        let gains = [
            1.0 + 0.2 * temperature + 0.1 * tint,
            1.0 - 0.1 * tint,
            1.0 - 0.2 * temperature + 0.1 * tint,
        ];
        for pixel in output.pixels.as_chunks_mut::<4>().0 {
            for channel in 0..3 {
                pixel[channel] = (pixel[channel] as f64 * gains[channel])
                    .round()
                    .clamp(0.0, 255.0) as u8;
            }
        }
        Some(output)
    }

    fn exposure_brush(
        &self,
        image: &crate::image_pipeline::RgbaImage,
        centre: crate::math::Vec2,
        radius: f64,
        strength: f64,
        brighten: bool,
    ) -> Option<crate::image_pipeline::RgbaImage> {
        if !centre.is_finite()
            || !radius.is_finite()
            || radius <= 0.0
            || !strength.is_finite()
            || !(0.0..=1.0).contains(&strength)
        {
            return None;
        }
        let mut output = image.clone();
        for y in 0..image.height {
            for x in 0..image.width {
                let distance =
                    crate::math::Vec2::new(x as f64 + 0.5, y as f64 + 0.5).distance(centre);
                if distance >= radius {
                    continue;
                }
                let falloff = (1.0 - distance / radius).powi(2) * strength;
                let factor = if brighten {
                    1.0 + falloff
                } else {
                    1.0 - falloff
                };
                let offset = (y * image.width + x) * 4;
                for channel in 0..3 {
                    output.pixels[offset + channel] =
                        (image.pixels[offset + channel] as f64 * factor)
                            .round()
                            .clamp(0.0, 255.0) as u8;
                }
            }
        }
        Some(output)
    }

    pub fn dodge(
        &self,
        image: &crate::image_pipeline::RgbaImage,
        centre: crate::math::Vec2,
        radius: f64,
        strength: f64,
    ) -> Option<crate::image_pipeline::RgbaImage> {
        self.exposure_brush(image, centre, radius, strength, true)
    }

    pub fn burn(
        &self,
        image: &crate::image_pipeline::RgbaImage,
        centre: crate::math::Vec2,
        radius: f64,
        strength: f64,
    ) -> Option<crate::image_pipeline::RgbaImage> {
        self.exposure_brush(image, centre, radius, strength, false)
    }

    pub fn edge_map(&self, image: &crate::image_pipeline::RgbaImage) -> Option<Vec<f32>> {
        image.sobel_magnitude()
    }
}

#[cfg(test)]
mod engine_tests {
    use super::*;
    use crate::image_pipeline::RgbaImage;
    #[test]
    fn retouch_engine_provides_deterministic_local_filters() {
        let image = RgbaImage::new(
            2,
            2,
            vec![
                20, 20, 20, 255, 40, 40, 40, 255, 60, 60, 60, 255, 80, 80, 80, 255,
            ],
        )
        .unwrap();
        assert_eq!(
            PhotoRetouchingEngine.box_blur(&image).unwrap().pixels.len(),
            16
        );
        assert_eq!(
            PhotoRetouchingEngine.sharpen(&image).unwrap().pixels.len(),
            16
        );
        assert_eq!(PhotoRetouchingEngine.edge_map(&image).unwrap().len(), 4);
    }
}
