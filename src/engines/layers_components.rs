//! Layers and components domain-engine foundation.
//!
//! This engine owns the future executable operations in its domain. The
//! foundation layer is established before any individual tool is assigned.
use super::{EngineDescriptor, EngineMaturity};

pub struct LayersComponentsEngine;

impl super::DomainEngine for LayersComponentsEngine {
    fn descriptor(&self) -> &'static EngineDescriptor {
        &DEFINITION
    }
}

pub const DEFINITION: EngineDescriptor = EngineDescriptor {
    id: "layers_components",
    name: "Layers and components",
    roadmap_category: "layers_components",
    operation_capacity: 12,
    maturity: EngineMaturity::FoundationAvailable,
    foundation_modules: &["document_tree", "resource_store"],
};

impl LayersComponentsEngine {
    pub fn create_layer(
        &self,
        tree: &mut crate::document_tree::LayerTree,
        node: crate::document_tree::LayerNode,
        index: usize,
    ) -> Result<(), crate::document_tree::LayerError> {
        tree.insert(node, index)
    }
    pub fn move_layer(
        &self,
        tree: &mut crate::document_tree::LayerTree,
        id: crate::document_tree::LayerId,
        parent: Option<crate::document_tree::LayerId>,
        index: usize,
    ) -> Result<(), crate::document_tree::LayerError> {
        tree.reparent(id, parent, index)
    }
    pub fn set_layer_state(
        &self,
        tree: &mut crate::document_tree::LayerTree,
        id: crate::document_tree::LayerId,
        visible: bool,
        locked: bool,
        opacity: f64,
    ) -> Result<(), crate::document_tree::LayerError> {
        tree.set_state(id, visible, locked, opacity)
    }
    pub fn rename_layer(
        &self,
        tree: &mut crate::document_tree::LayerTree,
        id: crate::document_tree::LayerId,
        name: String,
    ) -> Result<(), crate::document_tree::LayerError> {
        tree.rename(id, name)
    }

    pub fn delete_leaf_layer(
        &self,
        tree: &mut crate::document_tree::LayerTree,
        id: crate::document_tree::LayerId,
    ) -> Result<(), crate::document_tree::LayerError> {
        tree.remove_leaf(id)
    }

    pub fn reorder_layer(
        &self,
        tree: &mut crate::document_tree::LayerTree,
        id: crate::document_tree::LayerId,
        index: usize,
    ) -> Result<(), crate::document_tree::LayerError> {
        let parent = tree
            .get(id)
            .ok_or(crate::document_tree::LayerError::MissingLayer)?
            .parent;
        tree.reparent(id, parent, index)
    }

    pub fn set_layer_lock(
        &self,
        tree: &mut crate::document_tree::LayerTree,
        id: crate::document_tree::LayerId,
        locked: bool,
    ) -> Result<(), crate::document_tree::LayerError> {
        let node = tree
            .get(id)
            .ok_or(crate::document_tree::LayerError::MissingLayer)?;
        tree.set_state(id, node.visible, locked, node.opacity)
    }

    pub fn set_layer_opacity(
        &self,
        tree: &mut crate::document_tree::LayerTree,
        id: crate::document_tree::LayerId,
        opacity: f64,
    ) -> Result<(), crate::document_tree::LayerError> {
        let node = tree
            .get(id)
            .ok_or(crate::document_tree::LayerError::MissingLayer)?;
        tree.set_state(id, node.visible, node.locked, opacity)
    }

    pub fn effective_state(
        &self,
        tree: &crate::document_tree::LayerTree,
        id: crate::document_tree::LayerId,
    ) -> Option<(bool, bool, f64)> {
        tree.effective_state(id)
    }
}

#[cfg(test)]
mod engine_tests {
    use super::*;
    use crate::document_tree::{LayerId, LayerNode, LayerTree};
    #[test]
    fn layer_engine_applies_inherited_visibility_lock_and_opacity() {
        let mut tree = LayerTree::default();
        let node = LayerNode {
            id: LayerId(1),
            name: "Root".into(),
            parent: None,
            children: vec![],
            visible: true,
            locked: false,
            opacity: 0.5,
        };
        LayersComponentsEngine
            .create_layer(&mut tree, node, 0)
            .unwrap();
        LayersComponentsEngine
            .set_layer_state(&mut tree, LayerId(1), false, true, 0.25)
            .unwrap();
        assert_eq!(
            LayersComponentsEngine.effective_state(&tree, LayerId(1)),
            Some((false, true, 0.25))
        );
        assert!(tree.validate());
    }
}
