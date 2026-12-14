//! Traceable Regression Suite for Semantic Safety, Valve/PSV Integrity & Topology Verification.
//!
//! Covers:
//! - SEG-P01: Zero silent PSD/ESD fabrication from HH/LL alarms, XV/ZS prefixes, descriptions, layers, or valve chips
//! - SEG-P03: Zero fabricated valve fail modes (FC/FO/I/P) and exact MOV/SOV/XV/Control valve separation
//! - SEG-P04: Zero fabricated PSV setpoints or Rupture Disc burst pressures (no "SET barg", "SET RELIEF", "SET N/S")
//! - TOP-P01: Complete VLM tile coverage != topology confirmation; tile conflicts downgrade PSD to pending
//! - TOP-P02: Zero fabricated hydraulic attachments (default AttachmentRef::Unassigned, zero phantom impulse taps)

use pid_pipeline::stage1_ingest::VectorMetadataHints;
use pid_pipeline::{
    compute_layout, model_from_simple_instruments, reconcile_and_validate_models,
    render_experion_4k_svg, render_model_preview_sync, resolve_collisions,
    suggest_safety_heuristic, validate_export_pre_write, AttachmentRef, DisplayMetadata,
    EdgeDomain, FailMode, GraphEdge, GraphNode, HmiModel, InstrumentNode, LaneHint, NodeSubtype,
    OverlayKind, PressureSetting, ProcessGraph, SafetyClassification, SafetyConfirmation,
    SafetyFunction, SafetyProvenance, SignalEdge, SimpleInstrumentInput, StructuredAlarmLimit,
    StructuredAlarmLimits, TileKind, TopologyConfidence, ValveKind, ValveNode,
};

// ============================================================================
// SEG-P01 — NO SILENT PSD/ESD FABRICATION
// ============================================================================

#[test]
fn seg_p01_hh_ll_alarms_xv_zs_descriptions_and_layers_never_confirm_psd() {
    let inputs = vec![
        // Case 1: HH/LL alarms alone are alarms, NEVER PSD
        SimpleInstrumentInput {
            tag: "PI-101".into(),
            unit: "barg".into(),
            alarms: vec!["PAHH".into(), "PALL".into(), "PAH".into(), "PAL".into()],
            ..Default::default()
        },
        // Case 2: XV tag without explicit safety classification
        SimpleInstrumentInput {
            tag: "XV-101".into(),
            description: "INLET ISOLATION VALVE".into(),
            ..Default::default()
        },
        // Case 3: ZS / ZSC / ZSO position switches are NOT PSD
        SimpleInstrumentInput {
            tag: "ZSC-101".into(),
            description: "VALVE CLOSED SWITCH".into(),
            ..Default::default()
        },
        SimpleInstrumentInput {
            tag: "ZSO-101".into(),
            description: "VALVE OPEN SWITCH".into(),
            ..Default::default()
        },
        // Case 4: Description mentioning trip/interlock/PSD does NOT auto-confirm PSD
        SimpleInstrumentInput {
            tag: "TI-101".into(),
            unit: "°C".into(),
            description: "HIGH TEMP TRIP INTERLOCK PSD".into(),
            ..Default::default()
        },
        // Case 5: CAD layer named SIS_PSD does NOT auto-confirm PSD
        SimpleInstrumentInput {
            tag: "LI-101".into(),
            unit: "%".into(),
            layer: "SIS_PSD".into(),
            ..Default::default()
        },
        // Case 6: MOV and SOV valves must NOT get is_psd=true in overlay_manifest
        SimpleInstrumentInput {
            tag: "MOV-101".into(),
            ..Default::default()
        },
        SimpleInstrumentInput {
            tag: "SOV-101".into(),
            ..Default::default()
        },
    ];

    let model = model_from_simple_instruments("SEG-P01 UNIT", None, &inputs);

    for inst in &model.instruments {
        assert!(
            !inst.is_psd,
            "SEG-P01: instrument {} must NOT have is_psd=true without explicit confirmation",
            inst.tag
        );
        assert!(
            !inst.effective_safety().is_confirmed_shutdown(),
            "SEG-P01: instrument {} must NOT have confirmed shutdown safety",
            inst.tag
        );
    }

    for valve in &model.valves {
        assert!(
            !valve.effective_safety().is_confirmed_shutdown(),
            "SEG-P01: valve {} must NOT have confirmed shutdown safety by default",
            valve.tag
        );
    }

    let (_plan, _audit, rendered) = render_model_preview_sync(&model).expect("render ok");
    assert!(
        !rendered.svg.contains(">PSD</text>"),
        "SEG-P01: static SVG must NOT render any PSD badge without confirmed safety"
    );
    assert!(
        !rendered.svg.contains(">ESD</text>"),
        "SEG-P01: static SVG must NOT render any ESD badge without confirmed safety"
    );
    for ov in &rendered.overlay_manifest.overlays {
        assert!(
            !ov.is_psd,
            "SEG-P01: overlay {} ({:?}) must NOT be marked is_psd=true",
            ov.tag, ov.kind
        );
    }
}

