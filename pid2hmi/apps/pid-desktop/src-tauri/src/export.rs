//! Ponte de exportação do desktop `PID2HMI` dedicada exclusivamente a telas
//! **Honeywell Experion PKS / ISA-101** compatíveis como fundo estático no **AVEVA PI Vision**:
//! - Pacote completo `.zip` (SVG 4K + PNG 4K + PNG 3072×1806 + JPG 4K + JPG 3072×1806 + `*_overlay_map.json`)
//! - SVG vetorial 4K (`3840×2160`, 9 camadas ordenadas, validado `<= 2 MB` para AVEVA PI Vision)
//! - PNG Lossless RGB8 (`3072×1806` PI Vision & `3840×2160` 4K Experion PKS)
//! - JPG Alta Qualidade RGB8 (`3072×1806` PI Vision & `3840×2160` 4K Experion PKS, `Q = 96` sobre `#C0C0C0`)
//!
//! Toda geração, rasterização (`resvg`/`tiny-skia`) e escrita em disco ocorre fora da thread da UI
//! via `tokio::task::spawn_blocking`.

use crate::domain::{Instrument, Project};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum ExportTarget {
    #[default]
    #[serde(
        rename = "experion_4k_pivision_zip",
        alias = "experion4k_pi_vision_zip"
    )]
    Experion4kPiVisionZip,
    #[serde(rename = "experion_4k_svg", alias = "experion4k_svg")]
    Experion4kSvg,
    #[serde(rename = "pi_vision_3072_png", alias = "pi_vision3072_png")]
    PiVision3072Png,
    #[serde(rename = "experion_4k_png", alias = "experion4k_png")]
    Experion4kPng,
    #[serde(rename = "pi_vision_3072_jpg", alias = "pi_vision3072_jpg")]
    PiVision3072Jpg,
    #[serde(rename = "experion_4k_jpg", alias = "experion4k_jpg")]
    Experion4kJpg,
}

pub const ALL_TARGETS: &[ExportTarget] = &[
    ExportTarget::Experion4kPiVisionZip,
    ExportTarget::Experion4kSvg,
    ExportTarget::PiVision3072Png,
    ExportTarget::Experion4kPng,
    ExportTarget::PiVision3072Jpg,
    ExportTarget::Experion4kJpg,
];

impl ExportTarget {
    pub const fn label_en(self) -> &'static str {
        match self {
            Self::Experion4kPiVisionZip => {
                "AVEVA PI Vision Complete Bundle (.zip: SVG + PNG + JPG + Overlay JSON)"
            }
            Self::Experion4kSvg => {
                "Honeywell Experion PKS 4K Vector SVG (3840×2160 · <= 2 MB · PI Vision BG)"
            }
            Self::PiVision3072Png => {
                "AVEVA PI Vision Lossless PNG (3072×1806 · RGB8 · Exact 0.8 Scale)"
            }
            Self::Experion4kPng => "Honeywell Experion PKS 4K Lossless PNG (3840×2160 · RGB8)",
            Self::PiVision3072Jpg => {
                "AVEVA PI Vision High-Quality JPG (3072×1806 · RGB8 · Compact)"
            }
            Self::Experion4kJpg => "Honeywell Experion PKS 4K High-Quality JPG (3840×2160 · RGB8)",
        }
    }

    pub const fn label_pt(self) -> &'static str {
        match self {
            Self::Experion4kPiVisionZip => {
                "Pacote Completo AVEVA PI Vision (.zip: SVG + PNG + JPG + Overlay JSON)"
            }
            Self::Experion4kSvg => {
                "SVG Vetorial 4K Experion PKS (3840×2160 · <= 2 MB · Fundo PI Vision)"
            }
            Self::PiVision3072Png => "PNG Lossless AVEVA PI Vision (3072×1806 · RGB8 · Escala 0.8)",
            Self::Experion4kPng => "PNG Lossless 4K Experion PKS (3840×2160 · RGB8)",
            Self::PiVision3072Jpg => {
                "JPG Alta Qualidade AVEVA PI Vision (3072×1806 · RGB8 · Compacto)"
            }
            Self::Experion4kJpg => "JPG Alta Qualidade 4K Experion PKS (3840×2160 · RGB8)",
        }
    }

    pub fn technical_note(self, pt: bool) -> String {
        match self {
            Self::Experion4kPiVisionZip => {
                if pt {
                    "Pipeline em Rust (resvg/tiny-skia): empacota em um único .zip o SVG 4K Experion PKS (3840×2160, 9 camadas, com solver e auditoria de colisões), PNGs Lossless RGB8 (4K e 3072×1806), JPGs Alta Qualidade RGB8 (4K e 3072×1806) e *_overlay_map.json para posicionamento no AVEVA PI Vision."
                        .to_string()
                } else {
                    "Pure-Rust pipeline (resvg/tiny-skia): packages in one .zip the 4K Experion PKS SVG (3840×2160, 9 layers, with collision solver & audit), Lossless RGB8 PNGs (4K & 3072×1806), High-Quality RGB8 JPGs (4K & 3072×1806), and *_overlay_map.json for AVEVA PI Vision placement."
                        .to_string()
                }
            }
            Self::Experion4kSvg => {
                if pt {
                    "SVG vetorial 4K (3840×2160) no padrão Honeywell Experion PKS / ISA-101 com 9 camadas ordenadas, gradientes 2.5D metálicos, roteamento 90°, validado <= 2 MB e caixas de PV sempre vazias para sobreposição de valores vivos no AVEVA PI Vision."
                        .to_string()
                } else {
                    "4K vector SVG (3840×2160) in Honeywell Experion PKS / ISA-101 style with 9 ordered layers, 2.5D metallic gradients, 90° routing, validated <= 2 MB, and strictly empty PV boxes for live AVEVA PI Vision overlays."
                        .to_string()
                }
            }
            Self::PiVision3072Png => {
                if pt {
                    "PNG Lossless RGB8 em 3072×1806 (escala uniforme exata 0.8 → 3072×1728 ancorada em y=0 com margem inferior contínua #C0C0C0 de 78 px), pronto para importação direta como imagem de fundo no AVEVA PI Vision sem distorção."
                        .to_string()
                } else {
                    "Lossless RGB8 PNG at 3072×1806 (exact 0.8 uniform scale → 3072×1728 top-anchored at y=0 with continuous 78 px #C0C0C0 bottom margin), ready for direct AVEVA PI Vision background import without distortion."
                        .to_string()
                }
            }
            Self::Experion4kPng => {
                if pt {
                    "PNG Lossless RGB8 em resolução nativa 4K UHD (3840×2160) sobre fundo ASM Silver #C0C0C0 com fontes embutidas (DejaVu Sans / Segoe UI) para monitores de sala de controle e AVEVA PI Vision 4K."
                        .to_string()
                } else {
                    "Lossless RGB8 PNG at native 4K UHD (3840×2160) over ASM Silver #C0C0C0 canvas with embedded fonts (DejaVu Sans / Segoe UI) for control-room displays and 4K AVEVA PI Vision screens."
                        .to_string()
                }
            }
            Self::PiVision3072Jpg => {
                if pt {
                    "JPG RGB8 de alta qualidade (Q=96) em 3072×1806 sobre fundo #C0C0C0: arquivo leve e rápido para carregamento web no AVEVA PI Vision mantendo bordas e tipografia nítidas."
                        .to_string()
                } else {
                    "High-quality RGB8 JPG (Q=96) at 3072×1806 over #C0C0C0 matte: compact, fast-loading background image for AVEVA PI Vision web clients while keeping crisp lines and typography."
                        .to_string()
                }
            }
            Self::Experion4kJpg => {
                if pt {
                    "JPG RGB8 de alta qualidade (Q=96) em 4K UHD (3840×2160) sobre fundo #C0C0C0, ideal para telas widescreen 16:9 no AVEVA PI Vision com tamanho reduzido."
                        .to_string()
                } else {
                    "High-quality RGB8 JPG (Q=96) at 4K UHD (3840×2160) over #C0C0C0 matte, ideal for 16:9 widescreen AVEVA PI Vision displays with compact file size."
                        .to_string()
                }
            }
        }
    }

    pub fn filename_for_stem(self, stem: &str) -> String {
        let safe = pid_pipeline::sanitize_stem(stem);
        match self {
            Self::Experion4kPiVisionZip => format!("{safe}_Experion_PIVision_Bundle.zip"),
            Self::Experion4kSvg => format!("{safe}_Experion_4K.svg"),
            Self::PiVision3072Png => format!("{safe}_Experion_3072x1806.png"),
            Self::Experion4kPng => format!("{safe}_Experion_4K.png"),
            Self::PiVision3072Jpg => format!("{safe}_Experion_3072x1806.jpg"),
            Self::Experion4kJpg => format!("{safe}_Experion_4K.jpg"),
        }
    }

    pub const fn file_filter(self) -> (&'static str, &'static [&'static str]) {
        match self {
            Self::Experion4kPiVisionZip => ("AVEVA PI Vision ZIP Bundle", &["zip"]),
            Self::Experion4kSvg => ("SVG Vector Image", &["svg"]),
            Self::PiVision3072Png | Self::Experion4kPng => ("PNG Image", &["png"]),
            Self::PiVision3072Jpg | Self::Experion4kJpg => ("JPEG Image", &["jpg", "jpeg"]),
        }
    }
}

