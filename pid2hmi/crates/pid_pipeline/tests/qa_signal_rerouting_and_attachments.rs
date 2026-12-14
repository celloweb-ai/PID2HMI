//! Regression tests for:
//! 1. Stage 4 collision-free Manhattan signal rerouting across dense instrument grids (`inst:* <-> signal-seg:*`).
//! 2. Preserving normalized PDF/OCR coordinates when resolving hydraulic attachments while keeping TOP-P02.
//! 3. Multi-row line-anchored instrument stacking without spilling into disconnected top panels.

use pid_pipeline::{
    compute_layout, model_from_simple_instruments, render_experion_4k_svg, resolve_collisions,
    stage3_layout::RoutedSignal, validate_export_pre_write, AttachmentRef, QaGateViolationKind,
    SimpleInstrumentInput,
};

#[test]
fn dense_instrument_grid_signals_reroute_with_zero_geometric_collisions() {
    // Build a dense 16-instrument screen on suction + discharge (spilling into 2 rows)
    let mut inputs = vec![
        SimpleInstrumentInput {
            tag: "P-201A".into(),
            description: "MAIN PROCESS PUMP".into(),
            layer: "EQUIP".into(),
            x_norm: Some(0.45),
            y_norm: Some(0.55),
            ..Default::default()
        },
        SimpleInstrumentInput {
            tag: "FV-201".into(),
            function: "VALVE".into(),
            layer: "DISCH".into(),
            x_norm: Some(0.72),
            y_norm: Some(0.55),
            ..Default::default()
        },
        SimpleInstrumentInput {
            tag: "FE-201".into(),
            function: "FE".into(),
            layer: "DISCH".into(),
            x_norm: Some(0.65),
            y_norm: Some(0.55),
            ..Default::default()
        },
    ];
    for idx in 1..=6 {
        inputs.push(SimpleInstrumentInput {
            tag: format!("PIT-20{idx}"),
            function: format!("PI-20{idx}"),
            unit: "barg".into(),
            layer: "SUCT".into(),
            attached_to: Some(AttachmentRef::Unassigned),
            x_norm: Some(0.12 + (idx as f64) * 0.05),
            y_norm: Some(0.52),
            ..Default::default()
        });
    }
    for idx in 1..=8 {
        inputs.push(SimpleInstrumentInput {
            tag: format!("TIT-21{idx}"),
            function: format!("TI-21{idx}"),
            unit: "degC".into(),
            layer: "DISCH".into(),
            attached_to: Some(AttachmentRef::Unassigned),
            x_norm: Some(0.56 + (idx as f64) * 0.04),
            y_norm: Some(0.52),
            ..Default::default()
        });
    }
    inputs.push(SimpleInstrumentInput {
        tag: "FIC-201".into(),
        function: "FIC-201".into(),
        unit: "m3/h".into(),
        layer: "DISCH".into(),
        attached_to: Some(AttachmentRef::MainDischarge),
        x_norm: Some(0.68),
        y_norm: Some(0.48),
        ..Default::default()
    });

    let model = model_from_simple_instruments("DENSE GRID SIGNAL TEST", Some("DOC-201"), &inputs);
    let mut plan = compute_layout(&model);

    // Inject multiple intentionally colliding direct signals cutting straight through foreign instrument boxes
    if plan.instruments.len() >= 6 {
        let a = &plan.instruments[0];
        let b = &plan.instruments[plan.instruments.len() - 1];
        plan.signals.push(RoutedSignal {
            from_tag: a.node.tag.clone(),
            to_tag: b.node.tag.clone(),
            is_psd: false,
            safety_kind: Default::default(),
            points: vec![
                (a.rect.cx(), a.rect.max_y()),
                (a.rect.cx(), b.rect.cy()),
                (b.rect.min_x(), b.rect.cy()),
            ],
        });
        let c = &plan.instruments[1];
        let d = &plan.instruments[plan.instruments.len() - 2];
        plan.signals.push(RoutedSignal {
            from_tag: c.node.tag.clone(),
            to_tag: d.node.tag.clone(),
            is_psd: false,
            safety_kind: Default::default(),
            points: vec![
                (c.rect.cx(), c.rect.max_y()),
                (d.rect.cx(), c.rect.max_y()),
                (d.rect.cx(), d.rect.min_y()),
            ],
        });
    }

    let audit = resolve_collisions(&mut plan);
    let rendered = render_experion_4k_svg(&plan).expect("render dense grid svg");
    let qa = validate_export_pre_write(&model, &plan, &audit, &rendered);

    let inst_signal_collisions: Vec<_> = qa
        .blocking_violations
        .iter()
        .filter(|v| {
            v.kind == QaGateViolationKind::GeometricCollision
                && ((v.subject.contains("inst:") && v.subject.contains("signal-seg:"))
                    || v.message.contains("crosses the interior of value box"))
        })
        .collect();

    assert!(
        inst_signal_collisions.is_empty(),
        "Expected 0 inst <-> signal-seg GeometricCollision violations, got: {inst_signal_collisions:#?}"
    );
    assert!(
        !rendered.svg.contains("DESIGN BASIS") && !rendered.svg.contains("zone-design-specs"),
        "Design Basis summary panel must be omitted to dedicate full space to the synoptic"
    );
    let main_zone = plan
        .zones
        .iter()
        .find(|z| z.id == "zone-main-process")
        .expect("zone-main-process present");
    assert!(
        main_zone.rect.max_y() >= 2110.0,
        "zone-main-process should extend to bottom of canvas, got max_y={}",
        main_zone.rect.max_y()
    );
}

