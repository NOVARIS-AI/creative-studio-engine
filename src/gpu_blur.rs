//! Separable Gaussian blur for straight-alpha render targets using WebGPU.
use bytemuck::{cast_slice, Pod, Zeroable};
use std::sync::mpsc;
use wgpu::util::DeviceExt;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct BlurParams {
    width: u32,
    height: u32,
    radius: u32,
    axis: u32,
    sigma: f32,
    padding0: u32,
    padding1: u32,
    padding2: u32,
}

/// Reusable GPU Gaussian blur pipeline. Pixels cross the GPU boundary as
/// premultiplied linear-light RGBA to avoid transparent-edge colour fringes.
pub struct GpuBlurCompositor {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::ComputePipeline,
    max_workgroups: u32,
    max_storage_bytes: u64,
}

impl GpuBlurCompositor {
    pub async fn new() -> Result<Self, String> {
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
                    .ok_or("no WebGPU adapter available")?
            }
        };
        let limits = adapter.limits();
        let (device, queue) = adapter
            .request_device(
                &wgpu::DeviceDescriptor {
                    label: Some("Creative Studio blur device"),
                    required_features: wgpu::Features::empty(),
                    required_limits: wgpu::Limits::downlevel_defaults().using_resolution(limits),
                },
                None,
            )
            .await
            .map_err(|error| error.to_string())?;
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Creative Studio separable Gaussian blur"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/gaussian_blur.wgsl").into()),
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("Gaussian blur compute pipeline"),
            layout: None,
            module: &shader,
            entry_point: "main",
        });
        let device_limits = device.limits();
        Ok(Self {
            device,
            queue,
            pipeline,
            max_workgroups: device_limits.max_compute_workgroups_per_dimension,
            max_storage_bytes: u64::from(device_limits.max_storage_buffer_binding_size),
        })
    }

    pub fn new_blocking() -> Result<Self, String> {
        pollster::block_on(Self::new())
    }

    /// Apply a separable Gaussian blur with sigma measured in document pixels.
    /// Sigma is bounded to 32 pixels (a three-sigma kernel radius of 96).
    pub fn blur_render_target(
        &self,
        source: &crate::render::RenderTarget,
        sigma: f64,
    ) -> Result<crate::render::RenderTarget, String> {
        use crate::render::{Pixel, RenderTarget};

        if source.width == 0 || source.height == 0 {
            return Err("render-target dimensions must be non-zero".into());
        }
        if !sigma.is_finite() || !(0.0..=32.0).contains(&sigma) {
            return Err("blur sigma must be finite and between 0 and 32".into());
        }
        if sigma <= 0.05 {
            return Ok(source.clone());
        }

        let groups_x = source.width.div_ceil(8);
        let groups_y = source.height.div_ceil(8);
        if groups_x > self.max_workgroups || groups_y > self.max_workgroups {
            return Err("GPU dispatch limit exceeded".into());
        }
        let pixel_count = u64::from(source.width)
            .checked_mul(u64::from(source.height))
            .ok_or("GPU pixel count overflow")?;
        let bytes = pixel_count
            .checked_mul(16)
            .ok_or("GPU buffer size overflow")?;
        if bytes > self.max_storage_bytes || bytes > self.device.limits().max_buffer_size {
            return Err("render target exceeds GPU storage-buffer limits".into());
        }

        let to_linear = |value: u8| {
            let channel = f32::from(value) / 255.0;
            if channel <= 0.04045 {
                channel / 12.92
            } else {
                ((channel + 0.055) / 1.055).powf(2.4)
            }
        };
        let values: Vec<[f32; 4]> = source
            .pixels()
            .iter()
            .map(|pixel| {
                let alpha = f32::from(pixel.a) / 255.0;
                [
                    to_linear(pixel.r) * alpha,
                    to_linear(pixel.g) * alpha,
                    to_linear(pixel.b) * alpha,
                    alpha,
                ]
            })
            .collect();

        let input = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Gaussian blur input"),
                contents: cast_slice(&values),
                usage: wgpu::BufferUsages::STORAGE,
            });
        let intermediate = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Gaussian blur intermediate"),
            size: bytes,
            usage: wgpu::BufferUsages::STORAGE,
            mapped_at_creation: false,
        });
        let output = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Gaussian blur output"),
            size: bytes,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let readback = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Gaussian blur readback"),
            size: bytes,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        let make_params = |axis| BlurParams {
            width: source.width,
            height: source.height,
            radius: (sigma * 3.0).ceil() as u32,
            axis,
            sigma: sigma as f32,
            padding0: 0,
            padding1: 0,
            padding2: 0,
        };
        let horizontal_params = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("horizontal blur parameters"),
                contents: bytemuck::bytes_of(&make_params(0)),
                usage: wgpu::BufferUsages::UNIFORM,
            });
        let vertical_params = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("vertical blur parameters"),
                contents: bytemuck::bytes_of(&make_params(1)),
                usage: wgpu::BufferUsages::UNIFORM,
            });
        let make_group = |source_buffer: &wgpu::Buffer,
                          destination_buffer: &wgpu::Buffer,
                          params_buffer: &wgpu::Buffer,
                          label: &'static str| {
            self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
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
                        resource: params_buffer.as_entire_binding(),
                    },
                ],
            })
        };
        let horizontal_group = make_group(
            &input,
            &intermediate,
            &horizontal_params,
            "horizontal Gaussian blur bindings",
        );
        let vertical_group = make_group(
            &intermediate,
            &output,
            &vertical_params,
            "vertical Gaussian blur bindings",
        );

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Gaussian blur encoder"),
            });
        for (label, group) in [
            ("horizontal Gaussian blur pass", &horizontal_group),
            ("vertical Gaussian blur pass", &vertical_group),
        ] {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some(label),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.dispatch_workgroups(groups_x, groups_y, 1);
        }
        encoder.copy_buffer_to_buffer(&output, 0, &readback, 0, bytes);
        self.queue.submit(Some(encoder.finish()));

        let slice = readback.slice(..);
        let (sender, receiver) = mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = sender.send(result);
        });
        self.device.poll(wgpu::Maintain::Wait);
        receiver
            .recv()
            .map_err(|_| "GPU blur readback polling failed")?
            .map_err(|error| error.to_string())?;

        let mapped = slice.get_mapped_range();
        let values: &[[f32; 4]] = cast_slice(&mapped);
        let pixels: Vec<Pixel> = values
            .iter()
            .map(|value| {
                let alpha = value[3].clamp(0.0, 1.0);
                let encode = |channel: f32| {
                    let linear = (channel / alpha.max(1e-8)).clamp(0.0, 1.0);
                    let srgb = if linear <= 0.0031308 {
                        linear * 12.92
                    } else {
                        1.055 * linear.powf(1.0 / 2.4) - 0.055
                    };
                    (srgb * 255.0).round() as u8
                };
                if alpha <= 1e-8 {
                    Pixel::TRANSPARENT
                } else {
                    Pixel {
                        r: encode(value[0]),
                        g: encode(value[1]),
                        b: encode(value[2]),
                        a: (alpha * 255.0).round() as u8,
                    }
                }
            })
            .collect();
        drop(mapped);
        readback.unmap();
        RenderTarget::from_pixels(source.width, source.height, pixels)
            .ok_or_else(|| "invalid GPU blur output dimensions".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::{Pixel, RenderTarget};

    #[test]
    fn gpu_blur_identity_returns_same_target_for_zero_sigma() {
        let gpu = match GpuBlurCompositor::new_blocking() {
            Ok(value) => value,
            Err(_) => return,
        };
        let target = RenderTarget::from_pixels(
            1,
            1,
            vec![Pixel {
                r: 80,
                g: 120,
                b: 200,
                a: 128,
            }],
        )
        .unwrap();
        assert_eq!(gpu.blur_render_target(&target, 0.0).unwrap(), target);
    }

    #[test]
    fn gpu_blur_spreads_alpha_without_transparent_colour_fringe() {
        let gpu = match GpuBlurCompositor::new_blocking() {
            Ok(value) => value,
            Err(_) => return,
        };
        let mut pixels = vec![Pixel::TRANSPARENT; 25];
        pixels[12] = Pixel {
            r: 255,
            g: 0,
            b: 0,
            a: 255,
        };
        let source = RenderTarget::from_pixels(5, 5, pixels).unwrap();
        let blurred = gpu.blur_render_target(&source, 1.0).unwrap();
        let centre = blurred.get_pixel(2, 2).unwrap();
        let neighbour = blurred.get_pixel(1, 2).unwrap();
        assert!(centre.a > neighbour.a);
        assert!(neighbour.a > 0);
        assert!(neighbour.r > 240);
        assert_eq!(neighbour.g, 0);
        assert_eq!(neighbour.b, 0);
    }
}
