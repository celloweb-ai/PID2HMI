//! Traceable regression suite for the unified blocking export gate and atomic writes.
//!
//! Covers:
//! - EXP-P01: `validate_export_pre_write` blocks residual collisions, SVG <-> manifest box drift,
//!   phantom/missing value boxes, non-uniform 0.8 scale, out-of-canvas boxes, baked values,
//!   live alarm colours and unconfirmed safety badges — for legacy AND topology models — and
//!   the pipeline refuses to export (no artifact) when blocked.
//! - EXP-P01: `write_file_atomic` never leaves a partially written / corrupted target.
//! - ALM-P01: numeric LL/L/H/HH limits must be strictly ordered; `Configured` levels without a
//!   value are not compared and never get an invented setpoint.

use pid_pipeline::{
    model_from_simple_instruments, render_model_preview_sync, run_pipeline_from_model,
    sample_process_pump_model, validate_export_pre_write, write_file_atomic,
    ExportValidationReport, HmiModel, OverlapWarning, PipelineError, QaGateViolationKind,
    SimpleInstrumentInput, StructuredAlarmLimit, StructuredAlarmLimits,
};

fn report_for(model: &HmiModel) -> ExportValidationReport {
    let (plan, audit, rendered) = render_model_preview_sync(model).expect("render");
    validate_export_pre_write(model, &plan, &audit, &rendered)
}

fn has(r: &ExportValidationReport, kind: QaGateViolationKind) -> bool {
    r.blocking_violations.iter().any(|v| v.kind == kind)
}

fn inverted_limits() -> StructuredAlarmLimits {
    StructuredAlarmLimits {
        ll: Some(StructuredAlarmLimit::Value(10.0)),
        l: Some(StructuredAlarmLimit::Value(5.0)),
        h: Some(StructuredAlarmLimit::Value(20.0)),
        hh: Some(StructuredAlarmLimit::Value(30.0)),
        unit: "barg".into(),
        origin: "test".into(),
    }
}

#[test]
fn exp_p01_reference_and_legacy_models_pass_the_blocking_export_gate() {
    let demo = sample_process_pump_model();
    let r = report_for(&demo);
    assert!(r.passed, "demo: {:#?}", r.blocking_violations);

    let legacy = model_from_simple_instruments(
        "LEGACY",
        None,
        &[
            SimpleInstrumentInput {
                tag: "PI-201".into(),
                unit: "barg".into(),
                ..Default::default()
            },
            SimpleInstrumentInput {
                tag: "TI-202".into(),
                unit: "°C".into(),
                ..Default::default()
            },
        ],
    );
    let r = report_for(&legacy);
    assert!(r.passed, "legacy: {:#?}", r.blocking_violations);
    // Unknown facts are surfaced as warnings, never hidden.
    assert!(
        r.warnings.iter().any(|w| w.contains("Topology confidence")),
        "{:?}",
        r.warnings
    );
}

#[test]
fn exp_p01_svg_manifest_box_parity_scale_and_canvas_are_blocking() {
    let model = sample_process_pump_model();
    let (plan, audit, rendered) = render_model_preview_sync(&model).expect("render");
    assert!(!rendered.overlay_manifest.overlays.is_empty());

    // Drifted 4K box (SVG no longer matches manifest).
    let mut r2 = rendered.clone();
    r2.overlay_manifest.overlays[0].x += 5.0;
    r2.overlay_manifest.overlays[0].pi_vision_x += 4.0;
    let rep = validate_export_pre_write(&model, &plan, &audit, &r2);
    assert!(has(&rep, QaGateViolationKind::ExportIntegrity));

    // Non-uniform PI Vision scale.
    let mut r2 = rendered.clone();
    r2.overlay_manifest.overlays[0].pi_vision_width += 1.0;
    let rep = validate_export_pre_write(&model, &plan, &audit, &r2);
    assert!(has(&rep, QaGateViolationKind::ExportIntegrity));

    // Missing manifest entry (SVG box without overlay) and phantom manifest entry.
    let mut r2 = rendered.clone();
    r2.overlay_manifest.overlays.remove(0);
    let rep = validate_export_pre_write(&model, &plan, &audit, &r2);
    assert!(has(&rep, QaGateViolationKind::ExportIntegrity));
    let mut r2 = rendered.clone();
    let mut phantom = r2.overlay_manifest.overlays[0].clone();
    phantom.tag = "PHANTOM-999".into();
    r2.overlay_manifest.overlays.push(phantom);
    let rep = validate_export_pre_write(&model, &plan, &audit, &r2);
    assert!(has(&rep, QaGateViolationKind::ExportIntegrity));

    // Box outside the 3840x2160 canvas.
    let mut r2 = rendered.clone();
    let ob = &mut r2.overlay_manifest.overlays[0];
    ob.x = 3830.0;
    ob.pi_vision_x = 3830.0 * 0.8;
    let rep = validate_export_pre_write(&model, &plan, &audit, &r2);
    assert!(has(&rep, QaGateViolationKind::ExportIntegrity));
}

