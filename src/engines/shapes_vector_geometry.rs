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

    /// Construct a rectangle from a finite origin and non-negative dimensions.
    pub fn create_rectangle(
        &self,
        origin: crate::math::Vec2,
        size: crate::math::Vec2,
    ) -> Option<crate::editor::Geometry> {
        crate::geometry::Rect::from_origin_size(origin, size)
            .map(crate::editor::Geometry::Rectangle)
    }

    /// Construct an ellipse using its axis-aligned bounding rectangle.
    pub fn create_ellipse(
        &self,
        origin: crate::math::Vec2,
        size: crate::math::Vec2,
    ) -> Option<crate::editor::Geometry> {
        crate::geometry::Rect::from_origin_size(origin, size)
            .filter(|bounds| bounds.width() > 0.0 && bounds.height() > 0.0)
            .map(crate::editor::Geometry::Ellipse)
    }

    /// Construct a simple polygon after rejecting non-finite or degenerate input.
    pub fn create_polygon(&self, points: &[crate::math::Vec2]) -> Option<crate::editor::Geometry> {
        if points.len() < 3 || points.iter().any(|point| !point.is_finite()) {
            return None;
        }
        let area_twice: f64 = (0..points.len())
            .map(|index| points[index].cross(points[(index + 1) % points.len()]))
            .sum();
        if !area_twice.is_finite() || area_twice.abs() <= f64::EPSILON {
            return None;
        }
        crate::advanced_geometry::triangulate_simple(points)?;
        Some(crate::editor::Geometry::Polygon(points.to_vec()))
    }

    /// Construct an alternating-radius star polygon with a bounded point count.
    pub fn create_star(
        &self,
        centre: crate::math::Vec2,
        outer_radius: f64,
        inner_radius: f64,
        points: usize,
        rotation: f64,
    ) -> Option<crate::editor::Geometry> {
        if !centre.is_finite()
            || !outer_radius.is_finite()
            || !inner_radius.is_finite()
            || !rotation.is_finite()
            || outer_radius <= 0.0
            || inner_radius <= 0.0
            || inner_radius >= outer_radius
            || !(3..=128).contains(&points)
        {
            return None;
        }
        let vertices = (0..points * 2)
            .map(|index| {
                let radius = if index % 2 == 0 {
                    outer_radius
                } else {
                    inner_radius
                };
                let angle = rotation + index as f64 * core::f64::consts::PI / points as f64
                    - core::f64::consts::FRAC_PI_2;
                centre + crate::math::Vec2::new(angle.cos(), angle.sin()) * radius
            })
            .collect::<Vec<_>>();
        self.create_polygon(&vertices)
    }

    /// Return a finite two-point line segment. It remains a path primitive,
    /// rather than being misrepresented as a closed polygon geometry.
    pub fn create_line(
        &self,
        start: crate::math::Vec2,
        end: crate::math::Vec2,
    ) -> Option<[crate::math::Vec2; 2]> {
        (start.is_finite() && end.is_finite() && start.distance(end) > f64::EPSILON)
            .then_some([start, end])
    }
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
    #[test]
    fn shape_constructors_validate_dimensions_and_geometry() {
        let engine = ShapesVectorGeometryEngine;
        assert!(matches!(
            engine.create_rectangle(Vec2::ZERO, Vec2::new(10.0, 8.0)),
            Some(crate::editor::Geometry::Rectangle(_))
        ));
        assert!(engine
            .create_ellipse(Vec2::ZERO, Vec2::new(0.0, 8.0))
            .is_none());
        assert!(matches!(
            engine.create_star(Vec2::ZERO, 10.0, 4.0, 5, 0.0),
            Some(crate::editor::Geometry::Polygon(ref points)) if points.len() == 10
        ));
        assert!(engine
            .create_polygon(&[Vec2::ZERO, Vec2::new(1.0, 1.0), Vec2::new(2.0, 2.0)])
            .is_none());
        assert_eq!(
            engine.create_line(Vec2::ZERO, Vec2::new(1.0, 0.0)),
            Some([Vec2::ZERO, Vec2::new(1.0, 0.0)])
        );
    }
}
