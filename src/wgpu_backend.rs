//! Optional concrete WebGPU compute backend.
//!
//! Enable with the `wgpu-backend` Cargo feature. This executes the WGSL
//! source-over kernel on a real wgpu adapter and reads the result back.
//! It is a GPU compositing primitive, not yet a complete GPU scene rasterizer.
use std::sync::mpsc;

use bytemuck::{cast_slice, Pod, Zeroable};
use wgpu::util::DeviceExt;

use crate::gpu_compute::{GpuDispatchPlan, PremultipliedRgba};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WgpuComputeError {
    AdapterUnavailable,
    DeviceRequestFailed(String),
    InvalidDimensions,
    MismatchedInputLength,
    InvalidPixel,
    InvalidShape,
    UnsupportedEffect,
    UnsupportedBufferSize,
    MappingFailed(String),
    PollFailed,
}

/// Primitive kind supported by the first GPU scene-rasterization path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GpuPrimitiveKind {
    Rectangle,
    Ellipse,
}

/// Axis-aligned primitive in canvas pixel coordinates with straight-alpha sRGB fill.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GpuPrimitive {
    pub bounds: [f32; 4],
    pub color: [f32; 4],
    pub kind: GpuPrimitiveKind,
}

impl GpuPrimitive {
    pub const fn rectangle(bounds: [f32; 4], color: [f32; 4]) -> Self {
        Self {
            bounds,
            color,
            kind: GpuPrimitiveKind::Rectangle,
        }
    }

    pub const fn ellipse(bounds: [f32; 4], color: [f32; 4]) -> Self {
        Self {
            bounds,
            color,
            kind: GpuPrimitiveKind::Ellipse,
        }
    }

    fn validate(&self) -> bool {
        self.bounds.iter().all(|v| v.is_finite())
            && self.bounds[0] < self.bounds[2]
            && self.bounds[1] < self.bounds[3]
            && self
                .color
                .iter()
                .all(|v| v.is_finite() && (0.0..=1.0).contains(v))
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuShape {
    bounds: [f32; 4],
    color: [f32; 4],
    kind: u32,
    padding: [u32; 3],
}

impl From<&GpuPrimitive> for GpuShape {
    fn from(shape: &GpuPrimitive) -> Self {
        Self {
            bounds: shape.bounds,
            color: shape.color,
            kind: match shape.kind {
                GpuPrimitiveKind::Rectangle => 0,
                GpuPrimitiveKind::Ellipse => 1,
            },
            padding: [0; 3],
        }
    }
}

/// A GPU scene vertex with canvas-space position and straight-alpha sRGB colour.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GpuVertex {
    pub position: crate::math::Vec2,
    pub color: crate::colour::Rgba,
}

/// A triangle whose vertex colours are interpolated in screen space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GpuTriangle {
    pub vertices: [GpuVertex; 3],
}

impl GpuTriangle {
    pub const fn new(a: GpuVertex, b: GpuVertex, c: GpuVertex) -> Self {
        Self {
            vertices: [a, b, c],
        }
    }

