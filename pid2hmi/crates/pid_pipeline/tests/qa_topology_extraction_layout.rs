//! Comprehensive Traceable QA Suite for `pid_pipeline`:
//! - Phase 3: Topology & Reconciliation (`TOP-01..TOP-08`)
//! - Phase 4: Mock VLM Extraction & Partial Failures (`EXT-01..EXT-06`)
//! - Phase 7: Empty PI Vision PV/Status Boxes (`BOX-01..BOX-10`)
//! - Phase 8: Layout, Dense Drawings, Scale & Visual Fidelity (`VIS-01..VIS-06`)
//! - Phase 10: VLM Security & Error Redaction (`SEG-01`, `SEG-04..SEG-06`)
//! - Phase 11: Client Neutrality Across All Distributed Content (`NEU-01..NEU-04`)

use base64::Engine as _;
use pid_pipeline::stage1_ingest::{RenderedTile, VectorMetadataHints};
use pid_pipeline::{
    compute_layout, export_all_artifacts, extract_from_ingest_with_vlm,
    extract_offline_from_ingest, model_from_simple_instruments, parse_svg_tree, rasterize_4k_png,
    rasterize_pivision_3072_png, reconcile_and_validate_models, render_experion_4k_svg,
    resolve_collisions, sanitize_error_text, sanitize_url_for_log, validate_svg_xml,
    validate_vlm_endpoint, ExtractError, HmiModel, IngestResult, OverlayKind,
    SimpleInstrumentInput, TileKind, TopologyConfidence, VlmConfig, MAX_PI_VISION_SVG_BYTES,
    PNG_4K_HEIGHT, PNG_4K_WIDTH, PNG_PIVISION_HEIGHT, PNG_PIVISION_WIDTH, REQUIRED_LAYERS,
};
use std::collections::{BTreeSet, HashSet};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn fixture_path(rel: &str) -> PathBuf {
    repo_root().join("tests/fixtures").join(rel)
}

fn load_model_fixture(rel: &str) -> HmiModel {
    let raw = std::fs::read_to_string(fixture_path(rel))
        .unwrap_or_else(|e| panic!("failed to read fixture {rel}: {e}"));
    serde_json::from_str(&raw).unwrap_or_else(|e| panic!("failed to parse fixture {rel}: {e}"))
}

fn load_json_fixture(rel: &str) -> serde_json::Value {
    let raw = std::fs::read_to_string(fixture_path(rel))
        .unwrap_or_else(|e| panic!("failed to read fixture {rel}: {e}"));
    serde_json::from_str(&raw).unwrap_or_else(|e| panic!("failed to parse JSON {rel}: {e}"))
}

/// Minimal valid 1×1 PNG bytes for synthetic mock VLM tiles (never sends real P&IDs).
fn tiny_png_bytes() -> Vec<u8> {
    let img = image::RgbImage::from_pixel(2, 2, image::Rgb([192, 192, 192]));
    let mut out = Vec::new();
    let mut cur = std::io::Cursor::new(&mut out);
    image::DynamicImage::ImageRgb8(img)
        .write_to(&mut cur, image::ImageFormat::Png)
        .expect("encode tiny png");
    out
}

fn synthetic_ingest_with_tiles(kinds: &[TileKind]) -> IngestResult {
    let png = tiny_png_bytes();
    let tiles = kinds
        .iter()
        .map(|&kind| RenderedTile {
            kind,
            width_px: 2,
            height_px: 2,
            normalized_bounds: kind.normalized_bounds(),
            png_bytes: png.clone(),
            saved_path: None,
        })
        .collect();
    IngestResult {
        page_width_pt: 2384.0,
        page_height_pt: 1684.0,
        master_width_px: 5600,
        master_height_px: 3960,
        used_pdfium: false,
        diagnostic: "synthetic mock ingest".to_string(),
        cleaned_text: "PID-QA-M08 P-801A PI-801 TI-802".to_string(),
        hints: VectorMetadataHints {
            doc_number: Some("PID-QA-M08".to_string()),
            revision: Some("A".to_string()),
            module_code: Some("UNIT 800".to_string()),
            title: Some("MOCK VLM PROCESS".to_string()),
            detected_tags: vec!["P-801A".into(), "PI-801".into(), "TI-802".into()],
            detected_tag_coords: Default::default(),
            watermarks_stripped: 0,
        },
        tiles,
    }
}

/// Local loopback HTTP mock VLM server (strictly 127.0.0.1, zero external calls).
struct LocalMockVlmServer {
    endpoint_url: String,
    request_count: Arc<AtomicUsize>,
    _handle: thread::JoinHandle<()>,
}

fn spawn_local_mock_vlm<F>(expected_requests: usize, responder: F) -> LocalMockVlmServer
where
    F: Fn(&str, usize) -> (u16, String, u64) + Send + Sync + 'static,
{
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind 127.0.0.1 ephemeral port");
    let addr = listener.local_addr().expect("local addr");
    let counter = Arc::new(AtomicUsize::new(0));
    let counter_clone = Arc::clone(&counter);
    let responder = Arc::new(responder);

    let handle = thread::spawn(move || {
        for _ in 0..expected_requests {
            let Ok((mut stream, _)) = listener.accept() else {
                break;
            };
            let idx = counter_clone.fetch_add(1, Ordering::SeqCst);
            let resp_fn = Arc::clone(&responder);
            thread::spawn(move || {
                let mut buf = Vec::new();
                let mut chunk = [0u8; 4096];
                let mut content_len: Option<usize> = None;
                let mut header_end: Option<usize> = None;
                loop {
                    match stream.read(&mut chunk) {
                        Ok(0) => break,
                        Ok(n) => {
                            buf.extend_from_slice(&chunk[..n]);
                            if header_end.is_none() {
                                if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                                    header_end = Some(pos + 4);
                                    let hdrs = String::from_utf8_lossy(&buf[..pos]);
                                    for line in hdrs.lines() {
                                        if let Some((k, v)) = line.split_once(':') {
                                            if k.trim().eq_ignore_ascii_case("content-length") {
                                                content_len = v.trim().parse::<usize>().ok();
                                            }
                                        }
                                    }
                                }
                            }
                            if let (Some(he), Some(cl)) = (header_end, content_len) {
                                if buf.len() >= he + cl {
                                    break;
                                }
                            }
                        }
                        Err(_) => break,
                    }
                }
                let req_text = String::from_utf8_lossy(&buf).to_string();
                let (status, body, delay_ms) = resp_fn(&req_text, idx);
                if delay_ms > 0 {
                    thread::sleep(std::time::Duration::from_millis(delay_ms));
                }
                let reason = match status {
                    200 => "OK",
                    500 => "Internal Server Error",
                    503 => "Service Unavailable",
                    _ => "Error",
                };
                let resp = format!(
                    "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.flush();
            });
        }
    });

    LocalMockVlmServer {
        endpoint_url: format!("http://127.0.0.1:{}/v1/chat/completions", addr.port()),
        request_count: counter,
        _handle: handle,
    }
}

fn wrap_openai_chat_content(model_json: &serde_json::Value) -> String {
    serde_json::json!({
        "choices": [{
            "message": {
                "content": model_json.to_string()
            }
        }]
    })
    .to_string()
}

// ============================================================================
// PHASE 3 — TOPOLOGY TESTS (TOP-01..TOP-08)
// ============================================================================

fn reconcile_models(models: Vec<HmiModel>) -> (HmiModel, pid_pipeline::ExtractionAudit) {
    let hints = VectorMetadataHints::default();
    let tagged: Vec<(TileKind, HmiModel)> = models
        .into_iter()
        .enumerate()
        .map(|(i, m)| (TileKind::ALL[i % TileKind::ALL.len()], m))
        .collect();
    reconcile_and_validate_models(tagged, &hints, "FALLBACK")
}

#[test]
fn top_01_multi_segment_same_line_preserves_all_legitimate_segments() {
    let m02 = load_model_fixture("process/M02_branches.json");
    let expected = load_json_fixture("expected/M02_expected.json");
    let expected_count = expected["expected_pipe_count_after_reconcile"]
        .as_u64()
        .unwrap() as usize;
    let (reconciled, audit) = reconcile_models(vec![m02]);
    assert_eq!(
        reconciled.pipes.len(),
        expected_count,
        "TOP-01: all 5 segments sharing line_number 8\"-HC-30101-B2 must be preserved"
    );
    assert_eq!(audit.entity_conflicts.len(), 0);
}

#[test]
fn top_02_unnumbered_pipes_do_not_collide_on_empty_key() {
    let m03 = load_model_fixture("process/M03_unnumbered_pipes.json");
    let expected = load_json_fixture("expected/M03_expected.json");
    let expected_count = expected["expected_pipe_count_after_reconcile"]
        .as_u64()
        .unwrap() as usize;
    let (reconciled, _audit) = reconcile_models(vec![m03]);
    assert_eq!(
        reconciled.pipes.len(),
        expected_count,
        "TOP-02: distinct unnumbered pipes must never collapse on empty line_number key"
    );
    let ids: HashSet<&str> = reconciled.pipes.iter().map(|p| p.id.as_str()).collect();
    for id in ["UN-1", "UN-2", "UN-3", "UN-4"] {
        assert!(ids.contains(id), "TOP-02: missing unnumbered pipe {id}");
    }
}

#[test]
fn top_03_overlapping_tiles_dedup_exact_duplicate_edge_without_dropping_neighbors() {
    let m08 = load_json_fixture("process/M08_partial_tiles.json");
    let t0: HmiModel = serde_json::from_value(m08["tiles"]["tile_0_left"].clone()).unwrap();
    let t1: HmiModel =
        serde_json::from_value(m08["tiles"]["tile_1_right_overlap_and_conflict"].clone()).unwrap();

    let (reconciled, _audit) = reconcile_models(vec![t0, t1]);
    // Shared INLET -> P-801A:N1-IN appears in both tiles (must deduplicate to 1),
    // while neighbors P-801A:N2-OUT -> TEE-801 and TEE-801 -> RECYCLE_DEST share the same line number and must BOTH remain.
    assert_eq!(
        reconciled.pipes.len(),
        3,
        "TOP-03: exact duplicate edge removed, both distinct neighbor edges preserved: {:?}",
        reconciled.pipes
    );
}

