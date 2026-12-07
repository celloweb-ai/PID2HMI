//! Pre-Render & Pre-Export QA Gate (`qa_gate.rs`).
//!
//! Enforces ten deterministic structural, semantic, and geometric invariants on every
//! [`ProcessGraph`] + [`LayoutPlan`] + [`LayoutAudit`] before export:
//! 1. Zero orphan process nodes (every process equipment/valve has non-zero process connectivity)
//! 2. Inventory parity between IR subtypes and rendered entities (no silent omissions)
//! 3. Topological order preservation along every directed non-bypass/non-crossover process path
//! 4. Strict domain separation (UtilityLine / ControlSignal never touch process hydraulic ports)
//! 5. Zero geometric collisions (bounding boxes AND pipes vs equipment/faceplates/zone headers)
//! 6. `unique_tags_and_sheet_refs`: zero duplicate component tags or off-page connector sheet refs
//! 7. `class_prefix_consistency`: every component tag respects its IR subtype & declared class code
//! 8. `branch_segment_integrity`: zero branch drift — every branch tap stays strictly inside its IR segment `(u -> v)` in IR order
//! 9. `utility_target_validity`: `UtilityLine` never terminates at a logical instrument faceplate
//! 10. `label_symbol_clearance`: zero collisions between labels and valve bodies, vertical pipes, or zone headers + utility clearance

