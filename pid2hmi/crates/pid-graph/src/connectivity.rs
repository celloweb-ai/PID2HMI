//! Grafo topológico de conectividade do P&ID em `petgraph 0.8.3` + `geo 0.33.1` + `rstar 0.14.0`.
//!
//! Modela tubulações como arestas e equipamentos/instrumentos/válvulas/junções como nós,
//! usando `geo::algorithm::line_intersection::line_intersection` para detectar cruzamentos
//! e junções em T, e `pid_geom::SegmentIndex` / `PointIndex` para evitar varreduras `O(N^2)`.

use geo::line_intersection::{line_intersection, LineIntersection};
use geo::{Coord, Line};
use petgraph::algo::{connected_components, dijkstra};
use petgraph::graph::{NodeIndex, UnGraph};
use pid_geom::{IndexedPoint, IndexedSegment, Point, PointIndex, Segment, SegmentIndex};
use std::collections::HashMap;

/// Papel topológico de um nó no grafo P&ID.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NodeKind {
    Equipment,
    Instrument,
    Valve,
    Junction,
    Terminal,
}

/// Nó do grafo topológico P&ID.
#[derive(Debug, Clone, PartialEq)]
pub struct PidNode {
    pub label: String,
    pub kind: NodeKind,
    pub position: Point,
    pub layer: String,
}

impl PidNode {
    pub fn new(
        label: impl Into<String>,
        kind: NodeKind,
        x: f64,
        y: f64,
        layer: impl Into<String>,
    ) -> Self {
        Self {
            label: label.into(),
            kind,
            position: Point::new(x, y),
            layer: layer.into(),
        }
    }
}

/// Aresta de tubulação/sinal conectando dois nós no grafo P&ID.
#[derive(Debug, Clone, PartialEq)]
pub struct PipeEdge {
    pub line_id: String,
    pub layer: String,
    pub length: f64,
}

/// Segmento de tubulação de entrada para construção topológica.
#[derive(Debug, Clone, PartialEq)]
pub struct PipeSegmentInput {
    pub line_id: String,
    pub layer: String,
    pub segment: Segment,
}

impl PipeSegmentInput {
    pub fn new(
        line_id: impl Into<String>,
        layer: impl Into<String>,
        start: Point,
        end: Point,
    ) -> Self {
        Self {
            line_id: line_id.into(),
            layer: layer.into(),
            segment: Segment::new(start, end),
        }
    }
}

/// Grafo topológico de conectividade do P&ID.
pub struct PidGraph {
    graph: UnGraph<PidNode, PipeEdge>,
}

impl PidGraph {
    pub fn new() -> Self {
        PidGraph {
            graph: UnGraph::new_undirected(),
        }
    }

    /// Adiciona um nó genérico (mantém ergonomia simples para testes e construção manual).
    pub fn add_node(&mut self, label: String) -> NodeIndex {
        self.add_pid_node(PidNode::new(label, NodeKind::Equipment, 0.0, 0.0, ""))
    }

    /// Adiciona um nó tipado com coordenadas e camada.
    pub fn add_pid_node(&mut self, node: PidNode) -> NodeIndex {
        self.graph.add_node(node)
    }

    /// Adiciona uma aresta simples entre dois nós.
    pub fn add_edge(&mut self, a: NodeIndex, b: NodeIndex) {
        let len = match (self.graph.node_weight(a), self.graph.node_weight(b)) {
            (Some(na), Some(nb)) => na.position.distance_to(&nb.position),
            _ => 0.0,
        };
        self.graph.add_edge(
            a,
            b,
            PipeEdge {
                line_id: String::new(),
                layer: String::new(),
                length: len,
            },
        );
    }

    /// Adiciona uma aresta de tubulação tipada.
    pub fn add_pipe_edge(&mut self, a: NodeIndex, b: NodeIndex, edge: PipeEdge) {
        self.graph.add_edge(a, b, edge);
    }

    pub fn node_count(&self) -> usize {
        self.graph.node_count()
    }

    pub fn edge_count(&self) -> usize {
        self.graph.edge_count()
    }

    pub fn node_weight(&self, idx: NodeIndex) -> Option<&PidNode> {
        self.graph.node_weight(idx)
    }