#[test]
fn top_04_branches_tees_bypass_return_match_m02_expected_graph() {
    let m02 = load_model_fixture("process/M02_branches.json");
    let expected = load_json_fixture("expected/M02_expected.json");
    let (reconciled, _audit) = reconcile_models(vec![m02]);

    let expected_edges: BTreeSet<(String, String, String)> = expected["expected_edges"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            (
                e["line_number"].as_str().unwrap().to_string(),
                e["from"].as_str().unwrap().to_string(),
                e["to"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    let actual_edges: BTreeSet<(String, String, String)> = reconciled
        .pipes
        .iter()
        .map(|p| (p.line_number.clone(), p.from.clone(), p.to.clone()))
        .collect();
    assert_eq!(
        actual_edges, expected_edges,
        "TOP-04: reconciled branch/tee/bypass/return graph must match M02 expected reference"
    );
}

#[test]
fn top_05_control_loop_disambiguation_rejects_spurious_tag_similarity() {
    let m04 = load_model_fixture("process/M04_control_loop.json");
    let expected = load_json_fixture("expected/M04_expected.json");
    let (reconciled, _audit) = reconcile_models(vec![m04]);

    assert_eq!(reconciled.control_signals.len(), 1);
    assert_eq!(reconciled.control_signals[0].from_tag, "FIC-501A");
    assert_eq!(reconciled.control_signals[0].to_tag, "FV-501A");

    // Also test offline simple instrument synthesis disambiguation (distinct train A vs B, indicator PI vs controller PIC).
    let simple_inputs = vec![
        SimpleInstrumentInput {
            tag: "E-501".into(),
            function: "HEAT_EXCHANGER".into(),
            description: "PROCESS COOLER".into(),
            layer: "EQUIPMENT".into(),
            x_norm: Some(0.5),
            y_norm: Some(0.5),
            ..Default::default()
        },
        SimpleInstrumentInput {
            tag: "FIC-501A".into(),
            function: "FIC-501A".into(),
            unit: "m3/h".into(),
            description: "FLOW CTRL A".into(),
            alarms: vec!["FAL".into()],
            layer: "INSTRUMENTS".into(),
            x_norm: Some(0.3),
            y_norm: Some(0.3),
            ..Default::default()
        },
        SimpleInstrumentInput {
            tag: "FV-501A".into(),
            function: "FV-501A".into(),
            description: "FLOW VALVE A".into(),
            layer: "VALVES".into(),
            x_norm: Some(0.4),
            y_norm: Some(0.4),
            ..Default::default()
        },
        SimpleInstrumentInput {
            tag: "FV-501B".into(),
            function: "FV-501B".into(),
            description: "FLOW VALVE B".into(),
            layer: "VALVES".into(),
            x_norm: Some(0.6),
            y_norm: Some(0.4),
            ..Default::default()
        },
        SimpleInstrumentInput {
            tag: "PI-502".into(),
            function: "PI-502".into(),
            unit: "barg".into(),
            description: "PRESSURE IND".into(),
            alarms: vec!["PAH".into()],
            layer: "INSTRUMENTS".into(),
            x_norm: Some(0.7),
            y_norm: Some(0.3),
            ..Default::default()
        },
        SimpleInstrumentInput {
            tag: "PV-502".into(),
            function: "PV-502".into(),
            description: "PRESSURE VALVE".into(),
            layer: "VALVES".into(),
            x_norm: Some(0.75),
            y_norm: Some(0.5),
            ..Default::default()
        },
    ];
    let synthesized = model_from_simple_instruments("M04_OFFLINE", None, &simple_inputs);
    let pairs: HashSet<(String, String)> = synthesized
        .control_signals
        .iter()
        .map(|s| (s.from_tag.clone(), s.to_tag.clone()))
        .collect();
    assert!(
        pairs.contains(&("FIC-501A".into(), "FV-501A".into())),
        "TOP-05: FIC-501A must control FV-501A"
    );
    for forbidden in expected["forbidden_control_signals"].as_array().unwrap() {
        let from = forbidden["from_tag"].as_str().unwrap().to_string();
        let to = forbidden["to_tag"].as_str().unwrap().to_string();
        assert!(
            !pairs.contains(&(from.clone(), to.clone())),
            "TOP-05: forbidden spurious control signal {from} -> {to} was invented"
        );
    }
}

#[test]
fn top_06_conflicting_entity_attributes_are_explicitly_recorded_not_silent() {
    let m08 = load_json_fixture("process/M08_partial_tiles.json");
    let t0: HmiModel = serde_json::from_value(m08["tiles"]["tile_0_left"].clone()).unwrap();
    let t1: HmiModel =
        serde_json::from_value(m08["tiles"]["tile_1_right_overlap_and_conflict"].clone()).unwrap();

    let (reconciled, audit) = reconcile_models(vec![t0, t1]);
    assert!(
        !audit.entity_conflicts.is_empty(),
        "TOP-06: conflicting unit/attachment/PSD on PI-801 must be explicitly recorded in entity_conflicts"
    );
    assert!(
        audit
            .entity_conflicts
            .iter()
            .any(|c| c.contains("PI-801") && c.contains("unit")),
        "TOP-06: expected unit conflict on PI-801, got: {:?}",
        audit.entity_conflicts
    );
    assert!(
        audit.topology_warnings.iter().any(|w| w.contains("PI-801")),
        "TOP-06: conflict must also surface in topology_warnings"
    );
    let pi = reconciled
        .instruments
        .iter()
        .find(|i| i.tag == "PI-801")
        .unwrap();
    // Safety honesty (SEG-P01 / TOP-P01): conflicting is_psd across tiles must NOT silently confirm PSD —
    // it downgrades to SuggestedPending for explicit human review while still preserving alarm union.
    assert!(
        !pi.is_psd && !pi.effective_safety().is_confirmed_shutdown(),
        "TOP-06: conflicting tile is_psd must NOT silently confirm PSD"
    );
    assert_eq!(
        pi.effective_safety().confirmation,
        pid_pipeline::SafetyConfirmation::SuggestedPending,
        "TOP-06: conflicting tile is_psd must surface as SuggestedPending"
    );
    assert!(pi.alarms.contains(&"PAH".to_string()) && pi.alarms.contains(&"PAHH".to_string()));
}

#[test]
fn top_07_offline_mode_marks_topology_inferred_and_warns_explicitly() {
    let ingest = synthetic_ingest_with_tiles(&[TileKind::TileTopLeft, TileKind::TileBotMid]);
    let (model, audit) = extract_offline_from_ingest(&ingest, "OFFLINE_TEST");
    assert_eq!(
        model.topology_confidence,
        TopologyConfidence::Inferred,
        "TOP-07: offline extraction must mark topology_confidence = Inferred"
    );
    assert!(
        !model.topology_notes.is_empty(),
        "TOP-07: offline model must include explicit topology_notes"
    );
    assert!(
        !audit.is_complete,
        "TOP-07: offline extraction must not claim complete VLM extraction"
    );
    assert_eq!(audit.tiles_processed, 0);
    assert!(
        audit
            .topology_warnings
            .iter()
            .any(|w| w.to_ascii_lowercase().contains("offline")
                || w.to_ascii_lowercase().contains("inferred")),
        "TOP-07: offline warning must appear in ExtractionAudit.topology_warnings: {:?}",
        audit.topology_warnings
    );
}

#[test]
fn top_08_m01_inventory_and_connections_reconcile_without_omission_or_invention() {
    let m01 = load_model_fixture("process/M01_minimal.json");
    let expected = load_json_fixture("expected/M01_expected.json");
    let (reconciled, audit) = reconcile_models(vec![m01]);

    let eq_tags: BTreeSet<&str> = reconciled
        .equipment
        .iter()
        .map(|e| e.tag.as_str())
        .collect();
    let exp_eq: BTreeSet<&str> = expected["expected_inventory"]["equipment"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert_eq!(eq_tags, exp_eq, "TOP-08: equipment inventory mismatch");

    let inst_tags: BTreeSet<&str> = reconciled
        .instruments
        .iter()
        .map(|i| i.tag.as_str())
        .collect();
    let mut exp_inst: BTreeSet<&str> = expected["expected_inventory"]["instruments_pv"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    for g in expected["expected_inventory"]["instruments_local_gauge"]
        .as_array()
        .unwrap()
    {
        exp_inst.insert(g.as_str().unwrap());
    }
    assert_eq!(inst_tags, exp_inst, "TOP-08: instrument inventory mismatch");
    assert_eq!(reconciled.pipes.len(), 2);
    assert_eq!(reconciled.control_signals.len(), 0);
    assert!(audit.entity_conflicts.is_empty());
}

// ============================================================================
// PHASE 4 — MOCK VLM EXTRACTION & PARTIAL FAILURES (EXT-01..EXT-06)
// ============================================================================

#[tokio::test]
async fn ext_01_partial_tile_failure_identifies_incomplete_region() {
    let m08 = load_json_fixture("process/M08_partial_tiles.json");
    let tile0_json = m08["tiles"]["tile_0_left"].clone();
    let tile1_json = m08["tiles"]["tile_1_right_overlap_and_conflict"].clone();

    let server = spawn_local_mock_vlm(3, move |req, _idx| {
        if req.contains("tile_top_right") {
            (500, r#"{"error":"simulated tile failure"}"#.to_string(), 0)
        } else if req.contains("tile_bot_mid") {
            (200, wrap_openai_chat_content(&tile1_json), 0)
        } else {
            (200, wrap_openai_chat_content(&tile0_json), 0)
        }
    });

    let ingest = synthetic_ingest_with_tiles(&[
        TileKind::TileTopLeft,
        TileKind::TileTopRight,
        TileKind::TileBotMid,
    ]);
    let cfg = VlmConfig {
        endpoint_url: server.endpoint_url.clone(),
        api_key: "sk-test-secret-ext01".into(),
        model: "mock-vlm".into(),
        timeout_secs: 10,
        require_complete_tiles: false,
        max_retries: 0,
        initial_backoff_ms: 10,
    };

    let (model, audit) = extract_from_ingest_with_vlm(&ingest, &cfg, "FALLBACK")
        .await
        .expect("partial failure allowed when require_complete_tiles=false");
    assert_eq!(audit.tiles_expected, 3);
    assert_eq!(audit.tiles_processed, 2);
    assert!(
        !audit.is_complete,
        "EXT-01: audit must mark extraction incomplete"
    );
    assert!(
        audit
            .failed_tiles
            .iter()
            .any(|f| f.contains("tile_top_right")),
        "EXT-01: failed tile region 'tile_top_right' must be identified: {:?}",
        audit.failed_tiles
    );
    assert_eq!(model.topology_confidence, TopologyConfidence::Partial);
}

#[tokio::test]
async fn ext_02_single_tile_success_is_not_presented_as_complete() {
    let m08 = load_json_fixture("process/M08_partial_tiles.json");
    let tile0_json = m08["tiles"]["tile_0_left"].clone();

    let server = spawn_local_mock_vlm(3, move |req, _idx| {
        if req.contains("tile_top_left") {
            (200, wrap_openai_chat_content(&tile0_json), 0)
        } else {
            (503, r#"{"error":"upstream timeout"}"#.to_string(), 0)
        }
    });

    let ingest = synthetic_ingest_with_tiles(&[
        TileKind::TileTopLeft,
        TileKind::TileTopMid,
        TileKind::TileBotRight,
    ]);
    let cfg = VlmConfig {
        endpoint_url: server.endpoint_url.clone(),
        api_key: "sk-test-secret-ext02".into(),
        model: "mock-vlm".into(),
        timeout_secs: 10,
        require_complete_tiles: false,
        max_retries: 0,
        initial_backoff_ms: 10,
    };

    let (model, audit) = extract_from_ingest_with_vlm(&ingest, &cfg, "FALLBACK")
        .await
        .expect("single tile returns partial model");
    assert_eq!(audit.tiles_processed, 1);
    assert_eq!(audit.failed_tiles.len(), 2);
    assert!(!audit.is_complete);
    assert_eq!(model.topology_confidence, TopologyConfidence::Partial);
    assert!(!model.topology_notes.is_empty());
}

#[tokio::test]
async fn ext_03_all_tiles_fail_returns_controlled_error_without_valid_output() {
    let server = spawn_local_mock_vlm(2, |_req, _idx| {
        (500, r#"{"error":"all tiles down"}"#.to_string(), 0)
    });
    let ingest = synthetic_ingest_with_tiles(&[TileKind::TileTopLeft, TileKind::TileBotMid]);
    let cfg = VlmConfig {
        endpoint_url: server.endpoint_url.clone(),
        api_key: "sk-test-secret-ext03".into(),
        model: "mock-vlm".into(),
        timeout_secs: 10,
        require_complete_tiles: false,
        max_retries: 0,
        initial_backoff_ms: 10,
    };

    let res = extract_from_ingest_with_vlm(&ingest, &cfg, "FALLBACK").await;
    assert!(res.is_err(), "EXT-03: when all tiles fail, must return Err");
    let err_msg = res.unwrap_err().to_string();
    assert!(
        !err_msg.contains("sk-test-secret-ext03"),
        "EXT-03/SEG-05: API key must never leak in error message"
    );
}

#[tokio::test]
async fn ext_04_invalid_json_or_empty_vlm_response_returns_controlled_error() {
    let server = spawn_local_mock_vlm(2, |_req, idx| {
        if idx == 0 {
            (
                200,
                r#"{"choices":[{"message":{"content":"NOT_VALID_JSON {{{"}}]}"#.to_string(),
                0,
            )
        } else {
            (
                200,
                r#"{"choices":[{"message":{"content":""}}]}"#.to_string(),
                0,
            )
        }
    });
    let ingest = synthetic_ingest_with_tiles(&[TileKind::TileTopLeft, TileKind::TileBotMid]);
    let cfg = VlmConfig {
        endpoint_url: server.endpoint_url.clone(),
        api_key: "sk-test-secret-ext04".into(),
        model: "mock-vlm".into(),
        timeout_secs: 10,
        require_complete_tiles: false,
        max_retries: 0,
        initial_backoff_ms: 10,
    };

    let res = extract_from_ingest_with_vlm(&ingest, &cfg, "FALLBACK").await;
    assert!(
        res.is_err(),
        "EXT-04: invalid JSON and empty VLM content must fail cleanly without fabricating a model"
    );
}

#[tokio::test]
async fn ext_05_tile_completion_order_variation_yields_deterministic_result() {
    let m08 = load_json_fixture("process/M08_partial_tiles.json");
    let tile0 = m08["tiles"]["tile_0_left"].clone();
    let tile1 = m08["tiles"]["tile_1_right_overlap_and_conflict"].clone();

    // Run A: tile_top_left finishes first (0ms), tile_bot_mid delayed (80ms)
    let t0_a = tile0.clone();
    let t1_a = tile1.clone();
    let srv_a = spawn_local_mock_vlm(2, move |req, _idx| {
        if req.contains("tile_top_left") {
            (200, wrap_openai_chat_content(&t0_a), 0)
        } else {
            (200, wrap_openai_chat_content(&t1_a), 80)
        }
    });
    // Run B: tile_bot_mid finishes first (0ms), tile_top_left delayed (80ms)
    let t0_b = tile0;
    let t1_b = tile1;
    let srv_b = spawn_local_mock_vlm(2, move |req, _idx| {
        if req.contains("tile_top_left") {
            (200, wrap_openai_chat_content(&t0_b), 80)
        } else {
            (200, wrap_openai_chat_content(&t1_b), 0)
        }
    });

    let ingest = synthetic_ingest_with_tiles(&[TileKind::TileTopLeft, TileKind::TileBotMid]);
    let cfg_a = VlmConfig {
        endpoint_url: srv_a.endpoint_url.clone(),
        api_key: "sk-det-a".into(),
        model: "mock-vlm".into(),
        timeout_secs: 10,
        require_complete_tiles: true,
        max_retries: 0,
        initial_backoff_ms: 10,
    };
    let cfg_b = VlmConfig {
        endpoint_url: srv_b.endpoint_url.clone(),
        api_key: "sk-det-b".into(),
        model: "mock-vlm".into(),
        timeout_secs: 10,
        require_complete_tiles: true,
        max_retries: 0,
        initial_backoff_ms: 10,
    };

    let (model_a, audit_a) = extract_from_ingest_with_vlm(&ingest, &cfg_a, "FALLBACK")
        .await
        .expect("run A");
    let (model_b, audit_b) = extract_from_ingest_with_vlm(&ingest, &cfg_b, "FALLBACK")
        .await
        .expect("run B");

    assert_eq!(
        serde_json::to_string(&model_a).unwrap(),
        serde_json::to_string(&model_b).unwrap(),
        "EXT-05: HmiModel must be byte-for-byte deterministic regardless of tile completion order"
    );
    assert_eq!(audit_a.entity_conflicts, audit_b.entity_conflicts);
}

#[tokio::test]
async fn ext_06_require_complete_tiles_blocks_partial_extraction() {
    let m08 = load_json_fixture("process/M08_partial_tiles.json");
    let tile0_json = m08["tiles"]["tile_0_left"].clone();

    let server = spawn_local_mock_vlm(2, move |req, _idx| {
        if req.contains("tile_top_left") {
            (200, wrap_openai_chat_content(&tile0_json), 0)
        } else {
            (500, r#"{"error":"failed tile"}"#.to_string(), 0)
        }
    });
    let ingest = synthetic_ingest_with_tiles(&[TileKind::TileTopLeft, TileKind::TileTopRight]);
    let cfg = VlmConfig {
        endpoint_url: server.endpoint_url.clone(),
        api_key: "sk-strict".into(),
        model: "mock-vlm".into(),
        timeout_secs: 10,
        require_complete_tiles: true,
        max_retries: 0,
        initial_backoff_ms: 10,
    };

    let res = extract_from_ingest_with_vlm(&ingest, &cfg, "FALLBACK").await;
    assert!(
        matches!(
            res,
            Err(ExtractError::IncompleteExtraction {
                succeeded: 1,
                expected: 2,
                ..
            })
        ),
        "EXT-06: require_complete_tiles=true must block partial output, got: {res:?}"
    );
}

// ============================================================================
// PHASE 10 — VLM SECURITY & REDACTION (SEG-01, SEG-04, SEG-05, SEG-06)
// ============================================================================

#[test]
fn seg_01_offline_mode_triggers_zero_network_requests() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let ingest = synthetic_ingest_with_tiles(&[TileKind::TileTopLeft, TileKind::TileBotMid]);
    let (_model, _audit) = extract_offline_from_ingest(&ingest, "OFFLINE_ZERO_NET");
    assert!(
        listener.accept().is_err(),
        "SEG-01: offline extraction must not attempt any network connection"
    );
}

#[test]
fn seg_04_endpoint_policy_blocks_insecure_remote_http_and_metadata_ips() {
    assert!(validate_vlm_endpoint("https://api.openai.com/v1/chat/completions").is_ok());
    assert!(validate_vlm_endpoint("http://127.0.0.1:8080/v1/chat/completions").is_ok());
    assert!(validate_vlm_endpoint("http://localhost:11434/v1/chat/completions").is_ok());

    assert!(
        validate_vlm_endpoint("http://api.openai.com/v1/chat/completions").is_err(),
        "SEG-04: plain HTTP to remote host must be blocked"
    );
    assert!(
        validate_vlm_endpoint("file:///etc/passwd").is_err(),
        "SEG-04: non-HTTP(S) scheme must be blocked"
    );
    assert!(
        validate_vlm_endpoint("http://169.254.169.254/latest/meta-data/").is_err(),
        "SEG-04: cloud metadata SSRF endpoint must be blocked"
    );
    assert!(
        validate_vlm_endpoint("https://metadata.google.internal/computeMetadata/v1/").is_err(),
        "SEG-04: cloud metadata host must be blocked"
    );
}

#[tokio::test]
async fn seg_05_seg_06_debug_and_errors_redact_api_keys_and_sensitive_bodies() {
    let secret_key = "sk-proj-ULTRASECRET-998877665544332211";
    let sensitive_body = "CONFIDENTIAL_PID_CONTENT_PROPRIETARY_DRAWING_XYZ_999";

    let cfg = VlmConfig {
        endpoint_url: "https://api.example.com/v1/chat/completions?api_key=leakme".into(),
        api_key: secret_key.into(),
        model: "mock-model".into(),
        timeout_secs: 10,
        require_complete_tiles: false,
        max_retries: 0,
        initial_backoff_ms: 10,
    };
    let dbg = format!("{cfg:?}");
    assert!(
        !dbg.contains(secret_key),
        "SEG-05: Debug impl leaked api_key"
    );
    assert!(
        !dbg.contains("leakme"),
        "SEG-05: Debug impl leaked URL query secret"
    );
    assert!(dbg.contains("[REDACTED]"));

    let clean_url = sanitize_url_for_log("https://api.example.com/v1/chat?token=abc123&foo=bar");
    assert!(!clean_url.contains("abc123"));

    let clean_err = sanitize_error_text(
        &format!("Authorization: Bearer {secret_key} key={secret_key}"),
        secret_key,
    );
    assert!(!clean_err.contains(secret_key));

    // Verify real HTTP 500 error path never embeds sensitive response body or API key
    let body_clone = sensitive_body.to_string();
    let server = spawn_local_mock_vlm(1, move |_req, _idx| (500, body_clone.clone(), 0));
    let ingest = synthetic_ingest_with_tiles(&[TileKind::TileTopLeft]);
    let cfg_local = VlmConfig {
        endpoint_url: server.endpoint_url.clone(),
        api_key: secret_key.into(),
        model: "mock".into(),
        timeout_secs: 10,
        require_complete_tiles: false,
        max_retries: 0,
        initial_backoff_ms: 10,
    };
    let err = extract_from_ingest_with_vlm(&ingest, &cfg_local, "FALLBACK")
        .await
        .unwrap_err()
        .to_string();
    assert!(
        !err.contains(secret_key),
        "SEG-06: API key leaked in HTTP error"
    );
    assert!(
        !err.contains(sensitive_body),
        "SEG-05: raw HTTP response body leaked into error string: {err}"
    );
    assert_eq!(server.request_count.load(Ordering::SeqCst), 1);
}

// ============================================================================
// PHASE 7 & PHASE 8 — PI VISION BOXES, RASTER SCALE & DENSE VISUAL (BOX-01..10, VIS-01..06)
// ============================================================================

#[test]
fn box_01_to_box_06_eligibility_empty_interiors_svg_manifest_bijection_and_bounds() {
    let m01 = load_model_fixture("process/M01_minimal.json");
    let expected = load_json_fixture("expected/M01_expected.json");

    let mut plan = compute_layout(&m01);
    let audit = resolve_collisions(&mut plan);
    assert!(
        audit.residual_overlaps.is_empty(),
        "BOX-06: M01 should have 0 residual overlaps: {:?}",
        audit.residual_overlaps
    );

    let rendered = render_experion_4k_svg(&plan).expect("render M01 SVG");
    validate_svg_xml(&rendered.svg).expect("VIS-06: valid XML");
    assert!(rendered.svg.len() <= MAX_PI_VISION_SVG_BYTES);

    // BOX-01: Eligibility matrix (PI-201 & TI-201 PV boxes; XV-201 valve status; PG-202 local gauge excluded from PV boxes)
    let pv_tags: BTreeSet<&str> = rendered
        .overlay_manifest
        .overlays
        .iter()
        .filter(|o| matches!(o.kind, OverlayKind::InstrumentValue))
        .map(|o| o.tag.as_str())
        .collect();
    let exp_pv: BTreeSet<&str> = expected["expected_empty_pi_vision_boxes"]["pv_tags"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert_eq!(
        pv_tags, exp_pv,
        "BOX-01: InstrumentValue overlay eligibility mismatch"
    );
    assert!(
        !pv_tags.contains("PG-202"),
        "BOX-01: local field gauge PG-202 must NOT generate a PI Vision PV overlay box"
    );

    let valve_tags: BTreeSet<&str> = rendered
        .overlay_manifest
        .overlays
        .iter()
        .filter(|o| {
            matches!(
                o.kind,
                OverlayKind::ValveStatusChip | OverlayKind::ValvePositionChip
            )
        })
        .map(|o| o.tag.as_str())
        .collect();
    assert!(
        valve_tags.contains("XV-201"),
        "BOX-01: actuated valve XV-201 must reserve a status box"
    );

    // BOX-02 & BOX-03: Empty PV interiors (no fake placeholder numeric values or OPEN/CLS/% OP text)
    for forbidden_placeholder in [
        ">OPEN / CLS</text>",
        ">% OP</text>",
        ">0.00</text>",
        ">---.-</text>",
    ] {
        assert!(
            !rendered.svg.contains(forbidden_placeholder),
            "BOX-02: SVG must not contain pre-filled placeholder '{forbidden_placeholder}'"
        );
    }

    // BOX-04 & BOX-05: Bijective SVG <-> manifest correspondence & usable canvas bounds
    let svg_slot_tags: Vec<&str> = rendered
        .svg
        .match_indices("data-pi-vision-slot=\"")
        .map(|(idx, _)| {
            let rest = &rendered.svg[idx + "data-pi-vision-slot=\"".len()..];
            let end = rest.find('"').unwrap_or(0);
            &rest[..end]
        })
        .collect();
    let manifest_tags: Vec<&str> = rendered
        .overlay_manifest
        .overlays
        .iter()
        .map(|o| o.tag.as_str())
        .collect();
    assert_eq!(
        svg_slot_tags.len(),
        manifest_tags.len(),
        "BOX-04: every manifest overlay must have a 1:1 data-pi-vision-slot rect in SVG"
    );
    for ov in &rendered.overlay_manifest.overlays {
        assert!(
            ov.width >= 30.0 && ov.height >= 16.0,
            "BOX-05: box too small: {ov:?}"
        );
        assert!(
            ov.x >= 0.0 && ov.y >= 0.0 && ov.x + ov.width <= 3840.0 && ov.y + ov.height <= 2160.0,
            "BOX-05: box escapes 4K canvas: {ov:?}"
        );
        assert!(
            ov.pi_vision_x >= 0.0
                && ov.pi_vision_y >= 0.0
                && ov.pi_vision_x + ov.pi_vision_width <= 3072.0
                && ov.pi_vision_y + ov.pi_vision_height <= 1728.0 + 0.5,
            "BOX-05/08: PI Vision scaled box escapes top-anchored 3072×1728 active area: {ov:?}"
        );
    }
}

#[test]
fn box_07_box_08_vis_05_raster_4k_and_3072x1806_uniform_scale_and_1px_interior_verification() {
    let m01 = load_model_fixture("process/M01_minimal.json");
    let mut plan = compute_layout(&m01);
    let _audit = resolve_collisions(&mut plan);
    let rendered = render_experion_4k_svg(&plan).expect("render SVG");

    // Rasterize 4K PNG and PI Vision 3072×1806 PNG
    let tree = parse_svg_tree(&rendered.svg).expect("parse SVG tree");
    let png_4k = rasterize_4k_png(&tree).expect("rasterize 4K PNG");
    let png_pv = rasterize_pivision_3072_png(&tree).expect("rasterize 3072×1806 PNG");

    let img_4k = image::load_from_memory(&png_4k).unwrap().to_rgb8();
    let img_pv = image::load_from_memory(&png_pv).unwrap().to_rgb8();
    assert_eq!(img_4k.dimensions(), (PNG_4K_WIDTH, PNG_4K_HEIGHT));
    assert_eq!(
        img_pv.dimensions(),
        (PNG_PIVISION_WIDTH, PNG_PIVISION_HEIGHT)
    );

    // VIS-05: Bottom 78px margin in 3072×1806 (y in 1730..1806) must be solid ASM Silver #C0C0C0 (192,192,192)
    for x in [100u32, 1000, 1536, 2500, 3000] {
        for y in [1735u32, 1770, 1800] {
            let px = img_pv.get_pixel(x, y);
            assert_eq!(
                px.0,
                [192, 192, 192],
                "VIS-05: bottom 78px margin at ({x},{y}) must be ASM Silver #C0C0C0, got {:?}",
                px.0
            );
        }
    }

    // BOX-07 & BOX-08: Verify every InstrumentValue box interior in BOTH 4K and 3072×1806 rasters is clean #F2F4F6 (242,244,246)
    // and that coordinates match 0.8 uniform scale within <= 1 px tolerance!
    for ov in rendered
        .overlay_manifest
        .overlays
        .iter()
        .filter(|o| matches!(o.kind, OverlayKind::InstrumentValue))
    {
        assert!(
            (ov.pi_vision_x - ov.x * 0.8).abs() <= 1.0,
            "BOX-08: X scale > 1px"
        );
        assert!(
            (ov.pi_vision_y - ov.y * 0.8).abs() <= 1.0,
            "BOX-08: Y scale > 1px"
        );
        assert!(
            (ov.pi_vision_width - ov.width * 0.8).abs() <= 1.0,
            "BOX-08: W scale > 1px"
        );
        assert!(
            (ov.pi_vision_height - ov.height * 0.8).abs() <= 1.0,
            "BOX-08: H scale > 1px"
        );

        // Sample interior center pixel in 4K PNG
        let cx_4k = (ov.x + ov.width * 0.5).round() as u32;
        let cy_4k = (ov.y + ov.height * 0.5).round() as u32;
        let px_4k = img_4k.get_pixel(cx_4k, cy_4k).0;
        assert!(
            px_4k[0] >= 235 && px_4k[1] >= 238 && px_4k[2] >= 240,
            "BOX-02/07: 4K PV box '{}' center ({cx_4k},{cy_4k}) not clean empty light fill #F2F4F6: {px_4k:?}",
            ov.tag
        );

        // Sample interior center pixel in 3072×1806 PNG
        let cx_pv = (ov.pi_vision_x + ov.pi_vision_width * 0.5).round() as u32;
        let cy_pv = (ov.pi_vision_y + ov.pi_vision_height * 0.5).round() as u32;
        let px_pv = img_pv.get_pixel(cx_pv, cy_pv).0;
        assert!(
            px_pv[0] >= 235 && px_pv[1] >= 238 && px_pv[2] >= 240,
            "BOX-08: 3072×1806 PV box '{}' center ({cx_pv},{cy_pv}) not clean empty light fill #F2F4F6: {px_pv:?}",
            ov.tag
        );
    }
}

#[test]
fn box_09_box_10_vis_01_to_vis_06_dense_process_long_tags_accents_xml_layers_and_zip() {
    let m05 = load_model_fixture("process/M05_dense_process.json");
    let mut plan = compute_layout(&m05);
    let audit = resolve_collisions(&mut plan);
    let rendered = render_experion_4k_svg(&plan).expect("render dense M05");
    validate_svg_xml(&rendered.svg).expect("VIS-06: dense SVG must be valid XML");
    assert!(
        rendered.svg.len() <= MAX_PI_VISION_SVG_BYTES,
        "VIS-06: dense SVG must stay <= 2 MB ({} bytes)",
        rendered.svg.len()
    );

    // VIS-06: All 9 mandatory Experion layers present
    for layer in REQUIRED_LAYERS {
        assert!(
            rendered.svg.contains(&format!("id=\"{layer}\"")),
            "VIS-06: missing required SVG layer '{layer}'"
        );
    }

    // VIS-04: Accents & engineering unit symbols preserved cleanly (UTF-8 XML-safe)
    assert!(rendered.svg.contains("°C"), "VIS-04: °C unit missing");
    assert!(rendered.svg.contains("m³/h"), "VIS-04: m³/h unit missing");
    assert!(rendered.svg.contains("µS/cm"), "VIS-04: µS/cm unit missing");

    // BOX-09 & BOX-10: Every instrument in dense M05 gets a PV box inside canvas bounds
    let pv_count = rendered
        .overlay_manifest
        .overlays
        .iter()
        .filter(|o| matches!(o.kind, OverlayKind::InstrumentValue))
        .count();
    assert_eq!(
        pv_count,
        m05.instruments.len(),
        "BOX-09: all 12 dense instruments must receive PV overlay boxes"
    );
    for ov in &rendered.overlay_manifest.overlays {
        assert!(
            ov.x >= 0.0 && ov.y >= 0.0 && ov.x + ov.width <= 3840.0 && ov.y + ov.height <= 2160.0,
            "VIS-01/BOX-09: dense overlay escaped 4K canvas: {ov:?}"
        );
    }

    // VIS-01/VIS-02: Verify collision audit completed cleanly without panic
    assert!(
        audit.residual_overlaps.len() <= 2,
        "VIS-01: dense M05 had excessive residual overlaps: {:?}",
        audit.residual_overlaps
    );

    // Full artifact bundle export (SVG + 4K/3072 PNG/JPG + JSON + ZIP)
    let bundle = export_all_artifacts("QA_M05_DENSE", &rendered.svg, &rendered.overlay_manifest)
        .expect("export M05 bundle");
    assert!(!bundle.zip_bytes.is_empty());
    let reader = std::io::Cursor::new(&bundle.zip_bytes);
    let archive = zip::ZipArchive::new(reader).expect("valid ZIP");
    assert_eq!(
        archive.len(),
        6,
        "ZIP bundle must contain exactly 6 PI Vision artifacts"
    );
}

// ============================================================================
// PHASE 11 — CLIENT NEUTRALITY DETECTOR (NEU-01..NEU-04)
// ============================================================================

fn decode_prohibited_patterns_from_m09() -> Vec<String> {
    let m09 = load_json_fixture("process/M09_neutrality_cases.json");
    let b64 = base64::engine::general_purpose::STANDARD;
    m09["encoded_pattern_fragments_b64"]
        .as_array()
        .unwrap()
        .iter()
        .map(|parts| {
            let mut combined = String::new();
            for part in parts.as_array().unwrap() {
                let bytes = b64.decode(part.as_str().unwrap()).unwrap();
                combined.push_str(&String::from_utf8(bytes).unwrap());
            }
            combined.to_ascii_lowercase()
        })
        .collect()
}

fn find_prohibited_matches(text: &str, patterns: &[String]) -> Vec<String> {
    let lower = text.to_ascii_lowercase();
    let tokens: Vec<String> = lower
        .split(|c: char| !c.is_ascii_alphanumeric() && !matches!(c, '-' | '_' | '.' | '/'))
        .filter(|t| !t.is_empty())
        .map(|t| {
            t.chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .collect::<String>()
        })
        .filter(|t| !t.is_empty())
        .collect();

    patterns
        .iter()
        .filter(|pat| {
            let p_low = pat.as_str();
            if lower.contains(p_low) {
                return true;
            }
            let p_cmp: String = p_low
                .chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .collect();
            if tokens.iter().any(|t| t == &p_cmp) {
                return true;
            }
            if p_cmp.len() >= 8
                && tokens
                    .windows(2)
                    .any(|w| format!("{}{}", w[0], w[1]) == p_cmp)
            {
                return true;
            }
            false
        })
        .cloned()
        .collect()
}

fn walk_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if matches!(
            name,
            ".git" | "target" | "node_modules" | "dist" | "build" | ".vite" | "Cargo.lock"
        ) {
            continue;
        }
        if path.is_dir() {
            walk_files(&path, out);
        } else if path.is_file() {
            out.push(path);
        }
    }
}

#[test]
fn neu_01_to_neu_04_neutrality_self_test_and_full_distributed_scan() {
    let patterns = decode_prohibited_patterns_from_m09();
    assert_eq!(patterns.len(), 4);

    // Self-test positive detection on dynamically assembled synthetic tokens & separator variants
    for pat in &patterns {
        let synthetic_hit = format!("HEADER {} FOOTER", pat.to_ascii_uppercase());
        assert!(
            !find_prohibited_matches(&synthetic_hit, &patterns).is_empty(),
            "NEU self-test failed to detect pattern"
        );
        if pat.len() >= 5 {
            let split_idx = pat.len() / 2;
            let sep_hit = format!("{}_{}", &pat[..split_idx], &pat[split_idx..]);
            assert!(
                !find_prohibited_matches(&sep_hit, &patterns).is_empty(),
                "NEU self-test failed to detect separator variant"
            );
        }
    }
    // Self-test clean controls (no false positives)
    let m09 = load_json_fixture("process/M09_neutrality_cases.json");
    for clean in m09["clean_control_samples"].as_array().unwrap() {
        let s = clean.as_str().unwrap();
        assert!(
            find_prohibited_matches(s, &patterns).is_empty(),
            "NEU self-test false positive on clean sample '{s}'"
        );
    }

    // NEU-01 & NEU-02: Scan all distributed source, docs, templates, fixtures, configs, and filenames
    let root = repo_root();
    let mut files = Vec::new();
    walk_files(&root, &mut files);
    assert!(files.len() >= 50, "expected repository files to scan");

    let mut violations = Vec::new();
    for path in files {
        let rel = path
            .strip_prefix(&root)
            .unwrap_or(&path)
            .display()
            .to_string();
        if !find_prohibited_matches(&rel, &patterns).is_empty() {
            violations.push(format!("filename violation: {rel}"));
        }

        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();

        // NEU-03: Inspect inside .xlsx XML entries
        if ext == "xlsx" {
            if let Ok(bytes) = std::fs::read(&path) {
                if let Ok(mut archive) = zip::ZipArchive::new(std::io::Cursor::new(bytes)) {
                    for i in 0..archive.len() {
                        if let Ok(mut entry) = archive.by_index(i) {
                            let mut xml = String::new();
                            if entry.read_to_string(&mut xml).is_ok()
                                && !find_prohibited_matches(&xml, &patterns).is_empty()
                            {
                                violations.push(format!(
                                    "xlsx entry violation: {rel}::{}",
                                    entry.name().unwrap_or_default()
                                ));
                            }
                        }
                    }
                }
            }
            continue;
        }

        // Skip binary images/fonts
        if matches!(
            ext.as_str(),
            "png"
                | "jpg"
                | "jpeg"
                | "ico"
                | "icns"
                | "pdf"
                | "ttf"
                | "otf"
                | "woff"
                | "woff2"
                | "zip"
        ) {
            continue;
        }

        if let Ok(text) = std::fs::read_to_string(&path) {
            if !find_prohibited_matches(&text, &patterns).is_empty() {
                violations.push(format!("content violation: {rel}"));
            }
        }
    }

    // NEU-04: Scan generated SVG & overlay JSON outputs from M01 + sample demo
    for model in [
        load_model_fixture("process/M01_minimal.json"),
        pid_pipeline::sample_process_pump_model(),
    ] {
        let mut plan = compute_layout(&model);
        let _ = resolve_collisions(&mut plan);
        let rendered = render_experion_4k_svg(&plan).expect("render for NEU-04");
        if !find_prohibited_matches(&rendered.svg, &patterns).is_empty() {
            violations.push(format!(
                "generated SVG violation for {}",
                model.metadata.primary_tag
            ));
        }
        let manifest_json = serde_json::to_string(&rendered.overlay_manifest).unwrap();
        if !find_prohibited_matches(&manifest_json, &patterns).is_empty() {
            violations.push(format!(
                "generated manifest violation for {}",
                model.metadata.primary_tag
            ));
        }
    }

    assert!(
        violations.is_empty(),
        "NEU-01..NEU-04 neutrality violations found: {violations:#?}"
    );
}

#[test]
fn horizontal_vessel_psv_clearance_secondary_inbound_and_valve_labels_regression() {
    use pid_pipeline::ir::{
        AttachmentRef, ConnectorDirection, DisplayMetadata, EquipmentKind, EquipmentNode,
        InstrumentNode, LaneHint, OffPageConnector, PipeClass, SignalEdge, ValveKind, ValveNode,
        ZoneHint,
    };

    // Exercise all 5 findings from live horizontal storage vessel P&ID conversion:
    // 1) EquipmentKind::HorizontalVessel geometry & offline classification
    // 2) TopMid/FlareLine instrument clearing PSV + SET caption
    // 3) ControlModulating with long fail_mode ("PY-101A") renders label once, not twice
    // 4) Local field gauge clearing all Y_MAIN valves
    // 5) Secondary left-side Inbound connector routed with an orthogonal auxiliary pipe
    let model = HmiModel {
        metadata: DisplayMetadata {
            doc_number: "PID-REG-HV100".into(),
            revision: "0".into(),
            title: "HORIZONTAL STORAGE VESSEL REGRESSION".into(),
            primary_tag: "V-100".into(),
            module_code: "UNIT 100".into(),
            project_name: "QA".into(),
            equipment_rating: "ASME VIII".into(),
        },
        equipment: vec![EquipmentNode {
            tag: "V-100".into(),
            label: "HOT WATER STORAGE".into(),
            subtitle: "HORIZONTAL STORAGE VESSEL".into(),
            ref_doc: None,
            kind: EquipmentKind::HorizontalVessel,
            is_primary: true,
            motor_tag: None,
            motor_power: None,
            nozzles: vec!["N1".into(), "N2".into()],
            zone_hint: ZoneHint::MainProcess,
        }],
        valves: vec![
            ValveNode {
                tag: "V-1".into(),
                kind: ValveKind::ManualIsolation,
                line_ref: "HOT WATER".into(),
                lane_hint: LaneHint::Main,
                order: 1,
                normal_state: Some("N.C.".into()),
                spec_break: None,
                safety: None,
            },
            ValveNode {
                tag: "V-2".into(),
                kind: ValveKind::ManualIsolation,
                line_ref: "TO USERS".into(),
                lane_hint: LaneHint::Main,
                order: 2,
                normal_state: Some("N.C.".into()),
                spec_break: None,
                safety: None,
            },
            ValveNode {
                tag: "PV-101A".into(),
                kind: ValveKind::ControlModulating {
                    fail_mode: "PY-101A".into(),
                    size: String::new(),
                },
                line_ref: "NITROGEN".into(),
                lane_hint: LaneHint::Recycle,
                order: 1,
                normal_state: None,
                spec_break: None,
                safety: None,
            },
            ValveNode {
                tag: "PSV-101".into(),
                kind: ValveKind::PressureSafetyAngle {
                    setpoint: "10 barg".into(),
                    setting: None,
                    note: Some("RELIEF".into()),
                },
                line_ref: "VENT".into(),
                lane_hint: LaneHint::Flare,
                order: 1,
                normal_state: None,
                spec_break: None,
                safety: None,
            },
        ],
        instruments: vec![
            InstrumentNode {
                tag: "PIC-101".into(),
                transmitter_tag: Some("PT-101".into()),
                unit: "barg".into(),
                alarms: vec!["PAH".into()],
                alarm_limits: None,
                is_psd: false,
                safety: None,
                is_local_gauge: false,
                detail_note: None,
                linked_to: Some("V-100".into()),
                attached_to: AttachmentRef::FlareLine,
                controls_valve: Some("PV-101A".into()),
            },
            InstrumentNode {
                tag: "LG-2".into(),
                transmitter_tag: None,
                unit: String::new(),
                alarms: vec![],
                alarm_limits: None,
                is_psd: false,
                safety: None,
                is_local_gauge: true,
                detail_note: None,
                linked_to: Some("V-100".into()),
                attached_to: AttachmentRef::MainDischarge,
                controls_valve: None,
            },
        ],
        connectors: vec![
            OffPageConnector {
                direction: ConnectorDirection::Inbound,
                title: "HOT WATER".into(),
                line_number: "HW-100".into(),
                sheet_ref: "IN".into(),
                pipe_class: PipeClass::MainProcess,
                lane_hint: LaneHint::Main,
            },
            OffPageConnector {
                direction: ConnectorDirection::Inbound,
                title: "NITROGEN".into(),
                line_number: "N2-100".into(),
                sheet_ref: "N2".into(),
                pipe_class: PipeClass::AuxReliefLube,
                lane_hint: LaneHint::Recycle,
            },
            OffPageConnector {
                direction: ConnectorDirection::Outbound,
                title: "TO USERS".into(),
                line_number: "HW-OUT".into(),
                sheet_ref: "OUT".into(),
                pipe_class: PipeClass::MainProcess,
                lane_hint: LaneHint::Main,
            },
        ],
        control_signals: vec![SignalEdge {
            from_tag: "PIC-101".into(),
            to_tag: "PV-101A".into(),
            label: "PY-101A".into(),
            is_psd: false,
        }],
        ..Default::default()
    };

    let mut plan = compute_layout(&model);
    let audit = resolve_collisions(&mut plan);
    assert!(
        audit.residual_overlaps.is_empty(),
        "HorizontalVessel + PSV + FlareLine PIC + LG-2 must have 0 residual overlaps: {:?}",
        audit.residual_overlaps
    );
    assert!(
        plan.pipes.iter().any(|p| p.id == "pipe-aux-in-0"),
        "Secondary inbound connector (NITROGEN) must receive an orthogonal inlet pipe"
    );
    assert!(
        plan.equipment[0].body_rect.w > plan.equipment[0].body_rect.h,
        "HorizontalVessel must render wider than tall"
    );

    let rendered = render_experion_4k_svg(&plan).expect("render HorizontalVessel SVG");
    validate_svg_xml(&rendered.svg).expect("valid XML");
    assert_eq!(
        rendered.svg.matches(">PY-101A</text>").count(),
        1,
        "ControlModulating valve with long fail_mode must render 'PY-101A' once, never duplicated"
    );

    // Also verify offline classifier detects HorizontalVessel for storage tanks
    let offline = model_from_simple_instruments(
        "STORAGE",
        None,
        &[SimpleInstrumentInput {
            tag: "V-100".into(),
            function: "VESSEL".into(),
            description: "Hot Water Storage Vessel".into(),
            layer: "EQUIPMENT".into(),
            x_norm: Some(0.5),
            y_norm: Some(0.5),
            ..Default::default()
        }],
    );
    assert_eq!(offline.equipment[0].kind, EquipmentKind::HorizontalVessel);
}

#[test]
fn dual_train_symbols_multi_chip_recycle_zone_and_pipe_labels_regression() {
    use pid_pipeline::ir::{
        AttachmentRef, ConnectorDirection, DisplayMetadata, EquipmentKind, EquipmentNode,
        FlowElementNode, InstrumentNode, LaneHint, NavPackageNode, OffPageConnector, PipeClass,
        PipeEdge, SignalEdge, ValveKind, ValveNode, ZoneHint,
    };

    // Synthetic dual-train regression fixture covering:
    // 1) Separate TopLeft vs TopMid secondary equipment counters (HX-2 stays inside zone-top-mid)
    // 2) Nav package with 4 status_chips renders all 4 chips + 4 overlay_map entries (no .take(2) truncation)
    // 3) RecycleLine instruments placed in zone-top-right above Y_RECYCLE with clean top-down signals
    // 4) ShutdownActuated short fail_mode rendered once inside box (no duplication)
    // 5) Dedicated SolenoidThreeWay, RuptureDisc, and Venturi tube symbols
    // 6) Main suction vs discharge pipe labels never bleed into each other
    let model = HmiModel {
        metadata: DisplayMetadata {
            doc_number: "QA-DUAL-01".into(),
            revision: "0".into(),
            title: "DUAL-TRAIN PUMPING & HEAT EXCHANGE".into(),
            primary_tag: "P-201A".into(),
            module_code: "U200".into(),
            project_name: "QA SUITE".into(),
            equipment_rating: "DUAL".into(),
        },
        topology_confidence: TopologyConfidence::Confirmed,
        topology_verification: Default::default(),
        topology_notes: vec![],
        equipment: vec![
            EquipmentNode {
                tag: "P-201A".into(),
                label: "FEED PUMP A".into(),
                subtitle: "CENTRIFUGAL PUMP".into(),
                ref_doc: None,
                kind: EquipmentKind::CentrifugalPump,
                is_primary: true,
                motor_tag: Some("M-201A".into()),
                motor_power: None,
                nozzles: vec!["N1".into(), "N2".into()],
                zone_hint: ZoneHint::MainProcess,
            },
            EquipmentNode {
                tag: "TK-201".into(),
                label: "FEED TANK".into(),
                subtitle: "FEED TANK".into(),
                ref_doc: None,
                kind: EquipmentKind::VerticalVessel,
                is_primary: false,
                motor_tag: None,
                motor_power: None,
                nozzles: vec![],
                zone_hint: ZoneHint::TopLeft,
            },
            EquipmentNode {
                tag: "P-201B".into(),
                label: "FEED PUMP B".into(),
                subtitle: "STANDBY PUMP".into(),
                ref_doc: None,
                kind: EquipmentKind::CentrifugalPump,
                is_primary: false,
                motor_tag: None,
                motor_power: None,
                nozzles: vec![],
                zone_hint: ZoneHint::TopLeft,
            },
            EquipmentNode {
                tag: "E-201A".into(),
                label: "EXCHANGER A".into(),
                subtitle: "TRAIN 1 HX".into(),
                ref_doc: None,
                kind: EquipmentKind::HeatExchanger,
                is_primary: false,
                motor_tag: None,
                motor_power: None,
                nozzles: vec![],
                zone_hint: ZoneHint::TopMid,
            },
            EquipmentNode {
                tag: "E-201B".into(),
                label: "EXCHANGER B".into(),
                subtitle: "TRAIN 2 HX".into(),
                ref_doc: None,
                kind: EquipmentKind::HeatExchanger,
                is_primary: false,
                motor_tag: None,
                motor_power: None,
                nozzles: vec![],
                zone_hint: ZoneHint::TopMid,
            },
        ],
        nav_packages: vec![NavPackageNode {
            tag: "MCC-201".into(),
            title: "PUMPS & SOLENOIDS".into(),
            subtitle: "4-CHIP STATUS PANEL".into(),
            extra_lines: vec!["DUAL TRAIN STATUS".into()],
            target_sheet: None,
            show_nav_button: false,
            zone_hint: ZoneHint::BottomLeft,
            is_motor_panel: true,
            is_psd: false,
            safety: None,
            status_chips: vec![
                "P201A RUN".into(),
                "P201B RUN".into(),
                "SOV-A 3W".into(),
                "SOV-B 3W".into(),
            ],
        }],
        valves: vec![
            ValveNode {
                tag: "MOV-201".into(),
                kind: ValveKind::ShutdownActuated {
                    fail_mode: "FO".into(),
                    size: String::new(),
                    solenoid_tag: None,
                },
                line_ref: "SUCTION".into(),
                lane_hint: LaneHint::Main,
                order: 1,
                normal_state: None,
                spec_break: None,
                safety: None,
            },
            ValveNode {
                tag: "MOV-203".into(),
                kind: ValveKind::ShutdownActuated {
                    fail_mode: "FAI".into(),
                    size: String::new(),
                    solenoid_tag: None,
                },
                line_ref: "DISCHARGE".into(),
                lane_hint: LaneHint::Main,
                order: 2,
                normal_state: None,
                spec_break: None,
                safety: None,
            },
            ValveNode {
                tag: "TV-201A".into(),
                kind: ValveKind::ControlModulating {
                    fail_mode: "I/P".into(),
                    size: String::new(),
                },
                line_ref: "DISCHARGE".into(),
                lane_hint: LaneHint::Main,
                order: 3,
                normal_state: None,
                spec_break: None,
                safety: None,
            },
            ValveNode {
                tag: "SOV-201A".into(),
                kind: ValveKind::SolenoidThreeWay {
                    fail_mode: "3-WAY".into(),
                    size: String::new(),
                },
                line_ref: "DISCHARGE".into(),
                lane_hint: LaneHint::Main,
                order: 4,
                normal_state: None,
                spec_break: None,
                safety: None,
            },
            ValveNode {
                tag: "TV-201B".into(),
                kind: ValveKind::ControlModulating {
                    fail_mode: "I/P".into(),
                    size: String::new(),
                },
                line_ref: "RECYCLE".into(),
                lane_hint: LaneHint::Recycle,
                order: 1,
                normal_state: None,
                spec_break: None,
                safety: None,
            },
            ValveNode {
                tag: "SOV-201B".into(),
                kind: ValveKind::SolenoidThreeWay {
                    fail_mode: "3-WAY".into(),
                    size: String::new(),
                },
                line_ref: "RECYCLE".into(),
                lane_hint: LaneHint::Recycle,
                order: 2,
                normal_state: None,
                spec_break: None,
                safety: None,
            },
            ValveNode {
                tag: "PSV-201".into(),
                kind: ValveKind::PressureSafetyAngle {
                    setpoint: "10 barg".into(),
                    setting: None,
                    note: None,
                },
                line_ref: "RELIEF".into(),
                lane_hint: LaneHint::Flare,
                order: 1,
                normal_state: None,
                spec_break: None,
                safety: None,
            },
            ValveNode {
                tag: "PSE-201".into(),
                kind: ValveKind::RuptureDisc {
                    burst_pressure: "12 barg".into(),
                    burst_setting: None,
                },
                line_ref: "RELIEF".into(),
                lane_hint: LaneHint::Flare,
                order: 2,
                normal_state: None,
                spec_break: None,
                safety: None,
            },
        ],
        instruments: vec![
            InstrumentNode {
                tag: "FC-201A".into(),
                transmitter_tag: Some("FT-201A".into()),
                unit: String::new(),
                alarms: vec![],
                alarm_limits: None,
                is_psd: false,
                safety: None,
                is_local_gauge: false,
                detail_note: None,
                linked_to: Some("FE-201A".into()),
                attached_to: AttachmentRef::MainDischarge,
                controls_valve: None,
            },
            InstrumentNode {
                tag: "TIC-201A".into(),
                transmitter_tag: Some("TE-201A".into()),
                unit: String::new(),
                alarms: vec![],
                alarm_limits: None,
                is_psd: false,
                safety: None,
                is_local_gauge: false,
                detail_note: None,
                linked_to: None,
                attached_to: AttachmentRef::MainDischarge,
                controls_valve: Some("TV-201A".into()),
            },
            InstrumentNode {
                tag: "FC-201B".into(),
                transmitter_tag: Some("FT-201B".into()),
                unit: String::new(),
                alarms: vec![],
                alarm_limits: None,
                is_psd: false,
                safety: None,
                is_local_gauge: false,
                detail_note: None,
                linked_to: Some("FE-201B".into()),
                attached_to: AttachmentRef::RecycleLine,
                controls_valve: None,
            },
            InstrumentNode {
                tag: "TIC-201B".into(),
                transmitter_tag: Some("TE-201B".into()),
                unit: String::new(),
                alarms: vec![],
                alarm_limits: None,
                is_psd: false,
                safety: None,
                is_local_gauge: false,
                detail_note: None,
                linked_to: None,
                attached_to: AttachmentRef::RecycleLine,
                controls_valve: Some("TV-201B".into()),
            },
        ],
        flow_elements: vec![
            FlowElementNode {
                tag: "FE-201A".into(),
                element_type: "ORIFICE".into(),
                line_ref: "DISCHARGE".into(),
                lane_hint: LaneHint::Main,
                order: 1,
            },
            FlowElementNode {
                tag: "FE-201B".into(),
                element_type: "VENTURI".into(),
                line_ref: "RECYCLE".into(),
                lane_hint: LaneHint::Recycle,
                order: 1,
            },
        ],
        connectors: vec![
            OffPageConnector {
                direction: ConnectorDirection::Inbound,
                title: "FROM TANK".into(),
                line_number: "SUCTION-T1".into(),
                sheet_ref: "S1".into(),
                pipe_class: PipeClass::MainProcess,
                lane_hint: LaneHint::Main,
            },
            OffPageConnector {
                direction: ConnectorDirection::Inbound,
                title: "INST AIR".into(),
                line_number: "IA-SUPPLY".into(),
                sheet_ref: "IA".into(),
                pipe_class: PipeClass::AuxReliefLube,
                lane_hint: LaneHint::Recycle,
            },
            OffPageConnector {
                direction: ConnectorDirection::Outbound,
                title: "OUTLET T1".into(),
                line_number: "DISCH-T1".into(),
                sheet_ref: "S2".into(),
                pipe_class: PipeClass::MainProcess,
                lane_hint: LaneHint::Main,
            },
            OffPageConnector {
                direction: ConnectorDirection::Outbound,
                title: "OUTLET T2".into(),
                line_number: "DISCH-T2".into(),
                sheet_ref: "S3".into(),
                pipe_class: PipeClass::MainProcess,
                lane_hint: LaneHint::Recycle,
            },
            OffPageConnector {
                direction: ConnectorDirection::Outbound,
                title: "RELIEF HDR".into(),
                line_number: "REL-201".into(),
                sheet_ref: "RL".into(),
                pipe_class: PipeClass::AuxReliefLube,
                lane_hint: LaneHint::Flare,
            },
        ],
        pipes: vec![
            PipeEdge {
                id: "P-SUC-201".into(),
                line_number: "SUCTION-T1".into(),
                service_code: "PR".into(),
                class: PipeClass::MainProcess,
                from: "TK-201".into(),
                to: "P-201A".into(),
                lane_hint: LaneHint::Main,
                spec_break: None,
            },
            PipeEdge {
                id: "P-DIS-201".into(),
                line_number: "DISCHARGE-T1".into(),
                service_code: "PR".into(),
                class: PipeClass::MainProcess,
                from: "P-201A".into(),
                to: "OUTLET T1".into(),
                lane_hint: LaneHint::Main,
                spec_break: None,
            },
        ],
        control_signals: vec![
            SignalEdge {
                from_tag: "TIC-201A".into(),
                to_tag: "TV-201A".into(),
                label: "I/P".into(),
                is_psd: false,
            },
            SignalEdge {
                from_tag: "TIC-201B".into(),
                to_tag: "TV-201B".into(),
                label: "I/P".into(),
                is_psd: false,
            },
        ],
        design_specs: vec![("TRAINS".into(), "2x PARALLEL".into())],
        process_graph: None,
    };

    let mut plan = compute_layout(&model);
    let audit = resolve_collisions(&mut plan);
    assert!(
        audit.residual_overlaps.is_empty(),
        "Dual-train fixture with 5 equipment, 4-chip panel, and recycle instruments must have 0 overlaps: {:?}",
        audit.residual_overlaps
    );

    // 1) E-201B must stay strictly inside zone-top-mid (not overflow into zone-main-process)
    let z_top_mid = plan
        .zones
        .iter()
        .find(|z| z.id == "zone-top-mid")
        .expect("zone-top-mid")
        .rect;
    let e201b = plan
        .equipment
        .iter()
        .find(|e| e.node.tag == "E-201B")
        .expect("E-201B");
    assert!(
        e201b.body_rect.max_y() <= z_top_mid.max_y(),
        "Secondary TopMid equipment must not overflow below zone-top-mid"
    );

    // 2) RecycleLine instruments must sit in zone-top-right above Y_RECYCLE
    let fc2 = plan
        .instruments
        .iter()
        .find(|i| i.node.tag == "FC-201B")
        .expect("FC-201B");
    assert!(
        fc2.rect.max_y() < pid_pipeline::stage3_layout::Y_RECYCLE,
        "RecycleLine instrument FC-201B must sit above Y_RECYCLE, got y={}",
        fc2.rect.y
    );

    // 3) Discharge pipe must carry DISCHARGE-T1 (never fall back to SUCTION-T1)
    let disch_pipe = plan
        .pipes
        .iter()
        .find(|p| p.id == "pipe-main-discharge")
        .expect("pipe-main-discharge");
    assert_eq!(disch_pipe.line_number, "DISCHARGE-T1");

    // 4) Render SVG & verify all 4 status chips, deduplicated ShutdownActuated FO, Venturi, and RuptureDisc
    let rendered = render_experion_4k_svg(&plan).expect("render dual-train SVG");
    validate_svg_xml(&rendered.svg).expect("valid XML");
    let pkg_chips: Vec<_> = rendered
        .overlay_manifest
        .overlays
        .iter()
        .filter(|o| o.tag.starts_with("MCC-201:"))
        .collect();
    assert_eq!(
        pkg_chips.len(),
        4,
        "All 4 nav_package status_chips must be rendered and registered in overlay_map"
    );
    assert_eq!(
        rendered.svg.matches(">FO</text>").count(),
        1,
        "ShutdownActuated short fail_mode 'FO' must render once inside actuator box, never duplicated"
    );
    assert!(
        rendered.svg.contains(r#"data-element-type="venturi""#),
        "Venturi flow element must render dedicated Venturi SVG group"
    );
    assert!(
        rendered.svg.contains("BURST 12 barg"),
        "RuptureDisc must render dedicated burst pressure caption"
    );
    // Offline classifier detects RuptureDisc and Venturi automatically
    let offline = model_from_simple_instruments(
        "DUAL",
        None,
        &[
            SimpleInstrumentInput {
                tag: "PSE-201".into(),
                function: "SAFETY".into(),
                unit: "12 barg".into(),
                description: "Rupture Disc".into(),
                layer: "VALVES".into(),
                x_norm: Some(0.2),
                y_norm: Some(0.2),
                ..Default::default()
            },
            SimpleInstrumentInput {
                tag: "FE-201B".into(),
                function: "FLOW".into(),
                description: "Venturi Tube".into(),
                layer: "FLOW".into(),
                x_norm: Some(0.5),
                y_norm: Some(0.6),
                ..Default::default()
            },
        ],
    );
    assert!(offline
        .valves
        .iter()
        .any(|v| matches!(v.kind, ValveKind::RuptureDisc { .. })));
    assert!(offline
        .flow_elements
        .iter()
        .any(|f| f.element_type == "VENTURI"));
}

#[test]
fn p1_design_constants_font_alignment_and_unified_layout_finalization() {
    // P1 #2 & #3: SVG FONT_STACK starts with the exact PRIMARY_FONT_FAMILY used by resvg/usvg.
    assert_eq!(pid_pipeline::PRIMARY_FONT_FAMILY, "DejaVu Sans");
    assert!(
        pid_pipeline::FONT_STACK.starts_with(pid_pipeline::PRIMARY_FONT_FAMILY),
        "FONT_STACK ({}) must lead with PRIMARY_FONT_FAMILY ({})",
        pid_pipeline::FONT_STACK,
        pid_pipeline::PRIMARY_FONT_FAMILY
    );
    assert_eq!(
        pid_pipeline::stage5_svg::FONT_STACK,
        pid_pipeline::FONT_STACK
    );
    assert_eq!(
        pid_pipeline::stage3_layout::CANVAS_W,
        pid_pipeline::design_constants::CANVAS_W
    );
    assert_eq!(
        pid_pipeline::stage3_layout::ROUTE_CLEARANCE_PX,
        pid_pipeline::design_constants::ROUTE_CLEARANCE_PX
    );

    // P1 #1: Canonical flat-lane layout also runs unified finalize_layout_plan (detecting T-junctions/hops).
    let model = pid_pipeline::sample_process_pump_model();
    assert!(model.process_graph.is_none());
    let plan = compute_layout(&model);
    assert!(
        !plan.junction_dots.is_empty(),
        "Unified finalize_layout_plan must populate real T-junction dots on flat-lane layouts too"
    );
    let rendered = render_experion_4k_svg(&plan).expect("render SVG");
    assert!(
        rendered.svg.contains("DejaVu Sans"),
        "Rendered SVG must declare DejaVu Sans to match resvg rasterizer"
    );
}

#[tokio::test]
async fn p2_vlm_retry_recovers_from_transient_429_503_and_never_retries_401() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    let m08 = load_json_fixture("process/M08_partial_tiles.json");
    let tile0_json = m08["tiles"]["tile_0_left"].clone();

    // 1. Transient 429 then 503 then 200 -> recovers cleanly on 3rd attempt
    let attempts = Arc::new(AtomicUsize::new(0));
    let attempts_srv = attempts.clone();
    let tile_ok = tile0_json.clone();
    let server = spawn_local_mock_vlm(3, move |_req, _idx| {
        let n = attempts_srv.fetch_add(1, Ordering::SeqCst);
        match n {
            0 => (429, r#"{"error":"rate_limited"}"#.to_string(), 0),
            1 => (503, r#"{"error":"service_unavailable"}"#.to_string(), 0),
            _ => (200, wrap_openai_chat_content(&tile_ok), 0),
        }
    });

    let ingest = synthetic_ingest_with_tiles(&[TileKind::TileTopLeft]);
    let cfg = VlmConfig {
        endpoint_url: server.endpoint_url.clone(),
        api_key: "sk-retry-secret-999".into(),
        model: "mock-vlm".into(),
        timeout_secs: 10,
        require_complete_tiles: true,
        max_retries: 3,
        initial_backoff_ms: 15,
    };
    let (_model, audit) = extract_from_ingest_with_vlm(&ingest, &cfg, "RETRY")
        .await
        .expect("VLM extraction must recover after transient 429 + 503");
    assert!(audit.is_complete);
    assert_eq!(attempts.load(Ordering::SeqCst), 3);

    // 2. Non-retryable 401 fails immediately after 1 attempt without leaking API key
    let auth_attempts = Arc::new(AtomicUsize::new(0));
    let auth_srv = auth_attempts.clone();
    let server_401 = spawn_local_mock_vlm(1, move |_req, _idx| {
        auth_srv.fetch_add(1, Ordering::SeqCst);
        (
            401,
            r#"{"error":"invalid api key sk-retry-secret-999"}"#.to_string(),
            0,
        )
    });
    let cfg_401 = VlmConfig {
        endpoint_url: server_401.endpoint_url.clone(),
        ..cfg
    };
    let err = extract_from_ingest_with_vlm(&ingest, &cfg_401, "AUTH")
        .await
        .expect_err("HTTP 401 must fail immediately without retry");
    let msg = err.to_string();
    assert_eq!(
        auth_attempts.load(Ordering::SeqCst),
        1,
        "HTTP 401 must NOT be retried"
    );
    assert!(
        !msg.contains("sk-retry-secret-999"),
        "API key must never leak in retry/auth error: {msg}"
    );
}

#[test]
fn dense_offline_80_unassigned_tags_zero_overlaps_and_qa_gate_passes() {
    let mut inputs: Vec<SimpleInstrumentInput> = Vec::new();
    // 4 synthetic equipment items (primary pump + 3 auxiliary items)
    for (tag, func, desc) in [
        ("P-101A", "PUMP", "SYNTHETIC PROCESS PUMP A"),
        ("P-101B", "PUMP", "SYNTHETIC PROCESS PUMP B"),
        ("V-101", "VESSEL", "SYNTHETIC FEED DRUM"),
        ("E-101", "HEAT_EXCHANGER", "SYNTHETIC PROCESS COOLER"),
    ] {
        inputs.push(SimpleInstrumentInput {
            tag: tag.into(),
            function: func.into(),
            description: desc.into(),
            layer: "EQUIPMENT".into(),
            ..Default::default()
        });
    }
    // 1 PSV + 4 valves
    inputs.push(SimpleInstrumentInput {
        tag: "PSV-101".into(),
        function: "PSV".into(),
        description: "RELIEF VALVE".into(),
        layer: "VALVES".into(),
        ..Default::default()
    });
    for (tag, func) in [
        ("XV-101", "XV"),
        ("FV-101", "FV"),
        ("MOV-101", "MOV"),
        ("BDV-101", "BDV"),
    ] {
        inputs.push(SimpleInstrumentInput {
            tag: tag.into(),
            function: func.into(),
            description: "PROCESS VALVE".into(),
            layer: "VALVES".into(),
            ..Default::default()
        });
    }
    // 80 synthetic instruments with no hydraulic attachment (Unassigned)
    let prefixes = [
        ("PI", "barg"),
        ("TI", "C"),
        ("FI", "m3/h"),
        ("LI", "%"),
        ("AI", "ppm"),
        ("PIT", "barg"),
        ("TIT", "C"),
        ("FIT", "m3/h"),
        ("LIT", "%"),
        ("PDI", "bar"),
    ];
    for i in 0..80usize {
        let (pref, unit) = prefixes[i % prefixes.len()];
        let tag = format!("{pref}-{:04}", 1001 + i);
        inputs.push(SimpleInstrumentInput {
            tag,
            function: pref.into(),
            unit: unit.into(),
            description: format!("SYNTHETIC LOOP {:02}", i + 1),
            layer: "INSTRUMENTS".into(),
            ..Default::default()
        });
    }

    let model = model_from_simple_instruments("DENSE_80_SYNTHETIC", None, &inputs);
    assert_eq!(
        model.instruments.len(),
        80,
        "all 80 synthetic instruments must enter the IR"
    );

    let mut plan = compute_layout(&model);
    let audit = resolve_collisions(&mut plan);
    assert_eq!(
        plan.instruments.len(),
        80,
        "all 80 instruments must be placed without silent drops"
    );
    assert!(
        audit.residual_overlaps.is_empty(),
        "dense 80-instrument offline model must resolve to 0 residual overlaps, got {} (first: {:?})",
        audit.residual_overlaps.len(),
        audit.residual_overlaps.first()
    );

    let rendered = render_experion_4k_svg(&plan).expect("render dense 80-tag SVG");
    validate_svg_xml(&rendered.svg).expect("dense 80-tag SVG must be valid XML");
    let qa = pid_pipeline::validate_export_pre_write(&model, &plan, &audit, &rendered);
    assert!(
        qa.passed,
        "dense 80-instrument model must pass blocking QA Gate, got {} violations: {}",
        qa.blocking_violations.len(),
        qa.blocking_summary()
    );
}

#[test]
fn dense_multi_valve_3letter_equipment_and_upward_fe_signal_passes_qa_gate() {
    let mut inputs: Vec<SimpleInstrumentInput> = Vec::new();
    // 3-letter industrial equipment prefixes (heat exchangers & drums) + auxiliary strainers
    for (tag, func) in [
        ("HBG-2010A", "HBG"),
        ("HPL-2010B", "HPL"),
        ("MBD-2010", "MBD"),
        ("MBK-2011", "MBK"),
        ("SPS-201001", "SPS"),
    ] {
        inputs.push(SimpleInstrumentInput {
            tag: tag.into(),
            function: func.into(),
            ..Default::default()
        });
    }
    // 10 valves (dense SDVs + TVs + PSVs) + 1 primary flow element
    for (tag, func) in [
        ("SDV-2010-01", "SDV"),
        ("SDV-2010-08", "SDV"),
        ("SDV-2010-12", "SDV"),
        ("SDV-2010-18", "SDV"),
        ("SDV-2010-23", "SDV"),
        ("FV-2010-11A", "FV"),
        ("TV-2010-05", "TV"),
        ("PSV-2010-22", "PSV"),
        ("PSV-2010-30", "PSV"),
        ("PSV-2010-31", "PSV"),
        ("FE-2010-11", "FE"),
    ] {
        inputs.push(SimpleInstrumentInput {
            tag: tag.into(),
            function: func.into(),
            ..Default::default()
        });
    }
    // Flow instruments linked to FE-2010-11 (enough to spill into row below Y_MAIN) + dense Unassigned
    for tag in [
        "FIC-2010-11A",
        "FI-2010-11B",
        "FIT-2010-11A",
        "FT-2010-11B",
        "FI-2010-11C",
        "FI-2010-11D",
    ] {
        inputs.push(SimpleInstrumentInput {
            tag: tag.into(),
            function: tag.split('-').next().unwrap_or("FI").into(),
            unit: "m3/h".into(),
            ..Default::default()
        });
    }
    for i in 0..40usize {
        inputs.push(SimpleInstrumentInput {
            tag: format!("PI-2010-{:02}", 20 + i),
            function: "PI".into(),
            unit: "barg".into(),
            ..Default::default()
        });
    }

    let model = model_from_simple_instruments("DENSE_10VALVE_3LET_SYNTH", None, &inputs);
    // Major 3-letter equipment (HBG/HPL/MBD/MBK) must be recognized as equipment and promoted ahead of SPS
    assert_eq!(
        model.equipment.len(),
        5,
        "all 5 equipment items must be classified as equipment"
    );
    assert_eq!(
        model.metadata.primary_tag, "HBG-2010A",
        "major 3-letter heat exchanger must be promoted as primary ahead of SPS"
    );
    assert!(
        model
            .equipment
            .iter()
            .any(|e| e.tag == "MBK-2011" && e.kind == pid_pipeline::EquipmentKind::VerticalVessel),
        "MBK-2011 must classify as VerticalVessel"
    );

    let mut plan = compute_layout(&model);
    let audit = resolve_collisions(&mut plan);
    assert!(
        audit.residual_overlaps.is_empty(),
        "10-valve + 3-letter equipment layout must have 0 overlaps, got: {:?}",
        audit.residual_overlaps
    );
    let rendered = render_experion_4k_svg(&plan).expect("render SVG");
    let qa = pid_pipeline::validate_export_pre_write(&model, &plan, &audit, &rendered);
    assert!(
        qa.passed,
        "10-valve + upward FE signal layout must pass blocking QA Gate: {}",
        qa.blocking_summary()
    );
}

#[test]
fn rotating_and_vessel_3letter_equipment_promoted_over_zzz_packages() {
    let inputs = vec![
        SimpleInstrumentInput {
            tag: "ZZZ-3010A".into(),
            function: "ZZZ".into(),
            ..Default::default()
        },
        SimpleInstrumentInput {
            tag: "CBA-3010A".into(),
            function: "CBA".into(),
            ..Default::default()
        },
        SimpleInstrumentInput {
            tag: "PAT-3020A".into(),
            function: "PAT".into(),
            ..Default::default()
        },
        SimpleInstrumentInput {
            tag: "MAJ-3030A".into(),
            function: "MAJ".into(),
            ..Default::default()
        },
        SimpleInstrumentInput {
            tag: "MPC-3040A".into(),
            function: "MPC".into(),
            ..Default::default()
        },
        SimpleInstrumentInput {
            tag: "PI-3010-01".into(),
            function: "PI".into(),
            unit: "barg".into(),
            ..Default::default()
        },
    ];
    let model = model_from_simple_instruments("LOTE2_3LET_PRIORITY", None, &inputs);
    assert_eq!(model.equipment.len(), 5);
    assert_eq!(
        model.metadata.primary_tag, "CBA-3010A",
        "physical compressor CBA must be promoted ahead of ZZZ package"
    );
    assert!(model
        .equipment
        .iter()
        .any(|e| e.tag == "CBA-3010A" && e.kind == pid_pipeline::EquipmentKind::Compressor));
    assert!(model
        .equipment
        .iter()
        .any(|e| e.tag == "PAT-3020A" && e.kind == pid_pipeline::EquipmentKind::CentrifugalPump));
    assert!(model
        .equipment
        .iter()
        .any(|e| e.tag == "MAJ-3030A" && e.kind == pid_pipeline::EquipmentKind::VerticalVessel));
    assert!(model
        .equipment
        .iter()
        .any(|e| e.tag == "MPC-3040A" && e.kind == pid_pipeline::EquipmentKind::Generic));

    let mut plan = compute_layout(&model);
    let audit = resolve_collisions(&mut plan);
    assert!(audit.residual_overlaps.is_empty());
    let rendered = render_experion_4k_svg(&plan).expect("render SVG");
    let qa = pid_pipeline::validate_export_pre_write(&model, &plan, &audit, &rendered);
    assert!(qa.passed, "QA Gate failed: {}", qa.blocking_summary());
}
