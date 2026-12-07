//! Intermediate Representation (`HmiModel` / `PidGraph`) for the 6-stage P&ID → Experion PKS 4K pipeline.
//!
//! Represents the semantic process graph independently from raw PDF vector primitives,
//! filtering out CAD clutter (grid borders, flanges, local 0.75" drains, tie-points, approval stamps).

use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Indicates whether the process connectivity in `HmiModel` was confirmed from an explicit
/// semantic/graph source, partially extracted (missing tiles), or heuristically inferred offline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TopologyConfidence {
    /// Explicit semantic model (imported `HmiModel` JSON or complete VLM extraction).
    #[default]
    Confirmed,
    /// Partial VLM extraction where one or more tiles failed (incomplete coverage).
    Partial,
    /// Heuristically synthesized offline from a flat tag list/coordinates without vector graph recovery.
    Inferred,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HmiModel {
    pub metadata: DisplayMetadata,
    #[serde(default)]
    pub topology_confidence: TopologyConfidence,
    #[serde(default)]
    pub topology_notes: Vec<String>,
    #[serde(default)]
    pub equipment: Vec<EquipmentNode>,
    #[serde(default)]
    pub nav_packages: Vec<NavPackageNode>,
    #[serde(default)]
    pub valves: Vec<ValveNode>,
    #[serde(default)]
    pub instruments: Vec<InstrumentNode>,
    #[serde(default)]
    pub flow_elements: Vec<FlowElementNode>,
    #[serde(default)]
    pub connectors: Vec<OffPageConnector>,
    #[serde(default)]
    pub pipes: Vec<PipeEdge>,
    #[serde(default)]
    pub control_signals: Vec<SignalEdge>,
    #[serde(default)]
    pub design_specs: Vec<(String, String)>,
    /// Optional explicit typed Process Graph IR driving topology-first layout & QA Gate validation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub process_graph: Option<crate::process_graph::ProcessGraph>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DisplayMetadata {
    pub doc_number: String,       // ex: "PID-100-001"
    pub revision: String,         // ex: "A"
    pub title: String,            // ex: "PROCESS CIRCULATION PUMP A"
    pub primary_tag: String,      // ex: "P-101A"
    pub module_code: String,      // ex: "UNIT 100"
    pub project_name: String,     // ex: "PROCESS PLANT HMI"
    pub equipment_rating: String, // ex: "API 610"
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum EquipmentKind {
    #[default]
    CentrifugalPump,
    DuplexFilter,
    Tank,
    VerticalVessel,
    HorizontalVessel,
    HeatExchanger,
    Compressor,
    Generic,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EquipmentNode {
    pub tag: String,
    pub label: String,
    #[serde(default)]
    pub subtitle: String,
    #[serde(default)]
    pub ref_doc: Option<String>,
    #[serde(default)]
    pub kind: EquipmentKind,
    #[serde(default)]
    pub is_primary: bool,
    #[serde(default)]
    pub motor_tag: Option<String>,
    #[serde(default)]
    pub motor_power: Option<String>,
    #[serde(default)]
    pub nozzles: Vec<String>,
    #[serde(default)]
    pub zone_hint: ZoneHint,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ZoneHint {
    TopLeft,
    TopMid,
    TopRight,
    #[default]
    MainProcess,
    DischargeDrains,
    BottomLeft,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NavPackageNode {
    pub tag: String,
    pub title: String,
    #[serde(default)]
    pub subtitle: String,
    #[serde(default)]
    pub extra_lines: Vec<String>,
    #[serde(default)]
    pub target_sheet: Option<String>,
    #[serde(default = "default_true")]
    pub show_nav_button: bool,
    #[serde(default)]
    pub zone_hint: ZoneHint,
    #[serde(default)]
    pub is_motor_panel: bool,
    #[serde(default)]
    pub is_psd: bool,
    #[serde(default)]
    pub status_chips: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ValveKind {
    ManualIsolation,
    CheckNonReturn,
    ShutdownActuated {
        fail_mode: String,
        size: String,
        #[serde(default)]
        solenoid_tag: Option<String>,
    }, // XV
    MotorOperated {
        #[serde(default)]
        fail_mode: String,
        #[serde(default)]
        size: String,
    }, // MOV (circular 'M' actuator)
    ControlModulating {
        fail_mode: String,
        size: String,
    }, // FV / PV / LV / AOV
    PressureSafetyAngle {
        setpoint: String,
        #[serde(default)]
        note: Option<String>,
    }, // PSV
    SolenoidTwoWay {
        #[serde(default)]
        fail_mode: String,
        #[serde(default)]
        size: String,
    }, // 2-way SOV
    SolenoidThreeWay {
        #[serde(default)]
        fail_mode: String,
        #[serde(default)]
        size: String,
    }, // 3-way SOV
    RuptureDisc {
        #[serde(default)]
        burst_pressure: String,
    }, // PSE / RD
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum LaneHint {
    Flare,
    Recycle,
    #[default]
    Main,
    Drain1,
    Drain2,
    Drain3,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValveNode {
    pub tag: String,
    pub kind: ValveKind,
    #[serde(default)]
    pub line_ref: String,
    #[serde(default)]
    pub lane_hint: LaneHint,
    #[serde(default)]
    pub order: u32,
    #[serde(default)]
    pub normal_state: Option<String>, // e.g. "NC", "LO", "LC"
    #[serde(default)]
    pub spec_break: Option<String>, // e.g. "380 barg (G2) | 16 barg (A2)"
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PipeClass {
    #[default]
    MainProcess, // 8-9px #2A3036
    AuxReliefLube, // 5-6px #4E5760
    Drain,         // 5px #616A73
    Utility,       // 4px dashed-dot utility (e.g. Instrument Air) — never mixed with ProcessPipe
    Sample,        // 4px analyzer sample line
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AttachmentRef {
    #[default]
    MainSuction,
    MainDischarge,
    RecycleLine,
    FlareLine,
    DrainLine {
        branch: usize,
    },
    Equipment {
        tag: String,
    },
    Valve {
        tag: String,
    },
    AuxZone {
        zone: ZoneHint,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstrumentNode {
    pub tag: String, // ex: "PI-101"
    #[serde(default)]
    pub transmitter_tag: Option<String>, // ex: "PIT", "TIT", "FIT", "PDIT"
    #[serde(default)]
    pub unit: String, // ex: "barg", "°C", "m³/h", "bar", "mm/s"
    #[serde(default)]
    pub alarms: Vec<String>, // ex: ["PAHH", "PAL", "PALL"]
    #[serde(default)]
    pub is_psd: bool, // true -> badge PSD/SIS
    #[serde(default)]
    pub is_local_gauge: bool, // true -> circular local field gauge (e.g. PG-104)
    #[serde(default)]
    pub detail_note: Option<String>, // ex: "PSD VIB TRIP", "PSD TEMP TRIP"
    #[serde(default)]
    pub linked_to: Option<String>, // ex: "M-101A" or "FE-103"
    #[serde(default)]
    pub attached_to: AttachmentRef,
    #[serde(default)]
    pub controls_valve: Option<String>, // ex: FIC-103 -> FV-103
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlowElementNode {
    pub tag: String,
    #[serde(default)]
    pub element_type: String, // e.g. "FE", "ORIFICE", "VENTURI"
    #[serde(default)]
    pub line_ref: String,
    #[serde(default)]
    pub lane_hint: LaneHint,
    #[serde(default)]
    pub order: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectorDirection {
    Inbound,
    Outbound,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OffPageConnector {
    pub direction: ConnectorDirection,
    pub title: String,
    pub line_number: String,
    pub sheet_ref: String,
    #[serde(default)]
    pub pipe_class: PipeClass,
    #[serde(default)]
    pub lane_hint: LaneHint,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipeEdge {
    pub id: String,
    pub line_number: String,
    #[serde(default)]
    pub service_code: String,
    #[serde(default)]
    pub class: PipeClass,
    #[serde(default)]
    pub from: String,
    #[serde(default)]
    pub to: String,
    #[serde(default)]
    pub lane_hint: LaneHint,
    #[serde(default)]
    pub spec_break: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignalEdge {
    pub from_tag: String,
    pub to_tag: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub is_psd: bool,
}

/// Simple flat instrument row used to synthesize an `HmiModel` directly from an already-imported
/// P&ID desktop project (offline deterministic conversion without requiring a VLM API key).
#[derive(Debug, Clone)]
pub struct SimpleInstrumentInput {
    pub tag: String,
    pub function: String,
    pub unit: String,
    pub description: String,
    pub alarms: Vec<String>,
    pub layer: String,
    /// Optional normalized horizontal position `[0.0, 1.0]` from the original P&ID (left → right).
    pub x_norm: Option<f64>,
    /// Optional normalized vertical position `[0.0, 1.0]` from the original P&ID (top → bottom).
    pub y_norm: Option<f64>,
}

/// Normalizes an engineering tag to canonical uppercase with ASCII hyphens.
pub fn normalize_tag_canonical(raw: &str) -> String {
    let trimmed = raw.trim().replace(
        [
            '\u{2010}', '\u{2011}', '\u{2012}', '\u{2013}', '\u{2014}', ' ',
        ],
        "-",
    );
    let mut out = String::with_capacity(trimmed.len());
    let mut prev_dash = false;
    for ch in trimmed.chars() {
        if ch == '-' {
            if !prev_dash && !out.is_empty() {
                out.push('-');
                prev_dash = true;
            }
        } else if ch.is_ascii_alphanumeric() || ch == '/' || ch == '_' {
            out.push(ch.to_ascii_uppercase());
            prev_dash = false;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    out
}

/// Classifies a pipe line number / service code into `MainProcess`, `AuxReliefLube`, or `Drain`.
pub fn classify_pipe_class(line_number: &str, service_code: &str, dest_hint: &str) -> PipeClass {
    let combined = format!("{line_number} {service_code} {dest_hint}").to_ascii_uppercase();
    if combined.contains("-DC-")
        || combined.contains("-DF-")
        || combined.contains("-DO-")
        || combined.contains("-DR-")
        || combined.contains("DRAIN")
        || combined.contains("CASING")
    {
        return PipeClass::Drain;
    }
    if combined.contains("-FL-")
        || combined.contains("-LO-")
        || combined.contains("-RL-")
        || combined.contains("-FG-")
        || combined.contains("-BD-")
        || combined.contains("FLARE")
        || combined.contains("LUBE")
        || combined.contains("RELIEF")
        || combined.contains("PSV")
    {
        return PipeClass::AuxReliefLube;
    }
    PipeClass::MainProcess
}

/// Extracts `(area_prefix, isa_letters, loop_suffix)` from a canonicalized engineering tag.
/// Handles standard tags (`PI-1211-05`, `FIC-101A`), area-prefixed tags (`10-PAHH-1150A1-01`,
/// `10-XV-1001`), and unhyphenated tags (`PI101`, `XV1001`).
pub fn extract_isa_parts(tag: &str) -> (Option<String>, String, String) {
    let norm = normalize_tag_canonical(tag);
    if norm.is_empty() {
        return (None, String::new(), String::new());
    }
    let parts: Vec<&str> = norm.split('-').filter(|s| !s.is_empty()).collect();
    if parts.len() >= 2 {
        // Skip leading purely-numeric area/unit code (e.g., "10" in "10-PAHH-1150A1-01")
        if parts[0].chars().all(|c| c.is_ascii_digit()) {
            let area = Some(parts[0].to_string());
            if parts[1].chars().all(|c| c.is_ascii_alphabetic()) {
                return (area, parts[1].to_string(), parts[2..].join("-"));
            }
            let split_at = parts[1]
                .find(|c: char| !c.is_ascii_alphabetic())
                .unwrap_or(parts[1].len());
            let letters = parts[1][..split_at].to_string();
            let tail = &parts[1][split_at..];
            let mut rem = Vec::new();
            if !tail.is_empty() {
                rem.push(tail);
            }
            rem.extend_from_slice(&parts[2..]);
            return (area, letters, rem.join("-"));
        }
        if parts[0].chars().all(|c| c.is_ascii_alphabetic()) {
            return (None, parts[0].to_string(), parts[1..].join("-"));
        }
        let split_at = parts[0]
            .find(|c: char| !c.is_ascii_alphabetic())
            .unwrap_or(parts[0].len());
        let letters = parts[0][..split_at].to_string();
        let tail = &parts[0][split_at..];
        let mut rem = Vec::new();
        if !tail.is_empty() {
            rem.push(tail);
        }
        rem.extend_from_slice(&parts[1..]);
        return (None, letters, rem.join("-"));
    }

    // Single segment (e.g., "PI101")
    let split_at = norm
        .find(|c: char| !c.is_ascii_alphabetic())
        .unwrap_or(norm.len());
    (
        None,
        norm[..split_at].to_string(),
        norm[split_at..].to_string(),
    )
}

fn classify_equipment_kind(prefix: &str, desc_up: &str) -> Option<EquipmentKind> {
    if matches!(prefix, "PBE" | "P" | "PMP" | "PU")
        || (prefix.len() <= 3 && desc_up.contains("PUMP"))
    {
        return Some(EquipmentKind::CentrifugalPump);
    }
    if matches!(prefix, "K" | "C" | "CMP" | "COMP" | "GB")
        || desc_up.contains("COMPRESSOR")
        || desc_up.contains("BLOWER")
    {
        return Some(EquipmentKind::Compressor);
    }
    if matches!(prefix, "E" | "HX" | "HE" | "EX" | "AC")
        || desc_up.contains("EXCHANGER")
        || desc_up.contains("COOLER")
        || desc_up.contains("HEATER")
    {
        return Some(EquipmentKind::HeatExchanger);
    }
    if matches!(prefix, "SPS" | "FLT" | "STR" | "FIL")
        || (matches!(prefix, "F" | "FL")
            && (desc_up.contains("FILTER") || desc_up.contains("STRAINER")))
    {
        return Some(EquipmentKind::DuplexFilter);
    }
    if matches!(
        prefix,
        "V" | "D" | "T" | "TK" | "VES" | "SEP" | "DRUM" | "ZZZ"
    ) || desc_up.contains("VESSEL")
        || desc_up.contains("SEPARATOR")
        || desc_up.contains("DRUM")
        || desc_up.contains("TANK")
    {
        if !desc_up.contains("VERTICAL")
            && (desc_up.contains("HORIZONTAL")
                || desc_up.contains("STORAGE")
                || desc_up.contains("SURGE")
                || desc_up.contains("RECEIVER")
                || desc_up.contains("TANK"))
        {
            return Some(EquipmentKind::HorizontalVessel);
        }
        return Some(EquipmentKind::VerticalVessel);
    }
    if matches!(prefix, "R" | "RX" | "B" | "M" | "EQ") {
        return Some(EquipmentKind::Generic);
    }
    None
}

fn equipment_subtitle(kind: EquipmentKind, desc: &str) -> String {
    let trimmed = desc.trim();
    if !trimmed.is_empty() {
        return trimmed.to_ascii_uppercase();
    }
    match kind {
        EquipmentKind::CentrifugalPump => "CENTRIFUGAL PUMP".to_string(),
        EquipmentKind::Compressor => "PROCESS COMPRESSOR".to_string(),
        EquipmentKind::HeatExchanger => "SHELL & TUBE EXCHANGER".to_string(),
        EquipmentKind::Tank => "STORAGE TANK".to_string(),
        EquipmentKind::VerticalVessel => "PROCESS VESSEL".to_string(),
        EquipmentKind::HorizontalVessel => "HORIZONTAL STORAGE VESSEL".to_string(),
        EquipmentKind::DuplexFilter => "DUPLEX STRAINER / FILTER".to_string(),
        EquipmentKind::Generic => "PROCESS EQUIPMENT".to_string(),
    }
}

fn loop_stem(suffix: &str) -> String {
    // Strip trailing single letter suffix (e.g. "103A" -> "103") for flexible loop matching
    let bytes = suffix.as_bytes();
    if bytes.len() >= 2
        && bytes[bytes.len() - 1].is_ascii_alphabetic()
        && bytes[bytes.len() - 2].is_ascii_digit()
    {
        suffix[..bytes.len() - 1].to_string()
    } else {
        suffix.to_string()
    }
}

/// Extracts a concise ISA code (`PIT`, `TIT`, `FIT`, etc.) from a function string, avoiding
/// repeating the full tag inside the instrument card footer.
fn concise_transmitter_code(tag_prefix: &str, fn_up: &str) -> Option<String> {
    if fn_up.is_empty() {
        return None;
    }
    let (_, fn_letters, _) = extract_isa_parts(fn_up);
    let candidate = if !fn_letters.is_empty() && fn_letters.len() <= 5 {
        fn_letters
    } else if fn_up.len() <= 5 && fn_up.chars().all(|c| c.is_ascii_alphabetic()) {
        fn_up.to_string()
    } else {
        return None;
    };
    if candidate.eq_ignore_ascii_case(tag_prefix) {
        None
    } else {
        Some(candidate)
    }
}

/// Infers explicit ISA alarm/trip codes directly from a tag prefix (e.g. `PAHH` -> `["PAHH"]`)
/// when no external Tag DB limits were provided.
fn infer_tag_alarm_codes(prefix: &str) -> Vec<String> {
    if matches!(
        prefix,
        "PAHH"
            | "PAH"
            | "PAL"
            | "PALL"
            | "TAHH"
            | "TAH"
            | "TAL"
            | "TALL"
            | "LAHH"
            | "LAH"
            | "LAL"
            | "LALL"
            | "FAHH"
            | "FAH"
            | "FAL"
            | "FALL"
            | "VAHH"
            | "VAH"
            | "XAHH"
            | "AAHH"
            | "AAH"
            | "PDAHH"
            | "PDAH"
            | "PDAL"
            | "PDALL"
    ) {
        vec![prefix.to_string()]
    } else {
        Vec::new()
    }
}

/// Builds a deterministic, ISA-101 compliant `HmiModel` from a flat list of P&ID instruments/tags.
/// Used when running offline directly from a desktop project (without VLM tiles).
/// Uses optional normalized P&ID coordinates (`x_norm`, `y_norm`) to preserve spatial suction/discharge
/// and upper/lower zone organization without fabricating foreign metadata or line numbers.
pub fn model_from_simple_instruments(
    project_name: &str,
    doc_number: Option<&str>,
    instruments: &[SimpleInstrumentInput],
) -> HmiModel {
    let clean_title = if project_name.trim().is_empty() {
        "PROCESS SYSTEM OVERVIEW".to_string()
    } else {
        project_name.trim().to_ascii_uppercase()
    };
    let doc_no = doc_number
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("")
        .to_string();

    let mut model = HmiModel {
        metadata: DisplayMetadata {
            doc_number: doc_no,
            revision: String::new(),
            title: clean_title,
            primary_tag: String::new(),
            module_code: String::new(),
            project_name: String::new(),
            equipment_rating: "ISA-101 / EXPERION PKS 4K".to_string(),
        },
        topology_confidence: TopologyConfidence::Inferred,
        topology_notes: vec![
            "Topologia inferida heuristicamente a partir da lista de tags/coordenadas — não recuperada de grafo vetorial do P&ID."
                .to_string(),
        ],
        ..Default::default()
    };

    if instruments.is_empty() {
        return model;
    }

    let mut seen_keys: HashSet<(String, String)> = HashSet::new();
    let mut valves = Vec::new();
    let mut insts = Vec::new();
    let mut flow_elements = Vec::new();
    let mut detected_equipment: Vec<EquipmentNode> = Vec::new();
    let mut area_codes: HashSet<String> = HashSet::new();

    for (idx, item) in instruments.iter().enumerate() {
        let tag = normalize_tag_canonical(&item.tag);
        let fn_key = normalize_tag_canonical(&item.function);
        if tag.is_empty() || !seen_keys.insert((tag.clone(), fn_key)) {
            continue;
        }
        let (area_opt, prefix, _suffix) = extract_isa_parts(&tag);
        if let Some(area) = area_opt {
            area_codes.insert(area);
        }
        let fn_up = item.function.trim().to_ascii_uppercase();
        let eff_prefix = if prefix.is_empty() {
            fn_up.clone()
        } else {
            prefix.clone()
        };
        let desc_up = item.description.to_ascii_uppercase();
        let layer_up = item.layer.to_ascii_uppercase();
        let x_pos = item.x_norm.filter(|v| v.is_finite());
        let y_pos = item.y_norm.filter(|v| v.is_finite());
        let has_safety_alarm = item.alarms.iter().any(|a| {
            let au = a.to_ascii_uppercase();
            au.ends_with("HH")
                || au.ends_with("LL")
                || au.contains("PSD")
                || au.contains("ESD")
                || au.contains("TRIP")
                || au.contains("SIS")
        });
        let is_psd = matches!(
            eff_prefix.as_str(),
            "XV" | "SDV"
                | "BDV"
                | "ESDV"
                | "SSV"
                | "PAHH"
                | "PALL"
                | "TAHH"
                | "TALL"
                | "LAHH"
                | "LALL"
                | "FAHH"
                | "FALL"
                | "VAHH"
                | "XAHH"
                | "UZ"
                | "XY"
                | "UY"
                | "ZS"
                | "ZSC"
                | "ZSO"
                | "SHH"
                | "SLL"
        ) || eff_prefix.starts_with("ESD")
            || eff_prefix.starts_with("PSD")
            || eff_prefix.starts_with("SIS")
            || eff_prefix.ends_with("HH")
            || eff_prefix.ends_with("LL")
            || eff_prefix.ends_with('Z')
            || has_safety_alarm
            || desc_up.contains("ESD")
            || desc_up.contains("PSD")
            || desc_up.contains("SIS")
            || desc_up.contains("SHUTDOWN")
            || desc_up.contains("TRIP")
            || layer_up.contains("SIS")
            || layer_up.contains("PSD")
            || layer_up.contains("ESD");

        let spatial_discharge = x_pos.is_some_and(|x| x >= 0.52);

        // 1. Shutdown / ESD / Blowdown actuated valves
        if matches!(
            eff_prefix.as_str(),
            "XV" | "SDV" | "BDV" | "ESDV" | "SSV" | "MOV" | "SOV"
        ) {
            let lane_hint = if eff_prefix == "BDV" || layer_up.contains("FLARE") {
                LaneHint::Flare
            } else if layer_up.contains("RECYC") || desc_up.contains("RECYCLE") {
                LaneHint::Recycle
            } else {
                LaneHint::Main
            };
            valves.push(ValveNode {
                tag,
                kind: ValveKind::ShutdownActuated {
                    fail_mode: if eff_prefix == "BDV" { "FO" } else { "FC" }.to_string(),
                    size: String::new(),
                    solenoid_tag: None,
                },
                line_ref: if layer_up.contains("DISCH")
                    || desc_up.contains("DISCHARGE")
                    || spatial_discharge
                {
                    "DISCHARGE".to_string()
                } else {
                    "MAIN PROCESS".to_string()
                },
                lane_hint,
                order: (idx as u32) + 1,
                normal_state: None,
                spec_break: None,
            });
            continue;
        }

        // 2. Modulating control valves
        if matches!(
            eff_prefix.as_str(),
            "FV" | "PV" | "LV" | "TV" | "CV" | "PCV" | "FCV" | "LCV" | "TCV"
        ) {
            let lane_hint = if layer_up.contains("RECYC")
                || desc_up.contains("RECYCLE")
                || desc_up.contains("MIN FLOW")
                || desc_up.contains("KICKBACK")
            {
                LaneHint::Recycle
            } else {
                LaneHint::Main
            };
            valves.push(ValveNode {
                tag,
                kind: ValveKind::ControlModulating {
                    fail_mode: "FO".to_string(),
                    size: String::new(),
                },
                line_ref: if spatial_discharge || lane_hint == LaneHint::Main {
                    "DISCHARGE".to_string()
                } else {
                    "CONTROL LOOP".to_string()
                },
                lane_hint,
                order: (idx as u32) + 1,
                normal_state: None,
                spec_break: None,
            });
            continue;
        }

        // 3. Check / Non-Return valves
        if matches!(eff_prefix.as_str(), "NRV" | "CKV" | "CHV" | "CVK")
            || desc_up.contains("CHECK VALVE")
            || desc_up.contains("NON-RETURN")
        {
            valves.push(ValveNode {
                tag,
                kind: ValveKind::CheckNonReturn,
                line_ref: "DISCHARGE".to_string(),
                lane_hint: LaneHint::Main,
                order: (idx as u32) + 1,
                normal_state: None,
                spec_break: None,
            });
            continue;
        }

        // 4. Manual isolation valves
        if matches!(
            eff_prefix.as_str(),
            "HV" | "BV" | "GV" | "MV" | "VLV" | "GLV"
        ) {
            let lane_hint = if layer_up.contains("DRAIN") || desc_up.contains("DRAIN") {
                LaneHint::Drain1
            } else if layer_up.contains("FLARE") || desc_up.contains("FLARE") {
                LaneHint::Flare
            } else if layer_up.contains("RECYC") || desc_up.contains("RECYCLE") {
                LaneHint::Recycle
            } else {
                LaneHint::Main
            };
            let normal_state = if desc_up.contains("LOCKED OPEN") || desc_up.contains(" LO") {
                Some("LO".to_string())
            } else if desc_up.contains("NORMALLY CLOSED") || desc_up.contains(" NC") {
                Some("NC".to_string())
            } else {
                None
            };
            valves.push(ValveNode {
                tag,
                kind: ValveKind::ManualIsolation,
                line_ref: if layer_up.contains("DISCH")
                    || desc_up.contains("DISCHARGE")
                    || spatial_discharge
                {
                    "DISCHARGE".to_string()
                } else {
                    "MAIN PROCESS".to_string()
                },
                lane_hint,
                order: (idx as u32) + 1,
                normal_state,
                spec_break: None,
            });
            continue;
        }

        // 5. Pressure / Thermal safety relief valves
        if matches!(eff_prefix.as_str(), "PSV" | "PRV" | "TSV" | "RV") {
            let sp = if !item.unit.trim().is_empty() {
                item.unit.trim().to_string()
            } else {
                "RELIEF".to_string()
            };
            valves.push(ValveNode {
                tag,
                kind: ValveKind::PressureSafetyAngle {
                    setpoint: sp,
                    note: None,
                },
                line_ref: "RELIEF HEADER".to_string(),
                lane_hint: LaneHint::Flare,
                order: (idx as u32) + 1,
                normal_state: None,
                spec_break: None,
            });
            continue;
        }

        // 5b. Rupture discs (PSE / RD)
        if matches!(eff_prefix.as_str(), "PSE" | "RD") || desc_up.contains("RUPTURE DISC") {
            valves.push(ValveNode {
                tag,
                kind: ValveKind::RuptureDisc {
                    burst_pressure: item.unit.trim().to_string(),
                },
                line_ref: "RELIEF HEADER".to_string(),
                lane_hint: LaneHint::Flare,
                order: (idx as u32) + 1,
                normal_state: None,
                spec_break: None,
            });
            continue;
        }

        // 6. Primary flow elements (Orifice / Venturi)
        if matches!(eff_prefix.as_str(), "FE" | "FO" | "RO") || desc_up.contains("VENTURI") {
            let element_type = if desc_up.contains("VENTURI") {
                "VENTURI".to_string()
            } else {
                eff_prefix
            };
            flow_elements.push(FlowElementNode {
                tag,
                element_type,
                line_ref: "MAIN PROCESS".to_string(),
                lane_hint: if layer_up.contains("RECYC") {
                    LaneHint::Recycle
                } else {
                    LaneHint::Main
                },
                order: (idx as u32) + 1,
            });
            continue;
        }

        // 7. Process equipment (capture ALL detected equipment items, not just the 1st)
        if let Some(eq_kind) = classify_equipment_kind(&eff_prefix, &desc_up) {
            let has_motor = matches!(
                eq_kind,
                EquipmentKind::CentrifugalPump | EquipmentKind::Compressor
            );
            let zone_hint = match eq_kind {
                EquipmentKind::VerticalVessel | EquipmentKind::HorizontalVessel
                    if !detected_equipment.is_empty() =>
                {
                    ZoneHint::TopMid
                }
                _ => ZoneHint::MainProcess,
            };
            detected_equipment.push(EquipmentNode {
                tag: tag.clone(),
                label: if item.description.trim().is_empty() {
                    tag.clone()
                } else {
                    item.description.trim().to_ascii_uppercase()
                },
                subtitle: equipment_subtitle(eq_kind, &item.description),
                ref_doc: None,
                kind: eq_kind,
                is_primary: false,
                motor_tag: has_motor.then(|| format!("M-{tag}")),
                motor_power: None,
                nozzles: vec!["N1".to_string(), "N2".to_string()],
                zone_hint,
            });
            continue;
        }

        // 8. Field gauges & DCS/SIS instrument data boxes (using P&ID spatial coordinates when available)
        let is_local_gauge = matches!(eff_prefix.as_str(), "PG" | "TG" | "LG" | "FG");
        let attached_to = if layer_up.contains("AUX")
            || layer_up.contains("VMS")
            || layer_up.contains("VIB")
            || eff_prefix.starts_with('V')
            || eff_prefix.starts_with("XI")
            || eff_prefix.starts_with("XA")
        {
            AttachmentRef::AuxZone {
                zone: ZoneHint::TopLeft,
            }
        } else if layer_up.contains("FLARE") || layer_up.contains("LUBE") {
            AttachmentRef::AuxZone {
                zone: ZoneHint::TopMid,
            }
        } else if layer_up.contains("SUCT")
            || desc_up.contains("SUCTION")
            || desc_up.contains("INLET")
            || eff_prefix.starts_with("PD")
            || eff_prefix.starts_with("DP")
        {
            AttachmentRef::MainSuction
        } else if layer_up.contains("DISCH")
            || desc_up.contains("DISCHARGE")
            || desc_up.contains("OUTLET")
            || eff_prefix.starts_with('F')
        {
            AttachmentRef::MainDischarge
        } else if let (Some(xn), Some(yn)) = (x_pos, y_pos) {
            if yn < 0.28 {
                if xn < 0.42 {
                    AttachmentRef::AuxZone {
                        zone: ZoneHint::TopLeft,
                    }
                } else {
                    AttachmentRef::AuxZone {
                        zone: ZoneHint::TopMid,
                    }
                }
            } else if xn < 0.48 {
                AttachmentRef::MainSuction
            } else {
                AttachmentRef::MainDischarge
            }
        } else if insts.len() % 3 == 0 {
            AttachmentRef::MainSuction
        } else {
            AttachmentRef::MainDischarge
        };

        let tx_code = concise_transmitter_code(&eff_prefix, &fn_up);
        let alarms = if item.alarms.is_empty() {
            infer_tag_alarm_codes(&eff_prefix)
        } else {
            item.alarms.clone()
        };

        insts.push(InstrumentNode {
            tag,
            transmitter_tag: tx_code,
            unit: item.unit.trim().to_string(),
            alarms,
            is_psd,
            is_local_gauge,
            detail_note: if item.description.trim().is_empty() {
                None
            } else {
                Some(item.description.trim().to_string())
            },
            linked_to: None,
            attached_to,
            controls_valve: None,
        });
    }

    // Match controllers (FIC/PIC/LIC/TIC/FC/PC/LC/TC) -> modulating valves (FV/FCV/PV/PCV/LV/LCV/TV/TCV)
    // and flow transmitters/indicators (FI/FIC/FT/FIT/FQ/FQI) -> primary flow elements (FE/FO/RO)
    for inst in &mut insts {
        let (inst_area, pref, suffix) = extract_isa_parts(&inst.tag);
        if suffix.is_empty() {
            continue;
        }
        let stem = loop_stem(&suffix);

        let target_valve_prefixes: &[&str] = match pref.as_str() {
            "FIC" | "FC" => &["FV", "FCV"],
            "PIC" | "PC" => &["PV", "PCV"],
            "LIC" | "LC" => &["LV", "LCV"],
            "TIC" | "TC" => &["TV", "TCV"],
            "PDIC" | "PDC" => &["PDV", "PDCV"],
            _ => &[],
        };
        if !target_valve_prefixes.is_empty() {
            let exact = valves.iter().find(|v| {
                let (v_area, v_pref, v_suf) = extract_isa_parts(&v.tag);
                target_valve_prefixes.contains(&v_pref.as_str())
                    && (v_area == inst_area || v_area.is_none() || inst_area.is_none())
                    && v_suf == suffix
            });
            let stem_only = exact.or_else(|| {
                let inst_has_letter = suffix.chars().any(|c| c.is_ascii_alphabetic());
                if inst_has_letter {
                    return None;
                }
                valves.iter().find(|v| {
                    let (v_area, v_pref, v_suf) = extract_isa_parts(&v.tag);
                    let v_has_letter = v_suf.chars().any(|c| c.is_ascii_alphabetic());
                    !v_has_letter
                        && target_valve_prefixes.contains(&v_pref.as_str())
                        && v_area == inst_area
                        && loop_stem(&v_suf) == stem
                })
            });
            if let Some(matched_valve) = stem_only {
                inst.controls_valve = Some(matched_valve.tag.clone());
                inst.attached_to = AttachmentRef::MainDischarge;
                model.control_signals.push(SignalEdge {
                    from_tag: inst.tag.clone(),
                    to_tag: matched_valve.tag.clone(),
                    label: "4-20mA".to_string(),
                    is_psd: inst.is_psd,
                });
            }
        }

        if matches!(
            pref.as_str(),
            "FI" | "FIC" | "FT" | "FIT" | "FQ" | "FQI" | "FC" | "FAL" | "FALL" | "FAH" | "FAHH"
        ) {
            if let Some(matched_fe) = flow_elements.iter().find(|fe| {
                let (fe_area, _, fe_suf) = extract_isa_parts(&fe.tag);
                (fe_area == inst_area || fe_area.is_none() || inst_area.is_none())
                    && (fe_suf == suffix || loop_stem(&fe_suf) == stem)
            }) {
                inst.linked_to = Some(matched_fe.tag.clone());
                inst.attached_to = AttachmentRef::MainDischarge;
            }
        }
    }

    // Set module_code only if all area-prefixed tags share one real area code
    if area_codes.len() == 1 {
        if let Some(area) = area_codes.into_iter().next() {
            model.metadata.module_code = format!("AREA {area}");
        }
    }

    // Promote first non-filter equipment as primary; synthesize a neutral process unit only if none detected
    if let Some(prim_idx) = detected_equipment
        .iter()
        .position(|e| e.kind != EquipmentKind::DuplexFilter)
        .or_else(|| (!detected_equipment.is_empty()).then_some(0))
    {
        detected_equipment[prim_idx].is_primary = true;
        detected_equipment[prim_idx].zone_hint = ZoneHint::MainProcess;
        model.metadata.primary_tag = detected_equipment[prim_idx].tag.clone();
        model.equipment = detected_equipment;
    } else {
        let fallback_tag = "PROCESS".to_string();
        model.metadata.primary_tag = fallback_tag.clone();
        model.equipment.push(EquipmentNode {
            tag: fallback_tag,
            label: model.metadata.title.clone(),
            subtitle: "PROCESS UNIT".to_string(),
            ref_doc: None,
            kind: EquipmentKind::Generic,
            is_primary: true,
            motor_tag: None,
            motor_power: None,
            nozzles: vec!["IN".to_string(), "OUT".to_string()],
            zone_hint: ZoneHint::MainProcess,
        });
    }

    let primary_tag = model.metadata.primary_tag.clone();

    // Clean, neutral off-page connectors — never fabricate foreign line numbers or sheet numbers
    let mut connectors = vec![
        OffPageConnector {
            direction: ConnectorDirection::Inbound,
            title: "PROCESS INLET".to_string(),
            line_number: String::new(),
            sheet_ref: String::new(),
            pipe_class: PipeClass::MainProcess,
            lane_hint: LaneHint::Main,
        },
        OffPageConnector {
            direction: ConnectorDirection::Outbound,
            title: "PROCESS OUTLET".to_string(),
            line_number: String::new(),
            sheet_ref: String::new(),
            pipe_class: PipeClass::MainProcess,
            lane_hint: LaneHint::Main,
        },
    ];
    let mut pipes = vec![
        PipeEdge {
            id: "pipe-main-suction".to_string(),
            line_number: String::new(),
            service_code: String::new(),
            class: PipeClass::MainProcess,
            from: "IN-MAIN".to_string(),
            to: primary_tag.clone(),
            lane_hint: LaneHint::Main,
            spec_break: None,
        },
        PipeEdge {
            id: "pipe-main-discharge".to_string(),
            line_number: String::new(),
            service_code: String::new(),
            class: PipeClass::MainProcess,
            from: primary_tag,
            to: "OUT-MAIN".to_string(),
            lane_hint: LaneHint::Main,
            spec_break: None,
        },
    ];

    if valves.iter().any(|v| v.lane_hint == LaneHint::Flare) {
        connectors.push(OffPageConnector {
            direction: ConnectorDirection::Outbound,
            title: "RELIEF / FLARE HEADER".to_string(),
            line_number: String::new(),
            sheet_ref: String::new(),
            pipe_class: PipeClass::AuxReliefLube,
            lane_hint: LaneHint::Flare,
        });
    }
    if valves.iter().any(|v| v.lane_hint == LaneHint::Recycle) {
        connectors.push(OffPageConnector {
            direction: ConnectorDirection::Outbound,
            title: "RECYCLE / CONTROL RETURN".to_string(),
            line_number: String::new(),
            sheet_ref: String::new(),
            pipe_class: PipeClass::MainProcess,
            lane_hint: LaneHint::Recycle,
        });
    }
    if valves.iter().any(|v| v.lane_hint == LaneHint::Drain1) {
        connectors.push(OffPageConnector {
            direction: ConnectorDirection::Outbound,
            title: "DRAIN HEADER".to_string(),
            line_number: String::new(),
            sheet_ref: String::new(),
            pipe_class: PipeClass::Drain,
            lane_hint: LaneHint::Drain1,
        });
        pipes.push(PipeEdge {
            id: "pipe-drain-1".to_string(),
            line_number: String::new(),
            service_code: String::new(),
            class: PipeClass::Drain,
            from: "DISCH-TEE".to_string(),
            to: "OUT-DRAIN1".to_string(),
            lane_hint: LaneHint::Drain1,
            spec_break: None,
        });
    }

    model.connectors = connectors;
    model.pipes = pipes;
    model.valves = valves;
    model.instruments = insts;
    model.flow_elements = flow_elements;
    model.design_specs = vec![
        (
            "DISPLAY STANDARD".to_string(),
            "HONEYWELL EXPERION PKS / ISA-101".to_string(),
        ),
        (
            "AVEVA PI VISION".to_string(),
            "3840x2160 (4K) / 3072x1806 STATIC BG".to_string(),
        ),
        (
            "INSTRUMENTS".to_string(),
            model.instruments.len().to_string(),
        ),
        ("VALVES".to_string(), model.valves.len().to_string()),
        ("EQUIPMENT".to_string(), model.equipment.len().to_string()),
    ];
    model
}

/// Synthetic vendor-neutral engineering reference JSON model for demonstrating the
/// P&ID → Honeywell Experion PKS 4K / AVEVA PI Vision pipeline (`P-101A` — Process Circulation Pump A).
pub const DEMO_PROCESS_PUMP_JSON: &str = r##"{
  "metadata": {
    "doc_number": "PID-100-001",
    "revision": "A",
    "title": "PROCESS CIRCULATION PUMP A",
    "primary_tag": "P-101A",
    "module_code": "UNIT 100",
    "project_name": "PROCESS PLANT HMI",
    "equipment_rating": "API 610"
  },
  "equipment": [
    {
      "tag": "P-101A",
      "label": "PROCESS CIRCULATION PUMP A",
      "subtitle": "API 610 · 420 m³/h · ΔP 18.5 bar · 450 kW",
      "ref_doc": "PID-100-001",
      "kind": "centrifugal_pump",
      "is_primary": true,
      "motor_tag": "M-101A",
      "motor_power": "450 kW",
      "nozzles": ["N1", "N2"],
      "zone_hint": "main_process"
    },
    {
      "tag": "F-101A/B",
      "label": "DUPLEX SUCTION STRAINER",
      "subtitle": "200 MESH DUPLEX",
      "ref_doc": null,
      "kind": "duplex_filter",
      "is_primary": false,
      "motor_tag": null,
      "motor_power": null,
      "nozzles": ["IN", "OUT"],
      "zone_hint": "main_process"
    },
    {
      "tag": "V-102",
      "label": "SEAL OIL RESERVOIR",
      "subtitle": "SEAL OIL UNIT",
      "ref_doc": "PID-100-002",
      "kind": "vertical_vessel",
      "is_primary": false,
      "motor_tag": null,
      "motor_power": null,
      "nozzles": ["SUP", "RET"],
      "zone_hint": "top_mid"
    }
  ],
  "nav_packages": [
    {
      "tag": "VMS-101A",
      "title": "MACHINERY MONITORING",
      "subtitle": "VIBRATION & BEARING TEMP",
      "extra_lines": ["RADIAL / AXIAL PROBES", "PSD 2oo3 VOTING"],
      "target_sheet": "003",
      "show_nav_button": true,
      "zone_hint": "top_left",
      "is_motor_panel": false,
      "is_psd": true,
      "status_chips": []
    },
    {
      "tag": "PKG-102",
      "title": "LUBE OIL CONSOLE",
      "subtitle": "API 614 AUXILIARY SKID",
      "extra_lines": ["REF: PID-100-002", "DUAL COOLERS & FILTERS"],
      "target_sheet": "002",
      "show_nav_button": true,
      "zone_hint": "top_mid",
      "is_motor_panel": false,
      "is_psd": false,
      "status_chips": []
    },
    {
      "tag": "MCC-101A",
      "title": "MOTOR MCC / PSD",
      "subtitle": "M-101A · 6.6 kV · 450 kW",
      "extra_lines": ["START / STOP INTERLOCK"],
      "target_sheet": null,
      "show_nav_button": false,
      "zone_hint": "main_process",
      "is_motor_panel": true,
      "is_psd": true,
      "status_chips": ["RUN / STOP", "PSD TRIP"]
    }
  ],
  "valves": [
    {
      "tag": "HV-101",
      "kind": { "type": "manual_isolation" },
      "line_ref": "10-PR-1001-A1",
      "lane_hint": "main",
      "order": 1,
      "normal_state": "LO",
      "spec_break": null
    },
    {
      "tag": "XV-101",
      "kind": { "type": "shutdown_actuated", "fail_mode": "FC", "size": "10\"", "solenoid_tag": "XY-101" },
      "line_ref": "10-PR-1001-A1",
      "lane_hint": "main",
      "order": 2,
      "normal_state": null,
      "spec_break": null
    },
    {
      "tag": "PSV-101",
      "kind": { "type": "pressure_safety_angle", "setpoint": "25.0 barg", "note": "THERMAL / OVERPRESSURE" },
      "line_ref": "04-FL-1005-A1",
      "lane_hint": "flare",
      "order": 3,
      "normal_state": null,
      "spec_break": null
    },
    {
      "tag": "FV-103",
      "kind": { "type": "control_modulating", "fail_mode": "FO", "size": "4\"" },
      "line_ref": "04-PR-1003-B2",
      "lane_hint": "recycle",
      "order": 4,
      "normal_state": null,
      "spec_break": "25 barg (B2) | 10 barg (A1)"
    },
    {
      "tag": "NRV-102",
      "kind": { "type": "check_non_return" },
      "line_ref": "08-PR-1002-B2",
      "lane_hint": "main",
      "order": 5,
      "normal_state": null,
      "spec_break": null
    },
    {
      "tag": "XV-102",
      "kind": { "type": "shutdown_actuated", "fail_mode": "FC", "size": "8\"", "solenoid_tag": "XY-102" },
      "line_ref": "08-PR-1002-B2",
      "lane_hint": "main",
      "order": 6,
      "normal_state": null,
      "spec_break": null
    },
    {
      "tag": "HV-102",
      "kind": { "type": "manual_isolation" },
      "line_ref": "08-PR-1002-B2",
      "lane_hint": "main",
      "order": 7,
      "normal_state": "LO",
      "spec_break": null
    },
    {
      "tag": "HV-104",
      "kind": { "type": "manual_isolation" },
      "line_ref": "02-DR-1010-A1",
      "lane_hint": "drain1",
      "order": 8,
      "normal_state": "NC",
      "spec_break": null
    },
    {
      "tag": "HV-105",
      "kind": { "type": "manual_isolation" },
      "line_ref": "02-DR-1011-A1",
      "lane_hint": "drain2",
      "order": 9,
      "normal_state": "NC",
      "spec_break": null
    }
  ],
  "flow_elements": [
    {
      "tag": "FE-103",
      "element_type": "FE",
      "line_ref": "08-PR-1002-B2",
      "lane_hint": "main",
      "order": 1
    }
  ],
  "instruments": [
    {
      "tag": "VI-101A",
      "transmitter_tag": "VIT",
      "unit": "mm/s",
      "alarms": ["VAH", "VAHH"],
      "is_psd": true,
      "is_local_gauge": false,
      "detail_note": "DE BEARING VIBRATION",
      "linked_to": "P-101A",
      "attached_to": { "kind": "aux_zone", "zone": "top_left" },
      "controls_valve": null
    },
    {
      "tag": "TI-101A",
      "transmitter_tag": "TIT",
      "unit": "°C",
      "alarms": ["TAH", "TAHH"],
      "is_psd": true,
      "is_local_gauge": false,
      "detail_note": "BEARING TEMPERATURE",
      "linked_to": "P-101A",
      "attached_to": { "kind": "aux_zone", "zone": "top_left" },
      "controls_valve": null
    },
    {
      "tag": "LI-102",
      "transmitter_tag": "LIT",
      "unit": "%",
      "alarms": ["LALL", "LAL", "LAH"],
      "is_psd": false,
      "is_local_gauge": false,
      "detail_note": "SEAL OIL RESERVOIR LEVEL",
      "linked_to": "V-102",
      "attached_to": { "kind": "aux_zone", "zone": "top_mid" },
      "controls_valve": null
    },
    {
      "tag": "PDI-101",
      "transmitter_tag": "PDIT",
      "unit": "bar",
      "alarms": ["PDAH", "PDAHH"],
      "is_psd": false,
      "is_local_gauge": false,
      "detail_note": "STRAINER DIFF PRESSURE",
      "linked_to": "F-101A/B",
      "attached_to": { "kind": "main_suction" },
      "controls_valve": null
    },
    {
      "tag": "PI-101",
      "transmitter_tag": "PIT",
      "unit": "barg",
      "alarms": ["PALL", "PAL", "PAH"],
      "is_psd": true,
      "is_local_gauge": false,
      "detail_note": "PUMP SUCTION PRESSURE",
      "linked_to": null,
      "attached_to": { "kind": "main_suction" },
      "controls_valve": null
    },
    {
      "tag": "TI-102",
      "transmitter_tag": "TIT",
      "unit": "°C",
      "alarms": ["TAH"],
      "is_psd": false,
      "is_local_gauge": false,
      "detail_note": "DISCHARGE TEMPERATURE",
      "linked_to": null,
      "attached_to": { "kind": "main_discharge" },
      "controls_valve": null
    },
    {
      "tag": "PI-102",
      "transmitter_tag": "PIT",
      "unit": "barg",
      "alarms": ["PAL", "PAH", "PAHH"],
      "is_psd": true,
      "is_local_gauge": false,
      "detail_note": "PUMP DISCHARGE PRESSURE",
      "linked_to": null,
      "attached_to": { "kind": "main_discharge" },
      "controls_valve": null
    },
    {
      "tag": "FIC-103",
      "transmitter_tag": "FIT",
      "unit": "m³/h",
      "alarms": ["FALL", "FAL"],
      "is_psd": false,
      "is_local_gauge": false,
      "detail_note": "MINIMUM FLOW CONTROLLER",
      "linked_to": "FE-103",
      "attached_to": { "kind": "main_discharge" },
      "controls_valve": "FV-103"
    },
    {
      "tag": "PG-104",
      "transmitter_tag": null,
      "unit": "barg",
      "alarms": [],
      "is_psd": false,
      "is_local_gauge": true,
      "detail_note": "LOCAL DISCHARGE GAUGE",
      "linked_to": null,
      "attached_to": { "kind": "main_discharge" },
      "controls_valve": null
    }
  ],
  "connectors": [
    {
      "direction": "inbound",
      "title": "FROM FEED SEPARATOR V-100",
      "line_number": "10-PR-1001-A1",
      "sheet_ref": "000",
      "pipe_class": "main_process",
      "lane_hint": "main"
    },
    {
      "direction": "outbound",
      "title": "TO PROCESS HEADER",
      "line_number": "08-PR-1002-B2",
      "sheet_ref": "004",
      "pipe_class": "main_process",
      "lane_hint": "main"
    },
    {
      "direction": "outbound",
      "title": "TO FLARE HEADER",
      "line_number": "04-FL-1005-A1",
      "sheet_ref": "030",
      "pipe_class": "aux_relief_lube",
      "lane_hint": "flare"
    },
    {
      "direction": "outbound",
      "title": "MIN FLOW RECYCLE TO V-100",
      "line_number": "04-PR-1003-B2",
      "sheet_ref": "000",
      "pipe_class": "main_process",
      "lane_hint": "recycle"
    },
    {
      "direction": "outbound",
      "title": "TO CLOSED DRAIN HEADER",
      "line_number": "02-DR-1010-A1",
      "sheet_ref": "034",
      "pipe_class": "drain",
      "lane_hint": "drain1"
    },
    {
      "direction": "outbound",
      "title": "TO OPEN DRAIN SYSTEM",
      "line_number": "02-DR-1011-A1",
      "sheet_ref": "034",
      "pipe_class": "drain",
      "lane_hint": "drain2"
    }
  ],
  "pipes": [
    {
      "id": "pipe-main-suction",
      "line_number": "10-PR-1001-A1",
      "service_code": "PR",
      "class": "main_process",
      "from": "IN-MAIN",
      "to": "P-101A",
      "lane_hint": "main",
      "spec_break": null
    },
    {
      "id": "pipe-main-discharge",
      "line_number": "08-PR-1002-B2",
      "service_code": "PR",
      "class": "main_process",
      "from": "P-101A",
      "to": "OUT-MAIN",
      "lane_hint": "main",
      "spec_break": null
    },
    {
      "id": "pipe-recycle",
      "line_number": "04-PR-1003-B2",
      "service_code": "PR",
      "class": "main_process",
      "from": "FE-103",
      "to": "OUT-RECYCLE",
      "lane_hint": "recycle",
      "spec_break": null
    },
    {
      "id": "pipe-flare",
      "line_number": "04-FL-1005-A1",
      "service_code": "FL",
      "class": "aux_relief_lube",
      "from": "PSV-101",
      "to": "OUT-FLARE",
      "lane_hint": "flare",
      "spec_break": null
    },
    {
      "id": "pipe-lube-down",
      "line_number": "02-LO-1008-A1",
      "service_code": "LO",
      "class": "aux_relief_lube",
      "from": "V-102",
      "to": "P-101A",
      "lane_hint": "main",
      "spec_break": null
    },
    {
      "id": "pipe-lube-ret",
      "line_number": "02-LO-1009-A1",
      "service_code": "LO",
      "class": "aux_relief_lube",
      "from": "P-101A",
      "to": "V-102",
      "lane_hint": "main",
      "spec_break": null
    },
    {
      "id": "pipe-drain-1",
      "line_number": "02-DR-1010-A1",
      "service_code": "DR",
      "class": "drain",
      "from": "DISCH-TEE",
      "to": "OUT-DRAIN1",
      "lane_hint": "drain1",
      "spec_break": null
    },
    {
      "id": "pipe-drain-2",
      "line_number": "02-DR-1011-A1",
      "service_code": "DR",
      "class": "drain",
      "from": "P-101A",
      "to": "OUT-DRAIN2",
      "lane_hint": "drain2",
      "spec_break": null
    }
  ],
  "control_signals": [
    {
      "from_tag": "FIC-103",
      "to_tag": "FV-103",
      "label": "4-20mA",
      "is_psd": false
    }
  ],
  "design_specs": [
    ["EQUIPMENT TAG", "P-101A (CENTRIFUGAL PUMP)"],
    ["DESIGN FLOW", "420 m³/h (2 × 100%)"],
    ["DIFFERENTIAL HEAD", "18.5 bar"],
    ["DRIVER RATING", "450 kW · 6.6 kV · 3-PHASE"],
    ["DESIGN PRESSURE", "25.0 barg @ 85 °C"],
    ["HMI STANDARD", "EXPERION PKS / ISA-101 · PI VISION BG"]
  ]
}"##;

/// Parses and returns the built-in synthetic `P-101A` process pump `HmiModel`.
pub fn sample_process_pump_model() -> HmiModel {
    serde_json::from_str(DEMO_PROCESS_PUMP_JSON)
        .expect("embedded DEMO_PROCESS_PUMP_JSON must be valid HmiModel")
}
