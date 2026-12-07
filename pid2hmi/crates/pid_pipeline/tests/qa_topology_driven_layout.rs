//! Automated QA Suite for Topology-Driven P&ID → Experion PKS / ISA-101 Conversion.
//!
//! Validates three distinct generic process topologies through [`ProcessGraph`] → [`compute_layout`]
//! → [`resolve_collisions`] → [`validate_pre_render`] (QA Gate) → [`render_experion_4k_svg`]:
//! 1. Symmetric Dual-Train Pumping & Heat-Exchange (common cone-roof tank, rupture disc, LO/LC
//!    vertical crossovers, Orifice + Venturi meters, parallel HX bypass loops with AOVs, discharge
//!    PSVs, 3-way solenoids + conductivity cells, 4 parallel branched outlets, isolated IA utility).
//! 2. Single Train with Minimum-Flow / Recycle Branch (resolved via graph topology, not template).
//! 3. Branching `1→3` Distribution Manifold with three independent control loops.
//! 4. Negative QA Gate unit tests proving all 5 invariants detect and block violations.

use pid_pipeline::{
    compute_layout, render_experion_4k_svg, resolve_collisions, validate_pre_render,
    validate_svg_xml, DisplayMetadata, EdgeDomain, GraphEdge, GraphNode, HmiModel, NodeSubtype,
    ProcessGraph, QaGateViolationKind, TopologyConfidence, TopologyKind,
};

fn edge(
    id: &str,
    domain: EdgeDomain,
    ln: &str,
    from: &str,
    fp: &str,
    to: &str,
    tp: &str,
) -> GraphEdge {
    GraphEdge {
        id: id.into(),
        domain,
        line_number: ln.into(),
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
    }
}

