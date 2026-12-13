//! Deterministic SVG export for the document model's primitive vector geometry.
use crate::{
    colour::Rgba,
    editor::{Document, Geometry},
    math::Mat3,
};
use std::collections::HashMap;
pub fn export_svg(
    document: &Document,
    styles: &HashMap<crate::editor::ObjectId, Rgba>,
) -> Option<String> {
    if !document.validate() {
        return None;
    }
    let mut out=format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\">",document.width,document.height,document.width,document.height);
    for object in &document.objects {
        if !object.visible {
            continue;
        }
        let color = styles.get(&object.id).copied().unwrap_or(Rgba {
            r: 0.12,
            g: 0.42,
            b: 0.86,
            a: 1.0,
        });
        if [color.r, color.g, color.b, color.a]
            .iter()
            .any(|v| !v.is_finite() || !(0.0..=1.0).contains(v))
        {
            return None;
        }
        let rgb = (
            (color.r * 255.0).round() as u8,
            (color.g * 255.0).round() as u8,
            (color.b * 255.0).round() as u8,
        );
        let t = object.transform;
        let transform = svg_matrix(t)?;
        out.push_str(&format!(
            "<g id=\"object-{}\" opacity=\"{}\" transform=\"{}\"><title>{}</title>",
            object.id.0,
            object.opacity,
            transform,
            escape_xml(&object.name)
        ));
        match &object.geometry{Geometry::Rectangle(r)=>out.push_str(&format!("<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"rgb({},{},{})\" fill-opacity=\"{}\"/>",r.min.x,r.min.y,r.width(),r.height(),rgb.0,rgb.1,rgb.2,color.a)),Geometry::Ellipse(r)=>out.push_str(&format!("<ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\" fill=\"rgb({},{},{})\" fill-opacity=\"{}\"/>",(r.min.x+r.max.x)/2.0,(r.min.y+r.max.y)/2.0,r.width()/2.0,r.height()/2.0,rgb.0,rgb.1,rgb.2,color.a)),Geometry::Polygon(points)=>{out.push_str("<polygon points=\"");for(i,p)in points.iter().enumerate(){if i>0{out.push(' ')}out.push_str(&format!("{},{}",p.x,p.y))}out.push_str(&format!("\" fill=\"rgb({},{},{})\" fill-opacity=\"{}\"/>",rgb.0,rgb.1,rgb.2,color.a));}}
        out.push_str("</g>");
    }
    out.push_str("</svg>");
    Some(out)
}
fn svg_matrix(m: Mat3) -> Option<String> {
    if !m.is_finite()
        || m.m[2][0].abs() > 1e-12
        || m.m[2][1].abs() > 1e-12
        || (m.m[2][2] - 1.0).abs() > 1e-12
    {
        return None;
    }
    Some(format!(
        "matrix({} {} {} {} {} {})",
        m.m[0][0], m.m[1][0], m.m[0][1], m.m[1][1], m.m[0][2], m.m[1][2]
    ))
}
fn escape_xml(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '&' => "&amp;".to_string(),
            '<' => "&lt;".to_string(),
            '>' => "&gt;".to_string(),
            '"' => "&quot;".to_string(),
            '\'' => "&apos;".to_string(),
            _ => c.to_string(),
        })
        .collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        editor::{Geometry, GraphicObject, ObjectId},
        geometry::Rect,
        math::Vec2,
    };
    #[test]
    fn exports_transformed_vector_document_and_escapes_title() {
        let mut d = Document::new(100, 80).unwrap();
        let o = GraphicObject::new(
            ObjectId(1),
            "A&B",
            Geometry::Rectangle(Rect::from_origin_size(Vec2::ZERO, Vec2::new(10., 20.)).unwrap()),
        )
        .unwrap();
        d.objects.push(o);
        let s = export_svg(&d, &HashMap::new()).unwrap();
        assert!(s.contains("A&amp;B"));
        assert!(s.contains("<rect"));
        assert!(s.contains("viewBox=\"0 0 100 80\""));
    }
}
