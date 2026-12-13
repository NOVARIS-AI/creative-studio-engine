//! Effects and compositing domain-engine foundation.
//!
//! This engine owns the future executable operations in its domain. The
//! foundation layer is established before any individual tool is assigned.
use super::{EngineDescriptor, EngineMaturity};

pub struct EffectsCompositingEngine;

impl super::DomainEngine for EffectsCompositingEngine {
    fn descriptor(&self) -> &'static EngineDescriptor {
        &DEFINITION
    }
}

pub const DEFINITION: EngineDescriptor = EngineDescriptor {
    id: "effects_compositing",
    name: "Effects and compositing",
    roadmap_category: "effects_compositing",
    operation_capacity: 14,
    maturity: EngineMaturity::FoundationPartial,
    foundation_modules: &[
        "render",
        "render_advanced",
        "gpu_compute",
        "gpu_blend",
        "gpu_shadow",
    ],
};

impl EffectsCompositingEngine {
    pub fn blend_pixel(
        &self,
        source: crate::colour::Rgba,
        destination: crate::colour::Rgba,
        mode: crate::render_advanced::BlendMode,
    ) -> Option<crate::colour::Rgba> {
        if !crate::render_advanced::valid_color(source)
            || !crate::render_advanced::valid_color(destination)
        {
            return None;
        }
        Some(crate::render_advanced::blend(source, destination, mode))
    }
    pub fn validate_shadow(&self, shadow: crate::render_advanced::ShadowStyle) -> bool {
        shadow.validate()
    }
    pub fn validate_stroke(&self, stroke: crate::render_advanced::StrokeStyle) -> bool {
        stroke.validate()
    }
}

#[cfg(test)]
mod engine_tests {
    use super::*;
    use crate::colour::Rgba;
    #[test]
    fn compositor_validates_inputs_before_blending() {
        let fg = Rgba {
            r: 0.8,
            g: 0.2,
            b: 0.1,
            a: 1.0,
        };
        let bg = Rgba {
            r: 0.1,
            g: 0.2,
            b: 0.8,
            a: 1.0,
        };
        assert!(EffectsCompositingEngine
            .blend_pixel(fg, bg, crate::render_advanced::BlendMode::Screen)
            .is_some());
        let invalid = Rgba { r: f64::NAN, ..fg };
        assert!(EffectsCompositingEngine
            .blend_pixel(invalid, bg, crate::render_advanced::BlendMode::Normal)
            .is_none());
    }
}
