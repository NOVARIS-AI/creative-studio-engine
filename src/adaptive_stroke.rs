//! Adaptive curve flattening and explicit polyline stroke geometry.
use crate::{
    geometry::CubicBezier,
    math::Vec2,
    render_advanced::{BezierPath, StrokeCap, StrokeJoin},
};

/// Flatten a cubic with a document-space error bound using de Casteljau subdivision.
pub fn flatten_cubic(curve: CubicBezier, tolerance: f64, max_depth: u8) -> Vec<Vec2> {
    let tolerance = if tolerance.is_finite() {
        tolerance.clamp(0.01, 16.0)
    } else {
        0.35
    };
    let max_depth = max_depth.clamp(1, 16);
    let mut output = vec![curve.p0];
    flatten_recursive(curve, tolerance, 0, max_depth, &mut output);
    output
}

fn flatten_recursive(
    curve: CubicBezier,
    tolerance: f64,
    depth: u8,
    max_depth: u8,
    out: &mut Vec<Vec2>,
) {
    let chord = curve.p3 - curve.p0;
    let chord_len = chord.length();
    let distance = |p: Vec2| {
        if chord_len <= 1e-12 {
            p.distance(curve.p0)
        } else {
            ((p - curve.p0).x * chord.y - (p - curve.p0).y * chord.x).abs() / chord_len
        }
    };
    if depth >= max_depth || distance(curve.p1).max(distance(curve.p2)) <= tolerance {
        out.push(curve.p3);
        return;
    }
    if let Some((left, right)) = curve.split(0.5) {
        flatten_recursive(left, tolerance, depth + 1, max_depth, out);
        flatten_recursive(right, tolerance, depth + 1, max_depth, out);
    } else {
        out.push(curve.p3);
    }
}

/// Flatten every transformed path segment using the same geometric tolerance.
pub fn flatten_path(path: &BezierPath, tolerance: f64, max_depth: u8) -> Vec<Vec2> {
    let mut points = Vec::new();
    for curve in &path.segments {
        let transformed = CubicBezier::new(
            path.transform.transform_point(curve.p0),
            path.transform.transform_point(curve.p1),
            path.transform.transform_point(curve.p2),
            path.transform.transform_point(curve.p3),
        );
        let flattened = flatten_cubic(transformed, tolerance, max_depth);
        if points.is_empty() {
            points.extend(flattened);
        } else {
            points.extend(flattened.into_iter().skip(1));
        }
    }
    if path.closed && points.len() > 1 && points.first() != points.last() {
        points.push(points[0]);
    }
    points
}

/// Test a point against a stroked polyline with explicit caps, joins and miter limit.
pub fn stroke_contains(
    point: Vec2,
    points: &[Vec2],
    closed: bool,
    width: f64,
    cap: StrokeCap,
    join: StrokeJoin,
    miter_limit: f64,
) -> bool {
    if points.len() < 2 || !point.is_finite() || !width.is_finite() || width <= 0.0 {
        return false;
    }
    let half = width * 0.5;
    let segment_count = points.len() - 1;
    for index in 0..segment_count {
        let a = points[index];
        let b = points[index + 1];
        let delta = b - a;
        let length = delta.length();
        if length <= 1e-12 {
            continue;
        }
        let direction = delta / length;
        let along = (point - a).dot(direction);
        let across = ((point - a).x * direction.y - (point - a).y * direction.x).abs();
        let start_extension = if !closed && index == 0 && cap == StrokeCap::Square {
            half
        } else {
            0.0
        };
        let end_extension = if !closed && index + 1 == segment_count && cap == StrokeCap::Square {
            half
        } else {
            0.0
        };
        if along >= -start_extension && along <= length + end_extension && across <= half {
            return true;
        }
    }
    if !closed
        && cap == StrokeCap::Round
        && (point.distance(points[0]) <= half || point.distance(*points.last().unwrap()) <= half)
    {
        return true;
    }
    let join_end = if closed {
        segment_count
    } else {
        segment_count.saturating_sub(1)
    };
    for vertex_index in 1..=join_end {
        let current = points[vertex_index];
        let previous = points[vertex_index - 1];
        let next = if vertex_index == segment_count {
            points[1]
        } else {
            points[vertex_index + 1]
        };
        if join_contains(point, previous, current, next, half, join, miter_limit) {
            return true;
        }
    }
    false
}