#[test]
fn pdf_coordinates_prevent_unnecessary_unassigned_while_preserving_top_p02() {
    let inputs = vec![
        // Has normalized PDF coordinates + default Unassigned from desktop import -> must attach to MainSuction
        SimpleInstrumentInput {
            tag: "PT-301".into(),
            function: "PI-301".into(),
            unit: "barg".into(),
            layer: "PDF_VECTOR".into(),
            attached_to: Some(AttachmentRef::Unassigned),
            x_norm: Some(0.25),
            y_norm: Some(0.55),
            ..Default::default()
        },
        // Has normalized PDF coordinates on discharge side -> must attach to MainDischarge
        SimpleInstrumentInput {
            tag: "TT-302".into(),
            function: "TI-302".into(),
            unit: "degC".into(),
            layer: "PDF_VECTOR".into(),
            attached_to: Some(AttachmentRef::Unassigned),
            x_norm: Some(0.75),
            y_norm: Some(0.55),
            ..Default::default()
        },
        // No explicit attachment, no layer/desc hint, no coordinates -> MUST remain Unassigned (TOP-P02)
        SimpleInstrumentInput {
            tag: "PT-303".into(),
            function: "PI-303".into(),
            unit: "barg".into(),
            layer: "PDF_VECTOR".into(),
            attached_to: Some(AttachmentRef::Unassigned),
            x_norm: None,
            y_norm: None,
            ..Default::default()
        },
    ];

    let model = model_from_simple_instruments("ATTACHMENT COORD TEST", None, &inputs);
    let pt301 = model
        .instruments
        .iter()
        .find(|i| i.tag == "PT-301")
        .expect("PT-301");
    let tt302 = model
        .instruments
        .iter()
        .find(|i| i.tag == "TT-302")
        .expect("TT-302");
    let pt303 = model
        .instruments
        .iter()
        .find(|i| i.tag == "PT-303")
        .expect("PT-303");

    assert_eq!(pt301.attached_to, AttachmentRef::MainSuction);
    assert_eq!(tt302.attached_to, AttachmentRef::MainDischarge);
    assert_eq!(pt303.attached_to, AttachmentRef::Unassigned);
}