/// Arquivo gerado em memória pronto para gravação em disco (SVG UTF-8 ou binário PNG/JPG/ZIP).
#[derive(Debug, Clone)]
pub struct ExportArtifact {
    pub filename: String,
    pub contents: String,
    pub binary_bytes: Option<Vec<u8>>,
}

impl ExportArtifact {
    pub fn text(filename: impl Into<String>, contents: String) -> Self {
        Self {
            filename: filename.into(),
            contents,
            binary_bytes: None,
        }
    }

    pub fn binary(filename: impl Into<String>, bytes: Vec<u8>) -> Self {
        Self {
            filename: filename.into(),
            contents: String::new(),
            binary_bytes: Some(bytes),
        }
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.binary_bytes
            .unwrap_or_else(|| self.contents.into_bytes())
    }
}

fn instrument_alarm_codes(inst: &Instrument) -> Vec<String> {
    let mut out = Vec::new();
    let prefix_source = if !inst.function.trim().is_empty() {
        inst.function.as_str()
    } else {
        inst.tag.as_str()
    };
    let mut pfx = pid_pipeline::StructuredAlarmLimits::isa_alarm_prefix(prefix_source);
    if pfx.is_empty() {
        pfx = pid_pipeline::StructuredAlarmLimits::isa_alarm_prefix(&inst.tag);
    }
    if let Some(al) = &inst.alarms {
        if al.ll.is_some() {
            out.push(if pfx.is_empty() {
                "LL".to_string()
            } else {
                format!("{pfx}LL")
            });
        }
        if al.l.is_some() {
            out.push(if pfx.is_empty() {
                "L".to_string()
            } else {
                format!("{pfx}L")
            });
        }
        if al.h.is_some() {
            out.push(if pfx.is_empty() {
                "H".to_string()
            } else {
                format!("{pfx}H")
            });
        }
        if al.hh.is_some() {
            out.push(if pfx.is_empty() {
                "HH".to_string()
            } else {
                format!("{pfx}HH")
            });
        }
        if !out.is_empty() {
            return out;
        }
        // Se o engenheiro limpou manualmente os alarmes (`assignment_source` contém `manual`),
        // não re-injeta códigos de alarme por heurística do tag (`AUD-M04`).
        if inst.assignment_source.contains("manual") {
            return out;
        }
    } else if inst.assignment_source.contains("manual") {
        return out;
    }
    let (_, letters, _) = pid_pipeline::extract_isa_parts(&inst.tag);
    pid_pipeline::infer_tag_alarm_codes(&letters)
}

fn is_structural_process_tag(tag: &str) -> bool {
    let (_, prefix, _) = pid_pipeline::extract_isa_parts(tag);
    matches!(
        prefix.as_str(),
        "P" | "PMP"
            | "PU"
            | "K"
            | "C"
            | "CMP"
            | "COMP"
            | "KBA"
            | "KBB"
            | "KBC"
            | "KBE"
            | "CBA"
            | "CBB"
            | "CBC"
            | "CBD"
            | "CBE"
            | "PBA"
            | "PBB"
            | "PBC"
            | "PBD"
            | "PBG"
            | "PAT"
            | "E"
            | "HX"
            | "HE"
            | "EX"
            | "HBG"
            | "HPL"
            | "HBE"
            | "HBC"
            | "HBA"
            | "HCA"
            | "V"
            | "D"
            | "T"
            | "TK"
            | "VES"
            | "SEP"
            | "DRUM"
            | "ZZZ"
            | "MBD"
            | "MBK"
            | "MBS"
            | "MBA"
            | "MBV"
            | "MBF"
            | "MAJ"
            | "MPC"
            | "R"
            | "RX"
            | "FLT"
            | "STR"
            | "FIL"
            | "SPS"
            | "FE"
            | "FO"
            | "RO"
    )
}

fn is_included(decision: crate::domain::ReviewDecision, only_accepted: bool) -> bool {
    if only_accepted {
        decision == crate::domain::ReviewDecision::Accepted
    } else {
        decision != crate::domain::ReviewDecision::Rejected
    }
}

fn project_coord_bounds(project: &Project) -> Option<(f64, f64, f64, f64)> {
    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    let mut count = 0usize;
    for i in &project.instruments {
        if let (Some(x), Some(y)) = (i.x, i.y) {
            if x.is_finite() && y.is_finite() {
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
                count += 1;
            }
        }
    }
    (count >= 2 && ((max_x - min_x) > 1.0 || (max_y - min_y) > 1.0))
        .then_some((min_x, max_x, min_y, max_y))
}

/// Regra única de escopo de exportação: inclui tags aprovados (ou não rejeitados se
/// `only_accepted == false`) e equipamentos/elementos primários estruturais pendentes.
pub fn is_instrument_in_export_scope(inst: &Instrument, only_accepted: bool) -> bool {
    is_included(inst.decision, only_accepted)
        || (inst.decision != crate::domain::ReviewDecision::Rejected
            && is_structural_process_tag(&inst.tag))
}

/// Conta quantos tags estruturais (`P-*`, `V-*`, `FE-*`, etc.) com decisão `"pending"`
/// entram por exceção estrutural quando `only_accepted == true`.
pub fn count_structural_pending_inclusions(project: &Project) -> usize {
    project
        .instruments
        .iter()
        .filter(|i| {
            i.decision == crate::domain::ReviewDecision::Pending
                && is_structural_process_tag(&i.tag)
        })
        .count()
}

fn to_structured_alarms(inst: &Instrument) -> Option<pid_pipeline::StructuredAlarmLimits> {
    let al = inst.alarms.as_ref()?;
    if !al.has_any() {
        return None;
    }
    let map_lim = |l: &Option<pid_tags::AlarmLimit>| {
        l.as_ref().map(|v| match v {
            pid_tags::AlarmLimit::Value(n) => pid_pipeline::StructuredAlarmLimit::Value(*n),
            pid_tags::AlarmLimit::Configured => pid_pipeline::StructuredAlarmLimit::Configured,
        })
    };
    Some(pid_pipeline::StructuredAlarmLimits {
        ll: map_lim(&al.ll),
        l: map_lim(&al.l),
        h: map_lim(&al.h),
        hh: map_lim(&al.hh),
        unit: inst.unit.trim().to_string(),
        origin: inst.assignment_source.clone(),
    })
}

fn is_valve_tag_prefix(prefix: &str) -> bool {
    matches!(
        prefix,
        "XV" | "SDV"
            | "BDV"
            | "ESV"
            | "ESDV"
            | "SSV"
            | "MOV"
            | "AOV"
            | "PCV"
            | "FCV"
            | "LCV"
            | "TCV"
            | "PV"
            | "FV"
            | "LV"
            | "TV"
            | "CV"
            | "HV"
            | "BV"
            | "GV"
            | "MV"
            | "NRV"
            | "CHK"
            | "PSV"
            | "PRV"
            | "RV"
            | "SV"
            | "TSV"
            | "PSE"
            | "RD"
            | "SOV"
    )
}