use crate::ir::PipeClass;
use crate::process_graph::{
    AllowedSimplificationEntry, EdgeDomain, NodeSubtype, ProcessGraph, SimplificationTargetKind,
};
use crate::stage3_layout::{LayoutPlan, PlacedBranchAnchor, Rect};
use crate::stage3_topology_layout::{graph_node_to_valve_node, subtype_to_equipment_kind};
use crate::stage4_collision::LayoutAudit;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QaGateViolationKind {
    OrphanProcessNode,
    InventoryParityMismatch,
    TopologicalOrderViolation,
    DomainBoundaryViolation,
    GeometricCollision,
    DuplicateTagOrSheetRef,
    ClassPrefixInconsistency,
    BranchSegmentDrift,
    InvalidUtilityTarget,
    LabelSymbolCollision,
    /// QA-P01: simplification entry unscoped, unjustified, dangling or of the wrong entity kind.
    InvalidSimplification,
    /// QA-P02: an expected IR connection (process/sample/control) was not rendered.
    MissingRenderedConnection,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QaGateViolation {
    pub kind: QaGateViolationKind,
    pub subject: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QaGateReport {
    pub passed: bool,
    pub checked_nodes: usize,
    pub checked_edges: usize,
    pub checked_paths: usize,
    pub violations: Vec<QaGateViolation>,
}

/// Extracts the leading alphabetic tag prefix (e.g. `"MOV-C1"` -> `"MOV"`, `"PUMP #01"` -> `"PUMP"`, `"TANK (A)"` -> `"TANK"`).
fn extract_tag_prefix(tag: &str) -> String {
    let trimmed = tag.trim().to_ascii_uppercase();
    // Handle optional numeric unit prefix like `10-MOV-C1` or `23-PI-001`
    let after_unit = if let Some(pos) = trimmed.find('-') {
        let head = &trimmed[..pos];
        if !head.is_empty() && head.chars().all(|c| c.is_ascii_digit()) {
            &trimmed[pos + 1..]
        } else {
            trimmed.as_str()
        }
    } else {
        trimmed.as_str()
    };
    after_unit
        .chars()
        .take_while(|c| c.is_ascii_alphabetic())
        .collect()
}

/// Extracts the suffix token immediately following the prefix and first separator (`-`, space, or `(`).
/// E.g. `"MOV-C1"` -> `"C1"`, `"V-K1B"` -> `"K1B"`, `"TANK (A)"` -> `"A"`.
fn extract_tag_class_suffix(tag: &str) -> String {
    let trimmed = tag.trim().to_ascii_uppercase();
    let after_unit = if let Some(pos) = trimmed.find('-') {
        let head = &trimmed[..pos];
        if !head.is_empty() && head.chars().all(|c| c.is_ascii_digit()) {
            &trimmed[pos + 1..]
        } else {
            trimmed.as_str()
        }
    } else {
        trimmed.as_str()
    };
    let rest: String = after_unit
        .chars()
        .skip_while(|c| c.is_ascii_alphabetic())
        .skip_while(|c| matches!(c, '-' | '_' | ' ' | '(' | '#'))
        .collect();
    rest
}

/// Canonical comparison form of a tag / line number (trimmed, upper-case, inner whitespace collapsed).
fn canonical_tag(raw: &str) -> String {
    raw.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_uppercase()
}

/// Leading enum-variant name of a `Debug` rendering (`"MotorOperated { .. }"` -> `"MotorOperated"`).
fn variant_name(dbg: &str) -> String {
    dbg.chars()
        .take_while(|c| c.is_ascii_alphanumeric())
        .collect()
}

fn subtype_matches_target_kind(sub: NodeSubtype, kind: SimplificationTargetKind) -> bool {
    match kind {
        SimplificationTargetKind::Equipment => sub.is_equipment(),
        SimplificationTargetKind::Valve => sub.is_valve(),
        SimplificationTargetKind::FlowElement => sub.is_flow_or_analyzer(),
        SimplificationTargetKind::Instrument => sub.is_instrument(),
        SimplificationTargetKind::Edge => false,
    }
}

/// QA-P01: validates every simplification entry individually and returns the exact set of node/edge
/// IDs authorized for omission. Invalid entries are reported and authorize nothing.
fn collect_authorized_omissions(
    graph: &ProcessGraph,
    violations: &mut Vec<QaGateViolation>,
) -> HashSet<String> {
    let mut authorized = HashSet::new();
    for entry in &graph.allowed_simplifications {
        let simp = match entry {
            AllowedSimplificationEntry::LegacyUnscoped(raw) => {
                violations.push(QaGateViolation {
                    kind: QaGateViolationKind::InvalidSimplification,
                    subject: raw.clone(),
                    message: format!(
                        "Legacy unscoped simplification '{raw}' rejected: entries must declare target_id, entity_kind, effect and justification (never a global parity bypass)"
                    ),
                });
                continue;
            }
            AllowedSimplificationEntry::Scoped(s) => s,
        };
        if simp.justification.trim().is_empty() {
            violations.push(QaGateViolation {
                kind: QaGateViolationKind::InvalidSimplification,
                subject: simp.target_id.clone(),
                message: format!(
                    "Simplification for '{}' has empty justification",
                    simp.target_id
                ),
            });
            continue;
        }
        let kind_ok = if simp.entity_kind == SimplificationTargetKind::Edge {
            graph.edges.iter().any(|e| e.id == simp.target_id)
        } else {
            match graph.nodes.iter().find(|n| n.id == simp.target_id) {
                Some(n) => {
                    if !subtype_matches_target_kind(n.subtype, simp.entity_kind) {
                        violations.push(QaGateViolation {
                            kind: QaGateViolationKind::InvalidSimplification,
                            subject: simp.target_id.clone(),
                            message: format!(
                                "Simplification declares '{}' as {:?} but IR subtype is {:?}",
                                simp.target_id, simp.entity_kind, n.subtype
                            ),
                        });
                        continue;
                    }
                    true
                }
                None => false,
            }
        };
        if !kind_ok {
            violations.push(QaGateViolation {
                kind: QaGateViolationKind::InvalidSimplification,
                subject: simp.target_id.clone(),
                message: format!(
                    "Simplification target '{}' ({:?}) does not exist in the process graph",
                    simp.target_id, simp.entity_kind
                ),
            });
            continue;
        }
        authorized.insert(simp.target_id.clone());
    }
    authorized
}

/// Multiset difference report for one entity category.
fn report_multiset_diff(
    category: &str,
    expected: Vec<(String, String)>,
    rendered: Vec<(String, String)>,
    violations: &mut Vec<QaGateViolation>,
) {
    let mut balance: HashMap<(String, String), i64> = HashMap::new();
    for k in expected {
        *balance.entry(k).or_insert(0) += 1;
    }
    for k in rendered {
        *balance.entry(k).or_insert(0) -= 1;
    }
    let mut diffs: Vec<_> = balance.into_iter().filter(|(_, n)| *n != 0).collect();
    diffs.sort();
    for ((tag, kind), n) in diffs {
        let message = if n > 0 {
            format!(
                "{category} '{tag}' ({kind}) expected in IR {n} more time(s) than rendered (omitted or wrong kind)"
            )
        } else {
            format!(
                "{category} '{tag}' ({kind}) rendered {} more time(s) than present in IR (duplicate, phantom or wrong kind)",
                -n
            )
        };
        violations.push(QaGateViolation {
            kind: QaGateViolationKind::InventoryParityMismatch,
            subject: tag,
            message,
        });
    }
}

/// QA-P02: 1-to-1 bijection between IR entities (minus individually authorized omissions) and the
/// rendered `LayoutPlan`, by canonical tag + kind. Catches omission+duplication with equal counts,
/// wrong subtype and phantom entities.
fn check_inventory_bijection(
    graph: &ProcessGraph,
    plan: &LayoutPlan,
    omitted: &HashSet<String>,
    violations: &mut Vec<QaGateViolation>,
) {
    let kept = || graph.nodes.iter().filter(|n| !omitted.contains(&n.id));

    let exp_eq = kept()
        .filter(|n| n.subtype.is_equipment())
        .map(|n| {
            (
                canonical_tag(&n.tag),
                format!("{:?}", subtype_to_equipment_kind(n.subtype)),
            )
        })
        .collect();
    let ren_eq = plan
        .equipment
        .iter()
        .map(|e| (canonical_tag(&e.node.tag), format!("{:?}", e.node.kind)))
        .collect();
    report_multiset_diff("Equipment", exp_eq, ren_eq, violations);

    let exp_valves = kept()
        .filter(|n| n.subtype.is_valve())
        .map(|n| {
            let vn = graph_node_to_valve_node(n);
            (
                canonical_tag(&n.tag),
                variant_name(&format!("{:?}", vn.kind)),
            )
        })
        .collect();
    let ren_valves = plan
        .valves
        .iter()
        .map(|v| {
            (
                canonical_tag(&v.node.tag),
                variant_name(&format!("{:?}", v.node.kind)),
            )
        })
        .collect();
    report_multiset_diff("Valve", exp_valves, ren_valves, violations);

    let exp_fe = kept()
        .filter(|n| n.subtype.is_flow_or_analyzer())
        .map(|n| (canonical_tag(&n.tag), "flow/analyzer".to_string()))
        .collect();
    let ren_fe = plan
        .flow_elements
        .iter()
        .map(|f| (canonical_tag(&f.node.tag), "flow/analyzer".to_string()))
        .collect();
    report_multiset_diff("Flow/analyzer element", exp_fe, ren_fe, violations);

    let exp_inst = kept()
        .filter(|n| n.subtype.is_instrument())
        .map(|n| (canonical_tag(&n.tag), "instrument".to_string()))
        .collect();
    let ren_inst = plan
        .instruments
        .iter()
        .map(|i| (canonical_tag(&i.node.tag), "instrument".to_string()))
        .collect();
    report_multiset_diff("Instrument", exp_inst, ren_inst, violations);
}

/// QA-P02: every expected ProcessPipe / SampleLine edge (by id) and ControlSignal edge
/// (by endpoint tags) whose endpoints were placed must be present in the rendered plan.
fn check_connection_parity(
    graph: &ProcessGraph,
    plan: &LayoutPlan,
    omitted: &HashSet<String>,
    violations: &mut Vec<QaGateViolation>,
) {
    let nodes_by_id = graph.node_map();
    let pipe_ids: HashSet<&str> = plan.pipes.iter().map(|p| p.id.as_str()).collect();
    let signal_pairs: HashSet<(String, String)> = plan
        .signals
        .iter()
        .map(|s| {
            let base_from = s.from_tag.split(':').next().unwrap_or("");
            (canonical_tag(base_from), canonical_tag(&s.to_tag))
        })
        .collect();

    for e in &graph.edges {
        if omitted.contains(&e.id) || omitted.contains(&e.from_node) || omitted.contains(&e.to_node)
        {
            continue;
        }
        let (Some(from_n), Some(to_n)) = (
            nodes_by_id.get(e.from_node.as_str()),
            nodes_by_id.get(e.to_node.as_str()),
        ) else {
            continue;
        };
        if !plan.node_positions.contains_key(&e.from_node)
            || !plan.node_positions.contains_key(&e.to_node)
        {
            continue;
        }
        let missing = match e.domain {
            EdgeDomain::ProcessPipe | EdgeDomain::SampleLine => {
                !e.id.is_empty() && !pipe_ids.contains(e.id.as_str())
            }
            EdgeDomain::ControlSignal => {
                let fwd = (canonical_tag(&from_n.tag), canonical_tag(&to_n.tag));
                let rev = (fwd.1.clone(), fwd.0.clone());
                !signal_pairs.contains(&fwd) && !signal_pairs.contains(&rev)
            }
            EdgeDomain::ReliefLine | EdgeDomain::UtilityLine => false,
        };
        if missing {
            violations.push(QaGateViolation {
                kind: QaGateViolationKind::MissingRenderedConnection,
                subject: e.id.clone(),
                message: format!(
                    "{:?} edge '{}' ({} -> {}) exists in IR but was not rendered",
                    e.domain, e.id, from_n.tag, to_n.tag
                ),
            });
        }
    }
}

/// QA-P04: indices of ProcessPipe edges that close a directed cycle (DFS back-edges), i.e.
/// structurally legitimate return/recycle paths. DFS starts from source nodes (in-degree 0) first so
/// the forward direction of the main flow is preserved.
fn structural_process_back_edges(graph: &ProcessGraph) -> HashSet<usize> {
    let mut adj: HashMap<&str, Vec<(usize, &str)>> = HashMap::new();
    let mut indeg: HashMap<&str, usize> = HashMap::new();
    for (i, e) in graph.edges.iter().enumerate() {
        if e.domain != EdgeDomain::ProcessPipe {
            continue;
        }
        adj.entry(e.from_node.as_str())
            .or_default()
            .push((i, e.to_node.as_str()));
        *indeg.entry(e.to_node.as_str()).or_insert(0) += 1;
        indeg.entry(e.from_node.as_str()).or_insert(0);
    }
    let mut order: Vec<&str> = graph
        .nodes
        .iter()
        .map(|n| n.id.as_str())
        .filter(|id| indeg.contains_key(id))
        .collect();
    order.sort_by_key(|id| (indeg.get(id).copied().unwrap_or(0) != 0) as u8);

    // 0 = unvisited, 1 = on stack, 2 = done
    let mut state: HashMap<&str, u8> = HashMap::new();
    let mut back = HashSet::new();
    for &start in &order {
        if state.get(start).copied().unwrap_or(0) != 0 {
            continue;
        }
        let mut stack: Vec<(&str, usize)> = vec![(start, 0)];
        state.insert(start, 1);
        while let Some(&mut (node, ref mut next)) = stack.last_mut() {
            let succ = adj.get(node).map(|v| v.as_slice()).unwrap_or(&[]);
            if *next < succ.len() {
                let (ei, to) = succ[*next];
                *next += 1;
                match state.get(to).copied().unwrap_or(0) {
                    0 => {
                        state.insert(to, 1);
                        stack.push((to, 0));
                    }
                    1 => {
                        back.insert(ei);
                    }
                    _ => {}
                }
            } else {
                state.insert(node, 2);
                stack.pop();
            }
        }
    }
    back
}

/// Runs all 10 deterministic pre-render QA Gate invariants against `graph`, `plan`, and `audit`.
pub fn validate_pre_render(
    graph: &ProcessGraph,
    plan: &LayoutPlan,
    audit: &LayoutAudit,
) -> QaGateReport {
    let mut violations = Vec::new();
    let nodes_by_id = graph.node_map();

    // 1. ZERO ORPHAN PROCESS NODES
    let mut proc_degree: HashMap<&str, usize> = HashMap::new();
    let mut relief_degree: HashMap<&str, usize> = HashMap::new();
    let mut sample_degree: HashMap<&str, usize> = HashMap::new();

    for e in &graph.edges {
        match e.domain {
            EdgeDomain::ProcessPipe => {
                *proc_degree.entry(e.from_node.as_str()).or_insert(0) += 1;
                *proc_degree.entry(e.to_node.as_str()).or_insert(0) += 1;
            }
            EdgeDomain::ReliefLine => {
                *relief_degree.entry(e.from_node.as_str()).or_insert(0) += 1;
                *relief_degree.entry(e.to_node.as_str()).or_insert(0) += 1;
            }
            EdgeDomain::SampleLine => {
                *sample_degree.entry(e.from_node.as_str()).or_insert(0) += 1;
                *sample_degree.entry(e.to_node.as_str()).or_insert(0) += 1;
            }
            EdgeDomain::UtilityLine | EdgeDomain::ControlSignal => {}
        }
    }

    for n in &graph.nodes {
        let pd = proc_degree.get(n.id.as_str()).copied().unwrap_or(0);
        let rd = relief_degree.get(n.id.as_str()).copied().unwrap_or(0);
        let sd = sample_degree.get(n.id.as_str()).copied().unwrap_or(0);

        if n.subtype.requires_process_connection() && pd == 0 {
            violations.push(QaGateViolation {
                kind: QaGateViolationKind::OrphanProcessNode,
                subject: n.tag.clone(),
                message: format!(
                    "Process component '{}' ({:?}) has 0 ProcessPipe connections (floating/orphan node)",
                    n.tag, n.subtype
                ),
            });
        } else if n.subtype.requires_relief_connection() && (rd + pd) == 0 {
            violations.push(QaGateViolation {
                kind: QaGateViolationKind::OrphanProcessNode,
                subject: n.tag.clone(),
                message: format!(
                    "Relief device '{}' ({:?}) has 0 ReliefLine/ProcessPipe connections",
                    n.tag, n.subtype
                ),
            });
        } else if n.subtype == NodeSubtype::ConductivityCell && (sd + pd) == 0 {
            violations.push(QaGateViolation {
                kind: QaGateViolationKind::OrphanProcessNode,
                subject: n.tag.clone(),
                message: format!(
                    "Analyzer cell '{}' has 0 SampleLine/ProcessPipe connections",
                    n.tag
                ),
            });
        }
    }

    // 2a. QA-P01 — PER-ENTITY SIMPLIFICATIONS. Every entry must be scoped to one existing
    //     entity of the declared kind and carry a non-empty justification. Legacy unscoped
    //     strings are rejected and NEVER disable parity globally.
    let authorized_omissions = collect_authorized_omissions(graph, &mut violations);

    // 2b. QA-P02 — INVENTORY PARITY by 1-to-1 canonical (tag, kind) bijection per category.
    check_inventory_bijection(graph, plan, &authorized_omissions, &mut violations);

    // 2c. QA-P02 — CONNECTION PARITY: every expected process/sample/control edge must be rendered.
    if plan.is_topology_driven {
        check_connection_parity(graph, plan, &authorized_omissions, &mut violations);
    }

    // 3. TOPOLOGICAL ORDER FIDELITY along directed horizontal process paths (QA-P04).
    //    Legitimate return paths are identified STRUCTURALLY (DFS back-edges of the directed
    //    ProcessPipe graph) or by the explicit `is_return_path` flag — never by line-number text.
    let structural_back_edges = structural_process_back_edges(graph);
    let mut checked_paths = 0usize;
    for (edge_idx, e) in graph.edges.iter().enumerate() {
        if e.domain != EdgeDomain::ProcessPipe || e.is_crossover || e.is_bypass {
            continue;
        }
        if let (Some(&(x0, y0)), Some(&(x1, y1))) = (
            plan.node_positions.get(&e.from_node),
            plan.node_positions.get(&e.to_node),
        ) {
            let is_legit_return = e.is_return_path || structural_back_edges.contains(&edge_idx);
            if (y0 - y1).abs() < 12.0 && !is_legit_return {
                checked_paths += 1;
                if x1 <= x0 + 1.0 {
                    violations.push(QaGateViolation {
                        kind: QaGateViolationKind::TopologicalOrderViolation,
                        subject: e.id.clone(),
                        message: format!(
                            "Process edge '{}' ({} -> {}) reversed horizontal order: from_x={:.1}, to_x={:.1}",
                            e.id, e.from_node, e.to_node, x0, x1
                        ),
                    });
                }
            }
        }
    }

    // 4. STRICT DOMAIN SEPARATION (UtilityLine / ControlSignal NEVER touch process hydraulic ports)
    for e in &graph.edges {
        if matches!(
            e.domain,
            EdgeDomain::UtilityLine | EdgeDomain::ControlSignal
        ) {
            if let Some(from_n) = nodes_by_id.get(e.from_node.as_str()) {
                let role = from_n.port_role(&e.from_port);
                if role.is_process_hydraulic() {
                    violations.push(QaGateViolation {
                        kind: QaGateViolationKind::DomainBoundaryViolation,
                        subject: e.id.clone(),
                        message: format!(
                            "{:?} edge '{}' illegally leaves process hydraulic port '{}:{}' ({:?})",
                            e.domain, e.id, e.from_node, e.from_port, role
                        ),
                    });
                }
            }
            if let Some(to_n) = nodes_by_id.get(e.to_node.as_str()) {
                let role = to_n.port_role(&e.to_port);
                if role.is_process_hydraulic() {
                    violations.push(QaGateViolation {
                        kind: QaGateViolationKind::DomainBoundaryViolation,
                        subject: e.id.clone(),
                        message: format!(
                            "{:?} edge '{}' illegally enters process hydraulic port '{}:{}' ({:?})",
                            e.domain, e.id, e.to_node, e.to_port, role
                        ),
                    });
                }
            }
        }
    }

    // 5. ZERO GEOMETRIC COLLISIONS (LayoutAudit residual overlaps + pipes vs equipment/faceplates/zone headers)
    for ov in &audit.residual_overlaps {
        violations.push(QaGateViolation {
            kind: QaGateViolationKind::GeometricCollision,
            subject: format!("{} <-> {}", ov.a_id, ov.b_id),
            message: format!(
                "Residual bounding-box overlap between '{}' and '{}' ({:.1} px²)",
                ov.a_id, ov.b_id, ov.area_px2
            ),
        });
    }

    for pipe in &plan.pipes {
        for (seg_idx, win) in pipe.points.windows(2).enumerate() {
            let (x1, y1) = win[0];
            let (x2, y2) = win[1];
            let seg_rect = Rect::new(
                x1.min(x2) - 2.0,
                y1.min(y2) - 2.0,
                (x1 - x2).abs().max(2.0) + 4.0,
                (y1 - y2).abs().max(2.0) + 4.0,
            );
            // Instrument faceplate interior check (shrunk 6px so legitimate boundary touch is allowed)
            for inst in &plan.instruments {
                let inner = inst.rect.expanded(-6.0);
                if seg_rect.intersection_area(&inner) > 2.0 {
                    violations.push(QaGateViolation {
                        kind: QaGateViolationKind::GeometricCollision,
                        subject: format!("{}:seg{} <-> inst:{}", pipe.id, seg_idx, inst.node.tag),
                        message: format!(
                            "Pipe '{}' segment {} cuts through instrument faceplate '{}'",
                            pipe.id, seg_idx, inst.node.tag
                        ),
                    });
                }
            }
            // Equipment body interior check (shrunk 10px so nozzle attachment at body border is allowed)
            for eq in &plan.equipment {
                let inner = eq.body_rect.expanded(-10.0);
                if seg_rect.intersection_area(&inner) > 2.0 {
                    violations.push(QaGateViolation {
                        kind: QaGateViolationKind::GeometricCollision,
                        subject: format!("{}:seg{} <-> eq:{}", pipe.id, seg_idx, eq.node.tag),
                        message: format!(
                            "Pipe '{}' segment {} cuts through equipment body '{}'",
                            pipe.id, seg_idx, eq.node.tag
                        ),
                    });
                }
            }
            // Horizontal pipe segment vs zone header title bar check
            if (y1 - y2).abs() < 1.0 && (x2 - x1).abs() > 20.0 {
                for z in &plan.zones {
                    let hdr_bar = Rect::new(z.rect.x + 8.0, z.rect.y + 2.0, z.rect.w - 16.0, 28.0);
                    if seg_rect.intersection_area(&hdr_bar) > 4.0 {
                        violations.push(QaGateViolation {
                            kind: QaGateViolationKind::GeometricCollision,
                            subject: format!("{}:seg{} <-> zone-hdr:{}", pipe.id, seg_idx, z.id),
                            message: format!(
                                "Horizontal pipe '{}' cuts through header bar of zone '{}'",
                                pipe.id, z.id
                            ),
                        });
                    }
                }
            }
        }
    }

    // 6. `unique_tags_and_sheet_refs`: Zero duplicate process component tags or off-page sheet refs
    let mut seen_tags: HashSet<String> = HashSet::new();
    for n in &graph.nodes {
        if n.subtype.is_terminal() {
            continue;
        }
        let key = n.tag.trim().to_ascii_uppercase();
        if key.is_empty() {
            violations.push(QaGateViolation {
                kind: QaGateViolationKind::DuplicateTagOrSheetRef,
                subject: n.id.clone(),
                message: format!("Component '{}' ({:?}) has empty tag", n.id, n.subtype),
            });
        } else if !seen_tags.insert(key.clone()) {
            violations.push(QaGateViolation {
                kind: QaGateViolationKind::DuplicateTagOrSheetRef,
                subject: n.tag.clone(),
                message: format!("Duplicate component tag '{}' detected on display", n.tag),
            });
        }
    }

    // QA-P03: a connector's identity is the composite key (direction, line, title, sheet_ref).
    // Two distinct lines (or an inbound and an outbound connector) may legitimately reference the
    // same destination sheet; only truly identical connectors are duplicates.
    let mut seen_connectors: HashSet<(String, String, String, String)> = HashSet::new();
    for conn in &plan.connectors {
        let sref = conn.node.sheet_ref.trim().to_ascii_uppercase();
        if sref.is_empty() {
            violations.push(QaGateViolation {
                kind: QaGateViolationKind::DuplicateTagOrSheetRef,
                subject: conn.node.title.clone(),
                message: format!(
                    "Off-page connector '{}' has empty sheet_ref",
                    conn.node.title
                ),
            });
            continue;
        }
        let key = (
            format!("{:?}", conn.node.direction),
            canonical_tag(&conn.node.line_number),
            conn.node.title.trim().to_ascii_uppercase(),
            sref.clone(),
        );
        if !seen_connectors.insert(key) {
            violations.push(QaGateViolation {
                kind: QaGateViolationKind::DuplicateTagOrSheetRef,
                subject: format!("SH {sref}"),
                message: format!(
                    "Duplicate off-page connector '{}' (line '{}', SH {sref}, {:?}) rendered more than once",
                    conn.node.title, conn.node.line_number, conn.node.direction
                ),
            });
        }
    }

    // 7. `class_prefix_consistency`: Tag prefix must match IR subtype & declared class_code
    let mut class_owners: HashMap<String, NodeSubtype> = HashMap::new();
    for n in &graph.nodes {
        if let Some(cls) = &n.class_code {
            let cls_up = cls.trim().to_ascii_uppercase();
            if !cls_up.is_empty() {
                if let Some(&prev_sub) = class_owners.get(&cls_up) {
                    if prev_sub != n.subtype {
                        violations.push(QaGateViolation {
                            kind: QaGateViolationKind::ClassPrefixInconsistency,
                            subject: n.tag.clone(),
                            message: format!(
                                "Class code '{}' conflict: assigned to both {:?} and {:?} ('{}')",
                                cls_up, prev_sub, n.subtype, n.tag
                            ),
                        });
                    }
                } else {
                    class_owners.insert(cls_up, n.subtype);
                }
            }
        }
    }

    for n in &graph.nodes {
        if n.subtype.is_terminal() {
            continue;
        }
        let expected = n.subtype.expected_tag_prefixes();
        if !expected.is_empty() {
            let pref = extract_tag_prefix(&n.tag);
            if !expected.contains(&pref.as_str()) {
                violations.push(QaGateViolation {
                    kind: QaGateViolationKind::ClassPrefixInconsistency,
                    subject: n.tag.clone(),
                    message: format!(
                        "Tag '{}' has prefix '{}' which is inconsistent with IR subtype {:?} (expected one of {:?})",
                        n.tag, pref, n.subtype, expected
                    ),
                });
            }
        }
        if let Some(cls) = &n.class_code {
            let cls_up = cls.trim().to_ascii_uppercase();
            if !cls_up.is_empty() {
                let suffix = extract_tag_class_suffix(&n.tag);
                if !suffix.starts_with(&cls_up) {
                    violations.push(QaGateViolation {
                        kind: QaGateViolationKind::ClassPrefixInconsistency,
                        subject: n.tag.clone(),
                        message: format!(
                            "Tag '{}' (suffix '{}') contradicts declared IR class_code '{}' for {:?}",
                            n.tag, suffix, cls_up, n.subtype
                        ),
                    });
                }
            }
        }
    }

    // 8. `branch_segment_integrity`: Every placed branch tap stays strictly inside its IR segment `(u -> v)` in IR order
    let mut anchors_by_segment: HashMap<(&str, &str), Vec<&PlacedBranchAnchor>> = HashMap::new();
    for anchor in &plan.branch_anchors {
        if let (Some(&(ux, _)), Some(&(vx, _))) = (
            plan.node_positions.get(&anchor.from_node),
            plan.node_positions.get(&anchor.to_node),
        ) {
            if vx > ux + 4.0 && (anchor.tap_x < ux - 2.0 || anchor.tap_x > vx + 2.0) {
                violations.push(QaGateViolation {
                    kind: QaGateViolationKind::BranchSegmentDrift,
                    subject: anchor.branch_id.clone(),
                    message: format!(
                        "Branch '{}' ({}) drifted outside IR segment ({} [{:.1}] -> {} [{:.1}]): tap_x={:.1}",
                        anchor.branch_id, anchor.kind, anchor.from_node, ux, anchor.to_node, vx, anchor.tap_x
                    ),
                });
            }
        }
        anchors_by_segment
            .entry((anchor.from_node.as_str(), anchor.to_node.as_str()))
            .or_default()
            .push(anchor);
    }
    for ((u, v), list) in &anchors_by_segment {
        for i in 0..list.len() {
            for j in 0..list.len() {
                if list[i].order_index < list[j].order_index && list[i].tap_x >= list[j].tap_x {
                    violations.push(QaGateViolation {
                        kind: QaGateViolationKind::BranchSegmentDrift,
                        subject: format!("{} vs {}", list[i].branch_id, list[j].branch_id),
                        message: format!(
                            "Branch order drifted on segment ({} -> {}): '{}' (order {}, x={:.1}) must stay upstream of '{}' (order {}, x={:.1})",
                            u, v, list[i].branch_id, list[i].order_index, list[i].tap_x, list[j].branch_id, list[j].order_index, list[j].tap_x
                        ),
                    });
                }
            }
        }
    }

    // 9. `utility_target_validity`: UtilityLine MUST terminate at physical utility consumers, NEVER logical faceplates
    for e in &graph.edges {
        if e.domain != EdgeDomain::UtilityLine {
            continue;
        }
        if let Some(to_n) = nodes_by_id.get(e.to_node.as_str()) {
            let valid_physical = to_n.subtype.is_physical_utility_consumer()
                || to_n.subtype == NodeSubtype::JunctionTee;
            if to_n.subtype.is_instrument() || !valid_physical {
                violations.push(QaGateViolation {
                    kind: QaGateViolationKind::InvalidUtilityTarget,
                    subject: format!("{} -> {}", e.from_node, to_n.tag),
                    message: format!(
                        "UtilityLine '{}' illegally terminates at '{}' ({:?}); utilities must target physical pneumatic/I/P consumers, not logical faceplates or process bodies",
                        e.id, to_n.tag, to_n.subtype
                    ),
                });
            }
        }
    }

    // 10. `label_symbol_clearance`: Zero collisions between labels and valve bodies, vertical pipes, or zone headers
    //     + minimum clearance (>= 10px) for utility tracks against zone headers and faceplates!
    let pipe_seg_rects: Vec<(&str, Rect)> = plan
        .pipes
        .iter()
        .flat_map(|p| {
            p.points.windows(2).map(move |w| {
                let (x1, y1) = w[0];
                let (x2, y2) = w[1];
                (
                    p.id.as_str(),
                    Rect::new(
                        x1.min(x2) - 2.0,
                        y1.min(y2) - 2.0,
                        (x1 - x2).abs().max(2.0) + 4.0,
                        (y1 - y2).abs().max(2.0) + 4.0,
                    ),
                )
            })
        })
        .collect();

    for v in &plan.valves {
        // Valve tag must NEVER collide with ANY valve body (including its own!)
        for other_v in &plan.valves {
            if v.label_rect.intersection_area(&other_v.body_rect) > 4.0 {
                violations.push(QaGateViolation {
                    kind: QaGateViolationKind::LabelSymbolCollision,
                    subject: format!(
                        "valve-tag:{} <-> valve-body:{}",
                        v.node.tag, other_v.node.tag
                    ),
                    message: format!(
                        "Valve tag '{}' collides with valve symbol '{}'",
                        v.node.tag, other_v.node.tag
                    ),
                });
            }
        }
        // Valve tag must NEVER collide with its own PI Vision position/status chip!
        if let Some(chip) = v.chip_rect {
            if v.label_rect.intersection_area(&chip) > 4.0 {
                violations.push(QaGateViolation {
                    kind: QaGateViolationKind::LabelSymbolCollision,
                    subject: format!("valve-tag:{} <-> valve-chip:{}", v.node.tag, v.node.tag),
                    message: format!(
                        "Valve tag '{}' collides with its own PI Vision chip",
                        v.node.tag
                    ),
                });
            }
        }
        // Vertical valve tag must NEVER cross a pipe segment
        if v.is_vertical {
            for &(pid, prect) in &pipe_seg_rects {
                if v.label_rect.intersection_area(&prect) > 6.0 {
                    violations.push(QaGateViolation {
                        kind: QaGateViolationKind::LabelSymbolCollision,
                        subject: format!("valve-tag:{} <-> pipe:{}", v.node.tag, pid),
                        message: format!(
                            "Vertical valve tag '{}' collides with pipe segment '{}'",
                            v.node.tag, pid
                        ),
                    });
                }
            }
        }
        // Valve tag must NEVER collide with zone header bars
        for z in &plan.zones {
            let hdr_bar = Rect::new(z.rect.x + 8.0, z.rect.y + 2.0, z.rect.w - 16.0, 28.0);
            if v.label_rect.intersection_area(&hdr_bar) > 4.0 {
                violations.push(QaGateViolation {
                    kind: QaGateViolationKind::LabelSymbolCollision,
                    subject: format!("valve-tag:{} <-> zone-hdr:{}", v.node.tag, z.id),
                    message: format!(
                        "Valve tag '{}' collides with header bar of zone '{}'",
                        v.node.tag, z.id
                    ),
                });
            }
        }
    }

    // Utility line clearance against zone header bars & instrument faceplates (>= 10px margin)
    for pipe in plan.pipes.iter().filter(|p| p.class == PipeClass::Utility) {
        for (seg_idx, win) in pipe.points.windows(2).enumerate() {
            let (x1, y1) = win[0];
            let (x2, y2) = win[1];
            let seg_rect = Rect::new(
                x1.min(x2) - 2.0,
                y1.min(y2) - 2.0,
                (x1 - x2).abs().max(2.0) + 4.0,
                (y1 - y2).abs().max(2.0) + 4.0,
            );
            for inst in &plan.instruments {
                if seg_rect.intersection_area(&inst.rect.expanded(10.0)) > 4.0 {
                    violations.push(QaGateViolation {
                        kind: QaGateViolationKind::LabelSymbolCollision,
                        subject: format!("{}:seg{} <-> inst:{}", pipe.id, seg_idx, inst.node.tag),
                        message: format!(
                            "Utility line '{}' violates minimum 10px clearance near faceplate '{}'",
                            pipe.id, inst.node.tag
                        ),
                    });
                }
            }
            if (y1 - y2).abs() < 1.0 && (x2 - x1).abs() > 20.0 {
                for z in &plan.zones {
                    let hdr_bar = Rect::new(z.rect.x, z.rect.y - 10.0, z.rect.w, 48.0);
                    if seg_rect.intersection_area(&hdr_bar) > 4.0 {
                        violations.push(QaGateViolation {
                            kind: QaGateViolationKind::LabelSymbolCollision,
                            subject: format!("{}:seg{} <-> zone-hdr:{}", pipe.id, seg_idx, z.id),
                            message: format!(
                                "Utility line '{}' violates minimum 10px clearance near zone header '{}'",
                                pipe.id, z.id
                            ),
                        });
                    }
                }
            }
        }
    }

    QaGateReport {
        passed: violations.is_empty(),
        checked_nodes: graph.nodes.len(),
        checked_edges: graph.edges.len(),
        checked_paths,
        violations,
    }
}
