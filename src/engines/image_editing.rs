//! Image editing domain-engine foundation.
//!
//! This engine owns the future executable operations in its domain. The
//! foundation layer is established before any individual tool is assigned.
use super::{EngineDescriptor, EngineMaturity};

pub struct ImageEditingEngine;

impl super::DomainEngine for ImageEditingEngine {
    fn descriptor(&self) -> &'static EngineDescriptor {
        &DEFINITION
    }
}

pub const DEFINITION: EngineDescriptor = EngineDescriptor {
    id: "image_editing",
    name: "Image editing",
    roadmap_category: "image_editing",
    operation_capacity: 18,
    maturity: EngineMaturity::FoundationPartial,
    foundation_modules: &["image_pipeline", "image_math", "image_2d"],
};

impl ImageEditingEngine {
    pub fn create_alpha_mask(
        &self,
        image: &crate::image_pipeline::RgbaImage,
    ) -> Option<crate::image_pipeline::RgbaImage> {
        image.create_alpha_mask()
    }
    pub fn sharpen(
        &self,
        image: &crate::image_pipeline::RgbaImage,
        amount: f32,
    ) -> Option<crate::image_pipeline::RgbaImage> {
        image.sharpen(amount)
    }
    pub fn denoise(
        &self,
        image: &crate::image_pipeline::RgbaImage,
        radius: usize,
    ) -> Option<crate::image_pipeline::RgbaImage> {
        image.denoise_median(radius)
    }
    pub fn adjust_levels(
        &self,
        image: &crate::image_pipeline::RgbaImage,
        black: f64,
        white: f64,
        gamma: f64,
    ) -> Option<crate::image_pipeline::RgbaImage> {
        image.adjust_levels(black, white, gamma)
    }
    pub fn adjust_curves(
        &self,
        image: &crate::image_pipeline::RgbaImage,
        points: &[(u8, u8)],
    ) -> Option<crate::image_pipeline::RgbaImage> {
        image.adjust_curve(points)
    }

    pub fn rotate(
        &self,
        image: &crate::image_pipeline::RgbaImage,
        clockwise_quarter_turns: u8,
    ) -> Option<crate::image_pipeline::RgbaImage> {
        image.rotate_quarter_turns(clockwise_quarter_turns)
    }
    pub fn flip(
        &self,
        image: &crate::image_pipeline::RgbaImage,
        horizontal: bool,
    ) -> Option<crate::image_pipeline::RgbaImage> {
        image.flip(horizontal)
    }
    pub fn crop(
        &self,
        image: &crate::image_pipeline::RgbaImage,
        rect: crate::image_pipeline::ImageRect,
    ) -> Option<crate::image_pipeline::RgbaImage> {
        image.crop(rect)
    }
    pub fn resize(
        &self,
        image: &crate::image_pipeline::RgbaImage,
        width: usize,
        height: usize,
    ) -> Option<crate::image_pipeline::RgbaImage> {
        image.resize_bilinear(width, height)
    }
    pub fn resample_nearest(
        &self,
        image: &crate::image_pipeline::RgbaImage,
        width: usize,
        height: usize,
    ) -> Option<crate::image_pipeline::RgbaImage> {
        image.resample_nearest(width, height)
    }
    pub fn convolve(
        &self,
        image: &crate::image_pipeline::RgbaImage,
        kernel: &[f32],
        width: usize,
        height: usize,
    ) -> Option<crate::image_pipeline::RgbaImage> {
        image.convolve(kernel, width, height)
    }
    pub fn edge_magnitude(&self, image: &crate::image_pipeline::RgbaImage) -> Option<Vec<f32>> {
        image.sobel_magnitude()
    }
    pub fn morphology(
        &self,
        plane: &crate::image_math::Plane,
        radius_x: usize,
        radius_y: usize,
        dilate: bool,
    ) -> Option<crate::image_math::Plane> {
        if dilate {
            crate::image_2d::dilate(plane, radius_x, radius_y)
        } else {
            crate::image_2d::erode(plane, radius_x, radius_y)
        }
    }
    pub fn fft2d(
        &self,
        real: &mut [f64],
        imag: &mut [f64],
        width: usize,
        height: usize,
        inverse: bool,
    ) -> Option<()> {
        crate::image_2d::fft2d(real, imag, width, height, inverse)
    }
}

#[cfg(test)]
mod engine_tests {
    use super::*;
    use crate::image_pipeline::{ImageRect, RgbaImage};
    #[test]
    fn image_engine_runs_bounded_raster_operations() {
        let image = RgbaImage::new(
            2,
            2,
            vec![
                255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
            ],
        )
        .unwrap();
        assert_eq!(
            ImageEditingEngine
                .crop(
                    &image,
                    ImageRect {
                        x: 0,
                        y: 0,
                        width: 1,
                        height: 2
                    }
                )
                .unwrap()
                .width,
            1
        );
        assert_eq!(ImageEditingEngine.resize(&image, 4, 4).unwrap().height, 4);
        assert_eq!(ImageEditingEngine.edge_magnitude(&image).unwrap().len(), 4);
    }
}
