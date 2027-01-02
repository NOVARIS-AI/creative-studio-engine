//! Illustration and brushes domain-engine foundation.
//!
//! This engine owns the future executable operations in its domain. The
//! foundation layer is established before any individual tool is assigned.
use super::{EngineDescriptor, EngineMaturity};

pub struct IllustrationBrushesEngine;

impl super::DomainEngine for IllustrationBrushesEngine {
    fn descriptor(&self) -> &'static EngineDescriptor {
        &DEFINITION
    }
}

pub const DEFINITION: EngineDescriptor = EngineDescriptor {
    id: "illustration_brushes",
    name: "Illustration and brushes",
    roadmap_category: "illustration_brushes",
    operation_capacity: 10,
    maturity: EngineMaturity::FoundationPartial,
    foundation_modules: &["vector_path", "adaptive_stroke", "render_advanced"],
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StrokeHitTestOptions {
    pub closed: bool,
    pub width: f64,
    pub cap: crate::render_advanced::StrokeCap,
    pub join: crate::render_advanced::StrokeJoin,
    pub miter_limit: f64,
}

impl IllustrationBrushesEngine {
    pub fn flatten_stroke(
        &self,
        path: &crate::render_advanced::BezierPath,
        tolerance: f64,
        max_depth: u8,
    ) -> Option<Vec<crate::math::Vec2>> {
        if !path.validate()
            || !tolerance.is_finite()
            || tolerance <= 0.0
            || max_depth == 0
            || max_depth > 16
        {
            return None;
        }
        Some(crate::adaptive_stroke::flatten_path(
            path, tolerance, max_depth,
        ))
    }

    pub fn hit_test_stroke(
        &self,
        point: crate::math::Vec2,
        points: &[crate::math::Vec2],
        options: StrokeHitTestOptions,
    ) -> bool {
        crate::adaptive_stroke::stroke_contains(
            point,
            points,
            options.closed,
            options.width,
            options.cap,
            options.join,
            options.miter_limit,
        )
    }
}

#[cfg(test)]
mod engine_tests {
    use super::*;
    use crate::{
        colour::Rgba,
        geometry::CubicBezier,
        math::{Mat3, Vec2},
        render_advanced::{BezierPath, StrokeStyle},
    };
    #[test]
    fn brush_engine_flattens_valid_paths_and_tests_strokes() {
        let path = BezierPath {
            segments: vec![CubicBezier::new(
                Vec2::ZERO,
                Vec2::new(0.0, 4.0),
                Vec2::new(4.0, 4.0),
                Vec2::new(4.0, 0.0),
            )],
            transform: Mat3::IDENTITY,
            closed: false,
            stroke: StrokeStyle::new(
                Rgba {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                    a: 1.0,
                },
                2.0,
            ),
        };
        let points = IllustrationBrushesEngine
            .flatten_stroke(&path, 0.1, 12)
            .unwrap();
        assert!(points.len() > 2);
        assert!(IllustrationBrushesEngine.hit_test_stroke(
            Vec2::new(2.0, 1.5),
            &[Vec2::ZERO, Vec2::new(4.0, 0.0)],
            StrokeHitTestOptions {
                closed: false,
                width: 4.0,
                cap: crate::render_advanced::StrokeCap::Round,
                join: crate::render_advanced::StrokeJoin::Round,
                miter_limit: 4.0,
            },
        ));
    }
}
