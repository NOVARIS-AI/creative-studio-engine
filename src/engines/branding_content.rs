//! Branding and content operations domain-engine foundation.
//!
//! This engine owns the future executable operations in its domain. The
//! foundation layer is established before any individual tool is assigned.
use super::{EngineDescriptor, EngineMaturity};

pub struct BrandingContentEngine;

impl super::DomainEngine for BrandingContentEngine {
    fn descriptor(&self) -> &'static EngineDescriptor {
        &DEFINITION
    }
}

pub const DEFINITION: EngineDescriptor = EngineDescriptor {
    id: "branding_content",
    name: "Branding and content operations",
    roadmap_category: "branding_content",
    operation_capacity: 8,
    maturity: EngineMaturity::FoundationPartial,
    foundation_modules: &[
        "colour_science",
        "typography_math",
        "text_layout",
        "svg_export",
    ],
};

#[derive(Debug, Clone, PartialEq)]
pub struct BrandPalette {
    pub name: String,
    pub colours: Vec<crate::colour::Rgba>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrandValidationError {
    EmptyName,
    InvalidPaletteSize,
    InvalidColour,
}

impl BrandingContentEngine {
    pub fn validate_palette(&self, palette: &BrandPalette) -> Result<(), BrandValidationError> {
        if palette.name.trim().is_empty() {
            return Err(BrandValidationError::EmptyName);
        }
        if !(2..=64).contains(&palette.colours.len()) {
            return Err(BrandValidationError::InvalidPaletteSize);
        }
        if palette
            .colours
            .iter()
            .any(|colour| !crate::render_advanced::valid_color(*colour))
        {
            return Err(BrandValidationError::InvalidColour);
        }
        Ok(())
    }
    pub fn contrast_ratio(
        &self,
        foreground: crate::colour::Rgba,
        background: crate::colour::Rgba,
    ) -> Option<f64> {
        if !crate::render_advanced::valid_color(foreground)
            || !crate::render_advanced::valid_color(background)
        {
            return None;
        }
        let luminance = |c: crate::colour::Rgba| {
            let linear = crate::colour::Rgb {
                r: c.r,
                g: c.g,
                b: c.b,
            }
            .to_linear();
            0.2126 * linear.r + 0.7152 * linear.g + 0.0722 * linear.b
        };
        let (a, b) = (luminance(foreground), luminance(background));
        Some((a.max(b) + 0.05) / (a.min(b) + 0.05))
    }
}

#[cfg(test)]
mod engine_tests {
    use super::*;
    use crate::colour::Rgba;
    #[test]
    fn brand_palette_and_contrast_are_validated() {
        let black = Rgba {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 1.0,
        };
        let white = Rgba {
            r: 1.0,
            g: 1.0,
            b: 1.0,
            a: 1.0,
        };
        let palette = BrandPalette {
            name: "Core".into(),
            colours: vec![black, white],
        };
        assert!(BrandingContentEngine.validate_palette(&palette).is_ok());
        assert!((BrandingContentEngine.contrast_ratio(black, white).unwrap() - 21.0).abs() < 1e-9);
    }
}
