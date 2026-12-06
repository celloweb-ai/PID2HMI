//! 6-Stage End-to-End P&ID (PDF) → Honeywell Experion PKS 4K SVG & Lossless PNG / PI Vision Pipeline.
//!
//! Architecture:
//! 1. [`stage1_ingest`] — PDFium high-resolution rendering (`>= 5600 px`) + 8 overlapping tiles + vector text hints
//! 2. [`stage2_extract`] — Parallel VLM structured JSON extraction + canonical deduplication + topology validation
//! 3. [`stage3_layout`] — 4K ISA-101 spatial normalization (`3840 × 2160`, canonical Y-lanes, 90° Manhattan routing)
//! 4. [`stage4_collision`] — Deterministic bounding-box collision solver (up to 8 iterations, `LayoutAudit`)
//! 5. [`stage5_svg`] — 9-layer Experion PKS SVG generator with 2.5D metallic gradients, XML validation & `OverlayManifest`
//! 6. [`stage6_export`] — Pure-Rust `resvg`/`tiny-skia` lossless RGB8 PNG (`3840×2160` & `3072×1806`) + level-9 ZIP

pub mod ir;
pub mod stage1_ingest;
pub mod stage2_extract;
pub mod stage3_layout;
pub mod stage4_collision;
pub mod stage5_svg;
pub mod stage6_export;

pub use ir::{
    classify_pipe_class, model_from_simple_instruments, normalize_tag_canonical,
    sample_pbe_1210b_model, DisplayMetadata, EquipmentKind, EquipmentNode, FlowElementNode,
    HmiModel, InstrumentNode, LaneHint, NavPackageNode, OffPageConnector, PipeClass, PipeEdge,
    SignalEdge, SimpleInstrumentInput, ValveKind, ValveNode, ZoneHint, PBE_1210B_FIXTURE_JSON,
};
pub use stage1_ingest::{ingest_pid_file, IngestConfig, IngestError, IngestResult, TileKind};
pub use stage2_extract::{
    extract_from_ingest_with_vlm, extract_offline_from_ingest, reconcile_and_validate_models,
    ExtractError, ExtractionAudit, VlmConfig,
};
pub use stage3_layout::{compute_layout, LayoutPlan, Rect};
pub use stage4_collision::{resolve_collisions, LayoutAudit, OverlapWarning};
pub use stage5_svg::{
    render_experion_4k_svg, validate_svg_xml, OverlayBox, OverlayKind, OverlayManifest, SvgError,
    SvgRenderOutput, REQUIRED_LAYERS,
};
pub use stage6_export::{
    export_all_artifacts, parse_svg_tree, rasterize_4k_png, rasterize_pivision_3072_png,
    sanitize_stem, ExportBundle, ExportError, PNG_4K_HEIGHT, PNG_4K_WIDTH, PNG_PIVISION_HEIGHT,
    PNG_PIVISION_WIDTH,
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
}

#[derive(Debug, Clone)]
pub struct PipelineRunOutput {
    pub model: HmiModel,
    pub extraction_audit: ExtractionAudit,
    pub layout_audit: LayoutAudit,
    pub svg: String,
    pub overlay_manifest: OverlayManifest,
    pub bundle: ExportBundle,
}