    /// Busca o primeiro nó cujo rótulo coincide exatamente com `label`.
    pub fn find_node_by_label(&self, label: &str) -> Option<NodeIndex> {
        self.graph.node_indices().find(|&idx| {
            self.graph
                .node_weight(idx)
                .is_some_and(|n| n.label == label)
        })
    }

    /// Retorna os índices dos nós diretamente conectados a `node`.
    pub fn neighbors(&self, node: NodeIndex) -> Vec<NodeIndex> {
        self.graph.neighbors(node).collect()
    }

    /// Número de componentes conexos do grafo P&ID.
    pub fn connected_components(&self) -> usize {
        connected_components(&self.graph)
    }

    /// Comprimento mínimo de tubulação entre `start` e `goal` via Dijkstra (`petgraph 0.8`).
    pub fn shortest_pipe_distance(&self, start: NodeIndex, goal: NodeIndex) -> Option<f64> {
        let costs = dijkstra(&self.graph, start, Some(goal), |e| {
            let w = e.weight().length;
            if w.is_finite() && w >= 0.0 {
                w
            } else {
                0.0
            }
        });
        costs.get(&goal).copied()
    }

    /// Constrói o grafo topológico a partir de nós de equipamentos/instrumentos e segmentos de tubulação:
    /// 1. Usa `rstar` (`SegmentIndex`) para encontrar pares candidatos de tubulações próximas.
    /// 2. Usa `geo::line_intersection` para localizar interseções exatas e junções em T.
    /// 3. Encaixa (`snap`) nós de equipamentos/instrumentos dentro de `snap_tolerance` aos segmentos.
    /// 4. Divide cada segmento nos pontos de interseção/encaixe e conecta arestas de tubulação.
    pub fn from_geometry(
        nodes: &[PidNode],
        pipes: &[PipeSegmentInput],
        snap_tolerance: f64,
    ) -> Self {
        let tol = snap_tolerance.max(1e-6);
        let mut pid_graph = PidGraph::new();

        // 1. Insere todos os nós explícitos (equipamentos, instrumentos, válvulas) e indexa em R*-tree.
        let mut explicit_indices = Vec::with_capacity(nodes.len());
        let mut node_points = Vec::with_capacity(nodes.len());
        for node in nodes {
            let idx = pid_graph.add_pid_node(node.clone());
            explicit_indices.push(idx);
            node_points.push(IndexedPoint::new(node.position, idx));
        }
        let explicit_index = PointIndex::bulk_load(node_points);

        // 2. Indexa todas as tubulações válidas em R*-tree para evitar varredura O(E^2).
        let valid_pipes: Vec<(usize, &PipeSegmentInput)> = pipes
            .iter()
            .enumerate()
            .filter(|(_, p)| p.segment.is_finite() && p.segment.length() > 1e-9)
            .collect();
        let seg_index = SegmentIndex::bulk_load(
            valid_pipes
                .iter()
                .map(|&(i, p)| IndexedSegment::new(p.segment, i))
                .collect(),
        );

        // Para cada tubulação, acumula pontos paramétricos `t in [0, 1]` onde ocorre corte/conexão.
        let mut splits: HashMap<usize, Vec<(f64, Point)>> = HashMap::new();
        for &(i, pipe) in &valid_pipes {
            splits.insert(i, vec![(0.0, pipe.segment.start), (1.0, pipe.segment.end)]);
        }

        // 3. Interseções tubulação × tubulação via `rstar` + `geo::line_intersection`.
        for &(i, pipe_a) in &valid_pipes {
            let line_a = to_geo_line(&pipe_a.segment);
            for cand in seg_index.intersecting_candidates(&pipe_a.segment, tol) {
                let j = cand.data;
                if j <= i {
                    continue;
                }
                let Some(pipe_b) = pipes.get(j) else {
                    continue;
                };
                let line_b = to_geo_line(&pipe_b.segment);

                match line_intersection(line_a, line_b) {
                    Some(LineIntersection::SinglePoint { intersection, .. }) => {
                        let pt = Point::new(intersection.x, intersection.y);
                        push_split(&mut splits, i, &pipe_a.segment, pt);
                        push_split(&mut splits, j, &pipe_b.segment, pt);
                    }
                    Some(LineIntersection::Collinear { intersection }) => {
                        let p1 = Point::new(intersection.start.x, intersection.start.y);
                        let p2 = Point::new(intersection.end.x, intersection.end.y);
                        for pt in [p1, p2] {
                            push_split(&mut splits, i, &pipe_a.segment, pt);
                            push_split(&mut splits, j, &pipe_b.segment, pt);
                        }
                    }
                    None => {
                        // Verifica junções quase-tocantes dentro de `snap_tolerance` nas extremidades.
                        for pt in [pipe_b.segment.start, pipe_b.segment.end] {
                            if pipe_a.segment.distance_to_point(&pt) <= tol {
                                let proj = project_point_on_segment(&pipe_a.segment, pt);
                                push_split(&mut splits, i, &pipe_a.segment, proj);
                            }
                        }
                        for pt in [pipe_a.segment.start, pipe_a.segment.end] {
                            if pipe_b.segment.distance_to_point(&pt) <= tol {
                                let proj = project_point_on_segment(&pipe_b.segment, pt);
                                push_split(&mut splits, j, &pipe_b.segment, proj);
                            }
                        }
                    }
                }
            }
        }

        // 4. Encaixe de nós explícitos (equipamentos/instrumentos/válvulas) às tubulações próximas via R*-tree.
        for (&node_idx, node) in explicit_indices.iter().zip(nodes.iter()) {
            let _ = node_idx;
            for seg_item in seg_index.within_distance(node.position, tol) {
                let pipe_i = seg_item.data;
                let proj = project_point_on_segment(&seg_item.segment, node.position);
                push_split(&mut splits, pipe_i, &seg_item.segment, proj);
            }
        }

        // 5. Mescla vértices coincidentes (dentro de `tol`) em nós do grafo, priorizando nós explícitos.
        let mut junction_index: PointIndex<NodeIndex> = PointIndex::new();
        let mut junction_counter = 0usize;

        let mut resolve_vertex = |pt: Point, layer: &str, graph: &mut PidGraph| -> NodeIndex {
            if let Some(found) = explicit_index.nearest(pt) {
                if found.point.distance_to(&pt) <= tol {
                    return found.data;
                }
            }
            if let Some(found) = junction_index.nearest(pt) {
                if found.point.distance_to(&pt) <= tol {
                    return found.data;
                }
            }
            junction_counter += 1;
            let idx = graph.add_pid_node(PidNode::new(
                format!("J-{junction_counter}"),
                NodeKind::Junction,
                pt.x,
                pt.y,
                layer,
            ));
            junction_index.insert(IndexedPoint::new(pt, idx));
            idx
        };

        // 6. Emite as arestas subdivididas de cada tubulação.
        for &(i, pipe) in &valid_pipes {
            let Some(pts) = splits.get_mut(&i) else {
                continue;
            };
            pts.sort_by(|a, b| a.0.total_cmp(&b.0));

            let mut dedup: Vec<(f64, Point)> = Vec::with_capacity(pts.len());
            for &(t, pt) in pts.iter() {
                if dedup
                    .last()
                    .is_none_or(|&(_, prev)| prev.distance_to(&pt) > tol * 0.5)
                {
                    dedup.push((t, pt));
                }
            }

            for pair in dedup.windows(2) {
                let [(_, p0), (_, p1)] = pair else {
                    continue;
                };
                let a = resolve_vertex(*p0, &pipe.layer, &mut pid_graph);
                let b = resolve_vertex(*p1, &pipe.layer, &mut pid_graph);
                if a == b {
                    continue;
                }
                let length = p0.distance_to(p1);
                if pid_graph.graph.find_edge(a, b).is_none() {
                    pid_graph.add_pipe_edge(
                        a,
                        b,
                        PipeEdge {
                            line_id: pipe.line_id.clone(),
                            layer: pipe.layer.clone(),
                            length,
                        },
                    );
                }
            }
        }

        // Marca junções de grau 1 como `Terminal`.
        let terminals: Vec<NodeIndex> = pid_graph
            .graph
            .node_indices()
            .filter(|&idx| {
                pid_graph
                    .graph
                    .node_weight(idx)
                    .is_some_and(|n| n.kind == NodeKind::Junction)
                    && pid_graph.graph.neighbors(idx).count() <= 1
            })
            .collect();
        for idx in terminals {
            if let Some(node) = pid_graph.graph.node_weight_mut(idx) {
                node.kind = NodeKind::Terminal;
            }
        }

        pid_graph
    }
}