fn classify_valve_kind_for_override(tag: &str, desc: &str, unit: &str) -> pid_pipeline::ValveKind {
    let (_, prefix, _) = pid_pipeline::extract_isa_parts(tag);
    let desc_up = desc.to_ascii_uppercase();
    match prefix.as_str() {
        "PSV" | "PRV" | "RV" | "SV" | "TSV" => {
            let setting = pid_pipeline::PressureSetting::parse_explicit(unit);
            pid_pipeline::ValveKind::PressureSafetyAngle {
                setpoint: setting
                    .as_ref()
                    .and_then(|s| s.formatted_value())
                    .unwrap_or_default(),
                setting,
                note: None,
            }
        }
        "PSE" | "RD" => {
            let burst_setting = pid_pipeline::PressureSetting::parse_explicit(unit);
            pid_pipeline::ValveKind::RuptureDisc {
                burst_pressure: burst_setting
                    .as_ref()
                    .and_then(|s| s.formatted_value())
                    .unwrap_or_default(),
                burst_setting,
            }
        }
        "SDV" | "BDV" | "ESV" | "ESDV" | "SSV" | "XV" => {
            pid_pipeline::ValveKind::ShutdownActuated {
                fail_mode: String::new(),
                size: String::new(),
                solenoid_tag: None,
            }
        }
        "MOV" => pid_pipeline::ValveKind::MotorOperated {
            fail_mode: String::new(),
            size: String::new(),
        },
        "SOV" => pid_pipeline::ValveKind::SolenoidTwoWay {
            fail_mode: String::new(),
            size: String::new(),
        },
        "NRV" | "CHK" => pid_pipeline::ValveKind::CheckNonReturn,
        "PCV" | "FCV" | "LCV" | "TCV" | "PDV" | "PDCV" | "PV" | "FV" | "LV" | "TV" | "AOV"
        | "CV" => pid_pipeline::ValveKind::ControlModulating {
            fail_mode: String::new(),
            size: String::new(),
        },
        _ if desc_up.contains("CHECK") => pid_pipeline::ValveKind::CheckNonReturn,
        _ => pid_pipeline::ValveKind::ManualIsolation,
    }
}

fn classify_equipment_kind_for_override(tag: &str, desc: &str) -> pid_pipeline::EquipmentKind {
    let (_, prefix, _) = pid_pipeline::extract_isa_parts(tag);
    let desc_up = desc.to_ascii_uppercase();
    match prefix.as_str() {
        "P" | "PMP" | "PU" | "PBA" | "PBB" | "PBC" | "PBD" | "PBG" | "PAT" => {
            pid_pipeline::EquipmentKind::CentrifugalPump
        }
        "K" | "C" | "CMP" | "COMP" | "KBA" | "KBB" | "KBC" | "KBE" | "CBA" | "CBB" | "CBC"
        | "CBD" | "CBE" => pid_pipeline::EquipmentKind::Compressor,
        "E" | "HX" | "HE" | "EX" | "HBG" | "HPL" | "HBE" | "HBC" | "HBA" | "HCA" => {
            pid_pipeline::EquipmentKind::HeatExchanger
        }
        "T" | "TK" => pid_pipeline::EquipmentKind::Tank,
        "FLT" | "STR" | "FIL" | "SPS" => pid_pipeline::EquipmentKind::DuplexFilter,
        _ if desc_up.contains("HORIZONTAL") => pid_pipeline::EquipmentKind::HorizontalVessel,
        _ => pid_pipeline::EquipmentKind::VerticalVessel,
    }
}

fn instrument_subtype_for_graph(tag: &str) -> pid_pipeline::NodeSubtype {
    let (_, letters, _) = pid_pipeline::extract_isa_parts(tag);
    match letters.chars().next() {
        Some('F') => pid_pipeline::NodeSubtype::FlowInstrument,
        Some('T') => pid_pipeline::NodeSubtype::TempInstrument,
        Some('P') => pid_pipeline::NodeSubtype::PressureInstrument,
        Some('L') => pid_pipeline::NodeSubtype::LevelInstrument,
        Some('A') => pid_pipeline::NodeSubtype::AnalyzerInstrument,
        _ => pid_pipeline::NodeSubtype::GenericInstrument,
    }
}

fn valve_subtype_for_graph(kind: &pid_pipeline::ValveKind) -> pid_pipeline::NodeSubtype {
    match kind {
        pid_pipeline::ValveKind::ShutdownActuated { .. } => {
            pid_pipeline::NodeSubtype::ShutdownValve
        }
        pid_pipeline::ValveKind::MotorOperated { .. } => pid_pipeline::NodeSubtype::Mov,
        pid_pipeline::ValveKind::ControlModulating { .. } => pid_pipeline::NodeSubtype::Aov,
        pid_pipeline::ValveKind::PressureSafetyAngle { .. } => pid_pipeline::NodeSubtype::Psv,
        pid_pipeline::ValveKind::RuptureDisc { .. } => pid_pipeline::NodeSubtype::RuptureDisc,
        pid_pipeline::ValveKind::SolenoidTwoWay { .. } => pid_pipeline::NodeSubtype::Solenoid2Way,
        pid_pipeline::ValveKind::SolenoidThreeWay { .. } => pid_pipeline::NodeSubtype::Solenoid3Way,
        pid_pipeline::ValveKind::CheckNonReturn => pid_pipeline::NodeSubtype::CheckValve,
        pid_pipeline::ValveKind::ManualIsolation => pid_pipeline::NodeSubtype::ManualValve,
    }
}

fn equipment_subtype_for_graph(kind: pid_pipeline::EquipmentKind) -> pid_pipeline::NodeSubtype {
    match kind {
        pid_pipeline::EquipmentKind::CentrifugalPump => pid_pipeline::NodeSubtype::CentrifugalPump,
        pid_pipeline::EquipmentKind::Compressor => pid_pipeline::NodeSubtype::Compressor,
        pid_pipeline::EquipmentKind::HeatExchanger => pid_pipeline::NodeSubtype::HeatExchanger,
        pid_pipeline::EquipmentKind::DuplexFilter => pid_pipeline::NodeSubtype::DuplexFilter,
        pid_pipeline::EquipmentKind::Tank => pid_pipeline::NodeSubtype::Tank,
        pid_pipeline::EquipmentKind::HorizontalVessel => {
            pid_pipeline::NodeSubtype::HorizontalVessel
        }
        pid_pipeline::EquipmentKind::VerticalVessel => pid_pipeline::NodeSubtype::VerticalVessel,
        pid_pipeline::EquipmentKind::GenericBox => pid_pipeline::NodeSubtype::GenericEquipment,
    }
}