fn build_dual_train_symmetric_model() -> HmiModel {
    let mut g = ProcessGraph::default();

    // Common feed tank + rupture disc + relief header + isolated instrument air utility
    let mut tank = GraphNode::new("TK-A", "TANK-A", NodeSubtype::Tank);
    tank.label = "FEED TANK (A)".into();
    g.nodes.push(tank);

    let mut rd = GraphNode::new("RD-B", "RD-B", NodeSubtype::RuptureDisc);
    rd.label = "RUPTURE DISC (B)".into();
    g.nodes.push(rd);

    let mut rh = GraphNode::new("HDR-REL", "RELIEF HEADER", NodeSubtype::ReliefHeader);
    rh.label = "PSV (G) / DISC (B)".into();
    g.nodes.push(rh);

    let mut ia = GraphNode::new("UTIL-IA", "INST AIR (IA)", NodeSubtype::UtilitySource);
    ia.label = "IA SUPPLY".into();
    g.nodes.push(ia);

    // Build Train 1 (index 0) and Train 2 (index 1)
    for t in 0..2usize {
        let s = t + 1;
        let mut mov_suc =
            GraphNode::new(format!("MOV-C{s}A"), format!("MOV-C{s}"), NodeSubtype::Mov);
        mov_suc.train_hint = Some(t);
        mov_suc.class_code = Some("C".into());
        mov_suc.fail_mode = Some("FO".into());

        let mut pump = GraphNode::new(
            format!("PUMP-E{s}"),
            format!("PUMP-E{s}"),
            NodeSubtype::CentrifugalPump,
        );
        pump.train_hint = Some(t);
        pump.label = format!("CENTRIFUGAL PUMP (E) T{s}");

        let mut chk_p = GraphNode::new(
            format!("CHK-F{s}"),
            format!("NRV-F{s}"),
            NodeSubtype::CheckValve,
        );
        chk_p.train_hint = Some(t);

        let dis_num = s + 2; // MOV-C3 (T1) and MOV-C4 (T2) — all MOVs strictly class C!
        let mut mov_dis = GraphNode::new(
            format!("MOV-C{s}B"),
            format!("MOV-C{dis_num}"),
            NodeSubtype::Mov,
        );
        mov_dis.train_hint = Some(t);
        mov_dis.class_code = Some("C".into());
        mov_dis.fail_mode = Some("FAI".into());

        let mut psv = GraphNode::new(format!("PSV-G{s}"), format!("PSV-G{s}"), NodeSubtype::Psv);
        psv.train_hint = Some(t);
        psv.setpoint = Some("N/S".into());

        let (fe_id, fe_tag, fe_sub) = if t == 0 {
            (
                "FE-1".to_string(),
                "FE-1".to_string(),
                NodeSubtype::OrificePlate,
            )
        } else {
            ("FE-I".to_string(), "FE-I".to_string(), NodeSubtype::Venturi)
        };
        let mut fe = GraphNode::new(&fe_id, &fe_tag, fe_sub);
        fe.train_hint = Some(t);

        let mut aov = GraphNode::new(format!("AOV-J{s}"), format!("AOV-J{s}"), NodeSubtype::Aov);
        aov.train_hint = Some(t);
        aov.fail_mode = Some("I/P".into());

        // Bypass HX loop: K_in -> HX-L -> K_out
        let mut vk_in = GraphNode::new(
            format!("VK-L{s}A"),
            format!("V-K{s}A"),
            NodeSubtype::ManualValve,
        );
        vk_in.train_hint = Some(t);
        let mut hx = GraphNode::new(
            format!("HX-L{s}"),
            format!("HX-L{s}"),
            NodeSubtype::HeatExchanger,
        );
        hx.train_hint = Some(t);
        hx.label = format!("EXCHANGER (L) T{s}");
        let mut vk_out = GraphNode::new(
            format!("VK-L{s}B"),
            format!("V-K{s}B"),
            NodeSubtype::ManualValve,
        );
        vk_out.train_hint = Some(t);

        let mut sov3 = GraphNode::new(
            format!("SOV-M{s}"),
            format!("SOV-M{s}"),
            NodeSubtype::Solenoid3Way,
        );
        sov3.train_hint = Some(t);
        sov3.fail_mode = Some("3-WAY".into());

        let mut cell = GraphNode::new(
            format!("CELL-N{s}"),
            format!("AT-N{s}"),
            NodeSubtype::ConductivityCell,
        );
        cell.train_hint = Some(t);

        let mut chk_k = GraphNode::new(
            format!("CHK-K{s}"),
            format!("NRV-K{s}"),
            NodeSubtype::CheckValve,
        );
        chk_k.train_hint = Some(t);

        // Two parallel outlet branches per train (4 outlets total!)
        let mut sov_oa = GraphNode::new(
            format!("SOV-O{s}A"),
            format!("SOV-O{s}A"),
            NodeSubtype::Solenoid2Way,
        );
        sov_oa.train_hint = Some(t);
        let mut vk_oa = GraphNode::new(
            format!("VK-O{s}A"),
            format!("V-K{s}1"),
            NodeSubtype::ManualValve,
        );
        vk_oa.train_hint = Some(t);
        let mut out_a = GraphNode::new(
            format!("OUT-{s}A"),
            format!("OUTLET {s}A"),
            NodeSubtype::ProcessOutlet,
        );
        out_a.train_hint = Some(t);

        let mut sov_ob = GraphNode::new(
            format!("SOV-O{s}B"),
            format!("SOV-O{s}B"),
            NodeSubtype::Solenoid2Way,
        );
        sov_ob.train_hint = Some(t);
        let mut vk_ob = GraphNode::new(
            format!("VK-O{s}B"),
            format!("V-K{s}2"),
            NodeSubtype::ManualValve,
        );
        vk_ob.train_hint = Some(t);
        let mut out_b = GraphNode::new(
            format!("OUT-{s}B"),
            format!("OUTLET {s}B"),
            NodeSubtype::ProcessOutlet,
        );
        out_b.train_hint = Some(t);

        // Train instruments
        let mut fc = GraphNode::new(
            format!("FC-{s}"),
            format!("FC-{s}"),
            NodeSubtype::FlowInstrument,
        );
        fc.train_hint = Some(t);
        fc.transmitter_tag = Some(format!("FT-{s}"));

        let mut ti = GraphNode::new(
            format!("TI-{s}"),
            format!("TI-{s}"),
            NodeSubtype::TempInstrument,
        );
        ti.train_hint = Some(t);
        ti.transmitter_tag = Some("TE/TE".into());

        let mut ai = GraphNode::new(
            format!("AI-N{s}"),
            format!("AI-N{s}"),
            NodeSubtype::AnalyzerInstrument,
        );
        ai.train_hint = Some(t);
        ai.transmitter_tag = Some("CELL (N)".into());

        g.nodes.extend([
            mov_suc, pump, chk_p, mov_dis, psv, fe, aov, vk_in, hx, vk_out, sov3, cell, chk_k,
            sov_oa, vk_oa, out_a, sov_ob, vk_ob, out_b, fc, ti, ai,
        ]);

        // ProcessPipe edges in strict series order (Suction upstream of pump, Discharge downstream!)
        let m_suc = format!("MOV-C{s}A");
        let p_id = format!("PUMP-E{s}");
        let f_id = format!("CHK-F{s}");
        let m_dis = format!("MOV-C{s}B");
        let j_id = format!("AOV-J{s}");
        let m3_id = format!("SOV-M{s}");
        let ck_id = format!("CHK-K{s}");

        g.edges.push(edge(
            &format!("e-tk-t{s}"),
            EdgeDomain::ProcessPipe,
            &format!("SUCTION T{s}"),
            "TK-A",
            &format!("process_out_{s}"),
            &m_suc,
            "process_in",
        ));
        g.edges.push(edge(
            &format!("e-suc-p{s}"),
            EdgeDomain::ProcessPipe,
            &format!("SUCTION T{s}"),
            &m_suc,
            "process_out",
            &p_id,
            "process_in",
        ));
        g.edges.push(edge(
            &format!("e-p-chk{s}"),
            EdgeDomain::ProcessPipe,
            &format!("DISCHARGE T{s}"),
            &p_id,
            "process_out",
            &f_id,
            "process_in",
        ));
        g.edges.push(edge(
            &format!("e-chk-mov{s}"),
            EdgeDomain::ProcessPipe,
            &format!("DISCHARGE T{s}"),
            &f_id,
            "process_out",
            &m_dis,
            "process_in",
        ));
        g.edges.push(edge(
            &format!("e-mov-fe{s}"),
            EdgeDomain::ProcessPipe,
            &format!("DISCHARGE T{s}"),
            &m_dis,
            "process_out",
            &fe_id,
            "process_in",
        ));
        g.edges.push(edge(
            &format!("e-fe-aov{s}"),
            EdgeDomain::ProcessPipe,
            &format!("DISCHARGE T{s}"),
            &fe_id,
            "process_out",
            &j_id,
            "process_in",
        ));
        g.edges.push(edge(
            &format!("e-aov-m3{s}"),
            EdgeDomain::ProcessPipe,
            &format!("DISCHARGE T{s}"),
            &j_id,
            "process_out",
            &m3_id,
            "process_in",
        ));
        g.edges.push(edge(
            &format!("e-m3-ck{s}"),
            EdgeDomain::ProcessPipe,
            &format!("DISCHARGE T{s}"),
            &m3_id,
            "process_out",
            &ck_id,
            "process_in",
        ));

        // 1→2 outlet manifold per train
        g.edges.push(edge(
            &format!("e-ck-oa{s}"),
            EdgeDomain::ProcessPipe,
            "",
            &ck_id,
            "process_out",
            &format!("SOV-O{s}A"),
            "process_in",
        ));
        g.edges.push(edge(
            &format!("e-oa-ka{s}"),
            EdgeDomain::ProcessPipe,
            "",
            &format!("SOV-O{s}A"),
            "process_out",
            &format!("VK-O{s}A"),
            "process_in",
        ));
        g.edges.push(edge(
            &format!("e-ka-outa{s}"),
            EdgeDomain::ProcessPipe,
            "",
            &format!("VK-O{s}A"),
            "process_out",
            &format!("OUT-{s}A"),
            "process_in",
        ));
        g.edges.push(edge(
            &format!("e-ck-ob{s}"),
            EdgeDomain::ProcessPipe,
            "",
            &ck_id,
            "branch_out",
            &format!("SOV-O{s}B"),
            "process_in",
        ));
        g.edges.push(edge(
            &format!("e-ob-kb{s}"),
            EdgeDomain::ProcessPipe,
            "",
            &format!("SOV-O{s}B"),
            "process_out",
            &format!("VK-O{s}B"),
            "process_in",
        ));
        g.edges.push(edge(
            &format!("e-kb-outb{s}"),
            EdgeDomain::ProcessPipe,
            "",
            &format!("VK-O{s}B"),
            "process_out",
            &format!("OUT-{s}B"),
            "process_in",
        ));

        // Parallel HX bypass loop: split after FE -> VK-LA -> HX-L -> VK-LB -> rejoin before SOV-M
        for mut be in [
            edge(
                &format!("e-byp-in{s}"),
                EdgeDomain::ProcessPipe,
                "",
                &fe_id,
                "bypass_out",
                &format!("VK-L{s}A"),
                "process_in",
            ),
            edge(
                &format!("e-byp-hx1-{s}"),
                EdgeDomain::ProcessPipe,
                "",
                &format!("VK-L{s}A"),
                "process_out",
                &format!("HX-L{s}"),
                "process_in",
            ),
            edge(
                &format!("e-byp-hx2-{s}"),
                EdgeDomain::ProcessPipe,
                "",
                &format!("HX-L{s}"),
                "process_out",
                &format!("VK-L{s}B"),
                "process_in",
            ),
            edge(
                &format!("e-byp-out{s}"),
                EdgeDomain::ProcessPipe,
                "",
                &format!("VK-L{s}B"),
                "process_out",
                &m3_id,
                "bypass_in",
            ),
        ] {
            be.is_bypass = true;
            g.edges.push(be);
        }

        // Sample line: 3-way solenoid branch -> Conductivity Cell -> return strictly DOWNSTREAM of check valve
        g.edges.push(edge(
            &format!("e-smp-in{s}"),
            EdgeDomain::SampleLine,
            "",
            &m3_id,
            "sample_out",
            &format!("CELL-N{s}"),
            "sample_in",
        ));
        g.edges.push(edge(
            &format!("e-smp-out{s}"),
            EdgeDomain::SampleLine,
            "",
            &format!("CELL-N{s}"),
            "sample_out",
            &ck_id,
            "sample_return",
        ));

        // Discharge relief: anchored AFTER pump discharge MOV (NEVER on suction, NEVER past LC crossover!)
        g.edges.push(edge(
            &format!("e-rel-in{s}"),
            EdgeDomain::ReliefLine,
            "RELIEF",
            &m_dis,
            "relief",
            &format!("PSV-G{s}"),
            "relief_in",
        ));
        g.edges.push(edge(
            &format!("e-rel-hdr{s}"),
            EdgeDomain::ReliefLine,
            "RELIEF HEADER",
            &format!("PSV-G{s}"),
            "relief_out",
            "HDR-REL",
            "relief_in",
        ));

        // Utility IA strictly to physical pneumatic actuator / I/P converter of AOV (NEVER to logical TI faceplate!)
        g.edges.push(edge(
            &format!("e-ia-aov{s}"),
            EdgeDomain::UtilityLine,
            "IA SUPPLY",
            "UTIL-IA",
            "utility_air",
            &j_id,
            "utility_air",
        ));

        // Control signals strictly between SignalOut / SignalIn ports
        g.edges.push(edge(
            &format!("sig-fe-fc{s}"),
            EdgeDomain::ControlSignal,
            "",
            &fe_id,
            "signal_out",
            &format!("FC-{s}"),
            "signal_in",
        ));
        g.edges.push(edge(
            &format!("sig-hx-ti{s}"),
            EdgeDomain::ControlSignal,
            "",
            &format!("HX-L{s}"),
            "signal_out",
            &format!("TI-{s}"),
            "signal_in",
        ));
        g.edges.push(edge(
            &format!("sig-ti-aov{s}"),
            EdgeDomain::ControlSignal,
            "",
            &format!("TI-{s}"),
            "signal_out",
            &j_id,
            "signal_in",
        ));
        g.edges.push(edge(
            &format!("sig-cell-ai{s}"),
            EdgeDomain::ControlSignal,
            "",
            &format!("CELL-N{s}"),
            "signal_out",
            &format!("AI-N{s}"),
            "signal_in",
        ));
        g.edges.push(edge(
            &format!("sig-ai-sov{s}"),
            EdgeDomain::ControlSignal,
            "",
            &format!("AI-N{s}"),
            "signal_out",
            &m3_id,
            "signal_in",
        ));
    }

    // Tank top Rupture Disc -> Relief Header
    g.edges.push(edge(
        "e-tk-rd",
        EdgeDomain::ReliefLine,
        "TANK RELIEF",
        "TK-A",
        "relief",
        "RD-B",
        "relief_in",
    ));
    g.edges.push(edge(
        "e-rd-hdr",
        EdgeDomain::ReliefLine,
        "RELIEF HEADER",
        "RD-B",
        "relief_out",
        "HDR-REL",
        "relief_in",
    ));

    // Three vertical crossovers between Train 1 and Train 2: (D) LO on suction, (H1) LC before flow meters, (H2) LC after flow meters
    for (id, tag, state, a, b) in [
        ("XV-D", "V-D", "LO", "MOV-C1A", "MOV-C2A"),
        ("XV-H1", "V-H1", "LC", "MOV-C1B", "MOV-C2B"),
        ("XV-H2", "V-H2", "LC", "FE-1", "FE-I"),
    ] {
        let mut xv = GraphNode::new(id, tag, NodeSubtype::ManualValve);
        xv.normal_state = Some(state.into());
        g.nodes.push(xv);
        let mut e1 = edge(
            &format!("e-xo-1-{id}"),
            EdgeDomain::ProcessPipe,
            "",
            a,
            "branch_out",
            id,
            "process_in",
        );
        e1.is_crossover = true;
        let mut e2 = edge(
            &format!("e-xo-2-{id}"),
            EdgeDomain::ProcessPipe,
            "",
            id,
            "process_out",
            b,
            "process_in",
        );
        e2.is_crossover = true;
        g.edges.push(e1);
        g.edges.push(e2);
    }

    HmiModel {
        metadata: DisplayMetadata {
            doc_number: "QA-DUAL-TRAIN".into(),
            revision: "0".into(),
            title: "DUAL-TRAIN PUMPING & HEAT EXCHANGE — TANK (A)".into(),
            primary_tag: "TANK-A".into(),
            module_code: "TRAINS 1 & 2".into(),
            project_name: "TOPOLOGY-DRIVEN QA".into(),
            equipment_rating: "DUAL TRAIN".into(),
        },
        topology_confidence: TopologyConfidence::Confirmed,
        design_specs: vec![
            ("FEED".into(), "TANK (A) + RUPTURE DISC (B)".into()),
            (
                "TRAINS".into(),
                "2x PARALLEL PUMP (E) + CHECK (F) + MOV (C) + PSV (G)".into(),
            ),
            (
                "METERING".into(),
                "T1 ORIFICE + T2 VENTURI (I) + 2x CROSSOVER (H) LC".into(),
            ),
            (
                "EXCHANGERS".into(),
                "2x HX (L) PARALLEL BYPASS + AOV (J) + 4x OUTLETS (O/K)".into(),
            ),
        ],
        process_graph: Some(g),
        ..Default::default()
    }
}

