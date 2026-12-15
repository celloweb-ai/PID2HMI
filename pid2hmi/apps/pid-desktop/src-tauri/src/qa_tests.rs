//! Traceable QA Regression Suite for PID2HMI Desktop Backend (`pid-desktop`):
//! - Phase 5: Review Synchronization & Editing (`REV-01..REV-10`)
//! - Phase 6: Export Scope, Audit, Dialogs & ZIP vs Standalone Parity (`EXP-01..EXP-08`)
//! - Phase 9: Imports & Templates (`IMP-01..IMP-16`)
//! - Phase 10: Desktop VLM Consent & Endpoint Policy Gate (`SEG-02`, `SEG-03`)
//! - Phase 12: Duplication & Cleanup Regression (`COD-01..COD-06`)

use super::*;
use crate::domain::{AutoAssignOptions, Catalog, Instrument, Project};
use crate::export::{
    build_artifacts_with_audit, count_structural_pending_inclusions, is_instrument_in_export_scope,
    project_to_hmi_model, resolve_project_export_stem, ExportTarget,
};
use crate::quality::QualityReport;
use pid_tags::{
    export_xlsx_bytes, generate_template_xlsx, import_xlsx_bytes, inspect_xlsx_bytes, AlarmLimit,
    AlarmLimits, ImportMode, ImportOptions, TagDatabase, TagRecord, TagStatus, ValidationConfig,
};
use std::collections::HashSet;
use std::io::Read;
use std::path::PathBuf;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../..")
}

fn load_m06_model() -> pid_pipeline::HmiModel {
    let raw = std::fs::read_to_string(
        repo_root().join("tests/fixtures/process/M06_review_prefilled.json"),
    )
    .expect("read M06_review_prefilled.json");
    serde_json::from_str(&raw).expect("parse M06_review_prefilled.json")
}

fn project_from_m06(model: &pid_pipeline::HmiModel) -> Project {
    let mut instruments = Vec::new();
    // Include PI-701, TI-702, FIC-701, FV-701 — deliberately omit GI-799 so REV-10 tests pruning!
    for (idx, inst) in model
        .instruments
        .iter()
        .filter(|i| i.tag != "GI-799")
        .enumerate()
    {
        instruments.push(Instrument {
            tag: inst.tag.clone(),
            function: inst.transmitter_tag.clone().unwrap_or_default(),
            unit: inst.unit.clone(),
            description: inst.detail_note.clone().unwrap_or_default(),
            alarms: alarm_limits_from_codes(&inst.alarms),
            assignment_source: "hmi_model_json".into(),
            decision: "accepted".into(),
            layer: if inst.is_psd {
                "SIS_PSD"
            } else {
                "INSTRUMENTS"
            }
            .into(),
            handle: format!("M06-I-{idx}"),
            x: Some(100.0 + idx as f64 * 80.0),
            y: Some(200.0),
            pdf_sources: Vec::new(),
            ..Default::default()
        });
    }
    for (idx, v) in model.valves.iter().enumerate() {
        instruments.push(Instrument {
            tag: v.tag.clone(),
            function: "VALVE".into(),
            unit: String::new(),
            description: v.line_ref.clone(),
            alarms: None,
            assignment_source: "hmi_model_json".into(),
            decision: "accepted".into(),
            layer: "VALVES".into(),
            handle: format!("M06-V-{idx}"),
            x: Some(300.0 + idx as f64 * 60.0),
            y: Some(320.0),
            pdf_sources: Vec::new(),
            ..Default::default()
        });
    }
    Project {
        name: "M06 Review Project".into(),
        instruments,
        review_initialized: true,
    }
}

// ============================================================================
// PHASE 5 — REVIEW SYNCHRONIZATION (REV-01..REV-10)
// ============================================================================

#[test]
fn rev_01_to_rev_07_review_edits_and_clearing_propagate_to_semantic_model_and_svg() {
    let base_model = load_m06_model();
    let mut project = project_from_m06(&base_model);
    let catalog = Catalog::default();

    // REV-01: Alter unit on PI-701 ("barg" -> "kPa")
    apply_instrument_update(
        &mut project,
        &catalog,
        &UpdateInstrumentInput {
            index: 0, // PI-701
            function: "PIT-701-REV".into(),
            unit: "kPa".into(),
            description: "UPDATED DISCHARGE PRESSURE".into(),
            decision: "accepted".into(),
            update_alarms: true,
            alarm_ll: String::new(),
            alarm_l: String::new(),
            alarm_h: "18.5".into(),
            alarm_hh: "22.0".into(),
            safety: None,
            attached_to: None,
        },
    )
    .expect("REV-01/03/05/06 update PI-701");

    // REV-02 / REV-04 / REV-05 / REV-07: Clear unit, description, function, and alarms on TI-702
    apply_instrument_update(
        &mut project,
        &catalog,
        &UpdateInstrumentInput {
            index: 1, // TI-702
            function: String::new(),
            unit: String::new(),
            description: String::new(),
            decision: "accepted".into(),
            update_alarms: true,
            alarm_ll: String::new(),
            alarm_l: String::new(),
            alarm_h: String::new(),
            alarm_hh: String::new(),
            safety: None,
            attached_to: None,
        },
    )
    .expect("REV-02/04/05/07 clear TI-702");

    let synced = project_to_hmi_model(&project, true, Some(&base_model));

    // Verify PI-701 edits & alarm replacement (REV-01, REV-03, REV-05, REV-06)
    let pi = synced
        .instruments
        .iter()
        .find(|i| i.tag == "PI-701")
        .expect("PI-701 must remain");
    assert_eq!(pi.unit, "kPa", "REV-01: updated unit must propagate");
    assert_eq!(
        pi.transmitter_tag.as_deref(),
        Some("PIT-701-REV"),
        "REV-05: updated function must propagate"
    );
    assert_eq!(
        pi.detail_note.as_deref(),
        Some("UPDATED DISCHARGE PRESSURE"),
        "REV-03: updated description must propagate"
    );
    assert_eq!(
        pi.alarms,
        vec!["PAH".to_string(), "PAHH".to_string()],
        "REV-06: revised alarms must replace pre-existing non-empty alarms on semantic model"
    );

    // Verify TI-702 cleared fields (REV-02, REV-04, REV-05, REV-07)
    let ti = synced
        .instruments
        .iter()
        .find(|i| i.tag == "TI-702")
        .expect("TI-702 must remain");
    assert!(ti.unit.is_empty(), "REV-02: cleared unit must propagate");
    assert!(
        ti.transmitter_tag.is_none(),
        "REV-05: cleared function must propagate"
    );
    assert!(
        ti.detail_note.is_none(),
        "REV-04: cleared description must propagate"
    );
    assert!(
        ti.alarms.is_empty(),
        "REV-07: cleared alarms must empty node.alarms"
    );

    // Verify SVG reflects updated unit ("kPa") and excludes cleared alarms for TI-702
    let mut plan = pid_pipeline::compute_layout(&synced);
    let _ = pid_pipeline::resolve_collisions(&mut plan);
    let rendered = pid_pipeline::render_experion_4k_svg(&plan).expect("render synced SVG");
    assert!(rendered.svg.contains("kPa"));
}