#[allow(clippy::too_many_arguments)]
fn sync_process_graph_with_review(
    pg: &mut pid_pipeline::ProcessGraph,
    active_insts: &std::collections::HashSet<String>,
    active_valves: &std::collections::HashSet<String>,
    rejected_tags: &std::collections::HashSet<String>,
    by_tag: &HashMap<String, Vec<&Instrument>>,
    only_accepted: bool,
    model_instruments: &[pid_pipeline::InstrumentNode],
    model_valves: &[pid_pipeline::ValveNode],
    model_equipment: &[pid_pipeline::EquipmentNode],
    model_flow_elements: &[pid_pipeline::FlowElementNode],
) {
    let mut dropped_ids: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut dropped_valves: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut existing_keys: std::collections::HashSet<String> = std::collections::HashSet::new();

    for node in &mut pg.nodes {
        let key = pid_pipeline::normalize_tag_canonical(&node.tag);
        existing_keys.insert(key.clone());
        if node.subtype.is_instrument() {
            if !active_insts.contains(&key) {
                dropped_ids.insert(node.id.clone());
            } else if let Some(edited) = by_tag.get(&key).and_then(|v| {
                v.iter()
                    .copied()
                    .find(|e| is_instrument_in_export_scope(e, only_accepted))
            }) {
                node.unit = edited.unit.trim().to_string();
                let fn_clean = edited.function.trim().to_ascii_uppercase();
                node.transmitter_tag = (!fn_clean.is_empty()).then_some(fn_clean);
                let desc_clean = edited.description.trim().to_string();
                node.detail_note = (!desc_clean.is_empty()).then_some(desc_clean);
                node.alarms = instrument_alarm_codes(edited);
                node.alarm_limits = to_structured_alarms(edited);
                node.safety = Some(edited.safety.clone());
                node.is_psd = edited.safety.is_confirmed_shutdown();
            }
        } else if node.subtype.is_valve() {
            if !active_valves.contains(&key) {
                dropped_ids.insert(node.id.clone());
                dropped_valves.insert(node.id.clone());
            } else if let Some(edited) = by_tag.get(&key).and_then(|v| {
                v.iter()
                    .copied()
                    .find(|e| is_instrument_in_export_scope(e, only_accepted))
            }) {
                let desc_clean = edited.description.trim().to_string();
                if !desc_clean.is_empty() {
                    node.detail_note = Some(desc_clean);
                }
                node.safety = Some(edited.safety.clone());
                node.is_psd = edited.safety.is_confirmed_shutdown();
            }
        } else if node.subtype.is_equipment() && rejected_tags.contains(&key) {
            dropped_ids.insert(node.id.clone());
        }
    }

    // AUD-C06 / V157-H07: Insere equipamentos, válvulas, elementos primários e instrumentos
    // adicionados na Etapa 2 (ReviewStep) no grafo topológico, e remove arestas ControlSignal
    // antigas quando `attached_to` muda.
    let mut target_id_by_tag: HashMap<String, String> = pg
        .nodes
        .iter()
        .filter(|n| !dropped_ids.contains(&n.id))
        .map(|n| (pid_pipeline::normalize_tag_canonical(&n.tag), n.id.clone()))
        .collect();
    let default_train = pg
        .nodes
        .iter()
        .find(|n| n.subtype.is_equipment() && !dropped_ids.contains(&n.id))
        .and_then(|n| n.train_hint)
        .or(Some(0));

    let mut added_nodes: Vec<pid_pipeline::GraphNode> = Vec::new();
    let mut added_edges: Vec<pid_pipeline::GraphEdge> = Vec::new();

    for (idx, eq) in model_equipment.iter().enumerate() {
        let key = pid_pipeline::normalize_tag_canonical(&eq.tag);
        if existing_keys.contains(&key) {
            continue;
        }
        existing_keys.insert(key.clone());
        let node_id = format!("review-eq-{idx}-{key}");
        let mut gnode = pid_pipeline::GraphNode::new(
            node_id.clone(),
            eq.tag.clone(),
            equipment_subtype_for_graph(eq.kind),
        );
        gnode.label = eq.label.clone();
        gnode.train_hint = default_train;
        target_id_by_tag.insert(key, node_id);
        added_nodes.push(gnode);
    }

    for (idx, v) in model_valves.iter().enumerate() {
        let key = pid_pipeline::normalize_tag_canonical(&v.tag);
        if existing_keys.contains(&key) {
            continue;
        }
        existing_keys.insert(key.clone());
        let node_id = format!("review-valve-{idx}-{key}");
        let mut gnode = pid_pipeline::GraphNode::new(
            node_id.clone(),
            v.tag.clone(),
            valve_subtype_for_graph(&v.kind),
        );
        gnode.train_hint = default_train;
        gnode.safety = v.safety.clone();
        gnode.is_psd = v.effective_safety().is_confirmed_shutdown();
        if let pid_pipeline::ValveKind::PressureSafetyAngle { setting, .. } = &v.kind {
            gnode.pressure_setting = setting.clone();
        } else if let pid_pipeline::ValveKind::RuptureDisc { burst_setting, .. } = &v.kind {
            gnode.pressure_setting = burst_setting.clone();
        }
        target_id_by_tag.insert(key, node_id);
        added_nodes.push(gnode);
    }

    for (idx, fe) in model_flow_elements.iter().enumerate() {
        let key = pid_pipeline::normalize_tag_canonical(&fe.tag);
        if existing_keys.contains(&key) {
            continue;
        }
        existing_keys.insert(key.clone());
        let node_id = format!("review-fe-{idx}-{key}");
        let mut gnode = pid_pipeline::GraphNode::new(
            node_id.clone(),
            fe.tag.clone(),
            pid_pipeline::NodeSubtype::OrificePlate,
        );
        gnode.label = fe.line_ref.clone();
        gnode.train_hint = default_train;
        target_id_by_tag.insert(key, node_id);
        added_nodes.push(gnode);
    }

    for (idx, inst_node) in model_instruments.iter().enumerate() {
        let key = pid_pipeline::normalize_tag_canonical(&inst_node.tag);
        if existing_keys.contains(&key) {
            // Se o usuário alterou `attached_to` para um equipamento/válvula existente,
            // remove arestas ControlSignal antigas apontando para este instrumento e cria a nova.
            let target_tag = match &inst_node.attached_to {
                pid_pipeline::AttachmentRef::Equipment { tag }
                | pid_pipeline::AttachmentRef::Valve { tag } => {
                    Some(pid_pipeline::normalize_tag_canonical(tag))
                }
                _ => None,
            };
            if let (Some(tt), Some(node_id)) = (target_tag, target_id_by_tag.get(&key)) {
                if let Some(src_id) = target_id_by_tag.get(&tt) {
                    pg.edges.retain(|e| {
                        !(e.domain == pid_pipeline::EdgeDomain::ControlSignal
                            && e.to_node == *node_id
                            && e.from_node != *src_id)
                    });
                    let already_linked = pg.edges.iter().any(|e| {
                        e.domain == pid_pipeline::EdgeDomain::ControlSignal
                            && e.from_node == *src_id
                            && e.to_node == *node_id
                    });
                    if !already_linked {
                        added_edges.push(pid_pipeline::GraphEdge {
                            id: format!("review-sig-{idx}-{src_id}-{node_id}"),
                            domain: pid_pipeline::EdgeDomain::ControlSignal,
                            line_number: String::new(),
                            from_node: src_id.clone(),
                            from_port: "signal_out".to_string(),
                            to_node: node_id.clone(),
                            to_port: "signal_in".to_string(),
                            label: None,
                            is_psd: inst_node.is_psd,
                            is_crossover: false,
                            is_bypass: false,
                            is_return_path: false,
                            anchor_edge: None,
                        });
                    }
                }
            }
            continue;
        }
        existing_keys.insert(key.clone());
        let node_id = format!("review-inst-{idx}-{key}");
        let mut gnode = pid_pipeline::GraphNode::new(
            node_id.clone(),
            inst_node.tag.clone(),
            instrument_subtype_for_graph(&inst_node.tag),
        );
        gnode.train_hint = default_train;
        gnode.unit = inst_node.unit.clone();
        gnode.transmitter_tag = inst_node.transmitter_tag.clone();
        gnode.detail_note = inst_node.detail_note.clone();
        gnode.alarms = inst_node.alarms.clone();
        gnode.alarm_limits = inst_node.alarm_limits.clone();
        gnode.safety = inst_node.safety.clone();
        gnode.is_psd = inst_node.is_psd;
        gnode.is_local_gauge = inst_node.is_local_gauge;

        let target_tag = match &inst_node.attached_to {
            pid_pipeline::AttachmentRef::Equipment { tag }
            | pid_pipeline::AttachmentRef::Valve { tag } => {
                Some(pid_pipeline::normalize_tag_canonical(tag))
            }
            _ => None,
        };
        if let Some(tt) = target_tag {
            if let Some(src_id) = target_id_by_tag.get(&tt) {
                added_edges.push(pid_pipeline::GraphEdge {
                    id: format!("review-add-sig-{idx}-{src_id}-{node_id}"),
                    domain: pid_pipeline::EdgeDomain::ControlSignal,
                    line_number: String::new(),
                    from_node: src_id.clone(),
                    from_port: "signal_out".to_string(),
                    to_node: node_id.clone(),
                    to_port: "signal_in".to_string(),
                    label: None,
                    is_psd: inst_node.is_psd,
                    is_crossover: false,
                    is_bypass: false,
                    is_return_path: false,
                    anchor_edge: None,
                });
            }
        }
        added_nodes.push(gnode);
    }

    if !dropped_ids.is_empty() {
        // Stitch linear process pipes around removed valves so remaining equipment does not turn orphan.
        let mut stitched: Vec<pid_pipeline::GraphEdge> = Vec::new();
        let mut stitch_seq = 0usize;
        for vid in &dropped_valves {
            let incoming: Vec<&pid_pipeline::GraphEdge> = pg
                .edges
                .iter()
                .filter(|e| {
                    e.domain == pid_pipeline::EdgeDomain::ProcessPipe
                        && e.to_node == *vid
                        && !dropped_ids.contains(&e.from_node)
                })
                .collect();
            let outgoing: Vec<&pid_pipeline::GraphEdge> = pg
                .edges
                .iter()
                .filter(|e| {
                    e.domain == pid_pipeline::EdgeDomain::ProcessPipe
                        && e.from_node == *vid
                        && !dropped_ids.contains(&e.to_node)
                })
                .collect();
            if incoming.len() == 1 && outgoing.len() == 1 {
                stitch_seq += 1;
                let inc = incoming[0];
                let out = outgoing[0];
                stitched.push(pid_pipeline::GraphEdge {
                    id: format!("stitch-{stitch_seq}-{}-{}", inc.from_node, out.to_node),
                    domain: pid_pipeline::EdgeDomain::ProcessPipe,
                    line_number: if !inc.line_number.is_empty() {
                        inc.line_number.clone()
                    } else {
                        out.line_number.clone()
                    },
                    from_node: inc.from_node.clone(),
                    from_port: inc.from_port.clone(),
                    to_node: out.to_node.clone(),
                    to_port: out.to_port.clone(),
                    label: inc.label.clone().or_else(|| out.label.clone()),
                    is_psd: inc.is_psd || out.is_psd,
                    is_crossover: inc.is_crossover || out.is_crossover,
                    is_bypass: inc.is_bypass || out.is_bypass,
                    is_return_path: inc.is_return_path || out.is_return_path,
                    anchor_edge: inc.anchor_edge.clone().or_else(|| out.anchor_edge.clone()),
                });
            }
        }

        pg.nodes.retain(|n| !dropped_ids.contains(&n.id));
        pg.edges
            .retain(|e| !dropped_ids.contains(&e.from_node) && !dropped_ids.contains(&e.to_node));
        pg.edges.extend(stitched);
    }

    pg.nodes.extend(added_nodes);
    pg.edges.extend(added_edges);
}

