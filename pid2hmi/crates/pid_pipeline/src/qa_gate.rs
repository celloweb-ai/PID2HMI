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
use crate::process_graph::{EdgeDomain, NodeSubtype, ProcessGraph};
use crate::stage3_layout::{LayoutPlan, PlacedBranchAnchor, Rect};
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

    // 2. INVENTORY PARITY (IR vs Rendered LayoutPlan, unless explicit allowed_simplifications present)
    if graph.allowed_simplifications.is_empty() {
        let expected_eq = graph
            .nodes
            .iter()
            .filter(|n| n.subtype.is_equipment())
            .count();
        let expected_valves = graph.nodes.iter().filter(|n| n.subtype.is_valve()).count();
        let expected_fe = graph
            .nodes
            .iter()
            .filter(|n| n.subtype.is_flow_or_analyzer())
            .count();
        let expected_inst = graph
            .nodes
            .iter()
            .filter(|n| n.subtype.is_instrument())
            .count();

        if plan.equipment.len() != expected_eq {
            violations.push(QaGateViolation {
                kind: QaGateViolationKind::InventoryParityMismatch,
                subject: "equipment".to_string(),
                message: format!(
                    "Equipment count mismatch: IR has {}, layout rendered {}",
                    expected_eq,
                    plan.equipment.len()
                ),
            });
        }
        if plan.valves.len() != expected_valves {
            violations.push(QaGateViolation {
                kind: QaGateViolationKind::InventoryParityMismatch,
                subject: "valves".to_string(),
                message: format!(
                    "Valve count mismatch: IR has {}, layout rendered {}",
                    expected_valves,
                    plan.valves.len()
                ),
            });
        }
        if plan.flow_elements.len() != expected_fe {
            violations.push(QaGateViolation {
                kind: QaGateViolationKind::InventoryParityMismatch,
                subject: "flow_elements".to_string(),
                message: format!(
                    "Flow/analyzer element count mismatch: IR has {}, layout rendered {}",
                    expected_fe,
                    plan.flow_elements.len()
                ),
            });
        }
        if plan.instruments.len() != expected_inst {
            violations.push(QaGateViolation {
                kind: QaGateViolationKind::InventoryParityMismatch,
                subject: "instruments".to_string(),
                message: format!(
                    "Instrument count mismatch: IR has {}, layout rendered {}",
                    expected_inst,
                    plan.instruments.len()
                ),
            });
        }
    }

    // 3. TOPOLOGICAL ORDER FIDELITY along directed horizontal process paths
    let mut checked_paths = 0usize;
    for e in &graph.edges {
        if e.domain != EdgeDomain::ProcessPipe || e.is_crossover || e.is_bypass {
            continue;
        }
        if let (Some(&(x0, y0)), Some(&(x1, y1))) = (
            plan.node_positions.get(&e.from_node),
            plan.node_positions.get(&e.to_node),
        ) {
            let is_recycle_return = e.line_number.to_ascii_uppercase().contains("RECYC")
                || e.line_number.to_ascii_uppercase().contains("RETURN");
            if (y0 - y1).abs() < 12.0 && !is_recycle_return {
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

    let mut seen_sheet_refs: HashSet<String> = HashSet::new();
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
        } else if !seen_sheet_refs.insert(sref.clone()) {
            violations.push(QaGateViolation {
                kind: QaGateViolationKind::DuplicateTagOrSheetRef,
                subject: format!("SH {sref}"),
                message: format!(
                    "Duplicate off-page sheet reference 'SH {sref}' reused on connector '{}'",
                    conn.node.title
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
