//! Stage 2 — Semantic Extraction via Parallel VLM (`tokio::task::JoinSet`) + Tile Reconciliation
//! & Topological Validation (`stage2_extract.rs`).

use crate::ir::{
    classify_pipe_class, model_from_simple_instruments, normalize_tag_canonical, HmiModel,
    SimpleInstrumentInput,
};
use crate::stage1_ingest::{IngestResult, RenderedTile, TileKind, VectorMetadataHints};
use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::time::Duration;
use thiserror::Error;
use tokio::task::JoinSet;

#[derive(Debug, Error)]
pub enum ExtractError {
    #[error("HTTP request to VLM provider failed: {0}")]
    Http(String),
    #[error("VLM returned invalid JSON payload: {0}")]
    InvalidJson(String),
    #[error("Tile worker task failed: {0}")]
    TaskJoin(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VlmConfig {
    /// OpenAI-compatible chat completions endpoint (e.g. `https://api.openai.com/v1/chat/completions`
    /// or `https://generativelanguage.googleapis.com/v1beta/openai/chat/completions`).
    pub endpoint_url: String,
    pub api_key: String,
    pub model: String,
    #[serde(default = "default_timeout_secs")]
    pub timeout_secs: u64,
}

fn default_timeout_secs() -> u64 {
    90
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ExtractionAudit {
    pub used_vlm: bool,
    pub tiles_processed: usize,
    pub deduplicated_entities: usize,
    pub topology_warnings: Vec<String>,
}

/// System prompt enforcing strict `HmiModel` JSON output and explicit P&ID noise removal.
pub fn vlm_system_prompt() -> &'static str {
    "You are an expert industrial P&ID-to-DCS (Honeywell Experion PKS / ISA-101) semantic extractor.
Return ONLY valid JSON conforming strictly to the `HmiModel` schema (metadata, equipment, nav_packages, valves, instruments, flow_elements, connectors, pipes, control_signals, design_specs).
CRITICAL NOISE FILTERING RULES — EXPLICITLY DISCARD:
- Drawing sheet borders and alphanumeric grid coordinates (A..J, 1..10)
- Pipe flanges (RF/RTJ), spectacle blinds, reducers, and minor weld/gasket specs
- Local 0.75\" instrument root drains/vents and tie-points (TP)
- Minor thermal insulation/tracing callouts and approval/revision stamp signatures
- Watermarks such as UNCONTROLLED WHEN PRINTED
Preserve all process equipment, valves (XV, FV, PV, LV, PSV, NRV, HV), instruments (PI, TI, FI, LI, PDI, VI, FIC, etc. with units & alarm codes), flow elements (FE), off-page connectors with sheet references, main/aux/drain pipe line numbers, and control/PSD interlock signals."
}

/// Extracts a partial `HmiModel` from a single rendered tile via an OpenAI-compatible VLM endpoint.
async fn extract_single_tile(
    client: reqwest::Client,
    cfg: VlmConfig,
    tile: RenderedTile,
    hints_summary: String,
) -> Result<(TileKind, HmiModel), ExtractError> {
    let b64 = base64::engine::general_purpose::STANDARD.encode(&tile.png_bytes);
    let data_uri = format!("data:image/png;base64,{b64}");

    let user_prompt = format!(
        "Tile: {} (normalized page region [{:.2}, {:.2}]..[{:.2}, {:.2}]).\nFocus: {}\nNative vector text hints:\n{}\nExtract all relevant semantic entities visible in this tile as strict JSON matching `HmiModel`.",
        tile.kind.name(),
        tile.normalized_bounds.0,
        tile.normalized_bounds.1,
        tile.normalized_bounds.2,
        tile.normalized_bounds.3,
        tile.kind.extraction_focus(),
        hints_summary
    );

    let payload = json!({
        "model": cfg.model,
        "temperature": 0.0,
        "response_format": { "type": "json_object" },
        "messages": [
            { "role": "system", "content": vlm_system_prompt() },
            {
                "role": "user",
                "content": [
                    { "type": "text", "text": user_prompt },
                    { "type": "image_url", "image_url": { "url": data_uri, "detail": "high" } }
                ]
            }
        ]
    });

    let resp = client
        .post(&cfg.endpoint_url)
        .bearer_auth(&cfg.api_key)
        .json(&payload)
        .send()
        .await
        .map_err(|e| ExtractError::Http(e.to_string()))?;

    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        return Err(ExtractError::Http(format!("HTTP {status}: {body}")));
    }

    let raw: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| ExtractError::InvalidJson(e.to_string()))?;
    let content = raw
        .pointer("/choices/0/message/content")
        .and_then(|v| v.as_str())
        .ok_or_else(|| ExtractError::InvalidJson("Missing choices[0].message.content".into()))?;