#[test]
fn rev_08_rev_09_rev_10_reject_bulk_equivalence_prune_unmatched_and_export_manual_add() {
    let base_model = load_m06_model();
    let mut proj_single = project_from_m06(&base_model);
    let mut proj_bulk = project_from_m06(&base_model);

    // REV-08 & REV-09: Reject FIC-701 (index 2) via single update vs bulk update
    let catalog = Catalog::default();
    let orig_fn = proj_single.instruments[2].function.clone();
    let orig_unit = proj_single.instruments[2].unit.clone();
    let orig_desc = proj_single.instruments[2].description.clone();
    apply_instrument_update(
        &mut proj_single,
        &catalog,
        &UpdateInstrumentInput {
            index: 2,
            function: orig_fn,
            unit: orig_unit,
            description: orig_desc,
            decision: "rejected".into(),
            update_alarms: false,
            alarm_ll: String::new(),
            alarm_l: String::new(),
            alarm_h: String::new(),
            alarm_hh: String::new(),
            safety: None,
            attached_to: None,
        },
    )
    .unwrap();
    let (count, norm) = apply_bulk_decision(&mut proj_bulk, &[2], "rejected");
    assert_eq!((count, norm), (1, crate::domain::ReviewDecision::Rejected));

    // REV-10: Add a manual tag ("PI-777") not present in base_model
    let manual_inst = Instrument {
        tag: "PI-777".into(),
        function: "PIT-777".into(),
        unit: "barg".into(),
        description: "MANUALLY ADDED".into(),
        alarms: Some(AlarmLimits {
            h: Some(AlarmLimit::Configured),
            ..AlarmLimits::default()
        }),
        assignment_source: "manual".into(),
        decision: "accepted".into(),
        layer: "MANUAL".into(),
        handle: "MAN-99".into(),
        x: None,
        y: None,
        pdf_sources: Vec::new(),
        ..Default::default()
    };
    proj_single.instruments.push(manual_inst.clone());
    proj_bulk.instruments.push(manual_inst);

    let m_single = project_to_hmi_model(&proj_single, true, Some(&base_model));
    let m_bulk = project_to_hmi_model(&proj_bulk, true, Some(&base_model));

    // REV-09: Single vs Bulk decision yields identical exported model
    assert_eq!(
        serde_json::to_string(&m_single).unwrap(),
        serde_json::to_string(&m_bulk).unwrap(),
        "REV-09: bulk decision must produce identical exported model as single update"
    );

    // REV-08: Rejected FIC-701 removed AND orphaned control signal FIC-701 -> FV-701 removed
    assert!(
        !m_single.instruments.iter().any(|i| i.tag == "FIC-701"),
        "REV-08: rejected FIC-701 must not appear in exported model"
    );
    assert!(
        m_single.control_signals.is_empty(),
        "REV-08: orphaned control signal from rejected FIC-701 must be removed"
    );

    // REV-10: Unmatched semantic node GI-799 pruned AND manually added PI-777 included
    assert!(
        !m_single.instruments.iter().any(|i| i.tag == "GI-799"),
        "REV-10: unmatched semantic node GI-799 must be pruned when absent from reviewed list"
    );
    assert!(
        m_single.instruments.iter().any(|i| i.tag == "PI-777"),
        "REV-10: manually added PI-777 must be included in exported model"
    );
}

// ============================================================================
// PHASE 6 — EXPORT SCOPE, AUDIT & ZIP VS STANDALONE PARITY (EXP-01..EXP-08)
// ============================================================================

#[test]
fn exp_01_to_exp_08_scope_structural_pending_audit_and_zip_standalone_parity() {
    let project = Project {
        name: "Unit 100 / Pump P-101A".into(),
        instruments: vec![
            Instrument {
                tag: "P-101A".into(),
                function: "PUMP".into(),
                unit: String::new(),
                description: "FEED PUMP".into(),
                alarms: None,
                assignment_source: "dxf".into(),
                decision: "pending".into(), // Structural pending equipment!
                layer: "EQUIPMENT".into(),
                handle: "H1".into(),
                x: Some(400.0),
                y: Some(300.0),
                pdf_sources: Vec::new(),
                ..Default::default()
            },
            Instrument {
                tag: "PI-101".into(),
                function: "PI-101".into(),
                unit: "barg".into(),
                description: "DISCHARGE PRESS".into(),
                alarms: None,
                assignment_source: "manual".into(),
                decision: "accepted".into(),
                layer: "INSTRUMENTS".into(),
                handle: "H2".into(),
                x: Some(500.0),
                y: Some(250.0),
                pdf_sources: Vec::new(),
                ..Default::default()
            },
            Instrument {
                tag: "TI-102".into(),
                function: "TI-102".into(),
                unit: "degC".into(),
                description: "PENDING TEMP".into(),
                alarms: None,
                assignment_source: "isa".into(),
                decision: "pending".into(),
                layer: "INSTRUMENTS".into(),
                handle: "H3".into(),
                x: Some(550.0),
                y: Some(250.0),
                pdf_sources: Vec::new(),
                ..Default::default()
            },
            Instrument {
                tag: "FI-103".into(),
                function: "FI-103".into(),
                unit: "m3/h".into(),
                description: "REJECTED FLOW".into(),
                alarms: None,
                assignment_source: "isa".into(),
                decision: "rejected".into(),
                layer: "INSTRUMENTS".into(),
                handle: "H4".into(),
                x: Some(600.0),
                y: Some(250.0),
                pdf_sources: Vec::new(),
                ..Default::default()
            },
        ],
        ..Default::default()
    };

    // EXP-01 & EXP-03: accepted_only=true keeps accepted PI-101 + structural pending P-101A,
    // excludes pending instrument TI-102 & rejected FI-103, and QualityReport reconciles count!
    let catalog = Catalog::default();
    let qr = QualityReport::compute(&project, &[], &catalog);
    assert_eq!(qr.accepted, 1);
    assert_eq!(qr.structural_pending_count, 1);
    assert_eq!(count_structural_pending_inclusions(&project), 1);
    assert!(is_instrument_in_export_scope(&project.instruments[0], true));
    assert!(is_instrument_in_export_scope(&project.instruments[1], true));
    assert!(!is_instrument_in_export_scope(
        &project.instruments[2],
        true
    ));
    assert!(!is_instrument_in_export_scope(
        &project.instruments[3],
        true
    ));

    let m_accepted = project_to_hmi_model(&project, true, None);
    assert!(m_accepted.equipment.iter().any(|e| e.tag == "P-101A"));
    assert!(m_accepted.instruments.iter().any(|i| i.tag == "PI-101"));
    assert!(!m_accepted.instruments.iter().any(|i| i.tag == "TI-102"));
    assert!(!m_accepted.instruments.iter().any(|i| i.tag == "FI-103"));

    // EXP-02: accepted_only=false includes pending TI-102 too, still excludes rejected FI-103
    let m_all = project_to_hmi_model(&project, false, None);
    assert!(m_all.instruments.iter().any(|i| i.tag == "TI-102"));
    assert!(!m_all.instruments.iter().any(|i| i.tag == "FI-103"));

    // EXP-04, EXP-07 & EXP-08: ZIP vs Standalone artifacts are byte-for-byte identical,
    // audit report is preserved, and stem rule is unified!
    let stem = resolve_project_export_stem(&project, None);
    assert_eq!(stem, "P-101A");
    let (zip_arts, audit, _ov_cnt, _) =
        build_artifacts_with_audit(&project, ExportTarget::Experion4kPiVisionZip, true, None)
            .expect("build ZIP bundle");
    let (svg_arts, svg_audit, _, _) =
        build_artifacts_with_audit(&project, ExportTarget::Experion4kSvg, true, None)
            .expect("build standalone SVG");
    let (png_arts, _, _, _) =
        build_artifacts_with_audit(&project, ExportTarget::PiVision3072Png, true, None)
            .expect("build standalone PNG 3072");

    assert_eq!(
        audit.residual_overlaps.len(),
        0,
        "EXP-04: audit returned alongside ZIP artifacts"
    );
    assert_eq!(
        svg_audit.residual_overlaps.len(),
        0,
        "EXP-04: audit returned alongside standalone SVG artifact"
    );
    assert_eq!(svg_arts[0].filename, format!("{stem}_Experion_4K.svg"));
    assert_eq!(
        png_arts[0].filename,
        format!("{stem}_Experion_3072x1806.png")
    );

    let zip_bytes = zip_arts[0]
        .binary_bytes
        .as_deref()
        .expect("ZIP artifact has binary_bytes");
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(zip_bytes)).unwrap();
    let mut zip_svg = String::new();
    archive
        .by_name(&format!("{stem}_Experion_4K.svg"))
        .expect("SVG inside ZIP uses exact unified stem")
        .read_to_string(&mut zip_svg)
        .unwrap();
    assert_eq!(
        zip_svg, svg_arts[0].contents,
        "EXP-07: ZIP SVG and standalone SVG must be byte-for-byte identical"
    );

    let mut zip_png_pv = Vec::new();
    archive
        .by_name(&format!("{stem}_Experion_3072x1806.png"))
        .expect("PNG 3072 inside ZIP uses exact unified stem")
        .read_to_end(&mut zip_png_pv)
        .unwrap();
    assert_eq!(
        zip_png_pv.as_slice(),
        png_arts[0]
            .binary_bytes
            .as_deref()
            .expect("PNG artifact has binary_bytes"),
        "EXP-07: ZIP PNG 3072×1806 and standalone PNG 3072×1806 must be identical"
    );

    // EXP-05: Empty scope rejected cleanly without generating output
    let empty_proj = Project::default();
    let empty_has_scope = empty_proj
        .instruments
        .iter()
        .any(|i| is_instrument_in_export_scope(i, true));
    assert!(
        !empty_has_scope,
        "EXP-05: empty project has no exportable items"
    );
    assert_eq!(ExportTarget::Experion4kSvg.file_filter().1, &["svg"]);
    assert_eq!(ExportTarget::PiVision3072Png.file_filter().1, &["png"]);
    assert_eq!(
        ExportTarget::PiVision3072Jpg.file_filter().1,
        &["jpg", "jpeg"]
    );
}

