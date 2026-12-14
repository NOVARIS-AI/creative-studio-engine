//! Accessibility and quality control domain-engine foundation.
//!
//! This engine owns the future executable operations in its domain. The
//! foundation layer is established before any individual tool is assigned.
use super::{EngineDescriptor, EngineMaturity};

pub struct AccessibilityQualityEngine;

impl super::DomainEngine for AccessibilityQualityEngine {
    fn descriptor(&self) -> &'static EngineDescriptor {
        &DEFINITION
    }
}

pub const DEFINITION: EngineDescriptor = EngineDescriptor {
    id: "accessibility_quality",
    name: "Accessibility and quality control",
    roadmap_category: "accessibility_quality",
    operation_capacity: 8,
    maturity: EngineMaturity::FoundationPartial,
    foundation_modules: &["geometry_robust", "colour_difference", "document_history"],
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContrastLevel {
    Fail,
    AaLarge,
    AaNormal,
    AaaLarge,
    AaaNormal,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContrastAudit {
    pub ratio: f64,
    pub level: ContrastLevel,
}

impl AccessibilityQualityEngine {
    pub fn contrast_audit(
        &self,
        foreground: crate::colour::Rgba,
        background: crate::colour::Rgba,
        large_text: bool,
    ) -> Option<ContrastAudit> {
        if !crate::render_advanced::valid_color(foreground)
            || !crate::render_advanced::valid_color(background)
        {
            return None;
        }
        let luminance = |c: crate::colour::Rgba| {
            let c = crate::colour::Rgb {
                r: c.r,
                g: c.g,
                b: c.b,
            }
            .to_linear();
            0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b
        };
        let (a, b) = (luminance(foreground), luminance(background));
        let ratio = (a.max(b) + 0.05) / (a.min(b) + 0.05);
        let level = if ratio >= 7.0 {
            ContrastLevel::AaaNormal
        } else if ratio >= 4.5 {
            if large_text {
                ContrastLevel::AaaLarge
            } else {
                ContrastLevel::AaNormal
            }
        } else if ratio >= 3.0 && large_text {
            ContrastLevel::AaLarge
        } else {
            ContrastLevel::Fail
        };
        Some(ContrastAudit { ratio, level })
    }
    pub fn find_off_canvas_objects(
        &self,
        document: &crate::editor::Document,
    ) -> Vec<crate::editor::ObjectId> {
        let canvas = crate::geometry::Rect::from_origin_size(
            crate::math::Vec2::ZERO,
            crate::math::Vec2::new(document.width as f64, document.height as f64),
        )
        .expect("non-zero document dimensions define a valid canvas");
        document
            .objects
            .iter()
            .filter_map(|object| {
                let bounds = object.world_bounds()?;
                (!bounds.intersects(canvas)).then_some(object.id)
            })
            .collect()
    }

    pub fn find_overflow_objects(
        &self,
        document: &crate::editor::Document,
    ) -> Vec<crate::editor::ObjectId> {
        let canvas = crate::geometry::Rect::from_origin_size(
            crate::math::Vec2::ZERO,
            crate::math::Vec2::new(document.width as f64, document.height as f64),
        )
        .expect("non-zero document dimensions define a valid canvas");
        document
            .objects
            .iter()
            .filter_map(|object| {
                let bounds = object.world_bounds()?;
                (bounds.min.x < canvas.min.x
                    || bounds.min.y < canvas.min.y
                    || bounds.max.x > canvas.max.x
                    || bounds.max.y > canvas.max.y)
                    .then_some(object.id)
            })
            .collect()
    }

    pub fn has_alt_text(&self, alt_text: Option<&str>) -> bool {
        alt_text.is_some_and(|text| !text.trim().is_empty() && text.len() <= 2_000)
    }
}

#[cfg(test)]
mod engine_tests {
    use super::*;
    use crate::colour::Rgba;
    #[test]
    fn accessibility_engine_audits_contrast_and_alt_text() {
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
        assert_eq!(
            AccessibilityQualityEngine
                .contrast_audit(black, white, false)
                .unwrap()
                .level,
            ContrastLevel::AaaNormal
        );
        assert!(AccessibilityQualityEngine.has_alt_text(Some("A mountain landscape")));
        assert!(!AccessibilityQualityEngine.has_alt_text(Some(" ")));
    }
}
