//! 6-Stage End-to-End P&ID (PDF) → Honeywell Experion PKS 4K SVG, Lossless PNG & High-Quality JPG / AVEVA PI Vision Pipeline.
//!
//! Architecture:
//! 1. [`stage1_ingest`] — PDFium high-resolution rendering (`>= 5600 px`) + 8 overlapping tiles + vector text hints
//! 2. [`stage2_extract`] — Parallel VLM structured JSON extraction + canonical deduplication + topology validation
//! 3. [`stage3_layout`] — 4K ISA-101 spatial normalization (`3840 × 2160`, canonical Y-lanes, 90° Manhattan routing)
//! 4. [`stage4_collision`] — Deterministic bounding-box collision solver (up to 8 iterations, `LayoutAudit`)
//! 5. [`stage5_svg`] — 9-layer Experion PKS SVG generator with 2.5D metallic gradients, XML/2 MB validation & `OverlayManifest`
//! 6. [`stage6_export`] — Pure-Rust `resvg`/`tiny-skia` RGB8 PNG & JPG (`3840×2160` & `3072×1806`) + AVEVA PI Vision ZIP

pub mod design_constants;
pub mod ir;
pub mod process_graph;
pub mod qa_gate;
pub mod scada_export;
pub mod stage1_ingest;
pub mod stage2_extract;
pub mod stage3_layout;
pub mod stage3_topology_layout;
pub mod stage4_collision;
pub mod stage5_svg;
pub mod stage6_export;

