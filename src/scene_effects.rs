//! Scene-level post-processing with optional WebGPU acceleration and deterministic CPU fallback.
use crate::{
    colour::Rgba,
    image_pipeline::RgbaImage,
    render::{Pixel, RenderTarget},
    render_advanced::{BlendMode, ShadowStyle},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectBackend {
    Gpu,
    CpuFallback,
}

fn to_image(target: &RenderTarget) -> Option<RgbaImage> {
    let mut bytes = Vec::with_capacity(target.pixels().len() * 4);
    for p in target.pixels() {
        bytes.extend_from_slice(&[p.r, p.g, p.b, p.a]);
    }
    RgbaImage::new(target.width as usize, target.height as usize, bytes)
}
fn from_image(image: RgbaImage) -> Option<RenderTarget> {
    let pixels = image
        .pixels
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| Pixel {
            r: p[0],
            g: p[1],
            b: p[2],
            a: p[3],
        })
        .collect();
    RenderTarget::from_pixels(image.width as u32, image.height as u32, pixels)
}
fn gaussian_kernel(sigma: f64) -> Vec<f32> {
    let radius = (sigma * 3.0).ceil().clamp(1.0, 24.0) as i32;
    let mut k: Vec<f64> = (-radius..=radius)
        .map(|x| (-(f64::from(x * x)) / (2.0 * sigma * sigma)).exp())
        .collect();
    let sum: f64 = k.iter().sum();
    for v in &mut k {
        *v /= sum;
    }
    k.into_iter().map(|v| v as f32).collect()
}

/// Blur a fully composited scene. GPU failures, adapter absence, and device limits all
/// fall back to the CPU reference implementation rather than failing the render.
pub fn blur_scene(
    source: &RenderTarget,
    sigma: f64,
    #[cfg(feature = "wgpu-backend")] gpu: Option<&crate::gpu_blur::GpuBlurCompositor>,
) -> Result<(RenderTarget, EffectBackend), String> {
    if !sigma.is_finite() || !(0.0..=32.0).contains(&sigma) {
        return Err("blur sigma must be between 0 and 32".into());
    }
    #[cfg(feature = "wgpu-backend")]
    if let Some(gpu) = gpu {
        if let Ok(out) = gpu.blur_render_target(source, sigma) {
            return Ok((out, EffectBackend::Gpu));
        }
    }
    if sigma <= 0.05 {
        return Ok((source.clone(), EffectBackend::CpuFallback));
    }
    let image = to_image(source).ok_or("invalid source surface")?;
    let kernel = gaussian_kernel(sigma);
    let horizontal = image
        .convolve(&kernel, kernel.len(), 1)
        .ok_or("CPU horizontal blur failed")?;
    let vertical = horizontal
        .convolve(&kernel, 1, kernel.len())
        .ok_or("CPU vertical blur failed")?;
    Ok((
        from_image(vertical).ok_or("invalid CPU blur output")?,
        EffectBackend::CpuFallback,
    ))
}

