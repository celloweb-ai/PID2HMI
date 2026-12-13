//! Testes de regressão para os exportadores clean-room via `quick-xml 0.42.0` (`scada_export`):
//! - DEXPI 2.0.1 XML (MIT, sem Proteus XML, preservando semântica de segurança/alarmes sem invenção)
//! - FUXA Dynamic SVG Widget (`//!export-start`, `_pn_`/`_ps_`, `putValue`/`postValue`, sem cor ativa de alarme)
//! - AVEVA InTouch Industrial Graphics SVG agrupado (`IG_<TAG>` preservando 9 camadas Experion)
//! - Rapid SCADA 6.x Scheme XML (`.sch`) com paridade exata de boxes

use pid_pipeline::{
    export_dexpi_2_0_1_xml, export_fuxa_svg_widget, export_intouch_grouped_svg,
    export_rapid_scada_scheme_xml, render_model_preview_sync, sample_process_pump_model,
    validate_svg_xml, OverlayKind, SafetyClassification, SafetyConfirmation, SafetyFunction,
    SafetyProvenance, StructuredAlarmLimit, StructuredAlarmLimits, ValveKind,
};
use quick_xml::events::Event;
use quick_xml::Reader;

fn assert_well_formed_xml(xml: &str, label: &str) {
    let mut reader = Reader::from_str(xml);
    loop {
        match reader.read_event() {
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(e) => panic!("{label} produced invalid XML: {e}"),
        }
    }
}

#[test]
fn dexpi_2_0_1_xml_is_clean_room_well_formed_and_preserves_safety_without_invention() {
    let mut model = sample_process_pump_model();
    // Garante que um instrumento com apenas HH sem confirmação NÃO vire PSD confirmado no DEXPI.
    model.instruments[0].safety = Some(SafetyClassification {
        functions: vec![SafetyFunction::Alarm],
        provenance: SafetyProvenance::ManualReview,
        confirmation: SafetyConfirmation::Confirmed,
        suggested_function: None,
        note: Some("Alarme de processo somente".into()),
    });
    model.instruments[0].alarm_limits = Some(StructuredAlarmLimits {
        ll: None,
        l: Some(StructuredAlarmLimit::Value(10.0)),
        h: Some(StructuredAlarmLimit::Value(80.0)),
        hh: Some(StructuredAlarmLimit::Configured),
        unit: "barg".into(),
        origin: "manual_review".into(),
    });
    // Garante que uma PSV sem setpoint numérico NÃO invente setpoint no XML.
    if let Some(psv) = model
        .valves
        .iter_mut()
        .find(|v| matches!(v.kind, ValveKind::PressureSafetyAngle { .. }))
    {
        psv.kind = ValveKind::PressureSafetyAngle {
            setpoint: "barg".into(),
            setting: None,
            note: None,
        };
    }

    let xml = export_dexpi_2_0_1_xml(&model).expect("DEXPI 2.0.1 export");
    assert_well_formed_xml(&xml, "DEXPI 2.0.1 XML");
    assert!(xml.contains("schemaVersion=\"2.0.1\""));
    assert!(xml.contains("https://dexpi.org/specifications/2.0.1"));
    assert!(
        !xml.contains("Proteus"),
        "DEXPI 2.0.1 must not require legacy Proteus XML"
    );
    assert!(xml.contains("kind=\"numeric\" value=\"80\""));
    assert!(xml.contains("kind=\"configured_no_setpoint\""));
    assert!(
        !xml.contains("psvSetpoint=\"barg\""),
        "Bare unit must never be emitted as PSV numeric setpoint"
    );
    assert!(xml.contains("confirmedSafety=\"false\""));
}

#[test]
fn fuxa_intouch_and_rapid_scada_exporters_are_well_formed_and_preserve_overlay_parity() {
    let model = sample_process_pump_model();
    let (_plan, _audit, rendered) = render_model_preview_sync(&model).expect("render preview");
    let manifest = &rendered.overlay_manifest;
    assert!(!manifest.overlays.is_empty());

    // 1. FUXA Dynamic SVG Widget
    let fuxa = export_fuxa_svg_widget(&model, manifest).expect("FUXA widget export");
    assert_well_formed_xml(&fuxa, "FUXA SVG Widget");
    assert!(fuxa.contains("//!export-start"));
    assert!(fuxa.contains("//!export-end"));
    assert!(fuxa.contains("function putValue(id, value)"));
    assert!(fuxa.contains("function postValue(id, value)"));
    assert!(fuxa.contains("_pn_"));
    assert!(
        !fuxa.contains("#EE3124"),
        "No active alarm color in FUXA static widget"
    );
    assert!(
        !fuxa.contains("#FF0000"),
        "No active alarm color in FUXA static widget"
    );

    // 2. AVEVA InTouch Industrial Graphics Grouped SVG
    let intouch = export_intouch_grouped_svg(&model, manifest, &rendered.svg)
        .expect("InTouch grouped SVG export");
    validate_svg_xml(&intouch).expect("InTouch SVG must remain valid Experion 9-layer SVG");
    assert!(intouch.contains("id=\"intouch-industrial-graphics-bindings\""));
    assert!(intouch.contains("data-target=\"AVEVA-InTouch-Industrial-Graphics\""));
    for ov in &manifest.overlays {
        assert!(
            intouch.contains(&format!("data-tag=\"{}\"", ov.tag)),
            "InTouch SVG missing binding group for {}",
            ov.tag
        );
    }

    // 3. Rapid SCADA 6.x Scheme XML (.sch)
    let sch = export_rapid_scada_scheme_xml(&model, manifest, "P-101A_Experion_4K.svg")
        .expect("Rapid SCADA scheme export");
    assert_well_formed_xml(&sch, "Rapid SCADA Scheme XML");
    assert!(sch.contains("BackgroundImage=\"P-101A_Experion_4K.svg\""));
    let pv_count = manifest
        .overlays
        .iter()
        .filter(|o| o.kind == OverlayKind::InstrumentValue)
        .count();
    let vlv_count = manifest
        .overlays
        .iter()
        .filter(|o| {
            matches!(
                o.kind,
                OverlayKind::ValveStatusChip
                    | OverlayKind::ValvePositionChip
                    | OverlayKind::PackageStatusChip
            )
        })
        .count();
    assert_eq!(sch.matches("<DynamicText ").count(), pv_count);
    assert_eq!(sch.matches("<DynamicPicture ").count(), vlv_count);
}
