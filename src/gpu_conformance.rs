//! GPU backend conformance checks against the deterministic CPU reference.
use crate::{
    editor::Document,
    render::{render_document, RenderError, RenderOptions, RenderTarget},
    gpu::GpuRenderBackend,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GpuParityReport {
    pub compared_pixels: usize,
    pub differing_pixels: usize,
    pub max_channel_error: u8,
    pub within_tolerance: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GpuConformanceError {
    Render(RenderError),
    DimensionMismatch,
    BackendFailure,
}

/// Compare two straight-alpha RGBA targets channel-by-channel.
pub fn compare_targets(
    reference: &RenderTarget,
    candidate: &RenderTarget,
    channel_tolerance: u8,
) -> Result<GpuParityReport, GpuConformanceError> {
    if reference.width != candidate.width || reference.height != candidate.height {
        return Err(GpuConformanceError::DimensionMismatch);
    }
    let mut differing_pixels = 0;
    let mut max_channel_error = 0;
    for (a, b) in reference.pixels().iter().zip(candidate.pixels()) {
        let errors = [
            a.r.abs_diff(b.r),
            a.g.abs_diff(b.g),
            a.b.abs_diff(b.b),
            a.a.abs_diff(b.a),
        ];
        let pixel_error = *errors.iter().max().unwrap_or(&0);
        max_channel_error = max_channel_error.max(pixel_error);
        if pixel_error > channel_tolerance {
            differing_pixels += 1;
        }
    }
    let compared_pixels = reference.pixels().len();
    Ok(GpuParityReport {
        compared_pixels,
        differing_pixels,
        max_channel_error,
        within_tolerance: differing_pixels == 0,
    })
}

/// Run a supplied GPU adapter and compare its output with the CPU reference renderer.
/// This function never silently substitutes CPU output for a failed GPU render.
pub fn verify_backend(
    document: &Document,
    options: &RenderOptions,
    backend: &mut dyn GpuRenderBackend,
    channel_tolerance: u8,
) -> Result<GpuParityReport, GpuConformanceError> {
    let reference = render_document(document, options).map_err(GpuConformanceError::Render)?;
    let candidate = backend
        .render(document, options)
        .map_err(|_| GpuConformanceError::BackendFailure)?;
    compare_targets(&reference, &candidate, channel_tolerance)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        colour::Rgba,
        editor::Document,
        gpu::{GpuBackendError, GpuCapabilities},
        render::RenderTarget,
    };

    struct TestBackend {
        target: RenderTarget,
    }

    impl GpuRenderBackend for TestBackend {
        fn backend_name(&self) -> &'static str {
            "test-backend"
        }
        fn capabilities(&self) -> GpuCapabilities {
            GpuCapabilities {
                compute_shaders: true,
                storage_buffers: true,
                rgba8_render_target: true,
                max_texture_dimension_2d: 4096,
            }
        }
        fn render(
            &mut self,
            _document: &Document,
            _options: &RenderOptions,
        ) -> Result<RenderTarget, GpuBackendError> {
            Ok(self.target.clone())
        }
    }

    fn target(r: u8, g: u8, b: u8, a: u8) -> RenderTarget {
        RenderTarget::new(
            2,
            2,
            Rgba {
                r: f64::from(r) / 255.0,
                g: f64::from(g) / 255.0,
                b: f64::from(b) / 255.0,
                a: f64::from(a) / 255.0,
            },
        )
        .unwrap()
    }

    #[test]
    fn identical_targets_pass_parity() {
        let a = target(20, 40, 60, 255);
        let report = compare_targets(&a, &a, 0).unwrap();
        assert_eq!(report.compared_pixels, 4);
        assert_eq!(report.differing_pixels, 0);
        assert!(report.within_tolerance);
    }

    #[test]
    fn tolerance_is_applied_per_pixel_across_all_channels() {
        let reference = target(100, 100, 100, 255);
        let candidate = target(102, 100, 100, 255);
        assert!(
            compare_targets(&reference, &candidate, 2)
                .unwrap()
                .within_tolerance
        );
        let report = compare_targets(&reference, &candidate, 1).unwrap();
        assert_eq!(report.differing_pixels, 4);
        assert_eq!(report.max_channel_error, 2);
    }

    #[test]
    fn dimension_mismatch_is_rejected() {
        let a = target(0, 0, 0, 0);
        let b = RenderTarget::new(
            1,
            1,
            Rgba {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            },
        )
        .unwrap();
        assert_eq!(
            compare_targets(&a, &b, 0),
            Err(GpuConformanceError::DimensionMismatch)
        );
    }

    #[test]
    fn backend_verification_compares_against_cpu_reference() {
        let document = Document::new(2, 2).unwrap();
        let expected =
            crate::render::render_document(&document, &RenderOptions::default()).unwrap();
        let mut backend = TestBackend { target: expected };
        let report =
            verify_backend(&document, &RenderOptions::default(), &mut backend, 0).unwrap();
        assert!(report.within_tolerance);
    }
}
