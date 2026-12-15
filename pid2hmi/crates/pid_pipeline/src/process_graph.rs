//! Typed Process Graph IR (`process_graph.rs`) for topology-driven P&ID → Experion PKS / ISA-101 layout.
//!
//! Represents any industrial P&ID — single train with recycle, parallel N-train pumping/heat-exchange,
//! branching `1→N` manifolds, bypass loops, crossovers (`LO`/`LC`), relief headers, sample analyzers,
//! and strictly isolated utility/control domains — without coupling to any fixed equipment template.

use crate::ir::{
    ConnectorDirection, EquipmentKind, HmiModel, LaneHint, PipeClass, PressureSetting,
    SafetyClassification, StructuredAlarmLimits, ValveKind,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};

/// Exact ISA-5.1 / ISA-101 node subtype used for both topology analysis and symbol selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeSubtype {
    // Equipment
    Tank,
    VerticalVessel,
    HorizontalVessel,
    CentrifugalPump,
    Compressor,
    HeatExchanger,
    DuplexFilter,
    GenericEquipment,
    // Valves & Safety Relief
    ManualValve,
    CheckValve,
    ShutdownValve,
    Mov,
    Aov,
    Psv,
    RuptureDisc,
    Solenoid2Way,
    Solenoid3Way,
    // Primary Elements, Analyzers & Instruments
    OrificePlate,
    Venturi,
    ConductivityCell,
    FlowInstrument,
    TempInstrument,
    PressureInstrument,
    LevelInstrument,
    AnalyzerInstrument,
    GenericInstrument,
    // Terminals & Routing Helpers
    ProcessInlet,
    ProcessOutlet,
    ReliefHeader,
    UtilitySource,
    JunctionTee,
}

impl NodeSubtype {
    pub fn is_equipment(self) -> bool {
        matches!(
            self,
            Self::Tank
                | Self::VerticalVessel
                | Self::HorizontalVessel
                | Self::CentrifugalPump
                | Self::Compressor
                | Self::HeatExchanger
                | Self::DuplexFilter
                | Self::GenericEquipment
        )
    }

    pub fn is_valve(self) -> bool {
        matches!(
            self,
            Self::ManualValve
                | Self::CheckValve
                | Self::ShutdownValve
                | Self::Mov
                | Self::Aov
                | Self::Psv
                | Self::RuptureDisc
                | Self::Solenoid2Way
                | Self::Solenoid3Way
        )
    }

    pub fn is_flow_or_analyzer(self) -> bool {
        matches!(
            self,
            Self::OrificePlate | Self::Venturi | Self::ConductivityCell
        )
    }

    pub fn is_instrument(self) -> bool {
        matches!(
            self,
            Self::FlowInstrument
                | Self::TempInstrument
                | Self::PressureInstrument
                | Self::LevelInstrument
                | Self::AnalyzerInstrument
                | Self::GenericInstrument
        )
    }

    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::ProcessInlet
                | Self::ProcessOutlet
                | Self::ReliefHeader
                | Self::UtilitySource
                | Self::JunctionTee
        )
    }

    /// True for process-wetted equipment and process valves that must NEVER float disconnected.
    pub fn requires_process_connection(self) -> bool {
        self.is_equipment()
            || matches!(
                self,
                Self::ManualValve
                    | Self::CheckValve
                    | Self::ShutdownValve
                    | Self::Mov
                    | Self::Aov
                    | Self::Solenoid2Way
                    | Self::Solenoid3Way
                    | Self::OrificePlate
                    | Self::Venturi
            )
    }

    /// True for relief/safety devices that must connect via ReliefLine or ProcessPipe.
    pub fn requires_relief_connection(self) -> bool {
        matches!(self, Self::Psv | Self::RuptureDisc)
    }

    pub fn default_ports(self) -> Vec<PortSpec> {
        let p = |name: &str, role: PortRole| PortSpec {
            name: name.to_string(),
            role,
        };
        match self {
            Self::Tank | Self::VerticalVessel | Self::HorizontalVessel => vec![
                p("process_in", PortRole::ProcessIn),
                p("process_out", PortRole::ProcessOut),
                p("process_out_1", PortRole::ProcessOut),
                p("process_out_2", PortRole::ProcessOut),
                p("relief", PortRole::Relief),
                p("drain", PortRole::Drain),
            ],
            Self::CentrifugalPump
            | Self::Compressor
            | Self::DuplexFilter
            | Self::GenericEquipment => {
                vec![
                    p("process_in", PortRole::ProcessIn),
                    p("process_out", PortRole::ProcessOut),
                    p("relief", PortRole::Relief),
                    p("drain", PortRole::Drain),
                ]
            }
            Self::HeatExchanger => vec![
                p("process_in", PortRole::ProcessIn),
                p("process_out", PortRole::ProcessOut),
                p("signal_inlet", PortRole::SignalOut),
                p("signal_outlet", PortRole::SignalOut),
                p("signal_out", PortRole::SignalOut),
            ],
            Self::ManualValve | Self::CheckValve => vec![
                p("process_in", PortRole::ProcessIn),
                p("process_out", PortRole::ProcessOut),
            ],
            Self::ShutdownValve => vec![
                p("process_in", PortRole::ProcessIn),
                p("process_out", PortRole::ProcessOut),
                p("utility_air", PortRole::UtilityAir),
                p("signal_in", PortRole::SignalIn),
            ],
            Self::Mov => vec![
                p("process_in", PortRole::ProcessIn),
                p("process_out", PortRole::ProcessOut),
                p("signal_in", PortRole::SignalIn),
            ],
            Self::Solenoid2Way => vec![
                p("process_in", PortRole::ProcessIn),
                p("process_out", PortRole::ProcessOut),
                p("utility_air", PortRole::UtilityAir),
                p("signal_in", PortRole::SignalIn),
            ],
            Self::Aov => vec![
                p("process_in", PortRole::ProcessIn),
                p("process_out", PortRole::ProcessOut),
                p("utility_air", PortRole::UtilityAir),
                p("signal_in", PortRole::SignalIn),
            ],
            Self::Solenoid3Way => vec![
                p("process_in", PortRole::ProcessIn),
                p("process_out", PortRole::ProcessOut),
                p("branch_out", PortRole::BranchOut),
                p("sample_out", PortRole::SampleOut),
                p("utility_air", PortRole::UtilityAir),
                p("signal_in", PortRole::SignalIn),
            ],
            Self::Psv | Self::RuptureDisc => vec![
                p("relief_in", PortRole::Relief),
                p("relief_out", PortRole::Relief),
            ],
            Self::OrificePlate | Self::Venturi => vec![
                p("process_in", PortRole::ProcessIn),
                p("process_out", PortRole::ProcessOut),
                p("signal_out", PortRole::SignalOut),
            ],
            Self::ConductivityCell => vec![
                p("sample_in", PortRole::SampleIn),
                p("sample_out", PortRole::SampleOut),
                p("signal_out", PortRole::SignalOut),
            ],
            Self::FlowInstrument
            | Self::TempInstrument
            | Self::PressureInstrument
            | Self::LevelInstrument
            | Self::AnalyzerInstrument
            | Self::GenericInstrument => vec![
                p("signal_in", PortRole::SignalIn),
                p("signal_out", PortRole::SignalOut),
            ],
            Self::ProcessInlet => vec![p("process_out", PortRole::ProcessOut)],
            Self::ProcessOutlet => vec![p("process_in", PortRole::ProcessIn)],
            Self::ReliefHeader => vec![p("relief_in", PortRole::Relief)],
            Self::UtilitySource => vec![p("utility_air", PortRole::UtilityAir)],
            Self::JunctionTee => vec![
                p("process_in", PortRole::ProcessIn),
                p("process_out", PortRole::ProcessOut),
                p("branch_out", PortRole::BranchOut),
                p("bypass_in", PortRole::BypassIn),
                p("bypass_out", PortRole::BypassOut),
                p("relief", PortRole::Relief),
                p("sample_in", PortRole::SampleIn),
                p("sample_out", PortRole::SampleOut),
            ],
        }
    }

    /// True ONLY for physical field devices that consume instrument air / pneumatic utility
    /// (AOV I/P converters, pneumatic shutdown actuators, solenoid manifolds). Logical DCS faceplates return `false`.
    pub fn is_physical_utility_consumer(self) -> bool {
        matches!(
            self,
            Self::Aov | Self::ShutdownValve | Self::Solenoid2Way | Self::Solenoid3Way
        )
    }

    /// Canonical ISA-5.1 / plant tag prefix for deterministic tag generation.
    pub fn canonical_tag_prefix(self) -> &'static str {
        match self {
            Self::Tank => "TK",
            Self::VerticalVessel | Self::HorizontalVessel => "V",
            Self::CentrifugalPump => "P",
            Self::Compressor => "K",
            Self::HeatExchanger => "HX",
            Self::DuplexFilter => "F",
            Self::GenericEquipment => "EQ",
            Self::ManualValve => "HV",
            Self::CheckValve => "NRV",
            Self::ShutdownValve => "XV",
            Self::Mov => "MOV",
            Self::Aov => "AOV",
            Self::Psv => "PSV",
            Self::RuptureDisc => "RD",
            Self::Solenoid2Way | Self::Solenoid3Way => "SOV",
            Self::OrificePlate | Self::Venturi => "FE",
            Self::ConductivityCell => "AT",
            Self::FlowInstrument => "FI",
            Self::TempInstrument => "TI",
            Self::PressureInstrument => "PI",
            Self::LevelInstrument => "LI",
            Self::AnalyzerInstrument => "AI",
            Self::GenericInstrument => "XI",
            Self::ProcessInlet => "IN",
            Self::ProcessOutlet => "OUT",
            Self::ReliefHeader => "HDR",
            Self::UtilitySource => "UTIL",
            Self::JunctionTee => "TEE",
        }
    }

    /// Acceptable ISA-5.1 / industrial tag prefix families for `class_prefix_consistency` validation.
    pub fn expected_tag_prefixes(self) -> &'static [&'static str] {
        match self {
            Self::Tank => &["TK", "T", "TANK", "D", "V", "S", "B"],
            Self::VerticalVessel | Self::HorizontalVessel => &[
                "V", "TK", "T", "TANK", "D", "VS", "DR", "S", "C", "R", "B", "VES", "SEP", "DRUM",
                "ZZZ", "MBD", "MBK", "MBS", "MBA", "MBV", "MBF", "MAJ",
            ],
            Self::CentrifugalPump => &[
                "P", "PUMP", "PM", "PU", "G", "PBE", "PMP", "PBA", "PBB", "PBC", "PBD", "PBG",
                "PAT",
            ],
            Self::Compressor => &[
                "K", "C", "COMP", "CP", "B", "BL", "CMP", "CBA", "CBB", "CBC", "CBD", "CBE", "KBA",
                "KBB", "KBC", "KBD", "KBE",
            ],
            Self::HeatExchanger => &[
                "E", "HX", "HE", "EX", "AC", "H", "HAP", "HBG", "HPL", "HBE", "HBC", "HBA", "HCA",
            ],
            Self::DuplexFilter => &["F", "FL", "STR", "S", "DF", "FLT", "FIL", "SPS"],
            Self::GenericEquipment => &[],
            Self::ManualValve => &[
                "HV", "V", "MV", "BV", "GV", "XV", "BYP", "VALVE", "BLOCK", "ISV", "IV",
            ],
            Self::CheckValve => &["NRV", "CHK", "CK", "CV", "V", "CHV"],
            Self::ShutdownValve => &["XV", "SDV", "BDV", "ESDV", "ESV", "SSV", "UV"],
            Self::Mov => &["MOV", "MV", "XV", "SDV", "BDV", "ESV", "UV"],
            Self::Aov => &[
                "AOV", "FV", "FCV", "PV", "PCV", "LV", "LCV", "TV", "TCV", "PDV", "PDCV", "CV",
                "XV", "HV", "AV", "SDV", "BDV",
            ],
            Self::Psv => &["PSV", "PRV", "RV", "SV", "TSV"],
            Self::RuptureDisc => &["RD", "PSE", "BD", "RUP"],
            Self::Solenoid2Way | Self::Solenoid3Way => {
                &["SOV", "SV", "XY", "XV", "EY", "FY", "LY", "PY", "TY", "UY"]
            }
            Self::OrificePlate | Self::Venturi => &["FE", "FO", "RO", "FI", "FT", "FQ"],
            Self::ConductivityCell => &["AT", "AE", "AI", "AC", "CELL", "CT", "CE", "COND"],
            Self::FlowInstrument => &[
                "FI", "FIC", "FIT", "FT", "FC", "FQ", "FQI", "FR", "FS", "FY", "FG", "FE", "FAH",
                "FAL", "FAHH", "FALL", "FSH", "FSL", "FSHH", "FSLL", "FDIT", "FDT", "FDR",
            ],
            Self::TempInstrument => &[
                "TI", "TIC", "TIT", "TT", "TC", "TE", "TR", "TS", "TY", "TG", "TDI", "TDIT", "TDT",
                "TDIC", "TDC", "TDR", "TAH", "TAL", "TAHH", "TALL", "TSH", "TSL", "TSHH", "TSLL",
            ],
            Self::PressureInstrument => &[
                "PI", "PIC", "PIT", "PT", "PC", "PR", "PS", "PY", "PG", "PE", "PDI", "PDIC", "PDT",
                "PDIT", "PDR", "DPI", "PAH", "PAL", "PAHH", "PALL", "PSH", "PSL", "PSHH", "PSLL",
                "PDAH", "PDAL", "PDAHH", "PDALL", "PDSH", "PDSL", "PDSHH", "PDSLL",
            ],
            Self::LevelInstrument => &[
                "LI", "LIC", "LIT", "LT", "LC", "LR", "LS", "LY", "LG", "LE", "LDIT", "LDT", "LDR",
                "LAH", "LAL", "LAHH", "LALL", "LSH", "LSL", "LSHH", "LSLL",
            ],
            Self::AnalyzerInstrument => &[
                "AI", "AIC", "AIT", "AT", "AC", "AE", "AR", "AS", "AY", "AAH", "AAL", "AAHH",
                "AALL", "ASH", "ASL", "ASHH", "ASLL",
            ],
            Self::GenericInstrument => &[],
            Self::ProcessInlet
            | Self::ProcessOutlet
            | Self::ReliefHeader
            | Self::UtilitySource
            | Self::JunctionTee => &[],
        }
    }
}

