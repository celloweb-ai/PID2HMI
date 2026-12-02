//! Grafo de conectividade do P&ID usando `petgraph 0.8.3` e `geo 0.33.1`.

pub mod connectivity;

pub use connectivity::{NodeKind, PidGraph, PidNode, PipeEdge, PipeSegmentInput};
