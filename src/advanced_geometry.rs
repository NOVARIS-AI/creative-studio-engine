//! Convex clipping, convex hull and simple-polygon triangulation.
use crate::math::Vec2;
fn orient(a: Vec2, b: Vec2, c: Vec2) -> f64 {
    (b - a).cross(c - a)
}
pub fn convex_hull(points: &[Vec2]) -> Option<Vec<Vec2>> {
    if points.iter().any(|p| !p.is_finite()) {
        return None;
    }
    let mut p = points.to_vec();
    p.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    p.dedup();
    if p.len() < 3 {
        return Some(p);
    }
    let mut lo = Vec::new();
    for &v in &p {
        while lo.len() >= 2 && orient(lo[lo.len() - 2], lo[lo.len() - 1], v) <= 0.0 {
            lo.pop();
        }
        lo.push(v);
    }
    let mut hi = Vec::new();
    for &v in p.iter().rev() {
        while hi.len() >= 2 && orient(hi[hi.len() - 2], hi[hi.len() - 1], v) <= 0.0 {
            hi.pop();
        }
        hi.push(v);
    }
    lo.pop();
    hi.pop();
    lo.extend(hi);
    Some(lo)
}
/// Sutherland-Hodgman clipping. The clip polygon must be convex and consistently wound.
pub fn clip_convex(subject: &[Vec2], clip: &[Vec2]) -> Option<Vec<Vec2>> {
    if subject.iter().chain(clip).any(|p| !p.is_finite()) || clip.len() < 3 {
        return None;
    }
    let area = crate::polygon::signed_area(clip)?;
    if area.abs() < 1e-14 {
        return None;
    }
    let sign = area.signum();
    let mut out = subject.to_vec();
    for i in 0..clip.len() {
        let a = clip[i];
        let b = clip[(i + 1) % clip.len()];
        let input = out;
        out = Vec::new();
        if input.is_empty() {
            break;
        }
        let mut prev = *input.last()?;
        for &cur in &input {
            let pin = sign * orient(a, b, prev) >= -1e-12;
            let cin = sign * orient(a, b, cur) >= -1e-12;
            if cin {
                if !pin {
                    out.push(intersection_line(prev, cur, a, b)?);
                }
                out.push(cur);
            } else if pin {
                out.push(intersection_line(prev, cur, a, b)?);
            }
            prev = cur;
        }
    }
    Some(out)
}
fn intersection_line(s: Vec2, e: Vec2, a: Vec2, b: Vec2) -> Option<Vec2> {
    let r = e - s;
    let q = b - a;
    let den = r.cross(q);
    if den.abs() < 1e-14 {
        return None;
    }
    Some(s + r * ((a - s).cross(q) / den))
}
/// Ear clipping for a simple, non-self-intersecting polygon. Returns indices into input.
pub fn triangulate_simple(poly: &[Vec2]) -> Option<Vec<[usize; 3]>> {
    if poly.len() < 3 || poly.iter().any(|p| !p.is_finite()) {
        return None;
    }
    let area = crate::polygon::signed_area(poly)?;
    if area.abs() < 1e-14 {
        return None;
    }
    let sign = area.signum();
    let mut ids: Vec<usize> = (0..poly.len()).collect();
    let mut out = Vec::new();
    let mut guard = 0;
    while ids.len() > 3 && guard < poly.len() * poly.len() {
        guard += 1;
        let mut found = false;
        for k in 0..ids.len() {
            let ia = ids[(k + ids.len() - 1) % ids.len()];
            let ib = ids[k];
            let ic = ids[(k + 1) % ids.len()];
            if sign * orient(poly[ia], poly[ib], poly[ic]) <= 1e-12 {
                continue;
            }
            let inside = ids
                .iter()
                .copied()
                .filter(|&j| j != ia && j != ib && j != ic)
                .any(|j| point_in_triangle(poly[j], poly[ia], poly[ib], poly[ic]));
            if !inside {
                out.push([ia, ib, ic]);
                ids.remove(k);
                found = true;
                break;
            }
        }
        if !found {
            return None;
        }
    }
    if ids.len() == 3 {
        out.push([ids[0], ids[1], ids[2]]);
    }
    Some(out)
}
fn point_in_triangle(p: Vec2, a: Vec2, b: Vec2, c: Vec2) -> bool {
    let x = orient(a, b, p);
    let y = orient(b, c, p);
    let z = orient(c, a, p);
    (x >= -1e-12 && y >= -1e-12 && z >= -1e-12) || (x <= 1e-12 && y <= 1e-12 && z <= 1e-12)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hull_discards_inner() {
        let p = [
            Vec2::new(0., 0.),
            Vec2::new(2., 0.),
            Vec2::new(1., 1.),
            Vec2::new(2., 2.),
            Vec2::new(0., 2.),
        ];
        assert_eq!(convex_hull(&p).unwrap().len(), 4);
    }
    #[test]
    fn clips_square() {
        let s = [
            Vec2::new(0., 0.),
            Vec2::new(3., 0.),
            Vec2::new(3., 3.),
            Vec2::new(0., 3.),
        ];
        let c = [
            Vec2::new(1., 1.),
            Vec2::new(2., 1.),
            Vec2::new(2., 2.),
            Vec2::new(1., 2.),
        ];
        let r = clip_convex(&s, &c).unwrap();
        assert!((crate::polygon::signed_area(&r).unwrap() - 1.).abs() < 1e-9);
    }
    #[test]
    fn triangulates_concave_polygon() {
        let p = [
            Vec2::new(0., 0.),
            Vec2::new(2., 0.),
            Vec2::new(1., 1.),
            Vec2::new(2., 2.),
            Vec2::new(0., 2.),
        ];
        assert_eq!(triangulate_simple(&p).unwrap().len(), 3);
    }
}