/// Functional role of a named port on a [`GraphNode`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PortRole {
    ProcessIn,
    ProcessOut,
    BranchOut,
    BypassIn,
    BypassOut,
    Relief,
    Drain,
    UtilityAir,
    SampleIn,
    SampleOut,
    SignalIn,
    SignalOut,
}

impl PortRole {
    /// True for hydraulic main/branch/bypass process ports that must NEVER receive utility or control edges.
    pub fn is_process_hydraulic(self) -> bool {
        matches!(
            self,
            Self::ProcessIn | Self::ProcessOut | Self::BranchOut | Self::BypassIn | Self::BypassOut
        )
    }

    pub fn infer_from_name(name: &str) -> Self {
        let up = name.trim().to_ascii_lowercase();
        if up.contains("utility") || up.contains("air") || up.contains("ia") {
            Self::UtilityAir
        } else if up.contains("signal_in") && !up.contains("inlet")
            || up.contains("ctrl_in")
            || up.contains("cmd")
        {
            Self::SignalIn
        } else if up.contains("signal") || up.contains("sense") || up.contains("pv") {
            Self::SignalOut
        } else if up.contains("relief") || up.contains("vent") || up.contains("flare") {
            Self::Relief
        } else if up.contains("drain") {
            Self::Drain
        } else if up.contains("sample_in") || up.contains("sample_return") {
            Self::SampleIn
        } else if up.contains("sample") {
            Self::SampleOut
        } else if up.contains("bypass_in") {
            Self::BypassIn
        } else if up.contains("bypass") {
            Self::BypassOut
        } else if up.contains("branch") {
            Self::BranchOut
        } else if up.contains("out") || up.contains("disch") {
            Self::ProcessOut
        } else {
            Self::ProcessIn
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortSpec {
    pub name: String,
    pub role: PortRole,
}

/// Strictly separated edge domain — prevents utility or signal lines from ever merging into process piping.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EdgeDomain {
    ProcessPipe,
    ReliefLine,
    UtilityLine,
    SampleLine,
    ControlSignal,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphNode {
    pub id: String,
    pub tag: String,
    #[serde(default)]
    pub label: String,
    pub subtype: NodeSubtype,
    /// Optional P&ID legend class letter/code (e.g. `"C"` for class-C MOVs, `"D"` for class-D LO valve).
    /// When set, deterministic tag generation & QA Gate `class_prefix_consistency` enforce strict class parity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class_code: Option<String>,
    #[serde(default)]
    pub ports: Vec<PortSpec>,
    #[serde(default)]
    pub train_hint: Option<usize>,
    #[serde(default)]
    pub normal_state: Option<String>,
    #[serde(default)]
    pub fail_mode: Option<String>,
    #[serde(default)]
    pub size: String,
    #[serde(default)]
    pub unit: String,
    #[serde(default)]
    pub alarms: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alarm_limits: Option<StructuredAlarmLimits>,
    #[serde(default)]
    pub setpoint: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pressure_setting: Option<PressureSetting>,
    #[serde(default)]
    pub transmitter_tag: Option<String>,
    #[serde(default)]
    pub is_psd: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub safety: Option<SafetyClassification>,
    #[serde(default)]
    pub is_local_gauge: bool,
    #[serde(default)]
    pub detail_note: Option<String>,
    #[serde(default)]
    pub motor_tag: Option<String>,
    #[serde(default)]
    pub status_chips: Vec<String>,
}

impl GraphNode {
    pub fn new(id: impl Into<String>, tag: impl Into<String>, subtype: NodeSubtype) -> Self {
        let id_s = id.into();
        let tag_s = tag.into();
        Self {
            id: id_s,
            label: tag_s.clone(),
            tag: tag_s,
            subtype,
            class_code: None,
            ports: subtype.default_ports(),
            train_hint: None,
            normal_state: None,
            fail_mode: None,
            size: String::new(),
            unit: String::new(),
            alarms: Vec::new(),
            alarm_limits: None,
            setpoint: None,
            pressure_setting: None,
            transmitter_tag: None,
            is_psd: false,
            safety: None,
            is_local_gauge: false,
            detail_note: None,
            motor_tag: None,
            status_chips: Vec::new(),
        }
    }

    pub fn effective_safety(&self) -> SafetyClassification {
        SafetyClassification::resolve(self.safety.as_ref(), self.is_psd)
    }

    pub fn port_role(&self, port_name: &str) -> PortRole {
        if let Some(spec) = self.ports.iter().find(|p| p.name == port_name) {
            return spec.role;
        }
        let defaults = self.subtype.default_ports();
        if let Some(spec) = defaults.iter().find(|p| p.name == port_name) {
            return spec.role;
        }
        PortRole::infer_from_name(port_name)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphEdge {
    pub id: String,
    pub domain: EdgeDomain,
    #[serde(default)]
    pub line_number: String,
    pub from_node: String,
    pub from_port: String,
    pub to_node: String,
    pub to_port: String,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub is_psd: bool,
    #[serde(default)]
    pub is_crossover: bool,
    #[serde(default)]
    pub is_bypass: bool,
    /// Explicit structural flag for legitimate reverse/return/recycle flow paths (replaces text heuristics).
    #[serde(default)]
    pub is_return_path: bool,
    /// Optional explicit backbone segment `(u, v)` to which a branch tap (relief, sample, crossover, drain)
    /// is strictly anchored. Prevents branch drift across adjacent components during layout.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchor_edge: Option<(String, String)>,
}

/// Entity category targeted by an individually authorized HMI simplification (`QA-P01`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SimplificationTargetKind {
    Equipment,
    Valve,
    FlowElement,
    Instrument,
    Edge,
}

/// Specific permitted effect of an individual simplification (never allow-all).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SimplificationEffect {
    OmitFromRender,
    MergeWithParent,
}

/// Structured, auditable per-entity simplification authorization (`QA-P01`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AllowedSimplification {
    pub target_id: String,
    pub entity_kind: SimplificationTargetKind,
    pub effect: SimplificationEffect,
    pub justification: String,
}

/// Backward-compatible wrapper so legacy bare string entries deserialize cleanly and are
/// explicitly rejected by QA Gate for lacking target/type/justification (never acting as allow-all).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum AllowedSimplificationEntry {
    Scoped(AllowedSimplification),
    LegacyUnscoped(String),
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProcessGraph {
    #[serde(default)]
    pub nodes: Vec<GraphNode>,
    #[serde(default)]
    pub edges: Vec<GraphEdge>,
    /// Individually scoped, justified HMI simplifications (never disables global parity).
    #[serde(default)]
    pub allowed_simplifications: Vec<AllowedSimplificationEntry>,
}

/// High-level topological pattern derived strictly from graph connectivity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TopologyKind {
    ParallelTrains,
    BranchingManifold,
    SingleTrainWithRecycle,
    SingleTrain,
}

/// Ordered sequence of process components along one horizontal train swimlane.
#[derive(Debug, Clone)]
pub struct TrainLane {
    pub train_index: usize,
    pub title: String,
    /// Ordered backbone node IDs from upstream to downstream (excluding bypass/crossover/sample/outlet-manifold nodes).
    pub backbone_nodes: Vec<String>,
    /// Parallel outlet branches (`1→N`) fanning out from the downstream end of this train.
    pub outlet_branches: Vec<OutletBranch>,
    /// Parallel bypass loops (`e.g. K → HX → K` in parallel with `AOV`) attached to this train.
    pub bypass_loops: Vec<BypassLoop>,
    /// Sample/analyzer loops (`e.g. 3-way SOV → ConductivityCell → return/outlet`) attached to this train.
    pub sample_branches: Vec<SampleBranch>,
    /// Instruments associated with nodes on this train.
    pub instruments: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct OutletBranch {
    pub source_node: String,
    /// Ordered node IDs along this branch ending at a `ProcessOutlet`.
    pub nodes: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct BypassLoop {
    pub train_index: usize,
    /// Upstream backbone node where bypass splits off (e.g. tee before AOV).
    pub split_from: String,
    /// Downstream backbone node where bypass rejoins (e.g. tee after AOV).
    pub rejoin_to: String,
    /// Ordered bypass components (e.g. `[V-K1, HX-L1, V-K2]`).
    pub nodes: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct SampleBranch {
    pub train_index: usize,
    pub source_node: String,
    pub rejoin_node: Option<String>,
    /// True when the sample return attaches strictly downstream of `rejoin_node` (e.g. after a check valve).
    pub rejoin_downstream: bool,
    /// Optional explicit backbone segment `(u, v)` for the sample return tap.
    pub return_anchor_edge: Option<(String, String)>,
    pub nodes: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct CrossoverLink {
    pub edge_ids: Vec<String>,
    pub valve_node: Option<String>,
    pub train_a: usize,
    pub anchor_a: String,
    pub train_b: usize,
    pub anchor_b: String,
    /// Optional explicit backbone segment `(u, v)` on train A for strict segment anchoring.
    pub anchor_edge_a: Option<(String, String)>,
    /// Optional explicit backbone segment `(u, v)` on train B for strict segment anchoring.
    pub anchor_edge_b: Option<(String, String)>,
}

#[derive(Debug, Clone)]
pub struct ReliefBranch {
    pub source_node: String,
    /// Explicit or inferred backbone segment `(u, v)` on which this relief tap sits (never drifts past `v`).
    pub anchor_edge: Option<(String, String)>,
    pub devices: Vec<String>,
    pub header_node: Option<String>,
}

#[derive(Debug, Clone)]
pub struct RecycleBranch {
    pub split_from: String,
    pub nodes: Vec<String>,
    pub return_to: Option<String>,
}

#[derive(Debug, Clone)]
pub struct UtilityNetwork {
    pub source_node: String,
    pub target_nodes: Vec<String>,
    pub line_number: String,
}

#[derive(Debug, Clone)]
pub struct TopologyAnalysis {
    pub kind: TopologyKind,
    /// Shared upstream sources feeding >= 2 trains (e.g. common feed tank or manifold inlet).
    pub common_sources: Vec<String>,
    /// Upstream `ProcessInlet` connectors feeding a shared common source `(inlet_id, target_source_id)`.
    pub common_source_inlets: Vec<(String, String)>,
    pub trains: Vec<TrainLane>,
    pub crossovers: Vec<CrossoverLink>,
    pub relief_branches: Vec<ReliefBranch>,
    pub relief_headers: Vec<String>,
    pub recycle_branches: Vec<RecycleBranch>,
    pub utilities: Vec<UtilityNetwork>,
}

impl ProcessGraph {
    pub fn node(&self, id: &str) -> Option<&GraphNode> {
        self.nodes.iter().find(|n| n.id == id)
    }

    pub fn node_by_tag(&self, tag: &str) -> Option<&GraphNode> {
        self.nodes.iter().find(|n| n.tag == tag || n.id == tag)
    }

    pub fn node_map(&self) -> HashMap<&str, &GraphNode> {
        self.nodes.iter().map(|n| (n.id.as_str(), n)).collect()
    }

    /// Builds a backward-compatible [`ProcessGraph`] from a legacy [`HmiModel`] when
    /// `model.process_graph` is not explicitly provided.
    pub fn from_hmi_model(model: &HmiModel) -> Self {
        if let Some(pg) = &model.process_graph {
            return pg.clone();
        }
        let mut g = ProcessGraph::default();
        let mut existing_ids: HashSet<String> = HashSet::new();

        for eq in &model.equipment {
            let subtype = match eq.kind {
                EquipmentKind::Tank => NodeSubtype::Tank,
                EquipmentKind::VerticalVessel => NodeSubtype::VerticalVessel,
                EquipmentKind::HorizontalVessel => NodeSubtype::HorizontalVessel,
                EquipmentKind::CentrifugalPump => NodeSubtype::CentrifugalPump,
                EquipmentKind::Compressor => NodeSubtype::Compressor,
                EquipmentKind::HeatExchanger => NodeSubtype::HeatExchanger,
                EquipmentKind::DuplexFilter => NodeSubtype::DuplexFilter,
                EquipmentKind::Generic => NodeSubtype::GenericEquipment,
            };
            let mut n = GraphNode::new(&eq.tag, &eq.tag, subtype);
            n.label = eq.label.clone();
            n.motor_tag = eq.motor_tag.clone();
            if existing_ids.insert(n.id.clone()) {
                g.nodes.push(n);
            }
        }

        for v in &model.valves {
            let (subtype, fail_mode, size, setpoint, pressure_setting) = match &v.kind {
                ValveKind::ManualIsolation => {
                    (NodeSubtype::ManualValve, None, String::new(), None, None)
                }
                ValveKind::CheckNonReturn => {
                    (NodeSubtype::CheckValve, None, String::new(), None, None)
                }
                ValveKind::ShutdownActuated {
                    fail_mode, size, ..
                } => (
                    NodeSubtype::ShutdownValve,
                    (!fail_mode.trim().is_empty()).then(|| fail_mode.clone()),
                    size.clone(),
                    None,
                    None,
                ),
                ValveKind::MotorOperated { fail_mode, size } => (
                    NodeSubtype::Mov,
                    (!fail_mode.trim().is_empty()).then(|| fail_mode.clone()),
                    size.clone(),
                    None,
                    None,
                ),
                ValveKind::ControlModulating { fail_mode, size } => (
                    NodeSubtype::Aov,
                    (!fail_mode.trim().is_empty()).then(|| fail_mode.clone()),
                    size.clone(),
                    None,
                    None,
                ),
                ValveKind::PressureSafetyAngle {
                    setpoint, setting, ..
                } => (
                    NodeSubtype::Psv,
                    None,
                    String::new(),
                    (!setpoint.trim().is_empty()).then(|| setpoint.clone()),
                    setting.clone(),
                ),
                ValveKind::SolenoidTwoWay { fail_mode, size } => (
                    NodeSubtype::Solenoid2Way,
                    (!fail_mode.trim().is_empty()).then(|| fail_mode.clone()),
                    size.clone(),
                    None,
                    None,
                ),
                ValveKind::SolenoidThreeWay { fail_mode, size } => (
                    NodeSubtype::Solenoid3Way,
                    (!fail_mode.trim().is_empty()).then(|| fail_mode.clone()),
                    size.clone(),
                    None,
                    None,
                ),
                ValveKind::RuptureDisc {
                    burst_pressure,
                    burst_setting,
                } => (
                    NodeSubtype::RuptureDisc,
                    None,
                    String::new(),
                    (!burst_pressure.trim().is_empty()).then(|| burst_pressure.clone()),
                    burst_setting.clone(),
                ),
            };
            let mut n = GraphNode::new(&v.tag, &v.tag, subtype);
            n.normal_state = v.normal_state.clone();
            n.fail_mode = fail_mode;
            n.size = size;
            n.setpoint = setpoint;
            n.pressure_setting = pressure_setting;
            n.safety = v.safety.clone();
            n.is_psd = v.effective_safety().is_confirmed_shutdown();
            if existing_ids.insert(n.id.clone()) {
                g.nodes.push(n);
            }
        }

        for fe in &model.flow_elements {
            let subtype = if fe.element_type.to_ascii_uppercase().contains("VENTURI") {
                NodeSubtype::Venturi
            } else {
                NodeSubtype::OrificePlate
            };
            let n = GraphNode::new(&fe.tag, &fe.tag, subtype);
            if existing_ids.insert(n.id.clone()) {
                g.nodes.push(n);
            }
        }

        for inst in &model.instruments {
            let (_, pref, _) = crate::ir::extract_isa_parts(&inst.tag);
            let subtype = match pref.chars().next() {
                Some('F') => NodeSubtype::FlowInstrument,
                Some('T') => NodeSubtype::TempInstrument,
                Some('P') => NodeSubtype::PressureInstrument,
                Some('L') => NodeSubtype::LevelInstrument,
                Some('A') => NodeSubtype::AnalyzerInstrument,
                _ => NodeSubtype::GenericInstrument,
            };
            let mut n = GraphNode::new(&inst.tag, &inst.tag, subtype);
            n.unit = inst.unit.clone();
            n.alarms = inst.alarms.clone();
            n.alarm_limits = inst.alarm_limits.clone();
            n.transmitter_tag = inst.transmitter_tag.clone();
            n.safety = Some(inst.effective_safety());
            n.is_psd = inst.has_confirmed_shutdown();
            n.is_local_gauge = inst.is_local_gauge;
            n.detail_note = inst.detail_note.clone();
            if existing_ids.insert(n.id.clone()) {
                g.nodes.push(n);
            }
        }

        let mut conn_alias_map: HashMap<String, String> = HashMap::new();
        for (idx, conn) in model.connectors.iter().enumerate() {
            let id = format!("CONN-{idx}-{}", conn.title);
            let subtype = match (conn.direction, conn.lane_hint) {
                (ConnectorDirection::Inbound, _) => NodeSubtype::ProcessInlet,
                (ConnectorDirection::Outbound, LaneHint::Flare) => NodeSubtype::ReliefHeader,
                (ConnectorDirection::Outbound, _) => NodeSubtype::ProcessOutlet,
            };
            let mut n = GraphNode::new(&id, &conn.title, subtype);
            n.label = conn.line_number.clone();
            if existing_ids.insert(n.id.clone()) {
                g.nodes.push(n);
            }
            if !conn.title.trim().is_empty() {
                conn_alias_map
                    .entry(conn.title.trim().to_ascii_uppercase())
                    .or_insert_with(|| id.clone());
            }
            match (conn.direction, conn.lane_hint) {
                (ConnectorDirection::Inbound, LaneHint::Main) => {
                    conn_alias_map
                        .entry("IN-MAIN".to_string())
                        .or_insert_with(|| id.clone());
                }
                (ConnectorDirection::Outbound, LaneHint::Main) => {
                    conn_alias_map
                        .entry("OUT-MAIN".to_string())
                        .or_insert_with(|| id.clone());
                }
                (ConnectorDirection::Outbound, LaneHint::Flare) => {
                    conn_alias_map
                        .entry("OUT-FLARE".to_string())
                        .or_insert_with(|| id.clone());
                }
                (ConnectorDirection::Outbound, LaneHint::Recycle) => {
                    conn_alias_map
                        .entry("OUT-RECYCLE".to_string())
                        .or_insert_with(|| id.clone());
                }
                (ConnectorDirection::Outbound, LaneHint::Drain1) => {
                    conn_alias_map
                        .entry("OUT-DRAIN1".to_string())
                        .or_insert_with(|| id.clone());
                }
                (ConnectorDirection::Outbound, LaneHint::Drain2) => {
                    conn_alias_map
                        .entry("OUT-DRAIN2".to_string())
                        .or_insert_with(|| id.clone());
                }
                (ConnectorDirection::Outbound, LaneHint::Drain3) => {
                    conn_alias_map
                        .entry("OUT-DRAIN3".to_string())
                        .or_insert_with(|| id.clone());
                }
                _ => {}
            }
        }

        // Synthesize explicit JunctionTee nodes for pipe endpoints ending in "-TEE" that are
        // not yet backed by an equipment/valve/connector node (e.g., DISCH-TEE, SUCT-TEE).
        for p in &model.pipes {
            for raw in [&p.from, &p.to] {
                let clean = raw.split(':').next().unwrap_or(raw).trim();
                let up = clean.to_ascii_uppercase();
                if up.ends_with("-TEE")
                    && !existing_ids.contains(clean)
                    && !conn_alias_map.contains_key(&up)
                {
                    existing_ids.insert(clean.to_string());
                    g.nodes
                        .push(GraphNode::new(clean, clean, NodeSubtype::JunctionTee));
                }
            }
        }

        let resolve_pipe_node = |raw: &str| -> Option<String> {
            let clean = raw.split(':').next().unwrap_or(raw).trim();
            if existing_ids.contains(clean) {
                return Some(clean.to_string());
            }
            let up = clean.to_ascii_uppercase();
            if let Some(mapped) = conn_alias_map.get(&up) {
                return Some(mapped.clone());
            }
            None
        };

        for p in &model.pipes {
            let domain = match (p.class, p.lane_hint) {
                (_, LaneHint::Flare) => EdgeDomain::ReliefLine,
                (PipeClass::Utility, _) => EdgeDomain::UtilityLine,
                (PipeClass::Sample, _) => EdgeDomain::SampleLine,
                (PipeClass::AuxReliefLube, _)
                    if p.service_code.eq_ignore_ascii_case("IA")
                        || p.line_number.to_ascii_uppercase().contains("AIR") =>
                {
                    EdgeDomain::UtilityLine
                }
                _ => EdgeDomain::ProcessPipe,
            };
            let (from_port, to_port) = match domain {
                EdgeDomain::ReliefLine => ("relief_out", "relief_in"),
                EdgeDomain::UtilityLine => ("utility_out", "utility_in"),
                EdgeDomain::SampleLine => ("sample_out", "sample_in"),
                EdgeDomain::ProcessPipe => ("process_out", "process_in"),
                EdgeDomain::ControlSignal => ("signal_out", "signal_in"),
            };
            if let (Some(from_clean), Some(to_clean)) =
                (resolve_pipe_node(&p.from), resolve_pipe_node(&p.to))
            {
                g.edges.push(GraphEdge {
                    id: p.id.clone(),
                    domain,
                    line_number: p.line_number.clone(),
                    from_node: from_clean,
                    from_port: from_port.to_string(),
                    to_node: to_clean,
                    to_port: to_port.to_string(),
                    label: None,
                    is_psd: false,
                    is_crossover: false,
                    is_bypass: false,
                    is_return_path: p.lane_hint == LaneHint::Recycle,
                    anchor_edge: None,
                });
            }
        }

        for (idx, sig) in model.control_signals.iter().enumerate() {
            if existing_ids.contains(&sig.from_tag) && existing_ids.contains(&sig.to_tag) {
                g.edges.push(GraphEdge {
                    id: format!("sig-{idx}"),
                    domain: EdgeDomain::ControlSignal,
                    line_number: String::new(),
                    from_node: sig.from_tag.clone(),
                    from_port: "signal_out".to_string(),
                    to_node: sig.to_tag.clone(),
                    to_port: "signal_in".to_string(),
                    label: Some(sig.label.clone()),
                    is_psd: sig.is_psd,
                    is_crossover: false,
                    is_bypass: false,
                    is_return_path: false,
                    anchor_edge: None,
                });
            }
        }

        g
    }

    /// Deterministically normalizes tags for any nodes that declare an explicit `class_code`
    /// (e.g. `class_code = Some("C")` on `Mov` -> `MOV-C1..C4`), ensuring strict prefix/class
    /// consistency and zero duplicate tags within every `(subtype, class_code)` group.
    pub fn normalize_class_tags(&mut self) {
        let mut class_counters: HashMap<(NodeSubtype, String), usize> = HashMap::new();
        let mut used_tags: HashSet<String> = HashSet::new();
        // Pre-seed tags of nodes without class_code so generated tags never collide with them
        for n in &self.nodes {
            if n.class_code.is_none() && !n.tag.trim().is_empty() {
                used_tags.insert(n.tag.trim().to_ascii_uppercase());
            }
        }
        for n in &mut self.nodes {
            let Some(raw_cls) = n.class_code.as_deref() else {
                continue;
            };
            let cls = raw_cls.trim().to_ascii_uppercase();
            if cls.is_empty() {
                continue;
            }
            let prefix = n.subtype.canonical_tag_prefix();
            // Check whether existing tag already respects prefix + class_code and is unique
            let cur_up = n.tag.trim().to_ascii_uppercase();
            let expected_stem = format!("{prefix}-{cls}");
            let cur_valid = cur_up.starts_with(&expected_stem) && !used_tags.contains(&cur_up);
            if cur_valid {
                used_tags.insert(cur_up);
                *class_counters.entry((n.subtype, cls)).or_insert(0) += 1;
            } else {
                let counter = class_counters.entry((n.subtype, cls.clone())).or_insert(0);
                let mut candidate;
                loop {
                    *counter += 1;
                    candidate = format!("{prefix}-{cls}{}", *counter);
                    if !used_tags.contains(&candidate) {
                        break;
                    }
                }
                used_tags.insert(candidate.clone());
                if n.label == n.tag {
                    n.label = candidate.clone();
                }
                n.tag = candidate;
            }
        }
    }

    /// Analyzes the typed graph structure and decomposes it into swimlanes, crossovers,
    /// parallel bypasses, sample loops, relief branches, outlet manifolds, and utility networks.
    pub fn analyze_topology(&self) -> TopologyAnalysis {
        let nodes_by_id = self.node_map();

        // Build adjacency lists strictly by domain
        let mut proc_out: HashMap<&str, Vec<&GraphEdge>> = HashMap::new();
        let mut proc_in: HashMap<&str, Vec<&GraphEdge>> = HashMap::new();
        let mut relief_out: HashMap<&str, Vec<&GraphEdge>> = HashMap::new();
        let mut sample_out: HashMap<&str, Vec<&GraphEdge>> = HashMap::new();
        let mut util_out: HashMap<&str, Vec<&GraphEdge>> = HashMap::new();

        for e in &self.edges {
            match e.domain {
                EdgeDomain::ProcessPipe => {
                    proc_out.entry(e.from_node.as_str()).or_default().push(e);
                    proc_in.entry(e.to_node.as_str()).or_default().push(e);
                }
                EdgeDomain::ReliefLine => {
                    relief_out.entry(e.from_node.as_str()).or_default().push(e);
                }
                EdgeDomain::SampleLine => {
                    sample_out.entry(e.from_node.as_str()).or_default().push(e);
                }
                EdgeDomain::UtilityLine => {
                    util_out.entry(e.from_node.as_str()).or_default().push(e);
                }
                EdgeDomain::ControlSignal => {}
            }
        }

        // 1. Identify relief headers and relief branches
        let relief_headers: Vec<String> = self
            .nodes
            .iter()
            .filter(|n| n.subtype == NodeSubtype::ReliefHeader)
            .map(|n| n.id.clone())
            .collect();

        let mut relief_branches = Vec::new();
        for e in self
            .edges
            .iter()
            .filter(|e| e.domain == EdgeDomain::ReliefLine)
        {
            let from_node = match nodes_by_id.get(e.from_node.as_str()) {
                Some(n) => n,
                None => continue,
            };
            // Start only from hydraulic process sources (not intermediate PSV/RuptureDisc)
            if from_node.subtype.requires_relief_connection()
                || from_node.subtype == NodeSubtype::ReliefHeader
            {
                continue;
            }
            // Traverse relief network starting at e.to_node; handle both serial chains and
            // parallel relief forks (e.g., dual PSVs/RDs fanning out from a common relief tee).
            let mut devices = Vec::new();
            let mut header_node = None;
            let mut visited_relief: HashSet<&str> = HashSet::new();
            let mut queue: VecDeque<&str> = VecDeque::new();
            queue.push_back(e.to_node.as_str());
            let mut guard = 0usize;
            while let Some(cur) = queue.pop_front() {
                if guard >= 24 || !visited_relief.insert(cur) {
                    continue;
                }
                guard += 1;
                if let Some(cn) = nodes_by_id.get(cur) {
                    if cn.subtype == NodeSubtype::ReliefHeader {
                        if header_node.is_none() {
                            header_node = Some(cn.id.clone());
                        }
                        continue;
                    }
                    devices.push(cn.id.clone());
                    if let Some(next_edges) = relief_out.get(cur) {
                        for next_e in next_edges {
                            queue.push_back(next_e.to_node.as_str());
                        }
                    }
                }
            }
            let inferred_anchor = e.anchor_edge.clone().or_else(|| {
                if !from_node.subtype.is_equipment() {
                    proc_out
                        .get(e.from_node.as_str())
                        .and_then(|v| v.iter().find(|pe| !pe.is_crossover && !pe.is_bypass))
                        .map(|pe| (e.from_node.clone(), pe.to_node.clone()))
                } else {
                    None
                }
            });
            relief_branches.push(ReliefBranch {
                source_node: e.from_node.clone(),
                anchor_edge: inferred_anchor,
                devices,
                header_node,
            });
        }

        // 2. Identify utility networks (strictly isolated from process piping)
        let mut utilities = Vec::new();
        for n in self
            .nodes
            .iter()
            .filter(|n| n.subtype == NodeSubtype::UtilitySource)
        {
            let mut targets = Vec::new();
            let mut ln = n.label.clone();
            let mut visited = HashSet::new();
            let mut q = VecDeque::new();
            q.push_back(n.id.as_str());
            visited.insert(n.id.as_str());
            while let Some(u) = q.pop_front() {
                if let Some(edges) = util_out.get(u) {
                    for e in edges {
                        if !e.line_number.is_empty() && ln.is_empty() {
                            ln = e.line_number.clone();
                        }
                        if visited.insert(e.to_node.as_str()) {
                            targets.push(e.to_node.clone());
                            q.push_back(e.to_node.as_str());
                        }
                    }
                }
            }
            utilities.push(UtilityNetwork {
                source_node: n.id.clone(),
                target_nodes: targets,
                line_number: if ln.is_empty() { n.tag.clone() } else { ln },
            });
        }

        // 3. Identify crossover valves/edges (`is_crossover == true`) and bypass nodes (`is_bypass == true`)
        let crossover_edge_ids: HashSet<&str> = self
            .edges
            .iter()
            .filter(|e| e.domain == EdgeDomain::ProcessPipe && e.is_crossover)
            .map(|e| e.id.as_str())
            .collect();
        let bypass_edge_ids: HashSet<&str> = self
            .edges
            .iter()
            .filter(|e| e.domain == EdgeDomain::ProcessPipe && e.is_bypass)
            .map(|e| e.id.as_str())
            .collect();

        let mut crossover_nodes: HashSet<&str> = HashSet::new();
        let mut bypass_nodes: HashSet<&str> = HashSet::new();
        for n in &self.nodes {
            let ins = proc_in
                .get(n.id.as_str())
                .map(|v| v.as_slice())
                .unwrap_or(&[]);
            let outs = proc_out
                .get(n.id.as_str())
                .map(|v| v.as_slice())
                .unwrap_or(&[]);
            if !ins.is_empty()
                && !outs.is_empty()
                && ins
                    .iter()
                    .all(|e| crossover_edge_ids.contains(e.id.as_str()))
                && outs
                    .iter()
                    .all(|e| crossover_edge_ids.contains(e.id.as_str()))
            {
                crossover_nodes.insert(n.id.as_str());
            }
            if !ins.is_empty()
                && !outs.is_empty()
                && ins.iter().all(|e| bypass_edge_ids.contains(e.id.as_str()))
                && outs.iter().all(|e| bypass_edge_ids.contains(e.id.as_str()))
            {
                bypass_nodes.insert(n.id.as_str());
            }
        }

        // 4. Identify sample-only nodes (ConductivityCell or nodes connected exclusively by SampleLine)
        let sample_incident: HashSet<&str> = self
            .edges
            .iter()
            .filter(|e| e.domain == EdgeDomain::SampleLine)
            .flat_map(|e| [e.from_node.as_str(), e.to_node.as_str()])
            .collect();
        let sample_nodes: HashSet<&str> = self
            .nodes
            .iter()
            .filter(|n| {
                n.subtype == NodeSubtype::ConductivityCell
                    || (!n.subtype.is_instrument()
                        && sample_incident.contains(n.id.as_str())
                        && !proc_in.contains_key(n.id.as_str())
                        && !proc_out.contains_key(n.id.as_str()))
            })
            .map(|n| n.id.as_str())
            .collect();

        // 5. Partition non-bypass, non-crossover process nodes into trains
        // Check explicit train_hint first, otherwise discover connected roots/splits automatically.
        let max_hint = self
            .nodes
            .iter()
            .filter_map(|n| n.train_hint)
            .max()
            .unwrap_or(0);

        let mut common_sources: Vec<String> = Vec::new();
        let mut common_source_inlets: Vec<(String, String)> = Vec::new();
        let mut node_train: HashMap<&str, usize> = HashMap::new();

        // Sources with zero process_in (or Tank/Vessel fed only by a ProcessInlet feeding multiple distinct trains)
        let roots: Vec<&GraphNode> = self
            .nodes
            .iter()
            .filter(|n| {
                !n.subtype.is_instrument()
                    && !n.subtype.requires_relief_connection()
                    && n.subtype != NodeSubtype::ReliefHeader
                    && n.subtype != NodeSubtype::UtilitySource
                    && !crossover_nodes.contains(n.id.as_str())
                    && !bypass_nodes.contains(n.id.as_str())
                    && !sample_nodes.contains(n.id.as_str())
                    && proc_in
                        .get(n.id.as_str())
                        .map(|v| v.iter().all(|e| e.is_crossover || e.is_bypass))
                        .unwrap_or(true)
                    && proc_out
                        .get(n.id.as_str())
                        .map(|v| v.iter().any(|e| !e.is_crossover && !e.is_bypass))
                        .unwrap_or(false)
            })
            .collect();

        if max_hint >= 1 {
            // Multiple explicit trains (0..=max_hint)
            // Any unhinted equipment/tank fanning out to >= 2 trains (even if fed by an unhinted ProcessInlet) is a common source!
            for cand in &self.nodes {
                if cand.train_hint.is_some()
                    || cand.subtype.is_instrument()
                    || cand.subtype.requires_relief_connection()
                    || matches!(
                        cand.subtype,
                        NodeSubtype::ReliefHeader
                            | NodeSubtype::UtilitySource
                            | NodeSubtype::ProcessInlet
                            | NodeSubtype::ProcessOutlet
                    )
                    || crossover_nodes.contains(cand.id.as_str())
                    || bypass_nodes.contains(cand.id.as_str())
                    || sample_nodes.contains(cand.id.as_str())
                {
                    continue;
                }
                let out_edges: Vec<&GraphEdge> = proc_out
                    .get(cand.id.as_str())
                    .map(|v| {
                        v.iter()
                            .copied()
                            .filter(|e| !e.is_crossover && !e.is_bypass)
                            .collect()
                    })
                    .unwrap_or_default();
                let target_trains: HashSet<usize> = out_edges
                    .iter()
                    .filter_map(|e| {
                        nodes_by_id
                            .get(e.to_node.as_str())
                            .and_then(|n| n.train_hint)
                    })
                    .collect();
                if target_trains.len() >= 2
                    || (out_edges.len() >= 2
                        && proc_in
                            .get(cand.id.as_str())
                            .map(|v| v.is_empty())
                            .unwrap_or(true))
                {
                    common_sources.push(cand.id.clone());
                }
            }
            // Capture ProcessInlet nodes feeding directly into a common_source
            for e in &self.edges {
                if e.domain == EdgeDomain::ProcessPipe
                    && !e.is_crossover
                    && !e.is_bypass
                    && common_sources.iter().any(|s| s == &e.to_node)
                {
                    if let Some(in_n) = nodes_by_id.get(e.from_node.as_str()) {
                        if in_n.subtype == NodeSubtype::ProcessInlet && in_n.train_hint.is_none() {
                            common_source_inlets.push((in_n.id.clone(), e.to_node.clone()));
                        }
                    }
                }
            }
            for n in &self.nodes {
                if n.subtype.is_instrument()
                    || n.subtype.requires_relief_connection()
                    || matches!(
                        n.subtype,
                        NodeSubtype::ReliefHeader | NodeSubtype::UtilitySource
                    )
                    || crossover_nodes.contains(n.id.as_str())
                    || bypass_nodes.contains(n.id.as_str())
                    || sample_nodes.contains(n.id.as_str())
                    || common_sources.iter().any(|s| s == &n.id)
                    || common_source_inlets.iter().any(|(i, _)| i == &n.id)
                {
                    continue;
                }
                if let Some(t) = n.train_hint {
                    node_train.insert(n.id.as_str(), t);
                }
            }
            // Propagate train assignment forward (and backward for single-train upstream inlets/valves)
            // along non-crossover, non-bypass process edges.
            let mut changed = true;
            while changed {
                changed = false;
                for e in &self.edges {
                    if e.domain != EdgeDomain::ProcessPipe || e.is_crossover || e.is_bypass {
                        continue;
                    }
                    if common_sources.iter().any(|s| s == &e.from_node) {
                        continue;
                    }
                    if let Some(&t) = node_train.get(e.from_node.as_str()) {
                        if !node_train.contains_key(e.to_node.as_str())
                            && !crossover_nodes.contains(e.to_node.as_str())
                            && !bypass_nodes.contains(e.to_node.as_str())
                            && !sample_nodes.contains(e.to_node.as_str())
                        {
                            node_train.insert(e.to_node.as_str(), t);
                            changed = true;
                        }
                    } else if let Some(&t) = node_train.get(e.to_node.as_str()) {
                        let from_id = e.from_node.as_str();
                        if !node_train.contains_key(from_id)
                            && !crossover_nodes.contains(from_id)
                            && !bypass_nodes.contains(from_id)
                            && !sample_nodes.contains(from_id)
                            && !common_sources.iter().any(|s| s == from_id)
                            && !common_source_inlets.iter().any(|(i, _)| i == from_id)
                        {
                            // Only propagate upstream when all downstream targets of from_id share train `t`
                            let downstream_trains: HashSet<usize> = proc_out
                                .get(from_id)
                                .map(|v| {
                                    v.iter()
                                        .filter(|pe| !pe.is_crossover && !pe.is_bypass)
                                        .filter_map(|pe| {
                                            node_train.get(pe.to_node.as_str()).copied()
                                        })
                                        .collect()
                                })
                                .unwrap_or_default();
                            if downstream_trains.len() == 1 && downstream_trains.contains(&t) {
                                node_train.insert(from_id, t);
                                changed = true;
                            }
                        }
                    }
                }
            }
        } else {
            // Automatic train detection when train_hint is omitted:
            // If a single common root splits into >= 2 branches that each contain pumps/exchangers, treat as parallel trains;
            // otherwise treat as single train (possibly with 1→N outlet manifold or recycle branch).
            let mut split_trains = false;
            if roots.len() == 1 {
                let r = roots[0];
                let out_edges: Vec<&GraphEdge> = proc_out
                    .get(r.id.as_str())
                    .map(|v| {
                        v.iter()
                            .copied()
                            .filter(|e| !e.is_crossover && !e.is_bypass)
                            .collect()
                    })
                    .unwrap_or_default();
                if out_edges.len() >= 2 && r.subtype.is_equipment() {
                    split_trains = true;
                    common_sources.push(r.id.clone());
                    for (t_idx, e) in out_edges.iter().enumerate() {
                        let mut q = VecDeque::new();
                        q.push_back(e.to_node.as_str());
                        while let Some(u) = q.pop_front() {
                            if crossover_nodes.contains(u)
                                || bypass_nodes.contains(u)
                                || node_train.contains_key(u)
                            {
                                continue;
                            }
                            node_train.insert(u, t_idx);
                            if let Some(nexts) = proc_out.get(u) {
                                for ne in nexts {
                                    if !ne.is_crossover && !ne.is_bypass {
                                        q.push_back(ne.to_node.as_str());
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if !split_trains {
                for (t_idx, r) in roots.iter().enumerate() {
                    let mut q = VecDeque::new();
                    q.push_back(r.id.as_str());
                    while let Some(u) = q.pop_front() {
                        if crossover_nodes.contains(u)
                            || bypass_nodes.contains(u)
                            || node_train.contains_key(u)
                        {
                            continue;
                        }
                        node_train.insert(u, t_idx);
                        if let Some(nexts) = proc_out.get(u) {
                            for ne in nexts {
                                if !ne.is_crossover && !ne.is_bypass {
                                    q.push_back(ne.to_node.as_str());
                                }
                            }
                        }
                    }
                }
            }
        }

        // Normalize sparse or 1-based train indices (e.g., train_hint = 1, 2) to dense 0..N
        // so we never create a phantom empty Train 0.
        let mut distinct_trains: Vec<usize> = node_train.values().copied().collect();
        distinct_trains.sort_unstable();
        distinct_trains.dedup();
        let train_remap: HashMap<usize, usize> = distinct_trains
            .iter()
            .enumerate()
            .map(|(dense_idx, &orig_idx)| (orig_idx, dense_idx))
            .collect();
        if !train_remap.is_empty() && train_remap.iter().any(|(&orig, &dense)| orig != dense) {
            for t in node_train.values_mut() {
                if let Some(&dense) = train_remap.get(t) {
                    *t = dense;
                }
            }
        }

        let train_count = if distinct_trains.is_empty() {
            1
        } else {
            distinct_trains.len()
        };

        // 6. For each train, extract topological backbone, outlet manifolds (1→N), bypass loops, sample loops, recycle branches, and instruments
        let mut trains = Vec::new();
        let mut recycle_branches = Vec::new();
        let mut has_any_manifold = false;

        for t_idx in 0..train_count {
            let train_set: HashSet<&str> = node_train
                .iter()
                .filter_map(|(&id, &t)| (t == t_idx).then_some(id))
                .collect();

            // Topological order within this train (Kahn's algorithm preserving declaration order as tie-breaker)
            let mut indeg: HashMap<&str, usize> = train_set.iter().map(|&id| (id, 0)).collect();
            for e in &self.edges {
                if e.domain == EdgeDomain::ProcessPipe
                    && !e.is_crossover
                    && !e.is_bypass
                    && train_set.contains(e.from_node.as_str())
                    && train_set.contains(e.to_node.as_str())
                {
                    *indeg.entry(e.to_node.as_str()).or_insert(0) += 1;
                }
            }
            let mut ready: Vec<&str> = self
                .nodes
                .iter()
                .map(|n| n.id.as_str())
                .filter(|id| train_set.contains(id) && indeg.get(id).copied().unwrap_or(0) == 0)
                .collect();
            let mut topo = Vec::new();
            while !ready.is_empty() {
                let u = ready.remove(0);
                topo.push(u);
                if let Some(edges) = proc_out.get(u) {
                    for e in edges {
                        if e.is_crossover || e.is_bypass {
                            continue;
                        }
                        if let Some(d) = indeg.get_mut(e.to_node.as_str()) {
                            *d = d.saturating_sub(1);
                            if *d == 0 {
                                ready.push(e.to_node.as_str());
                            }
                        }
                    }
                }
            }
            // Append any cycle residuals deterministically
            for n in &self.nodes {
                if train_set.contains(n.id.as_str()) && !topo.contains(&n.id.as_str()) {
                    topo.push(n.id.as_str());
                }
            }

            // Detect downstream fan-out (1→N outlet manifold) or recycle branch inside this train
            let mut outlet_branches = Vec::new();
            let mut manifold_node_set: HashSet<&str> = HashSet::new();
            let mut recycle_node_set: HashSet<&str> = HashSet::new();

            for &u in &topo {
                if manifold_node_set.contains(u) || recycle_node_set.contains(u) {
                    continue;
                }
                let outs: Vec<&GraphEdge> = proc_out
                    .get(u)
                    .map(|v| {
                        v.iter()
                            .copied()
                            .filter(|e| {
                                !e.is_crossover
                                    && !e.is_bypass
                                    && train_set.contains(e.to_node.as_str())
                            })
                            .collect()
                    })
                    .unwrap_or_default();

                if outs.len() >= 2 {
                    // Distinguish recycle branch (explicit branch_out / recycle label going to an outlet or back upstream)
                    // vs symmetric 1→N outlet manifold
                    let mut branch_chains: Vec<(&GraphEdge, Vec<String>, bool, Option<String>)> =
                        Vec::new();
                    for oe in &outs {
                        let mut chain = Vec::new();
                        let mut cur = oe.to_node.as_str();
                        let mut is_recycle = oe.line_number.to_ascii_uppercase().contains("RECYC")
                            || oe.line_number.to_ascii_uppercase().contains("MIN FLOW")
                            || oe.is_return_path;
                        let mut guard = 0usize;
                        let mut returns_to = None;
                        while guard < 16 {
                            guard += 1;
                            if chain.iter().any(|x| x == cur) {
                                break;
                            }
                            if let Some(cn) = nodes_by_id.get(cur) {
                                if cn.tag.to_ascii_uppercase().contains("RECYC")
                                    || cn.label.to_ascii_uppercase().contains("RECYC")
                                    || cn.label.to_ascii_uppercase().contains("MIN FLOW")
                                {
                                    is_recycle = true;
                                }
                                chain.push(cn.id.clone());
                                if cn.subtype == NodeSubtype::ProcessOutlet {
                                    break;
                                }
                            }
                            let nexts: Vec<&GraphEdge> = proc_out
                                .get(cur)
                                .map(|v| {
                                    v.iter()
                                        .copied()
                                        .filter(|e| !e.is_crossover && !e.is_bypass)
                                        .collect()
                                })
                                .unwrap_or_default();
                            if nexts.len() == 1 {
                                let nxt = nexts[0].to_node.as_str();
                                // Check if returning upstream to a node already earlier in topo
                                if let (Some(p_u), Some(p_n)) = (
                                    topo.iter().position(|&x| x == u),
                                    topo.iter().position(|&x| x == nxt),
                                ) {
                                    if p_n <= p_u {
                                        is_recycle = true;
                                        returns_to = Some(nxt.to_string());
                                        break;
                                    }
                                }
                                cur = nxt;
                            } else {
                                break;
                            }
                        }
                        if is_recycle && outs.len() == 2 && returns_to.is_some()
                            || (is_recycle
                                && outs.len() == 2
                                && !chain.iter().all(|id| {
                                    nodes_by_id
                                        .get(id.as_str())
                                        .map(|n| n.subtype == NodeSubtype::ProcessOutlet)
                                        .unwrap_or(false)
                                }))
                        {
                            // Wait: only treat as recycle if NOT all branches are symmetric outlets
                            branch_chains.push((oe, chain, true, returns_to));
                        } else {
                            branch_chains.push((oe, chain, false, None));
                        }
                    }

                    // If exactly 1 branch is flagged as recycle and the other continues main flow, extract RecycleBranch
                    let recycle_count = branch_chains.iter().filter(|(_, _, r, _)| *r).count();
                    if recycle_count == 1 && branch_chains.len() == 2 {
                        for (_, chain, is_rec, ret_target) in branch_chains {
                            if is_rec {
                                for id in &chain {
                                    if let Some(n) = nodes_by_id.get(id.as_str()) {
                                        recycle_node_set.insert(n.id.as_str());
                                    }
                                }
                                recycle_branches.push(RecycleBranch {
                                    split_from: u.to_string(),
                                    nodes: chain,
                                    return_to: ret_target,
                                });
                            }
                        }
                    } else {
                        // True 1→N outlet manifold!
                        has_any_manifold = true;
                        for (_, chain, _, _) in branch_chains {
                            for id in &chain {
                                if let Some(n) = nodes_by_id.get(id.as_str()) {
                                    manifold_node_set.insert(n.id.as_str());
                                }
                            }
                            outlet_branches.push(OutletBranch {
                                source_node: u.to_string(),
                                nodes: chain,
                            });
                        }
                    }
                }
            }

            let backbone_nodes: Vec<String> = topo
                .iter()
                .copied()
                .filter(|id| !manifold_node_set.contains(id) && !recycle_node_set.contains(id))
                .map(|id| id.to_string())
                .collect();

            // Bypass loops attached to this train
            let mut bypass_loops = Vec::new();
            for e in self
                .edges
                .iter()
                .filter(|e| e.domain == EdgeDomain::ProcessPipe && e.is_bypass)
            {
                if train_set.contains(e.from_node.as_str())
                    && bypass_nodes.contains(e.to_node.as_str())
                {
                    let mut chain = Vec::new();
                    let mut cur = e.to_node.as_str();
                    let mut rejoin = None;
                    let mut guard = 0usize;
                    while guard < 12 {
                        guard += 1;
                        chain.push(cur.to_string());
                        if let Some(next_e) = proc_out
                            .get(cur)
                            .and_then(|v| v.iter().find(|ne| ne.is_bypass))
                        {
                            if bypass_nodes.contains(next_e.to_node.as_str()) {
                                cur = next_e.to_node.as_str();
                            } else {
                                rejoin = Some(next_e.to_node.clone());
                                break;
                            }
                        } else {
                            break;
                        }
                    }
                    if let Some(rj) = rejoin {
                        bypass_loops.push(BypassLoop {
                            train_index: t_idx,
                            split_from: e.from_node.clone(),
                            rejoin_to: rj,
                            nodes: chain,
                        });
                    }
                }
            }

            // Sample branches attached to this train
            let mut sample_branches = Vec::new();
            for e in self
                .edges
                .iter()
                .filter(|e| e.domain == EdgeDomain::SampleLine)
            {
                if train_set.contains(e.from_node.as_str()) {
                    let mut chain = Vec::new();
                    let mut cur = e.to_node.as_str();
                    let mut rejoin = None;
                    let mut rejoin_edge: Option<&GraphEdge> = None;
                    let mut guard = 0usize;
                    while guard < 8 {
                        guard += 1;
                        if train_set.contains(cur) {
                            rejoin = Some(cur.to_string());
                            break;
                        }
                        chain.push(cur.to_string());
                        if let Some(ne) = sample_out.get(cur).and_then(|v| v.first()) {
                            rejoin_edge = Some(ne);
                            cur = ne.to_node.as_str();
                        } else {
                            break;
                        }
                    }
                    let return_anchor_edge = rejoin_edge
                        .and_then(|re| re.anchor_edge.clone())
                        .or_else(|| {
                            rejoin.as_deref().and_then(|rj| {
                                proc_out
                                    .get(rj)
                                    .and_then(|v| {
                                        v.iter().find(|pe| !pe.is_crossover && !pe.is_bypass)
                                    })
                                    .map(|pe| (rj.to_string(), pe.to_node.clone()))
                            })
                        });
                    let rejoin_downstream = rejoin_edge
                        .map(|re| {
                            re.anchor_edge.is_some()
                                || re.to_port.to_ascii_lowercase().contains("return")
                                || re.to_port.to_ascii_lowercase().contains("downstream")
                                || re.to_port.to_ascii_lowercase().contains("out")
                                || nodes_by_id
                                    .get(re.to_node.as_str())
                                    .map(|n| n.subtype == NodeSubtype::CheckValve)
                                    .unwrap_or(false)
                        })
                        .unwrap_or(false);
                    sample_branches.push(SampleBranch {
                        train_index: t_idx,
                        source_node: e.from_node.clone(),
                        rejoin_node: rejoin,
                        rejoin_downstream,
                        return_anchor_edge,
                        nodes: chain,
                    });
                }
            }

            // Instruments belonging to this train (by train_hint or connected via ControlSignal to a node on this train)
            let mut train_all_ids: HashSet<&str> = train_set.clone();
            for bl in &bypass_loops {
                for id in &bl.nodes {
                    if let Some(n) = nodes_by_id.get(id.as_str()) {
                        train_all_ids.insert(n.id.as_str());
                    }
                }
            }
            for sb in &sample_branches {
                for id in &sb.nodes {
                    if let Some(n) = nodes_by_id.get(id.as_str()) {
                        train_all_ids.insert(n.id.as_str());
                    }
                }
            }
            for rb in &recycle_branches {
                if train_set.contains(rb.split_from.as_str()) {
                    for id in &rb.nodes {
                        if let Some(n) = nodes_by_id.get(id.as_str()) {
                            train_all_ids.insert(n.id.as_str());
                        }
                    }
                }
            }

            let mut instruments = Vec::new();
            for n in self.nodes.iter().filter(|n| n.subtype.is_instrument()) {
                let mapped_hint = n
                    .train_hint
                    .map(|h| train_remap.get(&h).copied().unwrap_or(h));
                let matches_hint = mapped_hint == Some(t_idx);
                let matches_signal = n.train_hint.is_none()
                    && self.edges.iter().any(|e| {
                        e.domain == EdgeDomain::ControlSignal
                            && ((e.from_node == n.id && train_all_ids.contains(e.to_node.as_str()))
                                || (e.to_node == n.id
                                    && train_all_ids.contains(e.from_node.as_str())))
                    });
                if matches_hint || matches_signal {
                    instruments.push(n.id.clone());
                }
            }

            // Dynamic train title derived strictly from actual equipment/control functions on this train
            let has_pump = backbone_nodes.iter().any(|id| {
                nodes_by_id
                    .get(id.as_str())
                    .map(|n| n.subtype == NodeSubtype::CentrifugalPump)
                    .unwrap_or(false)
            });
            let has_compressor = backbone_nodes.iter().any(|id| {
                nodes_by_id
                    .get(id.as_str())
                    .map(|n| n.subtype == NodeSubtype::Compressor)
                    .unwrap_or(false)
            });
            let has_hx = backbone_nodes.iter().any(|id| {
                nodes_by_id
                    .get(id.as_str())
                    .map(|n| n.subtype == NodeSubtype::HeatExchanger)
                    .unwrap_or(false)
            }) || bypass_loops.iter().any(|bl| {
                bl.nodes.iter().any(|id| {
                    nodes_by_id
                        .get(id.as_str())
                        .map(|n| n.subtype == NodeSubtype::HeatExchanger)
                        .unwrap_or(false)
                })
            });
            let has_meter = backbone_nodes.iter().any(|id| {
                nodes_by_id
                    .get(id.as_str())
                    .map(|n| matches!(n.subtype, NodeSubtype::OrificePlate | NodeSubtype::Venturi))
                    .unwrap_or(false)
            });
            let has_control_valve = backbone_nodes.iter().any(|id| {
                nodes_by_id
                    .get(id.as_str())
                    .map(|n| n.subtype == NodeSubtype::Aov)
                    .unwrap_or(false)
            });
            let has_vessel = backbone_nodes.iter().any(|id| {
                nodes_by_id
                    .get(id.as_str())
                    .map(|n| {
                        matches!(
                            n.subtype,
                            NodeSubtype::Tank
                                | NodeSubtype::VerticalVessel
                                | NodeSubtype::HorizontalVessel
                        )
                    })
                    .unwrap_or(false)
            });
            let has_analyzer = !sample_branches.is_empty();

            let mut fn_parts = Vec::new();
            if has_pump {
                fn_parts.push("PUMPING");
            }
            if has_compressor {
                fn_parts.push("COMPRESSION");
            }
            if has_meter {
                fn_parts.push("METERING");
            }
            if has_hx {
                fn_parts.push("HEAT EXCHANGE");
            } else if has_control_valve {
                fn_parts.push("FLOW CONTROL");
            }
            if has_vessel {
                fn_parts.push("STORAGE");
            }
            if has_analyzer {
                fn_parts.push("ANALYSIS");
            }
            if !outlet_branches.is_empty() {
                fn_parts.push("DISTRIBUTION");
            }
            if fn_parts.is_empty() {
                fn_parts.push("PROCESS LINE");
            }
            let title = if train_count > 1 {
                format!("TRAIN {} — {}", t_idx + 1, fn_parts.join(" · "))
            } else {
                format!("PROCESS TRAIN — {}", fn_parts.join(" · "))
            };

            trains.push(TrainLane {
                train_index: t_idx,
                title,
                backbone_nodes,
                outlet_branches,
                bypass_loops,
                sample_branches,
                instruments,
            });
        }

        // Ensure NO instrument in ProcessGraph is silently dropped (e.g., instruments attached to
        // common_sources, crossover valves, relief devices, or unattached instruments).
        if !trains.is_empty() {
            let mut assigned_insts: HashSet<String> = trains
                .iter()
                .flat_map(|tr| tr.instruments.iter().cloned())
                .collect();
            for n in self.nodes.iter().filter(|n| n.subtype.is_instrument()) {
                if assigned_insts.contains(&n.id) {
                    continue;
                }
                // Try to infer a train from relief_branches or crossover connections; default to train 0.
                let mut target_train = 0usize;
                if let Some(sig) = self.edges.iter().find(|e| {
                    e.domain == EdgeDomain::ControlSignal
                        && (e.from_node == n.id || e.to_node == n.id)
                }) {
                    let peer = if sig.from_node == n.id {
                        sig.to_node.as_str()
                    } else {
                        sig.from_node.as_str()
                    };
                    if let Some(rb) = relief_branches
                        .iter()
                        .find(|rb| rb.source_node == peer || rb.devices.iter().any(|d| d == peer))
                    {
                        if let Some(&t) = node_train.get(rb.source_node.as_str()) {
                            if t < trains.len() {
                                target_train = t;
                            }
                        }
                    } else if let Some(&t) = node_train.get(peer) {
                        if t < trains.len() {
                            target_train = t;
                        }
                    }
                }
                trains[target_train].instruments.push(n.id.clone());
                assigned_insts.insert(n.id.clone());
            }
        }

        // 7. Build CrossoverLinks for every crossover valve or direct crossover edge
        let mut crossovers = Vec::new();
        let next_backbone_edge = |node_id: &str| -> Option<(String, String)> {
            proc_out
                .get(node_id)
                .and_then(|v| v.iter().find(|pe| !pe.is_crossover && !pe.is_bypass))
                .map(|pe| (node_id.to_string(), pe.to_node.clone()))
        };
        for &cv_id in &crossover_nodes {
            let in_e = proc_in
                .get(cv_id)
                .and_then(|v| v.iter().find(|e| e.is_crossover));
            let out_e = proc_out
                .get(cv_id)
                .and_then(|v| v.iter().find(|e| e.is_crossover));
            if let (Some(ie), Some(oe)) = (in_e, out_e) {
                let ta = node_train.get(ie.from_node.as_str()).copied().unwrap_or(0);
                let tb = node_train
                    .get(oe.to_node.as_str())
                    .copied()
                    .unwrap_or(ta + 1);
                crossovers.push(CrossoverLink {
                    edge_ids: vec![ie.id.clone(), oe.id.clone()],
                    valve_node: Some(cv_id.to_string()),
                    train_a: ta,
                    anchor_a: ie.from_node.clone(),
                    train_b: tb,
                    anchor_b: oe.to_node.clone(),
                    anchor_edge_a: ie
                        .anchor_edge
                        .clone()
                        .or_else(|| next_backbone_edge(&ie.from_node)),
                    anchor_edge_b: oe
                        .anchor_edge
                        .clone()
                        .or_else(|| next_backbone_edge(&oe.to_node)),
                });
            }
        }
        // Direct crossover edges without intermediate valve
        for e in self
            .edges
            .iter()
            .filter(|e| e.domain == EdgeDomain::ProcessPipe && e.is_crossover)
        {
            if !crossover_nodes.contains(e.from_node.as_str())
                && !crossover_nodes.contains(e.to_node.as_str())
            {
                let ta = node_train.get(e.from_node.as_str()).copied().unwrap_or(0);
                let tb = node_train
                    .get(e.to_node.as_str())
                    .copied()
                    .unwrap_or(ta + 1);
                crossovers.push(CrossoverLink {
                    edge_ids: vec![e.id.clone()],
                    valve_node: None,
                    train_a: ta,
                    anchor_a: e.from_node.clone(),
                    train_b: tb,
                    anchor_b: e.to_node.clone(),
                    anchor_edge_a: e
                        .anchor_edge
                        .clone()
                        .or_else(|| next_backbone_edge(&e.from_node)),
                    anchor_edge_b: next_backbone_edge(&e.to_node),
                });
            }
        }

        let kind = if train_count >= 2 {
            TopologyKind::ParallelTrains
        } else if !recycle_branches.is_empty() {
            TopologyKind::SingleTrainWithRecycle
        } else if has_any_manifold {
            TopologyKind::BranchingManifold
        } else {
            TopologyKind::SingleTrain
        };

        TopologyAnalysis {
            kind,
            common_sources,
            common_source_inlets,
            trains,
            crossovers,
            relief_branches,
            relief_headers,
            recycle_branches,
            utilities,
        }
    }
}