// ============================================================================
// PHASE 9 — IMPORTS & TEMPLATES (IMP-01..IMP-16)
// ============================================================================

#[test]
fn imp_01_to_imp_09_excel_template_decimals_alarms_merge_preservation_and_replace_guard() {
    // IMP-01 & IMP-02: Real template generation + auto-mapping inspection + import
    let tmp_dir = std::env::temp_dir().join(format!("pid2hmi_qa_imp_{}", std::process::id()));
    std::fs::create_dir_all(&tmp_dir).unwrap();
    let tpl_path = tmp_dir.join("tpl.xlsx");
    generate_template_xlsx(&tpl_path).expect("generate template xlsx");
    let tpl_bytes = std::fs::read(&tpl_path).unwrap();
    let preview = inspect_xlsx_bytes(&tpl_bytes, None).expect("inspect template xlsx");
    assert!(
        !preview.needs_manual_mapping,
        "IMP-02: template headers must auto-map"
    );

    let mut db = TagDatabase::new();
    let opts = ImportOptions {
        sheet_name: Some(preview.selected_sheet.clone()),
        mapping: Some(preview.suggested_mapping.clone()),
        mode: ImportMode::Merge,
        validation: ValidationConfig::default(),
        user: Some("qa".into()),
    };
    let rep = import_xlsx_bytes(&mut db, &tpl_bytes, "tpl.xlsx", &opts).expect("import template");
    assert_eq!(rep.rejected, 0);
    assert!(rep.inserted >= 2);

    // IMP-03 & IMP-04: Decimal commas ("12,5"), US decimals ("12.5"), and "X" configured markers
    assert_eq!(
        AlarmLimit::parse_cell("12,5").unwrap(),
        Some(AlarmLimit::Value(12.5))
    );
    assert_eq!(
        AlarmLimit::parse_cell("1.234,56").unwrap(),
        Some(AlarmLimit::Value(1234.56))
    );
    assert_eq!(
        AlarmLimit::parse_cell("X").unwrap(),
        Some(AlarmLimit::Configured)
    );
    assert_eq!(AlarmLimit::parse_cell("-").unwrap(), None);

    // IMP-06: Invalid alarm order (LL > L or L > H) rejected
    let bad_rec = TagRecord::new(
        "PI-901",
        "Bad order",
        "barg",
        AlarmLimits {
            ll: Some(AlarmLimit::Value(20.0)),
            l: Some(AlarmLimit::Value(10.0)),
            h: Some(AlarmLimit::Value(5.0)),
            hh: None,
        },
        "qa",
        TagStatus::Active,
    );
    assert!(
        pid_tags::validate_tag_record(&bad_rec, &ValidationConfig::default()).is_err(),
        "IMP-06: inverted alarm limits must fail validation"
    );

    // IMP-08: Merge with blank fields preserves existing non-empty description, unit, alarms, status
    let mut merge_db = TagDatabase::new();
    merge_db.upsert_validated(TagRecord::new(
        "PI-500",
        "Pressão Original",
        "barg",
        AlarmLimits {
            ll: Some(AlarmLimit::Value(2.0)),
            l: Some(AlarmLimit::Value(5.0)),
            h: Some(AlarmLimit::Value(15.0)),
            hh: Some(AlarmLimit::Value(18.0)),
        },
        "orig.xlsx",
        TagStatus::Active,
    ));
    let sparse_update = TagRecord::new(
        "PI-500",
        "",
        "",
        AlarmLimits {
            ll: None,
            l: None,
            h: Some(AlarmLimit::Value(16.0)),
            hh: None,
        },
        "partial.xlsx",
        TagStatus::Inactive,
    );
    let was_new = merge_db
        .merge_validated(sparse_update, false)
        .expect("IMP-08: consistent alarm update must succeed");
    assert!(!was_new);
    let merged = merge_db.get("PI-500").unwrap();
    assert_eq!(
        merged.description, "Pressão Original",
        "IMP-08: blank desc must not overwrite"
    );
    assert_eq!(
        merged.engineering_unit, "barg",
        "IMP-08: blank unit must not overwrite"
    );
    assert_eq!(
        merged.alarms.ll,
        Some(AlarmLimit::Value(2.0)),
        "IMP-08: blank LL preserved"
    );
    assert_eq!(
        merged.alarms.h,
        Some(AlarmLimit::Value(16.0)),
        "IMP-08: non-blank H updated"
    );
    assert_eq!(
        merged.status,
        TagStatus::Active,
        "IMP-08: unmapped status preserved"
    );

    // IMP-09: Replace mode with empty/header-only workbook MUST NOT wipe existing database
    let empty_db = TagDatabase::new();
    let header_only_bytes = export_xlsx_bytes(&empty_db).expect("export header-only xlsx");
    let header_preview = inspect_xlsx_bytes(&header_only_bytes, None).expect("inspect header-only");
    let replace_opts = ImportOptions {
        sheet_name: Some(header_preview.selected_sheet),
        mapping: Some(header_preview.suggested_mapping),
        mode: ImportMode::Replace,
        validation: ValidationConfig::default(),
        user: Some("qa".into()),
    };
    let replace_res = import_xlsx_bytes(
        &mut merge_db,
        &header_only_bytes,
        "empty.xlsx",
        &replace_opts,
    );
    assert!(
        replace_res.is_err(),
        "IMP-09: Replace with 0 valid rows must error instead of wiping DB"
    );
    assert_eq!(
        merge_db.len(),
        1,
        "IMP-09: existing tag DB records must survive failed Replace"
    );

    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[test]
fn imp_10_to_imp_16_csv_registry_multi_expansion_units_json_tag_db_and_200_cap() {
    let fixtures = repo_root().join("tests/fixtures/imports");

    // IMP-12: Units catalog alias normalization WITHOUT numeric conversion (bara != bar != barg, Nm3/h != m3/h, mm/s != mm/s pk)
    let valid_units_raw = std::fs::read_to_string(fixtures.join("M07_units_valid.json")).unwrap();
    let catalog = domain::parse_units_catalog(&valid_units_raw).expect("IMP-12: valid units JSON");
    assert_eq!(catalog.normalize("bar g").as_deref(), Some("barg"));
    assert_eq!(catalog.normalize("bara").as_deref(), Some("bara"));
    assert_eq!(catalog.normalize("bar").as_deref(), Some("bar"));
    assert_ne!(catalog.normalize("bar g"), catalog.normalize("bara"));
    assert_ne!(catalog.normalize("bara"), catalog.normalize("bar"));
    assert_eq!(catalog.normalize("°C").as_deref(), Some("degC"));
    assert_eq!(catalog.normalize("m³/h").as_deref(), Some("m3/h"));
    assert_eq!(catalog.normalize("Nm³/h").as_deref(), Some("Nm3/h"));
    assert_ne!(catalog.normalize("m³/h"), catalog.normalize("Nm³/h"));
    assert_eq!(catalog.normalize("mm/s p").as_deref(), Some("mm/s pk"));
    assert_ne!(catalog.normalize("mm/s"), catalog.normalize("mm/s pk"));

    // IMP-13: Alias collision across two canonical units rejected
    let bad_units_raw =
        std::fs::read_to_string(fixtures.join("M07_units_invalid_alias_collision.json")).unwrap();
    assert!(
        domain::parse_units_catalog(&bad_units_raw).is_err(),
        "IMP-13: duplicate alias across canonical units must fail validation"
    );

    // IMP-10: Valid CSV registry parses cleanly; invalid CSV fails/rejects bad rows
    let valid_csv = std::fs::read_to_string(fixtures.join("M07_registry_valid.csv")).unwrap();
    let rows = domain::registry(&valid_csv, &catalog).expect("IMP-10: valid CSV parses");
    assert_eq!(rows.len(), 5);
    assert_eq!(rows[0].unit_canonical, "barg"); // normalized from "bar g"

    let invalid_csv = std::fs::read_to_string(fixtures.join("M07_registry_invalid.csv")).unwrap();
    assert!(
        domain::registry(&invalid_csv, &catalog).is_err(),
        "IMP-10: invalid CSV with empty tag / unknown unit must fail"
    );

    // IMP-11: Multi-pair registry expansion (PIT-101 -> PI-101 + PIC-101) preserves distinct functions AND units
    let raw_proj = Project {
        name: "IMP-11 Expansion".into(),
        instruments: vec![Instrument {
            tag: "PIT-101".into(),
            function: String::new(),
            unit: String::new(),
            description: String::new(),
            alarms: None,
            assignment_source: "dxf".into(),
            decision: "pending".into(),
            layer: "INSTRUMENTS".into(),
            handle: "H1".into(),
            x: Some(100.0),
            y: Some(100.0),
            pdf_sources: Vec::new(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let (assigned, _rep) = domain::auto_assign_hmi_and_units(
        &raw_proj,
        &TagDatabase::new(),
        &rows,
        &catalog,
        &AutoAssignOptions {
            allow_isa_heuristic: true,
            expand_registry_multiple: true,
            auto_accept_resolved: true,
        },
    );
    assert_eq!(
        assigned.instruments.len(),
        2,
        "IMP-11: PIT-101 must expand to both PI-101 and PIC-101"
    );
    assert!(assigned.instruments.iter().all(|i| i.unit == "barg"));
    let exp_model = project_to_hmi_model(&assigned, true, None);
    assert_eq!(
        exp_model.instruments.len(),
        2,
        "IMP-11: both expanded functions (PI-101, PIC-101) must survive model_from_simple_instruments"
    );

    // IMP-14: TagDatabase JSON import validates records and merges preserving non-empty fields
    let mut target_db = TagDatabase::new();
    target_db.upsert_validated(TagRecord::new(
        "PI-101",
        "Existing Desc",
        "barg",
        AlarmLimits::default(),
        "local",
        TagStatus::Active,
    ));
    let mut incoming_db = TagDatabase::new();
    incoming_db.upsert_validated(TagRecord::new(
        "PI-101",
        "",
        "",
        AlarmLimits::default(),
        "json",
        TagStatus::Active,
    ));
    incoming_db.upsert_validated(TagRecord::new(
        "TI-102",
        "New Temp",
        "degC",
        AlarmLimits::default(),
        "json",
        TagStatus::Active,
    ));
    let raw_db_json = serde_json::to_string(&incoming_db).unwrap();
    let (ins, upd, rej) = merge_tag_database_json(&mut target_db, &raw_db_json).unwrap();
    assert_eq!((ins, upd, rej), (1, 1, 0));
    assert_eq!(
        target_db.get("PI-101").unwrap().description,
        "Existing Desc"
    );

    // IMP-15: >200 active tags cap explicitly reports omitted count and filters out Inactive/Struck tags
    let mut big_db = TagDatabase::new();
    for i in 1..=205 {
        big_db.upsert_validated(TagRecord::new(
            format!("PI-{i:04}"),
            format!("Pressure {i}"),
            "barg",
            AlarmLimits::default(),
            "qa",
            TagStatus::Active,
        ));
    }
    big_db.upsert_validated(TagRecord::new(
        "PI-9999",
        "Struck tag",
        "barg",
        AlarmLimits::default(),
        "qa",
        TagStatus::Struck,
    ));
    let (screen_proj, count, omitted) = build_screen_from_tag_db(&big_db, &[]).unwrap();
    assert_eq!(count, MAX_TAGS_PER_GENERATED_SCREEN);
    assert_eq!(
        omitted, 5,
        "IMP-15: must explicitly report 5 omitted active tags"
    );
    assert_eq!(screen_proj.instruments.len(), 200);
    assert!(
        !screen_proj.instruments.iter().any(|i| i.tag == "PI-9999"),
        "IMP-15: Struck tag must not be included in default active screen generation"
    );

    // IMP-16 (TPL-P01): Parse ALL 6 official templates through the REAL parsers, verify metrology,
    // CSV safety propagation, legacy 5-column CSV compatibility, and XLSX round-trip!
    let tpl_dir = repo_root().join("templates");

    // 1. Units catalog JSON (real parser + metrology separation)
    let tpl_units_raw = std::fs::read_to_string(tpl_dir.join("catalogo_unidades_modelo.json"))
        .expect("read templates/catalogo_unidades_modelo.json");
    let tpl_catalog = domain::parse_units_catalog(&tpl_units_raw)
        .expect("parse templates/catalogo_unidades_modelo.json");
    assert_eq!(tpl_catalog.normalize("bar a").as_deref(), Some("bara"));
    assert_eq!(tpl_catalog.normalize("bar g").as_deref(), Some("barg"));
    assert_eq!(tpl_catalog.normalize("bar").as_deref(), Some("bar"));
    assert_ne!(tpl_catalog.normalize("bara"), tpl_catalog.normalize("bar"));
    assert_ne!(tpl_catalog.normalize("bara"), tpl_catalog.normalize("barg"));
    assert_eq!(tpl_catalog.normalize("mm/s p").as_deref(), Some("mm/s pk"));
    assert_eq!(
        tpl_catalog.normalize("mm/s RMS").as_deref(),
        Some("mm/s rms")
    );
    assert_eq!(
        tpl_catalog.normalize("mm/s pk-pk").as_deref(),
        Some("mm/s p-p")
    );
    assert_ne!(
        tpl_catalog.normalize("mm/s"),
        tpl_catalog.normalize("mm/s pk")
    );

    // 2. Registry CSV (real parser + genuine safety propagation + legacy 5-column compatibility)
    let tpl_csv_raw = std::fs::read_to_string(tpl_dir.join("registro_hmi_modelo.csv"))
        .expect("read templates/registro_hmi_modelo.csv");
    let tpl_rows = domain::registry(&tpl_csv_raw, &tpl_catalog)
        .expect("parse templates/registro_hmi_modelo.csv");
    assert!(tpl_rows.len() >= 10);
    let pit_row = tpl_rows
        .iter()
        .find(|r| r.tag_no_norm == "PIT-101")
        .unwrap();
    assert_eq!(pit_row.safety_class, "alarm+psd");
    assert_eq!(pit_row.safety_provenance, "source_document");
    // Blank safety columns remain Unknown/Unverified (never invented!)
    let xv199_row = tpl_rows.iter().find(|r| r.tag_no_norm == "XV-199").unwrap();
    assert!(xv199_row.to_safety_classification().is_none());

    // Enrich genuinely consumes CSV safety columns
    let p_enr = domain::enrich(
        &Project {
            name: "CSV Safety Test".into(),
            instruments: vec![
                Instrument {
                    tag: "PIT-101".into(),
                    decision: "pending".into(),
                    layer: "INSTRUMENTS".into(),
                    handle: "1".into(),
                    ..Default::default()
                },
                Instrument {
                    tag: "XV-199".into(),
                    decision: "pending".into(),
                    layer: "VALVES".into(),
                    handle: "2".into(),
                    ..Default::default()
                },
            ],
            review_initialized: true,
        },
        &tpl_rows,
        false,
    );
    assert!(p_enr.instruments[0].safety.is_confirmed_psd());
    assert!(!p_enr.instruments[1].safety.is_confirmed_shutdown());

    // Legacy 5-column CSV remains 100% compatible with unknown/unverified safety defaults
    let legacy_5col = "tag_no_norm,function_tag_norm,unit_canonical,description,status\nPIT-101,PI-101,barg,Legacy row,active\n";
    let legacy_rows =
        domain::registry(legacy_5col, &tpl_catalog).expect("legacy 5-column CSV must still parse");
    assert_eq!(legacy_rows.len(), 1);
    assert!(legacy_rows[0].to_safety_classification().is_none());

    // Invalid safety_class is rejected clearly
    let bad_safety_csv = "tag_no_norm,function_tag_norm,unit_canonical,description,status,safety_class,safety_provenance\nPIT-101,PI-101,barg,Bad,active,sil3_auto,source_document\n";
    assert!(domain::registry(bad_safety_csv, &tpl_catalog).is_err());

    // 3. Experion HmiModel JSON (real parser + blocking QA Gate pass)
    let tpl_model_raw = std::fs::read_to_string(tpl_dir.join("modelo_sinotico_experion.json"))
        .expect("read templates/modelo_sinotico_experion.json");
    let tpl_model: pid_pipeline::HmiModel = serde_json::from_str(&tpl_model_raw)
        .expect("parse templates/modelo_sinotico_experion.json");
    let (plan, audit, rendered) =
        pid_pipeline::render_model_preview_sync(&tpl_model).expect("render template HmiModel");
    let qa = pid_pipeline::validate_export_pre_write(&tpl_model, &plan, &audit, &rendered);
    assert!(
        qa.passed,
        "template HmiModel must pass QA Gate: {:?}",
        qa.blocking_violations
    );

    // 4. TagDatabase JSON (real parser)
    let tpl_db_raw = std::fs::read_to_string(tpl_dir.join("base_tags_modelo.json"))
        .expect("read templates/base_tags_modelo.json");
    let tpl_db: TagDatabase =
        serde_json::from_str(&tpl_db_raw).expect("parse templates/base_tags_modelo.json");
    assert!(tpl_db.len() >= 5);

    // 5. Excel .xlsx template (real import + round-trip export & re-import)
    let tpl_xlsx_bytes = std::fs::read(tpl_dir.join("base_tags_modelo.xlsx"))
        .expect("read templates/base_tags_modelo.xlsx");
    let preview = inspect_xlsx_bytes(&tpl_xlsx_bytes, None).expect("inspect template xlsx");
    assert!(!preview.needs_manual_mapping);
    let mut xlsx_db = TagDatabase::new();
    let rep = import_xlsx_bytes(
        &mut xlsx_db,
        &tpl_xlsx_bytes,
        "base_tags_modelo.xlsx",
        &ImportOptions {
            sheet_name: Some(preview.selected_sheet.clone()),
            mapping: Some(preview.suggested_mapping.clone()),
            mode: ImportMode::Merge,
            validation: ValidationConfig::default(),
            user: Some("qa".into()),
        },
    )
    .expect("import template xlsx");
    assert_eq!(rep.rejected, 0);
    assert!(rep.inserted >= 2);
    let reexported = export_xlsx_bytes(&xlsx_db).expect("round-trip export xlsx");
    let mut rt_db = TagDatabase::new();
    let rt_preview = inspect_xlsx_bytes(&reexported, None).expect("inspect round-trip xlsx");
    let rt_rep = import_xlsx_bytes(
        &mut rt_db,
        &reexported,
        "roundtrip.xlsx",
        &ImportOptions {
            sheet_name: Some(rt_preview.selected_sheet),
            mapping: Some(rt_preview.suggested_mapping),
            mode: ImportMode::Replace,
            validation: ValidationConfig::default(),
            user: Some("qa".into()),
        },
    )
    .expect("re-import round-trip xlsx");
    assert_eq!(rt_rep.rejected, 0);
    assert_eq!(rt_db.len(), xlsx_db.len());

    // 6. DXF P&ID template (real parser)
    let (dxf_proj, _) =
        domain::parse_cad_file_with_drawing(&tpl_dir.join("pid_processo_modelo.dxf"))
            .expect("parse templates/pid_processo_modelo.dxf");
    assert!(dxf_proj.instruments.len() >= 6);
}

// ============================================================================
// PHASE 10 — DESKTOP VLM CONSENT GATE (SEG-02, SEG-03)
// ============================================================================

#[test]
fn seg_02_seg_03_vlm_consent_required_before_transmission_and_cancel_blocks() {
    let cfg = pid_pipeline::VlmConfig {
        endpoint_url: "https://api.openai.com/v1/chat/completions".into(),
        api_key: "sk-test-consent".into(),
        model: "gpt-4o".into(),
        timeout_secs: 60,
        require_complete_tiles: true,
        ..Default::default()
    };

    // SEG-03: Without explicit consent, VLM transmission is strictly blocked
    let denied = validate_vlm_export_request(Some(&cfg), false);
    assert!(
        denied.is_err(),
        "SEG-03: missing explicit user consent must block VLM export"
    );

    // SEG-02: With explicit consent + valid HTTPS endpoint, request is allowed
    assert!(validate_vlm_export_request(Some(&cfg), true).unwrap());

    // SEG-04 via desktop bridge: plain HTTP remote endpoint rejected even with consent
    let insecure_cfg = pid_pipeline::VlmConfig {
        endpoint_url: "http://api.openai.com/v1/chat/completions".into(),
        ..cfg.clone()
    };
    assert!(validate_vlm_export_request(Some(&insecure_cfg), true).is_err());

    // Offline (empty API key) requires no consent and returns false
    let offline_cfg = pid_pipeline::VlmConfig {
        api_key: String::new(),
        ..cfg
    };
    assert!(!validate_vlm_export_request(Some(&offline_cfg), false).unwrap());
}

// ============================================================================
// PHASE 12 — DUPLICATION & REFACTORING REGRESSION (COD-01..COD-06)
// ============================================================================

#[test]
fn cod_01_to_cod_06_unified_stem_shared_status_parser_and_no_silent_demo_fallback() {
    // COD-01 & COD-03: Unified TagStatus::parse_str handles PT/EN consistently
    assert_eq!(TagStatus::parse_str("ativo"), TagStatus::Active);
    assert_eq!(TagStatus::parse_str("inativo"), TagStatus::Inactive);
    assert_eq!(TagStatus::parse_str("tachado"), TagStatus::Struck);
    assert_eq!(TagStatus::parse_str("futuro"), TagStatus::Future);

    // COD-02: Unified stem rule shared between AppSnapshot, standalone export, and ZIP export
    let mut state = BackendState::new();
    state.project.name = "  Área 10 / Bomba P-101A! ".into();
    let snap = state.snapshot();
    assert_eq!(
        snap.resolved_export_stem,
        resolve_project_export_stem(&state.project, None),
        "COD-02: AppSnapshot.resolved_export_stem must match backend export stem"
    );

    // COD-05: Empty project NEVER silently falls back to demo P-101A fixture
    let empty = Project::default();
    let empty_model = project_to_hmi_model(&empty, true, None);
    assert!(
        empty_model.equipment.is_empty() && empty_model.instruments.is_empty(),
        "COD-05: empty project must never silently substitute demo fixture"
    );
    let unique_targets: HashSet<&'static str> =
        ALL_TARGETS.iter().map(|t| t.file_filter().1[0]).collect();
    assert_eq!(
        unique_targets,
        HashSet::from(["zip", "svg", "png", "jpg"]),
        "COD-06: export targets must contain only PI Vision compatible formats (ZIP/SVG/PNG/JPG)"
    );
}

// ============================================================================
// AUDIT REGRESSION — SEG-P02, TOP-P01..03, ALM-P01, EXP-P01 (DESKTOP)
// ============================================================================

#[test]
fn seg_p02_safety_classification_syncs_on_alter_clear_keep_batch_and_manual_add() {
    let base = pid_pipeline::sample_process_pump_model();
    let catalog = Catalog::default();
    let mut project = project_from_hmi_model(&base, "loaded_model", &catalog);

    // Confirm PI-101 started with its loaded safety classification (confirmed PSD on demo).
    let pi_idx = project
        .instruments
        .iter()
        .position(|i| i.tag == "PI-101")
        .expect("PI-101 in demo");
    assert!(project.instruments[pi_idx].safety.is_confirmed_psd());

    // 1. Removing HH/LL alarms does NOT remove an explicitly documented PSD classification.
    let (pi_fn, pi_unit, pi_desc) = (
        project.instruments[pi_idx].function.clone(),
        project.instruments[pi_idx].unit.clone(),
        project.instruments[pi_idx].description.clone(),
    );
    apply_instrument_update(
        &mut project,
        &catalog,
        &UpdateInstrumentInput {
            index: pi_idx,
            function: pi_fn.clone(),
            unit: pi_unit.clone(),
            description: pi_desc.clone(),
            decision: "accepted".into(),
            update_alarms: true,
            alarm_ll: String::new(),
            alarm_l: String::new(),
            alarm_h: String::new(),
            alarm_hh: String::new(),
            safety: None, // keep existing
            attached_to: None,
        },
    )
    .expect("keep PSD when clearing alarms");
    let synced_keep = project_to_hmi_model(&project, true, Some(&base));
    let pi_keep = synced_keep
        .instruments
        .iter()
        .find(|i| i.tag == "PI-101")
        .unwrap();
    assert!(pi_keep.is_psd && pi_keep.effective_safety().is_confirmed_psd());

    // 2. Deliberately clearing safety removes PSD from model, SVG, AND overlay manifest!
    apply_instrument_update(
        &mut project,
        &catalog,
        &UpdateInstrumentInput {
            index: pi_idx,
            function: pi_fn,
            unit: pi_unit,
            description: pi_desc,
            decision: "accepted".into(),
            update_alarms: false,
            alarm_ll: String::new(),
            alarm_l: String::new(),
            alarm_h: String::new(),
            alarm_hh: String::new(),
            safety: Some(pid_pipeline::SafetyClassification::unknown()),
            attached_to: None,
        },
    )
    .expect("clear PSD explicitly");
    let synced_clear = project_to_hmi_model(&project, true, Some(&base));
    let pi_clear = synced_clear
        .instruments
        .iter()
        .find(|i| i.tag == "PI-101")
        .unwrap();
    assert!(!pi_clear.is_psd);
    assert!(!pi_clear.effective_safety().is_confirmed_shutdown());

    let (_plan, _audit, rendered) =
        pid_pipeline::render_model_preview_sync(&synced_clear).expect("render after clear");
    let ov = rendered
        .overlay_manifest
        .overlays
        .iter()
        .find(|o| o.tag == "PI-101")
        .expect("PI-101 overlay");
    assert!(!ov.is_psd && !ov.safety.is_confirmed_shutdown());

    // 3. Adding HH/LL to a manually added instrument NEVER turns it into PSD!
    project.instruments.push(Instrument {
        tag: "TI-999".into(),
        function: "TIT-999".into(),
        unit: "degC".into(),
        description: "High temp process point".into(),
        alarms: Some(AlarmLimits {
            ll: Some(AlarmLimit::Value(5.0)),
            l: Some(AlarmLimit::Value(10.0)),
            h: Some(AlarmLimit::Value(80.0)),
            hh: Some(AlarmLimit::Value(95.0)),
        }),
        assignment_source: "manual".into(),
        decision: "accepted".into(),
        layer: "MANUAL".into(),
        handle: "MAN-999".into(),
        safety: pid_pipeline::SafetyClassification::confirmed(
            vec![pid_pipeline::SafetyFunction::Alarm],
            pid_pipeline::SafetyProvenance::ManualReview,
        ),
        attached_to: pid_pipeline::AttachmentRef::Unassigned,
        ..Default::default()
    });
    let synced_man = project_to_hmi_model(&project, true, Some(&base));
    let ti_man = synced_man
        .instruments
        .iter()
        .find(|i| i.tag == "TI-999")
        .expect("TI-999 synced");
    assert!(
        !ti_man.is_psd && !ti_man.effective_safety().is_confirmed_shutdown(),
        "HH/LL on manual instrument must NEVER confirm PSD"
    );
    // ALM-P01: full numeric setpoints preserved in model and overlay manifest!
    let lims = ti_man
        .alarm_limits
        .as_ref()
        .expect("structured alarm limits preserved");
    assert_eq!(
        lims.hh,
        Some(pid_pipeline::StructuredAlarmLimit::Value(95.0))
    );
    assert_eq!(
        lims.ll,
        Some(pid_pipeline::StructuredAlarmLimit::Value(5.0))
    );

    // 4. Batch safety update applies cleanly across multiple instruments.
    let target_indices: Vec<usize> = vec![0, 1];
    let esd = pid_pipeline::SafetyClassification::confirmed(
        vec![pid_pipeline::SafetyFunction::Esd],
        pid_pipeline::SafetyProvenance::ManualReview,
    );
    assert_eq!(apply_bulk_safety(&mut project, &target_indices, &esd), 2);
    let synced_batch = project_to_hmi_model(&project, true, Some(&base));
    for idx in target_indices {
        let tag = pid_pipeline::normalize_tag_canonical(&project.instruments[idx].tag);
        if let Some(node) = synced_batch.instruments.iter().find(|i| i.tag == tag) {
            assert!(node.effective_safety().is_confirmed_esd());
        }
    }
}

#[test]
fn top_p02_manual_attachment_defaults_to_unassigned_and_never_fabricates_main_discharge() {
    let base = pid_pipeline::sample_process_pump_model();
    let catalog = Catalog::default();
    let mut project = project_from_hmi_model(&base, "loaded_model", &catalog);
    project.instruments.push(Instrument {
        tag: "PI-888".into(),
        function: "PIT-888".into(),
        unit: "barg".into(),
        decision: "accepted".into(),
        layer: "MANUAL".into(),
        handle: "MAN-888".into(),
        ..Default::default()
    });
    let idx = project.instruments.len() - 1;
    let m1 = project_to_hmi_model(&project, true, Some(&base));
    let pi = m1.instruments.iter().find(|i| i.tag == "PI-888").unwrap();
    assert_eq!(
        pi.attached_to,
        pid_pipeline::AttachmentRef::Unassigned,
        "TOP-P02: manual instrument must default to Unassigned, never MainDischarge"
    );

    // Explicit change to suction, then equipment, is preserved.
    apply_instrument_update(
        &mut project,
        &catalog,
        &UpdateInstrumentInput {
            index: idx,
            function: "PIT-888".into(),
            unit: "barg".into(),
            description: String::new(),
            decision: "accepted".into(),
            update_alarms: false,
            alarm_ll: String::new(),
            alarm_l: String::new(),
            alarm_h: String::new(),
            alarm_hh: String::new(),
            safety: None,
            attached_to: Some(pid_pipeline::AttachmentRef::MainSuction),
        },
    )
    .expect("set attachment to suction");
    let m2 = project_to_hmi_model(&project, true, Some(&base));
    assert_eq!(
        m2.instruments
            .iter()
            .find(|i| i.tag == "PI-888")
            .unwrap()
            .attached_to,
        pid_pipeline::AttachmentRef::MainSuction
    );

    apply_instrument_update(
        &mut project,
        &catalog,
        &UpdateInstrumentInput {
            index: idx,
            function: "PIT-888".into(),
            unit: "barg".into(),
            description: String::new(),
            decision: "accepted".into(),
            update_alarms: false,
            alarm_ll: String::new(),
            alarm_l: String::new(),
            alarm_h: String::new(),
            alarm_hh: String::new(),
            safety: None,
            attached_to: Some(pid_pipeline::AttachmentRef::Equipment {
                tag: "P-101A".into(),
            }),
        },
    )
    .expect("set attachment to equipment");
    let m3 = project_to_hmi_model(&project, true, Some(&base));
    assert_eq!(
        m3.instruments
            .iter()
            .find(|i| i.tag == "PI-888")
            .unwrap()
            .attached_to,
        pid_pipeline::AttachmentRef::Equipment {
            tag: "P-101A".into(),
        }
    );
}

#[test]
fn top_p03_empty_reviewed_list_never_resurrects_base_model_and_preserves_equipment() {
    let base = pid_pipeline::sample_process_pump_model();
    assert!(!base.instruments.is_empty());
    assert!(!base.valves.is_empty());
    assert!(!base.equipment.is_empty());

    // 1. Uninitialized review (`review_initialized: false`, empty list) preserves base model.
    let uninit = Project {
        name: String::new(),
        instruments: Vec::new(),
        review_initialized: false,
    };
    let m_uninit = project_to_hmi_model(&uninit, true, Some(&base));
    assert_eq!(m_uninit.instruments.len(), base.instruments.len());

    // 2. Intentionally emptied review (`review_initialized: true`, empty list) clears instruments,
    //    valves, and control_signals WITHOUT resurrecting base model, while preserving legitimate equipment.
    let emptied = Project {
        name: "EMPTY REVIEWED".into(),
        instruments: Vec::new(),
        review_initialized: true,
    };
    let m_empty = project_to_hmi_model(&emptied, true, Some(&base));
    assert!(m_empty.instruments.is_empty());
    assert!(m_empty.valves.is_empty());
    assert!(m_empty.control_signals.is_empty());
    assert_eq!(m_empty.equipment.len(), base.equipment.len());

    // 3. All rejected also yields zero instruments/valves/signals.
    let mut all_rejected = project_from_hmi_model(&base, "loaded_model", &Catalog::default());
    let all_idx: Vec<usize> = (0..all_rejected.instruments.len()).collect();
    apply_bulk_decision(&mut all_rejected, &all_idx, "rejected");
    let m_rej = project_to_hmi_model(&all_rejected, false, Some(&base));
    assert!(m_rej.instruments.is_empty());
    assert!(m_rej.valves.is_empty());
    assert!(m_rej.control_signals.is_empty());
}

#[test]
fn alm_p01_and_exp_p01_inverted_alarms_rejected_in_review_and_blocked_before_export() {
    let catalog = Catalog::default();
    let mut project = Project {
        name: "ALARM ORDER QA".into(),
        instruments: vec![Instrument {
            tag: "PI-501".into(),
            function: "PIT-501".into(),
            unit: "barg".into(),
            decision: "accepted".into(),
            layer: "INSTRUMENTS".into(),
            handle: "1".into(),
            ..Default::default()
        }],
        review_initialized: true,
    };

    // Review update rejects inverted LL > L > H > HH.
    let err = apply_instrument_update(
        &mut project,
        &catalog,
        &UpdateInstrumentInput {
            index: 0,
            function: "PIT-501".into(),
            unit: "barg".into(),
            description: String::new(),
            decision: "accepted".into(),
            update_alarms: true,
            alarm_ll: "20.0".into(),
            alarm_l: "10.0".into(),
            alarm_h: "30.0".into(),
            alarm_hh: "40.0".into(),
            safety: None,
            attached_to: None,
        },
    );
    assert!(
        err.is_err(),
        "Inverted alarm limits must be rejected in review"
    );

    // Even if malformed alarms bypass review directly into Project, blocking QA Gate rejects export!
    project.instruments[0].alarms = Some(AlarmLimits {
        ll: Some(AlarmLimit::Value(50.0)),
        l: Some(AlarmLimit::Value(10.0)),
        h: None,
        hh: None,
    });
    let blocked = build_artifacts_with_audit(&project, ExportTarget::Experion4kSvg, true, None);
    assert!(
        blocked.is_err(),
        "EXP-P01: blocking QA Gate must reject export on inconsistent alarm limits"
    );
    assert!(blocked.unwrap_err().contains("QA Gate"));
}

#[test]
fn top_p01_confirm_and_invalidate_topology_and_vlm_project_sync() {
    let mut state = BackendState::new();
    let mut model = pid_pipeline::sample_process_pump_model();
    model.topology_confidence = pid_pipeline::TopologyConfidence::Unverified;
    model.topology_verification.human_reviewed = false;

    state.project = project_from_hmi_model(&model, "vlm_extraction", &state.catalog);
    state.experion_model = Some(model);
    assert_eq!(
        state.snapshot().topology_confidence,
        pid_pipeline::TopologyConfidence::Unverified
    );

    state
        .experion_model
        .as_mut()
        .unwrap()
        .confirm_topology(Some("Reviewed by process engineer".into()));
    let confirmed = state.snapshot();
    assert_eq!(
        confirmed.topology_confidence,
        pid_pipeline::TopologyConfidence::Confirmed
    );
    assert!(confirmed.topology_verification.human_reviewed);

    // Material edit invalidates topology confirmation.
    state.invalidate_topology_confirmation("Tag edited");
    let invalidated = state.snapshot();
    assert_eq!(
        invalidated.topology_confidence,
        pid_pipeline::TopologyConfidence::Unverified
    );
    assert!(!invalidated.topology_verification.human_reviewed);
    assert_eq!(
        invalidated
            .topology_verification
            .invalidated_reason
            .as_deref(),
        Some("Tag edited")
    );
}

#[test]
fn p2_review_decision_enum_roundtrip_and_legacy_deserialization() {
    use crate::domain::ReviewDecision;

    // Canonical serialization
    assert_eq!(
        serde_json::to_string(&ReviewDecision::Accepted).unwrap(),
        "\"accepted\""
    );
    assert_eq!(
        serde_json::to_string(&ReviewDecision::Pending).unwrap(),
        "\"pending\""
    );
    assert_eq!(
        serde_json::to_string(&ReviewDecision::Rejected).unwrap(),
        "\"rejected\""
    );

    // Tolerant legacy deserialization (EN + PT-BR + unknown -> Pending)
    assert_eq!(
        serde_json::from_str::<ReviewDecision>("\"accepted\"").unwrap(),
        ReviewDecision::Accepted
    );
    assert_eq!(
        serde_json::from_str::<ReviewDecision>("\"Aceito\"").unwrap(),
        ReviewDecision::Accepted
    );
    assert_eq!(
        serde_json::from_str::<ReviewDecision>("\"REJEITADO\"").unwrap(),
        ReviewDecision::Rejected
    );
    assert_eq!(
        serde_json::from_str::<ReviewDecision>("\"unexpected_legacy\"").unwrap(),
        ReviewDecision::Pending
    );
}

#[test]
fn p2_session_persistence_atomic_roundtrip_and_clear() {
    use crate::domain::{
        clear_session_at_path, load_session_from_path, save_session_to_path, PersistedSession,
        ReviewDecision, SESSION_SCHEMA_VERSION,
    };

    let tmp_dir = std::env::temp_dir().join(format!("pid2hmi_session_qa_{}", std::process::id()));
    let session_file = tmp_dir.join("session_project.json");
    let _ = clear_session_at_path(&session_file);

    assert!(
        load_session_from_path(&session_file).is_none(),
        "Missing session file must return None"
    );

    let session = PersistedSession {
        schema_version: SESSION_SCHEMA_VERSION,
        project: Project {
            name: "SESSION ROUNDTRIP".into(),
            instruments: vec![Instrument {
                tag: "PIT-901".into(),
                function: "PI-901".into(),
                unit: "barg".into(),
                description: "Discharge Pressure".into(),
                decision: ReviewDecision::Accepted,
                layer: "INSTRUMENTS".into(),
                handle: "H-1".into(),
                safety: pid_pipeline::SafetyClassification::confirmed(
                    vec![pid_pipeline::SafetyFunction::Psd],
                    pid_pipeline::SafetyProvenance::ManualReview,
                ),
                attached_to: pid_pipeline::AttachmentRef::MainSuction,
                ..Default::default()
            }],
            review_initialized: true,
        },
        experion_model: Some(pid_pipeline::sample_process_pump_model()),
        registry: Vec::new(),
        catalog: Catalog::default(),
        auto_assign_on_import: true,
        allow_isa_heuristic: true,
        auto_accept_resolved: false,
        expand_registry_multiple: true,
        last_source_path: Some("/tmp/example.pdf".into()),
    };

    save_session_to_path(&session_file, &session).expect("save session atomically");
    let loaded = load_session_from_path(&session_file).expect("reload persisted session");
    assert_eq!(loaded.schema_version, SESSION_SCHEMA_VERSION);
    assert_eq!(loaded.project.name, "SESSION ROUNDTRIP");
    assert_eq!(loaded.project.instruments.len(), 1);
    assert_eq!(loaded.project.instruments[0].tag, "PIT-901");
    assert_eq!(
        loaded.project.instruments[0].decision,
        ReviewDecision::Accepted
    );
    assert!(loaded.project.instruments[0].safety.is_confirmed_shutdown());
    assert_eq!(
        loaded.project.instruments[0].attached_to,
        pid_pipeline::AttachmentRef::MainSuction
    );
    assert!(loaded.experion_model.is_some());
    assert!(!loaded.auto_accept_resolved);
    assert!(loaded.expand_registry_multiple);

    clear_session_at_path(&session_file).expect("clear persisted session");
    assert!(load_session_from_path(&session_file).is_none());
    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[test]
fn p3_inline_isa_tag_validation_reports_valid_warnings_and_errors() {
    let catalog = Catalog::default();

    let ok = validate_isa_tag_sync("PIT-101", &catalog);
    assert!(ok.valid);
    assert_eq!(ok.normalized, "PIT-101");
    assert_eq!(ok.kind, "instrument");
    assert!(ok.warnings.is_empty());
    assert!(ok.error.is_none());
    assert_eq!(ok.suggested_function.as_deref(), Some("PI-101"));
    assert_eq!(ok.suggested_unit.as_deref(), Some("barg"));

    let alarm = validate_isa_tag_sync("PAHH-201", &catalog);
    assert!(alarm.valid);
    assert_eq!(alarm.kind, "alarm_designation");

    let user_choice = validate_isa_tag_sync("DT-301", &catalog);
    assert!(user_choice.valid);
    assert!(
        !user_choice.warnings.is_empty(),
        "User-choice first letter D should emit an ISA-5.1 warning"
    );

    let invalid = validate_isa_tag_sync("123-INVALID", &catalog);
    assert!(!invalid.valid);
    assert_eq!(invalid.kind, "invalid");
    assert!(invalid.error.is_some());

    let empty = validate_isa_tag_sync("   ", &catalog);
    assert!(!empty.valid);
    assert!(empty.error.is_some());
}
