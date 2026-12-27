//! Standalone GPU blend-mode compositor for render targets.
use bytemuck::{cast_slice, Pod, Zeroable};
use std::sync::mpsc;
use wgpu::util::DeviceExt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum GpuBlendMode {
    Normal = 0,
    Multiply = 1,
    Screen = 2,
    Overlay = 3,
    Darken = 4,
    Lighten = 5,
    Difference = 6,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Params {
    width: u32,
    height: u32,
    mode: u32,
    padding: u32,
}

pub struct GpuBlendCompositor {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::ComputePipeline,
    max_workgroups: u32,
    max_storage_bytes: u64,
}

impl GpuBlendCompositor {
    pub async fn new() -> Result<Self, String> {
        let instance = wgpu::Instance::default();
        let options = wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
        };
        let adapter = match instance.request_adapter(&options).await {
            Some(a) => a,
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
                    label: Some("Creative Studio blend device"),
                    required_features: wgpu::Features::empty(),
                    required_limits: wgpu::Limits::downlevel_defaults().using_resolution(limits),
                },
                None,
            )
            .await
            .map_err(|e| e.to_string())?;
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Creative Studio blend modes"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/blend_modes.wgsl").into()),
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("GPU blend pipeline"),
            layout: None,
            module: &shader,
            entry_point: "main",
        });
        let l = device.limits();
        Ok(Self {
            device,
            queue,
            pipeline,
            max_workgroups: l.max_compute_workgroups_per_dimension,
            max_storage_bytes: u64::from(l.max_storage_buffer_binding_size),
        })
    }

    pub fn new_blocking() -> Result<Self, String> {
        pollster::block_on(Self::new())
    }

    /// Blends equal-sized straight-alpha sRGB8 targets with the CPU renderer's
    /// encoded-channel blend equations, using premultiplied linear values at the
    /// GPU buffer boundary to keep alpha composition stable.
    pub fn blend_render_targets(
        &self,
        source: &crate::render::RenderTarget,
        destination: &crate::render::RenderTarget,
        mode: GpuBlendMode,
    ) -> Result<crate::render::RenderTarget, String> {
        use crate::render::{Pixel, RenderTarget};
        if source.width == 0
            || source.height == 0
            || source.width != destination.width
            || source.height != destination.height
        {
            return Err("render-target dimensions must match and be non-zero".into());
        }
        let gx = source.width.div_ceil(8);
        let gy = source.height.div_ceil(8);
        if gx > self.max_workgroups || gy > self.max_workgroups {
            return Err("GPU dispatch limit exceeded".into());
        }
        let bytes = u64::from(source.width)
            .checked_mul(u64::from(source.height))
            .and_then(|n| n.checked_mul(16))
            .ok_or("GPU buffer size overflow")?;
        if bytes > self.max_storage_bytes || bytes > self.device.limits().max_buffer_size {
            return Err("GPU storage-buffer limit exceeded".into());
        }
        let linear = |v: u8| {
            let c = f32::from(v) / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        let convert = |t: &RenderTarget| -> Vec<[f32; 4]> {
            t.pixels()
                .iter()
                .map(|p| {
                    let a = f32::from(p.a) / 255.0;
                    [linear(p.r) * a, linear(p.g) * a, linear(p.b) * a, a]
                })
                .collect()
        };
        let s = convert(source);
        let d = convert(destination);
        let sb = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("blend source"),
                contents: cast_slice(&s),
                usage: wgpu::BufferUsages::STORAGE,
            });
        let db = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("blend destination"),
                contents: cast_slice(&d),
                usage: wgpu::BufferUsages::STORAGE,
            });
        let ob = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("blend output"),
            size: bytes,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let params = Params {
            width: source.width,
            height: source.height,
            mode: mode as u32,
            padding: 0,
        };
        let pb = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("blend params"),
                contents: bytemuck::bytes_of(&params),
                usage: wgpu::BufferUsages::UNIFORM,
            });
        let layout = self.pipeline.get_bind_group_layout(0);
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("blend bindings"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: sb.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: db.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: ob.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: pb.as_entire_binding(),
                },
            ],
        });
        let rb = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("blend readback"),
            size: bytes,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("blend encoder"),
            });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("blend pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.dispatch_workgroups(gx, gy, 1);
        }
        encoder.copy_buffer_to_buffer(&ob, 0, &rb, 0, bytes);
        self.queue.submit(Some(encoder.finish()));
        let slice = rb.slice(..);
        let (tx, rx) = mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        self.device.poll(wgpu::Maintain::Wait);
        rx.recv()
            .map_err(|_| "GPU readback polling failed")?
            .map_err(|e| e.to_string())?;
        let mapped = slice.get_mapped_range();
        let values: &[[f32; 4]] = cast_slice(&mapped);
        let encode = |v: f32| {
            let x = v.clamp(0.0, 1.0);
            let y = if x <= 0.0031308 {
                x * 12.92
            } else {
                1.055 * x.powf(1.0 / 2.4) - 0.055
            };
            (y * 255.0).round() as u8
        };
        let pixels = values
            .iter()
            .map(|v| {
                let a = v[3].clamp(0.0, 1.0);
                let (r, g, b) = if a <= f32::EPSILON {
                    (0, 0, 0)
                } else {
                    (encode(v[0] / a), encode(v[1] / a), encode(v[2] / a))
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
        rb.unmap();
        RenderTarget::from_pixels(source.width, source.height, pixels)
            .ok_or_else(|| "invalid GPU output dimensions".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::{Pixel, RenderTarget};

    #[test]
    fn blend_modes_have_stable_shader_ids() {
        assert_eq!(GpuBlendMode::Normal as u32, 0);
        assert_eq!(GpuBlendMode::Difference as u32, 6);
    }

    #[test]
    fn gpu_multiply_matches_cpu_encoded_channel_reference() {
        let gpu = match GpuBlendCompositor::new_blocking() {
            Ok(value) => value,
            Err(_) => return,
        };
        let source = RenderTarget::from_pixels(
            1,
            1,
            vec![Pixel {
                r: 128,
                g: 128,
                b: 128,
                a: 255,
            }],
        )
        .unwrap();
        let destination = RenderTarget::from_pixels(
            1,
            1,
            vec![Pixel {
                r: 102,
                g: 153,
                b: 204,
                a: 255,
            }],
        )
        .unwrap();
        let actual = gpu
            .blend_render_targets(&source, &destination, GpuBlendMode::Multiply)
            .unwrap()
            .get_pixel(0, 0)
            .unwrap();
        assert!((i16::from(actual.r) - 51).abs() <= 1);
        assert!((i16::from(actual.g) - 77).abs() <= 1);
        assert!((i16::from(actual.b) - 102).abs() <= 1);
        assert_eq!(actual.a, 255);
    }

    #[test]
    fn gpu_multiply_produces_expected_opaque_result() {
        let gpu = match GpuBlendCompositor::new_blocking() {
            Ok(v) => v,
            Err(_) => return,
        };
        let s = RenderTarget::from_pixels(
            1,
            1,
            vec![Pixel {
                r: 128,
                g: 128,
                b: 128,
                a: 255,
            }],
        )
        .unwrap();
        let d = RenderTarget::from_pixels(
            1,
            1,
            vec![Pixel {
                r: 102,
                g: 153,
                b: 204,
                a: 255,
            }],
        )
        .unwrap();
        let p = gpu
            .blend_render_targets(&s, &d, GpuBlendMode::Multiply)
            .unwrap()
            .get_pixel(0, 0)
            .unwrap();
        assert!(p.r > 42 && p.r < 53);
        assert!(p.g > 68 && p.g < 81);
        assert!(p.b > 95 && p.b < 109);
    }
}
