//! Optional vector-path tessellation adapter backed by Lyon.
use crate::{
    math::Vec2,
    vector_path::{PathCommand, PathError, VectorPath},
};
use lyon::{
    math::point,
    path::Path,
    tessellation::{
        geometry_builder::BuffersBuilder, FillOptions, FillTessellator, FillVertex, StrokeOptions,
        StrokeTessellator, StrokeVertex, VertexBuffers,
    },
};

/// Triangle mesh emitted by Lyon. Positions are in the source path's local space.
#[derive(Debug, Clone, PartialEq)]
pub struct TessellatedMesh {
    pub vertices: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
}

/// Errors returned while converting or tessellating a vector path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LyonTessellationError {
    InvalidPath(PathError),
    InvalidTolerance,
    InvalidStrokeWidth,
    CoordinateOutOfRange,
    TessellationFailed,
}

fn lyon_point(value: Vec2) -> Result<lyon::math::Point, LyonTessellationError> {
    let x = value.x as f32;
    let y = value.y as f32;
    if !x.is_finite() || !y.is_finite() {
        return Err(LyonTessellationError::CoordinateOutOfRange);
    }
    Ok(point(x, y))
}

fn to_lyon_path(path: &VectorPath) -> Result<Path, LyonTessellationError> {
    path.validate()
        .map_err(LyonTessellationError::InvalidPath)?;
    let mut builder = Path::builder();
    let mut active = false;

    for command in &path.commands {
        match *command {
            PathCommand::MoveTo(position) => {
                if active {
                    builder.end(false);
                }
                builder.begin(lyon_point(position)?);
                active = true;
            }
            PathCommand::LineTo(position) => {
                builder.line_to(lyon_point(position)?);
            }
            PathCommand::CubicTo {
                control1,
                control2,
                to,
            } => {
                builder.cubic_bezier_to(
                    lyon_point(control1)?,
                    lyon_point(control2)?,
                    lyon_point(to)?,
                );
            }
            PathCommand::Close => {
                builder.close();
                active = false;
            }
        }
    }

    if active {
        builder.end(false);
    }
    Ok(builder.build())
}

/// Tessellate the filled area of a validated path into indexed triangles.
///
/// `tolerance` is the maximum curve-flattening error in local path units.
/// Lyon's default even-odd fill rule is used, and self-intersections are handled
/// by the library's safe default intersection path.
pub fn tessellate_fill(
    path: &VectorPath,
    tolerance: f32,
) -> Result<TessellatedMesh, LyonTessellationError> {
    if !tolerance.is_finite() || tolerance <= 0.0 || tolerance > 10_000.0 {
        return Err(LyonTessellationError::InvalidTolerance);
    }

    let lyon_path = to_lyon_path(path)?;
    let mut buffers: VertexBuffers<[f32; 2], u32> = VertexBuffers::new();
    let options = FillOptions::default().with_tolerance(tolerance);
    let mut tessellator = FillTessellator::new();
    tessellator
        .tessellate_path(
            &lyon_path,
            &options,
            &mut BuffersBuilder::new(&mut buffers, |vertex: FillVertex| {
                vertex.position().to_array()
            }),
        )
        .map_err(|_| LyonTessellationError::TessellationFailed)?;

    Ok(TessellatedMesh {
        vertices: buffers.vertices,
        indices: buffers.indices,
    })
}

/// Tessellate a path's stroke into indexed triangles.
///
/// The stroke width and tolerance are expressed in the path's local coordinate
/// space. Lyon's default miter join and butt caps are used; callers can apply
/// transforms after tessellation using the engine's normal geometry pipeline.
pub fn tessellate_stroke(
    path: &VectorPath,
    line_width: f32,
    tolerance: f32,
) -> Result<TessellatedMesh, LyonTessellationError> {
    if !line_width.is_finite() || line_width <= 0.0 || line_width > 100_000.0 {
        return Err(LyonTessellationError::InvalidStrokeWidth);
    }
    if !tolerance.is_finite() || tolerance <= 0.0 || tolerance > 10_000.0 {
        return Err(LyonTessellationError::InvalidTolerance);
    }

    let lyon_path = to_lyon_path(path)?;
    let mut buffers: VertexBuffers<[f32; 2], u32> = VertexBuffers::new();
    let options = StrokeOptions::default()
        .with_line_width(line_width)
        .with_tolerance(tolerance);
    let mut tessellator = StrokeTessellator::new();
    tessellator
        .tessellate_path(
            &lyon_path,
            &options,
            &mut BuffersBuilder::new(&mut buffers, |vertex: StrokeVertex| {
                vertex.position().to_array()
            }),
        )
        .map_err(|_| LyonTessellationError::TessellationFailed)?;

    Ok(TessellatedMesh {
        vertices: buffers.vertices,
        indices: buffers.indices,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tessellates_a_closed_triangle() {
        let path = VectorPath {
            commands: vec![
                PathCommand::MoveTo(Vec2::new(0.0, 0.0)),
                PathCommand::LineTo(Vec2::new(20.0, 0.0)),
                PathCommand::LineTo(Vec2::new(10.0, 20.0)),
                PathCommand::Close,
            ],
        };
        let mesh = tessellate_fill(&path, 0.1).unwrap();
        assert!(mesh.vertices.len() >= 3);
        assert_eq!(mesh.indices.len() % 3, 0);
        assert!(!mesh.indices.is_empty());
        assert!(mesh
            .indices
            .iter()
            .all(|index| (*index as usize) < mesh.vertices.len()));
    }

    #[test]
    fn tessellates_cubic_curves_and_rejects_bad_tolerance() {
        let path = VectorPath {
            commands: vec![
                PathCommand::MoveTo(Vec2::new(0.0, 0.0)),
                PathCommand::CubicTo {
                    control1: Vec2::new(0.0, 30.0),
                    control2: Vec2::new(30.0, 30.0),
                    to: Vec2::new(30.0, 0.0),
                },
                PathCommand::LineTo(Vec2::new(0.0, 0.0)),
                PathCommand::Close,
            ],
        };
        assert!(tessellate_fill(&path, 0.1).unwrap().vertices.len() >= 3);
        assert_eq!(
            tessellate_fill(&path, 0.0),
            Err(LyonTessellationError::InvalidTolerance)
        );
    }

    #[test]
    fn tessellates_open_path_stroke() {
        let path = VectorPath {
            commands: vec![
                PathCommand::MoveTo(Vec2::new(0.0, 0.0)),
                PathCommand::LineTo(Vec2::new(20.0, 0.0)),
            ],
        };
        let mesh = tessellate_stroke(&path, 4.0, 0.1).unwrap();
        assert!(mesh.vertices.len() >= 4);
        assert!(!mesh.indices.is_empty());
        assert_eq!(mesh.indices.len() % 3, 0);
    }

    #[test]
    fn rejects_non_finite_coordinates() {
        let path = VectorPath {
            commands: vec![
                PathCommand::MoveTo(Vec2::new(f64::INFINITY, 0.0)),
                PathCommand::Close,
            ],
        };
        assert!(matches!(
            tessellate_fill(&path, 0.1),
            Err(LyonTessellationError::InvalidPath(PathError::NonFinite))
        ));
    }
}
