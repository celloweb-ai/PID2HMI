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
    /// EXP-P01: SVG <-> overlay manifest box parity, canvas bounds, scale or empty-box violation.
    ExportIntegrity,
    /// EXP-P01: a PSD/ESD/FGS badge is rendered without an explicitly confirmed safety function.
    UnconfirmedSafetyBadge,
    /// EXP-P01: live alarm colours baked into a static background.
    BakedAlarmColor,
    /// ALM-P01: numeric alarm limits not strictly ordered LL < L < H < HH.
    AlarmLimitOrder,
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

/// Extracts the leading alphabetic tag prefix (e.g. `"MOV-C1"` -> `"MOV"`, `"01A-P-101"` -> `"P"`, `"PUMP #01"` -> `"PUMP"`, `"TANK (A)"` -> `"TANK"`).
fn extract_tag_prefix(tag: &str) -> String {
    let trimmed = tag.trim().to_ascii_uppercase();
    // Handle optional numeric or alphanumeric unit prefix like `10-MOV-C1`, `23-PI-001`, `01A-P-101`
    let after_unit = if let Some(pos) = trimmed.find('-') {
        let head = &trimmed[..pos];
        let tail = &trimmed[pos + 1..];
        let head_is_unit = !head.is_empty()
            && head.len() <= 5
            && head.chars().any(|c| c.is_ascii_digit())
            && head.chars().all(|c| c.is_ascii_alphanumeric())
            && tail.chars().next().is_some_and(|c| c.is_ascii_alphabetic());
        if head_is_unit {
            tail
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
/// E.g. `"MOV-C1"` -> `"C1"`, `"01A-V-K1B"` -> `"K1B"`, `"TANK (A)"` -> `"A"`.
fn extract_tag_class_suffix(tag: &str) -> String {
    let trimmed = tag.trim().to_ascii_uppercase();
    let after_unit = if let Some(pos) = trimmed.find('-') {
        let head = &trimmed[..pos];
        let tail = &trimmed[pos + 1..];
        let head_is_unit = !head.is_empty()
            && head.len() <= 5
            && head.chars().any(|c| c.is_ascii_digit())
            && head.chars().all(|c| c.is_ascii_alphanumeric())
            && tail.chars().next().is_some_and(|c| c.is_ascii_alphabetic());
        if head_is_unit {
            tail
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

// ============================================================================
// EXP-P01 / ALM-P01 — UNIFIED BLOCKING PRE-WRITE EXPORT GATE
// ============================================================================

/// Result of the blocking pre-write export gate. Artifacts MUST NOT be written when
/// `passed == false`. `warnings` are non-blocking but must be surfaced to the user.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ExportValidationReport {
    pub passed: bool,
    pub blocking_violations: Vec<QaGateViolation>,
    pub warnings: Vec<String>,
}

impl ExportValidationReport {
    /// One-line human summary of the blocking violations (for error messages).
    pub fn blocking_summary(&self) -> String {
        self.blocking_violations
            .iter()
            .take(12)
            .map(|v| format!("[{:?}] {}", v.kind, v.message))
            .collect::<Vec<_>>()
            .join("; ")
    }
}

use crate::design_constants::{
    CANVAS_H, CANVAS_W, PI_VISION_SCALE, PNG_4K_HEIGHT, PNG_4K_WIDTH, PNG_PIVISION_HEIGHT,
    PNG_PIVISION_WIDTH, SAFETY_BADGE_ESD_HEX, SAFETY_BADGE_FGS_HEX, SAFETY_BADGE_PSD_HEX,
};

const SCALE_TOLERANCE_PX: f64 = 0.1 + 1e-6;
const SVG_MANIFEST_TOLERANCE_PX: f64 = 0.11;
const BAKED_ALARM_COLORS: [&str; 10] = [
    "#EE3124",
    "#FF0000",
    "#F00",
    "#00FF00",
    "#0F0",
    "#FFFF00",
    "#FF0",
    "RGB(255,0,0)",
    "RGB(0,255,0)",
    "RGB(238,49,36)",
];

/// Checks whether a forbidden live alarm colour appears inside any SVG style attribute
/// (`fill`, `stroke`, `stop-color`, `style`) — ignoring text node content.
fn svg_contains_baked_alarm_color(svg: &str, color_upper: &str) -> bool {
    let mut rest = svg;
    while let Some(open) = rest.find('<') {
        let after = &rest[open + 1..];
        let Some(close) = after.find('>') else { break };
        let tag_body = &after[..close];
        if !tag_body.starts_with('/') && !tag_body.starts_with('!') && !tag_body.starts_with('?') {
            for attr in ["fill", "stroke", "stop-color", "style"] {
                if let Some(val) = xml_attr(tag_body, attr) {
                    let norm: String = val
                        .chars()
                        .filter(|c| !c.is_whitespace())
                        .collect::<String>()
                        .to_ascii_uppercase();
                    if norm == color_upper || (attr == "style" && norm.contains(color_upper)) {
                        return true;
                    }
                }
            }
        }
        rest = &after[close + 1..];
    }
    false
}

fn xml_unescape(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

fn xml_attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let needle = format!(" {name}=\"");
    let start = tag.find(&needle)? + needle.len();
    let end = tag[start..].find('"')? + start;
    Some(&tag[start..end])
}

fn xml_attr_f64(tag: &str, name: &str) -> Option<f64> {
    xml_attr(tag, name).and_then(|v| v.trim().parse::<f64>().ok())
}

/// `(slot, x, y, w, h)` for every `<rect ... data-pi-vision-slot="...">` in the SVG.
fn svg_value_slots(svg: &str) -> Vec<(String, f64, f64, f64, f64)> {
    let mut out = Vec::new();
    let mut rest = svg;
    while let Some(pos) = rest.find("<rect ") {
        let after = &rest[pos..];
        let Some(end) = after.find('>') else { break };
        let tag = &after[..end];
        if let Some(slot) = xml_attr(tag, "data-pi-vision-slot") {
            if let (Some(x), Some(y), Some(w), Some(h)) = (
                xml_attr_f64(tag, "x"),
                xml_attr_f64(tag, "y"),
                xml_attr_f64(tag, "width"),
                xml_attr_f64(tag, "height"),
            ) {
                out.push((xml_unescape(slot), x, y, w, h));
            }
        }
        rest = &after[end..];
    }
    out
}

/// Approximate bounding boxes `(content, rect)` of every `<text>` element in the SVG.
fn svg_text_boxes(svg: &str) -> Vec<(String, Rect)> {
    let mut out = Vec::new();
    let mut rest = svg;
    while let Some(pos) = rest.find("<text ") {
        let after = &rest[pos..];
        let Some(end) = after.find('>') else { break };
        let tag = &after[..end];
        let body_start = end + 1;
        let body_end = after[body_start..]
            .find("</text>")
            .map(|e| e + body_start)
            .unwrap_or(body_start);
        let content = xml_unescape(after[body_start..body_end].trim());
        if let (Some(x), Some(y)) = (xml_attr_f64(tag, "x"), xml_attr_f64(tag, "y")) {
            if !content.is_empty() {
                let fs = xml_attr_f64(tag, "font-size").unwrap_or(14.0);
                let bold = xml_attr(tag, "font-weight").is_some_and(|w| w.starts_with('7'));
                let w = crate::stage3_layout::estimate_text_width(&content, fs, bold);
                let x0 = match xml_attr(tag, "text-anchor") {
                    Some("middle") => x - w * 0.5,
                    Some("end") => x - w,
                    _ => x,
                };
                out.push((content, Rect::new(x0, y - fs * 0.78, w, fs * 0.95)));
            }
        }
        rest = &after[body_end.max(end)..];
    }
    out
}

fn seg_rect(a: (f64, f64), b: (f64, f64)) -> Rect {
    Rect::new(
        a.0.min(b.0) - 1.0,
        a.1.min(b.1) - 1.0,
        (a.0 - b.0).abs().max(1.0) + 2.0,
        (a.1 - b.1).abs().max(1.0) + 2.0,
    )
}

/// Blocking pre-write export gate (EXP-P01 / ALM-P01), applied to BOTH topology-driven and legacy
/// models. Must run BEFORE any SVG/PNG/JPG/JSON/ZIP artifact is written to disk.
pub fn validate_export_pre_write(
    model: &crate::ir::HmiModel,
    plan: &LayoutPlan,
    audit: &LayoutAudit,
    rendered: &crate::stage5_svg::SvgRenderOutput,
) -> ExportValidationReport {
    use crate::ir::{AttachmentRef, SafetyConfirmation, TopologyConfidence};

    let mut blocking: Vec<QaGateViolation> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    let mut push = |kind: QaGateViolationKind, subject: String, message: String| {
        blocking.push(QaGateViolation {
            kind,
            subject,
            message,
        })
    };

    // 0. Topology QA Gate (when typed process graph exists) OR Flat-Model Parity & Collision Gate.
    let mut topo_violations = Vec::new();
    if let Some(pg) = &model.process_graph {
        topo_violations = validate_pre_render(pg, plan, audit).violations;
    } else {
        // Flat/legacy models: residual overlaps, inventory parity, and duplicate tags are blocking.
        for ov in &audit.residual_overlaps {
            push(
                QaGateViolationKind::GeometricCollision,
                format!("{} <-> {}", ov.a_id, ov.b_id),
                format!(
                    "Residual bounding-box overlap between '{}' and '{}' ({:.1} px²)",
                    ov.a_id, ov.b_id, ov.area_px2
                ),
            );
        }

        // Inventory parity for flat models (no silent omissions of instruments/valves/equipment/FE).
        let placed_insts: HashSet<String> = plan
            .instruments
            .iter()
            .map(|i| crate::ir::normalize_tag_canonical(&i.node.tag))
            .collect();
        for inst in &model.instruments {
            let norm = crate::ir::normalize_tag_canonical(&inst.tag);
            if !norm.is_empty() && !placed_insts.contains(&norm) {
                push(
                    QaGateViolationKind::InventoryParityMismatch,
                    inst.tag.clone(),
                    format!(
                        "Instrument '{}' in model was omitted from LayoutPlan",
                        inst.tag
                    ),
                );
            }
        }
        let placed_valves: HashSet<String> = plan
            .valves
            .iter()
            .map(|v| crate::ir::normalize_tag_canonical(&v.node.tag))
            .collect();
        for v in &model.valves {
            let norm = crate::ir::normalize_tag_canonical(&v.tag);
            if !norm.is_empty() && !placed_valves.contains(&norm) {
                push(
                    QaGateViolationKind::InventoryParityMismatch,
                    v.tag.clone(),
                    format!("Valve '{}' in model was omitted from LayoutPlan", v.tag),
                );
            }
        }
        let placed_eq: HashSet<String> = plan
            .equipment
            .iter()
            .map(|e| crate::ir::normalize_tag_canonical(&e.node.tag))
            .collect();
        for eq in &model.equipment {
            let norm = crate::ir::normalize_tag_canonical(&eq.tag);
            if !norm.is_empty() && !placed_eq.contains(&norm) {
                push(
                    QaGateViolationKind::InventoryParityMismatch,
                    eq.tag.clone(),
                    format!(
                        "Equipment '{}' in model was omitted from LayoutPlan",
                        eq.tag
                    ),
                );
            }
        }
        let placed_fe: HashSet<String> = plan
            .flow_elements
            .iter()
            .map(|f| crate::ir::normalize_tag_canonical(&f.node.tag))
            .collect();
        for fe in &model.flow_elements {
            let norm = crate::ir::normalize_tag_canonical(&fe.tag);
            if !norm.is_empty() && !placed_fe.contains(&norm) {
                push(
                    QaGateViolationKind::InventoryParityMismatch,
                    fe.tag.clone(),
                    format!(
                        "FlowElement '{}' in model was omitted from LayoutPlan",
                        fe.tag
                    ),
                );
            }
        }

        // Duplicate canonical tag check on flat models
        let mut seen_tags: HashSet<String> = HashSet::new();
        for tag in plan
            .instruments
            .iter()
            .map(|i| i.node.tag.as_str())
            .chain(plan.valves.iter().map(|v| v.node.tag.as_str()))
            .chain(plan.equipment.iter().map(|e| e.node.tag.as_str()))
            .chain(plan.flow_elements.iter().map(|f| f.node.tag.as_str()))
        {
            let norm = crate::ir::normalize_tag_canonical(tag);
            if !norm.is_empty() && !seen_tags.insert(norm) {
                push(
                    QaGateViolationKind::DuplicateTagOrSheetRef,
                    tag.to_string(),
                    format!("Duplicate component tag '{tag}' placed in LayoutPlan"),
                );
            }
        }
    }

    let manifest = &rendered.overlay_manifest;
    let svg = &rendered.svg;

    // 1. Canvas & PI Vision geometry contract.
    if manifest.canvas_width != PNG_4K_WIDTH
        || manifest.canvas_height != PNG_4K_HEIGHT
        || manifest.pi_vision_width != PNG_PIVISION_WIDTH
        || manifest.pi_vision_height != PNG_PIVISION_HEIGHT
        || (manifest.pi_vision_scale - PI_VISION_SCALE).abs() > 1e-9
    {
        push(
            QaGateViolationKind::ExportIntegrity,
            "manifest".into(),
            format!(
                "Manifest geometry {}x{} -> {}x{} @ {} differs from {}x{} -> {}x{} @ {}",
                manifest.canvas_width,
                manifest.canvas_height,
                manifest.pi_vision_width,
                manifest.pi_vision_height,
                manifest.pi_vision_scale,
                PNG_4K_WIDTH,
                PNG_4K_HEIGHT,
                PNG_PIVISION_WIDTH,
                PNG_PIVISION_HEIGHT,
                PI_VISION_SCALE
            ),
        );
    }
    // Check canvas bounds for placed connectors, equipment, valves, and instruments
    for (kind_lbl, tag, r) in plan
        .instruments
        .iter()
        .map(|i| ("instrument", i.node.tag.as_str(), i.rect))
        .chain(
            plan.equipment
                .iter()
                .map(|e| ("equipment", e.node.tag.as_str(), e.body_rect)),
        )
        .chain(
            plan.connectors
                .iter()
                .map(|c| ("connector", c.node.title.as_str(), c.rect)),
        )
    {
        if r.min_x() < -1.0
            || r.min_y() < -1.0
            || r.max_x() > CANVAS_W + 1.0
            || r.max_y() > CANVAS_H + 1.0
        {
            push(
                QaGateViolationKind::ExportIntegrity,
                tag.to_string(),
                format!(
                    "Placed {kind_lbl} '{tag}' ({:.1},{:.1},{:.1}x{:.1}) extends outside the {PNG_4K_WIDTH}x{PNG_4K_HEIGHT} canvas",
                    r.x, r.y, r.w, r.h
                ),
            );
        }
    }
    for ob in &manifest.overlays {
        if ob.x < 0.0
            || ob.y < 0.0
            || ob.width <= 0.0
            || ob.height <= 0.0
            || ob.x + ob.width > CANVAS_W
            || ob.y + ob.height > CANVAS_H
        {
            push(
                QaGateViolationKind::ExportIntegrity,
                ob.tag.clone(),
                format!(
                    "Overlay box '{}' ({:.1},{:.1},{:.1}x{:.1}) is not strictly inside the 3840x2160 canvas",
                    ob.tag, ob.x, ob.y, ob.width, ob.height
                ),
            );
        }
        let scaled = [
            (ob.pi_vision_x, ob.x),
            (ob.pi_vision_y, ob.y),
            (ob.pi_vision_width, ob.width),
            (ob.pi_vision_height, ob.height),
        ];
        if scaled
            .iter()
            .any(|(pv, k4)| (pv - k4 * PI_VISION_SCALE).abs() > SCALE_TOLERANCE_PX)
        {
            push(
                QaGateViolationKind::ExportIntegrity,
                ob.tag.clone(),
                format!(
                    "Overlay box '{}' PI Vision coordinates are not a uniform 0.8 scale of the 4K box (±0.1 px)",
                    ob.tag
                ),
            );
        }
        if let Some(limits) = &ob.alarm_limits {
            if let Some(why) = limits.ordering_violation() {
                push(
                    QaGateViolationKind::AlarmLimitOrder,
                    ob.tag.clone(),
                    format!("Alarm limits of '{}' are inconsistent: {why}", ob.tag),
                );
            }
        }
    }

    // 2. Bidirectional 1-to-1 parity SVG `data-pi-vision-slot` <-> manifest overlays.
    let slots = svg_value_slots(svg);
    let mut unmatched: Vec<bool> = vec![true; manifest.overlays.len()];
    for (slot, x, y, w, h) in &slots {
        let hit = manifest.overlays.iter().enumerate().position(|(i, ob)| {
            unmatched[i]
                && ob.tag == *slot
                && (ob.x - x).abs() <= SVG_MANIFEST_TOLERANCE_PX
                && (ob.y - y).abs() <= SVG_MANIFEST_TOLERANCE_PX
                && (ob.width - w).abs() <= SVG_MANIFEST_TOLERANCE_PX
                && (ob.height - h).abs() <= SVG_MANIFEST_TOLERANCE_PX
        });
        match hit {
            Some(i) => unmatched[i] = false,
            None => push(
                QaGateViolationKind::ExportIntegrity,
                slot.clone(),
                format!(
                    "SVG value box '{slot}' at ({x:.1},{y:.1}) has no matching overlay manifest entry"
                ),
            ),
        }
    }
    for (i, ob) in manifest.overlays.iter().enumerate() {
        if unmatched[i] {
            push(
                QaGateViolationKind::ExportIntegrity,
                ob.tag.clone(),
                format!(
                    "Overlay manifest entry '{}' has no matching SVG value box (data-pi-vision-slot)",
                    ob.tag
                ),
            );
        }
    }

    // 3. Value boxes stay EMPTY: no baked text and no pipe/signal crossing their interior.
    let texts = svg_text_boxes(svg);
    for ob in &manifest.overlays {
        let interior = Rect::new(ob.x, ob.y, ob.width, ob.height).expanded(-2.0);
        if interior.w <= 0.0 || interior.h <= 0.0 {
            continue;
        }
        for (content, tr) in &texts {
            if tr.intersection_area(&interior) > tr.w * tr.h * 0.5 {
                push(
                    QaGateViolationKind::ExportIntegrity,
                    ob.tag.clone(),
                    format!(
                        "Value box '{}' must stay empty for PI Vision, but contains baked text '{content}'",
                        ob.tag
                    ),
                );
            }
        }
        let pipe_segments = plan.pipes.iter().flat_map(|p| {
            p.points
                .windows(2)
                .map(move |w| (p.id.as_str(), w[0], w[1]))
        });
        let signal_segments = plan.signals.iter().flat_map(|s| {
            s.points
                .windows(2)
                .map(move |w| (s.from_tag.as_str(), w[0], w[1]))
        });
        for (id, a, b) in pipe_segments.chain(signal_segments) {
            if seg_rect(a, b).intersection_area(&interior) > 1.0 {
                push(
                    QaGateViolationKind::GeometricCollision,
                    format!("{id} <-> box:{}", ob.tag),
                    format!("Line '{id}' crosses the interior of value box '{}'", ob.tag),
                );
            }
        }
    }

    // 4. Zero live alarm colours in the static background (attribute-scoped scan avoids text false positives).
    for color in BAKED_ALARM_COLORS {
        if svg_contains_baked_alarm_color(svg, color) {
            push(
                QaGateViolationKind::BakedAlarmColor,
                color.into(),
                format!("Static background contains live alarm colour {color}"),
            );
        }
    }

    // 5. Zero unconfirmed PSD/ESD/FGS badges (across nav panels, instruments, AND valves).
    let confirmed_badges = plan
        .nav_packages
        .iter()
        .filter(|p| p.node.effective_safety().confirmed_badge_text().is_some())
        .count()
        + plan
            .instruments
            .iter()
            .filter(|i| i.node.effective_safety().confirmed_badge_text().is_some())
            .count()
        + plan
            .valves
            .iter()
            .filter(|v| v.node.effective_safety().confirmed_badge_text().is_some())
            .count();
    let rendered_by_attr = svg.matches("data-safety-badge=").count();
    let rendered_by_fill = svg
        .matches(&format!("fill=\"{SAFETY_BADGE_PSD_HEX}\""))
        .count()
        + svg
            .matches(&format!("fill=\"{SAFETY_BADGE_ESD_HEX}\""))
            .count()
        + svg
            .matches(&format!("fill=\"{SAFETY_BADGE_FGS_HEX}\""))
            .count();
    let rendered_badges = rendered_by_attr.max(rendered_by_fill);
    if rendered_badges > confirmed_badges {
        push(
            QaGateViolationKind::UnconfirmedSafetyBadge,
            "svg".into(),
            format!(
                "SVG renders {rendered_badges} safety badge(s) but only {confirmed_badges} entity(ies) have an explicitly confirmed safety function"
            ),
        );
    }
    for ob in &manifest.overlays {
        if ob.is_psd && !ob.safety.is_confirmed_shutdown() {
            push(
                QaGateViolationKind::UnconfirmedSafetyBadge,
                ob.tag.clone(),
                format!(
                    "Overlay '{}' flagged is_psd without confirmed safety classification",
                    ob.tag
                ),
            );
        }
    }
    for inst in &plan.instruments {
        if inst.node.is_psd && !inst.node.effective_safety().is_confirmed_shutdown() {
            push(
                QaGateViolationKind::UnconfirmedSafetyBadge,
                inst.node.tag.clone(),
                format!(
                    "Instrument '{}' flagged is_psd without confirmed safety classification",
                    inst.node.tag
                ),
            );
        }
    }
    for nav in &plan.nav_packages {
        if nav.node.is_psd && !nav.node.effective_safety().is_confirmed_shutdown() {
            push(
                QaGateViolationKind::UnconfirmedSafetyBadge,
                nav.node.tag.clone(),
                format!(
                    "Nav package '{}' flagged is_psd without confirmed safety classification",
                    nav.node.tag
                ),
            );
        }
    }
    for sig in &plan.signals {
        if (sig.is_psd || sig.safety_kind.is_shutdown())
            && !(plan.instruments.iter().any(|i| {
                (i.node.tag == sig.from_tag
                    || format!("{}-UP", i.node.tag) == sig.from_tag
                    || format!("{}-DN", i.node.tag) == sig.from_tag)
                    && i.node.effective_safety().is_confirmed_shutdown()
            }) || plan.valves.iter().any(|v| {
                (v.node.tag == sig.from_tag || v.node.tag == sig.to_tag)
                    && v.node.effective_safety().is_confirmed_shutdown()
            }) || plan.nav_packages.iter().any(|p| {
                (p.node.tag == sig.from_tag || p.node.tag == sig.to_tag)
                    && p.node.effective_safety().is_confirmed_shutdown()
            }))
        {
            push(
                QaGateViolationKind::UnconfirmedSafetyBadge,
                format!("{}->{}", sig.from_tag, sig.to_tag),
                format!(
                    "Signal '{} -> {}' flagged shutdown/PSD without a confirmed shutdown endpoint",
                    sig.from_tag, sig.to_tag
                ),
            );
        }
    }

    blocking.extend(topo_violations);

    // Non-blocking, user-visible metrology & engineering warnings (never hidden).
    for inst in &plan.instruments {
        let u = inst.node.unit.trim();
        let (_, pref, _) = crate::ir::extract_isa_parts(&inst.node.tag);
        let is_diff = pref.starts_with("PD") || pref.starts_with("DP");
        if u.eq_ignore_ascii_case("bar") && !is_diff {
            warnings.push(format!(
                "Metrology warning on '{}': unit 'bar' is ambiguous for non-differential pressure (specify 'barg' or 'bara')",
                inst.node.tag
            ));
        }
        if let Some(lim) = &inst.node.alarm_limits {
            let lu = lim.unit.trim();
            if !lu.is_empty() && !u.is_empty() && !u.eq_ignore_ascii_case(lu) {
                warnings.push(format!(
                    "Metrology warning on '{}': instrument unit '{}' differs from alarm_limits unit '{}'",
                    inst.node.tag, u, lu
                ));
            }
        }
    }
    for v in &plan.valves {
        match &v.node.kind {
            crate::ir::ValveKind::PressureSafetyAngle {
                setting: Some(s), ..
            }
            | crate::ir::ValveKind::RuptureDisc {
                burst_setting: Some(s),
                ..
            } => {
                if let Some(raw) = s.legacy_raw.as_deref().filter(|r| !r.trim().is_empty()) {
                    warnings.push(format!(
                        "Metrology warning on '{}': pressure setting '{}' could not be parsed into numeric value + unit",
                        v.node.tag, raw
                    ));
                }
            }
            _ => {}
        }
    }

    // Non-blocking, user-visible warnings (unknown/pending facts are surfaced, never hidden).
    if model.topology_confidence != TopologyConfidence::Confirmed {
        warnings.push(format!(
            "Topology confidence is {:?}: process relations have not been confirmed by a human reviewer",
            model.topology_confidence
        ));
    }
    let pending: Vec<&str> = manifest
        .overlays
        .iter()
        .filter(|o| o.safety.confirmation == SafetyConfirmation::SuggestedPending)
        .map(|o| o.tag.as_str())
        .collect();
    if !pending.is_empty() {
        warnings.push(format!(
            "{} safety classification suggestion(s) pending review (not rendered as PSD/ESD): {}",
            pending.len(),
            pending.join(", ")
        ));
    }
    let unassigned: Vec<&str> = plan
        .instruments
        .iter()
        .filter(|i| i.node.attached_to == AttachmentRef::Unassigned)
        .map(|i| i.node.tag.as_str())
        .collect();
    if !unassigned.is_empty() {
        warnings.push(format!(
            "{} instrument(s) without confirmed hydraulic attachment (drawn without tap): {}",
            unassigned.len(),
            unassigned.join(", ")
        ));
    }

    ExportValidationReport {
        passed: blocking.is_empty(),
        blocking_violations: blocking,
        warnings,
    }
}