fn join_contains(
    point: Vec2,
    previous: Vec2,
    vertex: Vec2,
    next: Vec2,
    half: f64,
    join: StrokeJoin,
    miter_limit: f64,
) -> bool {
    let incoming = vertex - previous;
    let outgoing = next - vertex;
    let in_len = incoming.length();
    let out_len = outgoing.length();
    if in_len <= 1e-12 || out_len <= 1e-12 {
        return false;
    }
    let u = incoming / in_len;
    let v = outgoing / out_len;
    if join == StrokeJoin::Round {
        return point.distance(vertex) <= half;
    }
    let cross = u.x * v.y - u.y * v.x;
    if cross.abs() <= 1e-10 {
        return false;
    }
    let side = if cross > 0.0 { -1.0 } else { 1.0 };
    let n1 = Vec2::new(-u.y * side, u.x * side);
    let n2 = Vec2::new(-v.y * side, v.x * side);
    let a = vertex + n1 * half;
    let b = vertex + n2 * half;
    if join == StrokeJoin::Bevel {
        return in_triangle(point, vertex, a, b);
    }
    let denominator = u.x * v.y - u.y * v.x;
    let delta = b - a;
    let t = (delta.x * v.y - delta.y * v.x) / denominator;
    let miter = a + u * t;
    let limit = if miter_limit.is_finite() {
        miter_limit.max(1.0)
    } else {
        4.0
    };
    if miter.distance(vertex) > half * limit {
        in_triangle(point, vertex, a, b)
    } else {
        in_triangle(point, a, miter, b) || in_triangle(point, vertex, a, b)
    }
}

fn in_triangle(p: Vec2, a: Vec2, b: Vec2, c: Vec2) -> bool {
    let cross = |u: Vec2, v: Vec2| u.x * v.y - u.y * v.x;
    let d1 = cross(p - a, b - a);
    let d2 = cross(p - b, c - b);
    let d3 = cross(p - c, a - c);
    let has_negative = d1 < -1e-9 || d2 < -1e-9 || d3 < -1e-9;
    let has_positive = d1 > 1e-9 || d2 > 1e-9 || d3 > 1e-9;
    !(has_negative && has_positive)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        math::Mat3,
        render_advanced::{StrokeCap, StrokeJoin},
    };

    fn curve() -> CubicBezier {
        CubicBezier::new(
            Vec2::ZERO,
            Vec2::new(0.0, 10.0),
            Vec2::new(10.0, 10.0),
            Vec2::new(10.0, 0.0),
        )
    }

    #[test]
    fn adaptive_flattening_refines_curved_segments() {
        let coarse = flatten_cubic(curve(), 2.0, 12);
        let fine = flatten_cubic(curve(), 0.1, 12);
        assert!(fine.len() > coarse.len());
        assert_eq!(fine.first(), Some(&Vec2::ZERO));
        assert_eq!(fine.last(), Some(&Vec2::new(10.0, 0.0)));
    }

    #[test]
    fn flatten_path_applies_transform_once_and_closes_path() {
        let path = BezierPath {
            segments: vec![curve()],
            transform: Mat3::translation(2.0, 3.0),
            closed: true,
            stroke: crate::render_advanced::StrokeStyle::new(
                crate::colour::Rgba {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                    a: 1.0,
                },
                2.0,
            ),
        };
        let points = flatten_path(&path, 0.25, 12);
        assert_eq!(points.first(), Some(&Vec2::new(2.0, 3.0)));
        assert_eq!(points.first(), points.last());
    }

    #[test]
    fn cap_modes_distinguish_butt_square_and_round() {
        let line = [Vec2::ZERO, Vec2::new(10.0, 0.0)];
        assert!(!stroke_contains(
            Vec2::new(-0.8, 0.0),
            &line,
            false,
            2.0,
            StrokeCap::Butt,
            StrokeJoin::Miter,
            4.0
        ));
        assert!(stroke_contains(
            Vec2::new(-0.8, 0.0),
            &line,
            false,
            2.0,
            StrokeCap::Square,
            StrokeJoin::Miter,
            4.0
        ));
        assert!(stroke_contains(
            Vec2::new(-0.8, 0.0),
            &line,
            false,
            2.0,
            StrokeCap::Round,
            StrokeJoin::Miter,
            4.0
        ));
    }

    #[test]
    fn bevel_and_miter_join_cover_outer_corner() {
        let line = [Vec2::ZERO, Vec2::new(5.0, 0.0), Vec2::new(5.0, 5.0)];
        assert!(stroke_contains(
            Vec2::new(5.7, -0.7),
            &line,
            false,
            2.0,
            StrokeCap::Butt,
            StrokeJoin::Miter,
            4.0
        ));
        assert!(stroke_contains(
            Vec2::new(5.2, -0.2),
            &line,
            false,
            2.0,
            StrokeCap::Butt,
            StrokeJoin::Bevel,
            4.0
        ));
    }
}
