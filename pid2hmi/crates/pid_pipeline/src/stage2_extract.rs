//! Stage 2 — Semantic Extraction via Parallel VLM (`tokio::task::JoinSet`) + Tile Reconciliation
//! & Topological Validation (`stage2_extract.rs`).

use crate::ir::{
    classify_pipe_class, model_from_simple_instruments, normalize_tag_canonical,
    ExtractionCoverage, HmiModel, PipeClass, SafetyClassification, SafetyFunction,
    SimpleInstrumentInput, TopologyConfidence, TopologySource, TopologyVerification,
};
use crate::stage1_ingest::{IngestResult, RenderedTile, TileKind, VectorMetadataHints};
use base64::Engine;
use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs};
use std::sync::Arc;
use std::time::Duration;
use thiserror::Error;
use tokio::task::JoinSet;

#[derive(Debug, Error)]
pub enum ExtractError {
    #[error("VLM endpoint blocked by security policy: {0}")]
    EndpointPolicy(String),
    #[error("HTTP request to VLM provider failed: {0}")]
    Http(String),
    #[error("VLM returned invalid JSON payload: {0}")]
    InvalidJson(String),
    #[error(
        "Incomplete VLM extraction ({succeeded}/{expected} tiles succeeded; failed: {failed})"
    )]
    IncompleteExtraction {
        succeeded: usize,
        expected: usize,
        failed: String,
    },
    #[error("Tile worker task failed: {0}")]
    TaskJoin(String),
}

#[derive(Clone, Serialize, Deserialize)]
pub struct VlmConfig {
    /// OpenAI-compatible chat completions endpoint (e.g. `https://api.openai.com/v1/chat/completions`
    /// or `https://generativelanguage.googleapis.com/v1beta/openai/chat/completions`).
    pub endpoint_url: String,
    pub api_key: String,
    pub model: String,
    #[serde(default = "default_timeout_secs")]
    pub timeout_secs: u64,
    /// When `true`, abort extraction with `ExtractError::IncompleteExtraction` if any tile fails.
    #[serde(default)]
    pub require_complete_tiles: bool,
    /// Maximum number of retry attempts on transient HTTP (`408`/`429`/`500`/`502`/`503`/`504`)
    /// or transport errors (capped at 5; default 3).
    #[serde(default = "default_max_retries")]
    pub max_retries: u32,
    /// Initial exponential backoff delay in milliseconds before the first retry (default 500 ms).
    #[serde(default = "default_initial_backoff_ms")]
    pub initial_backoff_ms: u64,
}

impl Default for VlmConfig {
    fn default() -> Self {
        Self {
            endpoint_url: String::new(),
            api_key: String::new(),
            model: String::new(),
            timeout_secs: default_timeout_secs(),
            require_complete_tiles: false,
            max_retries: default_max_retries(),
            initial_backoff_ms: default_initial_backoff_ms(),
        }
    }
}

impl fmt::Debug for VlmConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlmConfig")
            .field("endpoint_url", &sanitize_url_for_log(&self.endpoint_url))
            .field("api_key", &"[REDACTED]")
            .field("model", &self.model)
            .field("timeout_secs", &self.timeout_secs)
            .field("require_complete_tiles", &self.require_complete_tiles)
            .field("max_retries", &self.max_retries)
            .field("initial_backoff_ms", &self.initial_backoff_ms)
            .finish()
    }
}

fn default_timeout_secs() -> u64 {
    90
}

fn default_max_retries() -> u32 {
    3
}

