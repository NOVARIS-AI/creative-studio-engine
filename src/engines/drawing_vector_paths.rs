//! Drawing and vector paths domain-engine foundation.
//!
//! This engine owns the future executable operations in its domain. The
//! foundation layer is established before any individual tool is assigned.
use super::{EngineDescriptor, EngineMaturity};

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