    fn validate(&self) -> bool {
        self.vertices.iter().all(|vertex| {
            vertex.position.is_finite()
                && vertex.position.x.abs() <= f64::from(f32::MAX)
                && vertex.position.y.abs() <= f64::from(f32::MAX)
                && [
                    vertex.color.r,
                    vertex.color.g,
                    vertex.color.b,
                    vertex.color.a,
                ]
                .iter()
                .all(|v| v.is_finite() && (0.0..=1.0).contains(v))
        })
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuTriangleRaw {
    p0_rg: [f32; 4],
    p0_ba: [f32; 4],
    p1_rg: [f32; 4],
    p1_ba: [f32; 4],
    p2_rg: [f32; 4],
    p2_ba: [f32; 4],
}

impl From<&GpuTriangle> for GpuTriangleRaw {
    fn from(triangle: &GpuTriangle) -> Self {
        let pack = |vertex: GpuVertex| {
            let p = vertex.position;
            let c = vertex.color;
            (
                [p.x as f32, p.y as f32, c.r as f32, c.g as f32],
                [c.b as f32, c.a as f32, 0.0, 0.0],
            )
        };
        let (p0_rg, p0_ba) = pack(triangle.vertices[0]);
        let (p1_rg, p1_ba) = pack(triangle.vertices[1]);
        let (p2_rg, p2_ba) = pack(triangle.vertices[2]);
        Self {
            p0_rg,
            p0_ba,
            p1_rg,
            p1_ba,
            p2_rg,
            p2_ba,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ShapeDimensions {
    width: u32,
    height: u32,
    shape_count: u32,
    padding: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct BlurDimensions {
    width: u32,
    height: u32,
    radius: u32,
    axis: u32,
    sigma: f32,
    padding: [u32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Dimensions {
    width: u32,
    height: u32,
    padding: [u32; 2],
}

impl std::fmt::Display for WgpuComputeError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::AdapterUnavailable => {
                write!(formatter, "no compatible WebGPU adapter was found")
            }
            Self::DeviceRequestFailed(message) => {
                write!(formatter, "GPU device request failed: {message}")
            }
            Self::InvalidDimensions => write!(
                formatter,
                "image dimensions exceed supported dispatch limits"
            ),
            Self::MismatchedInputLength => write!(
                formatter,
                "pixel buffers do not match the requested dimensions"
            ),
            Self::InvalidPixel => write!(
                formatter,
                "input contains an invalid premultiplied RGBA pixel"
            ),
            Self::InvalidShape => write!(formatter, "GPU primitive has invalid bounds or colour"),
            Self::UnsupportedEffect => write!(
                formatter,
                "this document uses an effect not yet supported by the GPU scene path"
            ),
            Self::UnsupportedBufferSize => write!(
                formatter,
                "pixel buffer exceeds the device storage-buffer limit"
            ),
            Self::MappingFailed(message) => {
                write!(formatter, "GPU readback mapping failed: {message}")
            }
            Self::PollFailed => write!(
                formatter,
                "GPU device polling failed before readback completed"
            ),
        }
    }
}

impl std::error::Error for WgpuComputeError {}

/// A reusable device, compute pipeline and queue for RGBA source-over compositing.
pub struct WgpuCompositor {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::ComputePipeline,
    shape_pipeline: wgpu::ComputePipeline,
    triangle_pipeline: wgpu::ComputePipeline,
    blur_pipeline: wgpu::ComputePipeline,
    adapter_name: String,
    max_workgroups_per_axis: u32,
    max_storage_buffer_binding_size: u64,
}

fn append_gpu_stroke(
    triangles: &mut Vec<GpuTriangle>,
    points: &[crate::math::Vec2],
    style: crate::render_advanced::StrokeStyle,
    opacity: f64,
) {
    use crate::{colour::Rgba, math::Vec2, render_advanced::StrokeCap};
    if points.len() < 2 || !style.validate() {
        return;
    }
    let colour = Rgba {
        a: style.color.a * opacity,
        ..style.color
    };
    let half = style.width * 0.5;
    let vertex = |position: Vec2| GpuVertex {
        position,
        color: colour,
    };
    for pair in points.windows(2) {
        let delta = pair[1] - pair[0];
        let length = delta.length();
        if length <= 1e-10 {
            continue;
        }
        let normal = Vec2::new(-delta.y / length * half, delta.x / length * half);
        let a = pair[0] + normal;
        let b = pair[1] + normal;
        let c = pair[1] - normal;
        let d = pair[0] - normal;
        triangles.push(GpuTriangle::new(vertex(a), vertex(b), vertex(c)));
        triangles.push(GpuTriangle::new(vertex(a), vertex(c), vertex(d)));
    }
    if style.cap == StrokeCap::Round {
        for centre in [points[0], *points.last().unwrap()] {
            append_gpu_disc(triangles, centre, half, colour);
        }
    }
    if style.join == crate::render_advanced::StrokeJoin::Round {
        for centre in points.iter().skip(1).take(points.len().saturating_sub(2)) {
            append_gpu_disc(triangles, *centre, half, colour);
        }
    }
}

fn append_gpu_disc(
    triangles: &mut Vec<GpuTriangle>,
    centre: crate::math::Vec2,
    radius: f64,
    colour: crate::colour::Rgba,
) {
    use crate::math::Vec2;
    let vertex = |position| GpuVertex {
        position,
        color: colour,
    };
    let count = 24;
    for i in 0..count {
        let a = std::f64::consts::TAU * i as f64 / count as f64;
        let b = std::f64::consts::TAU * (i + 1) as f64 / count as f64;
        triangles.push(GpuTriangle::new(
            vertex(centre),
            vertex(centre + Vec2::new(radius * a.cos(), radius * a.sin())),
            vertex(centre + Vec2::new(radius * b.cos(), radius * b.sin())),
        ));
    }
}

impl WgpuCompositor {
    /// Request a high-performance adapter, falling back to a software adapter if needed.
    pub async fn new() -> Result<Self, WgpuComputeError> {
        let instance = wgpu::Instance::default();
        let options = wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
        };
        let adapter = match instance.request_adapter(&options).await {
            Some(adapter) => adapter,
            None => {
                let fallback = wgpu::RequestAdapterOptions {
                    force_fallback_adapter: true,
                    ..options
                };
                instance
                    .request_adapter(&fallback)
                    .await
                    .ok_or(WgpuComputeError::AdapterUnavailable)?
            }
        };
        let info = adapter.get_info();
        let adapter_limits = adapter.limits();
        let (device, queue) = adapter
            .request_device(
                &wgpu::DeviceDescriptor {
                    label: Some("Creative Studio compute device"),
                    required_features: wgpu::Features::empty(),
                    required_limits: wgpu::Limits::downlevel_defaults()
                        .using_resolution(adapter_limits),
                },
                None,
            )
            .await
            .map_err(|error| WgpuComputeError::DeviceRequestFailed(error.to_string()))?;

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Creative Studio source-over shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/composite.wgsl").into()),
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("Creative Studio source-over pipeline"),
            layout: None,
            module: &shader,
            entry_point: "main",
        });
        let shape_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Creative Studio primitive raster shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/shape_raster.wgsl").into()),
        });
        let shape_pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("Creative Studio primitive raster pipeline"),
            layout: None,
            module: &shape_shader,
            entry_point: "main",
        });
        let triangle_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Creative Studio triangle raster shader"),
            source: wgpu::ShaderSource::Wgsl(
                include_str!("../shaders/triangle_raster.wgsl").into(),
            ),
        });
        let triangle_pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("Creative Studio triangle raster pipeline"),
            layout: None,
            module: &triangle_shader,
            entry_point: "main",
        });
        let blur_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Creative Studio separable Gaussian blur shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/gaussian_blur.wgsl").into()),
        });
        let blur_pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("Creative Studio separable Gaussian blur pipeline"),
            layout: None,
            module: &blur_shader,
            entry_point: "main",
        });
        let device_limits = device.limits();

        Ok(Self {
            device,
            queue,
            pipeline,
            shape_pipeline,
            triangle_pipeline,
            blur_pipeline,
            adapter_name: format!("{} ({:?})", info.name, info.backend),
            max_workgroups_per_axis: device_limits.max_compute_workgroups_per_dimension,
            max_storage_buffer_binding_size: u64::from(
                device_limits.max_storage_buffer_binding_size,
            ),
        })
    }

    /// Blocking convenience constructor for native applications and tests.
    pub fn new_blocking() -> Result<Self, WgpuComputeError> {
        pollster::block_on(Self::new())
    }

    pub fn adapter_name(&self) -> &str {
        &self.adapter_name
    }

    /// Composite two CPU render targets using the GPU compute kernel.
    ///
    /// RenderTarget pixels are straight-alpha sRGB8. This adapter converts them
    /// to linear-light premultiplied RGBA32F for the shader and converts the
    /// readback to straight-alpha sRGB8. This matches the colour contract of
    /// Rgba::source_over while moving the per-pixel compositing to the GPU.
    pub fn composite_render_targets(
        &self,
        source: &crate::render::RenderTarget,
        destination: &crate::render::RenderTarget,
    ) -> Result<crate::render::RenderTarget, WgpuComputeError> {
        use crate::render::{Pixel, RenderTarget};

        if source.width != destination.width || source.height != destination.height {
            return Err(WgpuComputeError::InvalidDimensions);
        }
        let to_linear = |value: u8| {
            let channel = f32::from(value) / 255.0;
            if channel <= 0.04045 {
                channel / 12.92
            } else {
                ((channel + 0.055) / 1.055).powf(2.4)
            }
        };
        let source_pixels: Vec<PremultipliedRgba> = source
            .pixels()
            .iter()
            .map(|pixel| {
                let alpha = f32::from(pixel.a) / 255.0;
                PremultipliedRgba {
                    r: to_linear(pixel.r) * alpha,
                    g: to_linear(pixel.g) * alpha,
                    b: to_linear(pixel.b) * alpha,
                    a: alpha,
                }
            })
            .collect();
        let destination_pixels: Vec<PremultipliedRgba> = destination
            .pixels()
            .iter()
            .map(|pixel| {
                let alpha = f32::from(pixel.a) / 255.0;
                PremultipliedRgba {
                    r: to_linear(pixel.r) * alpha,
                    g: to_linear(pixel.g) * alpha,
                    b: to_linear(pixel.b) * alpha,
                    a: alpha,
                }
            })
            .collect();
        let output = self.composite(
            source.width,
            source.height,
            &source_pixels,
            &destination_pixels,
        )?;
        let to_srgb8 = |value: f32| {
            let value = value.clamp(0.0, 1.0);
            let encoded = if value <= 0.0031308 {
                value * 12.92
            } else {
                1.055 * value.powf(1.0 / 2.4) - 0.055
            };
            (encoded * 255.0).round() as u8
        };
        let pixels = output
            .iter()
            .map(|pixel| {
                let alpha = pixel.a.clamp(0.0, 1.0);
                let (red, green, blue) = if alpha <= f32::EPSILON {
                    (0, 0, 0)
                } else {
                    (
                        to_srgb8(pixel.r / alpha),
                        to_srgb8(pixel.g / alpha),
                        to_srgb8(pixel.b / alpha),
                    )
                };
                Pixel {
                    r: red,
                    g: green,
                    b: blue,
                    a: (alpha * 255.0).round() as u8,
                }
            })
            .collect();
        RenderTarget::from_pixels(source.width, source.height, pixels)
            .ok_or(WgpuComputeError::InvalidDimensions)
    }

    /// Rasterize axis-aligned rectangles and ellipses entirely on the GPU.
    ///
    /// Shapes are composited in slice order (first is backmost) using
    /// linear-light premultiplied source-over. Coordinates are in canvas pixels;
    /// colours are straight-alpha sRGB. This is a primitive raster path, not
    /// yet the full transformed document renderer.
    pub fn rasterize_primitives(
        &self,
        width: u32,
        height: u32,
        background: crate::colour::Rgba,
        shapes: &[GpuPrimitive],
    ) -> Result<crate::render::RenderTarget, WgpuComputeError> {
        use crate::render::{Pixel, RenderTarget};

        let plan = GpuDispatchPlan::composite(width, height, self.max_workgroups_per_axis)
            .map_err(|_| WgpuComputeError::InvalidDimensions)?;
        if ![background.r, background.g, background.b, background.a]
            .iter()
            .all(|v| v.is_finite() && (0.0..=1.0).contains(v))
            || shapes.iter().any(|shape| !shape.validate())
        {
            return Err(WgpuComputeError::InvalidShape);
        }
        let pixel_bytes = plan
            .rgba32f_buffer_bytes()
            .map_err(|_| WgpuComputeError::UnsupportedBufferSize)?;
        let shape_bytes = (shapes.len().max(1) as u64)
            .checked_mul(std::mem::size_of::<GpuShape>() as u64)
            .ok_or(WgpuComputeError::UnsupportedBufferSize)?;
        if pixel_bytes > self.max_storage_buffer_binding_size
            || shape_bytes > self.max_storage_buffer_binding_size
            || shape_bytes > self.device.limits().max_buffer_size
            || pixel_bytes > self.device.limits().max_buffer_size
            || shapes.len() > u32::MAX as usize
        {
            return Err(WgpuComputeError::UnsupportedBufferSize);
        }

        let gpu_shapes: Vec<GpuShape> = if shapes.is_empty() {
            vec![GpuShape::zeroed()]
        } else {
            shapes.iter().map(GpuShape::from).collect()
        };
        let shape_buffer = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("primitive shape descriptors"),
                contents: cast_slice(&gpu_shapes),
                usage: wgpu::BufferUsages::STORAGE,
            });
        let output_buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("primitive raster output"),
            size: pixel_bytes,
            usage: wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::COPY_SRC
                | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let to_linear = |v: f64| {
            let v = v as f32;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        let alpha = background.a as f32;
        let initial = [
            to_linear(background.r) * alpha,
            to_linear(background.g) * alpha,
            to_linear(background.b) * alpha,
            alpha,
        ];
        let pixel_count = (u64::from(width) * u64::from(height)) as usize;
        let initial_pixels = vec![initial; pixel_count];
        self.queue
            .write_buffer(&output_buffer, 0, cast_slice(&initial_pixels));
        let dimensions = ShapeDimensions {
            width,
            height,
            shape_count: shapes.len() as u32,
            padding: 0,
        };
        let dimensions_buffer = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("primitive raster dimensions"),
                contents: bytemuck::bytes_of(&dimensions),
                usage: wgpu::BufferUsages::UNIFORM,
            });
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("primitive raster bind group"),
            layout: &self.shape_pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: shape_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: output_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: dimensions_buffer.as_entire_binding(),
                },
            ],
        });
        let readback = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("primitive raster readback"),
            size: pixel_bytes,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("primitive raster encoder"),
            });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("primitive raster pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.shape_pipeline);
            pass.set_bind_group(0, &bind_group, &[]);
            pass.dispatch_workgroups(plan.workgroups_x, plan.workgroups_y, 1);
        }
        encoder.copy_buffer_to_buffer(&output_buffer, 0, &readback, 0, pixel_bytes);
        self.queue.submit(Some(encoder.finish()));
        let slice = readback.slice(..);
        let (sender, receiver) = mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = sender.send(result);
        });
        self.device.poll(wgpu::Maintain::Wait);
        receiver
            .recv()
            .map_err(|_| WgpuComputeError::PollFailed)?
            .map_err(|error| WgpuComputeError::MappingFailed(error.to_string()))?;
        let mapped = slice.get_mapped_range();
        let values: &[[f32; 4]] = cast_slice(&mapped);
        let to_srgb8 = |v: f32| {
            let v = v.clamp(0.0, 1.0);
            let encoded = if v <= 0.0031308 {
                v * 12.92
            } else {
                1.055 * v.powf(1.0 / 2.4) - 0.055
            };
            (encoded * 255.0).round() as u8
        };
        let pixels = values
            .iter()
            .map(|value| {
                let a = value[3].clamp(0.0, 1.0);
                let (r, g, b) = if a <= f32::EPSILON {
                    (0, 0, 0)
                } else {
                    (
                        to_srgb8(value[0] / a),
                        to_srgb8(value[1] / a),
                        to_srgb8(value[2] / a),
                    )
                };
                Pixel {
                    r,
                    g,
                    b,
                    a: (a * 255.0).round() as u8,
                }
            })
            .collect();
        drop(mapped);
        readback.unmap();
        RenderTarget::from_pixels(width, height, pixels).ok_or(WgpuComputeError::InvalidDimensions)
    }

    /// Rasterize coloured triangles on the GPU. Vertices are in canvas pixels,
    /// and their straight-alpha sRGB colours are smoothly interpolated.
    /// Triangles are composited in slice order. `antialias_samples` may be 1, 2, 4 or 8.
    pub fn rasterize_triangles(
        &self,
        width: u32,
        height: u32,
        background: crate::colour::Rgba,
        triangles: &[GpuTriangle],
        antialias_samples: u32,
    ) -> Result<crate::render::RenderTarget, WgpuComputeError> {
        use crate::render::{Pixel, RenderTarget};

        let plan = GpuDispatchPlan::composite(width, height, self.max_workgroups_per_axis)
            .map_err(|_| WgpuComputeError::InvalidDimensions)?;
        if ![background.r, background.g, background.b, background.a]
            .iter()
            .all(|v| v.is_finite() && (0.0..=1.0).contains(v))
            || !matches!(antialias_samples, 1 | 2 | 4 | 8)
            || triangles.iter().any(|triangle| !triangle.validate())
            || triangles.len() > u32::MAX as usize
        {
            return Err(WgpuComputeError::InvalidShape);
        }
        let pixel_bytes = plan
            .rgba32f_buffer_bytes()
            .map_err(|_| WgpuComputeError::UnsupportedBufferSize)?;
        let triangle_count = triangles.len().max(1);
        let triangle_bytes = (triangle_count as u64)
            .checked_mul(std::mem::size_of::<GpuTriangle>() as u64)
            .ok_or(WgpuComputeError::UnsupportedBufferSize)?;
        if pixel_bytes > self.max_storage_buffer_binding_size
            || triangle_bytes > self.max_storage_buffer_binding_size
            || pixel_bytes > self.device.limits().max_buffer_size
            || triangle_bytes > self.device.limits().max_buffer_size
        {
            return Err(WgpuComputeError::UnsupportedBufferSize);
        }
        let gpu_triangles: Vec<GpuTriangleRaw> = if triangles.is_empty() {
            vec![GpuTriangleRaw::zeroed()]
        } else {
            triangles.iter().map(GpuTriangleRaw::from).collect()
        };
        let triangle_buffer = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("scene triangle descriptors"),
                contents: cast_slice(&gpu_triangles),
                usage: wgpu::BufferUsages::STORAGE,
            });
        let linear = |v: f64| {
            let v = v as f32;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        let alpha = background.a as f32;
        let initial = [
            linear(background.r) * alpha,
            linear(background.g) * alpha,
            linear(background.b) * alpha,
            alpha,
        ];
        let pixels = vec![initial; (u64::from(width) * u64::from(height)) as usize];
        let output_buffer = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("scene triangle output"),
                contents: cast_slice(&pixels),
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            });
        let dimensions = ShapeDimensions {
            width,
            height,
            shape_count: triangles.len() as u32,
            padding: antialias_samples,
        };
        let dimensions_buffer = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("scene triangle dimensions"),
                contents: bytemuck::bytes_of(&dimensions),
                usage: wgpu::BufferUsages::UNIFORM,
            });
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("scene triangle bind group"),
            layout: &self.triangle_pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: triangle_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: output_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: dimensions_buffer.as_entire_binding(),
                },
            ],
        });
        let readback = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("scene triangle readback"),
            size: pixel_bytes,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("scene triangle encoder"),
            });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("scene triangle pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.triangle_pipeline);
            pass.set_bind_group(0, &bind_group, &[]);
            pass.dispatch_workgroups(plan.workgroups_x, plan.workgroups_y, 1);
        }
        encoder.copy_buffer_to_buffer(&output_buffer, 0, &readback, 0, pixel_bytes);
        self.queue.submit(Some(encoder.finish()));
        let slice = readback.slice(..);
        let (sender, receiver) = mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = sender.send(result);
        });
        self.device.poll(wgpu::Maintain::Wait);
        receiver
            .recv()
            .map_err(|_| WgpuComputeError::PollFailed)?
            .map_err(|error| WgpuComputeError::MappingFailed(error.to_string()))?;
        let mapped = slice.get_mapped_range();
        let values: &[[f32; 4]] = cast_slice(&mapped);
        let encode = |v: f32| {
            let v = v.clamp(0.0, 1.0);
            let encoded = if v <= 0.0031308 {
                v * 12.92
            } else {
                1.055 * v.powf(1.0 / 2.4) - 0.055
            };
            (encoded * 255.0).round() as u8
        };
        let result = values
            .iter()
            .map(|value| {
                let a = value[3].clamp(0.0, 1.0);
                let (r, g, b) = if a <= f32::EPSILON {
                    (0, 0, 0)
                } else {
                    (
                        encode(value[0] / a),
                        encode(value[1] / a),
                        encode(value[2] / a),
                    )
                };
                Pixel {
                    r,
                    g,
                    b,
                    a: (a * 255.0).round() as u8,
                }
            })
            .collect();
        drop(mapped);
        readback.unmap();
        RenderTarget::from_pixels(width, height, result).ok_or(WgpuComputeError::InvalidDimensions)
    }

    /// Apply a separable Gaussian blur to a render target on the GPU.
    ///
    /// Input/output pixels use straight-alpha sRGB8 at the API boundary. The
    /// compute passes operate on linear-light premultiplied RGBA32F, avoiding
    /// colour fringes around transparent edges. Sigma is expressed in pixels
    /// and limited to 8 to keep the bounded kernel predictable.
    pub fn gaussian_blur_render_target(
        &self,
        source: &crate::render::RenderTarget,
        sigma: f32,
    ) -> Result<crate::render::RenderTarget, WgpuComputeError> {
        use crate::render::{Pixel, RenderTarget};

        if !sigma.is_finite() || !(0.0..=8.0).contains(&sigma) {
            return Err(WgpuComputeError::InvalidShape);
        }
        if sigma <= 0.0001 {
            return Ok(source.clone());
        }

        let plan =
            GpuDispatchPlan::composite(source.width, source.height, self.max_workgroups_per_axis)
                .map_err(|_| WgpuComputeError::InvalidDimensions)?;
        let byte_size = plan
            .rgba32f_buffer_bytes()
            .map_err(|_| WgpuComputeError::UnsupportedBufferSize)?;
        if byte_size > self.max_storage_buffer_binding_size
            || byte_size > self.device.limits().max_buffer_size
        {
            return Err(WgpuComputeError::UnsupportedBufferSize);
        }

        let decode = |value: u8| {
            let value = f32::from(value) / 255.0;
            if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        let input: Vec<[f32; 4]> = source
            .pixels()
            .iter()
            .map(|pixel| {
                let alpha = f32::from(pixel.a) / 255.0;
                [
                    decode(pixel.r) * alpha,
                    decode(pixel.g) * alpha,
                    decode(pixel.b) * alpha,
                    alpha,
                ]
            })
            .collect();
        let input_buffer = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Gaussian blur input"),
                contents: cast_slice(&input),
                usage: wgpu::BufferUsages::STORAGE,
            });
        let intermediate_buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Gaussian blur horizontal intermediate"),
            size: byte_size,
            usage: wgpu::BufferUsages::STORAGE,
            mapped_at_creation: false,
        });
        let output_buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Gaussian blur vertical output"),
            size: byte_size,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });

        let dimensions = BlurDimensions {
            width: source.width,
            height: source.height,
            radius: (sigma * 3.0).ceil().clamp(1.0, 24.0) as u32,
            axis: 0,
            sigma,
            padding: [0; 3],
        };
        let vertical_dimensions = BlurDimensions {
            axis: 1,
            ..dimensions
        };
        let layout = self.blur_pipeline.get_bind_group_layout(0);
        let horizontal_dimensions_buffer =
            self.device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("Gaussian blur horizontal dimensions"),
                    contents: bytemuck::bytes_of(&dimensions),
                    usage: wgpu::BufferUsages::UNIFORM,
                });
        let vertical_dimensions_buffer =
            self.device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("Gaussian blur vertical dimensions"),
                    contents: bytemuck::bytes_of(&vertical_dimensions),
                    usage: wgpu::BufferUsages::UNIFORM,
                });
        let horizontal_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Gaussian blur horizontal bind group"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: input_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: intermediate_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: horizontal_dimensions_buffer.as_entire_binding(),
                },
            ],
        });
        let vertical_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Gaussian blur vertical bind group"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: intermediate_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: output_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: vertical_dimensions_buffer.as_entire_binding(),
                },
            ],
        });
        let readback = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Gaussian blur readback"),
            size: byte_size,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        let mut encoder =
            self.device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("Gaussian blur command encoder"),
                });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("Gaussian blur horizontal pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.blur_pipeline);
            pass.set_bind_group(0, &horizontal_group, &[]);
            pass.dispatch_workgroups(plan.workgroups_x, plan.workgroups_y, 1);
        }
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("Gaussian blur vertical pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.blur_pipeline);
            pass.set_bind_group(0, &vertical_group, &[]);
            pass.dispatch_workgroups(plan.workgroups_x, plan.workgroups_y, 1);
        }
        encoder.copy_buffer_to_buffer(&output_buffer, 0, &readback, 0, byte_size);
        self.queue.submit(Some(encoder.finish()));

        let slice = readback.slice(..);
        let (sender, receiver) = mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = sender.send(result);
        });
        self.device.poll(wgpu::Maintain::Wait);
        receiver
            .recv()
            .map_err(|_| WgpuComputeError::PollFailed)?
            .map_err(|error| WgpuComputeError::MappingFailed(error.to_string()))?;

        let mapped = slice.get_mapped_range();
        let values: &[[f32; 4]] = cast_slice(&mapped);
        let encode = |value: f32| {
            let value = value.clamp(0.0, 1.0);
            let encoded = if value <= 0.0031308 {
                value * 12.92
            } else {
                1.055 * value.powf(1.0 / 2.4) - 0.055
            };
            (encoded * 255.0).round() as u8
        };
        let pixels = values
            .iter()
            .map(|value| {
                let alpha = value[3].clamp(0.0, 1.0);
                let (r, g, b) = if alpha <= f32::EPSILON {
                    (0, 0, 0)
                } else {
                    (
                        encode(value[0] / alpha),
                        encode(value[1] / alpha),
                        encode(value[2] / alpha),
                    )
                };
                Pixel {
                    r,
                    g,
                    b,
                    a: (alpha * 255.0).round() as u8,
                }
            })
            .collect();
        drop(mapped);
        readback.unmap();
        RenderTarget::from_pixels(source.width, source.height, pixels)
            .ok_or(WgpuComputeError::InvalidDimensions)
    }

    /// Convert the engine's basic document geometry to GPU triangles and render it.
    /// Rectangles, ellipses and simple polygons support full affine transforms,
    /// object opacity, solid fills, local linear gradients and multisample coverage.
    /// Unsupported effects (strokes, shadows, blur and non-normal blend modes) are
    /// intentionally left to the CPU reference renderer.
    pub fn render_document_basic(
        &self,
        document: &crate::editor::Document,
        options: &crate::render::RenderOptions,
    ) -> Result<crate::render::RenderTarget, WgpuComputeError> {
        use crate::{editor::Geometry, math::Vec2};
        if !document.validate()
            || ![
                options.default_style.fill.r,
                options.default_style.fill.g,
                options.default_style.fill.b,
                options.default_style.fill.a,
            ]
            .iter()
            .all(|v| v.is_finite() && (0.0..=1.0).contains(v))
            || options.object_styles.values().any(|style| {
                ![style.fill.r, style.fill.g, style.fill.b, style.fill.a]
                    .iter()
                    .all(|v| v.is_finite() && (0.0..=1.0).contains(v))
            })
            || options
                .object_gradients
                .values()
                .any(|gradient| !gradient.validate())
            || options
                .object_strokes
                .values()
                .any(|stroke| !stroke.validate())
            || options.bezier_paths.iter().any(|path| !path.validate())
        {
            return Err(WgpuComputeError::InvalidShape);
        }
        if !options.object_shadows.is_empty()
            || options
                .object_blurs
                .values()
                .any(|radius| !radius.is_finite() || !(0.0..=32.0).contains(radius))
            || options
                .object_blend_modes
                .values()
                .any(|mode| *mode != crate::render_advanced::BlendMode::Normal)
        {
            return Err(WgpuComputeError::UnsupportedEffect);
        }
        let mut triangles = Vec::new();
        for object in &document.objects {
            if !object.visible || object.opacity <= 0.0 {
                continue;
            }
            let fill = options
                .object_styles
                .get(&object.id)
                .unwrap_or(&options.default_style)
                .fill;
            let mut local_triangles: Vec<[Vec2; 3]> = Vec::new();
            match &object.geometry {
                Geometry::Rectangle(rect) => {
                    let a = rect.min;
                    let b = Vec2::new(rect.max.x, rect.min.y);
                    let c = rect.max;
                    let d = Vec2::new(rect.min.x, rect.max.y);
                    local_triangles.extend([[a, b, c], [a, c, d]]);
                }
                Geometry::Ellipse(rect) => {
                    let centre = (rect.min + rect.max) * 0.5;
                    let rx = rect.width() * 0.5;
                    let ry = rect.height() * 0.5;
                    if rx <= 0.0 || ry <= 0.0 {
                        continue;
                    }
                    let ring: Vec<Vec2> = (0..96)
                        .map(|i| {
                            let angle = std::f64::consts::TAU * i as f64 / 96.0;
                            centre + Vec2::new(rx * angle.cos(), ry * angle.sin())
                        })
                        .collect();
                    for i in 0..ring.len() {
                        local_triangles.push([centre, ring[i], ring[(i + 1) % ring.len()]]);
                    }
                }
                Geometry::Polygon(points) => {
                    let Some(indices) = crate::advanced_geometry::triangulate_simple(points) else {
                        return Err(WgpuComputeError::InvalidShape);
                    };
                    for [a, b, c] in indices {
                        local_triangles.push([points[a], points[b], points[c]]);
                    }
                }
            }
            for points in local_triangles {
                let vertices = points.map(|point| {
                    let world = object.transform.transform_point(point);
                    let colour = options
                        .object_gradients
                        .get(&object.id)
                        .map(|gradient| gradient.sample(point))
                        .unwrap_or(fill);
                    GpuVertex {
                        position: world,
                        color: crate::colour::Rgba {
                            a: colour.a * object.opacity,
                            ..colour
                        },
                    }
                });
                if vertices.iter().any(|v| !v.position.is_finite()) {
                    return Err(WgpuComputeError::InvalidShape);
                }
                triangles.push(GpuTriangle::new(vertices[0], vertices[1], vertices[2]));
            }
        }
        // Convert vector strokes into triangle strips before GPU submission.
        for object in &document.objects {
            if !object.visible || object.opacity <= 0.0 {
                continue;
            }
            let Some(stroke) = options.object_strokes.get(&object.id).copied() else {
                continue;
            };
            let local_points: Vec<Vec2> = match &object.geometry {
                Geometry::Rectangle(rect) => vec![
                    rect.min,
                    Vec2::new(rect.max.x, rect.min.y),
                    rect.max,
                    Vec2::new(rect.min.x, rect.max.y),
                    rect.min,
                ],
                Geometry::Ellipse(rect) => {
                    let centre = (rect.min + rect.max) * 0.5;
                    (0..97)
                        .map(|i| {
                            let angle = std::f64::consts::TAU * i as f64 / 96.0;
                            centre
                                + Vec2::new(
                                    rect.width() * 0.5 * angle.cos(),
                                    rect.height() * 0.5 * angle.sin(),
                                )
                        })
                        .collect()
                }
                Geometry::Polygon(points) => {
                    let mut ring = points.clone();
                    if let Some(first) = ring.first().copied() {
                        ring.push(first);
                    }
                    ring
                }
            };
            let world_points: Vec<Vec2> = local_points
                .into_iter()
                .map(|point| object.transform.transform_point(point))
                .collect();
            append_gpu_stroke(&mut triangles, &world_points, stroke, object.opacity);
        }
        for path in &options.bezier_paths {
            let points = crate::adaptive_stroke::flatten_path(path, 0.35, 12);
            append_gpu_stroke(&mut triangles, &points, path.stroke, 1.0);
        }
        self.rasterize_triangles(
            document.width,
            document.height,
            options.background,
            &triangles,
            u32::from(options.antialias_samples),
        )
    }

    /// Composite source over destination on the GPU.
    ///
    /// Inputs and output are linear-light premultiplied RGBA32F. The returned
    /// vector is read back from GPU memory; no CPU compositing fallback occurs.
    pub fn composite(
        &self,
        width: u32,
        height: u32,
        source: &[PremultipliedRgba],
        destination: &[PremultipliedRgba],
    ) -> Result<Vec<PremultipliedRgba>, WgpuComputeError> {
        let plan = GpuDispatchPlan::composite(width, height, self.max_workgroups_per_axis)
            .map_err(|_| WgpuComputeError::InvalidDimensions)?;
        let pixel_count = (u64::from(width) * u64::from(height)) as usize;
        if source.len() != pixel_count || destination.len() != pixel_count {
            return Err(WgpuComputeError::MismatchedInputLength);
        }
        if source
            .iter()
            .chain(destination)
            .any(|pixel| !pixel.validate())
        {
            return Err(WgpuComputeError::InvalidPixel);
        }
        let byte_size = plan
            .rgba32f_buffer_bytes()
            .map_err(|_| WgpuComputeError::UnsupportedBufferSize)?;
        if byte_size > self.max_storage_buffer_binding_size
            || byte_size > self.device.limits().max_buffer_size
        {
            return Err(WgpuComputeError::UnsupportedBufferSize);
        }

        let source_values: Vec<[f32; 4]> = source
            .iter()
            .map(|pixel| [pixel.r, pixel.g, pixel.b, pixel.a])
            .collect();
        let destination_values: Vec<[f32; 4]> = destination
            .iter()
            .map(|pixel| [pixel.r, pixel.g, pixel.b, pixel.a])
            .collect();

        let source_buffer = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("source pixels"),
                contents: cast_slice(&source_values),
                usage: wgpu::BufferUsages::STORAGE,
            });
        let destination_buffer =
            self.device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("destination and output pixels"),
                    contents: cast_slice(&destination_values),
                    usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
                });
        let dimensions = Dimensions {
            width,
            height,
            padding: [0; 2],
        };
        let dimensions_buffer = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("image dimensions"),
                contents: bytemuck::bytes_of(&dimensions),
                usage: wgpu::BufferUsages::UNIFORM,
            });
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("source-over bind group"),
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: source_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: destination_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: dimensions_buffer.as_entire_binding(),
                },
            ],
        });

        let readback = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("source-over readback"),
            size: byte_size,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("source-over command encoder"),
            });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("source-over compute pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &bind_group, &[]);
            pass.dispatch_workgroups(plan.workgroups_x, plan.workgroups_y, 1);
        }
        encoder.copy_buffer_to_buffer(&destination_buffer, 0, &readback, 0, byte_size);
        self.queue.submit(Some(encoder.finish()));

        let slice = readback.slice(..);
        let (sender, receiver) = mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = sender.send(result);
        });
        self.device.poll(wgpu::Maintain::Wait);
        receiver
            .recv()
            .map_err(|_| WgpuComputeError::PollFailed)?
            .map_err(|error| WgpuComputeError::MappingFailed(error.to_string()))?;

        let mapped = slice.get_mapped_range();
        let values: &[[f32; 4]] = cast_slice(&mapped);
        let output = values
            .iter()
            .map(|pixel| PremultipliedRgba {
                r: pixel[0],
                g: pixel[1],
                b: pixel[2],
                a: pixel[3],
            })
            .collect();
        drop(mapped);
        readback.unmap();
        Ok(output)
    }
}

