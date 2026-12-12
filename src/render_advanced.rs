//! Advanced CPU rendering primitives: strokes, paths, shadows and blend modes.
use crate::{
    colour::Rgba,
    geometry::CubicBezier,
    math::{Mat3, Vec2},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrokeCap {
    Butt,
    Square,
    Round,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrokeJoin {
    Miter,
    Bevel,
    Round,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StrokeStyle {
    pub color: Rgba,
    pub width: f64,
    pub cap: StrokeCap,
    pub join: StrokeJoin,
}

impl StrokeStyle {
    pub const fn new(color: Rgba, width: f64) -> Self {
        Self {
            color,
            width,
            cap: StrokeCap::Butt,
            join: StrokeJoin::Miter,
        }
    }
    pub fn validate(self) -> bool {
        valid_color(self.color) && self.width.is_finite() && self.width > 0.0 && self.width <= 256.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShadowStyle {
    pub color: Rgba,
    pub offset: Vec2,
    /// Gaussian sigma in document units.
    pub blur_radius: f64,
}

impl ShadowStyle {
    pub fn validate(self) -> bool {
        valid_color(self.color)
            && self.offset.is_finite()
            && self.blur_radius.is_finite()
            && (0.0..=32.0).contains(&self.blur_radius)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BlendMode {
    #[default]
    Normal,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    Difference,
}

/// Cubic segments are connected in order; the final endpoint joins the first when closed.
#[derive(Debug, Clone, PartialEq)]
pub struct BezierPath {
    pub segments: Vec<CubicBezier>,
    pub transform: Mat3,
    pub closed: bool,
    pub stroke: StrokeStyle,
}

impl BezierPath {
    pub fn validate(&self) -> bool {
        !self.segments.is_empty()
            && self.segments.len() <= 4096
            && self.transform.is_finite()
            && self.stroke.validate()
            && self.segments.iter().all(|curve| {
                curve.p0.is_finite()
                    && curve.p1.is_finite()
                    && curve.p2.is_finite()
                    && curve.p3.is_finite()
            })
            && self
                .segments
                .windows(2)
                .all(|pair| pair[0].p3.distance(pair[1].p0) <= 1e-6)
    }

    /// Flatten using uniform parameter steps; callers can raise subdivisions for high zoom.
    pub fn flatten(&self, subdivisions: usize) -> Vec<Vec2> {
        let steps = subdivisions.clamp(4, 256);
        let mut points = Vec::with_capacity(self.segments.len() * steps + 1);
        for (index, curve) in self.segments.iter().enumerate() {
            for step in 0..=steps {
                if index > 0 && step == 0 {
                    continue;
                }
                if let Some(point) = curve.evaluate(step as f64 / steps as f64) {
                    points.push(self.transform.transform_point(point));
                }
            }
        }
        if self.closed && !points.is_empty() && points.first() != points.last() {
            points.push(points[0]);
        }
        points
    }
}

pub fn valid_color(color: Rgba) -> bool {
    [color.r, color.g, color.b, color.a]
        .iter()
        .all(|channel| channel.is_finite() && (0.0..=1.0).contains(channel))
}

pub fn point_segment_distance(point: Vec2, a: Vec2, b: Vec2) -> f64 {
    let delta = b - a;
    let length_squared = delta.length_squared();
    if length_squared <= 1e-18 {
        return point.distance(a);
    }
    let t = ((point - a).dot(delta) / length_squared).clamp(0.0, 1.0);
    point.distance(a + delta * t)
}

pub fn blend(source: Rgba, destination: Rgba, mode: BlendMode) -> Rgba {
    if mode == BlendMode::Normal {
        return source.source_over(destination).unwrap_or(destination);
    }
    let blend_channel = |s: f64, d: f64| match mode {
        BlendMode::Normal => s,
        BlendMode::Multiply => s * d,
        BlendMode::Screen => s + d - s * d,
        BlendMode::Overlay => {
            if d <= 0.5 {
                2.0 * s * d
            } else {
                1.0 - 2.0 * (1.0 - s) * (1.0 - d)
            }
        }
        BlendMode::Darken => s.min(d),
        BlendMode::Lighten => s.max(d),
        BlendMode::Difference => (d - s).abs(),
    };
    let sa = source.a.clamp(0.0, 1.0);
    let da = destination.a.clamp(0.0, 1.0);
    let out_a = sa + da * (1.0 - sa);
    if out_a <= f64::EPSILON {
        return Rgba {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.0,
        };
    }
    let channel = |s: f64, d: f64| {
        let blended = blend_channel(s, d);
        ((1.0 - sa) * da * d + (1.0 - da) * sa * s + sa * da * blended) / out_a
    };
    Rgba {
        r: channel(source.r, destination.r),
        g: channel(source.g, destination.g),
        b: channel(source.b, destination.b),
        a: out_a,
    }
}

/// Approximate Gaussian coverage of a translated shape mask at a world-space point.
pub fn gaussian_coverage<F>(point: Vec2, shadow: ShadowStyle, mut contains: F) -> f64
where
    F: FnMut(Vec2) -> bool,
{
    let sigma = shadow.blur_radius;
    let centre = point - shadow.offset;
    if sigma <= 0.05 {
        return if contains(centre) { 1.0 } else { 0.0 };
    }
    let radius = (sigma * 2.5).ceil().clamp(1.0, 24.0) as i32;
    let mut weighted = 0.0;
    let mut total = 0.0;
    for y in -radius..=radius {
        for x in -radius..=radius {
            let dx = f64::from(x);
            let dy = f64::from(y);
            let weight = (-(dx * dx + dy * dy) / (2.0 * sigma * sigma)).exp();
            total += weight;
            if contains(centre + Vec2::new(dx, dy)) {
                weighted += weight;
            }
        }
    }
    if total <= f64::EPSILON {
        0.0
    } else {
        weighted / total
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn white() -> Rgba {
        Rgba {
            r: 1.0,
            g: 1.0,
            b: 1.0,
            a: 1.0,
        }
    }
    #[test]
    fn blend_modes_have_expected_channel_results() {
        let source = Rgba {
            r: 0.5,
            g: 0.5,
            b: 0.5,
            a: 1.0,
        };
        let dest = Rgba {
            r: 0.4,
            g: 0.6,
            b: 0.8,
            a: 1.0,
        };
        let out = blend(source, dest, BlendMode::Multiply);
        assert!((out.r - 0.2).abs() < 1e-9);
        assert!((out.g - 0.3).abs() < 1e-9);
        assert!((out.b - 0.4).abs() < 1e-9);
    }
    #[test]
    fn bezier_path_flattens_connected_curves() {
        let curve = CubicBezier::new(
            Vec2::ZERO,
            Vec2::new(0.0, 2.0),
            Vec2::new(2.0, 2.0),
            Vec2::new(2.0, 0.0),
        );
        let path = BezierPath {
            segments: vec![curve],
            transform: Mat3::IDENTITY,
            closed: false,
            stroke: StrokeStyle::new(white(), 1.0),
        };
        assert_eq!(path.flatten(8).len(), 9);
        assert_eq!(path.flatten(8).first(), Some(&Vec2::ZERO));
    }
    #[test]
    fn gaussian_shadow_has_full_coverage_without_blur() {
        let shadow = ShadowStyle {
            color: white(),
            offset: Vec2::ZERO,
            blur_radius: 0.0,
        };
        assert_eq!(
            gaussian_coverage(Vec2::ZERO, shadow, |p| p.length() < 1.0),
            1.0
        );
    }
}