fn default_initial_backoff_ms() -> u64 {
    500
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ExtractionAudit {
    pub used_vlm: bool,
    pub tiles_processed: usize,
    #[serde(default)]
    pub tiles_expected: usize,
    #[serde(default)]
    pub failed_tiles: Vec<String>,
    #[serde(default)]
    pub is_complete: bool,
    pub deduplicated_entities: usize,
    #[serde(default)]
    pub entity_conflicts: Vec<String>,
    pub topology_warnings: Vec<String>,
}

/// Checks whether an IPv6 address is IPv4-mapped (`::ffff:a.b.c.d`) and extracts the IPv4 address.
fn ipv6_to_mapped_v4(v6: Ipv6Addr) -> Option<Ipv4Addr> {
    let seg = v6.segments();
    if seg[0..5] == [0, 0, 0, 0, 0] && seg[5] == 0xffff {
        let oct = v6.octets();
        Some(Ipv4Addr::new(oct[12], oct[13], oct[14], oct[15]))
    } else {
        None
    }
}

fn validate_resolved_ipv4(v4: Ipv4Addr, allow_loopback: bool) -> Result<(), ExtractError> {
    if v4.is_loopback() {
        if allow_loopback {
            return Ok(());
        }
        return Err(ExtractError::EndpointPolicy(
            "resolução para endereço loopback (127.0.0.0/8) bloqueada para endpoint remoto"
                .to_string(),
        ));
    }
    if v4.is_link_local() {
        return Err(ExtractError::EndpointPolicy(
            "acesso a endereço link-local / metadados de nuvem (169.254.0.0/16) bloqueado"
                .to_string(),
        ));
    }
    let oct = v4.octets();
    if v4.is_unspecified() || v4.is_broadcast() || v4.is_multicast() || oct[0] == 0 {
        return Err(ExtractError::EndpointPolicy(
            "endereço IP reservado (unspecified/broadcast/multicast) bloqueado".to_string(),
        ));
    }
    let is_cgnat = oct[0] == 100 && (oct[1] & 0xc0) == 64;
    let is_benchmark = oct[0] == 198 && (oct[1] & 0xfe) == 18;
    let is_reserved_high = oct[0] >= 240;
    if v4.is_private() || is_cgnat || is_benchmark || is_reserved_high {
        return Err(ExtractError::EndpointPolicy(
            "acesso a faixa IP privada/reservada (RFC 1918 / CGNAT / benchmark / reservada) bloqueado para endpoint VLM"
                .to_string(),
        ));
    }
    Ok(())
}

/// Validates a single literal or DNS-resolved [`IpAddr`] against SSRF / DNS-rebinding guardrails.
///
/// Rejects:
/// - Cloud metadata / link-local (`169.254.0.0/16`, `fe80::/10`)
/// - RFC 1918 private (`10/8`, `172.16/12`, `192.168/16`), CGNAT (`100.64/10`), benchmark (`198.18/15`), reserved (`240/4`)
/// - Unspecified (`0.0.0.0`, `0.0.0.0/8`, `::`), multicast, broadcast
/// - IPv6 ULA (`fc00::/7`), site-local (`fec0::/10`), NAT64 (`64:ff9b::/96`), 6to4 (`2002::/16`),
///   IPv4-compatible (`::/96`), and IPv4-mapped IPv6 (`::ffff:0:0/96`)
/// - Loopback (`127.0.0.0/8`, `::1`) unless `allow_loopback` is explicitly `true`
///   (authorized only when the original endpoint host is literal `localhost`, `127.0.0.1`, or `::1`).
pub fn validate_resolved_ip(ip: IpAddr, allow_loopback: bool) -> Result<(), ExtractError> {
    match ip {
        IpAddr::V4(v4) => validate_resolved_ipv4(v4, allow_loopback),
        IpAddr::V6(v6) => {
            if ipv6_to_mapped_v4(v6).is_some() {
                return Err(ExtractError::EndpointPolicy(
                    "endereço IPv6 IPv4-mapped (::ffff:...) bloqueado para endpoint VLM"
                        .to_string(),
                ));
            }
            if v6.is_loopback() {
                if allow_loopback {
                    return Ok(());
                }
                return Err(ExtractError::EndpointPolicy(
                    "resolução para endereço IPv6 loopback (::1) bloqueada para endpoint remoto"
                        .to_string(),
                ));
            }
            let seg = v6.segments();
            let seg0 = seg[0];
            let is_link_local = (seg0 & 0xffc0) == 0xfe80;
            let is_site_local = (seg0 & 0xffc0) == 0xfec0;
            let is_ula = (seg0 & 0xfe00) == 0xfc00;
            let is_nat64 = seg[0] == 0x0064 && seg[1] == 0xff9b;
            let is_6to4 = seg0 == 0x2002;
            let is_ipv4_compat = seg[0..6] == [0, 0, 0, 0, 0, 0];
            let is_doc = seg[0] == 0x2001 && seg[1] == 0x0db8;
            if v6.is_unspecified()
                || v6.is_multicast()
                || is_link_local
                || is_site_local
                || is_ula
                || is_nat64
                || is_6to4
                || is_ipv4_compat
                || is_doc
            {
                return Err(ExtractError::EndpointPolicy(
                    "endereço IPv6 reservado/link-local/privado/tunelado bloqueado para endpoint VLM"
                        .to_string(),
                ));
            }
            Ok(())
        }
    }
}

/// Validates every [`SocketAddr`] returned by DNS resolution so mixed/rebound records cannot
/// slip a private, link-local, metadata, or unauthorized loopback IP into the HTTP transport.
fn validate_resolved_addrs(
    addrs: impl IntoIterator<Item = SocketAddr>,
    allow_loopback: bool,
) -> Result<Vec<SocketAddr>, ExtractError> {
    let mut validated = Vec::new();
    for addr in addrs {
        validate_resolved_ip(addr.ip(), allow_loopback)?;
        validated.push(addr);
    }
    if validated.is_empty() {
        return Err(ExtractError::EndpointPolicy(
            "resolução DNS não retornou nenhum endereço IP válido".to_string(),
        ));
    }
    Ok(validated)
}

type DnsLookupFn = dyn Fn(&str) -> Result<Vec<SocketAddr>, std::io::Error> + Send + Sync + 'static;

/// Custom `reqwest::dns::Resolve` that resolves the host, validates **all** returned IPs via
/// [`validate_resolved_ip`], and hands only the validated `SocketAddr`s directly to `reqwest`
/// (pinning the connection address and preventing DNS rebinding).
struct SafeVlmDnsResolver {
    allow_loopback: bool,
    lookup: Arc<DnsLookupFn>,
}

impl SafeVlmDnsResolver {
    fn system(allow_loopback: bool) -> Self {
        Self {
            allow_loopback,
            lookup: Arc::new(|host: &str| Ok((host, 0u16).to_socket_addrs()?.collect())),
        }
    }

    #[cfg(test)]
    fn with_lookup<F>(allow_loopback: bool, lookup: F) -> Self
    where
        F: Fn(&str) -> Result<Vec<SocketAddr>, std::io::Error> + Send + Sync + 'static,
    {
        Self {
            allow_loopback,
            lookup: Arc::new(lookup),
        }
    }
}

impl Resolve for SafeVlmDnsResolver {
    fn resolve(&self, name: Name) -> Resolving {
        let host = name.as_str().to_string();
        let allow_loopback = self.allow_loopback;
        let lookup = Arc::clone(&self.lookup);
        Box::pin(async move {
            let raw_addrs = tokio::task::spawn_blocking(move || (lookup)(&host))
                .await
                .map_err(|e| -> Box<dyn std::error::Error + Send + Sync> { Box::new(e) })?
                .map_err(|e| -> Box<dyn std::error::Error + Send + Sync> { Box::new(e) })?;
            let validated = validate_resolved_addrs(raw_addrs, allow_loopback)
                .map_err(|e| -> Box<dyn std::error::Error + Send + Sync> { Box::new(e) })?;
            Ok(Box::new(validated.into_iter()) as Addrs)
        })
    }
}

fn validate_vlm_endpoint_details(endpoint_url: &str) -> Result<bool, ExtractError> {
    let trimmed = endpoint_url.trim();
    if trimmed.is_empty() {
        return Err(ExtractError::EndpointPolicy(
            "endpoint_url vazio".to_string(),
        ));
    }
    let url = reqwest::Url::parse(trimmed)
        .map_err(|_| ExtractError::EndpointPolicy("endpoint_url inválido".to_string()))?;

    let is_https = match url.scheme() {
        "https" => true,
        "http" => false,
        _ => {
            return Err(ExtractError::EndpointPolicy(
                "apenas esquemas https:// (ou http:// em localhost) são permitidos".to_string(),
            ));
        }
    };

    if !url.username().is_empty() || url.password().is_some() {
        return Err(ExtractError::EndpointPolicy(
            "credenciais embutidas na URL do endpoint VLM não são permitidas".to_string(),
        ));
    }

    let raw_host = url
        .host_str()
        .ok_or_else(|| ExtractError::EndpointPolicy("host ausente no endpoint VLM".to_string()))?;
    let host_clean = raw_host
        .trim_start_matches('[')
        .trim_end_matches(']')
        .to_ascii_lowercase();
    if host_clean.is_empty() {
        return Err(ExtractError::EndpointPolicy(
            "host ausente no endpoint VLM".to_string(),
        ));
    }

    if host_clean == "169.254.169.254"
        || host_clean == "metadata.google.internal"
        || host_clean == "metadata.goog"
        || host_clean.ends_with(".metadata.google.internal")
        || host_clean.starts_with("169.254.")
    {
        return Err(ExtractError::EndpointPolicy(
            "acesso a endereço de metadados de nuvem bloqueado".to_string(),
        ));
    }

    let is_literal_loopback =
        host_clean == "localhost" || host_clean == "127.0.0.1" || host_clean == "::1";

    if let Ok(ip) = host_clean.parse::<IpAddr>() {
        validate_resolved_ip(ip, is_literal_loopback)?;
    }

    if !is_https && !is_literal_loopback {
        return Err(ExtractError::EndpointPolicy(
            "endpoint remoto exige HTTPS (http:// permitido apenas para localhost/127.0.0.1/::1)"
                .to_string(),
        ));
    }

    Ok(is_literal_loopback)
}

/// Validates a VLM endpoint URL against transport and SSRF guardrails:
/// - Parses strictly via `reqwest::Url::parse`.
/// - Must use `https://` for remote endpoints (`http://` allowed exclusively for literal loopback
///   `localhost`, `127.0.0.1`, or `::1`).
/// - Rejects embedded credentials (`user:pass@host`).
/// - Rejects cloud metadata hosts (`169.254.169.254`, `metadata.google.internal`, `metadata.goog`),
///   link-local (`169.254.0.0/16`, `fe80::/10`), unspecified (`0.0.0.0`, `::`), multicast, broadcast,
///   IPv4-mapped IPv6 (`::ffff:...`), RFC 1918 private ranges, and IPv6 ULA (`fc00::/7`).
/// - At connection time, [`SafeVlmDnsResolver`] additionally validates every DNS-resolved IP via
///   [`validate_resolved_ip`] and pins the validated address(es) to prevent DNS rebinding.
pub fn validate_vlm_endpoint(endpoint_url: &str) -> Result<(), ExtractError> {
    validate_vlm_endpoint_details(endpoint_url).map(|_| ())
}

/// Strips query strings and credentials from a URL for safe logging.
pub fn sanitize_url_for_log(url: &str) -> String {
    let without_query = url.split('?').next().unwrap_or(url);
    if let Some((scheme, rest)) = without_query.split_once("://") {
        let cleaned_rest = if let Some((_, after_at)) = rest.split_once('@') {
            after_at
        } else {
            rest
        };
        format!("{scheme}://{cleaned_rest}")
    } else {
        without_query.to_string()
    }
}

/// Sanitizes error strings before returning or logging so API keys, bearer tokens,
/// query secrets, and raw P&ID/HTTP payloads are never leaked.
pub fn sanitize_error_text(raw: &str, api_key: &str) -> String {
    let mut s = raw.to_string();
    let key = api_key.trim();
    if !key.is_empty() {
        s = s.replace(key, "[REDACTED]");
    }
    // Redact Bearer tokens and sk-* / ghp_* / AIza* style secrets
    let mut out = String::with_capacity(s.len());
    let mut word = String::new();
    let flush_word = |w: &mut String, dst: &mut String, prev_was_bearer: &mut bool| {
        if w.is_empty() {
            return;
        }
        let low = w.to_ascii_lowercase();
        if *prev_was_bearer {
            dst.push_str("[REDACTED]");
            *prev_was_bearer = false;
        } else if low == "bearer" || low == "bearer:" {
            dst.push_str(if low.ends_with(':') {
                "Bearer:"
            } else {
                "Bearer"
            });
            *prev_was_bearer = true;
        } else if low.starts_with("sk-")
            || low.starts_with("aiza")
            || low.starts_with("ghp_")
            || low.starts_with("xoxb-")
            || low.contains("api_key=")
            || low.contains("apikey=")
            || low.contains("token=")
            || low.contains("key=")
        {
            if let Some((prefix, _)) = w.split_once('?') {
                dst.push_str(prefix);
                dst.push_str("?[REDACTED]");
            } else {
                dst.push_str("[REDACTED]");
            }
        } else {
            dst.push_str(w);
        }
        w.clear();
    };
    let mut prev_bearer = false;
    for c in s.chars() {
        if c.is_whitespace() || matches!(c, '"' | '\'' | ',' | ';' | ')' | '(' | '}' | '{') {
            flush_word(&mut word, &mut out, &mut prev_bearer);
            out.push(c);
        } else {
            word.push(c);
        }
    }
    flush_word(&mut word, &mut out, &mut prev_bearer);
    // Keep error concise so full payloads are never dumped
    const MAX_LEN: usize = 240;
    if out.chars().count() > MAX_LEN {
        let truncated: String = out.chars().take(MAX_LEN).collect();
        format!("{truncated}… [redacted/truncated]")
    } else {
        out
    }
}

/// System prompt enforcing strict `HmiModel` JSON output and explicit P&ID noise removal.
pub fn vlm_system_prompt() -> &'static str {
    r#"You are an expert industrial P&ID-to-DCS (Honeywell Experion PKS / ISA-101) semantic extractor.
Return ONLY valid JSON conforming strictly to the `HmiModel` schema:
{
  "metadata": { "doc_number": "", "revision": "", "title": "", "primary_tag": "", "module_code": "", "project_name": "", "equipment_rating": "" },
  "equipment": [{ "tag": "P-101", "label": "FEED PUMP", "subtitle": "", "ref_doc": null, "kind": "centrifugal_pump|duplex_filter|vertical_vessel|horizontal_vessel|heat_exchanger|compressor|tank|generic", "is_primary": true, "motor_tag": null, "motor_power": null, "nozzles": ["N1","N2"], "zone_hint": "main_process|top_mid" }],
  "nav_packages": [{ "tag": "", "title": "", "subtitle": "", "extra_lines": [], "target_sheet": null, "show_nav_button": true, "zone_hint": "top_left|top_mid|main_process", "is_motor_panel": false, "is_psd": false, "status_chips": [] }],
  "valves": [{ "tag": "XV-101", "kind": { "type": "manual_isolation|check_non_return|shutdown_actuated|motor_operated|control_modulating|pressure_safety_angle|solenoid_two_way|solenoid_three_way|rupture_disc", "fail_mode": "", "size": "", "setpoint": "", "burst_pressure": "" }, "line_ref": "", "lane_hint": "main|recycle|flare|drain1|drain2|drain3", "order": 1, "normal_state": null, "spec_break": null, "safety": null }],
  "instruments": [{ "tag": "PI-101", "transmitter_tag": "PIT", "unit": "barg", "alarms": ["PAH","PAL"], "alarm_limits": null, "is_psd": false, "safety": null, "is_local_gauge": false, "detail_note": null, "linked_to": null, "attached_to": { "kind": "unassigned|main_suction|main_discharge|recycle_line|flare_line|drain_line|equipment|valve|aux_zone", "zone": "top_left|top_mid|top_right|main_process|discharge_drains|bottom_left" }, "controls_valve": null }],
  "flow_elements": [{ "tag": "FE-101", "element_type": "FE|ORIFICE|VENTURI", "line_ref": "", "lane_hint": "main|recycle", "order": 1 }],
  "connectors": [{ "direction": "inbound|outbound", "title": "", "line_number": "", "sheet_ref": "", "pipe_class": "main_process|aux_relief_lube|drain|utility|sample", "lane_hint": "main|recycle|flare|drain1|drain2|drain3" }],
  "pipes": [{ "id": "p-1", "line_number": "", "service_code": "", "class": "main_process|aux_relief_lube|drain|utility|sample", "from": "", "to": "", "lane_hint": "main|recycle|flare|drain1|drain2|drain3", "spec_break": null }],
  "control_signals": [{ "from_tag": "FIC-101", "to_tag": "FV-101", "label": "CTRL", "is_psd": false }],
  "design_specs": [["KEY", "VALUE"]]
}
CRITICAL SAFETY & FIDELITY RULES — NEVER FABRICATE MISSING ENGINEERING DATA:
- NEVER set "is_psd": true unless PSD/ESD/SIS shutdown function is EXPLICITLY shown in the P&ID (HH/LL alarms or XV/ZS tags alone are NOT PSD).
- NEVER invent valve "fail_mode" (FC/FO/FL): leave "" when not explicitly annotated on the P&ID.
- NEVER invent PSV "setpoint" or Rupture Disc "burst_pressure": leave "" when no numeric pressure setting is visible.
- NEVER guess instrument hydraulic connection: use { "kind": "unassigned" } when attachment cannot be confirmed visually.
CRITICAL NOISE FILTERING RULES — EXPLICITLY DISCARD:
- Drawing sheet borders and alphanumeric grid coordinates (A..J, 1..10)
- Pipe flanges (RF/RTJ), spectacle blinds, reducers, and minor weld/gasket specs
- Local 0.75" instrument root drains/vents and tie-points (TP)
- Minor thermal insulation/tracing callouts and approval/revision stamp signatures
- Watermarks such as UNCONTROLLED WHEN PRINTED
Preserve all process equipment, valves (XV, MOV, SOV, FV, PV, LV, PSV, NRV, HV), instruments (PI, TI, FI, LI, PDI, VI, FIC, etc. with units & alarm codes), flow elements (FE), off-page connectors with sheet references, main/aux/drain pipe line numbers, and explicitly drawn control/interlock signals."#
}