#[test]
fn seg_p01_only_confirmed_safety_renders_badge_while_suggested_rejected_and_legacy_do_not() {
    let mut model = HmiModel::default();
    model.metadata.title = "SAFETY CONFIRMATION STATES".into();

    // 1. Confirmed PSD -> MUST render PSD badge & is_psd=true
    let confirmed_psd = SafetyClassification::confirmed(
        vec![SafetyFunction::Alarm, SafetyFunction::Psd],
        SafetyProvenance::ManualReview,
    );
    model.instruments.push(InstrumentNode {
        tag: "PI-201".into(),
        transmitter_tag: Some("PIT".into()),
        unit: "barg".into(),
        alarms: vec!["PAHH".into()],
        alarm_limits: None,
        is_psd: true,
        safety: Some(confirmed_psd),
        is_local_gauge: false,
        detail_note: None,
        linked_to: None,
        attached_to: AttachmentRef::MainSuction,
        controls_valve: None,
    });

    // 2. SuggestedPending PSD -> MUST NOT render PSD badge & is_psd=false
    model.instruments.push(InstrumentNode {
        tag: "PI-202".into(),
        transmitter_tag: Some("PIT".into()),
        unit: "barg".into(),
        alarms: vec!["PAHH".into()],
        alarm_limits: None,
        is_psd: false,
        safety: Some(SafetyClassification::suggested(
            SafetyFunction::Psd,
            Some("Heuristic pending".into()),
        )),
        is_local_gauge: false,
        detail_note: None,
        linked_to: None,
        attached_to: AttachmentRef::MainDischarge,
        controls_valve: None,
    });

    // 3. Legacy JSON with is_psd=true and safety=None -> migrates to LegacyBooleanMigration + SuggestedPending (NO PSD badge!)
    let legacy_json = r#"{
        "tag": "PI-203",
        "transmitter_tag": "PIT",
        "unit": "barg",
        "alarms": ["PAHH"],
        "is_psd": true,
        "is_local_gauge": false,
        "attached_to": { "kind": "main_discharge" }
    }"#;
    let legacy_inst: InstrumentNode = serde_json::from_str(legacy_json).expect("parse legacy");
    let legacy_eff = legacy_inst.effective_safety();
    assert_eq!(
        legacy_eff.provenance,
        SafetyProvenance::LegacyBooleanMigration
    );
    assert_eq!(
        legacy_eff.confirmation,
        SafetyConfirmation::SuggestedPending
    );
    assert!(!legacy_eff.is_confirmed_shutdown());
    model.instruments.push(legacy_inst);

    // 4. Heuristic helper itself must never confirm PSD and must ignore HH/LL and XV/ZS
    assert!(suggest_safety_heuristic("PI-300", "", "")
        .suggested_function
        .is_none());
    assert!(suggest_safety_heuristic("XV-300", "", "")
        .suggested_function
        .is_none());
    assert!(suggest_safety_heuristic("ZSC-300", "", "")
        .suggested_function
        .is_none());
    let sug = suggest_safety_heuristic("TI-300", "HIGH TEMP ESD TRIP", "");
    assert_eq!(sug.confirmation, SafetyConfirmation::SuggestedPending);
    assert!(!sug.is_confirmed_shutdown());

    let (_plan, _audit, rendered) = render_model_preview_sync(&model).expect("render ok");
    assert_eq!(
        rendered.svg.matches(">PSD</text>").count(),
        1,
        "Exactly 1 confirmed PSD badge must be rendered (PI-201 only)"
    );
    let ov_201 = rendered
        .overlay_manifest
        .overlays
        .iter()
        .find(|o| o.tag == "PI-201")
        .unwrap();
    let ov_202 = rendered
        .overlay_manifest
        .overlays
        .iter()
        .find(|o| o.tag == "PI-202")
        .unwrap();
    let ov_203 = rendered
        .overlay_manifest
        .overlays
        .iter()
        .find(|o| o.tag == "PI-203")
        .unwrap();
    assert!(ov_201.is_psd);
    assert!(!ov_202.is_psd);
    assert!(!ov_203.is_psd);
    assert_eq!(
        ov_203.safety.provenance,
        SafetyProvenance::LegacyBooleanMigration
    );
}

