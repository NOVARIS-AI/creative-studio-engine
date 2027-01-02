//! Project-aware render orchestration.
//!
//! This module is the bridge between the canonical project archive (document,
//! layer tree and object assignments) and the deterministic CPU renderer. It
//! applies inherited layer visibility/opacity and preserves layer stacking order
//! without mutating the saved project.
use std::collections::HashMap;

use crate::{
    document_format::ProjectArchive,
    document_tree::LayerId,
    editor::{Document, ObjectId},
    image_pipeline::RgbaImage,
    render::{render_document, RenderError, RenderOptions, RenderTarget},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProjectRenderError {
    InvalidProject,
    Render(RenderError),
    InvalidOutput,
}

/// Render a project using its layer hierarchy as the authoritative stacking order.
///
/// Objects not assigned to a layer are rendered first in their document order.
/// Within each layer, directly assigned objects are rendered before child layers.
/// Parent visibility and opacity are inherited by all descendants.
pub fn render_project(
    project: &ProjectArchive,
    options: &RenderOptions,
) -> Result<RenderTarget, ProjectRenderError> {
    let ordered_document = ordered_project_document(project)?;
    render_document(&ordered_document, options).map_err(ProjectRenderError::Render)
}

fn ordered_project_document(project: &ProjectArchive) -> Result<Document, ProjectRenderError> {
    if !project.document.validate() || !project.layers.validate() {
        return Err(ProjectRenderError::InvalidProject);
    }
    for (object_id, layer_id) in &project.object_layers {
        if project.document.get(*object_id).is_none() || project.layers.get(*layer_id).is_none() {
            return Err(ProjectRenderError::InvalidProject);
        }
    }
    let mut objects_by_layer: HashMap<LayerId, Vec<ObjectId>> = HashMap::new();
    for object in &project.document.objects {
        if let Some(layer_id) = project.object_layers.get(&object.id) {
            objects_by_layer
                .entry(*layer_id)
                .or_default()
                .push(object.id);
        }
    }
    let mut layer_order = Vec::with_capacity(project.layers.nodes().count());
    let mut stack: Vec<LayerId> = project.layers.roots().iter().rev().copied().collect();
    while let Some(layer_id) = stack.pop() {
        let node = project
            .layers
            .get(layer_id)
            .ok_or(ProjectRenderError::InvalidProject)?;
        layer_order.push(layer_id);
        stack.extend(node.children.iter().rev().copied());
    }
    let mut ordered_document = project.document.clone();
    ordered_document.objects.clear();
    for object in &project.document.objects {
        if !project.object_layers.contains_key(&object.id) {
            ordered_document.objects.push(object.clone());
        }
    }
    for layer_id in layer_order {
        let (visible, _locked, opacity) = project
            .layers
            .effective_state(layer_id)
            .ok_or(ProjectRenderError::InvalidProject)?;
        if let Some(object_ids) = objects_by_layer.get(&layer_id) {
            for object_id in object_ids {
                let source = project
                    .document
                    .get(*object_id)
                    .ok_or(ProjectRenderError::InvalidProject)?;
                let mut object = source.clone();
                object.visible &= visible;
                object.opacity *= opacity;
                ordered_document.objects.push(object);
            }
        }
    }
    Ok(ordered_document)
}

/// Render project objects one at a time and use WebGPU for per-object drop shadows.
/// All unsupported combinations and GPU failures use the deterministic CPU renderer.
#[cfg(feature = "wgpu-backend")]
pub fn render_project_with_gpu_shadows(
    project: &ProjectArchive,
    options: &RenderOptions,
    gpu: &crate::gpu_shadow::GpuShadowCompositor,
) -> Result<RenderTarget, ProjectRenderError> {
    use crate::{colour::Rgba, render_advanced::BlendMode};

    // Non-normal blending depends on the accumulated backdrop. Keep the full CPU
    // reference path for now rather than changing its compositing semantics.
    if options
        .object_blend_modes
        .values()
        .any(|mode| *mode != BlendMode::Normal)
    {
        return render_project(project, options);
    }
    let ordered = ordered_project_document(project)?;
    let mut output = RenderTarget::new(ordered.width, ordered.height, options.background)
        .ok_or(ProjectRenderError::InvalidOutput)?;

    for object in &ordered.objects {
        if !object.visible || object.opacity <= 0.0 {
            continue;
        }
        let mut isolated = ordered.clone();
        isolated.objects.clear();
        isolated.objects.push(object.clone());
        let mut isolated_options = options.clone();
        isolated_options.background = Rgba {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.0,
        };
        isolated_options.bezier_paths.clear();
        isolated_options.object_shadows.remove(&object.id);

        let source =
            render_document(&isolated, &isolated_options).map_err(ProjectRenderError::Render)?;
        if let Some(shadow) = options.object_shadows.get(&object.id).copied() {
            match gpu.render_drop_shadow(&source, &output, shadow) {
                Ok(composited) => output = composited,
                Err(_) => {
                    let mut cpu_options = options.clone();
                    cpu_options.background = Rgba {
                        r: 0.0,
                        g: 0.0,
                        b: 0.0,
                        a: 0.0,
                    };
                    cpu_options.bezier_paths.clear();
                    let cpu_layer = render_document(&isolated, &cpu_options)
                        .map_err(ProjectRenderError::Render)?;
                    if !output.composite_over(&cpu_layer) {
                        return Err(ProjectRenderError::InvalidOutput);
                    }
                }
            }
        } else if !output.composite_over(&source) {
            return Err(ProjectRenderError::InvalidOutput);
        }
    }

    if !options.bezier_paths.is_empty() {
        let empty = Document::new(ordered.width, ordered.height)
            .ok_or(ProjectRenderError::InvalidOutput)?;
        let mut path_options = options.clone();
        path_options.background = Rgba {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.0,
        };
        path_options.object_shadows.clear();
        path_options.object_blurs.clear();
        path_options.object_blend_modes.clear();
        let paths = render_document(&empty, &path_options).map_err(ProjectRenderError::Render)?;
        if !output.composite_over(&paths) {
            return Err(ProjectRenderError::InvalidOutput);
        }
    }
    Ok(output)
}

/// Render each object into an isolated transparent layer, then use the GPU
/// compositor for backdrop-aware blend modes. Blur and shadow generation remain
/// on the CPU reference path, while normal source-over composition stays local.
#[cfg(feature = "wgpu-backend")]
pub fn render_project_with_gpu_blends(
    project: &ProjectArchive,
    options: &RenderOptions,
    gpu: &crate::gpu_blend::GpuBlendCompositor,
) -> Result<RenderTarget, ProjectRenderError> {
    use crate::render_advanced::BlendMode;

    let ordered = ordered_project_document(project)?;
    let mut output = RenderTarget::new(ordered.width, ordered.height, options.background)
        .ok_or(ProjectRenderError::InvalidOutput)?;

    for object in &ordered.objects {
        if !object.visible || object.opacity <= 0.0 {
            continue;
        }

        let mut isolated = ordered.clone();
        isolated.objects.clear();
        isolated.objects.push(object.clone());
        let mut isolated_options = options.clone();
        isolated_options.background = crate::colour::Rgba {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.0,
        };
        isolated_options.bezier_paths.clear();
        isolated_options.object_blend_modes.remove(&object.id);

        let source =
            render_document(&isolated, &isolated_options).map_err(ProjectRenderError::Render)?;
        let mode = options
            .object_blend_modes
            .get(&object.id)
            .copied()
            .unwrap_or(BlendMode::Normal);

        if mode == BlendMode::Normal {
            if !output.composite_over(&source) {
                return Err(ProjectRenderError::InvalidOutput);
            }
            continue;
        }

        let gpu_mode = match mode {
            BlendMode::Normal => crate::gpu_blend::GpuBlendMode::Normal,
            BlendMode::Multiply => crate::gpu_blend::GpuBlendMode::Multiply,
            BlendMode::Screen => crate::gpu_blend::GpuBlendMode::Screen,
            BlendMode::Overlay => crate::gpu_blend::GpuBlendMode::Overlay,
            BlendMode::Darken => crate::gpu_blend::GpuBlendMode::Darken,
            BlendMode::Lighten => crate::gpu_blend::GpuBlendMode::Lighten,
            BlendMode::Difference => crate::gpu_blend::GpuBlendMode::Difference,
        };

        match gpu.blend_render_targets(&source, &output, gpu_mode) {
            Ok(composited) => output = composited,
            Err(_) => {
                // GPU failure must not change the result: use the full CPU reference.
                return render_project(project, options);
            }
        }
    }

    if !options.bezier_paths.is_empty() {
        let empty = Document::new(ordered.width, ordered.height)
            .ok_or(ProjectRenderError::InvalidOutput)?;
        let mut path_options = options.clone();
        path_options.background = crate::colour::Rgba {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.0,
        };
        path_options.object_shadows.clear();
        path_options.object_blurs.clear();
        path_options.object_blend_modes.clear();
        let paths = render_document(&empty, &path_options).map_err(ProjectRenderError::Render)?;
        if !output.composite_over(&paths) {
            return Err(ProjectRenderError::InvalidOutput);
        }
    }
    Ok(output)
}

/// Render isolated objects and apply their Gaussian blur through WebGPU.
/// Shadows and non-normal blend modes retain the CPU reference path; any GPU
/// failure falls back to a complete CPU render rather than returning partial output.
#[cfg(feature = "wgpu-backend")]
pub fn render_project_with_gpu_blurs(
    project: &ProjectArchive,
    options: &RenderOptions,
    gpu: &crate::gpu_blur::GpuBlurCompositor,
) -> Result<RenderTarget, ProjectRenderError> {
    use crate::render_advanced::BlendMode;

    if options
        .object_blend_modes
        .values()
        .any(|mode| *mode != BlendMode::Normal)
    {
        return render_project(project, options);
    }

    let ordered = ordered_project_document(project)?;
    let mut output = RenderTarget::new(ordered.width, ordered.height, options.background)
        .ok_or(ProjectRenderError::InvalidOutput)?;

    for object in &ordered.objects {
        if !object.visible || object.opacity <= 0.0 {
            continue;
        }

        let mut isolated = ordered.clone();
        isolated.objects.clear();
        isolated.objects.push(object.clone());
        let mut isolated_options = options.clone();
        isolated_options.background = crate::colour::Rgba {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.0,
        };
        isolated_options.bezier_paths.clear();
        isolated_options.object_blurs.remove(&object.id);
        isolated_options.object_blend_modes.remove(&object.id);

        let source =
            render_document(&isolated, &isolated_options).map_err(ProjectRenderError::Render)?;
        let sigma = options.object_blurs.get(&object.id).copied().unwrap_or(0.0);
        let layer = if sigma > 0.05 {
            match gpu.blur_render_target(&source, sigma) {
                Ok(blurred) => blurred,
                Err(_) => return render_project(project, options),
            }
        } else {
            source
        };
        if !output.composite_over(&layer) {
            return Err(ProjectRenderError::InvalidOutput);
        }
    }

    if !options.bezier_paths.is_empty() {
        let empty = Document::new(ordered.width, ordered.height)
            .ok_or(ProjectRenderError::InvalidOutput)?;
        let mut path_options = options.clone();
        path_options.background = crate::colour::Rgba {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.0,
        };
        path_options.object_shadows.clear();
        path_options.object_blurs.clear();
        path_options.object_blend_modes.clear();
        let paths = render_document(&empty, &path_options).map_err(ProjectRenderError::Render)?;
        if !output.composite_over(&paths) {
            return Err(ProjectRenderError::InvalidOutput);
        }
    }
    Ok(output)
}

/// Render a project through one coordinated WebGPU effects pipeline.
///
/// Each object is rasterized once into an isolated transparent layer. Effects are
/// applied in a deterministic order (blur, shadow, then blend against the accumulated
/// backdrop). SVG/vector assets remain the responsibility of `asset_render`, which
/// can composite them onto this result. If any GPU operation fails, the complete CPU
/// reference render is returned; partial GPU output is never exposed.
#[cfg(feature = "wgpu-backend")]
pub fn render_project_with_gpu_effects(
    project: &ProjectArchive,
    options: &RenderOptions,
    blur_gpu: &crate::gpu_blur::GpuBlurCompositor,
    shadow_gpu: &crate::gpu_shadow::GpuShadowCompositor,
    blend_gpu: &crate::gpu_blend::GpuBlendCompositor,
) -> Result<RenderTarget, ProjectRenderError> {
    use crate::{colour::Rgba, render::Pixel, render_advanced::BlendMode};

    let ordered = ordered_project_document(project)?;
    let transparent = Rgba {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.0,
    };
    let mut output = RenderTarget::new(ordered.width, ordered.height, options.background)
        .ok_or(ProjectRenderError::InvalidOutput)?;

    for object in &ordered.objects {
        if !object.visible || object.opacity <= 0.0 {
            continue;
        }
        let mut isolated = ordered.clone();
        isolated.objects.clear();
        isolated.objects.push(object.clone());
        let mut isolated_options = options.clone();
        isolated_options.background = transparent;
        isolated_options.bezier_paths.clear();
        isolated_options.object_blurs.clear();
        isolated_options.object_shadows.clear();
        isolated_options.object_blend_modes.clear();
        let source =
            render_document(&isolated, &isolated_options).map_err(ProjectRenderError::Render)?;

        let sigma = options.object_blurs.get(&object.id).copied().unwrap_or(0.0);
        let mut layer = if sigma > 0.05 {
            match blur_gpu.blur_render_target(&source, sigma) {
                Ok(value) => value,
                Err(_) => return render_project(project, options),
            }
        } else {
            source
        };

        if let Some(shadow) = options.object_shadows.get(&object.id).copied() {
            let empty = RenderTarget::from_pixels(
                ordered.width,
                ordered.height,
                vec![
                    Pixel::TRANSPARENT;
                    (ordered.width as usize)
                        .checked_mul(ordered.height as usize)
                        .ok_or(ProjectRenderError::InvalidOutput)?
                ],
            )
            .ok_or(ProjectRenderError::InvalidOutput)?;
            layer = match shadow_gpu.render_drop_shadow(&layer, &empty, shadow) {
                Ok(value) => value,
                Err(_) => return render_project(project, options),
            };
        }

        let mode = options
            .object_blend_modes
            .get(&object.id)
            .copied()
            .unwrap_or(BlendMode::Normal);
        if mode == BlendMode::Normal {
            if !output.composite_over(&layer) {
                return Err(ProjectRenderError::InvalidOutput);
            }
        } else {
            let gpu_mode = match mode {
                BlendMode::Normal => crate::gpu_blend::GpuBlendMode::Normal,
                BlendMode::Multiply => crate::gpu_blend::GpuBlendMode::Multiply,
                BlendMode::Screen => crate::gpu_blend::GpuBlendMode::Screen,
                BlendMode::Overlay => crate::gpu_blend::GpuBlendMode::Overlay,
                BlendMode::Darken => crate::gpu_blend::GpuBlendMode::Darken,
                BlendMode::Lighten => crate::gpu_blend::GpuBlendMode::Lighten,
                BlendMode::Difference => crate::gpu_blend::GpuBlendMode::Difference,
            };
            output = match blend_gpu.blend_render_targets(&layer, &output, gpu_mode) {
                Ok(value) => value,
                Err(_) => return render_project(project, options),
            };
        }
    }

    if !options.bezier_paths.is_empty() {
        let empty = Document::new(ordered.width, ordered.height)
            .ok_or(ProjectRenderError::InvalidOutput)?;
        let mut path_options = options.clone();
        path_options.background = transparent;
        path_options.object_shadows.clear();
        path_options.object_blurs.clear();
        path_options.object_blend_modes.clear();
        let paths = render_document(&empty, &path_options).map_err(ProjectRenderError::Render)?;
        if !output.composite_over(&paths) {
            return Err(ProjectRenderError::InvalidOutput);
        }
    }
    Ok(output)
}

/// Render a project and return tightly packed straight-alpha RGBA bytes.
pub fn render_project_rgba(
    project: &ProjectArchive,
    options: &RenderOptions,
) -> Result<RgbaImage, ProjectRenderError> {
    let target = render_project(project, options)?;
    let capacity = target
        .pixels()
        .len()
        .checked_mul(4)
        .ok_or(ProjectRenderError::InvalidOutput)?;
    let mut pixels = Vec::with_capacity(capacity);
    for pixel in target.pixels() {
        pixels.extend_from_slice(&[pixel.r, pixel.g, pixel.b, pixel.a]);
    }
    RgbaImage::new(target.width as usize, target.height as usize, pixels)
        .ok_or(ProjectRenderError::InvalidOutput)
}

/// Create an empty renderable project document with a minimal resource budget.
///
/// This helper is intentionally small: callers still own layer creation and
/// object assignment, while tests and headless tools can start from one valid
/// project value.
pub fn empty_project(width: u32, height: u32) -> Option<ProjectArchive> {
    Some(ProjectArchive {
        document: Document::new(width, height)?,
        layers: Default::default(),
        object_layers: Default::default(),
        resource_budget_bytes: 1,
        resources: Vec::new(),
        assets: Vec::new(),
        scene: crate::scene::Scene::new(width, height)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        colour::Rgba,
        document_tree::{LayerNode, LayerTree},
        editor::{EditCommand, Geometry, GraphicObject},
        geometry::Rect,
        math::Vec2,
        render::RenderStyle,
    };

    fn colour(r: f64, g: f64, b: f64, a: f64) -> Rgba {
        Rgba { r, g, b, a }
    }

    fn add_layer(tree: &mut LayerTree, id: u64, parent: Option<u64>, opacity: f64, visible: bool) {
        let node = LayerNode {
            id: LayerId(id),
            name: format!("Layer {id}"),
            parent: parent.map(LayerId),
            children: Vec::new(),
            visible,
            locked: false,
            opacity,
        };
        let index = parent
            .and_then(|parent_id| tree.get(LayerId(parent_id)).map(|node| node.children.len()))
            .unwrap_or_else(|| tree.roots().len());
        tree.insert(node, index).unwrap();
    }

    fn project_with_one_shape() -> (ProjectArchive, ObjectId) {
        let mut project = empty_project(8, 8).unwrap();
        let object = GraphicObject::new(
            ObjectId(1),
            "Red square",
            Geometry::Rectangle(
                Rect::from_origin_size(Vec2::new(1.0, 1.0), Vec2::new(5.0, 5.0)).unwrap(),
            ),
        )
        .unwrap();
        project.document.apply(EditCommand::Add(object)).unwrap();
        add_layer(&mut project.layers, 1, None, 0.5, true);
        add_layer(&mut project.layers, 2, Some(1), 0.5, true);
        project.object_layers.insert(ObjectId(1), LayerId(2));
        (project, ObjectId(1))
    }

    #[test]
    fn project_render_applies_inherited_layer_opacity() {
        let (project, object_id) = project_with_one_shape();
        let options = RenderOptions {
            background: colour(1.0, 1.0, 1.0, 1.0),
            default_style: RenderStyle::solid(colour(1.0, 0.0, 0.0, 1.0)),
            ..RenderOptions::default()
        };
        let image = render_project(&project, &options).unwrap();
        let pixel = image.get_pixel(3, 3).unwrap();
        // Parent and child opacity combine to 25%.
        assert!((pixel.r as i16 - 255).abs() <= 1);
        assert!((pixel.g as i16 - 225).abs() <= 2);
        assert!((pixel.b as i16 - 225).abs() <= 2);
        assert!(project.document.get(object_id).unwrap().opacity == 1.0);
    }

    #[test]
    fn hidden_parent_hides_descendant_objects() {
        let (mut project, _) = project_with_one_shape();
        project.layers.set_visibility(LayerId(1), false).unwrap();
        let options = RenderOptions {
            background: colour(1.0, 1.0, 1.0, 1.0),
            ..RenderOptions::default()
        };
        let image = render_project(&project, &options).unwrap();
        assert_eq!(image.get_pixel(3, 3).unwrap().r, 255);
        assert_eq!(image.get_pixel(3, 3).unwrap().g, 255);
    }

    #[test]
    fn layer_order_controls_overlap_stacking() {
        let mut project = empty_project(4, 4).unwrap();
        add_layer(&mut project.layers, 1, None, 1.0, true);
        add_layer(&mut project.layers, 2, None, 1.0, true);
        for id in [1_u64, 2_u64] {
            let object = GraphicObject::new(
                ObjectId(id),
                format!("Object {id}"),
                Geometry::Rectangle(
                    Rect::from_origin_size(Vec2::ZERO, Vec2::new(4.0, 4.0)).unwrap(),
                ),
            )
            .unwrap();
            project.document.apply(EditCommand::Add(object)).unwrap();
        }
        project.object_layers.insert(ObjectId(1), LayerId(1));
        project.object_layers.insert(ObjectId(2), LayerId(2));
        let mut options = RenderOptions {
            background: colour(1.0, 1.0, 1.0, 1.0),
            ..RenderOptions::default()
        };
        options
            .object_styles
            .insert(ObjectId(1), RenderStyle::solid(colour(1.0, 0.0, 0.0, 1.0)));
        options
            .object_styles
            .insert(ObjectId(2), RenderStyle::solid(colour(0.0, 0.0, 1.0, 1.0)));
        let image = render_project(&project, &options).unwrap();
        let pixel = image.get_pixel(1, 1).unwrap();
        assert_eq!(pixel.b, 255);
        assert_eq!(pixel.r, 0);
    }

    #[test]
    fn rgba_output_is_tightly_packed_and_matches_render_target() {
        let (project, _) = project_with_one_shape();
        let options = RenderOptions::default();
        let target = render_project(&project, &options).unwrap();
        let image = render_project_rgba(&project, &options).unwrap();
        assert_eq!(image.width, target.width as usize);
        assert_eq!(image.height, target.height as usize);
        assert_eq!(image.pixels.len(), 8 * 8 * 4);
        assert_eq!(
            image.pixel(3, 3),
            Some([
                target.get_pixel(3, 3).unwrap().r,
                target.get_pixel(3, 3).unwrap().g,
                target.get_pixel(3, 3).unwrap().b,
                target.get_pixel(3, 3).unwrap().a,
            ])
        );
    }

    #[cfg(feature = "wgpu-backend")]
    #[test]
    fn unified_gpu_effect_pipeline_renders_project_with_cpu_safe_fallback() {
        let (project, _) = project_with_one_shape();
        let blur = match crate::gpu_blur::GpuBlurCompositor::new_blocking() {
            Ok(v) => v,
            Err(_) => return,
        };
        let shadow = match crate::gpu_shadow::GpuShadowCompositor::new_blocking() {
            Ok(v) => v,
            Err(_) => return,
        };
        let blend = match crate::gpu_blend::GpuBlendCompositor::new_blocking() {
            Ok(v) => v,
            Err(_) => return,
        };
        let options = RenderOptions {
            background: colour(1.0, 1.0, 1.0, 1.0),
            default_style: RenderStyle::solid(colour(1.0, 0.0, 0.0, 1.0)),
            ..RenderOptions::default()
        };
        let frame =
            render_project_with_gpu_effects(&project, &options, &blur, &shadow, &blend).unwrap();
        assert_eq!((frame.width, frame.height), (8, 8));
        assert!(frame.get_pixel(3, 3).unwrap().a > 0);
    }

    #[test]
    fn rejects_dangling_object_to_layer_assignment() {
        let (mut project, _) = project_with_one_shape();
        project.object_layers.insert(ObjectId(99), LayerId(2));
        assert_eq!(
            render_project(&project, &RenderOptions::default()),
            Err(ProjectRenderError::InvalidProject)
        );
    }
}