fn is_retryable_status(status: reqwest::StatusCode) -> bool {
    matches!(status.as_u16(), 408 | 429 | 500 | 502 | 503 | 504)
}

fn compute_retry_delay(
    attempt: u32,
    initial_backoff_ms: u64,
    retry_after_secs: Option<u64>,
) -> std::time::Duration {
    const MAX_BACKOFF_MS: u64 = 30_000;
    let base_ms = initial_backoff_ms.clamp(5, MAX_BACKOFF_MS);
    let exp_ms = base_ms
        .saturating_mul(1u64.checked_shl(attempt.min(10)).unwrap_or(1024))
        .min(MAX_BACKOFF_MS);
    let chosen_ms = match retry_after_secs {
        Some(secs) => secs.saturating_mul(1000).clamp(base_ms, MAX_BACKOFF_MS),
        None => exp_ms,
    };
    std::time::Duration::from_millis(chosen_ms)
}

/// Extracts a partial `HmiModel` from a single rendered tile via an OpenAI-compatible VLM endpoint,
/// retrying transient HTTP (`408`/`429`/`500`/`502`/`503`/`504`) and network errors with
/// exponential backoff (honoring `Retry-After` headers when supplied).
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

    let max_retries = cfg.max_retries.min(5);
    let mut attempt: u32 = 0;

    let resp = loop {
        let mut req = client.post(&cfg.endpoint_url).json(&payload);
        if !cfg.api_key.trim().is_empty() {
            req = req.bearer_auth(&cfg.api_key);
        }
        match req.send().await {
            Ok(resp) if resp.status().is_success() => break resp,
            Ok(resp) => {
                let status = resp.status();
                let retry_after = resp
                    .headers()
                    .get(reqwest::header::RETRY_AFTER)
                    .and_then(|v| v.to_str().ok())
                    .and_then(|s| s.trim().parse::<u64>().ok());
                // Do NOT read unbounded error bodies or echo raw response content
                drop(resp);
                if is_retryable_status(status) && attempt < max_retries {
                    let delay = compute_retry_delay(attempt, cfg.initial_backoff_ms, retry_after);
                    tokio::time::sleep(delay).await;
                    attempt += 1;
                    continue;
                }
                return Err(ExtractError::Http(format!(
                    "HTTP {status} from {} after {} attempt(s) (response body omitted for security)",
                    sanitize_url_for_log(&cfg.endpoint_url),
                    attempt + 1
                )));
            }
            Err(e) => {
                if let Some(policy_msg) = extract_endpoint_policy_from_error(&e) {
                    return Err(ExtractError::EndpointPolicy(policy_msg));
                }
                if attempt < max_retries && (e.is_timeout() || e.is_connect() || e.is_request()) {
                    let delay = compute_retry_delay(attempt, cfg.initial_backoff_ms, None);
                    tokio::time::sleep(delay).await;
                    attempt += 1;
                    continue;
                }
                return Err(ExtractError::Http(sanitize_error_text(
                    &e.to_string(),
                    &cfg.api_key,
                )));
            }
        }
    };

    const MAX_VLM_RESPONSE_BYTES: usize = 8 * 1024 * 1024;
    let body_bytes = read_response_capped(resp, MAX_VLM_RESPONSE_BYTES, &cfg.api_key).await?;
    let raw: serde_json::Value = serde_json::from_slice(&body_bytes).map_err(|e| {
        ExtractError::InvalidJson(sanitize_error_text(&e.to_string(), &cfg.api_key))
    })?;
    let content = extract_message_content(&raw)
        .ok_or_else(|| ExtractError::InvalidJson("Missing choices[0].message.content".into()))?;

    let cleaned_json = strip_markdown_fences(&content);
    if cleaned_json.is_empty() {
        return Err(ExtractError::InvalidJson(
            "Empty JSON content returned by VLM".into(),
        ));
    }
    let partial: HmiModel = serde_json::from_str(cleaned_json).map_err(|e| {
        // Do NOT include raw cleaned_json (may contain confidential P&ID data)
        ExtractError::InvalidJson(format!(
            "JSON schema parse error at line {}, column {} (payload omitted)",
            e.line(),
            e.column()
        ))
    })?;
    Ok((tile.kind, partial))
}

async fn read_response_capped(
    mut resp: reqwest::Response,
    max_bytes: usize,
    api_key: &str,
) -> Result<Vec<u8>, ExtractError> {
    if let Some(len) = resp.content_length() {
        if len > max_bytes as u64 {
            return Err(ExtractError::InvalidJson(format!(
                "VLM response exceeds maximum allowed size ({max_bytes} bytes)"
            )));
        }
    }
    let mut buf = Vec::new();
    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| ExtractError::Http(sanitize_error_text(&e.to_string(), api_key)))?
    {
        if buf.len().saturating_add(chunk.len()) > max_bytes {
            return Err(ExtractError::InvalidJson(format!(
                "VLM response exceeds maximum allowed size ({max_bytes} bytes)"
            )));
        }
        buf.extend_from_slice(&chunk);
    }
    Ok(buf)
}

fn extract_message_content(raw: &serde_json::Value) -> Option<String> {
    let val = raw.pointer("/choices/0/message/content")?;
    if let Some(s) = val.as_str() {
        return Some(s.to_string());
    }
    if let Some(arr) = val.as_array() {
        let mut combined = String::new();
        for item in arr {
            if let Some(txt) = item.get("text").and_then(|v| v.as_str()) {
                if !combined.is_empty() {
                    combined.push('\n');
                }
                combined.push_str(txt);
            }
        }
        if !combined.is_empty() {
            return Some(combined);
        }
    }
    None
}