impl crate::gpu::GpuRenderBackend for WgpuCompositor {
    fn backend_name(&self) -> &'static str {
        "wgpu-compute"
    }

    fn capabilities(&self) -> crate::gpu::GpuCapabilities {
        let limits = self.device.limits();
        crate::gpu::GpuCapabilities {
            compute_shaders: true,
            storage_buffers: true,
            rgba8_render_target: true,
            max_texture_dimension_2d: limits.max_texture_dimension_2d,
        }
    }

    fn render(
        &mut self,
        document: &crate::editor::Document,
        options: &crate::render::RenderOptions,
    ) -> Result<crate::render::RenderTarget, crate::gpu::GpuBackendError> {
        self.render_document_basic(document, options)
            .map_err(|_| crate::gpu::GpuBackendError::SubmissionFailed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gpu_compute_and_render_target_match_cpu_reference() {
        use crate::colour::Rgba;
        use crate::render::{Pixel, RenderTarget};

        let compositor = match WgpuCompositor::new_blocking() {
            Ok(compositor) => compositor,
            Err(_) => return,
        };

        let source = vec![
            PremultipliedRgba {
                r: 0.5,
                g: 0.0,
                b: 0.0,
                a: 0.5,
            };
            17 * 9
        ];
        let destination = vec![
            PremultipliedRgba {
                r: 0.0,
                g: 0.0,
                b: 0.25,
                a: 0.5,
            };
            17 * 9
        ];
        let output = compositor.composite(17, 9, &source, &destination).unwrap();
        let expected = source[0].source_over(destination[0]).unwrap();
        assert_eq!(output.len(), 17 * 9);
        for pixel in output {
            assert!((pixel.r - expected.r).abs() < 1e-5);
            assert!((pixel.b - expected.b).abs() < 1e-5);
            assert!((pixel.a - expected.a).abs() < 1e-5);
        }

        let source_target = RenderTarget::from_pixels(
            1,
            1,
            vec![Pixel {
                r: 255,
                g: 0,
                b: 0,
                a: 128,
            }],
        )
        .unwrap();
        let destination_target = RenderTarget::from_pixels(
            1,
            1,
            vec![Pixel {
                r: 0,
                g: 0,
                b: 255,
                a: 255,
            }],
        )
        .unwrap();
        let target_output = compositor
            .composite_render_targets(&source_target, &destination_target)
            .unwrap();
        let expected_target = Rgba {
            r: 1.0,
            g: 0.0,
            b: 0.0,
            a: 128.0 / 255.0,
        }
        .source_over(Rgba {
            r: 0.0,
            g: 0.0,
            b: 1.0,
            a: 1.0,
        })
        .unwrap();
        let pixel = target_output.get_pixel(0, 0).unwrap();
        assert!((i16::from(pixel.r) - (expected_target.r * 255.0).round() as i16).abs() <= 1);
        assert!((i16::from(pixel.g) - (expected_target.g * 255.0).round() as i16).abs() <= 1);
        assert!((i16::from(pixel.b) - (expected_target.b * 255.0).round() as i16).abs() <= 1);
        assert!((i16::from(pixel.a) - (expected_target.a * 255.0).round() as i16).abs() <= 1);

        let rasterized = compositor
            .rasterize_primitives(
                8,
                8,
                Rgba {
                    r: 1.0,
                    g: 1.0,
                    b: 1.0,
                    a: 1.0,
                },
                &[
                    GpuPrimitive::rectangle([1.0, 1.0, 7.0, 7.0], [1.0, 0.0, 0.0, 1.0]),
                    GpuPrimitive::ellipse([2.0, 2.0, 6.0, 6.0], [0.0, 0.0, 1.0, 0.75]),
                ],
            )
            .unwrap();
        assert_eq!(
            rasterized.get_pixel(0, 0).unwrap(),
            Pixel {
                r: 255,
                g: 255,
                b: 255,
                a: 255
            }
        );
        let centre = rasterized.get_pixel(4, 4).unwrap();
        assert!(
            centre.b > centre.r,
            "later ellipse should composite over rectangle"
        );
        assert_eq!(centre.a, 255);

        use crate::{
            editor::{Document, Geometry, GraphicObject, ObjectId},
            geometry::Rect,
            math::{Mat3, Vec2},
            render::{GradientStop, LinearGradient, RenderOptions},
        };
        let mut document = Document::new(32, 32).unwrap();
        let mut rotated = GraphicObject::new(
            ObjectId(1),
            "rotated rectangle",
            Geometry::Rectangle(Rect::new(Vec2::new(0.0, 0.0), Vec2::new(10.0, 6.0)).unwrap()),
        )
        .unwrap();
        rotated.transform = Mat3::translation(10.0, 8.0) * Mat3::rotation(0.4);
        document.objects.push(rotated);
        let polygon = GraphicObject::new(
            ObjectId(2),
            "concave polygon",
            Geometry::Polygon(vec![
                Vec2::new(18.0, 8.0),
                Vec2::new(29.0, 8.0),
                Vec2::new(24.0, 13.0),
                Vec2::new(29.0, 20.0),
                Vec2::new(18.0, 20.0),
            ]),
        )
        .unwrap();
        document.objects.push(polygon);
        let mut options = RenderOptions {
            antialias_samples: 4,
            ..RenderOptions::default()
        };
        options.object_gradients.insert(
            ObjectId(1),
            LinearGradient {
                start: Vec2::new(0.0, 0.0),
                end: Vec2::new(10.0, 0.0),
                stops: vec![
                    GradientStop {
                        position: 0.0,
                        color: Rgba {
                            r: 1.0,
                            g: 0.0,
                            b: 0.0,
                            a: 1.0,
                        },
                    },
                    GradientStop {
                        position: 1.0,
                        color: Rgba {
                            r: 0.0,
                            g: 0.0,
                            b: 1.0,
                            a: 1.0,
                        },
                    },
                ],
            },
        );
        let scene = compositor
            .render_document_basic(&document, &options)
            .unwrap();
        assert_eq!(scene.width, 32);
        assert_eq!(scene.height, 32);
        assert!(scene
            .pixels()
            .iter()
            .any(|pixel| pixel.r != 255 || pixel.g != 255 || pixel.b != 255));

        options.object_blurs.insert(ObjectId(1), 2.0);
        assert_eq!(
            compositor.render_document_basic(&document, &options),
            Err(WgpuComputeError::UnsupportedEffect)
        );
    }

    #[test]
    fn gpu_backend_contract_matches_cpu_for_axis_aligned_solid_document() {
        use crate::{
            editor::{Document, Geometry, GraphicObject, ObjectId},
            geometry::Rect,
            math::Vec2,
            render::{render_document, RenderOptions},
        };
        let compositor = match WgpuCompositor::new_blocking() {
            Ok(compositor) => compositor,
            Err(_) => return,
        };
        let mut document = Document::new(20, 20).unwrap();
        document.objects.push(
            GraphicObject::new(
                ObjectId(1),
                "parity rectangle",
                Geometry::Rectangle(Rect::new(Vec2::new(3.0, 4.0), Vec2::new(15.0, 16.0)).unwrap()),
            )
            .unwrap(),
        );
        let options = RenderOptions::default();
        let reference = render_document(&document, &options).unwrap();
        let candidate = compositor
            .render_document_basic(&document, &options)
            .unwrap();
        let report = crate::gpu_conformance::compare_targets(&reference, &candidate, 1).unwrap();
        assert!(report.within_tolerance, "GPU/CPU parity failed: {report:?}");
    }

    #[test]
    fn gpu_primitive_validation_rejects_invalid_bounds_and_colour() {
        assert!(!GpuPrimitive::rectangle([2.0, 0.0, 1.0, 4.0], [1.0, 0.0, 0.0, 1.0]).validate());
        assert!(!GpuPrimitive::ellipse([0.0, 0.0, 2.0, 2.0], [1.0, f32::NAN, 0.0, 1.0]).validate());
        assert!(GpuPrimitive::rectangle([0.0, 0.0, 2.0, 2.0], [0.2, 0.3, 0.4, 1.0]).validate());
    }
    #[test]
    fn gpu_gaussian_blur_preserves_identity_and_softens_edges() {
        use crate::render::{Pixel, RenderTarget};

        let compositor = match WgpuCompositor::new_blocking() {
            Ok(compositor) => compositor,
            Err(_) => return,
        };
        let source = RenderTarget::from_pixels(
            9,
            9,
            (0..81)
                .map(|index| {
                    if index == 40 {
                        Pixel {
                            r: 255,
                            g: 255,
                            b: 255,
                            a: 255,
                        }
                    } else {
                        Pixel {
                            r: 0,
                            g: 0,
                            b: 0,
                            a: 255,
                        }
                    }
                })
                .collect(),
        )
        .unwrap();
        assert_eq!(
            compositor
                .gaussian_blur_render_target(&source, 0.0)
                .unwrap(),
            source
        );
        assert_eq!(
            compositor.gaussian_blur_render_target(&source, f32::NAN),
            Err(WgpuComputeError::InvalidShape)
        );
        let blurred = compositor
            .gaussian_blur_render_target(&source, 1.5)
            .unwrap();
        let centre = blurred.get_pixel(4, 4).unwrap();
        let neighbour = blurred.get_pixel(4, 3).unwrap();
        assert!(
            centre.r > neighbour.r,
            "blur should retain a brighter centre"
        );
        assert!(
            neighbour.r > 0,
            "blur should spread energy to adjacent pixels"
        );
        assert_eq!(blurred.get_pixel(0, 0).unwrap().a, 255);
    }

}