impl Default for PidGraph {
    fn default() -> Self {
        Self::new()
    }
}

fn to_geo_line(seg: &Segment) -> Line<f64> {
    Line::new(
        Coord {
            x: seg.start.x,
            y: seg.start.y,
        },
        Coord {
            x: seg.end.x,
            y: seg.end.y,
        },
    )
}

fn project_point_on_segment(seg: &Segment, pt: Point) -> Point {
    let vx = seg.end.x - seg.start.x;
    let vy = seg.end.y - seg.start.y;
    let len_sq = vx * vx + vy * vy;
    if len_sq <= f64::EPSILON {
        return seg.start;
    }
    let t = (((pt.x - seg.start.x) * vx + (pt.y - seg.start.y) * vy) / len_sq).clamp(0.0, 1.0);
    Point::new(seg.start.x + t * vx, seg.start.y + t * vy)
}

fn push_split(
    splits: &mut HashMap<usize, Vec<(f64, Point)>>,
    seg_idx: usize,
    seg: &Segment,
    pt: Point,
) {
    let vx = seg.end.x - seg.start.x;
    let vy = seg.end.y - seg.start.y;
    let len_sq = vx * vx + vy * vy;
    if len_sq <= f64::EPSILON {
        return;
    }
    let t = (((pt.x - seg.start.x) * vx + (pt.y - seg.start.y) * vy) / len_sq).clamp(0.0, 1.0);
    if let Some(list) = splits.get_mut(&seg_idx) {
        list.push((t, pt));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_topology_with_t_junction_and_shortest_path() {
        let nodes = vec![
            PidNode::new("P-101", NodeKind::Equipment, 0.0, 0.0, "EQUIP"),
            PidNode::new("FT-101", NodeKind::Instrument, 100.0, 0.0, "INSTRUMENTS"),
            PidNode::new("V-201", NodeKind::Valve, 50.0, 40.0, "VALVES"),
            PidNode::new("ISOLATED", NodeKind::Equipment, 500.0, 500.0, "EQUIP"),
        ];
        // Linha horizontal P-101 -> FT-101 e derivação vertical em T no ponto (50, 0) até V-201.
        let pipes = vec![
            PipeSegmentInput::new(
                "L-01",
                "PROCESS",
                Point::new(0.0, 0.0),
                Point::new(100.0, 0.0),
            ),
            PipeSegmentInput::new(
                "L-02",
                "PROCESS",
                Point::new(50.0, 0.0),
                Point::new(50.0, 40.0),
            ),
        ];

        let graph = PidGraph::from_geometry(&nodes, &pipes, 1.0);
        let p101 = graph.find_node_by_label("P-101").expect("P-101");
        let ft101 = graph.find_node_by_label("FT-101").expect("FT-101");
        let v201 = graph.find_node_by_label("V-201").expect("V-201");
        let isolated = graph.find_node_by_label("ISOLATED").expect("ISOLATED");

        // 2 componentes conexos: a rede de processo (P-101, junção T, FT-101, V-201) + ISOLATED.
        assert_eq!(graph.connected_components(), 2);
        assert_eq!(graph.shortest_pipe_distance(p101, ft101), Some(100.0));
        assert_eq!(graph.shortest_pipe_distance(p101, v201), Some(90.0));
        assert_eq!(graph.shortest_pipe_distance(p101, isolated), None);
    }

    #[test]
    fn detects_crossing_pipes_via_geo_line_intersection() {
        let pipes = vec![
            PipeSegmentInput::new(
                "L-H",
                "PROCESS",
                Point::new(0.0, 50.0),
                Point::new(100.0, 50.0),
            ),
            PipeSegmentInput::new(
                "L-V",
                "PROCESS",
                Point::new(50.0, 0.0),
                Point::new(50.0, 100.0),
            ),
        ];
        let graph = PidGraph::from_geometry(&[], &pipes, 0.5);
        // 4 terminais + 1 junção central = 5 nós, 4 arestas, 1 componente conexo.
        assert_eq!(graph.node_count(), 5);
        assert_eq!(graph.edge_count(), 4);
        assert_eq!(graph.connected_components(), 1);
    }
}
