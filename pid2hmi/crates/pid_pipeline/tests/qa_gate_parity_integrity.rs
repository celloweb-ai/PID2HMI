//! Traceable regression suite for QA Gate parity & structural invariants.
//!
//! Covers:
//! - QA-P01: simplifications are per-entity (target + kind + justification); legacy unscoped
//!   strings and invalid entries are rejected and NEVER disable parity globally.
//! - QA-P02: inventory parity is a 1-to-1 (tag, kind) bijection (omission + duplication with equal
//!   counts, wrong kind, phantom entity) plus rendered-connection parity.
//! - QA-P03: off-page connectors keyed by (direction, line, title, sheet_ref); shared destination
//!   sheets are legal, identical connectors and empty sheet refs are rejected.
//! - QA-P04: flow direction uses structural back-edges / `is_return_path`, never line-number text.

use pid_pipeline::stage3_layout::LayoutPlan;
use pid_pipeline::{
    compute_layout, resolve_collisions, validate_pre_render, AllowedSimplification,
    AllowedSimplificationEntry, DisplayMetadata, EdgeDomain, GraphEdge, GraphNode, HmiModel,
    LayoutAudit, NodeSubtype, ProcessGraph, QaGateReport, QaGateViolationKind,
    SimplificationEffect, SimplificationTargetKind, TopologyConfidence, ValveKind,
};

fn edge(id: &str, from: &str, to: &str) -> GraphEdge {
    GraphEdge {
        id: id.into(),
        domain: EdgeDomain::ProcessPipe,
        line_number: String::new(),
        from_node: from.into(),
        from_port: "process_out".into(),
        to_node: to.into(),
        to_port: "process_in".into(),
        label: None,
        is_psd: false,
        is_crossover: false,
        is_bypass: false,
        is_return_path: false,
        anchor_edge: None,
    }
}

/// IN -> V-1 (manual) -> P-1 (pump) -> CV-1 (check) -> OUT
fn base_graph() -> ProcessGraph {
    let mut g = ProcessGraph::default();
    g.nodes.extend([
        GraphNode::new("IN", "IN", NodeSubtype::ProcessInlet),
        GraphNode::new("V-1", "V-1", NodeSubtype::ManualValve),
        GraphNode::new("P-1", "P-1", NodeSubtype::CentrifugalPump),
        GraphNode::new("CV-1", "CV-1", NodeSubtype::CheckValve),
        GraphNode::new("OUT", "OUT", NodeSubtype::ProcessOutlet),
    ]);
    g.edges.extend([
        edge("e1", "IN", "V-1"),
        edge("e2", "V-1", "P-1"),
        edge("e3", "P-1", "CV-1"),
        edge("e4", "CV-1", "OUT"),
    ]);
    g
}

fn layout(g: &ProcessGraph) -> (LayoutPlan, LayoutAudit) {
    let model = HmiModel {
        metadata: DisplayMetadata {
            doc_number: "QA-PARITY".into(),
            revision: "0".into(),
            title: "QA PARITY LINE".into(),
            primary_tag: "P-1".into(),
            module_code: "U100".into(),
            project_name: "QA".into(),
            equipment_rating: String::new(),
        },
        topology_confidence: TopologyConfidence::Confirmed,
        process_graph: Some(g.clone()),
        ..Default::default()
    };
    let mut plan = compute_layout(&model);
    let audit = resolve_collisions(&mut plan);
    (plan, audit)
}

fn has(report: &QaGateReport, kind: QaGateViolationKind) -> bool {
    report.violations.iter().any(|v| v.kind == kind)
}

fn has_subject(report: &QaGateReport, kind: QaGateViolationKind, subject: &str) -> bool {
    report
        .violations
        .iter()
        .any(|v| v.kind == kind && v.subject == subject)
}

fn scoped(target: &str, kind: SimplificationTargetKind, why: &str) -> AllowedSimplificationEntry {
    AllowedSimplificationEntry::Scoped(AllowedSimplification {
        target_id: target.into(),
        entity_kind: kind,
        effect: SimplificationEffect::OmitFromRender,
        justification: why.into(),
    })
}