// ============================================================================
// SEG-P03 — NO FABRICATED VALVE FAIL MODES & ACCURATE VALVE TYPING
// ============================================================================

#[test]
fn seg_p03_valves_never_fabricate_fail_modes_and_separate_mov_sov_xv_control() {
    let inputs = vec![
        SimpleInstrumentInput {
            tag: "XV-101".into(),
            ..Default::default()
        },
        SimpleInstrumentInput {
            tag: "MOV-101".into(),
            ..Default::default()
        },
        SimpleInstrumentInput {
            tag: "SOV-101".into(),
            ..Default::default()
        },
        SimpleInstrumentInput {
            tag: "SOV-102".into(),
            solenoid_ways: Some(3),
            ..Default::default()
        },
        SimpleInstrumentInput {
            tag: "FV-101".into(),
            ..Default::default()
        },
        SimpleInstrumentInput {
            tag: "XV-102".into(),
            fail_mode: Some(FailMode::FailClose),
            ..Default::default()
        },
    ];
    let model = model_from_simple_instruments("VALVES", None, &inputs);

    let xv101 = model.valves.iter().find(|v| v.tag == "XV-101").unwrap();
    assert!(
        matches!(&xv101.kind, ValveKind::ShutdownActuated { fail_mode, .. } if fail_mode.is_empty()),
        "XV-101 without fail_mode must NOT invent FC: {:?}",
        xv101.kind
    );

    let mov101 = model.valves.iter().find(|v| v.tag == "MOV-101").unwrap();
    assert!(
        matches!(&mov101.kind, ValveKind::MotorOperated { fail_mode, .. } if fail_mode.is_empty()),
        "MOV-101 must map to MotorOperated with empty fail_mode: {:?}",
        mov101.kind
    );

    let sov101 = model.valves.iter().find(|v| v.tag == "SOV-101").unwrap();
    assert!(
        matches!(&sov101.kind, ValveKind::SolenoidTwoWay { fail_mode, .. } if fail_mode.is_empty()),
        "SOV-101 must map to SolenoidTwoWay with empty fail_mode: {:?}",
        sov101.kind
    );

    let sov102 = model.valves.iter().find(|v| v.tag == "SOV-102").unwrap();
    assert!(
        matches!(&sov102.kind, ValveKind::SolenoidThreeWay { fail_mode, .. } if fail_mode.is_empty()),
        "SOV-102 with solenoid_ways=3 must map to SolenoidThreeWay: {:?}",
        sov102.kind
    );

    let fv101 = model.valves.iter().find(|v| v.tag == "FV-101").unwrap();
    assert!(
        matches!(&fv101.kind, ValveKind::ControlModulating { fail_mode, .. } if fail_mode.is_empty()),
        "FV-101 without fail_mode must NOT invent FO: {:?}",
        fv101.kind
    );

    let xv102 = model.valves.iter().find(|v| v.tag == "XV-102").unwrap();
    assert!(
        matches!(&xv102.kind, ValveKind::ShutdownActuated { fail_mode, .. } if fail_mode == "FC"),
        "Explicit fail_mode=FC on XV-102 must be preserved: {:?}",
        xv102.kind
    );

    // Also verify ProcessGraph AOV without fail_mode NEVER fabricates "I/P"
    let mut g = ProcessGraph::default();
    g.nodes
        .push(GraphNode::new("IN", "INLET", NodeSubtype::ProcessInlet));
    g.nodes
        .push(GraphNode::new("AOV-1", "FV-201", NodeSubtype::Aov));
    g.nodes
        .push(GraphNode::new("OUT", "OUTLET", NodeSubtype::ProcessOutlet));
    g.edges.push(GraphEdge {
        id: "e1".into(),
        domain: EdgeDomain::ProcessPipe,
        line_number: String::new(),
        from_node: "IN".into(),
        from_port: "process_out".into(),
        to_node: "AOV-1".into(),
        to_port: "process_in".into(),
        label: None,
        is_psd: false,
        is_crossover: false,
        is_bypass: false,
        is_return_path: false,
        anchor_edge: None,
    });
    g.edges.push(GraphEdge {
        id: "e2".into(),
        domain: EdgeDomain::ProcessPipe,
        line_number: String::new(),
        from_node: "AOV-1".into(),
        from_port: "process_out".into(),
        to_node: "OUT".into(),
        to_port: "process_in".into(),
        label: None,
        is_psd: false,
        is_crossover: false,
        is_bypass: false,
        is_return_path: false,
        anchor_edge: None,
    });
    let pg_model = HmiModel {
        process_graph: Some(g),
        ..Default::default()
    };
    let mut plan = compute_layout(&pg_model);
    let _audit = resolve_collisions(&mut plan);
    let aov_v = plan.valves.iter().find(|v| v.node.tag == "FV-201").unwrap();
    assert!(
        matches!(&aov_v.node.kind, ValveKind::ControlModulating { fail_mode, .. } if fail_mode.is_empty()),
        "ProcessGraph AOV without fail_mode must NOT invent 'I/P': {:?}",
        aov_v.node.kind
    );
    let rendered = render_experion_4k_svg(&plan).expect("render ok");
    assert!(!rendered.svg.contains(">I/P</text>"));
}

