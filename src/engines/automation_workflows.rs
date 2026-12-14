//! Automation and workflows domain-engine foundation.
//!
//! This engine owns the future executable operations in its domain. The
//! foundation layer is established before any individual tool is assigned.
use super::{EngineDescriptor, EngineMaturity};

pub struct AutomationWorkflowsEngine;

impl super::DomainEngine for AutomationWorkflowsEngine {
    fn descriptor(&self) -> &'static EngineDescriptor {
        &DEFINITION
    }
}

pub const DEFINITION: EngineDescriptor = EngineDescriptor {
    id: "automation_workflows",
    name: "Automation and workflows",
    roadmap_category: "automation_workflows",
    operation_capacity: 8,
    maturity: EngineMaturity::ExternalBackendRequired,
    foundation_modules: &["runtime", "tool_execution", "document_history"],
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkflowNode {
    pub id: String,
    pub depends_on: Vec<String>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkflowError {
    EmptyId,
    DuplicateId,
    MissingDependency,
    SelfDependency,
    Cycle,
    TooManyNodes,
}

impl AutomationWorkflowsEngine {
    /// Produce a deterministic topological execution order; no jobs are run or scheduled here.
    pub fn execution_order(&self, nodes: &[WorkflowNode]) -> Result<Vec<String>, WorkflowError> {
        use std::collections::{BTreeMap, BTreeSet};
        if nodes.len() > 4096 {
            return Err(WorkflowError::TooManyNodes);
        }
        let mut by_id = BTreeMap::new();
        for node in nodes {
            if node.id.trim().is_empty() {
                return Err(WorkflowError::EmptyId);
            }
            if by_id.insert(node.id.as_str(), node).is_some() {
                return Err(WorkflowError::DuplicateId);
            }
        }
        let mut indegree: BTreeMap<&str, usize> =
            nodes.iter().map(|n| (n.id.as_str(), 0)).collect();
        let mut outgoing: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for node in nodes {
            let mut seen = BTreeSet::new();
            for dependency in &node.depends_on {
                if dependency == &node.id {
                    return Err(WorkflowError::SelfDependency);
                }
                if !by_id.contains_key(dependency.as_str()) {
                    return Err(WorkflowError::MissingDependency);
                }
                if !seen.insert(dependency.as_str()) {
                    continue;
                }
                *indegree.get_mut(node.id.as_str()).expect("node inserted") += 1;
                outgoing
                    .entry(dependency.as_str())
                    .or_default()
                    .push(node.id.as_str());
            }
        }
        let mut ready: BTreeSet<&str> = indegree
            .iter()
            .filter_map(|(id, degree)| (*degree == 0).then_some(*id))
            .collect();
        let mut order = Vec::with_capacity(nodes.len());
        while let Some(id) = ready.pop_first() {
            order.push(id.to_string());
            if let Some(next) = outgoing.get(id) {
                for dependent in next {
                    let degree = indegree.get_mut(dependent).expect("dependent inserted");
                    *degree -= 1;
                    if *degree == 0 {
                        ready.insert(dependent);
                    }
                }
            }
        }
        if order.len() != nodes.len() {
            return Err(WorkflowError::Cycle);
        }
        Ok(order)
    }
}

#[cfg(test)]
mod engine_tests {
    use super::*;
    #[test]
    fn workflow_engine_orders_dependencies_and_rejects_cycles() {
        let nodes = vec![
            WorkflowNode {
                id: "export".into(),
                depends_on: vec!["render".into()],
            },
            WorkflowNode {
                id: "render".into(),
                depends_on: vec![],
            },
        ];
        assert_eq!(
            AutomationWorkflowsEngine.execution_order(&nodes).unwrap(),
            vec!["render", "export"]
        );
        let cycle = vec![
            WorkflowNode {
                id: "a".into(),
                depends_on: vec!["b".into()],
            },
            WorkflowNode {
                id: "b".into(),
                depends_on: vec!["a".into()],
            },
        ];
        assert_eq!(
            AutomationWorkflowsEngine.execution_order(&cycle),
            Err(WorkflowError::Cycle)
        );
    }
}