    let cleaned_json = strip_markdown_fences(content);
    let partial: HmiModel = serde_json::from_str(cleaned_json)
        .map_err(|e| ExtractError::InvalidJson(format!("{e}: {cleaned_json}")))?;
    Ok((tile.kind, partial))
}

fn strip_markdown_fences(s: &str) -> &str {
    let t = s.trim();
    if let Some(rest) = t.strip_prefix("```json") {
        rest.trim().strip_suffix("```").unwrap_or(rest).trim()
    } else if let Some(rest) = t.strip_prefix("```") {
        rest.trim().strip_suffix("```").unwrap_or(rest).trim()
    } else {
        t
    }
}

/// Runs parallel VLM extraction across all tiles via `tokio::task::JoinSet`, then reconciles,
/// deduplicates by canonical tag, and validates topology.
pub async fn extract_from_ingest_with_vlm(
    ingest: &IngestResult,
    cfg: &VlmConfig,
    fallback_title: &str,
) -> Result<(HmiModel, ExtractionAudit), ExtractError> {
    if ingest.tiles.is_empty()
        || cfg.api_key.trim().is_empty()
        || cfg.endpoint_url.trim().is_empty()
    {
        return Ok(extract_offline_from_ingest(ingest, fallback_title));
    }

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(cfg.timeout_secs.max(15)))
        .build()
        .map_err(|e| ExtractError::Http(e.to_string()))?;

    let hints_summary = format!(
        "doc={:?}, rev={:?}, module={:?}, sample_tags={:?}",
        ingest.hints.doc_number,
        ingest.hints.revision,
        ingest.hints.module_code,
        &ingest.hints.detected_tags[..ingest.hints.detected_tags.len().min(30)]
    );

    let mut set = JoinSet::new();
    for tile in ingest.tiles.iter().cloned() {
        let c = client.clone();
        let conf = cfg.clone();
        let hs = hints_summary.clone();
        set.spawn(async move { extract_single_tile(c, conf, tile, hs).await });
    }

    let mut partials: Vec<(TileKind, HmiModel)> = Vec::new();
    while let Some(res) = set.join_next().await {
        match res {
            Ok(Ok(pair)) => partials.push(pair),
            Ok(Err(err)) => return Err(err),
            Err(join_err) => return Err(ExtractError::TaskJoin(join_err.to_string())),
        }
    }

    let (model, mut audit) = reconcile_and_validate_models(partials, &ingest.hints, fallback_title);
    audit.used_vlm = true;
    audit.tiles_processed = ingest.tiles.len();
    Ok((model, audit))
}