// ============================================================================
// SEG-P04 — NO FABRICATED PSV SETPOINTS OR RUPTURE DISC BURST PRESSURES
// ============================================================================

#[test]
fn seg_p04_psv_and_rupture_disc_never_treat_bare_unit_or_ns_as_setpoint() {
    let bare_unit = PressureSetting::parse_explicit("barg").expect("preserves unit without value");
    assert_eq!(bare_unit.value, None);
    assert_eq!(bare_unit.unit, "barg");
    assert_eq!(bare_unit.formatted_value(), None);

    for invalid in ["RELIEF", "N/S"] {
        if let Some(ps) = PressureSetting::parse_explicit(invalid) {
            assert_eq!(
                ps.value, None,
                "{invalid} must never parse as numeric value"
            );
            assert_eq!(
                ps.formatted_value(),
                None,
                "{invalid} must never format as a setpoint"
            );
        }
    }
    assert!(PressureSetting::parse_explicit("").is_none());
    let valid = PressureSetting::parse_explicit("10.5 barg").expect("valid pressure");
    assert_eq!(valid.value, Some(10.5));
    assert_eq!(valid.unit, "barg");
    assert_eq!(valid.formatted_value().as_deref(), Some("10.5 barg"));

    let inputs = vec![
        // Bare unit "barg" must NOT become "SET barg"
        SimpleInstrumentInput {
            tag: "PSV-101".into(),
            unit: "barg".into(),
            ..Default::default()
        },
        // Empty unit must NOT become "SET RELIEF"
        SimpleInstrumentInput {
            tag: "PSV-102".into(),
            ..Default::default()
        },
        // Explicit numeric setting MUST render "SET 14.5 barg"
        SimpleInstrumentInput {
            tag: "PSV-103".into(),
            relief_setting: PressureSetting::parse_explicit("14.5 barg"),
            ..Default::default()
        },
        // Rupture disc with bare unit "barg" must NOT become "BURST barg"
        SimpleInstrumentInput {
            tag: "PSE-101".into(),
            unit: "barg".into(),
            ..Default::default()
        },
        // Rupture disc with explicit burst pressure MUST render "BURST 12 barg"
        SimpleInstrumentInput {
            tag: "PSE-102".into(),
            relief_setting: PressureSetting::parse_explicit("12 barg"),
            ..Default::default()
        },
    ];
    let model = model_from_simple_instruments("RELIEF TEST", None, &inputs);
    let (_plan, _audit, rendered) = render_model_preview_sync(&model).expect("render ok");

    assert!(!rendered.svg.contains("SET barg"));
    assert!(!rendered.svg.contains("SET RELIEF"));
    assert!(!rendered.svg.contains("SET N/S"));
    assert!(!rendered.svg.contains("BURST barg"));
    assert!(rendered.svg.contains("SET 14.5 barg"));
    assert!(rendered.svg.contains("BURST 12 barg"));

    // ProcessGraph PSV with setpoint: None or Some("N/S") must NOT render "SET N/S"
    let mut g = ProcessGraph::default();
    g.nodes
        .push(GraphNode::new("IN", "INLET", NodeSubtype::ProcessInlet));
    g.nodes
        .push(GraphNode::new("P-1", "P-101", NodeSubtype::CentrifugalPump));
    g.nodes
        .push(GraphNode::new("OUT", "OUTLET", NodeSubtype::ProcessOutlet));
    g.nodes
        .push(GraphNode::new("PSV-1", "PSV-901", NodeSubtype::Psv));
    g.nodes.push(GraphNode::new(
        "HDR",
        "RELIEF HEADER",
        NodeSubtype::ReliefHeader,
    ));
    for (id, dom, from, fp, to, tp) in [
        (
            "e1",
            EdgeDomain::ProcessPipe,
            "IN",
            "process_out",
            "P-1",
            "process_in",
        ),
        (
            "e2",
            EdgeDomain::ProcessPipe,
            "P-1",
            "process_out",
            "OUT",
            "process_in",
        ),
        (
            "r1",
            EdgeDomain::ReliefLine,
            "P-1",
            "relief_out",
            "PSV-1",
            "relief_in",
        ),
        (
            "r2",
            EdgeDomain::ReliefLine,
            "PSV-1",
            "relief_out",
            "HDR",
            "relief_in",
        ),
    ] {
        g.edges.push(GraphEdge {
            id: id.into(),
            domain: dom,
            line_number: String::new(),
            from_node: from.into(),
            from_port: fp.into(),
            to_node: to.into(),
            to_port: tp.into(),
            label: None,
            is_psd: false,
            is_crossover: false,
            is_bypass: false,
            is_return_path: false,
            anchor_edge: None,
        });
    }
    let pg_model = HmiModel {
        process_graph: Some(g),
        ..Default::default()
    };
    let (_p, _a, pg_rendered) = render_model_preview_sync(&pg_model).expect("render pg ok");
    assert!(!pg_rendered.svg.contains("SET N/S"));
}

