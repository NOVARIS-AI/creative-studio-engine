//! Nested layer/group tree with cycle-safe reparenting and inherited state.
use std::collections::{BTreeMap, BTreeSet};
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LayerId(pub u64);
#[derive(Debug, Clone, PartialEq)]
pub struct LayerNode {
    pub id: LayerId,
    pub name: String,
    pub parent: Option<LayerId>,
    pub children: Vec<LayerId>,
    pub visible: bool,
    pub locked: bool,
    pub opacity: f64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayerError {
    MissingLayer,
    DuplicateLayer,
    Cycle,
    InvalidOpacity,
    InvalidParent,
    InvalidIndex,
    InvalidName,
}
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LayerTree {
    nodes: BTreeMap<LayerId, LayerNode>,
    roots: Vec<LayerId>,
}
impl LayerTree {
    pub fn insert(&mut self, n: LayerNode, index: usize) -> Result<(), LayerError> {
        if self.nodes.contains_key(&n.id) {
            return Err(LayerError::DuplicateLayer);
        }
        if n.name.trim().is_empty() || n.name.len() > 256 || !n.children.is_empty() {
            return Err(LayerError::InvalidName);
        }
        if !n.opacity.is_finite() || !(0.0..=1.0).contains(&n.opacity) {
            return Err(LayerError::InvalidOpacity);
        }
        let list = if let Some(p) = n.parent {
            let q = self.nodes.get(&p).ok_or(LayerError::InvalidParent)?;
            &q.children
        } else {
            &self.roots
        };
        if index > list.len() {
            return Err(LayerError::InvalidIndex);
        }
        let id = n.id;
        let parent = n.parent;
        self.nodes.insert(id, n);
        if let Some(p) = parent {
            self.nodes
                .get_mut(&p)
                .ok_or(LayerError::InvalidParent)?
                .children
                .insert(index, id)
        } else {
            self.roots.insert(index, id)
        }
        if !self.validate() {
            if let Some(parent_id) = parent {
                if let Some(parent_node) = self.nodes.get_mut(&parent_id) {
                    parent_node.children.retain(|child| *child != id);
                }
            } else {
                self.roots.retain(|root| *root != id);
            }
            self.nodes.remove(&id);
            return Err(LayerError::InvalidParent);
        }
        Ok(())
    }
    pub fn rename(&mut self, id: LayerId, name: String) -> Result<(), LayerError> {
        if name.trim().is_empty() || name.len() > 256 {
            return Err(LayerError::InvalidName);
        }
        let node = self.nodes.get_mut(&id).ok_or(LayerError::MissingLayer)?;
        node.name = name;
        Ok(())
    }

    /// Remove a leaf layer without orphaning child nodes.
    pub fn remove_leaf(&mut self, id: LayerId) -> Result<(), LayerError> {
        let node = self.nodes.get(&id).ok_or(LayerError::MissingLayer)?;
        if !node.children.is_empty() {
            return Err(LayerError::InvalidParent);
        }
        let parent = node.parent;
        let list = if let Some(parent_id) = parent {
            &mut self
                .nodes
                .get_mut(&parent_id)
                .ok_or(LayerError::InvalidParent)?
                .children
        } else {
            &mut self.roots
        };
        let index = list
            .iter()
            .position(|child| *child == id)
            .ok_or(LayerError::MissingLayer)?;
        list.remove(index);
        self.nodes.remove(&id);
        Ok(())
    }

    /// Stable iteration in ID order, suitable for deterministic project serialization.
    pub fn nodes(&self) -> impl Iterator<Item = &LayerNode> {
        self.nodes.values()
    }

    /// Preserve root stacking order alongside nodes for lossless round-trips.
    pub fn snapshot(&self) -> (Vec<LayerNode>, Vec<LayerId>) {
        (self.nodes.values().cloned().collect(), self.roots.clone())
    }

    /// Rebuild a tree from untrusted serialized data and validate every edge.
    pub fn from_snapshot(nodes: Vec<LayerNode>, roots: Vec<LayerId>) -> Result<Self, LayerError> {
        let mut map = BTreeMap::new();
        for node in nodes {
            if node.name.trim().is_empty() || node.name.len() > 256 {
                return Err(LayerError::InvalidName);
            }
            if !node.opacity.is_finite() || !(0.0..=1.0).contains(&node.opacity) {
                return Err(LayerError::InvalidOpacity);
            }
            if map.insert(node.id, node).is_some() {
                return Err(LayerError::DuplicateLayer);
            }
        }
        let tree = Self { nodes: map, roots };
        if !tree.validate() {
            return Err(LayerError::InvalidParent);
        }
        Ok(tree)
    }

