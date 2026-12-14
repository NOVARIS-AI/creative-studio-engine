//! Drawing and vector paths domain-engine foundation.
//!
//! This engine owns the future executable operations in its domain. The
//! foundation layer is established before any individual tool is assigned.
use super::{EngineDescriptor, EngineMaturity};
use crate::math::Vec2;
use crate::vector_path::{PathCommand, PathError, VectorPath};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PathMetrics {
    pub length: f64,
    pub point_count: usize,
    pub min: Vec2,
    pub max: Vec2,
}
fn simplify_polyline(points: &[Vec2], tolerance: f64) -> Vec<Vec2> {
    if points.len() <= 2 {
        return points.to_vec();
    }
    let start = points[0];
    let end = points[points.len() - 1];
    let segment = end - start;
    let length = segment.length();
    let (index, distance) = points
        .iter()
        .enumerate()
        .skip(1)
        .take(points.len() - 2)
        .map(|(i, p)| {
            (
                i,
                if length <= f64::EPSILON {
                    p.distance(start)
                } else {
                    segment.cross(*p - start).abs() / length
                },
            )
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap_or((0, 0.0));
    if distance > tolerance {
        let mut left = simplify_polyline(&points[..=index], tolerance);
        let right = simplify_polyline(&points[index..], tolerance);
        left.pop();
        left.extend(right);
        left
    } else {
        vec![start, end]
    }
}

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
    pub fn freehand_path(&self, points: &[Vec2]) -> Result<VectorPath, PathError> {
        if points.len() < 2 || points.iter().any(|p| !p.is_finite()) {
            return Err(PathError::NonFinite);
        }
        let mut commands = vec![PathCommand::MoveTo(points[0])];
        commands.extend(points.iter().skip(1).copied().map(PathCommand::LineTo));
        Ok(VectorPath { commands })
    }
    pub fn reverse_path(&self, path: &VectorPath) -> Result<VectorPath, PathError> {
        path.validate()?;
        let contours = path.flatten(0.25, 16)?;
        let mut commands = Vec::new();
        for mut contour in contours {
            if contour.len() < 2 {
                continue;
            }
            let closed = path
                .commands
                .iter()
                .any(|c| matches!(c, PathCommand::Close));
            if closed && contour.first() == contour.last() {
                contour.pop();
            }
            contour.reverse();
            commands.push(PathCommand::MoveTo(contour[0]));
            commands.extend(contour.iter().skip(1).copied().map(PathCommand::LineTo));
            if closed {
                commands.push(PathCommand::Close);
            }
        }
        Ok(VectorPath { commands })
    }
    pub fn simplify_path(
        &self,
        path: &VectorPath,
        tolerance: f64,
    ) -> Result<VectorPath, PathError> {
        if !tolerance.is_finite() || tolerance <= 0.0 {
            return Err(PathError::InvalidTolerance);
        }
        let contours = path.flatten((tolerance / 4.0).max(0.001), 16)?;
        let mut commands = Vec::new();
        for points in contours {
            let simplified = simplify_polyline(&points, tolerance);
            if let Some(first) = simplified.first() {
                commands.push(PathCommand::MoveTo(*first));
                commands.extend(simplified.iter().skip(1).copied().map(PathCommand::LineTo));
            }
        }
        Ok(VectorPath { commands })
    }
    pub fn smooth_path(&self, path: &VectorPath, strength: f64) -> Result<VectorPath, PathError> {
        if !strength.is_finite() || !(0.0..=1.0).contains(&strength) {
            return Err(PathError::InvalidTolerance);
        }
        let contours = path.flatten(0.2, 16)?;
        let mut commands = Vec::new();
        for points in contours {
            if points.len() < 2 {
                continue;
            }
            let mut smooth = points.clone();
            for i in 1..points.len() - 1 {
                smooth[i] = points[i] * (1.0 - strength)
                    + (points[i - 1] + points[i + 1]) * (strength * 0.5);
            }
            commands.push(PathCommand::MoveTo(smooth[0]));
            commands.extend(smooth.iter().skip(1).copied().map(PathCommand::LineTo));
        }
        Ok(VectorPath { commands })
    }
    pub fn split_path(&self, path: &VectorPath) -> Result<Vec<VectorPath>, PathError> {
        path.validate()?;
        let mut result = Vec::new();
        let mut current = Vec::new();
        for command in &path.commands {
            if matches!(command, PathCommand::MoveTo(_)) && !current.is_empty() {
                result.push(VectorPath {
                    commands: std::mem::take(&mut current),
                });
            }
            current.push(*command);
        }
        if !current.is_empty() {
            result.push(VectorPath { commands: current });
        }
        Ok(result)
    }

    pub fn join_paths(&self, paths: &[VectorPath]) -> Result<VectorPath, PathError> {
        if paths.is_empty() {
            return Err(PathError::MissingMove);
        }
        let mut joined = VectorPath::default();
        for path in paths {
            path.validate()?;
            joined.commands.extend(path.commands.iter().copied());
        }
        joined.validate()?;
        Ok(joined)
    }

    pub fn edit_anchor(
        &self,
        path: &VectorPath,
        command_index: usize,
        point: Vec2,
    ) -> Result<VectorPath, PathError> {
        path.validate()?;
        if !point.is_finite() {
            return Err(PathError::NonFinite);
        }
        let mut edited = path.clone();
        let command = edited
            .commands
            .get_mut(command_index)
            .ok_or(PathError::MissingMove)?;
        match command {
            PathCommand::MoveTo(anchor) | PathCommand::LineTo(anchor) => *anchor = point,
            PathCommand::CubicTo { to, .. } => *to = point,
            PathCommand::Close => return Err(PathError::MissingMove),
        }
        edited.validate()?;
        Ok(edited)
    }

    pub fn edit_bezier_handles(
        &self,
        path: &VectorPath,
        command_index: usize,
        control1: Vec2,
        control2: Vec2,
    ) -> Result<VectorPath, PathError> {
        path.validate()?;
        if !control1.is_finite() || !control2.is_finite() {
            return Err(PathError::NonFinite);
        }
        let mut edited = path.clone();
        let command = edited
            .commands
            .get_mut(command_index)
            .ok_or(PathError::MissingMove)?;
        match command {
            PathCommand::CubicTo {
                control1: first,
                control2: second,
                ..
            } => {
                *first = control1;
                *second = control2;
            }
            _ => return Err(PathError::MissingMove),
        }
        edited.validate()?;
        Ok(edited)
    }

    pub fn close_path(&self, path: &VectorPath) -> Result<VectorPath, PathError> {
        path.validate()?;
        if path.commands.is_empty() {
            return Err(PathError::MissingMove);
        }
        let mut output = path.clone();
        let mut open = false;
        for command in &output.commands {
            match command {
                PathCommand::MoveTo(_) => open = true,
                PathCommand::Close => open = false,
                _ => {}
            }
        }
        if !open {
            return Err(PathError::MissingMove);
        }
        output.commands.push(PathCommand::Close);
        Ok(output)
    }
    pub fn measure_path(
        &self,
        path: &VectorPath,
        tolerance: f64,
        max_depth: u8,
    ) -> Result<PathMetrics, PathError> {
        let contours = path.flatten(tolerance, max_depth)?;
        let mut points = contours.iter().flatten().copied();
        let first = points.next().ok_or(PathError::MissingMove)?;
        let (mut min, mut max) = (first, first);
        let mut point_count = 1usize;
        for point in points {
            min.x = min.x.min(point.x);
            min.y = min.y.min(point.y);
            max.x = max.x.max(point.x);
            max.y = max.y.max(point.y);
            point_count += 1;
        }
        let length = contours
            .iter()
            .map(|contour| {
                contour
                    .windows(2)
                    .map(|pair| pair[0].distance(pair[1]))
                    .sum::<f64>()
            })
            .sum();
        Ok(PathMetrics {
            length,
            point_count,
            min,
            max,
        })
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
    use crate::{
        math::Vec2,
        vector_path::{PathCommand, VectorPath},
    };
    #[test]
    fn close_and_measure_path_are_executable() {
        let path = VectorPath {
            commands: vec![
                PathCommand::MoveTo(Vec2::ZERO),
                PathCommand::LineTo(Vec2::new(3.0, 4.0)),
            ],
        };
        let closed = DrawingVectorPathsEngine.close_path(&path).unwrap();
        assert_eq!(closed.commands.last(), Some(&PathCommand::Close));
        let metrics = DrawingVectorPathsEngine
            .measure_path(&path, 0.1, 8)
            .unwrap();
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