#[test]
fn topology_1_dual_train_symmetric_passes_qa_gate_and_renders_all_symbols() {
    let model = build_dual_train_symmetric_model();
    let graph = model.process_graph.as_ref().expect("process_graph");
    let analysis = graph.analyze_topology();
    assert_eq!(analysis.kind, TopologyKind::ParallelTrains);
    assert_eq!(analysis.trains.len(), 2);
    assert_eq!(analysis.crossovers.len(), 3);
    assert_eq!(analysis.relief_branches.len(), 3); // Tank RD-B + PSV-G1 + PSV-G2
    assert_eq!(analysis.trains[0].outlet_branches.len(), 2);
    assert_eq!(analysis.trains[1].outlet_branches.len(), 2);

    let mut plan = compute_layout(&model);
    let audit = resolve_collisions(&mut plan);
    let report = validate_pre_render(graph, &plan, &audit);

    assert!(
        report.passed,
        "Dual-train symmetric topology must pass all 5 QA Gate invariants, got violations: {:#?}",
        report.violations
    );

    // Ensure no fixed single-pump template titles leaked into zone headers
    assert!(
        !plan
            .zones
            .iter()
            .any(|z| z.title.contains("MINIMUM FLOW / RECYCLE")),
        "Dual-train layout must not force a fixed 'MINIMUM FLOW / RECYCLE' zone header"
    );

    // Ensure BOTH discharge PSV-G1 and PSV-G2 sit downstream of PUMP-E1/E2 AND strictly UPSTREAM of crossover XV-H1!
    let p1_x = plan.node_positions["PUMP-E1"].0;
    let psv1_x = plan.node_positions["PSV-G1"].0;
    let psv2_x = plan.node_positions["PSV-G2"].0;
    let xover_h1_x = plan.node_positions["XV-H1"].0;
    assert!(
        psv1_x > p1_x && psv1_x < xover_h1_x,
        "PSV-G1 must stay downstream of PUMP-E1 and strictly upstream of crossover XV-H1 (pump={p1_x}, psv1={psv1_x}, vh1={xover_h1_x})"
    );
    assert!(
        psv2_x > p1_x && psv2_x < xover_h1_x,
        "PSV-G2 must stay downstream of PUMP-E2 and strictly upstream of crossover XV-H1 (pump={p1_x}, psv2={psv2_x}, vh1={xover_h1_x})"
    );

    // Ensure all 4 manifold outlets have unique train-scoped sheet_refs (OUT-1A, OUT-1B, OUT-2A, OUT-2B)
    let out_refs: Vec<&str> = plan
        .connectors
        .iter()
        .filter(|c| c.node.sheet_ref.starts_with("OUT-"))
        .map(|c| c.node.sheet_ref.as_str())
        .collect();
    assert_eq!(out_refs, vec!["OUT-1A", "OUT-1B", "OUT-2A", "OUT-2B"]);

    // Ensure dual inlet/outlet TE signals anchor on HX inlet & outlet pipes (not center of shell)
    assert!(
        plan.signals.iter().any(|s| s.from_tag == "HX-L1:IN")
            && plan.signals.iter().any(|s| s.from_tag == "HX-L1:OUT"),
        "TI-1 must receive dual inlet/outlet TE dashed signals from HX-L1"
    );

    // Ensure sample return anchor sits strictly downstream of NRV-K1 (CHK-K1)
    let chk_k1_x = plan.node_positions["CHK-K1"].0;
    let smp1_ret = plan
        .branch_anchors
        .iter()
        .find(|a| a.kind == "sample_return" && a.from_node == "CHK-K1")
        .expect("sample return anchor on CHK-K1");
    assert!(
        smp1_ret.tap_x > chk_k1_x,
        "Conductivity cell sample return must tap strictly downstream of CHK-K1 (chk_x={chk_k1_x}, tap_x={})",
        smp1_ret.tap_x
    );

    // Render SVG and confirm valid XML + authentic ISA symbols
    let rendered = render_experion_4k_svg(&plan).expect("render dual-train topology SVG");
    validate_svg_xml(&rendered.svg).expect("valid XML");
    assert!(rendered
        .svg
        .contains(r#"data-symbol="centrifugal-pump-volute""#));
    assert!(rendered.svg.contains(r#"data-symbol="cone-roof-tank""#));
    assert!(rendered.svg.contains(r#"data-element-type="venturi""#));
    assert!(rendered
        .svg
        .contains(r#"data-element-type="conductivity-cell""#));
    assert!(
        !plan.junction_dots.is_empty(),
        "Real T-junctions must emit junction dots"
    );
}

#[test]
fn topology_2_single_train_with_recycle_passes_qa_gate_via_graph() {
    let mut g = ProcessGraph::default();
    let mut inlet = GraphNode::new("IN-1", "FEED INLET", NodeSubtype::ProcessInlet);
    inlet.label = "10\"-PL-101".into();
    let mut mov = GraphNode::new("XV-101", "XV-101", NodeSubtype::Mov);
    mov.fail_mode = Some("FC".into());
    let pump = GraphNode::new("P-101A", "P-101A", NodeSubtype::CentrifugalPump);
    let chk = GraphNode::new("NRV-101", "NRV-101", NodeSubtype::CheckValve);
    let fe = GraphNode::new("FE-103", "FE-103", NodeSubtype::OrificePlate);
    let v_out = GraphNode::new("HV-104", "HV-104", NodeSubtype::ManualValve);
    let out_main = GraphNode::new("OUT-MAIN", "TO PROCESS HEADER", NodeSubtype::ProcessOutlet);

    let mut fv_rec = GraphNode::new("FV-103", "FV-103", NodeSubtype::Aov);
    fv_rec.fail_mode = Some("FO".into());
    let out_rec = GraphNode::new("OUT-REC", "MIN FLOW RECYCLE", NodeSubtype::ProcessOutlet);

    let mut psv = GraphNode::new("PSV-101", "PSV-101", NodeSubtype::Psv);
    psv.setpoint = Some("28 barg".into());
    let rh = GraphNode::new("HDR-FLARE", "FLARE HEADER", NodeSubtype::ReliefHeader);

    let mut fic = GraphNode::new("FIC-103", "FIC-103", NodeSubtype::FlowInstrument);
    fic.transmitter_tag = Some("FIT-103".into());
    fic.unit = "m³/h".into();

    g.nodes.extend([
        inlet, mov, pump, chk, fe, v_out, out_main, fv_rec, out_rec, psv, rh, fic,
    ]);
    g.edges.extend([
        edge(
            "p1",
            EdgeDomain::ProcessPipe,
            "SUCTION",
            "IN-1",
            "process_out",
            "XV-101",
            "process_in",
        ),
        edge(
            "p2",
            EdgeDomain::ProcessPipe,
            "SUCTION",
            "XV-101",
            "process_out",
            "P-101A",
            "process_in",
        ),
        edge(
            "p3",
            EdgeDomain::ProcessPipe,
            "DISCHARGE",
            "P-101A",
            "process_out",
            "NRV-101",
            "process_in",
        ),
        edge(
            "p4",
            EdgeDomain::ProcessPipe,
            "DISCHARGE",
            "NRV-101",
            "process_out",
            "FE-103",
            "process_in",
        ),
        edge(
            "p5",
            EdgeDomain::ProcessPipe,
            "DISCHARGE",
            "FE-103",
            "process_out",
            "HV-104",
            "process_in",
        ),
        edge(
            "p6",
            EdgeDomain::ProcessPipe,
            "DISCHARGE",
            "HV-104",
            "process_out",
            "OUT-MAIN",
            "process_in",
        ),
        edge(
            "p7",
            EdgeDomain::ProcessPipe,
            "RECYCLE",
            "FE-103",
            "branch_out",
            "FV-103",
            "process_in",
        ),
        edge(
            "p8",
            EdgeDomain::ProcessPipe,
            "RECYCLE",
            "FV-103",
            "process_out",
            "OUT-REC",
            "process_in",
        ),
        edge(
            "r1",
            EdgeDomain::ReliefLine,
            "RELIEF",
            "NRV-101",
            "relief",
            "PSV-101",
            "relief_in",
        ),
        edge(
            "r2",
            EdgeDomain::ReliefLine,
            "FLARE",
            "PSV-101",
            "relief_out",
            "HDR-FLARE",
            "relief_in",
        ),
        edge(
            "s1",
            EdgeDomain::ControlSignal,
            "",
            "FE-103",
            "signal_out",
            "FIC-103",
            "signal_in",
        ),
        edge(
            "s2",
            EdgeDomain::ControlSignal,
            "",
            "FIC-103",
            "signal_out",
            "FV-103",
            "signal_in",
        ),
    ]);

    let model = HmiModel {
        metadata: DisplayMetadata {
            doc_number: "QA-SINGLE-REC".into(),
            revision: "0".into(),
            title: "SINGLE PUMP TRAIN WITH RECYCLE".into(),
            primary_tag: "P-101A".into(),
            module_code: "U100".into(),
            project_name: "TOPOLOGY QA".into(),
            equipment_rating: "API 610".into(),
        },
        topology_confidence: TopologyConfidence::Confirmed,
        process_graph: Some(g),
        ..Default::default()
    };

    let graph = model.process_graph.as_ref().unwrap();
    let analysis = graph.analyze_topology();
    assert_eq!(analysis.kind, TopologyKind::SingleTrainWithRecycle);
    assert_eq!(analysis.recycle_branches.len(), 1);

    let mut plan = compute_layout(&model);
    let audit = resolve_collisions(&mut plan);
    let report = validate_pre_render(graph, &plan, &audit);
    assert!(
        report.passed,
        "Single train with recycle must pass all 5 QA Gate invariants: {:#?}",
        report.violations
    );
    let rendered = render_experion_4k_svg(&plan).expect("render single recycle SVG");
    validate_svg_xml(&rendered.svg).expect("valid XML");
}

#[test]
fn topology_3_branching_manifold_1_to_3_passes_qa_gate_with_independent_loops() {
    let mut g = ProcessGraph::default();
    g.nodes.extend([
        GraphNode::new("IN-HDR", "MAIN HEADER IN", NodeSubtype::ProcessInlet),
        GraphNode::new("V-301", "V-301", NodeSubtype::HorizontalVessel),
        GraphNode::new("FE-301", "FE-301", NodeSubtype::OrificePlate),
    ]);
    g.edges.extend([
        edge(
            "m1",
            EdgeDomain::ProcessPipe,
            "INLET",
            "IN-HDR",
            "process_out",
            "V-301",
            "process_in",
        ),
        edge(
            "m2",
            EdgeDomain::ProcessPipe,
            "HEADER",
            "V-301",
            "process_out",
            "FE-301",
            "process_in",
        ),
    ]);

    for (idx, tag_s) in ["A", "B", "C"].iter().enumerate() {
        let fv_id = format!("FV-301{tag_s}");
        let hv_id = format!("HV-301{tag_s}");
        let out_id = format!("OUT-{tag_s}");
        let fc_id = format!("FIC-301{tag_s}");

        let mut fv = GraphNode::new(&fv_id, &fv_id, NodeSubtype::Aov);
        fv.fail_mode = Some("FC".into());
        let hv = GraphNode::new(&hv_id, &hv_id, NodeSubtype::ManualValve);
        let out = GraphNode::new(&out_id, format!("USER {tag_s}"), NodeSubtype::ProcessOutlet);
        let mut fc = GraphNode::new(&fc_id, &fc_id, NodeSubtype::FlowInstrument);
        fc.unit = "t/h".into();
        g.nodes.extend([fv, hv, out, fc]);

        g.edges.extend([
            edge(
                &format!("b-split-{idx}"),
                EdgeDomain::ProcessPipe,
                "",
                "FE-301",
                "process_out",
                &fv_id,
                "process_in",
            ),
            edge(
                &format!("b-hv-{idx}"),
                EdgeDomain::ProcessPipe,
                "",
                &fv_id,
                "process_out",
                &hv_id,
                "process_in",
            ),
            edge(
                &format!("b-out-{idx}"),
                EdgeDomain::ProcessPipe,
                "",
                &hv_id,
                "process_out",
                &out_id,
                "process_in",
            ),
            edge(
                &format!("b-sig-{idx}"),
                EdgeDomain::ControlSignal,
                "",
                &fc_id,
                "signal_out",
                &fv_id,
                "signal_in",
            ),
        ]);
    }

    let model = HmiModel {
        metadata: DisplayMetadata {
            doc_number: "QA-MANIFOLD-1-3".into(),
            revision: "0".into(),
            title: "1-TO-3 DISTRIBUTION MANIFOLD".into(),
            primary_tag: "V-301".into(),
            module_code: "U300".into(),
            project_name: "TOPOLOGY QA".into(),
            equipment_rating: "MANIFOLD".into(),
        },
        topology_confidence: TopologyConfidence::Confirmed,
        process_graph: Some(g),
        ..Default::default()
    };

    let graph = model.process_graph.as_ref().unwrap();
    let analysis = graph.analyze_topology();
    assert_eq!(analysis.kind, TopologyKind::BranchingManifold);
    assert_eq!(analysis.trains[0].outlet_branches.len(), 3);

    let mut plan = compute_layout(&model);
    let audit = resolve_collisions(&mut plan);
    let report = validate_pre_render(graph, &plan, &audit);
    assert!(
        report.passed,
        "1→3 manifold must pass all 5 QA Gate invariants: {:#?}",
        report.violations
    );
    let rendered = render_experion_4k_svg(&plan).expect("render 1->3 manifold SVG");
    validate_svg_xml(&rendered.svg).expect("valid XML");
}

#[test]
fn qa_gate_detects_orphan_domain_leak_parity_order_and_collision_violations() {
    // Construct an intentionally defective graph:
    // - Orphan equipment PUMP-ORPHAN with 0 process edges
    // - UtilityLine illegally connected to process_in port of V-1
    let mut g = ProcessGraph::default();
    g.nodes.extend([
        GraphNode::new("IN", "IN", NodeSubtype::ProcessInlet),
        GraphNode::new("V-1", "V-1", NodeSubtype::ManualValve),
        GraphNode::new("OUT", "OUT", NodeSubtype::ProcessOutlet),
        GraphNode::new("PUMP-ORPHAN", "PUMP-ORPHAN", NodeSubtype::CentrifugalPump),
        GraphNode::new("IA", "IA", NodeSubtype::UtilitySource),
    ]);
    g.edges.extend([
        edge(
            "e1",
            EdgeDomain::ProcessPipe,
            "",
            "IN",
            "process_out",
            "V-1",
            "process_in",
        ),
        edge(
            "e2",
            EdgeDomain::ProcessPipe,
            "",
            "V-1",
            "process_out",
            "OUT",
            "process_in",
        ),
        // Illegal domain crossing: UtilityLine into process_in!
        edge(
            "bad-util",
            EdgeDomain::UtilityLine,
            "IA",
            "IA",
            "utility_air",
            "V-1",
            "process_in",
        ),
    ]);

    let model = HmiModel {
        process_graph: Some(g.clone()),
        ..Default::default()
    };
    let mut plan = compute_layout(&model);
    // Artificially invert order of V-1 vs OUT to test TopologicalOrderViolation
    plan.node_positions.insert("V-1".into(), (1500.0, 800.0));
    plan.node_positions.insert("OUT".into(), (1200.0, 800.0));
    let audit = resolve_collisions(&mut plan);
    let report = validate_pre_render(&g, &plan, &audit);

    assert!(!report.passed, "Defective graph must fail QA Gate");
    assert!(
        report
            .violations
            .iter()
            .any(|v| v.kind == QaGateViolationKind::OrphanProcessNode && v.subject == "PUMP-ORPHAN"),
        "QA Gate must catch orphan PUMP-ORPHAN: {:?}",
        report.violations
    );
    assert!(
        report
            .violations
            .iter()
            .any(|v| v.kind == QaGateViolationKind::DomainBoundaryViolation),
        "QA Gate must catch UtilityLine entering process_in: {:?}",
        report.violations
    );
    assert!(
        report
            .violations
            .iter()
            .any(|v| v.kind == QaGateViolationKind::InventoryParityMismatch),
        "QA Gate must catch unrendered orphan equipment inventory mismatch: {:?}",
        report.violations
    );
    assert!(
        report
            .violations
            .iter()
            .any(|v| v.kind == QaGateViolationKind::TopologicalOrderViolation),
        "QA Gate must catch reversed horizontal topological order: {:?}",
        report.violations
    );
}

#[test]
fn topology_4_multi_train_common_inlet_valve_bypass_cascade_ratio() {
    // Synthetic 3-train process with:
    // - Upstream ProcessInlet feeding a common storage tank (`SUP-400 -> TK-401`)
    // - Train 0 & Train 1 fed from `TK-401`; Train 2 fed from a train-local `ProcessInlet` (`IN-402`)
    // - 1-node NC manual bypass around each control valve station (`HV -> FV -> HV || BV NC`)
    // - Cascade (`LIC-402 -> FIC-401`) and cross-train ratio (`FIC-402 -> FIC-403`) signals
    // - Zero heat exchangers -> zone headers must NOT falsely say "HEAT EXCHANGE"
    let mut g = ProcessGraph::default();
    g.nodes.extend([
        GraphNode::new("SUP-400", "SUPPLY HEADER", NodeSubtype::ProcessInlet),
        GraphNode::new("TK-401", "TK-401", NodeSubtype::Tank),
    ]);

    for t in 0..3usize {
        let n = t + 1;
        if t == 2 {
            let mut tin = GraphNode::new("IN-402", "FROM TK-402", NodeSubtype::ProcessInlet);
            tin.train_hint = Some(t);
            g.nodes.push(tin);
        }
        let mut hv_suc = GraphNode::new(
            format!("HV-40{n}"),
            format!("HV-40{n}"),
            NodeSubtype::ManualValve,
        );
        hv_suc.train_hint = Some(t);
        let mut pump = GraphNode::new(
            format!("P-40{n}"),
            format!("P-40{n}"),
            NodeSubtype::CentrifugalPump,
        );
        pump.train_hint = Some(t);
        let mut fe = GraphNode::new(
            format!("FE-40{n}"),
            format!("FE-40{n}"),
            NodeSubtype::OrificePlate,
        );
        fe.train_hint = Some(t);
        let mut hv_a = GraphNode::new(
            format!("HV-40{n}A"),
            format!("HV-40{n}A"),
            NodeSubtype::ManualValve,
        );
        hv_a.train_hint = Some(t);
        let mut fv = GraphNode::new(format!("FV-40{n}"), format!("FV-40{n}"), NodeSubtype::Aov);
        fv.train_hint = Some(t);
        fv.fail_mode = Some("FC".into());
        let mut hv_b = GraphNode::new(
            format!("HV-40{n}B"),
            format!("HV-40{n}B"),
            NodeSubtype::ManualValve,
        );
        hv_b.train_hint = Some(t);
        let mut bv = GraphNode::new(
            format!("BV-40{n}"),
            format!("BV-40{n}"),
            NodeSubtype::ManualValve,
        );
        bv.train_hint = Some(t);
        bv.normal_state = Some("NC".into());
        let mut out = GraphNode::new(
            format!("OUT-40{n}"),
            format!("TO DEST {n}"),
            NodeSubtype::ProcessOutlet,
        );
        out.train_hint = Some(t);
        let mut fic = GraphNode::new(
            format!("FIC-40{n}"),
            format!("FIC-40{n}"),
            NodeSubtype::FlowInstrument,
        );
        fic.train_hint = Some(t);
        fic.alarms = vec!["FAL".into()];
        g.nodes
            .extend([hv_suc, pump, fe, hv_a, fv, hv_b, bv, out, fic]);
    }
    let mut tk2 = GraphNode::new("TK-402", "TK-402", NodeSubtype::VerticalVessel);
    tk2.train_hint = Some(0);
    let mut lic2 = GraphNode::new("LIC-402", "LIC-402", NodeSubtype::LevelInstrument);
    lic2.train_hint = Some(0);
    lic2.alarms = vec!["LAH".into(), "LAL".into()];
    g.nodes.extend([tk2, lic2]);

    g.edges.push(edge(
        "e-sup",
        EdgeDomain::ProcessPipe,
        "SUPPLY",
        "SUP-400",
        "process_out",
        "TK-401",
        "process_in",
    ));
    for t in 0..3usize {
        let n = t + 1;
        let src = if t == 2 { "IN-402" } else { "TK-401" };
        let src_port = if t == 2 {
            "process_out"
        } else {
            "process_out_1"
        };
        let hv_s = format!("HV-40{n}");
        let p = format!("P-40{n}");
        let fe = format!("FE-40{n}");
        let hv_a = format!("HV-40{n}A");
        let fv = format!("FV-40{n}");
        let hv_b = format!("HV-40{n}B");
        let bv = format!("BV-40{n}");
        let out = format!("OUT-40{n}");
        let fic = format!("FIC-40{n}");

        g.edges.extend([
            edge(
                &format!("e{n}-0"),
                EdgeDomain::ProcessPipe,
                "",
                src,
                src_port,
                &hv_s,
                "process_in",
            ),
            edge(
                &format!("e{n}-1"),
                EdgeDomain::ProcessPipe,
                "",
                &hv_s,
                "process_out",
                &p,
                "process_in",
            ),
            edge(
                &format!("e{n}-2"),
                EdgeDomain::ProcessPipe,
                "",
                &p,
                "process_out",
                &fe,
                "process_in",
            ),
            edge(
                &format!("e{n}-3"),
                EdgeDomain::ProcessPipe,
                "",
                &fe,
                "process_out",
                &hv_a,
                "process_in",
            ),
            edge(
                &format!("e{n}-4"),
                EdgeDomain::ProcessPipe,
                "",
                &hv_a,
                "process_out",
                &fv,
                "process_in",
            ),
            edge(
                &format!("e{n}-5"),
                EdgeDomain::ProcessPipe,
                "",
                &fv,
                "process_out",
                &hv_b,
                "process_in",
            ),
        ]);
        let after_b = if t == 0 {
            g.edges.push(edge(
                "e1-6",
                EdgeDomain::ProcessPipe,
                "",
                &hv_b,
                "process_out",
                "TK-402",
                "process_in",
            ));
            g.edges.push(edge(
                "e1-7",
                EdgeDomain::ProcessPipe,
                "",
                "TK-402",
                "process_out",
                &out,
                "process_in",
            ));
            "TK-402".to_string()
        } else {
            g.edges.push(edge(
                &format!("e{n}-6"),
                EdgeDomain::ProcessPipe,
                "",
                &hv_b,
                "process_out",
                &out,
                "process_in",
            ));
            out.clone()
        };
        let mut b1 = edge(
            &format!("b{n}-1"),
            EdgeDomain::ProcessPipe,
            "",
            &fe,
            "bypass_out",
            &bv,
            "process_in",
        );
        b1.is_bypass = true;
        let mut b2 = edge(
            &format!("b{n}-2"),
            EdgeDomain::ProcessPipe,
            "",
            &bv,
            "process_out",
            &after_b,
            "bypass_in",
        );
        b2.is_bypass = true;
        g.edges.extend([
            b1,
            b2,
            edge(
                &format!("s{n}-fe"),
                EdgeDomain::ControlSignal,
                "",
                &fe,
                "signal_out",
                &fic,
                "signal_in",
            ),
            edge(
                &format!("s{n}-fv"),
                EdgeDomain::ControlSignal,
                "",
                &fic,
                "signal_out",
                &fv,
                "signal_in",
            ),
        ]);
    }
    g.edges.extend([
        edge(
            "s-tk2-lic2",
            EdgeDomain::ControlSignal,
            "",
            "TK-402",
            "signal_out",
            "LIC-402",
            "signal_in",
        ),
        edge(
            "s-cascade",
            EdgeDomain::ControlSignal,
            "REMOTE SP",
            "LIC-402",
            "signal_out",
            "FIC-401",
            "signal_in",
        ),
        edge(
            "s-ratio",
            EdgeDomain::ControlSignal,
            "RATIO SP",
            "FIC-402",
            "signal_out",
            "FIC-403",
            "signal_in",
        ),
    ]);

    let model = HmiModel {
        metadata: DisplayMetadata {
            doc_number: "QA-MULTI-CASCADE-RATIO".into(),
            revision: "0".into(),
            title: "3-TRAIN CASCADE & RATIO CONTROL".into(),
            primary_tag: "TK-401".into(),
            module_code: "U400".into(),
            project_name: "TOPOLOGY QA".into(),
            equipment_rating: "3-TRAIN".into(),
        },
        topology_confidence: TopologyConfidence::Confirmed,
        process_graph: Some(g),
        ..Default::default()
    };

    let graph = model.process_graph.as_ref().unwrap();
    let analysis = graph.analyze_topology();
    assert_eq!(analysis.kind, TopologyKind::ParallelTrains);
    assert_eq!(analysis.trains.len(), 3);
    assert_eq!(analysis.common_sources, vec!["TK-401".to_string()]);
    assert_eq!(
        analysis.common_source_inlets,
        vec![("SUP-400".to_string(), "TK-401".to_string())]
    );
    for train in &analysis.trains {
        assert!(
            !train.title.contains("HEAT EXCHANGE"),
            "Train without HX must not display HEAT EXCHANGE in zone header: {}",
            train.title
        );
        assert!(
            train.title.contains("FLOW CONTROL"),
            "Train with AOV control valve should display FLOW CONTROL: {}",
            train.title
        );
    }

    let mut plan = compute_layout(&model);
    let audit = resolve_collisions(&mut plan);
    let report = validate_pre_render(graph, &plan, &audit);
    assert!(
        report.passed,
        "3-train cascade/ratio topology must pass all 5 QA Gate invariants: {:#?}",
        report.violations
    );
    let rendered = render_experion_4k_svg(&plan).expect("render 3-train SVG");
    validate_svg_xml(&rendered.svg).expect("valid XML");
}

#[test]
fn qa_gate_enforces_all_five_polish_invariants_and_class_tag_normalizer() {
    // 1. Verify ProcessGraph::normalize_class_tags fixes swapped class letters (e.g. MOV-D1 -> MOV-C2)
    let mut norm_g = ProcessGraph::default();
    let mut m1 = GraphNode::new("M1", "MOV-C1", NodeSubtype::Mov);
    m1.class_code = Some("C".into());
    let mut m2 = GraphNode::new("M2", "MOV-D1", NodeSubtype::Mov);
    m2.class_code = Some("C".into());
    let mut m3 = GraphNode::new("M3", "MOV-D2", NodeSubtype::Mov);
    m3.class_code = Some("C".into());
    norm_g.nodes.extend([m1, m2, m3]);
    norm_g.normalize_class_tags();
    let tags: Vec<&str> = norm_g.nodes.iter().map(|n| n.tag.as_str()).collect();
    assert_eq!(tags, vec!["MOV-C1", "MOV-C2", "MOV-C3"]);

    // 2. Build a defective graph triggering ALL FIVE new QA Gate polish invariants:
    //    - DuplicateTagOrSheetRef (duplicate valve tag + duplicate connector sheet_ref)
    //    - ClassPrefixInconsistency (MOV node with class_code="C" tagged "MOV-D1" + Pump tagged "HV-99")
    //    - BranchSegmentDrift (PSV anchor drifted past crossover on same segment)
    //    - InvalidUtilityTarget (UtilityLine IA terminating at logical faceplate TI-1)
    //    - LabelSymbolCollision (valve label forced onto its own body_rect)
    let mut g = ProcessGraph::default();
    let mut mov_bad = GraphNode::new("MOV-1", "MOV-D1", NodeSubtype::Mov);
    mov_bad.class_code = Some("C".into());
    let mov_dup = GraphNode::new("MOV-2", "MOV-D1", NodeSubtype::Mov); // duplicate tag!
    let pump_bad = GraphNode::new("P-1", "HV-99", NodeSubtype::CentrifugalPump); // wrong prefix for pump!
    let ti = GraphNode::new("TI-1", "TI-1", NodeSubtype::TempInstrument);
    let ia = GraphNode::new("IA-1", "INST AIR", NodeSubtype::UtilitySource);
    let inp = GraphNode::new("IN-1", "INLET", NodeSubtype::ProcessInlet);
    let out1 = GraphNode::new("OUT-1", "OUTLET 1", NodeSubtype::ProcessOutlet);
    let out2 = GraphNode::new("OUT-2", "OUTLET 2", NodeSubtype::ProcessOutlet);
    g.nodes
        .extend([inp, mov_bad, mov_dup, pump_bad, out1, out2, ti, ia]);
    g.edges.extend([
        edge(
            "e1",
            EdgeDomain::ProcessPipe,
            "",
            "IN-1",
            "process_out",
            "MOV-1",
            "process_in",
        ),
        edge(
            "e2",
            EdgeDomain::ProcessPipe,
            "",
            "MOV-1",
            "process_out",
            "P-1",
            "process_in",
        ),
        edge(
            "e3",
            EdgeDomain::ProcessPipe,
            "",
            "P-1",
            "process_out",
            "MOV-2",
            "process_in",
        ),
        edge(
            "e4",
            EdgeDomain::ProcessPipe,
            "",
            "MOV-2",
            "process_out",
            "OUT-1",
            "process_in",
        ),
        edge(
            "e5",
            EdgeDomain::ProcessPipe,
            "",
            "MOV-2",
            "branch_out",
            "OUT-2",
            "process_in",
        ),
        // Illegal utility target: UtilityLine terminating at logical faceplate TI-1!
        edge(
            "u1",
            EdgeDomain::UtilityLine,
            "IA",
            "IA-1",
            "utility_air",
            "TI-1",
            "utility_air",
        ),
    ]);

    let model = HmiModel {
        process_graph: Some(g.clone()),
        ..Default::default()
    };
    let mut plan = compute_layout(&model);
    let audit = resolve_collisions(&mut plan);

    // Inject duplicate off-page sheet_ref on connectors
    if plan.connectors.len() >= 2 {
        let first_ref = plan.connectors[0].node.sheet_ref.clone();
        plan.connectors[1].node.sheet_ref = first_ref;
    }
    // Inject branch segment drift (relief order 0 placed downstream of crossover order 1 on MOV-1 -> P-1)
    let x_mov1 = plan.node_positions["MOV-1"].0;
    let x_p1 = plan.node_positions["P-1"].0;
    plan.branch_anchors.push(pid_pipeline::PlacedBranchAnchor {
        branch_id: "rel-drift".into(),
        kind: "relief".into(),
        from_node: "MOV-1".into(),
        to_node: "P-1".into(),
        tap_x: x_p1 + 45.0, // drifted past P-1!
        tap_y: 600.0,
        order_index: 0,
    });
    plan.branch_anchors.push(pid_pipeline::PlacedBranchAnchor {
        branch_id: "xover-ref".into(),
        kind: "crossover".into(),
        from_node: "MOV-1".into(),
        to_node: "P-1".into(),
        tap_x: (x_mov1 + x_p1) * 0.5,
        tap_y: 600.0,
        order_index: 1,
    });
    // Inject label-on-symbol collision by overlapping valve[0].label_rect directly with valve[0].body_rect
    if let Some(v0) = plan.valves.first_mut() {
        v0.label_rect = v0.body_rect;
    }

    let report = validate_pre_render(&g, &plan, &audit);
    assert!(!report.passed, "Defective layout must fail QA Gate");

    for required in [
        QaGateViolationKind::DuplicateTagOrSheetRef,
        QaGateViolationKind::ClassPrefixInconsistency,
        QaGateViolationKind::BranchSegmentDrift,
        QaGateViolationKind::InvalidUtilityTarget,
        QaGateViolationKind::LabelSymbolCollision,
    ] {
        assert!(
            report.violations.iter().any(|v| v.kind == required),
            "QA Gate must report {:?}, got: {:#?}",
            required,
            report.violations
        );
    }
}