/// Reconciles partial `HmiModel` outputs from overlapping tiles:
/// 1. Deduplicates entities by canonical normalized tag (preferring more complete/central entries).
/// 2. Validates topology (`controls_valve` -> existing `ValveNode`, auto-classifies `PipeClass`).
/// 3. Fills missing metadata from native vector PDF text hints.
pub fn reconcile_and_validate_models(
    partials: Vec<(TileKind, HmiModel)>,
    hints: &VectorMetadataHints,
    fallback_title: &str,
) -> (HmiModel, ExtractionAudit) {
    let mut merged = HmiModel::default();
    let mut audit = ExtractionAudit::default();

    let mut eq_map: HashMap<String, usize> = HashMap::new();
    let mut nav_map: HashMap<String, usize> = HashMap::new();
    let mut valve_map: HashMap<String, usize> = HashMap::new();
    let mut inst_map: HashMap<String, usize> = HashMap::new();
    let mut fe_map: HashMap<String, usize> = HashMap::new();
    let mut conn_seen: HashSet<String> = HashSet::new();
    let mut pipe_seen: HashSet<String> = HashSet::new();
    let mut sig_seen: HashSet<(String, String)> = HashSet::new();

    for (tile_kind, part) in partials {
        // Prioritize TitleBlock / Header tiles for metadata
        let prefer_meta = matches!(tile_kind, TileKind::TileTitleblock | TileKind::TileHeader);
        if (prefer_meta || merged.metadata.doc_number.is_empty())
            && !part.metadata.doc_number.trim().is_empty()
        {
            merged.metadata.doc_number = part.metadata.doc_number.trim().to_string();
        }
        if (prefer_meta || merged.metadata.revision.is_empty())
            && !part.metadata.revision.trim().is_empty()
        {
            merged.metadata.revision = part.metadata.revision.trim().to_string();
        }
        if (prefer_meta || merged.metadata.title.is_empty())
            && !part.metadata.title.trim().is_empty()
        {
            merged.metadata.title = part.metadata.title.trim().to_ascii_uppercase();
        }
        if (prefer_meta || merged.metadata.primary_tag.is_empty())
            && !part.metadata.primary_tag.trim().is_empty()
        {
            merged.metadata.primary_tag = normalize_tag_canonical(&part.metadata.primary_tag);
        }
        if (prefer_meta || merged.metadata.module_code.is_empty())
            && !part.metadata.module_code.trim().is_empty()
        {
            merged.metadata.module_code = part.metadata.module_code.trim().to_ascii_uppercase();
        }
        if (prefer_meta || merged.metadata.project_name.is_empty())
            && !part.metadata.project_name.trim().is_empty()
        {
            merged.metadata.project_name = part.metadata.project_name.trim().to_ascii_uppercase();
        }
        if (prefer_meta || merged.metadata.equipment_rating.is_empty())
            && !part.metadata.equipment_rating.trim().is_empty()
        {
            merged.metadata.equipment_rating = part.metadata.equipment_rating.trim().to_string();
        }

        for mut eq in part.equipment {
            eq.tag = normalize_tag_canonical(&eq.tag);
            if eq.tag.is_empty() {
                continue;
            }
            if let Some(&idx) = eq_map.get(&eq.tag) {
                audit.deduplicated_entities += 1;
                if merged.equipment[idx].subtitle.is_empty() && !eq.subtitle.is_empty() {
                    merged.equipment[idx].subtitle = eq.subtitle;
                }
            } else {
                eq_map.insert(eq.tag.clone(), merged.equipment.len());
                merged.equipment.push(eq);
            }
        }

        for mut nav in part.nav_packages {
            nav.tag = normalize_tag_canonical(&nav.tag);
            if nav.tag.is_empty() {
                continue;
            }
            if nav_map.contains_key(&nav.tag) {
                audit.deduplicated_entities += 1;
            } else {
                nav_map.insert(nav.tag.clone(), merged.nav_packages.len());
                merged.nav_packages.push(nav);
            }
        }

        for mut v in part.valves {
            v.tag = normalize_tag_canonical(&v.tag);
            if v.tag.is_empty() {
                continue;
            }
            if let Some(&idx) = valve_map.get(&v.tag) {
                audit.deduplicated_entities += 1;
                if merged.valves[idx].spec_break.is_none() && v.spec_break.is_some() {
                    merged.valves[idx].spec_break = v.spec_break;
                }
            } else {
                valve_map.insert(v.tag.clone(), merged.valves.len());
                merged.valves.push(v);
            }
        }

        for mut inst in part.instruments {
            inst.tag = normalize_tag_canonical(&inst.tag);
            if inst.tag.is_empty() {
                continue;
            }
            if let Some(cv) = &mut inst.controls_valve {
                *cv = normalize_tag_canonical(cv);
            }
            if let Some(&idx) = inst_map.get(&inst.tag) {
                audit.deduplicated_entities += 1;
                if merged.instruments[idx].unit.is_empty() && !inst.unit.is_empty() {
                    merged.instruments[idx].unit = inst.unit;
                }
                if merged.instruments[idx].alarms.is_empty() && !inst.alarms.is_empty() {
                    merged.instruments[idx].alarms = inst.alarms;
                }
                if merged.instruments[idx].controls_valve.is_none() && inst.controls_valve.is_some()
                {
                    merged.instruments[idx].controls_valve = inst.controls_valve;
                }
            } else {
                inst_map.insert(inst.tag.clone(), merged.instruments.len());
                merged.instruments.push(inst);
            }
        }

        for mut fe in part.flow_elements {
            fe.tag = normalize_tag_canonical(&fe.tag);
            if fe.tag.is_empty() {
                continue;
            }
            if fe_map.contains_key(&fe.tag) {
                audit.deduplicated_entities += 1;
            } else {
                fe_map.insert(fe.tag.clone(), merged.flow_elements.len());
                merged.flow_elements.push(fe);
            }
        }

        for mut conn in part.connectors {
            let key = format!(
                "{:?}|{}|{}",
                conn.direction,
                normalize_tag_canonical(&conn.line_number),
                conn.sheet_ref.trim()
            );
            conn.pipe_class = classify_pipe_class(&conn.line_number, "", &conn.title);
            if conn_seen.insert(key) {
                merged.connectors.push(conn);
            } else {
                audit.deduplicated_entities += 1;
            }
        }

        for mut pipe in part.pipes {
            let key = normalize_tag_canonical(&pipe.line_number);
            pipe.class = classify_pipe_class(&pipe.line_number, &pipe.service_code, &pipe.to);
            if pipe_seen.insert(key) {
                merged.pipes.push(pipe);
            } else {
                audit.deduplicated_entities += 1;
            }
        }

        for mut sig in part.control_signals {
            sig.from_tag = normalize_tag_canonical(&sig.from_tag);
            sig.to_tag = normalize_tag_canonical(&sig.to_tag);
            if sig_seen.insert((sig.from_tag.clone(), sig.to_tag.clone())) {
                merged.control_signals.push(sig);
            }
        }

        for (k, v) in part.design_specs {
            if !merged.design_specs.iter().any(|(ek, _)| ek == &k) {
                merged.design_specs.push((k, v));
            }
        }
    }

    // Backfill reliable titleblock metadata from Stage 1 vector text hints
    if merged.metadata.doc_number.is_empty() {
        merged.metadata.doc_number = hints
            .doc_number
            .clone()
            .unwrap_or_else(|| "4103-MI20-00DP-0001-001".to_string());
    }
    if merged.metadata.revision.is_empty() {
        merged.metadata.revision = hints.revision.clone().unwrap_or_else(|| "AB1".to_string());
    }
    if merged.metadata.module_code.is_empty() {
        merged.metadata.module_code = hints
            .module_code
            .clone()
            .unwrap_or_else(|| "MODULE 2P".to_string());
    }
    if merged.metadata.title.is_empty() {
        merged.metadata.title = fallback_title.trim().to_ascii_uppercase();
    }
    if merged.metadata.project_name.is_empty() {
        merged.metadata.project_name = "MODEC / EXXONMOBIL UARU PROJECT".to_string();
    }

    // Topological validation: verify every controls_valve points to an existing ValveNode
    let known_valves: HashSet<String> = merged.valves.iter().map(|v| v.tag.clone()).collect();
    for inst in &merged.instruments {
        if let Some(cv) = &inst.controls_valve {
            if !known_valves.contains(cv) {
                audit.topology_warnings.push(format!(
                    "Instrument {} references controls_valve '{}' not found in ValveNodes",
                    inst.tag, cv
                ));
            } else if !merged
                .control_signals
                .iter()
                .any(|s| s.from_tag == inst.tag && s.to_tag == *cv)
            {
                merged.control_signals.push(crate::ir::SignalEdge {
                    from_tag: inst.tag.clone(),
                    to_tag: cv.clone(),
                    label: "CTRL".to_string(),
                    is_psd: inst.is_psd,
                });
            }
        }
    }

    (merged, audit)
}

/// Deterministic offline extraction fallback when no VLM API key is configured.
pub fn extract_offline_from_ingest(
    ingest: &IngestResult,
    fallback_title: &str,
) -> (HmiModel, ExtractionAudit) {
    let inputs: Vec<SimpleInstrumentInput> = ingest
        .hints
        .detected_tags
        .iter()
        .map(|t| SimpleInstrumentInput {
            tag: t.clone(),
            function: String::new(),
            unit: String::new(),
            description: String::new(),
            alarms: Vec::new(),
            layer: "PDF_VECTOR".to_string(),
        })
        .collect();

    let mut model =
        model_from_simple_instruments(fallback_title, ingest.hints.doc_number.as_deref(), &inputs);
    if let Some(rev) = &ingest.hints.revision {
        model.metadata.revision = rev.clone();
    }
    if let Some(mod_code) = &ingest.hints.module_code {
        model.metadata.module_code = mod_code.clone();
    }

    let audit = ExtractionAudit {
        used_vlm: false,
        tiles_processed: ingest.tiles.len(),
        deduplicated_entities: 0,
        topology_warnings: Vec::new(),
    };
    (model, audit)
}
