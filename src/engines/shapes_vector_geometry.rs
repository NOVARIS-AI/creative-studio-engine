//! Shapes and vector geometry domain-engine foundation.
//!
//! This engine owns the future executable operations in its domain. The
//! foundation layer is established before any individual tool is assigned.
use super::{EngineDescriptor, EngineMaturity};

pub struct ShapesVectorGeometryEngine;

impl super::DomainEngine for ShapesVectorGeometryEngine {
    fn descriptor(&self) -> &'static EngineDescriptor {
        &DEFINITION
    }
}

pub const DEFINITION: EngineDescriptor = EngineDescriptor {
    id: "shapes_vector_geometry",
    name: "Shapes and vector geometry",
    roadmap_category: "shapes_vector_geometry",
    operation_capacity: 16,
    maturity: EngineMaturity::FoundationPartial,
    foundation_modules: &[
        "geometry",
        "advanced_geometry",
        "geometry_robust",
        "polygon",
    ],
};

impl ShapesVectorGeometryEngine {
    pub fn convex_hull(&self, points: &[crate::math::Vec2]) -> Option<Vec<crate::math::Vec2>> {
        crate::advanced_geometry::convex_hull(points)
    }
    pub fn triangulate(&self, polygon: &[crate::math::Vec2]) -> Option<Vec<[usize; 3]>> {
        crate::advanced_geometry::triangulate_simple(polygon)
    }
    pub fn clip_convex(
        &self,
        subject: &[crate::math::Vec2],
        clip: &[crate::math::Vec2],
    ) -> Option<Vec<crate::math::Vec2>> {
        crate::advanced_geometry::clip_convex(subject, clip)
    }
}

#[cfg(test)]
mod engine_tests {
    use super::*;
    use crate::math::Vec2;
    #[test]
    fn geometry_engine_exposes_validated_polygon_operations() {
        let polygon = [
            Vec2::ZERO,
            Vec2::new(4.0, 0.0),
            Vec2::new(4.0, 4.0),
            Vec2::new(0.0, 4.0),
        ];
        assert_eq!(
            ShapesVectorGeometryEngine
                .triangulate(&polygon)
                .unwrap()
                .len(),
            2
        );
        assert_eq!(
            ShapesVectorGeometryEngine
                .convex_hull(&polygon)
                .unwrap()
                .len(),
            4
        );
    }
}
