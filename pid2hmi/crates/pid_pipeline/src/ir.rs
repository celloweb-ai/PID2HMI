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

/// Builds a deterministic, ISA-101 compliant `HmiModel` from a flat list of P&ID instruments/tags.
/// Used when running offline directly from a desktop project (without VLM tiles).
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
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("4103-MI20-00DP-0001-001")
        .to_string();

    let mut model = HmiModel {
        metadata: DisplayMetadata {
            doc_number: doc_no,
            revision: "AB1".to_string(),
            title: clean_title,
            primary_tag: "EQ-1001".to_string(),
            module_code: "MODULE TOPSIDES".to_string(),
            project_name: "MODEC / EXXONMOBIL UARU PROJECT".to_string(),
            equipment_rating: "ISA-101 / ASM HIGH-PERFORMANCE HMI".to_string(),
        },
        ..Default::default()
    };

    let mut seen_tags: HashSet<String> = HashSet::new();
    let mut valves = Vec::new();
    let mut insts = Vec::new();
    let mut flow_elements = Vec::new();
    let mut detected_equip_tag: Option<String> = None;

    for (idx, item) in instruments.iter().enumerate() {
        let tag = normalize_tag_canonical(&item.tag);
        if tag.is_empty() || !seen_tags.insert(tag.clone()) {
            continue;
        }
        let prefix = tag.split('-').next().unwrap_or("").to_ascii_uppercase();
        let desc_up = item.description.to_ascii_uppercase();
        let is_psd = prefix.starts_with("XV")
            || prefix.starts_with("SDV")
            || prefix.starts_with("BDV")
            || prefix.starts_with("ESD")
            || prefix.starts_with("PSD")
            || prefix.starts_with("UZ")
            || prefix.starts_with("ZS")
            || prefix.ends_with("Z")
            || desc_up.contains("ESD")
            || desc_up.contains("PSD")
            || desc_up.contains("SHUTDOWN");

        if matches!(prefix.as_str(), "XV" | "SDV" | "BDV" | "ESDV" | "SSV") {
            valves.push(ValveNode {
                tag: tag.clone(),
                kind: ValveKind::ShutdownActuated {
                    fail_mode: if prefix == "BDV" { "FO" } else { "FC" }.to_string(),
                    size: "10\"".to_string(),
                    solenoid_tag: None,
                },
                line_ref: "MAIN PROCESS".to_string(),
                lane_hint: if valves.len() % 4 == 3 {
                    LaneHint::Recycle
                } else {
                    LaneHint::Main
                },
                order: (idx as u32) + 1,
                normal_state: None,
                spec_break: None,
            });
            continue;
        }
        if matches!(
            prefix.as_str(),
            "FV" | "PV" | "LV" | "TV" | "CV" | "PCV" | "FCV" | "LCV"
        ) {
            valves.push(ValveNode {
                tag: tag.clone(),
                kind: ValveKind::ControlModulating {
                    fail_mode: "FO".to_string(),
                    size: "8\"".to_string(),
                },
                line_ref: "CONTROL LOOP".to_string(),
                lane_hint: if prefix == "FV" || prefix == "FCV" {
                    LaneHint::Recycle
                } else {
                    LaneHint::Main
                },
                order: (idx as u32) + 1,
                normal_state: None,
                spec_break: None,
            });
            continue;
        }
        if matches!(prefix.as_str(), "PSV" | "PRV" | "TSV") {
            valves.push(ValveNode {
                tag: tag.clone(),
                kind: ValveKind::PressureSafetyAngle {
                    setpoint: if item.unit.is_empty() {
                        "SETPOINT".to_string()
                    } else {
                        item.unit.clone()
                    },
                    note: None,
                },
                line_ref: "FLARE RELIEF".to_string(),
                lane_hint: LaneHint::Flare,
                order: (idx as u32) + 1,
                normal_state: None,
                spec_break: None,
            });
            continue;
        }
        if prefix == "FE" || prefix == "FO" || prefix == "RO" {
            flow_elements.push(FlowElementNode {
                tag: tag.clone(),
                element_type: prefix,
                line_ref: "MAIN PROCESS".to_string(),
                lane_hint: LaneHint::Main,
                order: (idx as u32) + 1,
            });
            continue;
        }
        if matches!(
            prefix.as_str(),
            "PBE" | "P" | "C" | "K" | "V" | "E" | "T" | "M"
        ) && detected_equip_tag.is_none()
        {
            detected_equip_tag = Some(tag.clone());
            continue;
        }

        let is_local_gauge = matches!(prefix.as_str(), "PG" | "TG" | "LG");
        let attached_to = if prefix.starts_with('F')
            || prefix.starts_with('T')
            || prefix.starts_with('V')
            || prefix.starts_with('X')
        {
            AttachmentRef::MainDischarge
        } else if prefix.starts_with("PD") || prefix.starts_with("DP") || insts.len() % 2 == 0 {
            AttachmentRef::MainSuction
        } else {
            AttachmentRef::MainDischarge
        };

        let tx_code = if item.function.trim().is_empty() {
            Some(prefix.clone())
        } else {
            Some(item.function.trim().to_ascii_uppercase())
        };

        insts.push(InstrumentNode {
            tag,
            transmitter_tag: tx_code,
            unit: item.unit.trim().to_string(),
            alarms: item.alarms.clone(),
            is_psd,
            is_local_gauge,
            detail_note: None,
            linked_to: None,
            attached_to,
            controls_valve: None,
        });
    }

    for inst in &mut insts {
        if let Some((pref, rest)) = inst.tag.split_once('-') {
            let target_valve_prefix = match pref {
                "FIC" | "FC" => Some("FV"),
                "PIC" | "PC" => Some("PV"),
                "LIC" | "LC" => Some("LV"),
                "TIC" | "TC" => Some("TV"),
                _ => None,
            };
            if let Some(vp) = target_valve_prefix {
                let candidate = format!("{vp}-{rest}");
                if valves.iter().any(|v| v.tag == candidate) {
                    inst.controls_valve = Some(candidate.clone());
                    model.control_signals.push(SignalEdge {
                        from_tag: inst.tag.clone(),
                        to_tag: candidate,
                        label: "4-20mA".to_string(),
                        is_psd: inst.is_psd,
                    });
                }
            }
        }
    }

    let primary_tag = detected_equip_tag.unwrap_or_else(|| "P-1001".to_string());
    model.metadata.primary_tag = primary_tag.clone();

    model.equipment.push(EquipmentNode {
        tag: primary_tag.clone(),
        label: model.metadata.title.clone(),
        subtitle: "PROCESS EQUIPMENT".to_string(),
        ref_doc: None,
        kind: EquipmentKind::CentrifugalPump,
        is_primary: true,
        motor_tag: Some(format!("M-{primary_tag}")),
        motor_power: None,
        nozzles: vec!["N1".to_string(), "N2".to_string()],
        zone_hint: ZoneHint::MainProcess,
    });

    if valves.is_empty() {
        valves.push(ValveNode {
            tag: "XV-IN".to_string(),
            kind: ValveKind::ShutdownActuated {
                fail_mode: "FC".to_string(),
                size: "12\"".to_string(),
                solenoid_tag: None,
            },
            line_ref: "MAIN PROCESS".to_string(),
            lane_hint: LaneHint::Main,
            order: 1,
            normal_state: None,
            spec_break: None,
        });
        valves.push(ValveNode {
            tag: "NRV-OUT".to_string(),
            kind: ValveKind::CheckNonReturn,
            line_ref: "MAIN PROCESS".to_string(),
            lane_hint: LaneHint::Main,
            order: 2,
            normal_state: None,
            spec_break: None,
        });
    }

    model.connectors = vec![
        OffPageConnector {
            direction: ConnectorDirection::Inbound,
            title: "PROCESS SUCTION HEADER".to_string(),
            line_number: "12-PO-A2-0001".to_string(),
            sheet_ref: "1201".to_string(),
            pipe_class: PipeClass::MainProcess,
            lane_hint: LaneHint::Main,
        },
        OffPageConnector {
            direction: ConnectorDirection::Outbound,
            title: "PROCESS DISCHARGE HEADER".to_string(),
            line_number: "10-PO-G2-0002".to_string(),
            sheet_ref: "1201".to_string(),
            pipe_class: PipeClass::MainProcess,
            lane_hint: LaneHint::Main,
        },
        OffPageConnector {
            direction: ConnectorDirection::Outbound,
            title: "TO CLOSED DRAIN HDR (2500#)".to_string(),
            line_number: "02-DC-G2N-0003".to_string(),
            sheet_ref: "3403".to_string(),
            pipe_class: PipeClass::Drain,
            lane_hint: LaneHint::Drain1,
        },
    ];

    model.pipes = vec![
        PipeEdge {
            id: "pipe-main-suction".to_string(),
            line_number: "12-PO-A2-0001".to_string(),
            service_code: "PO".to_string(),
            class: PipeClass::MainProcess,
            from: "IN-MAIN".to_string(),
            to: primary_tag.clone(),
            lane_hint: LaneHint::Main,
            spec_break: None,
        },
        PipeEdge {
            id: "pipe-main-discharge".to_string(),
            line_number: "10-PO-G2-0002".to_string(),
            service_code: "PO".to_string(),
            class: PipeClass::MainProcess,
            from: primary_tag,
            to: "OUT-MAIN".to_string(),
            lane_hint: LaneHint::Main,
            spec_break: None,
        },
        PipeEdge {
            id: "pipe-drain-1".to_string(),
            line_number: "02-DC-G2N-0003".to_string(),
            service_code: "DC".to_string(),
            class: PipeClass::Drain,
            from: "EQUIP-DRAIN".to_string(),
            to: "OUT-DRAIN1".to_string(),
            lane_hint: LaneHint::Drain1,
            spec_break: None,
        },
    ];

    model.valves = valves;
    model.instruments = insts;
    model.flow_elements = flow_elements;
    model.design_specs = vec![
        (
            "DISPLAY STANDARD".to_string(),
            "EXPERION PKS / ISA-101".to_string(),
        ),
        (
            "CANVAS".to_string(),
            "3840x2160 (4K) / 3072x1806 PI VISION".to_string(),
        ),
        (
            "INSTRUMENTS".to_string(),
            model.instruments.len().to_string(),
        ),
        ("VALVES".to_string(), model.valves.len().to_string()),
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
      "line_number": "03-DO-A2-121126",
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