#[test]
fn qa_p00_baseline_line_has_no_parity_or_connection_violations() {
    let g = base_graph();
    let (plan, audit) = layout(&g);
    let r = validate_pre_render(&g, &plan, &audit);
    for k in [
        QaGateViolationKind::InventoryParityMismatch,
        QaGateViolationKind::MissingRenderedConnection,
        QaGateViolationKind::InvalidSimplification,
        QaGateViolationKind::TopologicalOrderViolation,
    ] {
        assert!(
            !has(&r, k),
            "baseline must not raise {k:?}: {:#?}",
            r.violations
        );
    }
}

#[test]
fn qa_p01_simplifications_are_per_entity_and_never_global() {
    let mut g = base_graph();
    let (mut plan, audit) = layout(&g);
    plan.valves.retain(|v| v.node.tag != "V-1");

    // Omission without authorization is caught.
    let r = validate_pre_render(&g, &plan, &audit);
    assert!(has_subject(
        &r,
        QaGateViolationKind::InventoryParityMismatch,
        "V-1"
    ));

    // A legacy unscoped string is rejected and does NOT suppress parity.
    g.allowed_simplifications = vec![AllowedSimplificationEntry::LegacyUnscoped(
        "omit manual valves".into(),
    )];
    let r = validate_pre_render(&g, &plan, &audit);
    assert!(has(&r, QaGateViolationKind::InvalidSimplification));
    assert!(has_subject(
        &r,
        QaGateViolationKind::InventoryParityMismatch,
        "V-1"
    ));

    // Empty justification, wrong entity kind and dangling targets are rejected.
    for bad in [
        scoped("V-1", SimplificationTargetKind::Valve, "   "),
        scoped("V-1", SimplificationTargetKind::Equipment, "wrong kind"),
        scoped("V-404", SimplificationTargetKind::Valve, "dangling"),
    ] {
        g.allowed_simplifications = vec![bad.clone()];
        let r = validate_pre_render(&g, &plan, &audit);
        assert!(
            has(&r, QaGateViolationKind::InvalidSimplification),
            "{bad:?} must be rejected"
        );
        assert!(has_subject(
            &r,
            QaGateViolationKind::InventoryParityMismatch,
            "V-1"
        ));
    }

    // A valid scoped, justified authorization exempts ONLY that entity.
    g.allowed_simplifications = vec![scoped(
        "V-1",
        SimplificationTargetKind::Valve,
        "Locked-open manual isolation intentionally not shown on overview display",
    )];
    let r = validate_pre_render(&g, &plan, &audit);
    assert!(!has(&r, QaGateViolationKind::InvalidSimplification));
    assert!(!has_subject(
        &r,
        QaGateViolationKind::InventoryParityMismatch,
        "V-1"
    ));

    // ...and does not exempt a different, also-missing entity.
    plan.valves.retain(|v| v.node.tag != "CV-1");
    let r = validate_pre_render(&g, &plan, &audit);
    assert!(has_subject(
        &r,
        QaGateViolationKind::InventoryParityMismatch,
        "CV-1"
    ));
}

#[test]
fn qa_p02_identity_bijection_catches_equal_count_swaps_wrong_kind_and_phantoms() {
    let g = base_graph();
    let (plan, audit) = layout(&g);

    // Omission + duplication with the same total count.
    let mut p = plan.clone();
    let cv = p
        .valves
        .iter()
        .find(|v| v.node.tag == "CV-1")
        .cloned()
        .expect("CV-1 rendered");
    p.valves.retain(|v| v.node.tag != "V-1");
    p.valves.push(cv);
    assert_eq!(p.valves.len(), plan.valves.len());
    let r = validate_pre_render(&g, &p, &audit);
    assert!(has_subject(
        &r,
        QaGateViolationKind::InventoryParityMismatch,
        "V-1"
    ));
    assert!(has_subject(
        &r,
        QaGateViolationKind::InventoryParityMismatch,
        "CV-1"
    ));

    // Wrong kind with the correct tag.
    let mut p = plan.clone();
    for v in p.valves.iter_mut().filter(|v| v.node.tag == "V-1") {
        v.node.kind = ValveKind::CheckNonReturn;
    }
    let r = validate_pre_render(&g, &p, &audit);
    assert!(has_subject(
        &r,
        QaGateViolationKind::InventoryParityMismatch,
        "V-1"
    ));

    // Phantom renamed entity.
    let mut p = plan.clone();
    for v in p.valves.iter_mut().filter(|v| v.node.tag == "V-1") {
        v.node.tag = "V-9".into();
    }
    let r = validate_pre_render(&g, &p, &audit);
    assert!(has_subject(
        &r,
        QaGateViolationKind::InventoryParityMismatch,
        "V-9"
    ));

    // Dropped connection.
    let mut p = plan.clone();
    let before = p.pipes.len();
    p.pipes.retain(|pp| pp.id != "e3");
    assert!(
        p.pipes.len() < before,
        "edge e3 must be rendered with its IR id"
    );
    let r = validate_pre_render(&g, &p, &audit);
    assert!(has_subject(
        &r,
        QaGateViolationKind::MissingRenderedConnection,
        "e3"
    ));
}