/// Drop shadow around an isolated scene layer. GPU shadow is attempted first when
/// available; the CPU path blurs the source alpha and composites source over shadow.
pub fn shadow_scene(
    source: &RenderTarget,
    destination: &RenderTarget,
    style: ShadowStyle,
    #[cfg(feature = "wgpu-backend")] gpu: Option<&crate::gpu_shadow::GpuShadowCompositor>,
) -> Result<(RenderTarget, EffectBackend), String> {
    if !style.validate() || source.width != destination.width || source.height != destination.height
    {
        return Err("invalid shadow inputs".into());
    }
    #[cfg(feature = "wgpu-backend")]
    if let Some(gpu) = gpu {
        if let Ok(out) = gpu.render_drop_shadow(source, destination, style) {
            return Ok((out, EffectBackend::Gpu));
        }
    }
    let mut rgba = Vec::with_capacity(source.pixels().len() * 4);
    for p in source.pixels() {
        rgba.extend_from_slice(&[
            (style.color.r * 255.0).round() as u8,
            (style.color.g * 255.0).round() as u8,
            (style.color.b * 255.0).round() as u8,
            (f64::from(p.a) / 255.0 * style.color.a * 255.0).round() as u8,
        ]);
    }
    let mut shadow = RgbaImage::new(source.width as usize, source.height as usize, rgba)
        .ok_or("invalid shadow mask")?;
    if style.blur_radius > 0.05 {
        let k = gaussian_kernel(style.blur_radius);
        shadow = shadow
            .convolve(&k, k.len(), 1)
            .and_then(|v| v.convolve(&k, 1, k.len()))
            .ok_or("CPU shadow blur failed")?;
    }
    let mut out = destination.clone();
    let ox = style.offset.x.round() as i64;
    let oy = style.offset.y.round() as i64;
    for y in 0..source.height {
        for x in 0..source.width {
            let sx = i64::from(x) - ox;
            let sy = i64::from(y) - oy;
            if sx >= 0 && sy >= 0 && (sx as u32) < source.width && (sy as u32) < source.height {
                let c = shadow
                    .pixel(sx as usize, sy as usize)
                    .ok_or("invalid shadow sample")?;
                if c[3] > 0 {
                    out.blend_pixel(
                        x,
                        y,
                        Rgba {
                            r: f64::from(c[0]) / 255.0,
                            g: f64::from(c[1]) / 255.0,
                            b: f64::from(c[2]) / 255.0,
                            a: f64::from(c[3]) / 255.0,
                        },
                        BlendMode::Normal,
                    );
                }
            }
        }
    }
    if !out.composite_over(source) {
        return Err("shadow composite dimensions differ".into());
    }
    Ok((out, EffectBackend::CpuFallback))
}

/// Blend two scene-sized surfaces. CPU equations are the reference and are used
/// whenever WebGPU is unavailable or rejects the workload.
pub fn blend_scene(
    source: &RenderTarget,
    destination: &RenderTarget,
    mode: BlendMode,
    #[cfg(feature = "wgpu-backend")] gpu: Option<&crate::gpu_blend::GpuBlendCompositor>,
) -> Result<(RenderTarget, EffectBackend), String> {
    if source.width != destination.width || source.height != destination.height {
        return Err("blend surfaces must have equal dimensions".into());
    }
    #[cfg(feature = "wgpu-backend")]
    if let Some(gpu) = gpu {
        let gm = match mode {
            BlendMode::Normal => crate::gpu_blend::GpuBlendMode::Normal,
            BlendMode::Multiply => crate::gpu_blend::GpuBlendMode::Multiply,
            BlendMode::Screen => crate::gpu_blend::GpuBlendMode::Screen,
            BlendMode::Overlay => crate::gpu_blend::GpuBlendMode::Overlay,
            BlendMode::Darken => crate::gpu_blend::GpuBlendMode::Darken,
            BlendMode::Lighten => crate::gpu_blend::GpuBlendMode::Lighten,
            BlendMode::Difference => crate::gpu_blend::GpuBlendMode::Difference,
        };
        if let Ok(out) = gpu.blend_render_targets(source, destination, gm) {
            return Ok((out, EffectBackend::Gpu));
        }
    }
    let mut out = destination.clone();
    for y in 0..source.height {
        for x in 0..source.width {
            let s = source.get_pixel(x, y).ok_or("missing source pixel")?;
            out.blend_pixel(
                x,
                y,
                Rgba {
                    r: f64::from(s.r) / 255.0,
                    g: f64::from(s.g) / 255.0,
                    b: f64::from(s.b) / 255.0,
                    a: f64::from(s.a) / 255.0,
                },
                mode,
            );
        }
    }
    Ok((out, EffectBackend::CpuFallback))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cpu_blur_fallback_preserves_dimensions_and_spreads_alpha() {
        let mut t = RenderTarget::new(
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
        t.blend_pixel(
            2,
            2,
            Rgba {
                r: 1.0,
                g: 0.0,
                b: 0.0,
                a: 1.0,
            },
            BlendMode::Normal,
        );
        #[cfg(feature = "wgpu-backend")]
        let (out, backend) = blur_scene(&t, 1.0, None).unwrap();
        #[cfg(not(feature = "wgpu-backend"))]
        let (out, backend) = blur_scene(&t, 1.0).unwrap();
        assert_eq!(backend, EffectBackend::CpuFallback);
        assert_eq!((out.width, out.height), (5, 5));
        assert!(out.get_pixel(1, 2).unwrap().a > 0);
    }
}