fn strip_markdown_fences(s: &str) -> &str {
    let t = s.trim();
    // Handle optional prose before/after a fenced markdown block (` ```json ` / ` ```JSON ` / ` ``` `)
    if let Some(fence_start) = t.find("```") {
        let after_ticks = &t[fence_start + 3..];
        let after_lang = if let Some(nl) = after_ticks.find('\n') {
            let lang = after_ticks[..nl].trim();
            if lang.is_empty() || lang.eq_ignore_ascii_case("json") {
                &after_ticks[nl + 1..]
            } else {
                after_ticks
            }
        } else {
            after_ticks
        };
        if let Some(fence_end) = after_lang.rfind("```") {
            return after_lang[..fence_end].trim();
        }
        return after_lang.trim();
    }
    // Fallback: extract outermost JSON object when surrounded by brief explanatory prose
    if !t.starts_with('{') {
        if let (Some(start), Some(end)) = (t.find('{'), t.rfind('}')) {
            if start < end {
                return t[start..=end].trim();
            }
        }
    }
    t
}

fn extract_endpoint_policy_from_error(err: &dyn std::error::Error) -> Option<String> {
    let mut cur: Option<&(dyn std::error::Error + 'static)> = err.source();
    while let Some(src) = cur {
        if let Some(ExtractError::EndpointPolicy(msg)) = src.downcast_ref::<ExtractError>() {
            return Some(msg.clone());
        }
        cur = src.source();
    }
    None
}

/// Builds the hardened VLM HTTP client with redirects disabled (anti-3xx SSRF) and a custom
/// post-DNS-resolution IP validator (`SafeVlmDnsResolver`) that pins validated addresses to
/// prevent DNS-rebinding and hostname-based SSRF.
fn build_vlm_http_client(
    timeout_secs: u64,
    api_key: &str,
    allow_loopback: bool,
) -> Result<reqwest::Client, ExtractError> {
    build_vlm_http_client_with_resolver(
        timeout_secs,
        api_key,
        Arc::new(SafeVlmDnsResolver::system(allow_loopback)),
    )
}

fn build_vlm_http_client_with_resolver<R: Resolve + 'static>(
    timeout_secs: u64,
    api_key: &str,
    resolver: Arc<R>,
) -> Result<reqwest::Client, ExtractError> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(timeout_secs.max(5)))
        .redirect(reqwest::redirect::Policy::none())
        .dns_resolver(resolver)
        .build()
        .map_err(|e| ExtractError::Http(sanitize_error_text(&e.to_string(), api_key)))
}

/// Runs parallel VLM extraction across all tiles via `tokio::task::JoinSet`, then reconciles,
/// deduplicates deterministically, detects conflicts, and validates topology.
pub async fn extract_from_ingest_with_vlm(
    ingest: &IngestResult,
    cfg: &VlmConfig,
    fallback_title: &str,
) -> Result<(HmiModel, ExtractionAudit), ExtractError> {
    if cfg.endpoint_url.trim().is_empty() {
        return Ok(extract_offline_from_ingest(ingest, fallback_title));
    }

    let allow_loopback = validate_vlm_endpoint_details(&cfg.endpoint_url)?;
    // Remote endpoints require an API key; local loopback endpoints (e.g., Ollama on localhost)
    // may operate legitimately without an Authorization bearer token.
    if cfg.api_key.trim().is_empty() && !allow_loopback {
        return Ok(extract_offline_from_ingest(ingest, fallback_title));
    }

    if ingest.tiles.is_empty() {
        let (mut model, mut audit) = extract_offline_from_ingest(ingest, fallback_title);
        audit.topology_warnings.push(
            "VLM solicitado, porém nenhum tile raster foi gerado na ingestão (ex.: PDFium indisponível); fallback offline aplicado."
                .to_string(),
        );
        model.topology_notes.push(
            "Fallback offline aplicado: nenhum tile raster disponível para extração VLM."
                .to_string(),
        );
        return Ok((model, audit));
    }

    let client = build_vlm_http_client(cfg.timeout_secs, &cfg.api_key, allow_loopback)?;

    let hints_summary = format!(
        "doc={:?}, rev={:?}, module={:?}, sample_tags={:?}",
        ingest.hints.doc_number,
        ingest.hints.revision,
        ingest.hints.module_code,
        &ingest.hints.detected_tags[..ingest.hints.detected_tags.len().min(30)]
    );

    let tiles_expected = ingest.tiles.len();
    let mut set = JoinSet::new();
    for tile in ingest.tiles.iter().cloned() {
        let c = client.clone();
        let conf = cfg.clone();
        let hs = hints_summary.clone();
        set.spawn(async move {
            let kind = tile.kind;
            (kind, extract_single_tile(c, conf, tile, hs).await)
        });
    }

    let mut partials: Vec<(TileKind, HmiModel)> = Vec::new();
    let mut tile_errors: Vec<String> = Vec::new();
    let mut failed_tiles: Vec<String> = Vec::new();
    let mut last_err: Option<ExtractError> = None;

    while let Some(res) = set.join_next().await {
        match res {
            Ok((_kind, Ok(pair))) => partials.push(pair),
            Ok((kind, Err(err))) => {
                failed_tiles.push(kind.name().to_string());
                tile_errors.push(format!(
                    "Tile {} failed: {}",
                    kind.name(),
                    sanitize_error_text(&err.to_string(), &cfg.api_key)
                ));
                last_err = Some(err);
            }
            Err(join_err) => {
                let err = ExtractError::TaskJoin(join_err.to_string());
                failed_tiles.push("unknown_task".to_string());
                tile_errors.push(format!("Tile task failed: {err}"));
                last_err = Some(err);
            }
        }
    }

    failed_tiles.sort();
    tile_errors.sort();

    if partials.is_empty() {
        return Err(last_err.unwrap_or_else(|| {
            ExtractError::Http("All VLM tile extraction requests failed".to_string())
        }));
    }

    let tiles_ok = partials.len();
    if cfg.require_complete_tiles && !failed_tiles.is_empty() {
        return Err(ExtractError::IncompleteExtraction {
            succeeded: tiles_ok,
            expected: tiles_expected,
            failed: failed_tiles.join(", "),
        });
    }

    let (mut model, mut audit) =
        reconcile_and_validate_models(partials, &ingest.hints, fallback_title);
    audit.used_vlm = true;
    audit.tiles_processed = tiles_ok;
    audit.tiles_expected = tiles_expected;
    audit.is_complete = failed_tiles.is_empty() && tiles_ok == tiles_expected;
    audit.failed_tiles = failed_tiles.clone();
    audit.topology_warnings.extend(tile_errors);

    if audit.is_complete {
        // TOP-P01: Complete tile coverage is NOT topological verification.
        // VLM output remains Unverified until explicit human engineering confirmation.
        model.topology_confidence = TopologyConfidence::Unverified;
        model.topology_verification = TopologyVerification {
            source: TopologySource::VlmExtraction,
            extraction_coverage: ExtractionCoverage::Complete {
                tiles_ok,
                tiles_expected,
            },
            conflict_count: audit.entity_conflicts.len(),
            conflicts: audit.entity_conflicts.clone(),
            structural_validation_passed: None,
            human_reviewed: false,
            reviewed_by: None,
            invalidated_reason: None,
        };
    } else {
        model.topology_confidence = TopologyConfidence::Partial;
        model.topology_verification = TopologyVerification {
            source: TopologySource::VlmExtraction,
            extraction_coverage: ExtractionCoverage::Partial {
                tiles_ok,
                tiles_expected,
                failed_tiles: failed_tiles.clone(),
            },
            conflict_count: audit.entity_conflicts.len(),
            conflicts: audit.entity_conflicts.clone(),
            structural_validation_passed: None,
            human_reviewed: false,
            reviewed_by: None,
            invalidated_reason: None,
        };
        model.topology_notes.push(format!(
            "Extração VLM parcial ({tiles_ok}/{tiles_expected} tiles): regiões incompletas em [{}].",
            failed_tiles.join(", ")
        ));
    }

    Ok((model, audit))
}

fn tile_sort_rank(kind: TileKind) -> usize {
    TileKind::ALL
        .iter()
        .position(|&k| k == kind)
        .unwrap_or(usize::MAX)
}

fn norm_endpoint(s: &str) -> String {
    normalize_tag_canonical(s)
}

/// Extracts any shutdown/safety-interlock function claimed by a VLM tile (confirmed or suggested)
/// so overlapping-tile conflicts can be detected across both legacy `is_psd` and structured `safety`.
fn safety_shutdown_claim(
    safety: &Option<SafetyClassification>,
    is_psd: bool,
) -> Option<SafetyFunction> {
    if let Some(sc) = safety {
        for f in [
            SafetyFunction::Esd,
            SafetyFunction::Psd,
            SafetyFunction::Fgs,
        ] {
            if sc.functions.contains(&f) || sc.suggested_function == Some(f) {
                return Some(f);
            }
        }
    }
    if is_psd {
        Some(SafetyFunction::Psd)
    } else {
        None
    }
}