#[test]
fn qa_p03_connectors_keyed_by_direction_line_title_and_sheet() {
    let g = base_graph();
    let (plan, audit) = layout(&g);
    assert!(
        !plan.connectors.is_empty(),
        "inlet/outlet connectors expected"
    );
    let dup_kind = QaGateViolationKind::DuplicateTagOrSheetRef;
    let base = validate_pre_render(&g, &plan, &audit);
    assert!(!has(&base, dup_kind), "{:#?}", base.violations);

    // Distinct line referencing the same destination sheet is legitimate.
    let mut p = plan.clone();
    let mut other = p.connectors[0].clone();
    other.node.line_number = format!("{}-B", other.node.line_number);
    other.node.title = format!("{} B", other.node.title);
    p.connectors.push(other);
    let r = validate_pre_render(&g, &p, &audit);
    assert!(
        !has(&r, dup_kind),
        "shared sheet_ref on distinct line: {:#?}",
        r.violations
    );

    // A truly identical connector is a duplicate.
    let mut p = plan.clone();
    let same = p.connectors[0].clone();
    p.connectors.push(same);
    let r = validate_pre_render(&g, &p, &audit);
    assert!(has(&r, dup_kind));

    // Empty sheet_ref is rejected.
    let mut p = plan.clone();
    p.connectors[0].node.sheet_ref = "  ".into();
    let r = validate_pre_render(&g, &p, &audit);
    assert!(has(&r, dup_kind));
}

#[test]
fn qa_p04_flow_direction_is_structural_not_textual() {
    let g = base_graph();
    let (plan, audit) = layout(&g);

    // A forward edge whose line number merely contains RETURN / RECYC is NOT exempt.
    for text in ["RETURN-01", "6\"-RECYCLE-02"] {
        let mut g2 = g.clone();
        for e in g2.edges.iter_mut().filter(|e| e.id == "e4") {
            e.line_number = text.into();
        }
        let mut p = plan.clone();
        let cv = p.node_positions["CV-1"];
        let out = p.node_positions["OUT"];
        p.node_positions
            .insert("CV-1".into(), (out.0 + 200.0, cv.1));
        p.node_positions.insert("OUT".into(), (cv.0, cv.1));
        let r = validate_pre_render(&g2, &p, &audit);
        assert!(
            has_subject(&r, QaGateViolationKind::TopologicalOrderViolation, "e4"),
            "reversed forward edge labelled '{text}' must be caught: {:#?}",
            r.violations
        );
    }

    // A structural back-edge (cycle P-1 -> V-1) on the same row is a legitimate return path.
    let mut g3 = g.clone();
    g3.edges.push(edge("r1", "P-1", "V-1"));
    let mut p = plan.clone();
    let v1 = p.node_positions["V-1"];
    let p1 = p.node_positions["P-1"];
    p.node_positions
        .insert("P-1".into(), (p1.0.max(v1.0 + 50.0), v1.1));
    let r = validate_pre_render(&g3, &p, &audit);
    assert!(
        !has_subject(&r, QaGateViolationKind::TopologicalOrderViolation, "r1"),
        "{:#?}",
        r.violations
    );

    // An explicit is_return_path edge is honoured even outside a cycle.
    let mut g4 = g.clone();
    let mut ret = edge("r2", "CV-1", "IN");
    ret.is_return_path = true;
    g4.edges.push(ret);
    let mut p = plan.clone();
    let cv = p.node_positions["CV-1"];
    p.node_positions.insert("IN".into(), (cv.0 - 400.0, cv.1));
    let r = validate_pre_render(&g4, &p, &audit);
    assert!(!has_subject(
        &r,
        QaGateViolationKind::TopologicalOrderViolation,
        "r2"
    ));
}
