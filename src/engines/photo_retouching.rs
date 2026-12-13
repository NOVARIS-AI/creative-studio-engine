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
