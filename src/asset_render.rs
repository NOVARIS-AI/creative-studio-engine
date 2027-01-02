//! Composition of imported SVG assets and editable vector paths into project renders.
//!
//! SVG is rasterized by the optional resvg adapter. Editable paths are tessellated
//! by the optional Lyon adapter and rasterized into the same CPU RenderTarget.
//! Asset order is explicit: entries are composited in slice order after document
//! objects, so callers can preserve a mixed SVG/vector stacking order.
use crate::{
    colour::Rgba,
    document_format::ProjectArchive,
    math::{Mat3, Vec2},
    render::{RenderOptions, RenderTarget},
    render_pipeline::{render_project, ProjectRenderError},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssetRenderError {
    Project(ProjectRenderError),
    InvalidAsset,
    SvgRasterization,
    VectorTessellation,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SvgPlacement {
    /// Destination origin in document pixel coordinates.
    pub origin: Vec2,
    /// Destination size in document pixels.
    pub size: Vec2,
    /// Additional opacity applied while compositing this SVG.
    pub opacity: f64,
}

impl SvgPlacement {
    pub fn validate(&self) -> bool {
        self.origin.is_finite()
            && self.size.is_finite()
            && self.size.x >= 1.0
            && self.size.y >= 1.0
            && self.size.x <= u32::MAX as f64
            && self.size.y <= u32::MAX as f64
            && self.opacity.is_finite()
            && (0.0..=1.0).contains(&self.opacity)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PathStroke {
    pub color: Rgba,
    pub width: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VectorPathPlacement {
    pub path: crate::vector_path::VectorPath,
    /// Local-to-document affine transform.
    pub transform: Mat3,
    pub fill: Option<Rgba>,
    pub stroke: Option<PathStroke>,
    pub opacity: f64,
    /// Lyon curve flattening tolerance in local path units.
    pub tolerance: f32,
}

impl VectorPathPlacement {
    pub fn validate(&self) -> bool {
        self.path.validate().is_ok()
            && self.transform.is_finite()
            && (self.transform.m[2][0].abs() <= 1e-12)
            && (self.transform.m[2][1].abs() <= 1e-12)
            && (self.transform.m[2][2] - 1.0).abs() <= 1e-12
            && self.fill.is_none_or(valid_color)
            && self.stroke.is_none_or(|stroke| {
                valid_color(stroke.color)
                    && stroke.width.is_finite()
                    && stroke.width > 0.0
                    && stroke.width <= 100_000.0
            })
            && (self.fill.is_some() || self.stroke.is_some())
            && self.opacity.is_finite()
            && (0.0..=1.0).contains(&self.opacity)
            && self.tolerance.is_finite()
            && self.tolerance > 0.0
            && self.tolerance <= 10_000.0
    }
}

/// Persistent asset record stored inside a project archive.
/// SVG content lives in the bounded resource store; vector paths remain editable.
#[derive(Debug, Clone, PartialEq)]
pub enum ArchivedAsset {
    Svg {
        resource_id: crate::resource_store::ResourceId,
        placement: SvgPlacement,
    },
    VectorPath(VectorPathPlacement),
}

/// A single ordered overlay asset. The source SVG bytes are borrowed and are
/// never fetched from the network or filesystem by this renderer.
pub enum ProjectAsset<'a> {
    Svg {
        source: &'a [u8],
        placement: SvgPlacement,
    },
    VectorPath(VectorPathPlacement),
}

/// Render document objects, then composite SVG and vector-path assets in the
/// exact order supplied. The resvg and Lyon features are independently optional.
pub fn render_project_with_assets(
    project: &ProjectArchive,
    options: &RenderOptions,
    assets: &[ProjectAsset<'_>],
) -> Result<RenderTarget, AssetRenderError> {
    let mut target = render_project(project, options).map_err(AssetRenderError::Project)?;
    composite_project_assets(&mut target, assets)?;
    Ok(target)
}

#[cfg(feature = "resvg-backend")]
fn composite_svg(
    target: &mut RenderTarget,
    source: &[u8],
    placement: SvgPlacement,
) -> Result<(), AssetRenderError> {
    use crate::svg_raster::rasterize_svg;
    if !placement.validate() {
        return Err(AssetRenderError::InvalidAsset);
    }
    let width = placement.size.x.round() as u32;
    let height = placement.size.y.round() as u32;
    let image =
        rasterize_svg(source, width, height).map_err(|_| AssetRenderError::SvgRasterization)?;
    let left = placement.origin.x.floor() as i64;
    let top = placement.origin.y.floor() as i64;
    for sy in 0..image.height {
        let dy = top.saturating_add(sy as i64);
        if dy < 0 || dy >= target.height as i64 {
            continue;
        }
        for sx in 0..image.width {
            let dx = left.saturating_add(sx as i64);
            if dx < 0 || dx >= target.width as i64 {
                continue;
            }
            let [r, g, b, a] = image.pixel(sx, sy).ok_or(AssetRenderError::InvalidAsset)?;
            if a == 0 {
                continue;
            }
            target.blend_pixel(
                dx as u32,
                dy as u32,
                Rgba {
                    r: f64::from(r) / 255.0,
                    g: f64::from(g) / 255.0,
                    b: f64::from(b) / 255.0,
                    a: f64::from(a) / 255.0 * placement.opacity,
                },
                crate::render_advanced::BlendMode::Normal,
            );
        }
    }
    Ok(())
}

#[cfg(feature = "lyon-backend")]
pub(crate) fn composite_vector_path(
    target: &mut RenderTarget,
    placement: &VectorPathPlacement,
) -> Result<(), AssetRenderError> {
    use crate::lyon_tessellation::{tessellate_fill, tessellate_stroke};
    if !placement.validate() {
        return Err(AssetRenderError::InvalidAsset);
    }
    if let Some(fill) = placement.fill {
        let mesh = tessellate_fill(&placement.path, placement.tolerance)
            .map_err(|_| AssetRenderError::VectorTessellation)?;
        rasterize_mesh(target, &mesh, placement.transform, fill, placement.opacity)?;
    }
    if let Some(stroke) = placement.stroke {
        let mesh = tessellate_stroke(&placement.path, stroke.width as f32, placement.tolerance)
            .map_err(|_| AssetRenderError::VectorTessellation)?;
        rasterize_mesh(
            target,
            &mesh,
            placement.transform,
            stroke.color,
            placement.opacity,
        )?;
    }
    Ok(())
}

#[cfg(feature = "lyon-backend")]
fn rasterize_mesh(
    target: &mut RenderTarget,
    mesh: &crate::lyon_tessellation::TessellatedMesh,
    transform: Mat3,
    color: Rgba,
    opacity: f64,
) -> Result<(), AssetRenderError> {
    if mesh.indices.len() % 3 != 0
        || mesh
            .indices
            .iter()
            .any(|index| *index as usize >= mesh.vertices.len())
    {
        return Err(AssetRenderError::VectorTessellation);
    }
    for triangle in mesh.indices.as_chunks::<3>().0 {
        let point = |index: u32| {
            let [x, y] = mesh.vertices[index as usize];
            let transformed = transform.transform_point(Vec2::new(f64::from(x), f64::from(y)));
            if transformed.is_finite() {
                Some(transformed)
            } else {
                None
            }
        };
        let a = point(triangle[0]).ok_or(AssetRenderError::InvalidAsset)?;
        let b = point(triangle[1]).ok_or(AssetRenderError::InvalidAsset)?;
        let c = point(triangle[2]).ok_or(AssetRenderError::InvalidAsset)?;
        rasterize_triangle(target, a, b, c, color, opacity);
    }
    Ok(())
}

#[cfg(feature = "lyon-backend")]
fn rasterize_triangle(
    target: &mut RenderTarget,
    a: Vec2,
    b: Vec2,
    c: Vec2,
    color: Rgba,
    opacity: f64,
) {
    let area = (b - a).cross(c - a);
    if area.abs() <= 1e-12 {
        return;
    }
    let min_x =
        a.x.min(b.x)
            .min(c.x)
            .floor()
            .max(0.0)
            .min(target.width as f64) as u32;
    let min_y =
        a.y.min(b.y)
            .min(c.y)
            .floor()
            .max(0.0)
            .min(target.height as f64) as u32;
    let max_x =
        a.x.max(b.x)
            .max(c.x)
            .ceil()
            .max(0.0)
            .min(target.width as f64) as u32;
    let max_y =
        a.y.max(b.y)
            .max(c.y)
            .ceil()
            .max(0.0)
            .min(target.height as f64) as u32;
    if min_x >= max_x || min_y >= max_y {
        return;
    }
    let sign = area.signum();
    for y in min_y..max_y {
        for x in min_x..max_x {
            let p = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
            let e0 = (b - a).cross(p - a) * sign;
            let e1 = (c - b).cross(p - b) * sign;
            let e2 = (a - c).cross(p - c) * sign;
            if e0 >= -1e-10 && e1 >= -1e-10 && e2 >= -1e-10 {
                target.blend_pixel(
                    x,
                    y,
                    Rgba {
                        a: color.a * opacity,
                        ..color
                    },
                    crate::render_advanced::BlendMode::Normal,
                );
            }
        }
    }
}

fn composite_project_assets(
    target: &mut RenderTarget,
    assets: &[ProjectAsset<'_>],
) -> Result<(), AssetRenderError> {
    for asset in assets {
        match asset {
            ProjectAsset::Svg { source, placement } => {
                if !placement.validate() {
                    return Err(AssetRenderError::InvalidAsset);
                }
                #[cfg(feature = "resvg-backend")]
                {
                    composite_svg(target, source, *placement)?;
                }
                #[cfg(not(feature = "resvg-backend"))]
                {
                    let _ = (source, placement);
                    return Err(AssetRenderError::SvgRasterization);
                }
            }
            ProjectAsset::VectorPath(placement) => {
                if !placement.validate() {
                    return Err(AssetRenderError::InvalidAsset);
                }
                #[cfg(feature = "lyon-backend")]
                {
                    composite_vector_path(target, placement)?;
                }
                #[cfg(not(feature = "lyon-backend"))]
                {
                    let _ = placement;
                    return Err(AssetRenderError::VectorTessellation);
                }
            }
        }
    }
    Ok(())
}

/// Render the archive's persisted SVG and vector assets in their stored order.
pub fn render_archived_project(
    project: &ProjectArchive,
    options: &RenderOptions,
) -> Result<RenderTarget, AssetRenderError> {
    let mut assets = Vec::with_capacity(project.assets.len());
    for asset in &project.assets {
        match asset {
            ArchivedAsset::Svg {
                resource_id,
                placement,
            } => {
                let resource = project
                    .resources
                    .iter()
                    .find(|item| item.id == *resource_id)
                    .ok_or(AssetRenderError::InvalidAsset)?;
                if resource.kind != crate::resource_store::ResourceKind::VectorImage
                    || !resource.mime_type.eq_ignore_ascii_case("image/svg+xml")
                {
                    return Err(AssetRenderError::InvalidAsset);
                }
                assets.push(ProjectAsset::Svg {
                    source: &resource.bytes,
                    placement: *placement,
                });
            }
            ArchivedAsset::VectorPath(placement) => {
                assets.push(ProjectAsset::VectorPath(placement.clone()))
            }
        }
    }
    render_project_with_assets(project, options, &assets)
}

/// Render a saved project with coordinated GPU effects, then place its archived
/// SVG and editable vector assets above the document in their persisted order.
/// The GPU renderer falls back to the full CPU document renderer on GPU errors.
#[cfg(feature = "wgpu-backend")]
pub fn render_archived_project_with_gpu_effects(
    project: &ProjectArchive,
    options: &RenderOptions,
    blur_gpu: &crate::gpu_blur::GpuBlurCompositor,
    shadow_gpu: &crate::gpu_shadow::GpuShadowCompositor,
    blend_gpu: &crate::gpu_blend::GpuBlendCompositor,
) -> Result<RenderTarget, AssetRenderError> {
    let mut assets = Vec::with_capacity(project.assets.len());
    for asset in &project.assets {
        match asset {
            ArchivedAsset::Svg {
                resource_id,
                placement,
            } => {
                let resource = project
                    .resources
                    .iter()
                    .find(|item| item.id == *resource_id)
                    .ok_or(AssetRenderError::InvalidAsset)?;
                if resource.kind != crate::resource_store::ResourceKind::VectorImage
                    || !resource.mime_type.eq_ignore_ascii_case("image/svg+xml")
                {
                    return Err(AssetRenderError::InvalidAsset);
                }
                assets.push(ProjectAsset::Svg {
                    source: &resource.bytes,
                    placement: *placement,
                });
            }
            ArchivedAsset::VectorPath(placement) => {
                assets.push(ProjectAsset::VectorPath(placement.clone()))
            }
        }
    }
    let mut target = crate::render_pipeline::render_project_with_gpu_effects(
        project, options, blur_gpu, shadow_gpu, blend_gpu,
    )
    .map_err(AssetRenderError::Project)?;
    composite_project_assets(&mut target, &assets)?;
    Ok(target)
}

fn valid_color(color: Rgba) -> bool {
    [color.r, color.g, color.b, color.a]
        .iter()
        .all(|value| value.is_finite() && (0.0..=1.0).contains(value))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(feature = "lyon-backend")]
    use crate::colour::Rgba;
    use crate::render_pipeline::empty_project;

    #[cfg(feature = "resvg-backend")]
    #[test]
    fn svg_asset_is_composited_into_project_target() {
        let project = empty_project(8, 8).unwrap();
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4"><rect width="4" height="4" fill="#ff0000"/></svg>"##;
        let target = render_project_with_assets(
            &project,
            &RenderOptions::default(),
            &[ProjectAsset::Svg {
                source: svg,
                placement: SvgPlacement {
                    origin: Vec2::new(2.0, 2.0),
                    size: Vec2::new(4.0, 4.0),
                    opacity: 1.0,
                },
            }],
        )
        .unwrap();
        let pixel = target.get_pixel(3, 3).unwrap();
        assert_eq!([pixel.r, pixel.g, pixel.b, pixel.a], [255, 0, 0, 255]);
        assert_eq!(target.get_pixel(0, 0).unwrap().r, 255);
    }

    #[cfg(feature = "lyon-backend")]
    #[test]
    fn lyon_path_mesh_is_rasterized_into_project_target() {
        use crate::vector_path::{PathCommand, VectorPath};
        let project = empty_project(16, 16).unwrap();
        let path = VectorPath {
            commands: vec![
                PathCommand::MoveTo(Vec2::new(0.0, 0.0)),
                PathCommand::LineTo(Vec2::new(8.0, 0.0)),
                PathCommand::LineTo(Vec2::new(8.0, 8.0)),
                PathCommand::LineTo(Vec2::new(0.0, 8.0)),
                PathCommand::Close,
            ],
        };
        let target = render_project_with_assets(
            &project,
            &RenderOptions::default(),
            &[ProjectAsset::VectorPath(VectorPathPlacement {
                path,
                transform: Mat3::translation(3.0, 3.0),
                fill: Some(Rgba {
                    r: 1.0,
                    g: 0.0,
                    b: 0.0,
                    a: 1.0,
                }),
                stroke: None,
                opacity: 1.0,
                tolerance: 0.1,
            })],
        )
        .unwrap();
        let pixel = target.get_pixel(6, 6).unwrap();
        assert_eq!([pixel.r, pixel.g, pixel.b, pixel.a], [255, 0, 0, 255]);
    }

    #[cfg(feature = "open-source-renderers")]
    #[test]
    fn archive_assets_render_from_embedded_svg_resource_and_path_records() {
        let mut project = empty_project(12, 12).unwrap();
        project.resources.push(crate::resource_store::Resource {
            id: crate::resource_store::ResourceId(1),
            kind: crate::resource_store::ResourceKind::VectorImage,
            mime_type: "image/svg+xml".into(),
            bytes: br##"<svg xmlns="http://www.w3.org/2000/svg" width="3" height="3"><rect width="3" height="3" fill="#00ff00"/></svg>"##.to_vec(),
            revision: 1,
        });
        project.resource_budget_bytes = 2048;
        project.assets.push(ArchivedAsset::Svg {
            resource_id: crate::resource_store::ResourceId(1),
            placement: SvgPlacement {
                origin: Vec2::new(1.0, 1.0),
                size: Vec2::new(3.0, 3.0),
                opacity: 1.0,
            },
        });
        let target = render_archived_project(&project, &RenderOptions::default()).unwrap();
        let pixel = target.get_pixel(2, 2).unwrap();
        assert_eq!([pixel.r, pixel.g, pixel.b, pixel.a], [0, 255, 0, 255]);
    }

    #[test]
    fn rejects_invalid_svg_placement_before_rendering() {
        let project = empty_project(4, 4).unwrap();
        let result = render_project_with_assets(
            &project,
            &RenderOptions::default(),
            &[ProjectAsset::Svg {
                source: b"<svg/>",
                placement: SvgPlacement {
                    origin: Vec2::ZERO,
                    size: Vec2::new(0.0, 4.0),
                    opacity: 1.0,
                },
            }],
        );
        assert_eq!(result, Err(AssetRenderError::InvalidAsset));
    }
}