#[test]
fn exp_p01_baked_values_alarm_colours_badges_and_collisions_are_blocking() {
    let model = sample_process_pump_model();
    let (plan, audit, rendered) = render_model_preview_sync(&model).expect("render");
    let ob = rendered.overlay_manifest.overlays[0].clone();

    // Baked live value inside an empty #F2F4F6 box.
    let mut r2 = rendered.clone();
    let baked = format!(
        r#"<text x="{:.1}" y="{:.1}" text-anchor="middle" font-size="14">42.0</text></svg>"#,
        ob.x + ob.width * 0.5,
        ob.y + ob.height * 0.7
    );
    r2.svg = r2.svg.replacen("</svg>", &baked, 1);
    let rep = validate_export_pre_write(&model, &plan, &audit, &r2);
    assert!(has(&rep, QaGateViolationKind::ExportIntegrity), "{rep:#?}");

    // Live alarm colour.
    let mut r2 = rendered.clone();
    r2.svg = r2.svg.replacen(
        "</svg>",
        r##"<rect x="1" y="1" width="2" height="2" fill="#ee3124"/></svg>"##,
        1,
    );
    let rep = validate_export_pre_write(&model, &plan, &audit, &r2);
    assert!(has(&rep, QaGateViolationKind::BakedAlarmColor));

    // Unconfirmed safety badge injected.
    let mut r2 = rendered.clone();
    r2.svg = r2.svg.replacen(
        "</svg>",
        r##"<rect x="10" y="10" width="44" height="20" rx="2" fill="#463C3C"/></svg>"##,
        1,
    );
    let rep = validate_export_pre_write(&model, &plan, &audit, &r2);
    assert!(has(&rep, QaGateViolationKind::UnconfirmedSafetyBadge));

    // Residual collision on a legacy (non-graph) model.
    let mut a2 = audit.clone();
    a2.residual_overlaps.push(OverlapWarning {
        a_id: "A".into(),
        b_id: "B".into(),
        area_px2: 12.0,
    });
    let rep = validate_export_pre_write(&model, &plan, &a2, &rendered);
    assert!(has(&rep, QaGateViolationKind::GeometricCollision));

    // Pipe crossing the interior of a value box.
    let mut p2 = plan.clone();
    if let Some(pipe) = p2.pipes.first_mut() {
        pipe.points = vec![
            (ob.x - 20.0, ob.y + ob.height * 0.5),
            (ob.x + ob.width + 20.0, ob.y + ob.height * 0.5),
        ];
        let rep = validate_export_pre_write(&model, &p2, &audit, &rendered);
        assert!(has(&rep, QaGateViolationKind::GeometricCollision));
    }
}

#[test]
fn alm_p01_alarm_limit_ordering_is_validated_without_inventing_setpoints() {
    assert!(inverted_limits().ordering_violation().is_some());
    let ok = StructuredAlarmLimits {
        ll: Some(StructuredAlarmLimit::Value(1.0)),
        l: Some(StructuredAlarmLimit::Configured),
        h: Some(StructuredAlarmLimit::Value(8.0)),
        hh: Some(StructuredAlarmLimit::Configured),
        ..Default::default()
    };
    assert_eq!(ok.ordering_violation(), None);
    let equal = StructuredAlarmLimits {
        h: Some(StructuredAlarmLimit::Value(8.0)),
        hh: Some(StructuredAlarmLimit::Value(8.0)),
        ..Default::default()
    };
    assert!(equal.ordering_violation().is_some());
    let nan = StructuredAlarmLimits {
        h: Some(StructuredAlarmLimit::Value(f64::NAN)),
        ..Default::default()
    };
    assert!(nan.ordering_violation().is_some());

    // Inverted limits on a rendered instrument block the export.
    let mut model = sample_process_pump_model();
    model.instruments[0].alarm_limits = Some(inverted_limits());
    let r = report_for(&model);
    assert!(has(&r, QaGateViolationKind::AlarmLimitOrder), "{r:#?}");
}

#[tokio::test]
async fn exp_p01_pipeline_refuses_to_export_when_gate_blocks() {
    let mut model = sample_process_pump_model();
    model.instruments[0].alarm_limits = Some(inverted_limits());
    let res = run_pipeline_from_model(model, "BLOCKED".into(), |_| {}).await;
    match res {
        Err(PipelineError::QaGateBlocked(msg)) => assert!(msg.contains("AlarmLimitOrder")),
        Err(e) => panic!("unexpected error: {e}"),
        Ok(_) => panic!("blocked model must not produce an export bundle"),
    }

    let ok = run_pipeline_from_model(sample_process_pump_model(), "OK".into(), |_| {})
        .await
        .expect("reference model exports");
    assert!(ok.qa_report.passed);
    assert!(!ok.bundle.zip_bytes.is_empty());
}

#[test]
fn exp_p01_atomic_write_never_leaves_partial_or_corrupted_target() {
    let dir = std::env::temp_dir().join(format!("pid2hmi_atomic_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let target = dir.join("bundle.zip");

    write_file_atomic(&target, b"ORIGINAL").unwrap();
    write_file_atomic(&target, b"REPLACED-CONTENT").unwrap();
    assert_eq!(std::fs::read(&target).unwrap(), b"REPLACED-CONTENT");

    // Failure (target is a directory): error, directory untouched, no temp residue.
    let as_dir = dir.join("occupied");
    std::fs::create_dir_all(as_dir.join("keep")).unwrap();
    assert!(write_file_atomic(&as_dir, b"X").is_err());
    assert!(as_dir.join("keep").is_dir());

    // Failure (missing parent): error and nothing created.
    let missing = dir.join("no_such_dir").join("file.svg");
    assert!(write_file_atomic(&missing, b"X").is_err());
    assert!(!missing.exists());

    let leftovers: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
        .collect();
    assert!(leftovers.is_empty(), "temp residue: {leftovers:?}");
    assert_eq!(std::fs::read(&target).unwrap(), b"REPLACED-CONTENT");
    let _ = std::fs::remove_dir_all(&dir);
}