/// Converte o `Project` desktop (ou sincroniza edições do usuário sobre um `HmiModel` semântico
/// carregado/demo) para `pid_pipeline::HmiModel`.
pub fn project_to_hmi_model(
    project: &Project,
    only_accepted: bool,
    override_model: Option<&pid_pipeline::HmiModel>,
) -> pid_pipeline::HmiModel {
    if let Some(base) = override_model {
        let mut model = base.clone();

        // Sincroniza renomeação manual do projeto sem sobrescrever o título padrão "<title> (<tag>)"
        let default_demo_name = format!("{} ({})", base.metadata.title, base.metadata.primary_tag);
        let trimmed_name = project.name.trim();
        if !trimmed_name.is_empty() && trimmed_name != default_demo_name {
            let cleaned = pid_pipeline::clean_pid_display_title(trimmed_name);
            let effective = if cleaned.is_empty() {
                trimmed_name
            } else {
                cleaned.as_str()
            };
            model.metadata.title = effective.to_ascii_uppercase();
        } else {
            let cleaned_base = pid_pipeline::clean_pid_display_title(&model.metadata.title);
            if !cleaned_base.is_empty() {
                model.metadata.title = cleaned_base;
            }
        }

        // TOP-P03: distingue contexto de revisão não iniciado (`!review_initialized && empty`)
        // de lista revisada intencionalmente vazia / todos rejeitados / todos removidos.
        let review_active = project.review_initialized || !project.instruments.is_empty();
        if review_active {
            // Agrupa por tag canônica preservando expansões multi-função (`expand_registry_multiple = true`, AUD-C07).
            let mut by_tag: HashMap<String, Vec<&Instrument>> = HashMap::new();
            for i in &project.instruments {
                by_tag
                    .entry(pid_pipeline::normalize_tag_canonical(&i.tag))
                    .or_default()
                    .push(i);
            }
            let rejected_tags: std::collections::HashSet<String> = project
                .instruments
                .iter()
                .filter(|i| i.decision == crate::domain::ReviewDecision::Rejected)
                .map(|i| pid_pipeline::normalize_tag_canonical(&i.tag))
                .collect();

            // 1. Filtra e aplica TODAS as edições da Revisão (unidade, função, descrição, alarmes
            //    estruturados, segurança tipada SEG-P02 e vínculo hidráulico TOP-P02).
            let mut matched_keys: std::collections::HashSet<String> =
                std::collections::HashSet::new();
            let mut extra_expanded_insts: Vec<pid_pipeline::InstrumentNode> = Vec::new();
            model.instruments.retain_mut(|node| {
                let key = pid_pipeline::normalize_tag_canonical(&node.tag);
                if let Some(entries) = by_tag.get(&key) {
                    matched_keys.insert(key.clone());
                    let eligible: Vec<&Instrument> = entries
                        .iter()
                        .copied()
                        .filter(|e| is_instrument_in_export_scope(e, only_accepted))
                        .collect();
                    let Some(first) = eligible.first().copied() else {
                        return false;
                    };
                    let apply_inst = |dst: &mut pid_pipeline::InstrumentNode,
                                      edited: &Instrument| {
                        dst.unit = edited.unit.trim().to_string();
                        let fn_clean = edited.function.trim().to_ascii_uppercase();
                        dst.transmitter_tag = (!fn_clean.is_empty()).then_some(fn_clean);
                        let desc_clean = edited.description.trim().to_string();
                        dst.detail_note = (!desc_clean.is_empty()).then_some(desc_clean);
                        dst.alarms = instrument_alarm_codes(edited);
                        dst.alarm_limits = to_structured_alarms(edited);
                        dst.safety = Some(edited.safety.clone());
                        dst.is_psd = edited.safety.is_confirmed_shutdown();
                        dst.attached_to = edited.attached_to.clone();
                    };
                    apply_inst(node, first);
                    for extra in eligible.iter().skip(1) {
                        let fn_tag = extra.function.trim().to_ascii_uppercase();
                        if fn_tag.is_empty() || fn_tag == node.tag {
                            continue;
                        }
                        let mut clone_node = node.clone();
                        clone_node.tag = fn_tag;
                        apply_inst(&mut clone_node, extra);
                        extra_expanded_insts.push(clone_node);
                    }
                    true
                } else {
                    false
                }
            });
            model.instruments.extend(extra_expanded_insts);

            model.valves.retain_mut(|v| {
                let key = pid_pipeline::normalize_tag_canonical(&v.tag);
                if let Some(entries) = by_tag.get(&key) {
                    matched_keys.insert(key);
                    let Some(edited) = entries
                        .iter()
                        .copied()
                        .find(|e| is_instrument_in_export_scope(e, only_accepted))
                    else {
                        return false;
                    };
                    v.safety = Some(edited.safety.clone());
                    true
                } else {
                    false
                }
            });

            // Equipamentos: remove explicitamente rejeitados e respeita escopo quando o equipamento
            // existe na lista revisada, preservando equipamentos base quando o revisor editou só instrumentos (TOP-P03).
            model.equipment.retain(|eq| {
                let key = pid_pipeline::normalize_tag_canonical(&eq.tag);
                if rejected_tags.contains(&key) {
                    return false;
                }
                if let Some(entries) = by_tag.get(&key) {
                    matched_keys.insert(key);
                    entries
                        .iter()
                        .any(|e| is_instrument_in_export_scope(e, only_accepted))
                } else {
                    true
                }
            });

            // 2. Inclui tags adicionados manualmente pelo revisor que não existiam no modelo base,
            //    classificando corretamente válvulas e equipamentos em vez de forçar `InstrumentNode` (`AUD-C07`).
            for inst in &project.instruments {
                let key = pid_pipeline::normalize_tag_canonical(&inst.tag);
                if matched_keys.contains(&key)
                    || !is_instrument_in_export_scope(inst, only_accepted)
                {
                    continue;
                }
                matched_keys.insert(key.clone());
                let (_, prefix, _) = pid_pipeline::extract_isa_parts(&key);
                if is_valve_tag_prefix(&prefix) {
                    let kind =
                        classify_valve_kind_for_override(&key, &inst.description, &inst.unit);
                    let lane_hint = match &kind {
                        pid_pipeline::ValveKind::PressureSafetyAngle { .. }
                        | pid_pipeline::ValveKind::RuptureDisc { .. } => {
                            pid_pipeline::LaneHint::Flare
                        }
                        _ => pid_pipeline::LaneHint::Main,
                    };
                    model.valves.push(pid_pipeline::ValveNode {
                        tag: key,
                        kind,
                        line_ref: String::new(),
                        lane_hint,
                        order: (model.valves.len() as u32) + 1,
                        normal_state: None,
                        spec_break: None,
                        safety: Some(inst.safety.clone()),
                    });
                } else if matches!(prefix.as_str(), "FE" | "FO" | "RO") {
                    model.flow_elements.push(pid_pipeline::FlowElementNode {
                        tag: key,
                        element_type: prefix,
                        line_ref: inst.description.trim().to_string(),
                        lane_hint: pid_pipeline::LaneHint::Main,
                        order: (model.flow_elements.len() as u32) + 1,
                    });
                } else if is_structural_process_tag(&key) {
                    let label = if !inst.description.trim().is_empty() {
                        inst.description.trim().to_string()
                    } else {
                        key.clone()
                    };
                    model.equipment.push(pid_pipeline::EquipmentNode {
                        tag: key,
                        label,
                        subtitle: String::new(),
                        ref_doc: None,
                        kind: classify_equipment_kind_for_override(&inst.tag, &inst.description),
                        is_primary: model.equipment.is_empty(),
                        motor_tag: None,
                        motor_power: None,
                        nozzles: Vec::new(),
                        zone_hint: pid_pipeline::ZoneHint::MainProcess,
                    });
                } else {
                    let fn_clean = inst.function.trim().to_ascii_uppercase();
                    let desc_clean = inst.description.trim().to_string();
                    let alarms = instrument_alarm_codes(inst);
                    let alarm_limits = to_structured_alarms(inst);
                    let is_psd = inst.safety.is_confirmed_shutdown();
                    let is_local_gauge = matches!(prefix.as_str(), "PG" | "TG" | "LG" | "FG");
                    model.instruments.push(pid_pipeline::InstrumentNode {
                        tag: key,
                        transmitter_tag: (!fn_clean.is_empty()).then_some(fn_clean),
                        unit: inst.unit.trim().to_string(),
                        alarms,
                        alarm_limits,
                        is_psd,
                        safety: Some(inst.safety.clone()),
                        is_local_gauge,
                        detail_note: (!desc_clean.is_empty()).then_some(desc_clean),
                        linked_to: None,
                        attached_to: inst.attached_to.clone(),
                        controls_valve: None,
                    });
                }
            }

            // 3. Remove sinais de controle órfãos cujas extremidades foram removidas na revisão
            let active_insts: std::collections::HashSet<String> = model
                .instruments
                .iter()
                .map(|i| pid_pipeline::normalize_tag_canonical(&i.tag))
                .collect();
            let active_valves: std::collections::HashSet<String> = model
                .valves
                .iter()
                .map(|v| pid_pipeline::normalize_tag_canonical(&v.tag))
                .collect();
            model.control_signals.retain(|sig| {
                let f = pid_pipeline::normalize_tag_canonical(&sig.from_tag);
                let t = pid_pipeline::normalize_tag_canonical(&sig.to_tag);
                (active_insts.contains(&f) || active_valves.contains(&f))
                    && (active_insts.contains(&t) || active_valves.contains(&t))
            });

            // 4. Sincroniza `process_graph` para evitar modelo híbrido (TOP-P03 / AUD-C06 / V157-H07)
            if let Some(ref mut pg) = model.process_graph {
                sync_process_graph_with_review(
                    pg,
                    &active_insts,
                    &active_valves,
                    &rejected_tags,
                    &by_tag,
                    only_accepted,
                    &model.instruments,
                    &model.valves,
                    &model.equipment,
                    &model.flow_elements,
                );
            }
        }
        return model;
    }

    let bounds = project_coord_bounds(project);
    let inputs: Vec<pid_pipeline::SimpleInstrumentInput> = project
        .instruments
        .iter()
        .filter(|i| is_instrument_in_export_scope(i, only_accepted))
        .map(|i| {
            let (x_norm, y_norm) = match (bounds, i.x, i.y) {
                (Some((min_x, max_x, min_y, max_y)), Some(x), Some(y))
                    if x.is_finite() && y.is_finite() =>
                {
                    (
                        Some(if (max_x - min_x) > 1.0 {
                            ((x - min_x) / (max_x - min_x)).clamp(0.0, 1.0)
                        } else {
                            0.5
                        }),
                        Some(if (max_y - min_y) > 1.0 {
                            ((y - min_y) / (max_y - min_y)).clamp(0.0, 1.0)
                        } else {
                            0.5
                        }),
                    )
                }
                _ => (None, None),
            };
            let explicit_safety = if i.safety.confirmation
                == pid_pipeline::SafetyConfirmation::Unverified
                && i.safety.functions.is_empty()
                && i.safety.suggested_function.is_none()
            {
                None
            } else {
                Some(i.safety.clone())
            };
            pid_pipeline::SimpleInstrumentInput {
                tag: i.tag.clone(),
                function: i.function.clone(),
                unit: i.unit.clone(),
                description: i.description.clone(),
                alarms: instrument_alarm_codes(i),
                alarm_limits: to_structured_alarms(i),
                safety: explicit_safety,
                attached_to: Some(i.attached_to.clone()),
                layer: i.layer.clone(),
                x_norm,
                y_norm,
                ..Default::default()
            }
        })
        .collect();
    let raw_title = strip_known_file_extension(&project.name);
    let cleaned_title = pid_pipeline::clean_pid_display_title(raw_title);
    let display_title = if cleaned_title.is_empty() {
        raw_title
    } else {
        cleaned_title.as_str()
    };
    pid_pipeline::model_from_simple_instruments(display_title, None, &inputs)
}

