//! Colour and painting operations domain-engine foundation.
//!
//! This engine owns the future executable operations in its domain. The
//! foundation layer is established before any individual tool is assigned.
use super::{EngineDescriptor, EngineMaturity};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HarmonyKind {
    Complementary,
    Triadic,
    Analogous,
    SplitComplementary,
}

pub struct ColourPaintingEngine;

impl super::DomainEngine for ColourPaintingEngine {
    fn descriptor(&self) -> &'static EngineDescriptor {
        &DEFINITION
    }
}

pub const DEFINITION: EngineDescriptor = EngineDescriptor {
    id: "colour_painting",
    name: "Colour and painting operations",
    roadmap_category: "colour_painting",
    operation_capacity: 12,
    maturity: EngineMaturity::FoundationPartial,
    foundation_modules: &["colour", "colour_science", "colour_difference"],
};

impl ColourPaintingEngine {
    pub fn generate_harmony(
        &self,
        colour: crate::colour::Rgb,
        kind: HarmonyKind,
    ) -> Option<Vec<crate::colour::Rgb>> {
        if ![colour.r, colour.g, colour.b]
            .iter()
            .all(|v| v.is_finite() && (0.0..=1.0).contains(v))
        {
            return None;
        }
        let hsl = colour.to_hsl();
        let offsets: &[f64] = match kind {
            HarmonyKind::Complementary => &[0.0, 180.0],
            HarmonyKind::Triadic => &[0.0, 120.0, 240.0],
            HarmonyKind::Analogous => &[0.0, 30.0, 330.0],
            HarmonyKind::SplitComplementary => &[0.0, 150.0, 210.0],
        };
        offsets
            .iter()
            .map(|offset| {
                crate::colour::Hsl {
                    h: hsl.h + offset,
                    s: hsl.s,
                    l: hsl.l,
                }
                .to_rgb()
            })
            .collect()
    }
    pub fn difference_76(&self, a: crate::colour::Lab, b: crate::colour::Lab) -> f64 {
        crate::colour_science::delta_e_76(a, b)
    }
    pub fn xyz_to_linear_srgb(&self, xyz: crate::colour::Xyz) -> Option<crate::colour::Rgb> {
        if !xyz.x.is_finite() || !xyz.y.is_finite() || !xyz.z.is_finite() {
            return None;
        }
        Some(crate::colour_science::xyz_to_linear_srgb(xyz))
    }
    pub fn difference_2000(&self, a: crate::colour::Lab, b: crate::colour::Lab) -> Option<f64> {
        crate::colour_difference::delta_e_2000(a, b)
    }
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
}

#[cfg(test)]
mod engine_tests {
    use super::*;
    use crate::colour::{Lab, Rgba};
    #[test]
    fn generates_valid_harmony_palettes() {
        let base = crate::colour::Rgb::new(1.0, 0.0, 0.0).unwrap();
        let palette = ColourPaintingEngine
            .generate_harmony(base, HarmonyKind::Triadic)
            .unwrap();
        assert_eq!(palette.len(), 3);
        assert!(palette
            .iter()
            .all(|colour| crate::colour::Rgb::new(colour.r, colour.g, colour.b).is_some()));
    }
    #[test]
    fn colour_engine_uses_perceptual_difference_and_blending() {
        let lab = Lab {
            l: 50.0,
            a: 2.0,
            b: -3.0,
        };
        assert_eq!(ColourPaintingEngine.difference_76(lab, lab), 0.0);
        assert_eq!(ColourPaintingEngine.difference_2000(lab, lab), Some(0.0));
        let a = Rgba {
            r: 1.0,
            g: 0.0,
            b: 0.0,
            a: 1.0,
        };
        let b = Rgba {
            r: 0.0,
            g: 0.0,
            b: 1.0,
            a: 1.0,
        };
        assert!(ColourPaintingEngine
            .blend_pixel(a, b, crate::render_advanced::BlendMode::Multiply)
            .is_some());
    }
}