/// Runs Stages 3 → 4 → 5 synchronously (fast, pure deterministic geometry + SVG + XML check).
/// Ideal for live interactive 4K SVG preview without paying the PNG rasterization cost.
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
            percent: 25,
            message: format!(
                "Stage 3/6: Normalizing 4K ISA-101 layout ({} instruments, {} valves)...",
                model.instruments.len(),
                model.valves.len()
            ),
        });
        let mut plan = compute_layout(&model);

        cb_bg(PipelineProgress {
            stage: PipelineStage::CollisionCheck,
            percent: 45,
            message: "Stage 4/6: Running deterministic bounding-box collision solver...".into(),
        });
        let layout_audit = resolve_collisions(&mut plan);

        cb_bg(PipelineProgress {
            stage: PipelineStage::RenderSvg,
            percent: 62,
            message: format!(
                "Stage 5/6: Generating 9-layer Experion PKS 4K SVG (residual overlaps: {})...",
                layout_audit.residual_overlaps.len()
            ),
        });
        let rendered = render_experion_4k_svg(&plan)?;

        cb_bg(PipelineProgress {
            stage: PipelineStage::ExportPngZip,
            percent: 82,
            message:
                "Stage 6/6: Rasterizing 4K & 3072×1806 lossless PNGs (resvg) and packing ZIP..."
                    .into(),
        });
        let bundle = export_all_artifacts(&stem, &rendered.svg, &rendered.overlay_manifest)?;

        cb_bg(PipelineProgress {
            stage: PipelineStage::ExportPngZip,
            percent: 100,
            message: format!(
                "Done! Generated {}, {}, {} and {}.",
                bundle.svg_filename,
                bundle.png_4k_filename,
                bundle.png_pivision_filename,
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
        percent: 25,
        message: format!("Stage 2/6: {}", ingest.diagnostic),
    });

    let (model, extraction_audit) = if let Some(cfg) = vlm_cfg {
        extract_from_ingest_with_vlm(&ingest, &cfg, &fallback_title).await?
    } else {
        extract_offline_from_ingest(&ingest, &fallback_title)
    };

    let stem = if !model.metadata.primary_tag.trim().is_empty() {
        model.metadata.primary_tag.clone()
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

/// Convenience helper generating the 4K Experion PKS SVG for the ground-truth `PBE-1210B`
/// (`4103-MI20-90DP-1211-001 Rev AB`) P&ID model.
pub fn generate_pbe1210b_experion_4k_svg() -> String {
    let model = sample_pbe_1210b_model();
    let (_plan, _audit, rendered) =
        render_model_preview_sync(&model).expect("PBE-1210B SVG generation must succeed");
    rendered.svg
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn test_pbe1210b_svg_matches_real_pid_ground_truth() {
        let svg = generate_pbe1210b_experion_4k_svg();

        // Proibir terminantemente qualquer resquício do fixture alucinado antigo
        for forbidden in [
            "350 m",
            "345 bar",
            "4200 kW",
            "PLAN 53B",
            "PSV-1211-01",
            "HP FLARE",
            "XV-1211-01B",
            "XV-1211-04B",
            "XV-1211-12B",
            "SPS-1210B",
            "SEAL FLUSH OIL",
            "PI-1211-14",
            "SH 1212",
        ] {
            assert!(
                !svg.contains(forbidden),
                "Mock antigo encontrado no SVG: {forbidden}"
            );
        }

        // Exigir presença obrigatória dos dados reais do P&ID 4103-MI20-90DP-1211-001 Rev AB
        for required in [
            "484 m",
            "270.8 bar",
            "5553.2 kW",
            "API 610 S-6",
            "PSV-1211-04",
            "14.9 barg",
            "LP FLARE",
            "3011",
            "SPS-121103A/B",
            "XV-1211-01",
            "XV-1211-13",
            "XV-1211-28",
            "FV-1211-11A",
            "FE-1211-11",
            "FIC-1211-11A",
            "FI-1211-11B",
            "PDI-1211-02",
            "PI-1211-05",
            "TI-1211-15",
            "TI-1211-12",
            "PI-1211-07",
            "PG-1211-09",
            "PI-1211-10",
            "ZZZ-1211B",
            "ZZZ-1210B",
            "8P-CP-6250A",
            "VAHH-1210B-99",
            "TAHH-1210B-99",
            "XY-1210B-99",
            "CARGO OIL TANK",
            "3403",
            "3414",
        ] {
            assert!(
                svg.contains(required),
                "Tag/dado real ausente no SVG: {required}"
            );
        }
    }

    #[test]
    fn golden_pbe_1210b_layout_and_collision_has_zero_overlaps() {
        let model = sample_pbe_1210b_model();
        assert_eq!(model.metadata.primary_tag, "PBE-1210B");
        assert!(model.connectors.len() >= 7);
        assert!(model.instruments.len() >= 10);
        assert!(model.valves.len() >= 14);

        let mut plan = compute_layout(&model);
        let audit = resolve_collisions(&mut plan);

        assert!(
            audit.residual_overlaps.is_empty(),
            "Expected zero residual overlaps on PBE-1210B real fixture, got: {:?}",
            audit.residual_overlaps
        );

        // Verify PSV-1211-04 label sits to the right (cx + 28, start)
        let psv = plan
            .valves
            .iter()
            .find(|v| v.node.tag == "PSV-1211-04")
            .expect("PSV-1211-04 present");
        assert_eq!(psv.label_anchor, "start");
        assert!(psv.label_x >= psv.cx + 28.0);

        // Verify Bug 1 fix: PDI-1211-02 has dual impulse taps (upstream + downstream of SPS-121103A/B)
        let pdi = plan
            .instruments
            .iter()
            .find(|i| i.node.tag == "PDI-1211-02")
            .expect("PDI-1211-02 present");
        assert_eq!(
            pdi.tap_points.len(),
            2,
            "PDI-1211-02 must have dual impulse taps"
        );
        assert!(pdi.tap_points[0].0 < pdi.tap_points[1].0);

        // Verify Bug 4 fix: Drain 3 vertical x < Drain 2 vertical x (zero "X" crossing below pump)
        let d2 = plan
            .pipes
            .iter()
            .find(|p| p.id == "pipe-drain-2")
            .expect("drain-2");
        let d3 = plan
            .pipes
            .iter()
            .find(|p| p.id == "pipe-drain-3")
            .expect("drain-3");
        let x_baseplate = d2.points[1].0;
        let x_casing = d3.points[1].0;
        assert!(
            x_casing < x_baseplate,
            "Casing drain drop ({x_casing}) must sit strictly left of baseplate drain drop ({x_baseplate})"
        );

        // Verify Motor vs MCC/PSD lateral boxes clearance >= 35px
        let pump = plan
            .equipment
            .iter()
            .find(|e| e.node.tag == "PBE-1210B")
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
    fn golden_pbe_1210b_svg_is_valid_xml_with_all_9_layers_and_no_active_alarm_colors() {
        let model = sample_pbe_1210b_model();
        let (_plan, audit, rendered) = render_model_preview_sync(&model).expect("render svg");
        assert!(audit.residual_overlaps.is_empty());

        validate_svg_xml(&rendered.svg).expect("valid XML");
        assert!(rendered
            .svg
            .contains(r#"viewBox="0 0 3840 2160" width="3840" height="2160""#));

        // Verify strict layer ordering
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

        // Verify OverlayManifest populated for all non-local instruments + actuated valve chips + package chips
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
    fn golden_pbe_1210b_rasterizes_exact_4k_and_3072x1806_pngs_and_valid_zip() {
        let model = sample_pbe_1210b_model();
        let (_plan, _audit, rendered) = render_model_preview_sync(&model).expect("render svg");
        let bundle = export_all_artifacts("PBE-1210B", &rendered.svg, &rendered.overlay_manifest)
            .expect("export bundle");

        // 1. Decode 4K PNG and verify dimensions, RGB8, top header gradient & bottom #C0C0C0 corners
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

        // 2. Decode 3072x1806 PI Vision PNG and verify exact dimensions + 78px bottom #C0C0C0 pad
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

        // 3. Verify ZIP archive integrity and exact 4 expected filenames
        let mut archive =
            zip::ZipArchive::new(Cursor::new(&bundle.zip_bytes)).expect("open zip archive");
        assert_eq!(archive.len(), 4);
        let mut names = Vec::new();
        for i in 0..archive.len() {
            let f = archive.by_index(i).expect("zip entry");
            assert!(f.size() > 0);
            names.push(f.name().to_string());
        }
        assert!(names.contains(&"PBE-1210B_Experion_4K.svg".to_string()));
        assert!(names.contains(&"PBE-1210B_Experion_4K.png".to_string()));
        assert!(names.contains(&"PBE-1210B_Experion_3072x1806.png".to_string()));
        assert!(names.contains(&"PBE-1210B_overlay_map.json".to_string()));
    }

    #[test]
    fn stage1_watermark_stripping_and_tile_slicing_work() {
        let raw = "UNCONTROLLED WHEN PRINTED\n4103-MI20-90DP-1211-001\nREV AB\nMODULE 2P\nPI-1211-05\nXV-1211-01";
        let (cleaned, hints) = stage1_ingest::parse_vector_text_hints(raw);
        assert_eq!(hints.watermarks_stripped, 1);
        assert!(!cleaned.contains("UNCONTROLLED"));
        assert_eq!(hints.doc_number.as_deref(), Some("4103-MI20-90DP-1211-001"));
        assert_eq!(hints.revision.as_deref(), Some("AB"));
        assert_eq!(hints.module_code.as_deref(), Some("MODULE 2P"));
        assert!(hints.detected_tags.contains(&"PI-1211-05".to_string()));

        let img = image::DynamicImage::new_rgb8(800, 600);
        let tiles = stage1_ingest::slice_image_into_tiles(&img, None).expect("slice 8 tiles");
        assert_eq!(tiles.len(), 8);
        assert!(tiles.iter().all(|t| !t.png_bytes.is_empty()));
    }

    #[test]
    fn stage2_reconciler_deduplicates_and_classifies_pipes() {
        let mut p1 = sample_pbe_1210b_model();
        let p2 = sample_pbe_1210b_model();
        let expected_inst_count = p2.instruments.len();
        p1.instruments[0].tag = "pdi–1211–02".to_string(); // unicode en-dash + lowercase

        let (merged, audit) = reconcile_and_validate_models(
            vec![(TileKind::TileTopLeft, p1), (TileKind::TileBotMid, p2)],
            &stage1_ingest::VectorMetadataHints::default(),
            "FALLBACK",
        );
        assert!(audit.deduplicated_entities > 0);
        assert_eq!(merged.instruments.len(), expected_inst_count);
        assert_eq!(
            classify_pipe_class("02-DC-G2N-121128", "DC", ""),
            PipeClass::Drain
        );
        assert_eq!(
            classify_pipe_class("10-FL-A2N-121107", "FL", ""),
            PipeClass::AuxReliefLube
        );
        assert_eq!(
            classify_pipe_class("12-PO-A2-120101-6H1", "PO", ""),
            PipeClass::MainProcess
        );
    }

    #[tokio::test]
    async fn async_pipeline_emits_progress_events() {
        let stages = Arc::new(std::sync::Mutex::new(Vec::new()));
        let stages_cb = stages.clone();
        let out = run_pipeline_from_model(
            sample_pbe_1210b_model(),
            "PBE-1210B".to_string(),
            move |p| {
                stages_cb.lock().unwrap().push(p.stage);
            },
        )
        .await
        .expect("async pipeline run");

        assert!(out.layout_audit.residual_overlaps.is_empty());
        assert!(!out.bundle.zip_bytes.is_empty());
        let recorded = stages.lock().unwrap();
        assert!(recorded.contains(&PipelineStage::Layout));
        assert!(recorded.contains(&PipelineStage::CollisionCheck));
        assert!(recorded.contains(&PipelineStage::RenderSvg));
        assert!(recorded.contains(&PipelineStage::ExportPngZip));
    }

    #[test]
    fn stage5_renders_actual_gauge_prefix_and_sanitizes_connector_sheet_id() {
        let mut model = sample_pbe_1210b_model();
        if let Some(g) = model.instruments.iter_mut().find(|i| i.is_local_gauge) {
            g.tag = "TG-1211-09".to_string();
        }
        if let Some(c) = model.connectors.first_mut() {
            c.sheet_ref = "01 / A".to_string();
        }
        let (_plan, _audit, rendered) = render_model_preview_sync(&model).expect("render ok");
        assert!(rendered.svg.contains(">TG</text>"));
        assert!(rendered.svg.contains("id=\"conn-01___A-"));
        assert!(!rendered.svg.contains("id=\"conn-01 / A"));
    }
}