fn strip_known_file_extension(name: &str) -> &str {
    let t = name.trim();
    let low = t.to_ascii_lowercase();
    for ext in [
        ".pdf", ".dxf", ".dwg", ".png", ".jpg", ".jpeg", ".tif", ".tiff", ".bmp", ".webp",
    ] {
        if low.ends_with(ext) && t.len() > ext.len() {
            return &t[..t.len() - ext.len()];
        }
    }
    t
}

pub fn resolve_export_stem(project: &Project, model: &pid_pipeline::HmiModel) -> String {
    let ptag = model.metadata.primary_tag.trim();
    if !ptag.is_empty() && !ptag.eq_ignore_ascii_case("PROCESS") {
        pid_pipeline::sanitize_stem(ptag)
    } else if !project.name.trim().is_empty() {
        pid_pipeline::sanitize_stem(&project.name)
    } else {
        "PID2HMI".to_string()
    }
}

/// Regra única e determinística de stem usada simultaneamente por frontend (`AppSnapshot`),
/// diálogos de salvamento, exportações avulsas e pacote ZIP (C1 / COD-02).
/// Calcula diretamente a partir dos instrumentos sem reconstruir um `HmiModel` completo (`AUD-H03`).
pub fn resolve_project_export_stem(
    project: &Project,
    override_model: Option<&pid_pipeline::HmiModel>,
) -> String {
    if let Some(m) = override_model {
        return resolve_export_stem(project, m);
    }
    if let Some(primary_eq) = project.instruments.iter().find(|i| {
        if i.decision == crate::domain::ReviewDecision::Rejected {
            return false;
        }
        let (_, pfx, _) = pid_pipeline::extract_isa_parts(&i.tag);
        is_structural_process_tag(&i.tag) && !matches!(pfx.as_str(), "FE" | "FO" | "RO")
    }) {
        let stem = pid_pipeline::sanitize_stem(&primary_eq.tag);
        if !stem.is_empty() && !stem.eq_ignore_ascii_case("PROCESS") {
            return stem;
        }
    }
    let raw_title = strip_known_file_extension(&project.name);
    if !raw_title.trim().is_empty() {
        pid_pipeline::sanitize_stem(raw_title)
    } else {
        "PID2HMI".to_string()
    }
}

