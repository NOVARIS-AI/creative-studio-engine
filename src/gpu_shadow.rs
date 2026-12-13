//! Standalone WebGPU drop-shadow compositor for render targets.
use bytemuck::{cast_slice, Pod, Zeroable};
use std::sync::mpsc;
use wgpu::util::DeviceExt;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ShadowParams {
    width: u32,
    height: u32,
    radius: u32,
    padding0: u32,
    sigma: f32,
    offset_x: f32,
    offset_y: f32,
    padding1: f32,
    color: [f32; 4],
}

/// GPU-native drop-shadow filtering and composition.
pub struct GpuShadowCompositor {
    device: wgpu::Device,
    queue: wgpu::Queue,
    horizontal: wgpu::ComputePipeline,
    vertical: wgpu::ComputePipeline,
    composite: wgpu::ComputePipeline,
    max_workgroups: u32,
    max_storage_bytes: u64,
}

impl GpuShadowCompositor {
    /// Requests a high-performance adapter, with a software fallback.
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
                    label: Some("Creative Studio shadow device"),
                    required_features: wgpu::Features::empty(),
                    required_limits: wgpu::Limits::downlevel_defaults().using_resolution(limits),
                },
                None,
            )
            .await
            .map_err(|error| error.to_string())?;
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Creative Studio Gaussian shadow"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/drop_shadow.wgsl").into()),
        });
        let make_pipeline = |label, entry_point| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(label),
                layout: None,
                module: &shader,
                entry_point,
            })
        };
        let horizontal = make_pipeline("shadow horizontal blur", "horizontal");
        let vertical = make_pipeline("shadow vertical blur", "vertical");
        let composite = make_pipeline("shadow source-over composition", "composite");
        let device_limits = device.limits();
        Ok(Self {
            device,
            queue,
            horizontal,
            vertical,
            composite,
            max_workgroups: device_limits.max_compute_workgroups_per_dimension,
            max_storage_bytes: u64::from(device_limits.max_storage_buffer_binding_size),
        })
    }

    pub fn new_blocking() -> Result<Self, String> {
        pollster::block_on(Self::new())
    }

    /// Blurs the source alpha mask, offsets and colours it, then composites the
    /// original source over the shadow and destination. Sigma and offsets are in pixels.
    pub fn render_drop_shadow(
        &self,
        source: &crate::render::RenderTarget,
        destination: &crate::render::RenderTarget,
        shadow: crate::render_advanced::ShadowStyle,
    ) -> Result<crate::render::RenderTarget, String> {
        use crate::render::{Pixel, RenderTarget};
        if source.width == 0
            || source.height == 0
            || source.width != destination.width
            || source.height != destination.height
        {
            return Err("render-target dimensions must match and be non-zero".into());
        }
        if !shadow.validate()
            || shadow.blur_radius > 8.0
            || shadow.offset.x.abs() > 4096.0
            || shadow.offset.y.abs() > 4096.0
        {
            return Err("shadow parameters are outside supported limits".into());
        }
        let groups_x = source.width.div_ceil(8);
        let groups_y = source.height.div_ceil(8);
        if groups_x > self.max_workgroups || groups_y > self.max_workgroups {
            return Err("GPU dispatch limit exceeded".into());
        }
        let pixel_count = u64::from(source.width)
            .checked_mul(u64::from(source.height))
            .ok_or("GPU pixel count overflow")?;
        let pixel_bytes = pixel_count
            .checked_mul(16)
            .ok_or("GPU buffer size overflow")?;
        let mask_bytes = pixel_count.checked_mul(4).ok_or("GPU mask size overflow")?;
        if pixel_bytes > self.max_storage_bytes
            || mask_bytes > self.max_storage_bytes
            || pixel_bytes > self.device.limits().max_buffer_size
            || mask_bytes > self.device.limits().max_buffer_size
        {
            return Err("render target exceeds GPU storage-buffer limits".into());
        }
        let to_linear = |value: f64| {
            let channel = value.clamp(0.0, 1.0) as f32;
            if channel <= 0.04045 {
                channel / 12.92
            } else {
                ((channel + 0.055) / 1.055).powf(2.4)
            }
        };
        let convert = |target: &RenderTarget| -> Vec<[f32; 4]> {
            target
                .pixels()
                .iter()
                .map(|pixel| {
                    let alpha = f32::from(pixel.a) / 255.0;
                    let channel = |value: u8| {
                        let c = f32::from(value) / 255.0;
                        if c <= 0.04045 {
                            c / 12.92 * alpha
                        } else {
                            ((c + 0.055) / 1.055).powf(2.4) * alpha
                        }
                    };
                    [channel(pixel.r), channel(pixel.g), channel(pixel.b), alpha]
                })
                .collect()
        };
        let source_values = convert(source);
        let destination_values = convert(destination);
        let source_buffer = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("shadow source pixels"),
                contents: cast_slice(&source_values),
                usage: wgpu::BufferUsages::STORAGE,
            });
        let destination_buffer =
            self.device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("shadow destination pixels"),
                    contents: cast_slice(&destination_values),
                    usage: wgpu::BufferUsages::STORAGE,
                });
        let horizontal_buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("shadow horizontal mask"),
            size: mask_bytes,
            usage: wgpu::BufferUsages::STORAGE,
            mapped_at_creation: false,
        });
        let blurred_buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("shadow vertical mask"),
            size: mask_bytes,
            usage: wgpu::BufferUsages::STORAGE,
            mapped_at_creation: false,
        });
        let output_buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("shadow output pixels"),
            size: pixel_bytes,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let sigma = shadow.blur_radius as f32;
        let linearize = |channel: f64| {
            let value = channel.clamp(0.0, 1.0) as f32;
            if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        let params = ShadowParams {
            width: source.width,
            height: source.height,
            radius: (sigma * 3.0).ceil() as u32,
            padding0: 0,
            sigma,
            offset_x: shadow.offset.x as f32,
            offset_y: shadow.offset.y as f32,
            padding1: 0.0,
            color: [
                linearize(shadow.color.r),
                linearize(shadow.color.g),
                linearize(shadow.color.b),
                shadow.color.a as f32,
            ],
        };
        let params_buffer = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("shadow parameters"),
                contents: bytemuck::bytes_of(&params),
                usage: wgpu::BufferUsages::UNIFORM,
            });
        let horizontal_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("shadow horizontal bindings"),
            layout: &self.horizontal.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: source_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: horizontal_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: params_buffer.as_entire_binding(),
                },
            ],
        });
        let vertical_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("shadow vertical bindings"),
            layout: &self.vertical.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: horizontal_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: blurred_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: params_buffer.as_entire_binding(),
                },
            ],
        });
        let composite_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("shadow composite bindings"),
            layout: &self.composite.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: source_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: destination_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 8,
                    resource: blurred_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 9,
                    resource: output_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 10,
                    resource: params_buffer.as_entire_binding(),
                },
            ],
        });
        let readback = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("shadow readback"),
            size: pixel_bytes,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("drop-shadow encoder"),
            });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("horizontal shadow blur"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.horizontal);
            pass.set_bind_group(0, &horizontal_group, &[]);
            pass.dispatch_workgroups(groups_x, groups_y, 1);
        }
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("vertical shadow blur"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.vertical);
            pass.set_bind_group(0, &vertical_group, &[]);
            pass.dispatch_workgroups(groups_x, groups_y, 1);
        }
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("shadow composition"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.composite);
            pass.set_bind_group(0, &composite_group, &[]);
            pass.dispatch_workgroups(groups_x, groups_y, 1);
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
            .map_err(|_| "GPU readback polling failed")?
            .map_err(|e| e.to_string())?;
        let mapped = slice.get_mapped_range();
        let values: &[[f32; 4]] = cast_slice(&mapped);
        let to_srgb = |value: f32| {
            let c = value.clamp(0.0, 1.0);
            let encoded = if c <= 0.0031308 {
                c * 12.92
            } else {
                1.055 * c.powf(1.0 / 2.4) - 0.055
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
                        to_srgb(value[0] / alpha),
                        to_srgb(value[1] / alpha),
                        to_srgb(value[2] / alpha),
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
            .ok_or_else(|| "invalid GPU shadow output dimensions".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        colour::Rgba,
        math::Vec2,
        render::{Pixel, RenderTarget},
        render_advanced::ShadowStyle,
    };

    #[test]
    fn gpu_shadow_preserves_foreground_and_offsets_blurred_mask() {
        let gpu = match GpuShadowCompositor::new_blocking() {
            Ok(value) => value,
            Err(_) => return,
        };
        let mut pixels = vec![Pixel::TRANSPARENT; 25];
        pixels[2 * 5 + 2] = Pixel {
            r: 255,
            g: 255,
            b: 255,
            a: 255,
        };
        let source = RenderTarget::from_pixels(5, 5, pixels).unwrap();
        let destination = RenderTarget::new(
            5,
            5,
            Rgba {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            },
        )
        .unwrap();
        let shadow = ShadowStyle {
            color: Rgba {
                r: 1.0,
                g: 0.0,
                b: 0.0,
                a: 1.0,
            },
            offset: Vec2::new(1.0, 0.0),
            blur_radius: 1.0,
        };
        let output = gpu
            .render_drop_shadow(&source, &destination, shadow)
            .unwrap();
        let foreground = output.get_pixel(2, 2).unwrap();
        let offset_shadow = output.get_pixel(3, 2).unwrap();
        assert!(foreground.r > 240 && foreground.g > 240 && foreground.b > 240);
        assert!(offset_shadow.r > 0 && offset_shadow.g < 8 && offset_shadow.b < 8);
    }
}