// ============================================================================
// TOP-P01 — TILE COMPLETION != TOPOLOGY CONFIRMATION & CONFLICT DOWNGRADE
// ============================================================================

#[test]
fn top_p01_reconcile_defaults_to_unverified_and_downgrades_conflicting_psd() {
    // Deserializing JSON without topology_confidence defaults to Unverified
    let bare: HmiModel = serde_json::from_str(
        r#"{"metadata":{"doc_number":"","revision":"","title":"","primary_tag":"","module_code":"","project_name":"","equipment_rating":""}}"#,
    )
    .expect("minimal model json");
    assert_eq!(bare.topology_confidence, TopologyConfidence::Unverified);

    // Two overlapping tiles disagree on PI-101 is_psd (true vs false)
    let mut t1 = HmiModel::default();
    t1.instruments.push(InstrumentNode {
        tag: "PI-101".into(),
        transmitter_tag: Some("PIT".into()),
        unit: "barg".into(),
        alarms: vec!["PAH".into()],
        alarm_limits: None,
        is_psd: true,
        safety: None,
        is_local_gauge: false,
        detail_note: None,
        linked_to: None,
        attached_to: AttachmentRef::MainSuction,
        controls_valve: None,
    });
    let mut t2 = HmiModel::default();
    t2.instruments.push(InstrumentNode {
        tag: "PI-101".into(),
        transmitter_tag: Some("PIT".into()),
        unit: "barg".into(),
        alarms: vec!["PAH".into()],
        alarm_limits: None,
        is_psd: false,
        safety: None,
        is_local_gauge: false,
        detail_note: None,
        linked_to: None,
        attached_to: AttachmentRef::MainSuction,
        controls_valve: None,
    });

    let (mut merged, audit) = reconcile_and_validate_models(
        vec![(TileKind::TileTopLeft, t1), (TileKind::TileBotMid, t2)],
        &VectorMetadataHints::default(),
        "RECONCILE TEST",
    );

    assert_eq!(
        merged.topology_confidence,
        TopologyConfidence::Unverified,
        "TOP-P01: tile reconciliation must NOT mark topology as Confirmed"
    );
    assert!(!merged.topology_verification.human_reviewed);
    assert_eq!(audit.entity_conflicts.len(), 1);
    let pi = &merged.instruments[0];
    assert!(
        !pi.is_psd && !pi.effective_safety().is_confirmed_shutdown(),
        "Conflicting tile is_psd must downgrade to SuggestedPending, NEVER confirm PSD"
    );
    assert_eq!(
        pi.effective_safety().confirmation,
        SafetyConfirmation::SuggestedPending
    );

    // Explicit human confirmation and invalidation lifecycle
    merged.confirm_topology(Some("engineer-qa".into()));
    assert_eq!(merged.topology_confidence, TopologyConfidence::Confirmed);
    assert!(merged.topology_verification.human_reviewed);
    assert_eq!(
        merged.topology_verification.reviewed_by.as_deref(),
        Some("engineer-qa")
    );

    merged.invalidate_topology_confirmation("instrument edited in review");
    assert_eq!(merged.topology_confidence, TopologyConfidence::Unverified);
    assert!(!merged.topology_verification.human_reviewed);
    assert_eq!(
        merged.topology_verification.invalidated_reason.as_deref(),
        Some("instrument edited in review")
    );
}