/// Gera os artefatos de exportação AVEVA PI Vision (SVG / PNG / JPG / ZIP) aplicando o
/// QA Gate bloqueante (`validate_export_pre_write`) ANTES de produzir/gravar qualquer arquivo (EXP-P01).
pub fn build_artifacts_with_audit(
    project: &Project,
    target: ExportTarget,
    only_accepted: bool,
    override_model: Option<&pid_pipeline::HmiModel>,
) -> Result<
    (
        Vec<ExportArtifact>,
        pid_pipeline::LayoutAudit,
        usize,
        pid_pipeline::ExportValidationReport,
    ),
    String,
> {
    let hmi_model = project_to_hmi_model(project, only_accepted, override_model);
    let stem = resolve_export_stem(project, &hmi_model);
    let (plan, audit, rendered) =
        pid_pipeline::render_model_preview_sync(&hmi_model).map_err(|e| e.to_string())?;

    // EXP-P01: QA Gate bloqueante antes de rasterizar/empacotar/gravar.
    let qa_report = pid_pipeline::validate_export_pre_write(&hmi_model, &plan, &audit, &rendered);
    if !qa_report.passed {
        return Err(format!(
            "Exportação bloqueada pelo QA Gate ({} violação(ões) bloqueante(s)): {}",
            qa_report.blocking_violations.len(),
            qa_report.blocking_summary()
        ));
    }

    let overlay_count = rendered.overlay_manifest.overlays.len();

    let artifacts = match target {
        ExportTarget::Experion4kPiVisionZip => {
            let bundle = pid_pipeline::export_all_artifacts(
                &stem,
                &rendered.svg,
                &rendered.overlay_manifest,
            )
            .map_err(|e| e.to_string())?;
            vec![ExportArtifact::binary(
                bundle.zip_filename,
                bundle.zip_bytes,
            )]
        }
        ExportTarget::Experion4kSvg => vec![ExportArtifact::text(
            target.filename_for_stem(&stem),
            rendered.svg,
        )],
        ExportTarget::PiVision3072Png => {
            let tree = pid_pipeline::parse_svg_tree(&rendered.svg).map_err(|e| e.to_string())?;
            let png =
                pid_pipeline::rasterize_pivision_3072_png(&tree).map_err(|e| e.to_string())?;
            vec![ExportArtifact::binary(target.filename_for_stem(&stem), png)]
        }
        ExportTarget::Experion4kPng => {
            let tree = pid_pipeline::parse_svg_tree(&rendered.svg).map_err(|e| e.to_string())?;
            let png = pid_pipeline::rasterize_4k_png(&tree).map_err(|e| e.to_string())?;
            vec![ExportArtifact::binary(target.filename_for_stem(&stem), png)]
        }
        ExportTarget::PiVision3072Jpg => {
            let tree = pid_pipeline::parse_svg_tree(&rendered.svg).map_err(|e| e.to_string())?;
            let jpg =
                pid_pipeline::rasterize_pivision_3072_jpg(&tree).map_err(|e| e.to_string())?;
            vec![ExportArtifact::binary(target.filename_for_stem(&stem), jpg)]
        }
        ExportTarget::Experion4kJpg => {
            let tree = pid_pipeline::parse_svg_tree(&rendered.svg).map_err(|e| e.to_string())?;
            let jpg = pid_pipeline::rasterize_4k_jpg(&tree).map_err(|e| e.to_string())?;
            vec![ExportArtifact::binary(target.filename_for_stem(&stem), jpg)]
        }
    };
    Ok((artifacts, audit, overlay_count, qa_report))
}

/// Restrito a testes: sempre passa pelo QA Gate bloqueante via `build_artifacts_with_audit`.
#[cfg(test)]
pub fn build_artifacts_with_model(
    project: &Project,
    target: ExportTarget,
    only_accepted: bool,
    override_model: Option<&pid_pipeline::HmiModel>,
) -> Result<Vec<ExportArtifact>, String> {
    let (artifacts, _audit, _overlays, _qa) =
        build_artifacts_with_audit(project, target, only_accepted, override_model)?;
    Ok(artifacts)
}