/// SEG-P01: VLM extraction NEVER self-confirms PSD/ESD/FGS. Any `SafetyConfirmation::Confirmed`
/// or raw `is_psd = true` coming from VLM JSON is downgraded to `SuggestedPending` with
/// `HeuristicSuggestionPending` provenance and `is_psd = false`.
/// Returns the claimed shutdown function (if any) for tile-conflict auditing.
fn sanitize_vlm_safety(
    safety: &mut Option<SafetyClassification>,
    is_psd: &mut bool,
) -> Option<SafetyFunction> {
    let claim = safety_shutdown_claim(safety, *is_psd);
    *is_psd = false;
    if let Some(sc) = safety {
        let has_confirmed_shutdown =
            sc.confirmation == crate::ir::SafetyConfirmation::Confirmed && claim.is_some();
        if has_confirmed_shutdown {
            let fn_kind = claim.unwrap_or(SafetyFunction::Psd);
            let note = sc.note.clone().or_else(|| {
                Some("Sugestão VLM pendente (requer confirmação humana — SEG-P01)".to_string())
            });
            *sc = SafetyClassification::suggested(fn_kind, note);
        } else if sc.confirmation == crate::ir::SafetyConfirmation::Confirmed {
            sc.confirmation = crate::ir::SafetyConfirmation::SuggestedPending;
            sc.provenance = crate::ir::SafetyProvenance::HeuristicSuggestionPending;
        }
    } else if let Some(fn_kind) = claim {
        *safety = Some(SafetyClassification::suggested(
            fn_kind,
            Some("Sugestão VLM pendente (is_psd bruto — requer confirmação humana)".to_string()),
        ));
    }
    claim
}

/// Merges two `ValveKind` values from overlapping VLM tiles by backfilling empty sub-fields when
/// variants match. Returns `true` ONLY when variants differ or two non-empty sub-fields disagree.
fn merge_valve_kind(existing: &mut crate::ir::ValveKind, incoming: &crate::ir::ValveKind) -> bool {
    fn backfill_str(dst: &mut String, src: &str) -> bool {
        if dst.trim().is_empty() && !src.trim().is_empty() {
            *dst = src.to_string();
            false
        } else {
            !dst.trim().is_empty()
                && !src.trim().is_empty()
                && !dst.trim().eq_ignore_ascii_case(src.trim())
        }
    }
    fn backfill_opt<T: Clone + PartialEq>(dst: &mut Option<T>, src: &Option<T>) -> bool {
        match (dst.as_ref(), src.as_ref()) {
            (None, Some(v)) => {
                *dst = Some(v.clone());
                false
            }
            (Some(a), Some(b)) => a != b,
            _ => false,
        }
    }

    match (existing, incoming) {
        (
            crate::ir::ValveKind::ShutdownActuated {
                fail_mode: ef,
                size: es,
                solenoid_tag: esol,
            },
            crate::ir::ValveKind::ShutdownActuated {
                fail_mode: nf,
                size: ns,
                solenoid_tag: nsol,
            },
        ) => backfill_str(ef, nf) | backfill_str(es, ns) | backfill_opt(esol, nsol),
        (
            crate::ir::ValveKind::ControlModulating {
                fail_mode: ef,
                size: es,
            },
            crate::ir::ValveKind::ControlModulating {
                fail_mode: nf,
                size: ns,
            },
        )
        | (
            crate::ir::ValveKind::MotorOperated {
                fail_mode: ef,
                size: es,
            },
            crate::ir::ValveKind::MotorOperated {
                fail_mode: nf,
                size: ns,
            },
        )
        | (
            crate::ir::ValveKind::SolenoidTwoWay {
                fail_mode: ef,
                size: es,
            },
            crate::ir::ValveKind::SolenoidTwoWay {
                fail_mode: nf,
                size: ns,
            },
        )
        | (
            crate::ir::ValveKind::SolenoidThreeWay {
                fail_mode: ef,
                size: es,
            },
            crate::ir::ValveKind::SolenoidThreeWay {
                fail_mode: nf,
                size: ns,
            },
        ) => backfill_str(ef, nf) | backfill_str(es, ns),
        (
            crate::ir::ValveKind::PressureSafetyAngle {
                setpoint: esp,
                setting: eset,
                note: enote,
            },
            crate::ir::ValveKind::PressureSafetyAngle {
                setpoint: nsp,
                setting: nset,
                note: nnote,
            },
        ) => backfill_str(esp, nsp) | backfill_opt(eset, nset) | backfill_opt(enote, nnote),
        (
            crate::ir::ValveKind::RuptureDisc {
                burst_pressure: ebp,
                burst_setting: ebs,
            },
            crate::ir::ValveKind::RuptureDisc {
                burst_pressure: nbp,
                burst_setting: nbs,
            },
        ) => backfill_str(ebp, nbp) | backfill_opt(ebs, nbs),
        (crate::ir::ValveKind::ManualIsolation, crate::ir::ValveKind::ManualIsolation)
        | (crate::ir::ValveKind::CheckNonReturn, crate::ir::ValveKind::CheckNonReturn) => false,
        _ => true,
    }
}

