//! Immutable packed bounding-volume hierarchy for point and rectangle queries.
use crate::{geometry::Rect, math::Vec2};
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialEntry {
    pub id: u64,
    pub bounds: Rect,
}
#[derive(Debug, Clone, PartialEq)]
enum Node {
    Leaf {
        bounds: Rect,
        items: Vec<SpatialEntry>,
    },
    Branch {
        bounds: Rect,
        left: Box<Node>,
        right: Box<Node>,
    },
}
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SpatialIndex {
    root: Option<Node>,
    len: usize,
}
impl SpatialIndex {
    pub fn build(items: &[SpatialEntry], leaf_capacity: usize) -> Option<Self> {
        if leaf_capacity == 0 || items.iter().any(|e| !valid(e.bounds)) {
            return None;
        }
        let mut v = items.to_vec();
        let root = if v.is_empty() {
            None
        } else {
            Some(build_node(&mut v, leaf_capacity))
        };
        Some(Self {
            root,
            len: items.len(),
        })
    }
    pub fn len(&self) -> usize {
        self.len
    }
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
    pub fn query_point(&self, p: Vec2) -> Vec<u64> {
        let mut o = Vec::new();
        if p.is_finite() {
            if let Some(n) = &self.root {
                point(n, p, &mut o)
            }
        }
        o.sort_unstable();
        o
    }
    pub fn query_rect(&self, r: Rect) -> Vec<u64> {
        let mut o = Vec::new();
        if valid(r) {
            if let Some(n) = &self.root {
                area(n, r, &mut o)
            }
        }
        o.sort_unstable();
        o
    }
}
fn valid(r: Rect) -> bool {
    r.min.is_finite() && r.max.is_finite() && r.min.x <= r.max.x && r.min.y <= r.max.y
}
fn bounds(v: &[SpatialEntry]) -> Rect {
    v.iter().skip(1).fold(v[0].bounds, |a, e| a.union(e.bounds))
}
fn build_node(v: &mut [SpatialEntry], cap: usize) -> Node {
    let b = bounds(v);
    if v.len() <= cap {
        return Node::Leaf {
            bounds: b,
            items: v.to_vec(),
        };
    }
    let x = b.width() >= b.height();
    v.sort_by(|a, c| {
        let aa = (a.bounds.min + a.bounds.max) * 0.5;
        let cc = (c.bounds.min + c.bounds.max) * 0.5;
        if x {
            aa.x.total_cmp(&cc.x)
        } else {
            aa.y.total_cmp(&cc.y)
        }
    });
    let m = v.len() / 2;
    let (l, r) = v.split_at_mut(m);
    Node::Branch {
        bounds: b,
        left: Box::new(build_node(l, cap)),
        right: Box::new(build_node(r, cap)),
    }
}
fn point(n: &Node, p: Vec2, o: &mut Vec<u64>) {
    match n {
        Node::Leaf { bounds: b, items } => {
            if b.contains(p) {
                o.extend(items.iter().filter(|e| e.bounds.contains(p)).map(|e| e.id))
            }
        }
        Node::Branch {
            bounds: b,
            left,
            right,
        } => {
            if b.contains(p) {
                point(left, p, o);
                point(right, p, o)
            }
        }
    }
}
fn area(n: &Node, r: Rect, o: &mut Vec<u64>) {
    match n {
        Node::Leaf { bounds: b, items } => {
            if b.intersects(r) {
                o.extend(
                    items
                        .iter()
                        .filter(|e| e.bounds.intersects(r))
                        .map(|e| e.id),
                )
            }
        }
        Node::Branch {
            bounds: b,
            left,
            right,
        } => {
            if b.intersects(r) {
                area(left, r, o);
                area(right, r, o)
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filters_candidates() {
        let r = |x| Rect::from_origin_size(Vec2::new(x, 0.), Vec2::new(2., 2.)).unwrap();
        let i = SpatialIndex::build(
            &[
                SpatialEntry {
                    id: 4,
                    bounds: r(0.),
                },
                SpatialEntry {
                    id: 2,
                    bounds: r(5.),
                },
            ],
            1,
        )
        .unwrap();
        assert_eq!(i.query_point(Vec2::new(1., 1.)), vec![4]);
        assert_eq!(i.query_rect(r(4.)), vec![2]);
    }
}