pub use design_constants::{
    ASM_SILVER_HEX, EMPTY_SLOT_FILL_HEX, FONT_STACK, PI_VISION_SCALE, PRIMARY_FONT_FAMILY,
    ROUTE_CLEARANCE_PX,
};
pub use ir::{
    classify_pipe_class, clean_pid_display_title, extract_isa_parts, infer_tag_alarm_codes,
    model_from_simple_instruments, normalize_tag_canonical, sample_process_pump_model,
    suggest_safety_heuristic, AttachmentRef, DisplayMetadata, EquipmentKind, EquipmentNode,
    ExtractionCoverage, FailMode, FlowElementNode, HmiModel, InstrumentNode, LaneHint,
    NavPackageNode, OffPageConnector, PipeClass, PipeEdge, PressureSetting, SafetyClassification,
    SafetyConfirmation, SafetyFunction, SafetyProvenance, SignalEdge, SignalSafetyKind,
    SimpleInstrumentInput, StructuredAlarmLimit, StructuredAlarmLimits, TopologyConfidence,
    TopologySource, TopologyVerification, ValveKind, ValveNode, ZoneHint, DEMO_PROCESS_PUMP_JSON,
};
pub use process_graph::{
    AllowedSimplification, AllowedSimplificationEntry, EdgeDomain, GraphEdge, GraphNode,
    NodeSubtype, PortRole, PortSpec, ProcessGraph, SimplificationEffect, SimplificationTargetKind,
    TopologyAnalysis, TopologyKind,
};
pub use qa_gate::{
    validate_export_pre_write, validate_pre_render, ExportValidationReport, QaGateReport,
    QaGateViolation, QaGateViolationKind,
};
pub use scada_export::{
    export_dexpi_2_0_1_xml, export_fuxa_svg_widget, export_intouch_grouped_svg,
    export_rapid_scada_scheme_xml, ScadaExportError,
};
pub use stage1_ingest::{ingest_pid_file, IngestConfig, IngestError, IngestResult, TileKind};
pub use stage2_extract::{
    extract_from_ingest_with_vlm, extract_offline_from_ingest, reconcile_and_validate_models,
    sanitize_error_text, sanitize_url_for_log, validate_resolved_ip, validate_vlm_endpoint,
    ExtractError, ExtractionAudit, VlmConfig,
};
pub use stage3_layout::{
    compute_layout, compute_non_connecting_hops, detect_t_junction_dots, finalize_layout_plan,
    LayoutPlan, PlacedBranchAnchor, Rect,
};
pub use stage3_topology_layout::compute_topology_layout;
pub use stage4_collision::{resolve_collisions, LayoutAudit, OverlapWarning};
pub use stage5_svg::{
    render_experion_4k_svg, validate_svg_xml, OverlayBox, OverlayKind, OverlayManifest, SvgError,
    SvgRenderOutput, MAX_PI_VISION_SVG_BYTES, REQUIRED_LAYERS,
};
pub use stage6_export::{
    export_all_artifacts, parse_svg_tree, rasterize_4k_jpg, rasterize_4k_png,
    rasterize_pivision_3072_jpg, rasterize_pivision_3072_png, sanitize_stem, write_file_atomic,
    ExportBundle, ExportError, SvgTree, DEFAULT_JPG_QUALITY, PNG_4K_HEIGHT, PNG_4K_WIDTH,
    PNG_PIVISION_HEIGHT, PNG_PIVISION_WIDTH,
};

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PipelineStage {
    Ingest,
    Extract,
    Layout,
    CollisionCheck,
    RenderSvg,
    ExportPngZip,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipelineProgress {
    pub stage: PipelineStage,
    pub percent: u8,
    pub message: String,
}

#[derive(Debug, Error)]
pub enum PipelineError {
    #[error("Stage 1 (Ingest) failed: {0}")]
    Ingest(#[from] IngestError),
    #[error("Stage 2 (Extract) failed: {0}")]
    Extract(#[from] ExtractError),
    #[error("Stage 5 (SVG Render) failed: {0}")]
    Svg(#[from] SvgError),
    #[error("Stage 6 (Raster/ZIP Export) failed: {0}")]
    Export(#[from] ExportError),
    #[error("Background worker panicked or was cancelled: {0}")]
    Worker(String),
    /// EXP-P01: the blocking pre-write export gate rejected the artifacts; nothing was written.
    #[error("Export blocked by QA Gate (no artifact written): {0}")]
    QaGateBlocked(String),
}

#[derive(Debug, Clone)]
pub struct PipelineRunOutput {
    pub model: HmiModel,
    pub extraction_audit: ExtractionAudit,
    pub layout_audit: LayoutAudit,
    pub svg: String,
    pub overlay_manifest: OverlayManifest,
    pub bundle: ExportBundle,
    /// Result of the blocking pre-write export gate (always `passed == true` when returned `Ok`).
    pub qa_report: ExportValidationReport,
}

/// Runs Stages 3 → 4 → 5 synchronously (fast, pure deterministic geometry + SVG + XML check).
/// Ideal for live interactive 4K SVG preview without paying the rasterization cost.
pub fn render_model_preview_sync(
    model: &HmiModel,
) -> Result<(LayoutPlan, LayoutAudit, SvgRenderOutput), PipelineError> {
    let mut plan = compute_layout(model);
    let layout_audit = resolve_collisions(&mut plan);
    let rendered = render_experion_4k_svg(&plan)?;
    Ok((plan, layout_audit, rendered))
}

/// Runs Stages 3 → 4 → 5 → 6 asynchronously off the UI thread (`tokio::task::spawn_blocking`),
/// emitting stage progress notifications (`Layout` → `CollisionCheck` → `RenderSvg` → `ExportPngZip`).
pub async fn run_pipeline_from_model<F>(
    model: HmiModel,
    stem: String,
    on_progress: F,
) -> Result<PipelineRunOutput, PipelineError>
where
    F: Fn(PipelineProgress) + Send + Sync + 'static,
{
    let cb = Arc::new(on_progress);
    let cb_bg = cb.clone();

    tokio::task::spawn_blocking(move || {
        cb_bg(PipelineProgress {
            stage: PipelineStage::Layout,
            percent: 32,
            message: format!(
                "Stage 3/6: Normalizing 4K ISA-101 layout ({} instruments, {} valves)...",
                model.instruments.len(),
                model.valves.len()
            ),
        });
        let mut plan = compute_layout(&model);

        cb_bg(PipelineProgress {
            stage: PipelineStage::CollisionCheck,
            percent: 48,
            message: "Stage 4/6: Running deterministic bounding-box collision solver...".into(),
        });
        let layout_audit = resolve_collisions(&mut plan);

        cb_bg(PipelineProgress {
            stage: PipelineStage::RenderSvg,
            percent: 64,
            message: format!(
                "Stage 5/6: Generating 9-layer Experion PKS 4K SVG (residual overlaps: {})...",
                layout_audit.residual_overlaps.len()
            ),
        });
        let rendered = render_experion_4k_svg(&plan)?;

        // EXP-P01: blocking QA Gate BEFORE any artifact is produced.
        let qa_report = validate_export_pre_write(&model, &plan, &layout_audit, &rendered);
        if !qa_report.passed {
            return Err(PipelineError::QaGateBlocked(qa_report.blocking_summary()));
        }

        cb_bg(PipelineProgress {
            stage: PipelineStage::ExportPngZip,
            percent: 82,
            message: "Stage 6/6: Rasterizing 4K & 3072×1806 PNG/JPGs (resvg) and packing AVEVA PI Vision ZIP..."
                .into(),
        });
        let bundle = export_all_artifacts(&stem, &rendered.svg, &rendered.overlay_manifest)?;

        cb_bg(PipelineProgress {
            stage: PipelineStage::ExportPngZip,
            percent: 100,
            message: format!(
                "Done! Generated {}, {}, {}, {}, {} and {}.",
                bundle.svg_filename,
                bundle.png_4k_filename,
                bundle.png_pivision_filename,
                bundle.jpg_4k_filename,
                bundle.jpg_pivision_filename,
                bundle.overlay_filename
            ),
        });

        Ok(PipelineRunOutput {
            model,
            extraction_audit: ExtractionAudit::default(),
            layout_audit,
            svg: rendered.svg,
            overlay_manifest: rendered.overlay_manifest,
            bundle,
            qa_report,
        })
    })
    .await
    .map_err(|e| PipelineError::Worker(e.to_string()))?
}

/// Runs the complete 6-stage pipeline directly from a PDF (or raster) file path,
/// optionally invoking a configured VLM provider in Stage 2 and falling back cleanly offline.
pub async fn run_pipeline_from_pdf<F>(
    pdf_path: PathBuf,
    ingest_cfg: IngestConfig,
    vlm_cfg: Option<VlmConfig>,
    fallback_title: String,
    on_progress: F,
) -> Result<PipelineRunOutput, PipelineError>
where
    F: Fn(PipelineProgress) + Send + Sync + 'static,
{
    let cb = Arc::new(on_progress);
    cb(PipelineProgress {
        stage: PipelineStage::Ingest,
        percent: 10,
        message: format!(
            "Stage 1/6: Ingesting {} (>= {}px master + 8 overlapping tiles)...",
            pdf_path.display(),
            ingest_cfg.min_master_width_px
        ),
    });

    let path_clone = pdf_path.clone();
    let ingest = tokio::task::spawn_blocking(move || ingest_pid_file(&path_clone, &ingest_cfg))
        .await
        .map_err(|e| PipelineError::Worker(e.to_string()))??;

    cb(PipelineProgress {
        stage: PipelineStage::Extract,
        percent: 22,
        message: format!("Stage 2/6: {}", ingest.diagnostic),
    });

    let (model, extraction_audit) = if let Some(cfg) = vlm_cfg {
        extract_from_ingest_with_vlm(&ingest, &cfg, &fallback_title).await?
    } else {
        extract_offline_from_ingest(&ingest, &fallback_title)
    };

    let ptag = model.metadata.primary_tag.trim();
    let stem = if !ptag.is_empty() && !ptag.eq_ignore_ascii_case("PROCESS") {
        ptag.to_string()
    } else {
        pdf_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("PID2HMI")
            .to_string()
    };

    let cb_tail = cb.clone();
    let mut output = run_pipeline_from_model(model, stem, move |p| cb_tail(p)).await?;
    output.extraction_audit = extraction_audit;
    Ok(output)
}

/// Convenience helper generating the 4K Experion PKS SVG for the built-in synthetic `P-101A`
/// (`PID-100-001 Rev A`) process pump reference model. The layout audit is NOT discarded: the
/// helper panics if the blocking export gate rejects the demo (it is a fixed, verified reference).
pub fn generate_demo_process_experion_4k_svg() -> String {
    let model = sample_process_pump_model();
    let (plan, audit, rendered) =
        render_model_preview_sync(&model).expect("Demo process SVG generation must succeed");
    let report = validate_export_pre_write(&model, &plan, &audit, &rendered);
    assert!(
        report.passed,
        "Demo reference model must pass the export QA Gate: {}",
        report.blocking_summary()
    );
    rendered.svg
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn demo_process_svg_renders_expected_equipment_valves_and_empty_pi_vision_boxes() {
        let svg = generate_demo_process_experion_4k_svg();

        for required in [
            "P-101A",
            "PID-100-001",
            "UNIT 100",
            "F-101A/B",
            "V-102",
            "XV-101",
            "XV-102",
            "FV-103",
            "FE-103",
            "FIC-103",
            "PSV-101",
            "PDI-101",
            "PI-101",
            "PI-102",
            "TI-102",
            "PG-104",
            "VI-101A",
            "TI-101A",
            "LI-102",
            "MCC-101A",
        ] {
            assert!(
                svg.contains(required),
                "Expected tag/metadata missing in demo SVG: {required}"
            );
        }

        // Valve status/position PI Vision boxes must never bake placeholder text inside #F2F4F6 rects
        assert!(!svg.contains(">OPEN / CLS</text>"));
        assert!(!svg.contains(">% OP</text>"));
    }

    #[test]
    fn demo_process_layout_and_collision_has_zero_overlaps() {
        let model = sample_process_pump_model();
        assert_eq!(model.metadata.primary_tag, "P-101A");
        assert!(model.connectors.len() >= 6);
        assert!(model.instruments.len() >= 9);
        assert!(model.valves.len() >= 9);

        let mut plan = compute_layout(&model);
        let audit = resolve_collisions(&mut plan);

        assert!(
            audit.residual_overlaps.is_empty(),
            "Expected zero residual overlaps on P-101A demo model, got: {:?}",
            audit.residual_overlaps
        );

        let psv = plan
            .valves
            .iter()
            .find(|v| v.node.tag == "PSV-101")
            .expect("PSV-101 present");
        assert_eq!(psv.label_anchor, "start");
        assert!(psv.label_x >= psv.cx + 28.0);

        let pdi = plan
            .instruments
            .iter()
            .find(|i| i.node.tag == "PDI-101")
            .expect("PDI-101 present");
        assert_eq!(
            pdi.tap_points.len(),
            2,
            "PDI-101 must have dual impulse taps"
        );
        assert!(pdi.tap_points[0].0 < pdi.tap_points[1].0);

        let pump = plan
            .equipment
            .iter()
            .find(|e| e.node.tag == "P-101A")
            .expect("primary pump");
        let motor_max_x = pump.motor_rect.expect("motor rect").max_x();
        for mcc in plan.nav_packages.iter().filter(|p| p.node.is_motor_panel) {
            assert!(
                mcc.rect.min_x() >= motor_max_x + 35.0,
                "Motor panel {} min_x ({}) must be >= motor.max_x + 35 ({})",
                mcc.node.tag,
                mcc.rect.min_x(),
                motor_max_x + 35.0
            );
        }
    }

    #[test]
    fn demo_process_svg_is_valid_xml_with_all_9_layers_and_no_active_alarm_colors() {
        let model = sample_process_pump_model();
        let (_plan, audit, rendered) = render_model_preview_sync(&model).expect("render svg");
        assert!(audit.residual_overlaps.is_empty());

        validate_svg_xml(&rendered.svg).expect("valid XML");
        assert!(rendered
            .svg
            .contains(r#"viewBox="0 0 3840 2160" width="3840" height="2160""#));

        let mut last_pos = 0usize;
        for layer in REQUIRED_LAYERS {
            let needle = format!("id=\"{layer}\"");
            let pos = rendered
                .svg
                .find(&needle)
                .unwrap_or_else(|| panic!("Missing layer {layer}"));
            assert!(
                pos >= last_pos,
                "Layer {layer} appeared out of strict order"
            );
            last_pos = pos;
        }

        // Golden PI Vision rule: zero active alarm colors baked into static background
        assert!(!rendered.svg.contains("#EE3124"));
        assert!(!rendered.svg.contains("#FF0000"));
        assert!(!rendered.svg.contains("#00FF00"));

        let dcs_inst_count = model
            .instruments
            .iter()
            .filter(|i| !i.is_local_gauge)
            .count();
        assert!(rendered.overlay_manifest.overlays.len() >= dcs_inst_count);
        assert_eq!(rendered.overlay_manifest.canvas_width, 3840);
        assert_eq!(rendered.overlay_manifest.canvas_height, 2160);
        assert_eq!(rendered.overlay_manifest.pi_vision_width, 3072);
        assert_eq!(rendered.overlay_manifest.pi_vision_height, 1806);
    }

    #[test]
    fn demo_process_rasterizes_exact_4k_and_3072x1806_pngs_jpgs_and_valid_zip() {
        let model = sample_process_pump_model();
        let (_plan, _audit, rendered) = render_model_preview_sync(&model).expect("render svg");
        let bundle = export_all_artifacts("P-101A", &rendered.svg, &rendered.overlay_manifest)
            .expect("export bundle");

        {
            let decoder = png::Decoder::new(Cursor::new(&bundle.png_4k_bytes));
            let mut reader = decoder.read_info().expect("decode 4K png");
            let info = reader.info();
            assert_eq!(info.width, 3840);
            assert_eq!(info.height, 2160);
            assert_eq!(info.color_type, png::ColorType::Rgb);
            assert_eq!(info.bit_depth, png::BitDepth::Eight);

            let mut buf = vec![0u8; reader.output_buffer_size()];
            reader.next_frame(&mut buf).expect("read 4K pixels");

            assert!(buf[0] >= 55 && buf[0] <= 80 && buf[1] >= 65 && buf[1] <= 90);
            let bl = ((2159 * 3840) as usize) * 3;
            assert_eq!((buf[bl], buf[bl + 1], buf[bl + 2]), (0xC0, 0xC0, 0xC0));
            let br = ((2159 * 3840 + 3839) as usize) * 3;
            assert_eq!((buf[br], buf[br + 1], buf[br + 2]), (0xC0, 0xC0, 0xC0));
        }

        {
            let decoder = png::Decoder::new(Cursor::new(&bundle.png_pivision_bytes));
            let mut reader = decoder.read_info().expect("decode 3072x1806 png");
            let info = reader.info();
            assert_eq!(info.width, 3072);
            assert_eq!(info.height, 1806);
            assert_eq!(info.color_type, png::ColorType::Rgb);

            let mut buf = vec![0u8; reader.output_buffer_size()];
            reader.next_frame(&mut buf).expect("read 3072 pixels");

            assert!(buf[0] >= 55 && buf[0] <= 80);
            let bm = ((1790 * 3072 + 1500) as usize) * 3;
            assert_eq!((buf[bm], buf[bm + 1], buf[bm + 2]), (0xC0, 0xC0, 0xC0));
            let br = ((1805 * 3072 + 3071) as usize) * 3;
            assert_eq!((buf[br], buf[br + 1], buf[br + 2]), (0xC0, 0xC0, 0xC0));
        }

        for (bytes, exp_w, exp_h) in [
            (&bundle.jpg_4k_bytes, 3840u32, 2160u32),
            (&bundle.jpg_pivision_bytes, 3072u32, 1806u32),
        ] {
            assert!(bytes.len() > 2048, "JPG payload unexpectedly small");
            assert_eq!(&bytes[..2], &[0xFF, 0xD8], "Missing JPEG SOI header");
            assert_eq!(
                &bytes[bytes.len() - 2..],
                &[0xFF, 0xD9],
                "Missing JPEG EOI footer"
            );
            let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Jpeg)
                .expect("decode valid JPEG");
            assert_eq!(img.width(), exp_w);
            assert_eq!(img.height(), exp_h);
        }

        let mut archive =
            zip::ZipArchive::new(Cursor::new(&bundle.zip_bytes)).expect("open zip archive");
        assert_eq!(archive.len(), 6);
        let mut names = Vec::new();
        for i in 0..archive.len() {
            let f = archive.by_index(i).expect("zip entry");
            assert!(f.size() > 0);
            names.push(f.name().expect("zip entry name").into_owned());
        }
        assert!(names.contains(&"P-101A_Experion_4K.svg".to_string()));
        assert!(names.contains(&"P-101A_Experion_4K.png".to_string()));
        assert!(names.contains(&"P-101A_Experion_3072x1806.png".to_string()));
        assert!(names.contains(&"P-101A_Experion_4K.jpg".to_string()));
        assert!(names.contains(&"P-101A_Experion_3072x1806.jpg".to_string()));
        assert!(names.contains(&"P-101A_overlay_map.json".to_string()));
    }

    #[test]
    fn stage1_watermark_stripping_and_tile_slicing_work() {
        let raw = "UNCONTROLLED WHEN PRINTED\n1000-PR01-PID-100-001\nREV A\nMODULE 1A\nPI-101\nXV-101\nP-101A\nAPI-610\n10-PAHH-1150A1-01";
        let (cleaned, hints) = stage1_ingest::parse_vector_text_hints(raw);
        assert_eq!(hints.watermarks_stripped, 1);
        assert!(!cleaned.contains("UNCONTROLLED"));
        assert_eq!(hints.doc_number.as_deref(), Some("1000-PR01-PID-100-001"));
        assert_eq!(hints.revision.as_deref(), Some("A"));
        assert_eq!(hints.module_code.as_deref(), Some("MODULE 1A"));
        assert!(hints.detected_tags.contains(&"PI-101".to_string()));
        assert!(hints.detected_tags.contains(&"P-101A".to_string()));
        assert!(hints
            .detected_tags
            .contains(&"10-PAHH-1150A1-01".to_string()));
        assert!(!hints.detected_tags.contains(&"API-610".to_string()));

        let img = image::DynamicImage::new_rgb8(800, 600);
        let tiles = stage1_ingest::slice_image_into_tiles(&img, None).expect("slice 8 tiles");
        assert_eq!(tiles.len(), 8);
        assert!(tiles.iter().all(|t| !t.png_bytes.is_empty()));
    }

    #[test]
    fn stage2_reconciler_deduplicates_and_classifies_pipes() {
        let mut p1 = sample_process_pump_model();
        let p2 = sample_process_pump_model();
        let expected_inst_count = p2.instruments.len();
        p1.instruments[0].tag = "vi–101a".to_string(); // unicode en-dash + lowercase

        let (merged, audit) = reconcile_and_validate_models(
            vec![(TileKind::TileTopLeft, p1), (TileKind::TileBotMid, p2)],
            &stage1_ingest::VectorMetadataHints::default(),
            "FALLBACK",
        );
        assert!(audit.deduplicated_entities > 0);
        assert_eq!(merged.instruments.len(), expected_inst_count);
        assert_eq!(
            classify_pipe_class("02-DC-A1-1010", "DC", ""),
            PipeClass::Drain
        );
        assert_eq!(
            classify_pipe_class("04-FL-A1-1005", "FL", ""),
            PipeClass::AuxReliefLube
        );
        assert_eq!(
            classify_pipe_class("10-PR-A1-1001", "PR", ""),
            PipeClass::MainProcess
        );
    }

    #[tokio::test]
    async fn async_pipeline_emits_progress_events() {
        let stages = Arc::new(std::sync::Mutex::new(Vec::new()));
        let stages_cb = stages.clone();
        let out = run_pipeline_from_model(
            sample_process_pump_model(),
            "P-101A".to_string(),
            move |p| {
                stages_cb.lock().unwrap().push(p.stage);
            },
        )
        .await
        .expect("async pipeline run");

        assert!(out.layout_audit.residual_overlaps.is_empty());
        assert!(!out.bundle.zip_bytes.is_empty());
        assert!(!out.bundle.jpg_4k_bytes.is_empty());
        assert!(!out.bundle.jpg_pivision_bytes.is_empty());
        let recorded = stages.lock().unwrap();
        assert!(recorded.contains(&PipelineStage::Layout));
        assert!(recorded.contains(&PipelineStage::CollisionCheck));
        assert!(recorded.contains(&PipelineStage::RenderSvg));
        assert!(recorded.contains(&PipelineStage::ExportPngZip));
    }

    #[test]
    fn stage5_renders_actual_gauge_prefix_and_sanitizes_connector_sheet_id() {
        let mut model = sample_process_pump_model();
        if let Some(g) = model.instruments.iter_mut().find(|i| i.is_local_gauge) {
            g.tag = "TG-104".to_string();
        }
        if let Some(c) = model.connectors.first_mut() {
            c.sheet_ref = "01 / A".to_string();
        }
        let (_plan, _audit, rendered) = render_model_preview_sync(&model).expect("render ok");
        assert!(rendered.svg.contains(">TG</text>"));
        assert!(rendered.svg.contains("id=\"conn-01___A-"));
        assert!(!rendered.svg.contains("id=\"conn-01 / A"));
    }

    #[test]
    fn demo_fic_signal_clears_fv_valve_body_and_chip() {
        let model = sample_process_pump_model();
        let (plan, audit, _rendered) = render_model_preview_sync(&model).expect("render ok");
        assert!(
            audit.residual_overlaps.is_empty(),
            "Residual overlaps: {:?}",
            audit.residual_overlaps
        );
        let sig = plan
            .signals
            .iter()
            .find(|s| s.from_tag == "FIC-103" && s.to_tag == "FV-103")
            .expect("FIC->FV signal present");
        let fv = plan
            .valves
            .iter()
            .find(|v| v.node.tag == "FV-103")
            .expect("FV-103 present");
        for win in sig.points.windows(2) {
            let dx = (win[0].0 - win[1].0).abs();
            let dy = (win[0].1 - win[1].1).abs();
            assert!(
                dx < 0.5 || dy < 0.5,
                "Non-orthogonal segment detected in FIC->FV signal: {:?}",
                sig.points
            );
            let seg_rect = Rect::new(
                win[0].0.min(win[1].0) - 2.0,
                win[0].1.min(win[1].1) - 2.0,
                dx.max(1.0) + 4.0,
                dy.max(1.0) + 4.0,
            );
            assert!(
                seg_rect.intersection_area(&fv.body_rect) < 1.0,
                "FIC->FV signal intersects FV body! pts={:?}",
                sig.points
            );
            if let Some(chip) = fv.chip_rect {
                assert!(
                    seg_rect.intersection_area(&chip) < 1.0,
                    "FIC->FV signal intersects FV chip! pts={:?}",
                    sig.points
                );
            }
        }
    }

    #[test]
    fn arbitrary_user_pid_uses_spatial_coords_and_has_zero_overlaps() {
        let mk = |tag: &str,
                  function: &str,
                  unit: &str,
                  desc: &str,
                  alarms: &[&str],
                  layer: &str,
                  x_norm: Option<f64>,
                  y_norm: Option<f64>| SimpleInstrumentInput {
            tag: tag.into(),
            function: function.into(),
            unit: unit.into(),
            description: desc.into(),
            alarms: alarms.iter().map(|s| (*s).to_string()).collect(),
            layer: layer.into(),
            x_norm,
            y_norm,
            ..Default::default()
        };
        let inputs = vec![
            mk(
                "10-K-101",
                "K",
                "",
                "GAS EXPORT COMPRESSOR",
                &[],
                "MAIN",
                Some(0.45),
                Some(0.5),
            ),
            mk(
                "10-E-102",
                "E",
                "",
                "DISCHARGE AFTERCOOLER",
                &[],
                "MAIN",
                Some(0.60),
                Some(0.35),
            ),
            mk(
                "10-XV-1001",
                "XV",
                "",
                "SUCTION ESD VALVE",
                &[],
                "SIS",
                Some(0.20),
                Some(0.55),
            ),
            mk(
                "10-NRV-1002",
                "NRV",
                "",
                "DISCHARGE CHECK VALVE",
                &[],
                "DISCHARGE",
                Some(0.70),
                Some(0.55),
            ),
            mk(
                "10-HV-1003",
                "HV",
                "",
                "ISOLATION VALVE LO",
                &[],
                "DISCHARGE",
                Some(0.82),
                Some(0.55),
            ),
            mk(
                "10-FCV-200",
                "FCV",
                "",
                "ANTI-SURGE RECYCLE VALVE",
                &[],
                "RECYCLE",
                Some(0.65),
                Some(0.25),
            ),
            mk(
                "10-FE-200",
                "FE",
                "",
                "ORIFICE PLATE",
                &[],
                "MAIN",
                Some(0.62),
                Some(0.55),
            ),
            mk(
                "10-FIC-200",
                "FIC",
                "Nm³/h",
                "ANTI-SURGE CONTROLLER",
                &["FAL", "FALL"],
                "DISCHARGE",
                Some(0.68),
                Some(0.45),
            ),
            mk(
                "10-PAHH-1150A1-01",
                "10-PAHH-1150A1-01",
                "barg",
                "DISCHARGE HI-HI PRESSURE TRIP",
                &[],
                "SIS",
                Some(0.75),
                Some(0.45),
            ),
            mk(
                "10-PT-1001",
                "PI-1001",
                "barg",
                "SUCTION PRESSURE",
                &["PAH", "PAL"],
                "PDF",
                Some(0.25),
                Some(0.50),
            ),
            mk(
                "10-TT-1002",
                "TI-1002",
                "°C",
                "SUCTION TEMP",
                &["TAH"],
                "PDF",
                Some(0.30),
                Some(0.52),
            ),
            mk(
                "10-PT-1003",
                "PI-1003",
                "barg",
                "DISCHARGE PRESSURE",
                &["PAH"],
                "PDF",
                Some(0.72),
                Some(0.50),
            ),
            mk(
                "10-TT-1004",
                "TI-1004",
                "°C",
                "DISCHARGE TEMP",
                &["TAH", "TAHH"],
                "PDF",
                Some(0.78),
                Some(0.50),
            ),
            mk(
                "10-VI-1005",
                "VI",
                "mm/s",
                "SHAFT VIBRATION",
                &["VAH", "VAHH"],
                "AUX",
                Some(0.20),
                Some(0.20),
            ),
            mk(
                "10-PG-1006",
                "PG",
                "barg",
                "LOCAL PRESSURE GAUGE",
                &[],
                "DISCHARGE",
                Some(0.55),
                Some(0.50),
            ),
            mk(
                "10-TG-1007",
                "TG",
                "°C",
                "LOCAL TEMP GAUGE",
                &[],
                "DISCHARGE",
                Some(0.58),
                Some(0.50),
            ),
            mk(
                "10-PSV-101",
                "PSV",
                "45 barg",
                "STAGE 1 RELIEF",
                &[],
                "FLARE",
                Some(0.45),
                Some(0.15),
            ),
            mk(
                "10-PSV-102",
                "PSV",
                "60 barg",
                "STAGE 2 RELIEF",
                &[],
                "FLARE",
                Some(0.55),
                Some(0.15),
            ),
        ];

        let model = model_from_simple_instruments(
            "UNIT 10 GAS COMPRESSION",
            Some("DWG-10-PID-001"),
            &inputs,
        );
        assert_eq!(model.metadata.primary_tag, "10-K-101");
        assert_eq!(model.metadata.module_code, "AREA 10");
        assert_eq!(model.equipment.len(), 2);
        assert_eq!(model.equipment[0].kind, EquipmentKind::Compressor);
        assert_eq!(model.equipment[1].kind, EquipmentKind::HeatExchanger);
        assert!(
            model
                .control_signals
                .iter()
                .any(|s| s.from_tag == "10-FIC-200" && s.to_tag == "10-FCV-200"),
            "Area-prefixed FIC->FCV control signal must link automatically"
        );
        // Verify transmitter footer never repeats long full tag, infers PAHH alarm, and NEVER fabricates PSD from HH alone (SEG-P01)
        let pahh = model
            .instruments
            .iter()
            .find(|i| i.tag == "10-PAHH-1150A1-01")
            .expect("PAHH tag present");
        assert!(
            !pahh.is_psd && !pahh.effective_safety().is_confirmed_shutdown(),
            "SEG-P01: PAHH alarm alone must NOT silently mark instrument as confirmed PSD"
        );
        assert_eq!(pahh.transmitter_tag, None);
        assert_eq!(pahh.alarms, vec!["PAHH".to_string()]);

        let (_plan, audit, rendered) = render_model_preview_sync(&model).expect("render ok");
        assert!(
            audit.residual_overlaps.is_empty(),
            "Expected zero residual overlaps on arbitrary user P&ID, got: {:?}",
            audit.residual_overlaps
        );
        assert!(rendered.svg.len() <= MAX_PI_VISION_SVG_BYTES);
        assert!(!rendered.svg.contains(">OPEN / CLS</text>"));
        assert!(!rendered.svg.contains(">% OP</text>"));
    }

    #[test]
    fn clean_pid_display_title_strips_boilerplate_and_labels() {
        assert_eq!(
            clean_pid_display_title("TITLE: PIPING AND INSTRUMENTATION DIAGRAM 10 AI LI LING"),
            "10 AI LI LING"
        );
        assert_eq!(
            clean_pid_display_title("PIPING & INSTRUMENTATION DIAGRAM - FUEL GAS SCRUBBER"),
            "FUEL GAS SCRUBBER"
        );
        assert_eq!(
            clean_pid_display_title(
                "DRAWING TITLE: DIAGRAMA DE TUBULAÇÃO E INSTRUMENTAÇÃO - SISTEMA DE DRENAGEM"
            ),
            "SISTEMA DE DRENAGEM"
        );
        assert_eq!(
            clean_pid_display_title("P&ID - PRODUCED WATER TREATMENT"),
            "PRODUCED WATER TREATMENT"
        );
        assert_eq!(
            clean_pid_display_title("PIPING AND INSTRUMENTATION DIAGRAM"),
            ""
        );
    }

    #[test]
    fn svg_suppresses_duplicate_card_tags_cleans_header_and_clears_psv_caption_from_flare_pipe() {
        let mut model = sample_process_pump_model();
        model.metadata.title =
            "TITLE: PIPING AND INSTRUMENTATION DIAGRAM 10 AI LI LING".to_string();
        model.instruments.push(InstrumentNode {
            tag: "TI-1161-05".to_string(),
            transmitter_tag: Some("TI-1161-05".to_string()),
            unit: "degC".to_string(),
            alarms: vec![],
            alarm_limits: None,
            is_psd: false,
            safety: None,
            is_local_gauge: false,
            detail_note: None,
            linked_to: None,
            attached_to: AttachmentRef::MainSuction,
            controls_valve: None,
        });
        model.instruments.push(InstrumentNode {
            tag: "TIT-1161-10".to_string(),
            transmitter_tag: Some("TI-1161-10".to_string()),
            unit: "degC".to_string(),
            alarms: vec![],
            alarm_limits: None,
            is_psd: false,
            safety: None,
            is_local_gauge: false,
            detail_note: None,
            linked_to: None,
            attached_to: AttachmentRef::MainSuction,
            controls_valve: None,
        });
        model.instruments.push(InstrumentNode {
            tag: "PI-701".to_string(),
            transmitter_tag: Some("PIT-701-REV".to_string()),
            unit: "barg".to_string(),
            alarms: vec![],
            alarm_limits: None,
            is_psd: false,
            safety: None,
            is_local_gauge: false,
            detail_note: None,
            linked_to: None,
            attached_to: AttachmentRef::MainDischarge,
            controls_valve: None,
        });
        // Add a PSV with pending setpoint on the flare line to verify caption clears Y_FLARE
        model.valves.push(ValveNode {
            tag: "PSV-3711-11A".to_string(),
            kind: ValveKind::PressureSafetyAngle {
                setpoint: String::new(),
                setting: None,
                note: None,
            },
            line_ref: "RELIEF HEADER".to_string(),
            lane_hint: LaneHint::Flare,
            order: 99,
            normal_state: None,
            spec_break: None,
            safety: None,
        });

        let (plan, _audit, rendered) = render_model_preview_sync(&model).expect("render ok");

        // Header must omit boilerplate phrase
        assert!(
            !rendered.svg.contains("PIPING AND INSTRUMENTATION DIAGRAM"),
            "SVG header must not contain P&ID boilerplate"
        );
        assert!(rendered.svg.contains(">10 AI LI LING</text>"));

        // TI-1161-05 must appear once (header only, not duplicated in footer)
        assert_eq!(
            rendered.svg.matches(">TI-1161-05</text>").count(),
            1,
            "TI-1161-05 must not be duplicated in card footer"
        );
        // TIT-1161-10 must not repeat redundant TI-1161-10 in card footer
        assert_eq!(rendered.svg.matches(">TIT-1161-10</text>").count(), 1);
        assert_eq!(
            rendered.svg.matches(">TI-1161-10</text>").count(),
            0,
            "TIT-1161-10 footer must suppress redundant TI-1161-10"
        );
        // Distinct custom transmitter tag on PI-701 is still preserved
        assert!(rendered.svg.contains(">PIT-701-REV</text>"));

        // PSV tag sits cleanly above Y_FLARE and "SET PEND." caption sits cleanly below Y_FLARE (215)
        let psv = plan
            .valves
            .iter()
            .find(|v| v.node.tag == "PSV-3711-11A")
            .expect("PSV-3711-11A placed");
        assert!(
            psv.label_y <= stage3_layout::Y_FLARE - 10.0,
            "PSV tag baseline ({}) must clear Y_FLARE ({})",
            psv.label_y,
            stage3_layout::Y_FLARE
        );
        let caption_y = psv.label_y + 34.0;
        assert!(
            caption_y >= stage3_layout::Y_FLARE + 20.0,
            "PSV caption baseline ({caption_y}) must sit cleanly below Y_FLARE ({})",
            stage3_layout::Y_FLARE
        );
        assert!(rendered.svg.contains(">SET PEND.</text>"));
    }

    #[test]
    fn multi_row_suction_preserves_discharge_left_process_line_taps() {
        let mut inputs = Vec::new();
        inputs.push(SimpleInstrumentInput {
            tag: "P-101".to_string(),
            description: "CENTRIFUGAL PUMP".to_string(),
            x_norm: Some(0.48),
            y_norm: Some(0.50),
            ..Default::default()
        });
        // 8 suction instruments force multi-row suction placement below Y_MAIN
        for i in 1..=8 {
            inputs.push(SimpleInstrumentInput {
                tag: format!("PI-10{i}"),
                unit: "barg".to_string(),
                attached_to: Some(AttachmentRef::MainSuction),
                x_norm: Some(0.15 + (i as f64) * 0.03),
                y_norm: Some(0.50),
                ..Default::default()
            });
        }
        // 2 discharge instruments (placed in g_discharge_left) must retain Y_MAIN tap connections
        for i in 1..=2 {
            inputs.push(SimpleInstrumentInput {
                tag: format!("TI-20{i}"),
                unit: "degC".to_string(),
                attached_to: Some(AttachmentRef::MainDischarge),
                x_norm: Some(0.62 + (i as f64) * 0.05),
                y_norm: Some(0.50),
                ..Default::default()
            });
        }
        let model = model_from_simple_instruments("MULTI ROW SUCTION TEST", None, &inputs);
        let (plan, _audit, _rendered) = render_model_preview_sync(&model).expect("render ok");
        for tag in ["TI-201", "TI-202"] {
            let inst = plan
                .instruments
                .iter()
                .find(|p| p.node.tag == tag)
                .expect("discharge instrument placed");
            assert!(
                !inst.tap_points.is_empty(),
                "discharge-left instrument {tag} must keep its process line tap connection"
            );
            assert!(
                plan.signals
                    .iter()
                    .any(|s| s.from_tag == tag && s.to_tag == "PROCESS_LINE"),
                "discharge-left instrument {tag} must have a routed PROCESS_LINE signal"
            );
        }
    }

    #[test]
    fn confirmed_psd_and_esd_route_interlock_signals_and_render_l_ll_h_hh_alarms() {
        let psd_confirmed = SafetyClassification::confirmed(
            vec![SafetyFunction::Psd],
            SafetyProvenance::ManualReview,
        );
        let esd_confirmed = SafetyClassification::confirmed(
            vec![SafetyFunction::Esd],
            SafetyProvenance::ManualReview,
        );
        let inputs = vec![
            SimpleInstrumentInput {
                tag: "P-1161".into(),
                description: "PROCESS PUMP".into(),
                x_norm: Some(0.48),
                y_norm: Some(0.50),
                ..Default::default()
            },
            SimpleInstrumentInput {
                tag: "PIT-1161-15".into(),
                unit: "barg".into(),
                alarm_limits: Some(StructuredAlarmLimits {
                    ll: Some(StructuredAlarmLimit::Value(1.5)),
                    l: Some(StructuredAlarmLimit::Value(3.0)),
                    h: Some(StructuredAlarmLimit::Value(12.0)),
                    hh: Some(StructuredAlarmLimit::Value(15.0)),
                    unit: "barg".into(),
                    origin: "pdf".into(),
                }),
                safety: Some(psd_confirmed.clone()),
                x_norm: Some(0.28),
                y_norm: Some(0.45),
                ..Default::default()
            },
            SimpleInstrumentInput {
                tag: "SDV-1161-15".into(),
                safety: Some(psd_confirmed),
                x_norm: Some(0.32),
                y_norm: Some(0.50),
                ..Default::default()
            },
            SimpleInstrumentInput {
                tag: "PSHH-1161-20".into(),
                unit: "barg".into(),
                safety: Some(esd_confirmed.clone()),
                x_norm: Some(0.68),
                y_norm: Some(0.45),
                ..Default::default()
            },
            SimpleInstrumentInput {
                tag: "ESDV-1161-20".into(),
                safety: Some(esd_confirmed),
                x_norm: Some(0.72),
                y_norm: Some(0.50),
                ..Default::default()
            },
        ];

        let model = model_from_simple_instruments("SAFETY & ALARMS TEST", None, &inputs);
        assert!(
            model
                .control_signals
                .iter()
                .any(|s| s.from_tag == "PIT-1161-15" && s.to_tag == "SDV-1161-15" && s.is_psd),
            "confirmed PSD loop PIT-1161-15 -> SDV-1161-15 must link automatically"
        );
        assert!(
            model
                .control_signals
                .iter()
                .any(|s| s.from_tag == "PSHH-1161-20" && s.to_tag == "ESDV-1161-20" && s.is_psd),
            "confirmed ESD loop PSHH-1161-20 -> ESDV-1161-20 must link automatically"
        );
        let pshh = model
            .instruments
            .iter()
            .find(|i| i.tag == "PSHH-1161-20")
            .expect("PSHH-1161-20");
        assert_eq!(pshh.alarms, vec!["PSHH".to_string()]);

        let (_plan, _audit, rendered) = render_model_preview_sync(&model).expect("render ok");
        assert!(rendered.svg.contains(r#"data-safety-badge="PSD""#));
        assert!(rendered.svg.contains(r#"data-safety-badge="ESD""#));
        assert!(rendered.svg.contains(r#"data-signal-safety="psd""#));
        assert!(rendered.svg.contains(r#"data-signal-safety="esd""#));
        assert!(
            rendered.svg.contains("PALL:1.5/PAL:3/PAH:12/PAHH:15")
                || rendered.svg.contains("LL:1.5/L:3/H:12/HH:15"),
            "all 4 L/LL/H/HH alarm setpoints must appear in the rendered SVG card footer"
        );
    }
}