/// Reconciles partial `HmiModel` outputs from overlapping tiles:
/// 1. Sorts tiles deterministically by `TileKind::ALL` order (with deterministic tie-breaking).
/// 2. Deduplicates entities by canonical normalized key, detecting and recording attribute conflicts.
/// 3. Preserves multi-segment pipes with the same line number and distinct unnumbered pipes.
/// 4. Validates topology (`controls_valve` -> existing `ValveNode`).
/// 5. Fills missing metadata strictly from native vector PDF text hints (never injecting foreign data).
pub fn reconcile_and_validate_models(
    mut partials: Vec<(TileKind, HmiModel)>,
    hints: &VectorMetadataHints,
    fallback_title: &str,
) -> (HmiModel, ExtractionAudit) {
    partials.sort_by(|(ka, ma), (kb, mb)| {
        tile_sort_rank(*ka)
            .cmp(&tile_sort_rank(*kb))
            .then_with(|| ma.metadata.doc_number.cmp(&mb.metadata.doc_number))
            .then_with(|| ma.instruments.len().cmp(&mb.instruments.len()))
            .then_with(|| ma.pipes.len().cmp(&mb.pipes.len()))
    });

    let mut merged = HmiModel {
        // TOP-P01: Reconciled VLM tiles are Unverified by default; never silently Confirmed.
        topology_confidence: TopologyConfidence::Unverified,
        ..Default::default()
    };
    let mut audit = ExtractionAudit {
        is_complete: true,
        ..Default::default()
    };

    let mut eq_map: HashMap<String, usize> = HashMap::new();
    let mut nav_map: HashMap<String, usize> = HashMap::new();
    let mut valve_map: HashMap<String, usize> = HashMap::new();
    let mut inst_map: HashMap<String, usize> = HashMap::new();
    let mut fe_map: HashMap<String, usize> = HashMap::new();
    let mut conn_seen: HashSet<String> = HashSet::new();
    let mut pipe_seen: HashSet<String> = HashSet::new();
    let mut sig_seen: HashSet<(String, String)> = HashSet::new();
    let mut anonymous_pipe_seq: usize = 0;
    let mut anonymous_conn_seq: usize = 0;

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
                let existing = &mut merged.equipment[idx];
                if existing.label.is_empty() && !eq.label.is_empty() {
                    existing.label = eq.label.clone();
                }
                if existing.subtitle.is_empty() && !eq.subtitle.is_empty() {
                    existing.subtitle = eq.subtitle.clone();
                }
                if existing.ref_doc.is_none() && eq.ref_doc.is_some() {
                    existing.ref_doc = eq.ref_doc.clone();
                }
                if existing.motor_tag.is_none() && eq.motor_tag.is_some() {
                    existing.motor_tag = eq.motor_tag.clone();
                }
                if existing.motor_power.is_none() && eq.motor_power.is_some() {
                    existing.motor_power = eq.motor_power.clone();
                }
                if eq.is_primary {
                    existing.is_primary = true;
                }
                if existing.kind != eq.kind {
                    let msg = format!(
                        "CONFLICT[{}]: equipment.kind '{:?}' vs '{:?}' ({})",
                        eq.tag,
                        existing.kind,
                        eq.kind,
                        tile_kind.name()
                    );
                    audit.entity_conflicts.push(msg.clone());
                    audit.topology_warnings.push(msg);
                }
                if !existing.label.is_empty()
                    && !eq.label.is_empty()
                    && !existing.label.eq_ignore_ascii_case(&eq.label)
                {
                    let msg = format!(
                        "CONFLICT[{}]: equipment.label '{}' vs '{}' ({})",
                        eq.tag,
                        existing.label,
                        eq.label,
                        tile_kind.name()
                    );
                    audit.entity_conflicts.push(msg.clone());
                    audit.topology_warnings.push(msg);
                }
                for n in eq.nozzles {
                    if !existing.nozzles.iter().any(|en| en == &n) {
                        existing.nozzles.push(n);
                    }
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
            let incoming_claim = sanitize_vlm_safety(&mut nav.safety, &mut nav.is_psd);
            if let Some(&idx) = nav_map.get(&nav.tag) {
                audit.deduplicated_entities += 1;
                let existing = &mut merged.nav_packages[idx];
                if existing.title.is_empty() && !nav.title.is_empty() {
                    existing.title = nav.title.clone();
                }
                if existing.subtitle.is_empty() && !nav.subtitle.is_empty() {
                    existing.subtitle = nav.subtitle.clone();
                }
                if existing.target_sheet.is_none() && nav.target_sheet.is_some() {
                    existing.target_sheet = nav.target_sheet.clone();
                }
                for line in nav.extra_lines {
                    if !existing.extra_lines.iter().any(|l| l == &line) {
                        existing.extra_lines.push(line);
                    }
                }
                for chip in nav.status_chips {
                    if !existing.status_chips.iter().any(|c| c == &chip) {
                        existing.status_chips.push(chip);
                    }
                }
                let existing_claim = safety_shutdown_claim(&existing.safety, existing.is_psd);
                if existing_claim != incoming_claim {
                    let msg = format!(
                        "CONFLICT[{}]: nav_package.safety {:?} vs {:?} ({})",
                        nav.tag,
                        existing_claim,
                        incoming_claim,
                        tile_kind.name()
                    );
                    audit.entity_conflicts.push(msg.clone());
                    audit.topology_warnings.push(msg.clone());
                    // Never confirm PSD/ESD silently when tiles disagree — downgrade to pending review.
                    existing.is_psd = false;
                    existing.safety = Some(SafetyClassification::suggested(
                        existing_claim
                            .or(incoming_claim)
                            .unwrap_or(SafetyFunction::Psd),
                        Some(msg),
                    ));
                }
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
            let mut dummy_psd = false;
            let incoming_claim = sanitize_vlm_safety(&mut v.safety, &mut dummy_psd);
            if let Some(&idx) = valve_map.get(&v.tag) {
                audit.deduplicated_entities += 1;
                let existing = &mut merged.valves[idx];
                if existing.line_ref.is_empty() && !v.line_ref.is_empty() {
                    existing.line_ref = v.line_ref.clone();
                }
                if existing.normal_state.is_none() && v.normal_state.is_some() {
                    existing.normal_state = v.normal_state.clone();
                }
                if existing.spec_break.is_none() && v.spec_break.is_some() {
                    existing.spec_break = v.spec_break.clone();
                }
                let existing_claim = safety_shutdown_claim(&existing.safety, false);
                if existing_claim != incoming_claim {
                    let msg = format!(
                        "CONFLICT[{}]: valve.safety {:?} vs {:?} ({})",
                        v.tag,
                        existing_claim,
                        incoming_claim,
                        tile_kind.name()
                    );
                    audit.entity_conflicts.push(msg.clone());
                    audit.topology_warnings.push(msg.clone());
                    existing.safety = Some(SafetyClassification::suggested(
                        existing_claim
                            .or(incoming_claim)
                            .unwrap_or(SafetyFunction::Psd),
                        Some(msg),
                    ));
                } else if existing.safety.is_none() && v.safety.is_some() {
                    existing.safety = v.safety.clone();
                }
                // Backfill missing sub-fields when both tiles agree on the valve variant,
                // and only report a conflict when variants differ or two non-empty sub-fields disagree.
                let kind_conflict = merge_valve_kind(&mut existing.kind, &v.kind);
                if kind_conflict {
                    let msg = format!(
                        "CONFLICT[{}]: valve.kind '{:?}' vs '{:?}' ({})",
                        v.tag,
                        existing.kind,
                        v.kind,
                        tile_kind.name()
                    );
                    audit.entity_conflicts.push(msg.clone());
                    audit.topology_warnings.push(msg);
                }
                if existing.lane_hint != v.lane_hint {
                    let msg = format!(
                        "CONFLICT[{}]: valve.lane_hint '{:?}' vs '{:?}' ({})",
                        v.tag,
                        existing.lane_hint,
                        v.lane_hint,
                        tile_kind.name()
                    );
                    audit.entity_conflicts.push(msg.clone());
                    audit.topology_warnings.push(msg);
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
            let incoming_claim = sanitize_vlm_safety(&mut inst.safety, &mut inst.is_psd);
            if let Some(&idx) = inst_map.get(&inst.tag) {
                audit.deduplicated_entities += 1;
                let existing = &mut merged.instruments[idx];

                // Backfill missing metadata fields from overlapping tiles
                if existing.transmitter_tag.is_none() && inst.transmitter_tag.is_some() {
                    existing.transmitter_tag = inst.transmitter_tag.clone();
                }
                if existing.linked_to.is_none() && inst.linked_to.is_some() {
                    existing.linked_to = inst.linked_to.clone();
                }
                if existing.detail_note.is_none() && inst.detail_note.is_some() {
                    existing.detail_note = inst.detail_note.clone();
                }
                if existing.alarm_limits.is_none() && inst.alarm_limits.is_some() {
                    existing.alarm_limits = inst.alarm_limits.clone();
                }
                if matches!(existing.attached_to, crate::ir::AttachmentRef::Unassigned)
                    && !matches!(inst.attached_to, crate::ir::AttachmentRef::Unassigned)
                {
                    existing.attached_to = inst.attached_to.clone();
                }

                // Unit: backfill if empty, record conflict if differing non-empty values
                if existing.unit.is_empty() && !inst.unit.is_empty() {
                    existing.unit = inst.unit.clone();
                } else if !existing.unit.is_empty()
                    && !inst.unit.is_empty()
                    && existing.unit.trim() != inst.unit.trim()
                {
                    let msg = format!(
                        "CONFLICT[{}]: instrument.unit '{}' vs '{}' ({})",
                        inst.tag,
                        existing.unit,
                        inst.unit,
                        tile_kind.name()
                    );
                    audit.entity_conflicts.push(msg.clone());
                    audit.topology_warnings.push(msg);
                }

                // Alarms: union missing alarms, record difference if non-empty sets diverge
                if existing.alarms.is_empty() && !inst.alarms.is_empty() {
                    existing.alarms = inst.alarms.clone();
                } else if !inst.alarms.is_empty() && existing.alarms != inst.alarms {
                    let msg = format!(
                        "CONFLICT[{}]: instrument.alarms {:?} vs {:?} ({})",
                        inst.tag,
                        existing.alarms,
                        inst.alarms,
                        tile_kind.name()
                    );
                    audit.entity_conflicts.push(msg.clone());
                    audit.topology_warnings.push(msg);
                    for al in inst.alarms {
                        if !existing.alarms.iter().any(|e| e == &al) {
                            existing.alarms.push(al);
                        }
                    }
                }

                // Safety classification: NEVER silently confirm PSD/ESD from VLM or on tile disagreement.
                let existing_claim = safety_shutdown_claim(&existing.safety, existing.is_psd);
                if existing_claim != incoming_claim {
                    let msg = format!(
                        "CONFLICT[{}]: instrument.safety {:?} vs {:?} ({})",
                        inst.tag,
                        existing_claim,
                        incoming_claim,
                        tile_kind.name()
                    );
                    audit.entity_conflicts.push(msg.clone());
                    audit.topology_warnings.push(msg.clone());
                    existing.is_psd = false;
                    existing.safety = Some(SafetyClassification::suggested(
                        existing_claim
                            .or(incoming_claim)
                            .unwrap_or(SafetyFunction::Psd),
                        Some(msg),
                    ));
                } else if existing.safety.is_none() && inst.safety.is_some() {
                    existing.safety = inst.safety.clone();
                }

                // Controlled valve: backfill or record conflict
                if existing.controls_valve.is_none() && inst.controls_valve.is_some() {
                    existing.controls_valve = inst.controls_valve.clone();
                } else if let (Some(a), Some(b)) = (&existing.controls_valve, &inst.controls_valve)
                {
                    if a != b {
                        let msg = format!(
                            "CONFLICT[{}]: instrument.controls_valve '{}' vs '{}' ({})",
                            inst.tag,
                            a,
                            b,
                            tile_kind.name()
                        );
                        audit.entity_conflicts.push(msg.clone());
                        audit.topology_warnings.push(msg);
                    }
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
            if let Some(&idx) = fe_map.get(&fe.tag) {
                audit.deduplicated_entities += 1;
                let existing = &mut merged.flow_elements[idx];
                if existing.line_ref.is_empty() && !fe.line_ref.is_empty() {
                    existing.line_ref = fe.line_ref.clone();
                }
                if existing.line_ref != fe.line_ref
                    && !existing.line_ref.is_empty()
                    && !fe.line_ref.is_empty()
                {
                    let msg = format!(
                        "CONFLICT[{}]: flow_element.line_ref '{}' vs '{}' ({})",
                        fe.tag,
                        existing.line_ref,
                        fe.line_ref,
                        tile_kind.name()
                    );
                    audit.entity_conflicts.push(msg.clone());
                    audit.topology_warnings.push(msg);
                }
            } else {
                fe_map.insert(fe.tag.clone(), merged.flow_elements.len());
                merged.flow_elements.push(fe);
            }
        }

        for mut conn in part.connectors {
            let norm_line = normalize_tag_canonical(&conn.line_number);
            let norm_sheet = conn.sheet_ref.trim().to_ascii_uppercase();
            let norm_title = conn.title.trim().to_ascii_uppercase();
            let key = if norm_line.is_empty() && norm_sheet.is_empty() && norm_title.is_empty() {
                anonymous_conn_seq += 1;
                format!("ANON_CONN|{anonymous_conn_seq}")
            } else {
                format!(
                    "{:?}|{norm_line}|{norm_sheet}|{norm_title}|{:?}",
                    conn.direction, conn.lane_hint
                )
            };
            if conn.pipe_class == PipeClass::MainProcess {
                conn.pipe_class = classify_pipe_class(&conn.line_number, "", &conn.title);
            }
            if conn_seen.insert(key) {
                merged.connectors.push(conn);
            } else {
                audit.deduplicated_entities += 1;
            }
        }

        for mut pipe in part.pipes {
            let norm_line = normalize_tag_canonical(&pipe.line_number);
            let norm_from = norm_endpoint(&pipe.from);
            let norm_to = norm_endpoint(&pipe.to);
            let norm_id = normalize_tag_canonical(&pipe.id);

            // Composite deduplication key:
            // - Preserves legitimate multi-segment branches sharing a line_number (different from/to/lane).
            // - Prevents empty-key collisions across unnumbered pipes.
            // - Still deduplicates identical edges reported by overlapping tiles.
            let key = if !norm_line.is_empty() {
                if norm_from.is_empty() && norm_to.is_empty() {
                    if !norm_id.is_empty() {
                        format!("LINE_ID|{norm_line}|{norm_id}|{:?}", pipe.lane_hint)
                    } else {
                        format!("LINE_ONLY|{norm_line}|{:?}", pipe.lane_hint)
                    }
                } else {
                    format!(
                        "LINE_EDGE|{norm_line}|{norm_from}|{norm_to}|{:?}",
                        pipe.lane_hint
                    )
                }
            } else if !norm_from.is_empty() || !norm_to.is_empty() {
                format!("UNNUM_EDGE|{norm_from}|{norm_to}|{:?}", pipe.lane_hint)
            } else if !norm_id.is_empty() {
                format!("UNNUM_ID|{norm_id}|{:?}", pipe.lane_hint)
            } else {
                anonymous_pipe_seq += 1;
                format!("ANON_PIPE|{anonymous_pipe_seq}")
            };

            if pipe.class == PipeClass::MainProcess
                && (!pipe.line_number.is_empty()
                    || !pipe.service_code.is_empty()
                    || !pipe.to.is_empty())
            {
                pipe.class = classify_pipe_class(&pipe.line_number, &pipe.service_code, &pipe.to);
            }
            if pipe_seen.insert(key) {
                merged.pipes.push(pipe);
            } else {
                audit.deduplicated_entities += 1;
            }
        }

        for mut sig in part.control_signals {
            sig.from_tag = normalize_tag_canonical(&sig.from_tag);
            sig.to_tag = normalize_tag_canonical(&sig.to_tag);
            if sig.from_tag.is_empty() || sig.to_tag.is_empty() {
                continue;
            }
            // SEG-P01: VLM extraction cannot self-confirm PSD signals; derive strictly from confirmed endpoints.
            sig.is_psd = false;
            if sig_seen.insert((sig.from_tag.clone(), sig.to_tag.clone())) {
                merged.control_signals.push(sig);
            } else {
                audit.deduplicated_entities += 1;
            }
        }

        for (k, v) in part.design_specs {
            if !merged.design_specs.iter().any(|(ek, _)| ek == &k) {
                merged.design_specs.push((k, v));
            }
        }
    }

    // Backfill reliable titleblock metadata strictly from Stage 1 vector text hints (no foreign defaults)
    if merged.metadata.doc_number.is_empty() {
        merged.metadata.doc_number = hints.doc_number.clone().unwrap_or_default();
    }
    if merged.metadata.revision.is_empty() {
        merged.metadata.revision = hints.revision.clone().unwrap_or_default();
    }
    if merged.metadata.module_code.is_empty() {
        merged.metadata.module_code = hints.module_code.clone().unwrap_or_default();
    }
    if merged.metadata.title.is_empty() {
        merged.metadata.title = hints
            .title
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_uppercase())
            .unwrap_or_else(|| fallback_title.trim().to_uppercase());
    }
    if merged.metadata.equipment_rating.is_empty() {
        merged.metadata.equipment_rating = "ISA-101 / EXPERION PKS".to_string();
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
                    is_psd: inst.effective_safety().is_confirmed_shutdown(),
                });
            }
        }
    }

    merged.topology_verification = TopologyVerification {
        source: TopologySource::VlmExtraction,
        extraction_coverage: ExtractionCoverage::Unknown,
        conflict_count: audit.entity_conflicts.len(),
        conflicts: audit.entity_conflicts.clone(),
        structural_validation_passed: None,
        human_reviewed: false,
        reviewed_by: None,
        invalidated_reason: None,
    };

    (merged, audit)
}

