//! Intermediate Representation (`HmiModel` / `PidGraph`) for the 6-stage P&ID → Experion PKS 4K pipeline.
//!
//! Represents the semantic process graph independently from raw PDF vector primitives,
//! filtering out CAD clutter (grid borders, flanges, local 0.75" drains, tie-points, approval stamps).

use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HmiModel {
    pub metadata: DisplayMetadata,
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
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DisplayMetadata {
    pub doc_number: String,       // ex: "4103-MI20-90DP-1211-001"
    pub revision: String,         // ex: "AB"
    pub title: String,            // ex: "FLOWLINE CIRCULATION PUMP B"
    pub primary_tag: String,      // ex: "PBE-1210B"
    pub module_code: String,      // ex: "MODULE 2P"
    pub project_name: String,     // ex: "MODEC / EXXONMOBIL UARU PROJECT"
    pub equipment_rating: String, // ex: "API 610 S-6"
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum EquipmentKind {
    #[default]
    CentrifugalPump,
    DuplexFilter,
    VerticalVessel,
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
    ControlModulating {
        fail_mode: String,
        size: String,
    }, // FV / PV / LV
    PressureSafetyAngle {
        setpoint: String,
        #[serde(default)]
        note: Option<String>,
    }, // PSV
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
    pub tag: String, // ex: "PI-1211-05"
    #[serde(default)]
    pub transmitter_tag: Option<String>, // ex: "PIT", "TIT", "FIT", "PDIT"
    #[serde(default)]
    pub unit: String, // ex: "barg", "°C", "m³/h", "bar", "mm/s"
    #[serde(default)]
    pub alarms: Vec<String>, // ex: ["PAHH", "PAL", "PALL"]
    #[serde(default)]
    pub is_psd: bool, // true -> badge PSD/SIS
    #[serde(default)]
    pub is_local_gauge: bool, // true -> circular local field gauge (e.g. PG-1211-09)
    #[serde(default)]
    pub detail_note: Option<String>, // ex: "PSD VIB TRIP", "PSD TEMP TRIP"
    #[serde(default)]
    pub linked_to: Option<String>, // ex: "8P-CP-6250A" or "FE-1211-11"
    #[serde(default)]
    pub attached_to: AttachmentRef,
    #[serde(default)]
    pub controls_valve: Option<String>, // ex: FIC-1211-11A -> FV-1211-11A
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
        EquipmentKind::VerticalVessel => "PROCESS VESSEL".to_string(),
        EquipmentKind::DuplexFilter => "DUPLEX STRAINER / FILTER".to_string(),
        EquipmentKind::Generic => "PROCESS EQUIPMENT".to_string(),
    }
}

fn loop_stem(suffix: &str) -> String {
    // Strip trailing single letter suffix (e.g. "1211-11A" -> "1211-11") for flexible loop matching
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

/// Builds a deterministic, ISA-101 compliant `HmiModel` from a flat list of P&ID instruments/tags.
/// Used when running offline directly from a desktop project (without VLM tiles).
/// Never injects hardcoded MODEC/PBE-1210B metadata, synthetic valves, or fabricated line numbers.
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
        ..Default::default()
    };

    let mut seen_tags: HashSet<String> = HashSet::new();
    let mut valves = Vec::new();
    let mut insts = Vec::new();
    let mut flow_elements = Vec::new();
    let mut detected_equipment: Vec<EquipmentNode> = Vec::new();
    let mut area_codes: HashSet<String> = HashSet::new();

    for (idx, item) in instruments.iter().enumerate() {
        let tag = normalize_tag_canonical(&item.tag);
        if tag.is_empty() || !seen_tags.insert(tag.clone()) {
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
                line_ref: if layer_up.contains("DISCH") || desc_up.contains("DISCHARGE") {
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
                || matches!(eff_prefix.as_str(), "FV" | "FCV")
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
                line_ref: "CONTROL LOOP".to_string(),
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
                line_ref: if layer_up.contains("DISCH") || desc_up.contains("DISCHARGE") {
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

        // 6. Primary flow elements
        if matches!(eff_prefix.as_str(), "FE" | "FO" | "RO") {
            flow_elements.push(FlowElementNode {
                tag,
                element_type: eff_prefix,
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
                EquipmentKind::VerticalVessel if !detected_equipment.is_empty() => ZoneHint::TopMid,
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
                is_primary: false, // promoted below
                motor_tag: has_motor.then(|| format!("M-{tag}")),
                motor_power: None,
                nozzles: vec!["N1".to_string(), "N2".to_string()],
                zone_hint,
            });
            continue;
        }

        // 8. Field gauges & DCS/SIS instrument data boxes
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
        } else if insts.len() % 3 == 0 {
            AttachmentRef::MainSuction
        } else {
            AttachmentRef::MainDischarge
        };

        let tx_code = if !fn_up.is_empty() {
            Some(fn_up)
        } else if !eff_prefix.is_empty() {
            Some(eff_prefix.clone())
        } else {
            None
        };

        insts.push(InstrumentNode {
            tag,
            transmitter_tag: tx_code,
            unit: item.unit.trim().to_string(),
            alarms: item.alarms.clone(),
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
            _ => &[],
        };
        if !target_valve_prefixes.is_empty() {
            if let Some(matched_valve) = valves.iter().find(|v| {
                let (v_area, v_pref, v_suf) = extract_isa_parts(&v.tag);
                target_valve_prefixes.contains(&v_pref.as_str())
                    && (v_area == inst_area || v_area.is_none() || inst_area.is_none())
                    && (v_suf == suffix || loop_stem(&v_suf) == stem)
            }) {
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

/// Ground-truth engineering JSON model for MODEC / ExxonMobil UARU FPSO P&ID
/// `4103-MI20-90DP-1211-001 (Rev AB)` — **FLOWLINE CIRCULATION PUMP B (`PBE-1210B`)**.
pub const PBE_1210B_FIXTURE_JSON: &str = r##"{
  "metadata": {
    "doc_number": "4103-MI20-90DP-1211-001",
    "revision": "AB",
    "title": "FLOWLINE CIRCULATION PUMP B",
    "primary_tag": "PBE-1210B",
    "module_code": "MODULE 2P",
    "project_name": "MODEC / EXXONMOBIL UARU PROJECT",
    "equipment_rating": "API 610 S-6"
  },
  "equipment": [
    {
      "tag": "PBE-1210B",
      "label": "FLOWLINE CIRCULATION PUMP B",
      "subtitle": "API 610 S-6 · 484 m³/h (3×33%) · ΔP 270.8 bar · 5553.2 kW",
      "ref_doc": null,
      "kind": "centrifugal_pump",
      "is_primary": true,
      "motor_tag": "PBE-1210B",
      "motor_power": "5553.2 kW",
      "nozzles": ["N1 12\"", "N2 8\""],
      "zone_hint": "main_process"
    },
    {
      "tag": "SPS-121103A/B",
      "label": "DUPLEX BASKET STRAINER",
      "subtitle": "DUPLEX BASKET STRAINER",
      "ref_doc": null,
      "kind": "duplex_filter",
      "is_primary": false,
      "motor_tag": null,
      "motor_power": null,
      "nozzles": ["A", "B"],
      "zone_hint": "main_process"
    },
    {
      "tag": "ZZZ-1211B",
      "label": "RUNDOWN TANK",
      "subtitle": "RUNDOWN TANK",
      "ref_doc": "REF: 4103-MI20-90DP-1212-001",
      "kind": "vertical_vessel",
      "is_primary": false,
      "motor_tag": null,
      "motor_power": null,
      "nozzles": ["LO-OUT", "LO-RET"],
      "zone_hint": "top_mid"
    }
  ],
  "nav_packages": [
    {
      "tag": "PBE-1210B AUX",
      "title": "PBE-1210B AUX",
      "subtitle": "REF: 4103-94-1220-G12-0002-001",
      "extra_lines": ["MODEC P&IDs: 1212 / 1213 / 1214 / 1215"],
      "target_sheet": null,
      "show_nav_button": true,
      "zone_hint": "top_left",
      "is_motor_panel": false,
      "is_psd": false,
      "status_chips": []
    },
    {
      "tag": "8P-CP-6250A",
      "title": "8P-CP-6250A",
      "subtitle": "VIBRATION MONITORING UCP",
      "extra_lines": ["PSD VIB / BEARING TEMP INTERFACE"],
      "target_sheet": null,
      "show_nav_button": true,
      "zone_hint": "top_left",
      "is_motor_panel": false,
      "is_psd": true,
      "status_chips": []
    },
    {
      "tag": "ZZZ-1210B",
      "title": "ZZZ-1210B",
      "subtitle": "FLOWLINE CIRC. PUMP PACKAGE",
      "extra_lines": [
        "REF: 4103-MI20-90DP-1212-001",
        "VENDOR: 4103-94-1220-G12-0002-001"
      ],
      "target_sheet": null,
      "show_nav_button": true,
      "zone_hint": "top_mid",
      "is_motor_panel": false,
      "is_psd": false,
      "status_chips": []
    },
    {
      "tag": "PBE-1210B",
      "title": "PBE-1210B",
      "subtitle": "MCC / ICSS",
      "extra_lines": [],
      "target_sheet": null,
      "show_nav_button": false,
      "zone_hint": "main_process",
      "is_motor_panel": true,
      "is_psd": false,
      "status_chips": ["RUN / STOP"]
    },
    {
      "tag": "XY-1210B-99",
      "title": "XY-1210B-99",
      "subtitle": "PSD PUMP TRIP · TYPE 4",
      "extra_lines": [],
      "target_sheet": null,
      "show_nav_button": false,
      "zone_hint": "main_process",
      "is_motor_panel": true,
      "is_psd": true,
      "status_chips": ["PSD TRIP"]
    }
  ],
  "valves": [
    {
      "tag": "1211-001",
      "kind": { "type": "manual_isolation" },
      "line_ref": "12-PO-A2-120101-6H1",
      "lane_hint": "main",
      "order": 1,
      "normal_state": null,
      "spec_break": null
    },
    {
      "tag": "XV-1211-01",
      "kind": { "type": "shutdown_actuated", "fail_mode": "FC", "size": "12\"", "solenoid_tag": "XY-1211-01" },
      "line_ref": "12-PO-A2-120101-6H1",
      "lane_hint": "main",
      "order": 2,
      "normal_state": null,
      "spec_break": null
    },
    {
      "tag": "1211-031",
      "kind": { "type": "check_non_return" },
      "line_ref": "10-PO-G2-121110-6H1",
      "lane_hint": "main",
      "order": 4,
      "normal_state": null,
      "spec_break": null
    },
    {
      "tag": "1211-032",
      "kind": { "type": "check_non_return" },
      "line_ref": "10-PO-G2-121110-6H1",
      "lane_hint": "main",
      "order": 5,
      "normal_state": null,
      "spec_break": null
    },
    {
      "tag": "XV-1211-13",
      "kind": { "type": "shutdown_actuated", "fail_mode": "FC", "size": "10\"", "solenoid_tag": "XY-1211-13" },
      "line_ref": "10-PO-G2-121110-6H1",
      "lane_hint": "main",
      "order": 6,
      "normal_state": null,
      "spec_break": null
    },
    {
      "tag": "1211-034",
      "kind": { "type": "manual_isolation" },
      "line_ref": "10-PO-G2-121110-6H1",
      "lane_hint": "main",
      "order": 7,
      "normal_state": "NC",
      "spec_break": null
    },
    {
      "tag": "FV-1211-11A",
      "kind": { "type": "control_modulating", "fail_mode": "FO", "size": "8\"" },
      "line_ref": "10-PO-G2-121105-6H1",
      "lane_hint": "recycle",
      "order": 1,
      "normal_state": null,
      "spec_break": null
    },
    {
      "tag": "XV-1211-28",
      "kind": { "type": "shutdown_actuated", "fail_mode": "FC", "size": "10\"", "solenoid_tag": "XY-1211-28" },
      "line_ref": "10-PO-G2-121105-6H1",
      "lane_hint": "recycle",
      "order": 2,
      "normal_state": null,
      "spec_break": "380 barg (G2) | 16 barg (A2)"
    },
    {
      "tag": "1211-022",
      "kind": { "type": "manual_isolation" },
      "line_ref": "10-PO-A2-121111",
      "lane_hint": "recycle",
      "order": 3,
      "normal_state": "LO",
      "spec_break": null
    },
    {
      "tag": "PSV-1211-04",
      "kind": { "type": "pressure_safety_angle", "setpoint": "14.9 barg", "note": "REVERSE FLOW" },
      "line_ref": "10-FL-A2N-121107",
      "lane_hint": "flare",
      "order": 1,
      "normal_state": null,
      "spec_break": null
    },
    {
      "tag": "1211-010",
      "kind": { "type": "manual_isolation" },
      "line_ref": "10-FL-A2N-121107",
      "lane_hint": "flare",
      "order": 2,
      "normal_state": "LO",
      "spec_break": null
    },
    {
      "tag": "1211-014",
      "kind": { "type": "manual_isolation" },
      "line_ref": "02-DF-G2-121127-6H1",
      "lane_hint": "drain1",
      "order": 1,
      "normal_state": null,
      "spec_break": null
    },
    {
      "tag": "1211-018",
      "kind": { "type": "manual_isolation" },
      "line_ref": "02-DF-G2-121127-6H1",
      "lane_hint": "drain1",
      "order": 2,
      "normal_state": null,
      "spec_break": null
    },
    {
      "tag": "1211-019",
      "kind": { "type": "manual_isolation" },
      "line_ref": "02-DC-G2N-121128",
      "lane_hint": "drain1",
      "order": 3,
      "normal_state": "NC",
      "spec_break": null
    },
    {
      "tag": "1211-040",
      "kind": { "type": "manual_isolation" },
      "line_ref": "02-PO-G2-121112",
      "lane_hint": "drain3",
      "order": 1,
      "normal_state": null,
      "spec_break": null
    },
    {
      "tag": "1211-041",
      "kind": { "type": "manual_isolation" },
      "line_ref": "02-DC-G2N-121113",
      "lane_hint": "drain3",
      "order": 2,
      "normal_state": "NC",
      "spec_break": null
    }
  ],
  "instruments": [
    {
      "tag": "PDI-1211-02",
      "transmitter_tag": "PDIT",
      "unit": "bar",
      "alarms": ["PDAH"],
      "is_psd": false,
      "is_local_gauge": false,
      "detail_note": null,
      "linked_to": "SPS-121103A/B",
      "attached_to": { "kind": "main_suction" },
      "controls_valve": null
    },
    {
      "tag": "PI-1211-05",
      "transmitter_tag": "PIT",
      "unit": "barg",
      "alarms": ["PAHH", "PAL", "PALL"],
      "is_psd": true,
      "is_local_gauge": false,
      "detail_note": null,
      "linked_to": null,
      "attached_to": { "kind": "main_suction" },
      "controls_valve": null
    },
    {
      "tag": "TI-1211-15",
      "transmitter_tag": "TIT",
      "unit": "°C",
      "alarms": ["TAHH"],
      "is_psd": true,
      "is_local_gauge": false,
      "detail_note": null,
      "linked_to": null,
      "attached_to": { "kind": "main_suction" },
      "controls_valve": null
    },
    {
      "tag": "TI-1211-12",
      "transmitter_tag": "TIT",
      "unit": "°C",
      "alarms": ["TAH"],
      "is_psd": false,
      "is_local_gauge": false,
      "detail_note": null,
      "linked_to": null,
      "attached_to": { "kind": "main_discharge" },
      "controls_valve": null
    },
    {
      "tag": "PI-1211-07",
      "transmitter_tag": "PIT",
      "unit": "barg",
      "alarms": ["PAHH", "PALL"],
      "is_psd": true,
      "is_local_gauge": false,
      "detail_note": null,
      "linked_to": null,
      "attached_to": { "kind": "main_discharge" },
      "controls_valve": null
    },
    {
      "tag": "PG-1211-09",
      "transmitter_tag": "PG",
      "unit": "barg",
      "alarms": [],
      "is_psd": false,
      "is_local_gauge": true,
      "detail_note": "LOCAL",
      "linked_to": null,
      "attached_to": { "kind": "main_discharge" },
      "controls_valve": null
    },
    {
      "tag": "PI-1211-10",
      "transmitter_tag": "PIT",
      "unit": "barg",
      "alarms": ["PAH", "PAL"],
      "is_psd": false,
      "is_local_gauge": false,
      "detail_note": null,
      "linked_to": null,
      "attached_to": { "kind": "main_discharge" },
      "controls_valve": null
    },
    {
      "tag": "FIC-1211-11A",
      "transmitter_tag": "FIT",
      "unit": "m³/h",
      "alarms": ["FAL"],
      "is_psd": false,
      "is_local_gauge": false,
      "detail_note": null,
      "linked_to": "FE-1211-11",
      "attached_to": { "kind": "main_discharge" },
      "controls_valve": "FV-1211-11A"
    },
    {
      "tag": "FI-1211-11B",
      "transmitter_tag": "FIT",
      "unit": "m³/h",
      "alarms": ["FALL"],
      "is_psd": true,
      "is_local_gauge": false,
      "detail_note": null,
      "linked_to": "FE-1211-11",
      "attached_to": { "kind": "main_discharge" },
      "controls_valve": null
    },
    {
      "tag": "VAHH-1210B-99",
      "transmitter_tag": "VMS",
      "unit": "mm/s",
      "alarms": ["PSD VIB TRIP"],
      "is_psd": true,
      "is_local_gauge": false,
      "detail_note": "PSD VIB TRIP",
      "linked_to": "8P-CP-6250A",
      "attached_to": { "kind": "aux_zone", "zone": "top_left" },
      "controls_valve": null
    },
    {
      "tag": "TAHH-1210B-99",
      "transmitter_tag": "VMS",
      "unit": "°C",
      "alarms": ["PSD TEMP TRIP"],
      "is_psd": true,
      "is_local_gauge": false,
      "detail_note": "PSD TEMP TRIP",
      "linked_to": "8P-CP-6250A",
      "attached_to": { "kind": "aux_zone", "zone": "top_left" },
      "controls_valve": null
    }
  ],
  "flow_elements": [
    {
      "tag": "FE-1211-11",
      "element_type": "FE",
      "line_ref": "10-PO-G2-121110-6H1",
      "lane_hint": "main",
      "order": 1
    }
  ],
  "connectors": [
    {
      "direction": "inbound",
      "title": "FROM CIRC. HEATER / CARGO PUMP",
      "line_number": "12-PO-A2-120101-6H1",
      "sheet_ref": "1201",
      "pipe_class": "main_process",
      "lane_hint": "main"
    },
    {
      "direction": "outbound",
      "title": "TO LP FLARE HEADER",
      "line_number": "10-FL-A2N-121107",
      "sheet_ref": "3011",
      "pipe_class": "aux_relief_lube",
      "lane_hint": "flare"
    },
    {
      "direction": "outbound",
      "title": "TO CARGO OIL TANK",
      "line_number": "10-PO-A2-121111",
      "sheet_ref": "1201",
      "pipe_class": "main_process",
      "lane_hint": "recycle"
    },
    {
      "direction": "outbound",
      "title": "TO SERVICE HDR & RISER DIST.",
      "line_number": "10-PO-G2-121110-6H1",
      "sheet_ref": "1201",
      "pipe_class": "main_process",
      "lane_hint": "main"
    },
    {
      "direction": "outbound",
      "title": "TO CLOSED DRAIN HDR (2500#)",
      "line_number": "02-DC-G2N-121128",
      "sheet_ref": "3403",
      "pipe_class": "drain",
      "lane_hint": "drain1"
    },
    {
      "direction": "outbound",
      "title": "TO HAZARDOUS OPEN DRAIN HDR",
      "line_number": "04-DO-A2-121102",
      "sheet_ref": "3414",
      "pipe_class": "drain",
      "lane_hint": "drain2"
    },
    {
      "direction": "outbound",
      "title": "TO CLOSED DRAIN HDR (2500#)",
      "line_number": "02-DC-G2N-121113",
      "sheet_ref": "3403",
      "pipe_class": "drain",
      "lane_hint": "drain3"
    }
  ],
  "pipes": [
    {
      "id": "p-suction",
      "line_number": "12-PO-A2-120101-6H1",
      "service_code": "PO",
      "class": "main_process",
      "from": "IN-1201",
      "to": "PBE-1210B",
      "lane_hint": "main",
      "spec_break": null
    },
    {
      "id": "p-discharge",
      "line_number": "10-PO-G2-121110-6H1",
      "service_code": "PO",
      "class": "main_process",
      "from": "PBE-1210B",
      "to": "OUT-1201-SVC",
      "lane_hint": "main",
      "spec_break": null
    },
    {
      "id": "p-recycle",
      "line_number": "10-PO-G2-121105-6H1",
      "service_code": "PO",
      "class": "main_process",
      "from": "PBE-1210B",
      "to": "OUT-1201-COT",
      "lane_hint": "recycle",
      "spec_break": "380 barg (G2) | 16 barg (A2)"
    },
    {
      "id": "p-recycle-out",
      "line_number": "10-PO-A2-121111",
      "service_code": "PO",
      "class": "main_process",
      "from": "1211-022",
      "to": "OUT-1201-COT",
      "lane_hint": "recycle",
      "spec_break": null
    },
    {
      "id": "p-psv-suction",
      "line_number": "08-PO-A2-121125",
      "service_code": "PO",
      "class": "aux_relief_lube",
      "from": "SUCTION-TEE",
      "to": "PSV-1211-04",
      "lane_hint": "flare",
      "spec_break": null
    },
    {
      "id": "p-flare",
      "line_number": "10-FL-A2N-121107",
      "service_code": "FL",
      "class": "aux_relief_lube",
      "from": "PSV-1211-04",
      "to": "OUT-3011",
      "lane_hint": "flare",
      "spec_break": null
    },
    {
      "id": "p-lube-down",
      "line_number": "03-LO-AS-121123",
      "service_code": "LO",
      "class": "aux_relief_lube",
      "from": "ZZZ-1211B",
      "to": "ZZZ-1210B",
      "lane_hint": "flare",
      "spec_break": null
    },
    {
      "id": "p-lube-ret",
      "line_number": "03-LO-AS-121124",
      "service_code": "LO",
      "class": "aux_relief_lube",
      "from": "ZZZ-1210B",
      "to": "ZZZ-1211B",
      "lane_hint": "flare",
      "spec_break": null
    },
    {
      "id": "p-drain-1",
      "line_number": "02-DF-G2-121127-6H1",
      "service_code": "DF",
      "class": "drain",
      "from": "DISCH-TEE",
      "to": "OUT-3403-1",
      "lane_hint": "drain1",
      "spec_break": null
    },
    {
      "id": "p-drain-1-out",
      "line_number": "02-DC-G2N-121128",
      "service_code": "DC",
      "class": "drain",
      "from": "1211-019",
      "to": "OUT-3403-1",
      "lane_hint": "drain1",
      "spec_break": null
    },
    {
      "id": "p-drain-2",
      "line_number": "03-DO-A2-121126 → 04-DO-A2-121102",
      "service_code": "DO",
      "class": "drain",
      "from": "PBE-1210B-BASE",
      "to": "OUT-3414",
      "lane_hint": "drain2",
      "spec_break": null
    },
    {
      "id": "p-drain-3",
      "line_number": "02-PO-G2-121112",
      "service_code": "DC",
      "class": "drain",
      "from": "PBE-1210B-CASING",
      "to": "OUT-3403-3",
      "lane_hint": "drain3",
      "spec_break": null
    }
  ],
  "control_signals": [
    {
      "from_tag": "FIC-1211-11A",
      "to_tag": "FV-1211-11A",
      "label": "MIN FLOW CTRL",
      "is_psd": false
    }
  ],
  "design_specs": [
    ["RATED FLOW", "484 m³/h (3×33%)"],
    ["DIFFERENTIAL PRESSURE", "270.8 bar"],
    ["MOTOR POWER", "5553.2 kW"],
    ["MATERIAL / CLASS", "API 610 S-6"],
    ["SUCTION RELIEF", "PSV-1211-04 — SET @ 14.9 barg (REVERSE FLOW TO LP FLARE)"],
    ["PSD INTERLOCKS", "XV-1211-01 / 13 / 28 (5s DELAY) | PAHH/PALL | FALL | VAHH / TAHH"]
  ]
}"##;

/// Parses and returns the ground-truth `PBE-1210B` (`4103-MI20-90DP-1211-001 Rev AB`) `HmiModel`.
pub fn sample_pbe_1210b_model() -> HmiModel {
    serde_json::from_str(PBE_1210B_FIXTURE_JSON)
        .expect("embedded PBE-1210B ground-truth JSON must be valid")
}