// ============================================================================
// TOP-P02 — NO FABRICATED HYDRAULIC ATTACHMENTS (DEFAULT UNASSIGNED)
// ============================================================================

#[test]
fn top_p02_unassociated_instruments_default_to_unassigned_without_phantom_taps() {
    let inputs = vec![
        SimpleInstrumentInput {
            tag: "PI-401".into(),
            unit: "barg".into(),
            ..Default::default()
        },
        SimpleInstrumentInput {
            tag: "TI-402".into(),
            unit: "°C".into(),
            ..Default::default()
        },
        SimpleInstrumentInput {
            tag: "LI-403".into(),
            unit: "%".into(),
            ..Default::default()
        },
        SimpleInstrumentInput {
            tag: "PG-404".into(),
            unit: "barg".into(),
            ..Default::default()
        },
    ];
    let model = model_from_simple_instruments("UNASSIGNED TEST", None, &inputs);
    assert_eq!(model.instruments.len(), 4);
    for inst in &model.instruments {
        assert_eq!(
            inst.attached_to,
            AttachmentRef::Unassigned,
            "TOP-P02: instrument {} without spatial/explicit attachment must be Unassigned",
            inst.tag
        );
    }

    let mut plan = compute_layout(&model);
    let _audit = resolve_collisions(&mut plan);
    for placed in &plan.instruments {
        assert!(
            placed.tap_points.is_empty(),
            "TOP-P02: Unassigned instrument {} must NOT receive fabricated hydraulic tap_points: {:?}",
            placed.node.tag,
            placed.tap_points
        );
    }

    let rendered = render_experion_4k_svg(&plan).expect("render ok");
    assert!(
        rendered.svg.contains(r#"data-attachment="unassigned""#),
        "SVG must explicitly mark unassigned instruments"
    );

    // Valve overlay chips also never default to is_psd=true
    let explicit_valves = HmiModel {
        valves: vec![ValveNode {
            tag: "MOV-501".into(),
            kind: ValveKind::MotorOperated {
                fail_mode: String::new(),
                size: String::new(),
            },
            line_ref: String::new(),
            lane_hint: LaneHint::Main,
            order: 1,
            normal_state: None,
            spec_break: None,
            safety: None,
        }],
        ..Default::default()
    };
    let (_p, _a, r) = render_model_preview_sync(&explicit_valves).expect("render valve");
    let chip = r
        .overlay_manifest
        .overlays
        .iter()
        .find(|o| o.tag == "MOV-501" && o.kind == OverlayKind::ValveStatusChip)
        .expect("MOV-501 overlay chip");
    assert!(!chip.is_psd);
}

// ============================================================================
// SEG-P05 — VALVE SAFETY BADGES, ESD/PSD VISUAL DISTINCTION & ALARM SETPOINTS
// ============================================================================

#[test]
fn seg_p05_valve_badges_esd_psd_visual_distinction_and_numeric_alarm_setpoints() {
    let esd_confirmed =
        SafetyClassification::confirmed(vec![SafetyFunction::Esd], SafetyProvenance::ManualReview);
    let psd_confirmed =
        SafetyClassification::confirmed(vec![SafetyFunction::Psd], SafetyProvenance::ManualReview);
    let esd_psd_confirmed = SafetyClassification::confirmed(
        vec![SafetyFunction::Esd, SafetyFunction::Psd],
        SafetyProvenance::SourceDocument,
    );
    let bdv_suggested = SafetyClassification::suggested(
        SafetyFunction::Psd,
        Some("Sugestão heurística pendente".into()),
    );

    let model = HmiModel {
        metadata: DisplayMetadata {
            title: "SAFETY PROCESS SCREEN".into(),
            ..Default::default()
        },
        valves: vec![
            ValveNode {
                tag: "ESDV-101".into(),
                kind: ValveKind::ShutdownActuated {
                    fail_mode: "FC".into(),
                    size: "6\"".into(),
                    solenoid_tag: None,
                },
                line_ref: "6\"-P-101".into(),
                lane_hint: LaneHint::Main,
                order: 1,
                normal_state: None,
                spec_break: None,
                safety: Some(esd_confirmed.clone()),
            },
            ValveNode {
                tag: "SDV-102".into(),
                kind: ValveKind::ShutdownActuated {
                    fail_mode: "FC".into(),
                    size: "4\"".into(),
                    solenoid_tag: None,
                },
                line_ref: "4\"-P-102".into(),
                lane_hint: LaneHint::Main,
                order: 2,
                normal_state: None,
                spec_break: None,
                safety: Some(psd_confirmed.clone()),
            },
            ValveNode {
                tag: "BDV-103".into(),
                kind: ValveKind::ShutdownActuated {
                    fail_mode: "FO".into(),
                    size: "2\"".into(),
                    solenoid_tag: None,
                },
                line_ref: "2\"-FL-103".into(),
                lane_hint: LaneHint::Flare,
                order: 3,
                normal_state: None,
                spec_break: None,
                safety: Some(bdv_suggested),
            },
        ],
        instruments: vec![
            InstrumentNode {
                tag: "PI-101".into(),
                transmitter_tag: Some("PIT-101".into()),
                unit: "barg".into(),
                alarms: vec!["PALL".into(), "PAL".into(), "PAH".into(), "PAHH".into()],
                alarm_limits: Some(StructuredAlarmLimits {
                    ll: Some(StructuredAlarmLimit::Value(1.5)),
                    l: Some(StructuredAlarmLimit::Value(3.0)),
                    h: Some(StructuredAlarmLimit::Value(12.0)),
                    hh: Some(StructuredAlarmLimit::Value(15.0)),
                    unit: "barg".into(),
                    origin: "tag_db".into(),
                }),
                is_psd: true,
                safety: Some(esd_psd_confirmed),
                is_local_gauge: false,
                detail_note: None,
                linked_to: None,
                attached_to: AttachmentRef::MainSuction,
                controls_valve: Some("ESDV-101".into()),
            },
            InstrumentNode {
                tag: "TI-102".into(),
                transmitter_tag: Some("TT-102".into()),
                unit: "°C".into(),
                alarms: vec!["TALL".into(), "TAHH".into()],
                alarm_limits: Some(StructuredAlarmLimits {
                    ll: Some(StructuredAlarmLimit::Configured),
                    l: None,
                    h: None,
                    hh: Some(StructuredAlarmLimit::Configured),
                    unit: "°C".into(),
                    origin: "pid".into(),
                }),
                is_psd: true,
                safety: Some(psd_confirmed),
                is_local_gauge: false,
                detail_note: None,
                linked_to: None,
                attached_to: AttachmentRef::MainDischarge,
                controls_valve: Some("SDV-102".into()),
            },
            InstrumentNode {
                tag: "FI-103".into(),
                transmitter_tag: Some("FT-103".into()),
                unit: "m³/h".into(),
                alarms: Vec::new(),
                alarm_limits: None,
                is_psd: false,
                safety: Some(SafetyClassification::unknown()),
                is_local_gauge: false,
                detail_note: None,
                linked_to: None,
                attached_to: AttachmentRef::MainDischarge,
                controls_valve: None,
            },
        ],
        control_signals: vec![
            SignalEdge {
                from_tag: "PI-101".into(),
                to_tag: "ESDV-101".into(),
                label: String::new(),
                is_psd: true,
            },
            SignalEdge {
                from_tag: "TI-102".into(),
                to_tag: "SDV-102".into(),
                label: String::new(),
                is_psd: true,
            },
        ],
        ..Default::default()
    };

    let mut plan = compute_layout(&model);
    let audit = resolve_collisions(&mut plan);
    let rendered = render_experion_4k_svg(&plan).expect("render ok");

    // 1. Valve badges: confirmed ESDV-101 (ESD) + confirmed SDV-102 (PSD), NEVER unconfirmed BDV-103
    assert!(
        plan.valves
            .iter()
            .find(|v| v.node.tag == "ESDV-101")
            .unwrap()
            .safety_badge_rect
            .is_some(),
        "Confirmed ESD valve must allocate a safety_badge_rect"
    );
    assert!(
        plan.valves
            .iter()
            .find(|v| v.node.tag == "SDV-102")
            .unwrap()
            .safety_badge_rect
            .is_some(),
        "Confirmed PSD valve must allocate a safety_badge_rect"
    );
    assert!(
        plan.valves
            .iter()
            .find(|v| v.node.tag == "BDV-103")
            .unwrap()
            .safety_badge_rect
            .is_none(),
        "Unconfirmed SuggestedPending valve must NOT allocate a safety_badge_rect"
    );
    assert!(rendered.svg.contains(r#"data-safety-badge="ESD""#));
    assert!(rendered.svg.contains(r#"data-safety-badge="PSD""#));
    assert!(rendered.svg.contains(r#"data-safety-badge="ESD/PSD""#));
    assert_eq!(
        rendered.svg.matches("data-safety-badge=").count(),
        4,
        "Exactly 4 confirmed safety badges expected (ESDV-101, SDV-102, PI-101, TI-102)"
    );

    // 2. Distinct ISA-101 neutral palette between ESD and PSD headers, badges, and signal lines
    assert!(rendered.svg.contains("fill=\"#4E3E40\"")); // ESD header
    assert!(rendered.svg.contains("fill=\"#6A5A5A\"")); // PSD header
    assert!(rendered.svg.contains("fill=\"#352B2D\"")); // ESD badge fill
    assert!(rendered.svg.contains("fill=\"#463C3C\"")); // PSD badge fill
    assert!(rendered.svg.contains(r#"data-signal-safety="esd""#));
    assert!(rendered.svg.contains(r#"stroke-dasharray="14,4,4,4""#));
    assert!(rendered.svg.contains(r#"data-signal-safety="psd""#));
    assert!(rendered.svg.contains(r#"stroke-dasharray="10,5""#));
    assert!(rendered.svg.contains(r#"data-signal-safety="normal""#));

    // 3. Numeric LL/L/H/HH setpoints rendered in card footer & data attribute, while Configured stays bare ISA codes
    assert!(
        rendered
            .svg
            .contains(r#"data-alarm-limits="LL=1.5;L=3;H=12;HH=15""#),
        "Structured numeric LL/L/H/HH limits must be exposed in data-alarm-limits"
    );
    assert!(
        rendered.svg.contains("PALL:1.5/PAL:3/PAH:12/PAHH:15")
            || rendered.svg.contains("LL:1.5/L:3/H:12/HH:15"),
        "Experion card footer must render numeric LL/L/H/HH setpoints"
    );
    assert!(
        rendered.svg.contains(">TALL/TAHH</text>"),
        "Configured-without-setpoint alarms must remain bare ISA codes without invented numbers"
    );

    // 4. QA Gate approves cleanly (reconciles valve + instrument badges, 0 baked alarm colours, 0 overlaps)
    let qa = validate_export_pre_write(&model, &plan, &audit, &rendered);
    assert!(
        qa.passed,
        "QA Gate must approve confirmed ESD/PSD + numeric alarms screen; blocking={:?}",
        qa.blocking_violations
    );
}
