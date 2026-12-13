//! Backend boundary for accelerated rendering.
//!
//! The core crate intentionally has no mandatory graphics dependency. A WebGPU/wgpu
//! frontend can implement this trait while the deterministic CPU renderer remains the
//! fallback and conformance oracle.
use crate::{
    editor::Document,
    render::{RenderError, RenderOptions, RenderTarget},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GpuCapabilities {
    pub compute_shaders: bool,
    pub storage_buffers: bool,
    pub rgba8_render_target: bool,
    pub max_texture_dimension_2d: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GpuBackendError {
    DeviceUnavailable,
    UnsupportedFeature,
    SubmissionFailed,
}

/// Implement this adapter in a platform shell backed by WebGPU/wgpu.
/// Implementations must preserve document order, alpha semantics and CPU reference output.
pub trait GpuRenderBackend {
    fn backend_name(&self) -> &'static str;
    fn capabilities(&self) -> GpuCapabilities;
    fn render(
        &mut self,
        document: &Document,
        options: &RenderOptions,
    ) -> Result<RenderTarget, GpuBackendError>;
}

/// Portable dispatch helper: use the GPU when a host adapter is supplied, otherwise CPU.
pub fn render_with_fallback(
    document: &Document,
    options: &RenderOptions,
    gpu: Option<&mut dyn GpuRenderBackend>,
) -> Result<RenderTarget, RenderError> {
    if let Some(backend) = gpu {
        let caps = backend.capabilities();
        if caps.compute_shaders
            && caps.storage_buffers
            && caps.rgba8_render_target
            && document.width <= caps.max_texture_dimension_2d
            && document.height <= caps.max_texture_dimension_2d
        {
            if let Ok(image) = backend.render(document, options) {
                return Ok(image);
            }
        }
    }
    crate::render::render_document(document, options)
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        colour::Rgba,
        editor::{Document, EditCommand, EditorState, Geometry, GraphicObject},
        geometry::Rect,
        math::Vec2,
        render_advanced::{BlendMode, ShadowStyle},
    };

    struct EffectsUnsupportedGpu {
        calls: usize,
    }

    impl GpuRenderBackend for EffectsUnsupportedGpu {
        fn backend_name(&self) -> &'static str {
            "test-gpu"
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
            self.calls += 1;
            Err(GpuBackendError::UnsupportedFeature)
        }
    }

    #[test]
    fn unsupported_gpu_document_effects_fall_back_to_cpu_reference() {
        let mut state = EditorState::new(Document::new(16, 12).unwrap());
        let id = state.document.allocate_id();
        let object = GraphicObject::new(
            id,
            "effect test",
            Geometry::Rectangle(
                Rect::from_origin_size(Vec2::new(3.0, 3.0), Vec2::new(4.0, 4.0)).unwrap(),
            ),
        )
        .unwrap();
        state.execute(EditCommand::Add(object)).unwrap();

        let mut options = RenderOptions::default();
        options.object_shadows.insert(
            id,
            ShadowStyle {
                color: Rgba {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                    a: 0.7,
                },
                offset: Vec2::new(4.0, 1.0),
                blur_radius: 0.0,
            },
        );
        options.object_blurs.insert(id, 1.0);
        options.object_blend_modes.insert(id, BlendMode::Multiply);

        let expected = crate::render::render_document(&state.document, &options).unwrap();
        let mut gpu = EffectsUnsupportedGpu { calls: 0 };
        let actual = render_with_fallback(&state.document, &options, Some(&mut gpu)).unwrap();

        assert_eq!(gpu.calls, 1);
        assert_eq!(actual, expected);
        assert!(actual.get_pixel(8, 5).unwrap().r < 255);
    }
}