/// Deterministic offline extraction fallback when no VLM API key is configured.
/// Explicitly marks topology as `TopologyConfidence::Inferred` so synthesized connections
/// are never presented as confirmed P&ID graph connectivity.
pub fn extract_offline_from_ingest(
    ingest: &IngestResult,
    fallback_title: &str,
) -> (HmiModel, ExtractionAudit) {
    let inputs: Vec<SimpleInstrumentInput> = ingest
        .hints
        .detected_tags
        .iter()
        .map(|t| {
            let coords = ingest.hints.detected_tag_coords.get(t).copied();
            SimpleInstrumentInput {
                tag: t.clone(),
                layer: "PDF_VECTOR".to_string(),
                x_norm: coords.map(|(x, _)| x),
                y_norm: coords.map(|(_, y)| y),
                ..Default::default()
            }
        })
        .collect();

    let effective_title = ingest
        .hints
        .title
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .unwrap_or(fallback_title);
    let mut model =
        model_from_simple_instruments(effective_title, ingest.hints.doc_number.as_deref(), &inputs);
    if let Some(rev) = &ingest.hints.revision {
        model.metadata.revision = rev.clone();
    }
    if let Some(mod_code) = &ingest.hints.module_code {
        model.metadata.module_code = mod_code.clone();
    }
    model.topology_confidence = TopologyConfidence::Inferred;
    model.topology_verification = TopologyVerification {
        source: TopologySource::OfflineHeuristic,
        extraction_coverage: ExtractionCoverage::OfflineFlat,
        conflict_count: 0,
        conflicts: Vec::new(),
        structural_validation_passed: None,
        human_reviewed: false,
        reviewed_by: None,
        invalidated_reason: None,
    };

    let audit = ExtractionAudit {
        used_vlm: false,
        tiles_processed: 0,
        tiles_expected: ingest.tiles.len(),
        failed_tiles: Vec::new(),
        is_complete: false,
        deduplicated_entities: 0,
        entity_conflicts: Vec::new(),
        topology_warnings: vec![
            "Modo offline sem grafo de conectividade vetorial: tubulações, conectores e malhas foram inferidos heuristicamente a partir da lista de tags — validação de engenharia obrigatória."
                .to_string(),
        ],
    };
    (model, audit)
}

#[cfg(test)]
mod ssrf_tests {
    use super::*;
    use crate::stage1_ingest::{RenderedTile, TileKind, VectorMetadataHints};
    use std::io::{Read, Write};
    use std::net::TcpListener;

    #[test]
    fn validate_vlm_endpoint_blocks_credentials_ipv4_mapped_unspecified_and_rfc1918() {
        // Allowed
        assert!(validate_vlm_endpoint("https://api.openai.com/v1/chat/completions").is_ok());
        assert!(validate_vlm_endpoint("http://localhost:11434/v1/chat/completions").is_ok());
        assert!(validate_vlm_endpoint("http://127.0.0.1:8080/v1/chat/completions").is_ok());
        assert!(validate_vlm_endpoint("http://[::1]:8080/v1/chat/completions").is_ok());

        // Embedded credentials
        assert!(validate_vlm_endpoint("https://user:pass@api.openai.com/v1/chat").is_err());
        assert!(validate_vlm_endpoint("http://admin@127.0.0.1:8080/v1/chat").is_err());

        // IPv4-mapped IPv6 metadata & private ranges
        assert!(
            validate_vlm_endpoint("https://[::ffff:169.254.169.254]/latest/meta-data/").is_err()
        );
        assert!(validate_vlm_endpoint("https://[::ffff:10.0.0.1]/v1").is_err());
        assert!(validate_vlm_endpoint("http://[::ffff:127.0.0.1]:8080/v1").is_err());

        // Unspecified / link-local / multicast / broadcast
        assert!(validate_vlm_endpoint("https://0.0.0.0/v1").is_err());
        assert!(validate_vlm_endpoint("http://0.0.0.0:8080/v1").is_err());
        assert!(validate_vlm_endpoint("https://[::]/v1").is_err());
        assert!(validate_vlm_endpoint("https://[fe80::1]/v1").is_err());
        assert!(validate_vlm_endpoint("https://255.255.255.255/v1").is_err());
        assert!(validate_vlm_endpoint("https://224.0.0.1/v1").is_err());

        // RFC 1918 private & IPv6 ULA
        assert!(validate_vlm_endpoint("https://10.0.0.1/v1").is_err());
        assert!(validate_vlm_endpoint("https://172.16.0.5/v1").is_err());
        assert!(validate_vlm_endpoint("https://192.168.1.10/v1").is_err());
        assert!(validate_vlm_endpoint("https://[fc00::1]/v1").is_err());
        assert!(validate_vlm_endpoint("https://[fd12:3456::1]/v1").is_err());
    }