/// Executa validação bloqueante (QA Gate) + geração dos artefatos ANTES de abrir o diálogo nativo
/// de salvamento, evitando solicitar destino quando a exportação está bloqueada (`AUD-H20` / `EXP-P01`).
pub async fn export_via_dialog(
    project: Project,
    target: ExportTarget,
    only_accepted: bool,
    override_model: Option<pid_pipeline::HmiModel>,
) -> Result<Option<String>, String> {
    let has_scoped_insts = project
        .instruments
        .iter()
        .any(|i| is_instrument_in_export_scope(i, only_accepted));
    if !has_scoped_insts {
        let empty_override = override_model.as_ref().is_none_or(|m| {
            let synced = project_to_hmi_model(&project, only_accepted, Some(m));
            synced.instruments.is_empty() && synced.valves.is_empty() && synced.equipment.is_empty()
        });
        if empty_override {
            return Err(
                "Nenhum instrumento elegível para exportar. Carregue um P&ID (ou o modelo demo P-101A) e aprove os tags desejados."
                    .to_string(),
            );
        }
    }

    // Pré-gera e valida no QA Gate ANTES de abrir o diálogo de salvamento do SO.
    let (mut artifacts, audit, overlay_count, qa_report) = tokio::task::spawn_blocking(move || {
        build_artifacts_with_audit(&project, target, only_accepted, override_model.as_ref())
    })
    .await
    .map_err(|e| format!("Export worker failed: {e}"))??;

    let art = artifacts
        .pop()
        .ok_or_else(|| "Nenhum artefato de exportação gerado.".to_string())?;
    let default_name = art.filename.clone();
    let bytes = art.into_bytes();

    let (filter_name, exts) = target.file_filter();
    let Some(file) = rfd::AsyncFileDialog::new()
        .set_file_name(&default_name)
        .add_filter(filter_name, exts)
        .save_file()
        .await
    else {
        return Ok(None);
    };
    let dest_path = file.path().to_path_buf();
    let file_name = file.file_name();

    tokio::task::spawn_blocking(move || {
        // EXP-P01: gravação atômica somente após aprovação do QA Gate.
        pid_pipeline::write_file_atomic(&dest_path, &bytes)
            .map_err(|e| format!("Falha ao gravar arquivo de exportação: {e}"))
    })
    .await
    .map_err(|e| format!("Export write worker failed: {e}"))??;

    let mut notes = vec![format!(
        "{} colisões residuais",
        audit.residual_overlaps.len()
    )];
    if !qa_report.warnings.is_empty() {
        notes.push(format!(
            "ATENÇÃO: {} aviso(s) não bloqueante(s) ({})",
            qa_report.warnings.len(),
            qa_report.warnings.join(" | ")
        ));
    }
    Ok(Some(format!(
        "{} -> {} ({overlay_count} boxes PI Vision · {})",
        target.label_pt(),
        file_name,
        notes.join(" · ")
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn sample_project() -> Project {
        Project {
            name: "UNIT 10 COMPRESSOR".into(),
            review_initialized: true,
            instruments: vec![
                Instrument {
                    tag: "10-K-101".into(),
                    function: "K".into(),
                    unit: String::new(),
                    description: "EXPORT COMPRESSOR".into(),
                    alarms: None,
                    assignment_source: String::new(),
                    decision: "accepted".into(),
                    layer: "MAIN".into(),
                    handle: "1".into(),
                    x: Some(100.0),
                    y: Some(100.0),
                    pdf_sources: Vec::new(),
                    ..Default::default()
                },
                Instrument {
                    tag: "10-FT-101".into(),
                    function: "FIT".into(),
                    unit: "m3/h".into(),
                    description: "Vazão de entrada".into(),
                    alarms: Some(pid_tags::AlarmLimits {
                        ll: Some(pid_tags::AlarmLimit::Value(5.0)),
                        l: Some(pid_tags::AlarmLimit::Value(10.0)),
                        h: Some(pid_tags::AlarmLimit::Value(90.0)),
                        hh: Some(pid_tags::AlarmLimit::Value(100.0)),
                    }),
                    assignment_source: String::new(),
                    decision: "accepted".into(),
                    layer: "INSTRUMENTS".into(),
                    handle: "10".into(),
                    x: Some(150.0),
                    y: Some(200.0),
                    pdf_sources: Vec::new(),
                    ..Default::default()
                },
                Instrument {
                    tag: "10-PT-202".into(),
                    function: "PIT".into(),
                    unit: "barg".into(),
                    description: String::new(),
                    alarms: None,
                    assignment_source: String::new(),
                    decision: "pending".into(),
                    layer: "PROCESS".into(),
                    handle: "11".into(),
                    x: Some(320.0),
                    y: Some(260.0),
                    pdf_sources: Vec::new(),
                    ..Default::default()
                },
            ],
        }
    }

    #[test]
    fn builds_valid_pivision_svg_png_jpg_and_zip_artifacts() {
        let project = sample_project();

        // 1. 4K Experion SVG (<= 2 MB, respects accepted_only)
        let svg_arts =
            build_artifacts_with_model(&project, ExportTarget::Experion4kSvg, true, None)
                .expect("svg");
        assert_eq!(svg_arts.len(), 1);
        assert!(svg_arts[0].contents.len() <= pid_pipeline::MAX_PI_VISION_SVG_BYTES);
        assert!(svg_arts[0].contents.contains("10-FT-101"));
        assert!(!svg_arts[0].contents.contains("10-PT-202"));

        // 2. 3072x1806 PI Vision Lossless PNG
        let png_pv =
            build_artifacts_with_model(&project, ExportTarget::PiVision3072Png, true, None)
                .expect("3072 png");
        let png_bytes = png_pv[0].binary_bytes.as_ref().expect("png bytes");
        assert_eq!(&png_bytes[..8], b"\x89PNG\r\n\x1a\n");
        let img = image::load_from_memory_with_format(png_bytes, image::ImageFormat::Png)
            .expect("decode png");
        assert_eq!((img.width(), img.height()), (3072, 1806));

        // 3. 4K Experion Lossless PNG
        let png_4k = build_artifacts_with_model(&project, ExportTarget::Experion4kPng, true, None)
            .expect("4k png");
        let img4 = image::load_from_memory_with_format(
            png_4k[0].binary_bytes.as_ref().expect("4k png bytes"),
            image::ImageFormat::Png,
        )
        .expect("decode 4k png");
        assert_eq!((img4.width(), img4.height()), (3840, 2160));

        // 4. 3072x1806 PI Vision High-Quality JPG
        let jpg_pv =
            build_artifacts_with_model(&project, ExportTarget::PiVision3072Jpg, true, None)
                .expect("3072 jpg");
        let jpg_bytes = jpg_pv[0].binary_bytes.as_ref().expect("jpg bytes");
        assert_eq!(&jpg_bytes[..2], &[0xFF, 0xD8]);
        assert_eq!(&jpg_bytes[jpg_bytes.len() - 2..], &[0xFF, 0xD9]);
        let jimg = image::load_from_memory_with_format(jpg_bytes, image::ImageFormat::Jpeg)
            .expect("decode 3072 jpg");
        assert_eq!((jimg.width(), jimg.height()), (3072, 1806));

        // 5. 4K Experion High-Quality JPG
        let jpg_4k = build_artifacts_with_model(&project, ExportTarget::Experion4kJpg, true, None)
            .expect("4k jpg");
        let jimg4 = image::load_from_memory_with_format(
            jpg_4k[0].binary_bytes.as_ref().expect("4k jpg bytes"),
            image::ImageFormat::Jpeg,
        )
        .expect("decode 4k jpg");
        assert_eq!((jimg4.width(), jimg4.height()), (3840, 2160));

        // 6. Complete ZIP bundle with all 6 PI Vision files
        let zip_art =
            build_artifacts_with_model(&project, ExportTarget::Experion4kPiVisionZip, true, None)
                .expect("zip");
        let zip_bytes = zip_art[0].binary_bytes.as_ref().expect("zip bytes");
        assert!(zip_bytes.starts_with(b"PK\x03\x04"));
        let mut cursor = Cursor::new(zip_bytes);
        let mut archive = zip::ZipArchive::new(&mut cursor).expect("open zip");
        assert_eq!(archive.len(), 6);
        let mut names = Vec::new();
        for i in 0..archive.len() {
            names.push(
                archive
                    .by_index(i)
                    .expect("entry")
                    .name()
                    .expect("zip entry name")
                    .into_owned(),
            );
        }
        assert!(names.iter().any(|n| n.ends_with("_Experion_4K.svg")));
        assert!(names.iter().any(|n| n.ends_with("_Experion_4K.png")));
        assert!(names.iter().any(|n| n.ends_with("_Experion_3072x1806.png")));
        assert!(names.iter().any(|n| n.ends_with("_Experion_4K.jpg")));
        assert!(names.iter().any(|n| n.ends_with("_Experion_3072x1806.jpg")));
        assert!(names.iter().any(|n| n.ends_with("_overlay_map.json")));
    }

    #[test]
    fn override_model_syncs_user_review_edits_and_rejections() {
        let base = pid_pipeline::sample_process_pump_model();
        let mut project = Project {
            name: "CUSTOM PUMP SCREEN".into(),
            review_initialized: true,
            instruments: vec![
                Instrument {
                    tag: "PI-101".into(),
                    function: "PIT-CUSTOM".into(),
                    unit: "kPag".into(),
                    description: "Edited suction pressure".into(),
                    alarms: None,
                    assignment_source: "manual".into(),
                    decision: "accepted".into(),
                    layer: "SIS_PSD".into(),
                    handle: "1".into(),
                    x: None,
                    y: None,
                    pdf_sources: Vec::new(),
                    ..Default::default()
                },
                Instrument {
                    tag: "TI-102".into(),
                    function: "TIT".into(),
                    unit: "°C".into(),
                    description: String::new(),
                    alarms: None,
                    assignment_source: "manual".into(),
                    decision: "rejected".into(),
                    layer: "SIS_PSD".into(),
                    handle: "2".into(),
                    x: None,
                    y: None,
                    pdf_sources: Vec::new(),
                    ..Default::default()
                },
            ],
        };

        let synced = project_to_hmi_model(&project, false, Some(&base));
        assert_eq!(synced.metadata.title, "CUSTOM PUMP SCREEN");
        let pi = synced
            .instruments
            .iter()
            .find(|i| i.tag == "PI-101")
            .expect("PI-101 kept");
        assert_eq!(pi.unit, "kPag");
        assert_eq!(pi.transmitter_tag.as_deref(), Some("PIT-CUSTOM"));
        assert!(
            !synced.instruments.iter().any(|i| i.tag == "TI-102"),
            "Rejected instrument must be filtered out of override_model"
        );

        project.instruments[0].decision = "pending".into();
        let accepted_only = project_to_hmi_model(&project, true, Some(&base));
        assert!(!accepted_only.instruments.iter().any(|i| i.tag == "PI-101"));
    }

    #[test]
    fn export_target_serde_ids_match_frontend_contract() {
        let cases = [
            (
                ExportTarget::Experion4kPiVisionZip,
                "experion_4k_pivision_zip",
                "experion4k_pi_vision_zip",
            ),
            (
                ExportTarget::Experion4kSvg,
                "experion_4k_svg",
                "experion4k_svg",
            ),
            (
                ExportTarget::PiVision3072Png,
                "pi_vision_3072_png",
                "pi_vision3072_png",
            ),
            (
                ExportTarget::Experion4kPng,
                "experion_4k_png",
                "experion4k_png",
            ),
            (
                ExportTarget::PiVision3072Jpg,
                "pi_vision_3072_jpg",
                "pi_vision3072_jpg",
            ),
            (
                ExportTarget::Experion4kJpg,
                "experion_4k_jpg",
                "experion4k_jpg",
            ),
        ];

        for (target, expected_id, legacy_alias) in cases {
            let serialized = serde_json::to_string(&target).expect("serialize ExportTarget");
            assert_eq!(serialized, format!("\"{expected_id}\""));

            let roundtrip: ExportTarget =
                serde_json::from_str(&serialized).expect("deserialize canonical id");
            assert_eq!(roundtrip, target);

            let from_legacy: ExportTarget = serde_json::from_str(&format!("\"{legacy_alias}\""))
                .expect("deserialize legacy alias");
            assert_eq!(from_legacy, target);
        }
    }
}
