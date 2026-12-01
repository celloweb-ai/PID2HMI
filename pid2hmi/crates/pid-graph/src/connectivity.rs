//! Construcao do grafo e analise de conectividade.

use petgraph::graph::{DiGraph, NodeIndex};

pub struct PidGraph {
    graph: DiGraph<String, ()>,
}

impl PidGraph {
    pub fn new() -> Self {
        PidGraph {
            graph: DiGraph::new(),
        }
    }

    pub fn add_node(&mut self, label: String) -> NodeIndex {
        self.graph.add_node(label)
    }

    pub fn add_edge(&mut self, a: NodeIndex, b: NodeIndex) {
        self.graph.add_edge(a, b, ());
    }
}

impl Default for PidGraph {
    fn default() -> Self {
        Self::new()
    }
}