    #[tokio::test]
    async fn vlm_client_blocks_302_redirect_ssrf_attempt() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback mock");
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let _ = stream.set_read_timeout(Some(std::time::Duration::from_millis(500)));
                let mut req = Vec::new();
                let mut buf = [0u8; 4096];
                let mut expected_total: Option<usize> = None;
                while let Ok(n) = stream.read(&mut buf) {
                    if n == 0 {
                        break;
                    }
                    req.extend_from_slice(&buf[..n]);
                    if expected_total.is_none() {
                        if let Some(pos) = req.windows(4).position(|w| w == b"\r\n\r\n") {
                            let hdr = String::from_utf8_lossy(&req[..pos]);
                            let content_len = hdr
                                .lines()
                                .find_map(|l| {
                                    let (k, v) = l.split_once(':')?;
                                    if k.trim().eq_ignore_ascii_case("content-length") {
                                        v.trim().parse::<usize>().ok()
                                    } else {
                                        None
                                    }
                                })
                                .unwrap_or(0);
                            expected_total = Some(pos + 4 + content_len);
                        }
                    }
                    if let Some(tot) = expected_total {
                        if req.len() >= tot {
                            break;
                        }
                    }
                }
                let resp = "HTTP/1.1 302 Found\r\nLocation: http://169.254.169.254/latest/meta-data/\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.flush();
                let _ = stream.shutdown(std::net::Shutdown::Both);
            }
        });

        let ingest = IngestResult {
            page_width_pt: 842.0,
            page_height_pt: 595.0,
            master_width_px: 64,
            master_height_px: 64,
            used_pdfium: false,
            diagnostic: String::new(),
            cleaned_text: String::new(),
            hints: VectorMetadataHints::default(),
            tiles: vec![RenderedTile {
                kind: TileKind::TileHeader,
                width_px: 64,
                height_px: 64,
                normalized_bounds: TileKind::TileHeader.normalized_bounds(),
                png_bytes: vec![0x89, 0x50, 0x4E, 0x47],
                saved_path: None,
            }],
        };

        let cfg = VlmConfig {
            endpoint_url: format!("http://127.0.0.1:{port}/v1/chat/completions"),
            api_key: "sk-test-secret-key".to_string(),
            model: "test-model".to_string(),
            timeout_secs: 5,
            require_complete_tiles: true,
            max_retries: 0,
            initial_backoff_ms: 10,
        };

        let err = extract_from_ingest_with_vlm(&ingest, &cfg, "Test")
            .await
            .expect_err("302 redirect must fail without being followed");
        let msg = err.to_string();
        assert!(
            msg.contains("302"),
            "expected HTTP 302 error proving redirect was not followed, got: {msg}"
        );
        assert!(
            !msg.contains("sk-test-secret-key"),
            "API key must never leak in error message"
        );
        let _ = server.join();
    }

    #[test]
    fn validate_resolved_ip_enforces_ssrf_policy_for_ipv4_ipv6_and_loopback() {
        // Public IPs allowed
        assert!(validate_resolved_ip("8.8.8.8".parse().unwrap(), false).is_ok());
        assert!(validate_resolved_ip("2606:4700:4700::1111".parse().unwrap(), false).is_ok());

        // Loopback allowed ONLY when explicitly authorized (literal loopback host)
        assert!(validate_resolved_ip("127.0.0.1".parse().unwrap(), true).is_ok());
        assert!(validate_resolved_ip("::1".parse().unwrap(), true).is_ok());
        assert!(validate_resolved_ip("127.0.0.1".parse().unwrap(), false).is_err());
        assert!(validate_resolved_ip("127.0.0.2".parse().unwrap(), false).is_err());
        assert!(validate_resolved_ip("::1".parse().unwrap(), false).is_err());

        // Cloud metadata & link-local (IPv4 & IPv6)
        assert!(validate_resolved_ip("169.254.169.254".parse().unwrap(), false).is_err());
        assert!(validate_resolved_ip("169.254.169.254".parse().unwrap(), true).is_err());
        assert!(validate_resolved_ip("169.254.0.1".parse().unwrap(), false).is_err());
        assert!(validate_resolved_ip("fe80::1".parse().unwrap(), false).is_err());

        // RFC 1918 private, CGNAT, ULA
        assert!(validate_resolved_ip("10.0.0.1".parse().unwrap(), false).is_err());
        assert!(validate_resolved_ip("172.16.0.1".parse().unwrap(), false).is_err());
        assert!(validate_resolved_ip("192.168.1.1".parse().unwrap(), false).is_err());
        assert!(validate_resolved_ip("100.64.0.1".parse().unwrap(), false).is_err());
        assert!(validate_resolved_ip("fc00::1".parse().unwrap(), false).is_err());
        assert!(validate_resolved_ip("fd12:3456::1".parse().unwrap(), false).is_err());

        // Unspecified, multicast, broadcast
        assert!(validate_resolved_ip("0.0.0.0".parse().unwrap(), false).is_err());
        assert!(validate_resolved_ip("0.1.2.3".parse().unwrap(), false).is_err());
        assert!(validate_resolved_ip("::".parse().unwrap(), false).is_err());
        assert!(validate_resolved_ip("224.0.0.1".parse().unwrap(), false).is_err());
        assert!(validate_resolved_ip("255.255.255.255".parse().unwrap(), false).is_err());
        assert!(validate_resolved_ip("ff02::1".parse().unwrap(), false).is_err());

        // IPv4-mapped IPv6 always blocked (even when allow_loopback is true)
        assert!(validate_resolved_ip("::ffff:169.254.169.254".parse().unwrap(), false).is_err());
        assert!(validate_resolved_ip("::ffff:10.0.0.1".parse().unwrap(), false).is_err());
        assert!(validate_resolved_ip("::ffff:127.0.0.1".parse().unwrap(), true).is_err());
        assert!(validate_resolved_ip("::ffff:8.8.8.8".parse().unwrap(), false).is_err());

        // Mixed DNS answer list must fail if ANY address is disallowed
        let mixed = vec![
            SocketAddr::new("8.8.8.8".parse().unwrap(), 443),
            SocketAddr::new("169.254.169.254".parse().unwrap(), 443),
        ];
        assert!(validate_resolved_addrs(mixed, false).is_err());
        assert!(validate_resolved_addrs(Vec::<SocketAddr>::new(), false).is_err());
    }

    #[tokio::test]
    async fn custom_dns_resolver_blocks_rebound_metadata_and_private_ips_before_http_connect() {
        use std::sync::atomic::{AtomicBool, Ordering};

        // Start a local TCP listener to prove a malicious DNS answer pointing to loopback is
        // blocked BEFORE any TCP connection is ever accepted.
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback trap");
        let trap_port = listener.local_addr().unwrap().port();
        listener
            .set_nonblocking(true)
            .expect("set trap listener nonblocking");
        let accepted = Arc::new(AtomicBool::new(false));

        // 1. Remote hostname resolving to cloud metadata 169.254.169.254
        let meta_resolver = Arc::new(SafeVlmDnsResolver::with_lookup(false, |_| {
            Ok(vec![SocketAddr::new("169.254.169.254".parse().unwrap(), 0)])
        }));
        let meta_client = build_vlm_http_client_with_resolver(5, "sk-test", meta_resolver)
            .expect("build client with metadata resolver");
        let err = meta_client
            .post("https://169.254.169.254.nip.io/v1/chat/completions")
            .send()
            .await
            .expect_err("metadata DNS resolution must be blocked");
        let policy_msg = extract_endpoint_policy_from_error(&err)
            .expect("underlying error must be ExtractError::EndpointPolicy");
        assert!(
            policy_msg.contains("169.254.0.0/16") || policy_msg.contains("link-local"),
            "unexpected policy message: {policy_msg}"
        );

        // 2. Remote hostname resolving to unauthorized loopback (DNS rebinding to 127.0.0.1)
        let loopback_resolver = Arc::new(SafeVlmDnsResolver::with_lookup(false, |_| {
            Ok(vec![SocketAddr::new("127.0.0.1".parse().unwrap(), 0)])
        }));
        let loopback_client = build_vlm_http_client_with_resolver(5, "sk-test", loopback_resolver)
            .expect("build client with loopback resolver");
        let err = loopback_client
            .post(format!(
                "http://rebind.attacker.example:{trap_port}/v1/chat/completions"
            ))
            .send()
            .await
            .expect_err("remote hostname resolving to loopback must be blocked");
        let policy_msg = extract_endpoint_policy_from_error(&err)
            .expect("loopback rebind must fail with ExtractError::EndpointPolicy");
        assert!(
            policy_msg.contains("loopback"),
            "unexpected loopback policy message: {policy_msg}"
        );
        if listener.accept().is_ok() {
            accepted.store(true, Ordering::SeqCst);
        }
        assert!(
            !accepted.load(Ordering::SeqCst),
            "TCP connection must never reach the target socket when DNS validation blocks it"
        );
    }
}
