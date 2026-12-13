//! Positioning for pre-shaped glyph runs; shaping and font discovery are host responsibilities.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShapedGlyph {
    pub glyph_id: u32,
    pub cluster: usize,
    pub advance: f64,
    pub offset_x: f64,
    pub offset_y: f64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAlign {
    Left,
    Center,
    Right,
    Justify,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PositionedGlyph {
    pub glyph_id: u32,
    pub cluster: usize,
    pub x: f64,
    pub y: f64,
    pub line: usize,
}
#[derive(Debug, Clone, PartialEq)]
pub struct TextLayout {
    pub glyphs: Vec<PositionedGlyph>,
    pub line_widths: Vec<f64>,
    pub height: f64,
}
pub fn layout_shaped_glyphs(
    gs: &[ShapedGlyph],
    width: f64,
    line_height: f64,
    align: TextAlign,
) -> Option<TextLayout> {
    if !width.is_finite()
        || width <= 0.
        || !line_height.is_finite()
        || line_height <= 0.
        || gs.iter().any(|g| {
            !g.advance.is_finite()
                || g.advance < 0.
                || !g.offset_x.is_finite()
                || !g.offset_y.is_finite()
        })
    {
        return None;
    }
    let mut lines: Vec<Vec<ShapedGlyph>> = vec![Vec::new()];
    let mut used = 0.;
    for g in gs {
        if used + g.advance > width && !lines.last()?.is_empty() {
            lines.push(Vec::new());
            used = 0.
        }
        lines.last_mut()?.push(*g);
        used += g.advance
    }
    let mut out = Vec::with_capacity(gs.len());
    let mut widths = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let w: f64 = line.iter().map(|g| g.advance).sum();
        widths.push(w);
        let extra = (width - w).max(0.);
        let spaces = line.iter().filter(|g| g.glyph_id == 32).count();
        let offset = match align {
            TextAlign::Left | TextAlign::Justify => 0.,
            TextAlign::Center => extra / 2.,
            TextAlign::Right => extra,
        };
        let add = if align == TextAlign::Justify && i + 1 < lines.len() && spaces > 0 {
            extra / spaces as f64
        } else {
            0.
        };
        let mut x = offset;
        for g in line {
            out.push(PositionedGlyph {
                glyph_id: g.glyph_id,
                cluster: g.cluster,
                x: x + g.offset_x,
                y: i as f64 * line_height + g.offset_y,
                line: i,
            });
            x += g.advance + if g.glyph_id == 32 { add } else { 0. }
        }
    }
    Some(TextLayout {
        glyphs: out,
        line_widths: widths,
        height: lines.len() as f64 * line_height,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wraps_and_centres() {
        let g = (0..4)
            .map(|i| ShapedGlyph {
                glyph_id: 65,
                cluster: i,
                advance: 4.,
                offset_x: 0.,
                offset_y: 0.,
            })
            .collect::<Vec<_>>();
        let l = layout_shaped_glyphs(&g, 10., 12., TextAlign::Center).unwrap();
        assert_eq!(l.line_widths, vec![8., 8.]);
        assert_eq!(l.glyphs[0].x, 1.);
        assert_eq!(l.height, 24.);
    }
}
