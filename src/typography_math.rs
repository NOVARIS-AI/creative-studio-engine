//! Font-independent typography metrics and line-breaking primitives.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FontMetrics {
    pub units_per_em: f64,
    pub ascender: f64,
    pub descender: f64,
    pub line_gap: f64,
}
impl FontMetrics {
    pub fn scale(self, font_size: f64) -> Option<ScaledMetrics> {
        if !self.units_per_em.is_finite()
            || self.units_per_em <= 0.
            || !font_size.is_finite()
            || font_size <= 0.
            || ![self.ascender, self.descender, self.line_gap]
                .iter()
                .all(|v| v.is_finite())
        {
            return None;
        }
        let s = font_size / self.units_per_em;
        Some(ScaledMetrics {
            ascender: self.ascender * s,
            descender: self.descender * s,
            line_height: (self.ascender - self.descender + self.line_gap) * s,
        })
    }
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScaledMetrics {
    pub ascender: f64,
    pub descender: f64,
    pub line_height: f64,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlyphAdvance {
    pub advance: f64,
    pub tracking_after: f64,
}
/// Greedy line breaking over pre-shaped glyph advances. Word-aware layout is a higher layer.
pub fn break_lines(glyphs: &[GlyphAdvance], max_width: f64) -> Option<Vec<std::ops::Range<usize>>> {
    if !max_width.is_finite()
        || max_width <= 0.
        || glyphs
            .iter()
            .any(|g| !g.advance.is_finite() || !g.tracking_after.is_finite() || g.advance < 0.)
    {
        return None;
    }
    let mut lines = Vec::new();
    let mut start = 0;
    let mut width = 0.;
    for (i, g) in glyphs.iter().enumerate() {
        let next = g.advance + g.tracking_after;
        if width + next > max_width && i > start {
            lines.push(start..i);
            start = i;
            width = 0.;
        }
        width += next;
    }
    if start < glyphs.len() {
        lines.push(start..glyphs.len());
    }
    Some(lines)
}
pub fn baseline_positions(count: usize, line_height: f64, first_baseline: f64) -> Option<Vec<f64>> {
    if !line_height.is_finite() || line_height <= 0. || !first_baseline.is_finite() {
        return None;
    }
    Some(
        (0..count)
            .map(|i| first_baseline + i as f64 * line_height)
            .collect(),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scales_em_metrics() {
        let m = FontMetrics {
            units_per_em: 1000.,
            ascender: 800.,
            descender: -200.,
            line_gap: 100.,
        }
        .scale(20.)
        .unwrap();
        assert_eq!(m.ascender, 16.);
        assert_eq!(m.line_height, 22.);
    }
    #[test]
    fn wraps_advances() {
        let g = vec![
            GlyphAdvance {
                advance: 4.,
                tracking_after: 0.
            };
            5
        ];
        assert_eq!(break_lines(&g, 10.).unwrap(), vec![0..2, 2..4, 4..5]);
    }
}