    /// Reorder a node within its current parent without changing its identity.
    pub fn reorder(&mut self, id: LayerId, index: usize) -> Result<(), LayerError> {
        let parent = self.nodes.get(&id).ok_or(LayerError::MissingLayer)?.parent;
        self.reparent(id, parent, index)
    }

    /// Remove a complete group subtree atomically, returning removed nodes in post-order.
    pub fn remove_subtree(&mut self, id: LayerId) -> Result<Vec<LayerNode>, LayerError> {
        let root = self.nodes.get(&id).ok_or(LayerError::MissingLayer)?;
        let parent = root.parent;
        let mut ordered = Vec::new();
        let mut stack = vec![(id, false)];
        while let Some((current, visited)) = stack.pop() {
            let node = self.nodes.get(&current).ok_or(LayerError::MissingLayer)?;
            if visited {
                ordered.push(current);
            } else {
                stack.push((current, true));
                for child in node.children.iter().rev() {
                    stack.push((*child, false));
                }
            }
        }
        let list = if let Some(parent_id) = parent {
            &mut self
                .nodes
                .get_mut(&parent_id)
                .ok_or(LayerError::InvalidParent)?
                .children
        } else {
            &mut self.roots
        };
        let position = list
            .iter()
            .position(|child| *child == id)
            .ok_or(LayerError::MissingLayer)?;
        list.remove(position);
        let mut removed = Vec::with_capacity(ordered.len());
        for current in ordered {
            if let Some(node) = self.nodes.remove(&current) {
                removed.push(node);
            }
        }
        Ok(removed)
    }

    pub fn set_visibility(&mut self, id: LayerId, visible: bool) -> Result<(), LayerError> {
        let node = self.nodes.get_mut(&id).ok_or(LayerError::MissingLayer)?;
        node.visible = visible;
        Ok(())
    }

    pub fn set_locked(&mut self, id: LayerId, locked: bool) -> Result<(), LayerError> {
        let node = self.nodes.get_mut(&id).ok_or(LayerError::MissingLayer)?;
        node.locked = locked;
        Ok(())
    }

    pub fn set_opacity(&mut self, id: LayerId, opacity: f64) -> Result<(), LayerError> {
        if !opacity.is_finite() || !(0.0..=1.0).contains(&opacity) {
            return Err(LayerError::InvalidOpacity);
        }
        let node = self.nodes.get_mut(&id).ok_or(LayerError::MissingLayer)?;
        node.opacity = opacity;
        Ok(())
    }

    pub fn get(&self, id: LayerId) -> Option<&LayerNode> {
        self.nodes.get(&id)
    }
    pub fn roots(&self) -> &[LayerId] {
        &self.roots
    }
    pub fn reparent(
        &mut self,
        id: LayerId,
        parent: Option<LayerId>,
        index: usize,
    ) -> Result<(), LayerError> {
        if !self.nodes.contains_key(&id) {
            return Err(LayerError::MissingLayer);
        }
        if let Some(p) = parent {
            if !self.nodes.contains_key(&p) {
                return Err(LayerError::InvalidParent);
            }
            if p == id || self.descendant(id, p) {
                return Err(LayerError::Cycle);
            }
        }
        let old = self.nodes[&id].parent;
        let target_len = if parent == old {
            if let Some(p) = parent {
                self.nodes
                    .get(&p)
                    .ok_or(LayerError::InvalidParent)?
                    .children
                    .len()
            } else {
                self.roots.len()
            }
        } else if let Some(p) = parent {
            self.nodes
                .get(&p)
                .ok_or(LayerError::InvalidParent)?
                .children
                .len()
        } else {
            self.roots.len()
        };
        let max_index = if parent == old {
            target_len.saturating_sub(1)
        } else {
            target_len
        };
        if index > max_index {
            return Err(LayerError::InvalidIndex);
        }
        let old_list = if let Some(p) = old {
            &mut self
                .nodes
                .get_mut(&p)
                .ok_or(LayerError::InvalidParent)?
                .children
        } else {
            &mut self.roots
        };
        let pos = old_list
            .iter()
            .position(|v| *v == id)
            .ok_or(LayerError::MissingLayer)?;
        old_list.remove(pos);
        let new_list = if let Some(p) = parent {
            &mut self
                .nodes
                .get_mut(&p)
                .ok_or(LayerError::InvalidParent)?
                .children
        } else {
            &mut self.roots
        };
        new_list.insert(index, id);
        self.nodes
            .get_mut(&id)
            .ok_or(LayerError::MissingLayer)?
            .parent = parent;
        Ok(())
    }
    /// Update local visibility, lock and opacity after validating all inputs.
    pub fn set_state(
        &mut self,
        id: LayerId,
        visible: bool,
        locked: bool,
        opacity: f64,
    ) -> Result<(), LayerError> {
        if !opacity.is_finite() || !(0.0..=1.0).contains(&opacity) {
            return Err(LayerError::InvalidOpacity);
        }
        let node = self.nodes.get_mut(&id).ok_or(LayerError::MissingLayer)?;
        node.visible = visible;
        node.locked = locked;
        node.opacity = opacity;
        Ok(())
    }

