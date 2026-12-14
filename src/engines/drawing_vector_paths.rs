//! Drawing and vector paths domain-engine foundation.
//!
//! This engine owns the future executable operations in its domain. The
//! foundation layer is established before any individual tool is assigned.
use super::{EngineDescriptor, EngineMaturity};
use crate::math::Vec2;
use crate::vector_path::{PathCommand, PathError, VectorPath};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PathMetrics { pub length: f64, pub point_count: usize, pub min: Vec2, pub max: Vec2 }

pub struct DrawingVectorPathsEngine;

impl super::DomainEngine for DrawingVectorPathsEngine {
    fn descriptor(&self) -> &'static EngineDescriptor {
        &DEFINITION
    }
}

pub const DEFINITION: EngineDescriptor = EngineDescriptor {
    id: "drawing_vector_paths",
    name: "Drawing and vector paths",
    roadmap_category: "drawing_vector_paths",
    operation_capacity: 12,
    maturity: EngineMaturity::FoundationAvailable,
    foundation_modules: &["vector_path", "curves", "adaptive_stroke"],
};

impl DrawingVectorPathsEngine {
    pub fn close_path(&self, path: &VectorPath) -> Result<VectorPath, PathError> {
        path.validate()?;
        if path.commands.is_empty() { return Err(PathError::MissingMove); }
        let mut output = path.clone();
        let mut open = false;
        for command in &output.commands {
            match command { PathCommand::MoveTo(_) => open = true, PathCommand::Close => open = false, _ => {} }
        }
        if !open { return Err(PathError::MissingMove); }
        output.commands.push(PathCommand::Close);
        Ok(output)
    }
    pub fn measure_path(&self, path: &VectorPath, tolerance: f64, max_depth: u8) -> Result<PathMetrics, PathError> {
        let contours = path.flatten(tolerance, max_depth)?;
        let mut points = contours.iter().flatten().copied();
        let first = points.next().ok_or(PathError::MissingMove)?;
        let (mut min, mut max) = (first, first);
        let mut point_count = 1usize;
        for point in points {
            min.x = min.x.min(point.x); min.y = min.y.min(point.y);
            max.x = max.x.max(point.x); max.y = max.y.max(point.y);
            point_count += 1;
        }
        let length = contours.iter().map(|contour| contour.windows(2).map(|pair| pair[0].distance(pair[1])).sum::<f64>()).sum();
        Ok(PathMetrics { length, point_count, min, max })
    }
    pub fn flatten(
        &self,
        path: &crate::vector_path::VectorPath,
        tolerance: f64,
        max_depth: u8,
    ) -> Result<Vec<Vec<crate::math::Vec2>>, crate::vector_path::PathError> {
        path.flatten(tolerance, max_depth)
    }
    pub fn validate(
        &self,
        path: &crate::vector_path::VectorPath,
    ) -> Result<(), crate::vector_path::PathError> {
        path.validate()
    }
}

#[cfg(test)]
mod engine_tests {
    use super::*;
    use crate::{ math::Vec2, vector_path::{PathCommand, VectorPath} };
    #[test]
    fn close_and_measure_path_are_executable() {
        let path = VectorPath { commands: vec![PathCommand::MoveTo(Vec2::ZERO), PathCommand::LineTo(Vec2::new(3.0, 4.0))] };
        let closed = DrawingVectorPathsEngine.close_path(&path).unwrap();
        assert_eq!(closed.commands.last(), Some(&PathCommand::Close));
        let metrics = DrawingVectorPathsEngine.measure_path(&path, 0.1, 8).unwrap();
        assert!((metrics.length - 5.0).abs() < 1e-9);
        assert_eq!(metrics.point_count, 2);
    }
    #[test]
    fn path_engine_validates_and_flattens_curves() {
        let path = VectorPath {
            commands: vec![
                PathCommand::MoveTo(Vec2::ZERO),
                PathCommand::LineTo(Vec2::new(4.0, 0.0)),
            ],
        };
        assert!(DrawingVectorPathsEngine.validate(&path).is_ok());
        assert_eq!(
            DrawingVectorPathsEngine.flatten(&path, 0.1, 8).unwrap()[0].len(),
            2
        );
    }
}
