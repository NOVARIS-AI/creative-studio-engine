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
