//! Deterministic grid and guide snapping for pointer-driven editor tools.
use crate::{geometry::Rect, math::Vec2};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SnapResult {
    pub point: Vec2,
    pub snapped_x: bool,
    pub snapped_y: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SnapSettings {
    pub enabled: bool,
    pub grid: Option<f64>,
    pub tolerance: f64,
    pub guides_x: Vec<f64>,
    pub guides_y: Vec<f64>,
}
impl Default for SnapSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            grid: Some(8.0),
            tolerance: 6.0,
            guides_x: Vec::new(),
            guides_y: Vec::new(),
        }
    }
}
impl SnapSettings {
    /// Adds left/centre/right and top/middle/bottom alignment guides from existing object bounds.
    pub fn add_object_guides<I: IntoIterator<Item = Rect>>(&mut self, bounds: I) {
        for r in bounds {
            self.guides_x
                .extend([r.min.x, (r.min.x + r.max.x) * 0.5, r.max.x]);
            self.guides_y
                .extend([r.min.y, (r.min.y + r.max.y) * 0.5, r.max.y]);
        }
    }
    pub fn snap(&self, p: Vec2) -> Option<SnapResult> {
        if !p.is_finite() || !self.tolerance.is_finite() || self.tolerance < 0.0 {
            return None;
        }
        if !self.enabled {
            return Some(SnapResult {
                point: p,
                snapped_x: false,
                snapped_y: false,
            });
        }
        let mut out = p;
        let mut sx = false;
        let mut sy = false;
        let choose = |value: f64, guides: &[f64], grid: Option<f64>| -> Option<(f64, bool)> {
            let mut best = (value, self.tolerance);
            for g in guides.iter().copied().filter(|v| v.is_finite()) {
                let d = (g - value).abs();
                if d <= best.1 {
                    best = (g, d);
                }
            }
            if let Some(step) = grid.filter(|v| v.is_finite() && *v > 0.0) {
                let g = (value / step).round() * step;
                let d = (g - value).abs();
                if d < best.1 {
                    best = (g, d);
                }
            }
            (best.1 < self.tolerance || best.1 == 0.0).then_some((best.0, best.0 != value))
        };
        if let Some((v, s)) = choose(p.x, &self.guides_x, self.grid) {
            out.x = v;
            sx = s;
        }
        if let Some((v, s)) = choose(p.y, &self.guides_y, self.grid) {
            out.y = v;
            sy = s;
        }
        Some(SnapResult {
            point: out,
            snapped_x: sx,
            snapped_y: sy,
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn snaps_to_nearest_guide() {
        let s = SnapSettings {
            guides_x: vec![100.],
            grid: None,
            ..Default::default()
        };
        let r = s.snap(Vec2::new(103., 40.)).unwrap();
        assert_eq!(r.point, Vec2::new(100., 40.));
        assert!(r.snapped_x);
    }
    #[test]
    fn grid_snap_is_independent_per_axis() {
        let r = SnapSettings::default().snap(Vec2::new(17., 23.)).unwrap();
        assert_eq!(r.point, Vec2::new(16., 24.));
    }
}