    pub fn effective_state(&self, id: LayerId) -> Option<(bool, bool, f64)> {
        let (mut v, mut l, mut o) = (true, false, 1.);
        let mut p = Some(id);
        while let Some(k) = p {
            let n = self.nodes.get(&k)?;
            v &= n.visible;
            l |= n.locked;
            o *= n.opacity;
            p = n.parent
        }
        Some((v, l, o))
    }
    /// Iterative validation avoids recursive stack growth on deeply nested imported projects.
    pub fn validate(&self) -> bool {
        const MAX_TREE_DEPTH: usize = 4096;
        let mut seen = BTreeSet::new();
        let mut stack: Vec<(LayerId, Option<LayerId>, usize)> =
            self.roots.iter().rev().map(|id| (*id, None, 0)).collect();
        while let Some((id, expected_parent, depth)) = stack.pop() {
            if depth > MAX_TREE_DEPTH || !seen.insert(id) {
                return false;
            }
            let Some(node) = self.nodes.get(&id) else {
                return false;
            };
            if node.parent != expected_parent
                || node.name.trim().is_empty()
                || node.name.len() > 256
                || !node.opacity.is_finite()
                || !(0.0..=1.0).contains(&node.opacity)
            {
                return false;
            }
            for child in node.children.iter().rev() {
                stack.push((*child, Some(id), depth + 1));
            }
        }
        seen.len() == self.nodes.len()
    }
    fn descendant(&self, root: LayerId, target: LayerId) -> bool {
        let mut s = vec![root];
        while let Some(id) = s.pop() {
            if id == target {
                return true;
            }
            if let Some(n) = self.nodes.get(&id) {
                s.extend(n.children.iter().copied())
            }
        }
        false
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn n(id: u64, parent: Option<u64>) -> LayerNode {
        LayerNode {
            id: LayerId(id),
            name: format!("Layer {id}"),
            parent: parent.map(LayerId),
            children: vec![],
            visible: true,
            locked: false,
            opacity: 0.5,
        }
    }
    #[test]
    fn inherits_state_and_checks_tree() {
        let mut t = LayerTree::default();
        t.insert(n(1, None), 0).unwrap();
        t.insert(n(2, Some(1)), 0).unwrap();
        assert_eq!(t.effective_state(LayerId(2)), Some((true, false, 0.25)));
        assert!(t.validate())
    }
    #[test]
    fn prevents_ancestor_cycle() {
        let mut t = LayerTree::default();
        t.insert(n(1, None), 0).unwrap();
        t.insert(n(2, Some(1)), 0).unwrap();
        assert_eq!(
            t.reparent(LayerId(1), Some(LayerId(2)), 0),
            Err(LayerError::Cycle)
        );
    }
    #[test]
    fn subtree_delete_and_snapshot_round_trip_preserve_group_order() {
        let mut tree = LayerTree::default();
        tree.insert(n(1, None), 0).unwrap();
        tree.insert(n(2, Some(1)), 0).unwrap();
        tree.insert(n(3, Some(1)), 1).unwrap();
        let (nodes, roots) = tree.snapshot();
        let restored = LayerTree::from_snapshot(nodes, roots).unwrap();
        assert_eq!(restored, tree);
        let removed = tree.remove_subtree(LayerId(1)).unwrap();
        assert_eq!(
            removed.iter().map(|node| node.id).collect::<Vec<_>>(),
            vec![LayerId(2), LayerId(3), LayerId(1)]
        );
        assert!(tree.nodes().next().is_none());
        assert!(tree.validate());
    }

    #[test]
    fn rejects_invalid_inserted_group_names_and_embedded_children() {
        let mut tree = LayerTree::default();
        let mut invalid = n(1, None);
        invalid.name = "  ".into();
        assert_eq!(tree.insert(invalid, 0), Err(LayerError::InvalidName));
        let mut invalid = n(2, None);
        invalid.children.push(LayerId(3));
        assert_eq!(tree.insert(invalid, 0), Err(LayerError::InvalidName));
        assert!(tree.validate());
    }

    #[test]
    fn invalid_reparent_index_leaves_tree_unchanged() {
        let mut tree = LayerTree::default();
        tree.insert(n(1, None), 0).unwrap();
        tree.insert(n(2, Some(1)), 0).unwrap();
        let before = tree.clone();
        assert_eq!(
            tree.reparent(LayerId(2), None, 2),
            Err(LayerError::InvalidIndex)
        );
        assert_eq!(tree, before);
    }
}
