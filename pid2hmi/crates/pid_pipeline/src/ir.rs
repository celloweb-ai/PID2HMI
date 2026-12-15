//! Intermediate Representation (`HmiModel` / `PidGraph`) for the 6-stage P&ID → Experion PKS 4K pipeline.
//!
//! Represents the semantic process graph independently from raw PDF vector primitives,
//! filtering out CAD clutter (grid borders, flanges, local 0.75" drains, tie-points, approval stamps)
//! while enforcing strict engineering honesty: never fabricating safety classifications (PSD/ESD),
//! valve fail modes (FC/FO/FL), PSV setpoints, or process hydraulic attachments.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Indicates whether the process connectivity in `HmiModel` has been explicitly confirmed by
/// human engineering review, remains unverified, was partially extracted (missing tiles), or
/// was heuristically inferred offline from flat tags.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TopologyConfidence {
    /// Default safe state: model has NOT been explicitly verified/approved by engineering review.
    #[default]
    Unverified,
    /// Explicitly confirmed by human engineering review (invalidated automatically upon material edits).
    Confirmed,
    /// Partial VLM extraction where one or more tiles failed (incomplete coverage).
    Partial,
    /// Heuristically synthesized offline from a flat tag list/coordinates without vector graph recovery.
    Inferred,
}

/// Origin of the topology represented in an `HmiModel`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TopologySource {
    #[default]
    Unknown,
    ImportedJson,
    VlmExtraction,
    OfflineHeuristic,
    ManualConstruction,
    SyntheticReference,
}

/// Extraction coverage metadata kept strictly separate from human engineering confirmation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ExtractionCoverage {
    #[default]
    Unknown,
    Complete {
        tiles_ok: usize,
        tiles_expected: usize,
    },
    Partial {
        tiles_ok: usize,
        tiles_expected: usize,
        #[serde(default)]
        failed_tiles: Vec<String>,
    },
    OfflineFlat,
}

/// Multi-dimensional verification metadata for process topology — prevents collapsing extraction
/// coverage, conflicts, structural checks, and human review into a single boolean.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct TopologyVerification {
    #[serde(default)]
    pub source: TopologySource,
    #[serde(default)]
    pub extraction_coverage: ExtractionCoverage,
    #[serde(default)]
    pub conflict_count: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conflicts: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub structural_validation_passed: Option<bool>,
    #[serde(default)]
    pub human_reviewed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reviewed_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub invalidated_reason: Option<String>,
}

/// Non-mutually-exclusive instrumentation/safety function roles (an element can hold multiple roles,
/// e.g. both `ProcessControl` + `Alarm`, or `Alarm` + `Psd`). Never infers SIL/SIF/voting/certification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SafetyFunction {
    Unknown,
    ProcessControl,
    Alarm,
    Psd,
    Esd,
    Fgs,
    Relief,
}

/// Provenance of a safety classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SafetyProvenance {
    #[default]
    Unknown,
    SourceDocument,
    ImportedExplicitField,
    ManualReview,
    HeuristicSuggestionPending,
    LegacyBooleanMigration,
}

/// Confirmation state of a safety classification. Only `Confirmed` may render definitive safety badges.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SafetyConfirmation {
    #[default]
    Unverified,
    Confirmed,
    SuggestedPending,
    Rejected,
}

/// Typed safety classification separating explicit/confirmed functions from pending heuristic
/// suggestions and preserving provenance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct SafetyClassification {
    /// Confirmed or explicitly imported functional roles (multi-valued, not mutually exclusive).
    #[serde(default)]
    pub functions: Vec<SafetyFunction>,
    /// Optional heuristic or migrated suggestion awaiting human confirmation.
    /// NEVER produces a definitive PSD/ESD badge while unconfirmed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggested_function: Option<SafetyFunction>,
    #[serde(default)]
    pub provenance: SafetyProvenance,
    #[serde(default)]
    pub confirmation: SafetyConfirmation,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl SafetyClassification {
    pub fn unknown() -> Self {
        Self::default()
    }

    pub fn confirmed(mut functions: Vec<SafetyFunction>, provenance: SafetyProvenance) -> Self {
        functions.retain(|f| *f != SafetyFunction::Unknown);
        functions.sort();
        functions.dedup();
        Self {
            functions,
            suggested_function: None,
            provenance,
            confirmation: SafetyConfirmation::Confirmed,
            note: None,
        }
    }

    pub fn suggested(func: SafetyFunction, note: Option<String>) -> Self {
        Self {
            functions: Vec::new(),
            suggested_function: Some(func),
            provenance: SafetyProvenance::HeuristicSuggestionPending,
            confirmation: SafetyConfirmation::SuggestedPending,
            note,
        }
    }

    /// Maps legacy `is_psd: bool` payloads without inventing confirmation certainty:
    /// legacy `true` is preserved as `LegacyBooleanMigration` + `SuggestedPending`.
    pub fn from_legacy_bool(legacy_is_psd: bool) -> Self {
        if legacy_is_psd {
            Self {
                functions: Vec::new(),
                suggested_function: Some(SafetyFunction::Psd),
                provenance: SafetyProvenance::LegacyBooleanMigration,
                confirmation: SafetyConfirmation::SuggestedPending,
                note: Some(
                    "Migrado de is_psd=true legado; aguardando confirmação explícita de engenharia"
                        .to_string(),
                ),
            }
        } else {
            Self::unknown()
        }
    }

    pub fn resolve(explicit: Option<&Self>, legacy_is_psd: bool) -> Self {
        match explicit {
            Some(s) => s.clone(),
            None => Self::from_legacy_bool(legacy_is_psd),
        }
    }

    pub fn is_confirmed_psd(&self) -> bool {
        self.confirmation == SafetyConfirmation::Confirmed
            && self.functions.contains(&SafetyFunction::Psd)
    }

    pub fn is_confirmed_esd(&self) -> bool {
        self.confirmation == SafetyConfirmation::Confirmed
            && self.functions.contains(&SafetyFunction::Esd)
    }

    pub fn is_confirmed_fgs(&self) -> bool {
        self.confirmation == SafetyConfirmation::Confirmed
            && self.functions.contains(&SafetyFunction::Fgs)
    }

    pub fn is_confirmed_shutdown(&self) -> bool {
        self.is_confirmed_psd() || self.is_confirmed_esd()
    }

    /// Returns a definitive static badge label ONLY for explicitly confirmed safety functions.
    /// Pending heuristic suggestions (`SuggestedPending`), `Unverified`, and `Rejected` ALWAYS return `None`.
    pub fn confirmed_badge_label(&self) -> Option<&'static str> {
        if self.confirmation != SafetyConfirmation::Confirmed {
            return None;
        }
        if self.functions.contains(&SafetyFunction::Esd) {
            Some("ESD")
        } else if self.functions.contains(&SafetyFunction::Psd) {
            Some("PSD")
        } else if self.functions.contains(&SafetyFunction::Fgs) {
            Some("FGS")
        } else {
            None
        }
    }

    /// Returns the full combined confirmed safety badge text in strict hierarchy order
    /// (`ESD`, `PSD`, `FGS`), e.g. `"ESD"`, `"PSD"`, `"FGS"`, `"ESD/PSD"`, or `None` when
    /// unconfirmed or lacking a shutdown/F&G safety function.
    pub fn confirmed_badge_text(&self) -> Option<String> {
        if self.confirmation != SafetyConfirmation::Confirmed {
            return None;
        }
        let mut parts = Vec::with_capacity(3);
        if self.functions.contains(&SafetyFunction::Esd) {
            parts.push("ESD");
        }
        if self.functions.contains(&SafetyFunction::Psd) {
            parts.push("PSD");
        }
        if self.functions.contains(&SafetyFunction::Fgs) {
            parts.push("FGS");
        }
        (!parts.is_empty()).then(|| parts.join("/"))
    }

    /// Returns the highest-severity confirmed signal safety tier for dashed interlock routing.
    /// Unconfirmed suggestions ALWAYS resolve to `SignalSafetyKind::Normal`.
    pub fn signal_safety_kind(&self) -> SignalSafetyKind {
        if self.confirmation != SafetyConfirmation::Confirmed {
            return SignalSafetyKind::Normal;
        }
        if self.functions.contains(&SafetyFunction::Esd) {
            SignalSafetyKind::Esd
        } else if self.functions.contains(&SafetyFunction::Psd) {
            SignalSafetyKind::Psd
        } else if self.functions.contains(&SafetyFunction::Fgs) {
            SignalSafetyKind::Fgs
        } else {
            SignalSafetyKind::Normal
        }
    }

    pub fn confirm_suggestion(&mut self, note: Option<String>) {
        if let Some(func) = self.suggested_function.take() {
            if func != SafetyFunction::Unknown && !self.functions.contains(&func) {
                self.functions.push(func);
                self.functions.sort();
            }
        }
        self.confirmation = SafetyConfirmation::Confirmed;
        self.provenance = SafetyProvenance::ManualReview;
        if note.is_some() {
            self.note = note;
        }
    }

    pub fn reject_suggestion(&mut self, note: Option<String>) {
        self.suggested_function = None;
        self.functions.retain(|f| {
            !matches!(
                f,
                SafetyFunction::Psd | SafetyFunction::Esd | SafetyFunction::Fgs
            )
        });
        self.confirmation = SafetyConfirmation::Rejected;
        self.provenance = SafetyProvenance::ManualReview;
        if note.is_some() {
            self.note = note;
        }
    }

    pub fn clear_manual(&mut self) {
        self.functions.clear();
        self.suggested_function = None;
        self.confirmation = SafetyConfirmation::Unverified;
        self.provenance = SafetyProvenance::ManualReview;
        self.note = None;
    }

    /// Parses a concise CSV/UI safety classification code (e.g. `"psd"`, `"esd"`, `"alarm+psd"`,
    /// `"process_control"`, `"unknown"`) with explicit provenance.
    pub fn parse_explicit_code(raw: &str, provenance: SafetyProvenance) -> Result<Self, String> {
        let trimmed = raw.trim();
        if trimmed.is_empty()
            || trimmed.eq_ignore_ascii_case("unknown")
            || trimmed.eq_ignore_ascii_case("desconhecido")
        {
            return Ok(Self {
                functions: Vec::new(),
                suggested_function: None,
                provenance,
                confirmation: SafetyConfirmation::Unverified,
                note: None,
            });
        }
        let mut funcs = Vec::new();
        for part in trimmed.split(['+', ',', '|', ';']) {
            let p = part.trim().to_ascii_lowercase();
            if p.is_empty() {
                continue;
            }
            let f = match p.as_str() {
                "process" | "process_control" | "control" | "controle" | "bpcs" => {
                    SafetyFunction::ProcessControl
                }
                "alarm" | "alarme" => SafetyFunction::Alarm,
                "psd" => SafetyFunction::Psd,
                "esd" => SafetyFunction::Esd,
                "fgs" => SafetyFunction::Fgs,
                "relief" | "alivio" | "alívio" => SafetyFunction::Relief,
                "unknown" | "desconhecido" => SafetyFunction::Unknown,
                other => {
                    return Err(format!(
                        "Classificação de segurança desconhecida: '{other}' (use unknown, process_control, alarm, psd, esd, fgs, relief)"
                    ));
                }
            };
            if f != SafetyFunction::Unknown && !funcs.contains(&f) {
                funcs.push(f);
            }
        }
        if funcs.is_empty() {
            return Ok(Self {
                functions: Vec::new(),
                suggested_function: None,
                provenance,
                confirmation: SafetyConfirmation::Unverified,
                note: None,
            });
        }
        Ok(Self::confirmed(funcs, provenance))
    }
}

/// Non-confirming heuristic safety suggestion from explicit shutdown keywords or dedicated shutdown
/// actuator tags. NEVER confirms PSD/ESD and NEVER triggers on bare `HH`/`LL` alarms or `XV`/`ZS`/`ZSC`/`ZSO`.
pub fn suggest_safety_heuristic(
    tag_prefix: &str,
    description: &str,
    layer: &str,
) -> SafetyClassification {
    let pref = tag_prefix.trim().to_ascii_uppercase();
    let desc_up = description.to_ascii_uppercase();
    let layer_up = layer.to_ascii_uppercase();

    if pref == "ESDV"
        || pref == "ESV"
        || pref.starts_with("ESD")
        || desc_up.contains("ESD")
        || layer_up.contains("ESD")
    {
        return SafetyClassification::suggested(
            SafetyFunction::Esd,
            Some("Sugestão heurística pendente (texto/tag ESD — requer confirmação humana)".into()),
        );
    }
    if pref == "SDV"
        || pref == "SSV"
        || pref == "BDV"
        || pref.starts_with("PSD")
        || pref.starts_with("SIS")
        || desc_up.contains("PSD")
        || desc_up.contains("SIS")
        || desc_up.contains("SHUTDOWN")
        || layer_up.contains("PSD")
        || layer_up.contains("SIS")
    {
        return SafetyClassification::suggested(
            SafetyFunction::Psd,
            Some(
                "Sugestão heurística pendente (texto/tag PSD/SIS — requer confirmação humana)"
                    .into(),
            ),
        );
    }
    if matches!(
        pref.as_str(),
        "FD" | "GD" | "GDI" | "GDIT" | "SD" | "SDI" | "HD" | "HDI" | "GAHH" | "GSHH"
    ) || pref.starts_with("FGS")
        || desc_up.contains("FGS")
        || desc_up.contains("F&G")
        || desc_up.contains("FIRE & GAS")
        || desc_up.contains("FIRE AND GAS")
        || layer_up.contains("FGS")
        || layer_up.contains("F&G")
    {
        return SafetyClassification::suggested(
            SafetyFunction::Fgs,
            Some("Sugestão heurística pendente (texto/tag F&G — requer confirmação humana)".into()),
        );
    }
    SafetyClassification::unknown()
}

/// Signal-line safety tier for visually differentiating normal BPCS control signals
/// from confirmed `FGS`, `PSD`, and `ESD` safety interlock signals on Experion static diagrams.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SignalSafetyKind {
    #[default]
    Normal,
    Fgs,
    Psd,
    Esd,
}

impl SignalSafetyKind {
    /// Returns the higher-severity signal tier (`Esd > Psd > Fgs > Normal`).
    pub fn merge(self, other: Self) -> Self {
        if self >= other {
            self
        } else {
            other
        }
    }

    pub fn is_shutdown(self) -> bool {
        matches!(self, Self::Psd | Self::Esd)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Fgs => "fgs",
            Self::Psd => "psd",
            Self::Esd => "esd",
        }
    }
}

/// Typed valve fail mode preserving `Unknown` / not-specified instead of fabricating `FC`/`FO`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FailMode {
    #[default]
    Unknown,
    FailClose,
    FailOpen,
    FailLast,
    FailAsIs,
    Custom(String),
}

impl FailMode {
    pub fn parse_explicit(raw: &str) -> Self {
        let up = raw.trim().to_ascii_uppercase();
        if up.is_empty()
            || matches!(
                up.as_str(),
                "UNKNOWN" | "NOT_SPECIFIED" | "N/S" | "N/A" | "TBD" | "-" | "NONE"
            )
        {
            return Self::Unknown;
        }
        match up.as_str() {
            "FC" | "FAIL CLOSE" | "FAIL-CLOSE" | "FAIL_CLOSE" | "FAIL CLOSED" => Self::FailClose,
            "FO" | "FAIL OPEN" | "FAIL-OPEN" | "FAIL_OPEN" => Self::FailOpen,
            "FL" | "FAIL LAST" | "FAIL-LAST" | "FAIL_LAST" => Self::FailLast,
            "FAI" | "FAIL AS IS" | "FAIL-AS-IS" | "FAIL_AS_IS" | "FAIL IN PLACE" => Self::FailAsIs,
            _ => Self::Custom(raw.trim().to_string()),
        }
    }

    pub fn short_code(&self) -> &str {
        match self {
            Self::Unknown => "",
            Self::FailClose => "FC",
            Self::FailOpen => "FO",
            Self::FailLast => "FL",
            Self::FailAsIs => "FAI",
            Self::Custom(s) => s.as_str(),
        }
    }

    pub fn is_known(&self) -> bool {
        !matches!(self, Self::Unknown)
    }
}

/// Structured pressure setting separating numeric setpoint value, engineering unit, and
/// unparsed legacy text (prevents bare units like `"barg"` or text like `"RELIEF"` from
/// being rendered as confirmed PSV setpoints or Rupture Disc burst pressures).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct PressureSetting {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<f64>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub unit: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legacy_raw: Option<String>,
}

const KNOWN_PRESSURE_UNITS: &[&str] = &[
    "BAR", "BARA", "BARG", "BAR(A)", "BAR(G)", "BAR A", "BAR G", "MBAR", "KPA", "KPAG", "KPAA",
    "MPA", "MPAG", "PSI", "PSIG", "PSIA", "MMWC", "MMH2O", "KGF/CM2", "KGF/CM2G", "ATM", "PA",
];

fn is_bare_pressure_unit(s: &str) -> bool {
    let up = s.trim().to_ascii_uppercase();
    KNOWN_PRESSURE_UNITS.contains(&up.as_str())
}

impl PressureSetting {
    pub fn from_value_and_unit(value: f64, unit: impl Into<String>) -> Option<Self> {
        if !value.is_finite() {
            return None;
        }
        Some(Self {
            value: Some(value),
            unit: unit.into().trim().to_string(),
            legacy_raw: None,
        })
    }

    pub fn from_unit_only(unit: impl Into<String>) -> Self {
        Self {
            value: None,
            unit: unit.into().trim().to_string(),
            legacy_raw: None,
        }
    }

    /// Parses an explicit setpoint string (e.g. `"25.0 barg"` → `value: Some(25.0), unit: "barg"`).
    /// Bare units (`"barg"`) yield `value: None, unit: "barg"`. Invalid legacy text (`"RELIEF"`,
    /// `"TBD"`, `"N/S"`) is preserved in `legacy_raw` with `value: None` and never treated as a number.
    pub fn parse_explicit(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return None;
        }
        if is_bare_pressure_unit(trimmed) {
            return Some(Self::from_unit_only(trimmed));
        }
        // Case-insensitive strip of explicit SET / BURST prefixes (with optional `:`)
        let mut cleaned = trimmed;
        for kw in ["SET", "BURST"] {
            if cleaned
                .get(..kw.len())
                .is_some_and(|prefix| prefix.eq_ignore_ascii_case(kw))
            {
                let rest = &cleaned[kw.len()..];
                if rest.starts_with(':') || rest.starts_with(char::is_whitespace) {
                    cleaned = rest.trim_start_matches(':').trim();
                    break;
                }
            }
        }
        if is_bare_pressure_unit(cleaned) {
            return Some(Self::from_unit_only(cleaned));
        }

        // Split leading numeric token (supports integer/decimal with `.` or `,` and thousands `,`)
        let num_end = cleaned
            .char_indices()
            .take_while(|(i, c)| {
                c.is_ascii_digit()
                    || *c == '.'
                    || *c == ','
                    || (*i == 0 && (*c == '+' || *c == '-'))
            })
            .last()
            .map(|(i, c)| i + c.len_utf8())
            .unwrap_or(0);

        if num_end > 0 {
            let raw_num = &cleaned[..num_end];
            let num_str = if raw_num.contains(',') && raw_num.contains('.') {
                let last_comma = raw_num.rfind(',').unwrap_or(0);
                let last_dot = raw_num.rfind('.').unwrap_or(0);
                if last_dot > last_comma {
                    raw_num.replace(',', "")
                } else {
                    raw_num.replace('.', "").replace(',', ".")
                }
            } else if raw_num.contains(',') {
                let unsigned = raw_num.trim_start_matches(['+', '-']);
                let parts: Vec<&str> = unsigned.split(',').collect();
                let is_thousands = parts.len() >= 2
                    && !parts[0].is_empty()
                    && parts[0].len() <= 3
                    && parts[0].bytes().all(|b| b.is_ascii_digit())
                    && parts[1..]
                        .iter()
                        .all(|p| p.len() == 3 && p.bytes().all(|b| b.is_ascii_digit()));
                if is_thousands {
                    raw_num.replace(',', "")
                } else {
                    raw_num.replace(',', ".")
                }
            } else {
                raw_num.to_string()
            };
            let unit_part = cleaned[num_end..].trim();
            if let Ok(v) = num_str.parse::<f64>() {
                if v.is_finite() {
                    return Some(Self {
                        value: Some(v),
                        unit: unit_part.to_string(),
                        legacy_raw: None,
                    });
                }
            }
        }

        Some(Self {
            value: None,
            unit: String::new(),
            legacy_raw: Some(trimmed.to_string()),
        })
    }

    /// Formats a confirmed numeric pressure value + unit (e.g. `"25 barg"` or `"25.5 barg"`).
    /// Returns `None` when no numeric setpoint was provided.
    pub fn formatted_value(&self) -> Option<String> {
        let v = self.value.filter(|v| v.is_finite())?;
        let num_s = if (v - v.round()).abs() < 1e-6 && v.abs() < 1e15 {
            format!("{}", v.round() as i64)
        } else {
            let s = format!("{v:.3}");
            s.trim_end_matches('0').trim_end_matches('.').to_string()
        };
        if self.unit.trim().is_empty() {
            Some(num_s)
        } else {
            Some(format!("{num_s} {}", self.unit.trim()))
        }
    }
}

/// Typed alarm limit matching `pid_tags::AlarmLimit` so numeric setpoints vs `Configured` (`X`)
/// vs unset are preserved end-to-end across semantic model and overlay manifest.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value")]
pub enum StructuredAlarmLimit {
    Value(f64),
    Configured,
}

/// Full alarm contract preserving LL/L/H/HH levels, numeric setpoints vs configured-without-setpoint,
/// unit, and provenance — strictly separate from `SafetyClassification` (PSD/ESD).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct StructuredAlarmLimits {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ll: Option<StructuredAlarmLimit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub l: Option<StructuredAlarmLimit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub h: Option<StructuredAlarmLimit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hh: Option<StructuredAlarmLimit>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub unit: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub origin: String,
}

impl StructuredAlarmLimits {
    pub fn has_any(&self) -> bool {
        self.ll.is_some() || self.l.is_some() || self.h.is_some() || self.hh.is_some()
    }

    /// Returns a description of the first ordering inconsistency among the NUMERIC limits present
    /// (`LL < L < H < HH`, strictly), or `None` when consistent. `Configured` levels without a
    /// numeric value are not compared (their setpoint is unknown, never invented).
    pub fn ordering_violation(&self) -> Option<String> {
        let numeric: Vec<(&str, f64)> = [
            ("LL", &self.ll),
            ("L", &self.l),
            ("H", &self.h),
            ("HH", &self.hh),
        ]
        .into_iter()
        .filter_map(|(lvl, v)| match v {
            Some(StructuredAlarmLimit::Value(x)) => Some((lvl, *x)),
            _ => None,
        })
        .collect();
        for (lvl, x) in &numeric {
            if !x.is_finite() {
                return Some(format!("{lvl} limit is not a finite number"));
            }
        }
        numeric.windows(2).find_map(|w| {
            let ((a, va), (b, vb)) = (w[0], w[1]);
            (va >= vb).then(|| format!("{a} ({va}) must be strictly below {b} ({vb})"))
        })
    }

    pub fn to_isa_codes(&self, tag: &str) -> Vec<String> {
        let pfx = Self::isa_alarm_prefix(tag);
        let mut out = Vec::new();
        for (present, level) in [
            (self.ll.is_some(), "LL"),
            (self.l.is_some(), "L"),
            (self.h.is_some(), "H"),
            (self.hh.is_some(), "HH"),
        ] {
            if present {
                out.push(if pfx.is_empty() {
                    level.to_string()
                } else {
                    format!("{pfx}{level}")
                });
            }
        }
        out
    }

    pub fn isa_alarm_prefix(tag: &str) -> &'static str {
        let (_, letters, _) = extract_isa_parts(tag);
        if letters.starts_with("PD") || letters.starts_with("DP") {
            "PDA"
        } else if letters.starts_with("FD") {
            "FDA"
        } else if letters.starts_with("TD") {
            "TDA"
        } else if letters.starts_with("LD") {
            "LDA"
        } else {
            match letters.chars().next() {
                Some('P') => "PA",
                Some('T') => "TA",
                Some('L') => "LA",
                Some('F') => "FA",
                Some('V') => "VA",
                Some('A') => "AA",
                Some('S') => "SA",
                Some('Z') => "ZA",
                Some('X') => "XA",
                Some('U') => "UA",
                Some('G') => "GA",
                Some('W') => "WA",
                Some('E') => "EA",
                Some('I') => "IA",
                Some('J') => "JA",
                Some('Q') => "QA",
                Some('C') => "CA",
                Some('D') => "DA",
                _ => "",
            }
        }
    }

    fn format_compact_number(v: f64) -> String {
        if (v - v.round()).abs() < 1e-6 && v.abs() < 1e9 {
            format!("{}", v.round() as i64)
        } else {
            let s = format!("{v:.3}");
            s.trim_end_matches('0').trim_end_matches('.').to_string()
        }
    }

    /// Formats alarm levels with ISA variable prefix and numeric setpoints when present
    /// (e.g. `"PALL:1.5/PAL:3/PAH:12/PAHH:15"`), or bare ISA codes (`"PALL/PAHH"`) when
    /// levels are only `Configured` without numeric values.
    pub fn format_display_line(&self, tag: &str) -> String {
        let pfx = Self::isa_alarm_prefix(tag);
        self.format_line_with_prefix(pfx)
    }

    /// Compact level-only display format (`"LL:1.5/L:3/H:12/HH:15"` or `"LL/HH"`) used when
    /// card width is too narrow for full ISA-prefixed numeric setpoints without clipping.
    pub fn format_compact_line(&self) -> String {
        self.format_line_with_prefix("")
    }

    fn format_line_with_prefix(&self, pfx: &str) -> String {
        let mut parts = Vec::with_capacity(4);
        for (level, lim) in [
            ("LL", &self.ll),
            ("L", &self.l),
            ("H", &self.h),
            ("HH", &self.hh),
        ] {
            let Some(l) = lim else { continue };
            let code = if pfx.is_empty() {
                level.to_string()
            } else {
                format!("{pfx}{level}")
            };
            match l {
                StructuredAlarmLimit::Value(v) => {
                    parts.push(format!("{code}:{}", Self::format_compact_number(*v)));
                }
                StructuredAlarmLimit::Configured => parts.push(code),
            }
        }
        parts.join("/")
    }

    /// Machine-readable SVG `data-alarm-limits` summary (e.g. `"LL=1.5;L=3;H=12;HH=15"`).
    pub fn format_data_attr(&self) -> String {
        let mut parts = Vec::with_capacity(4);
        for (level, lim) in [
            ("LL", &self.ll),
            ("L", &self.l),
            ("H", &self.h),
            ("HH", &self.hh),
        ] {
            let Some(l) = lim else { continue };
            match l {
                StructuredAlarmLimit::Value(v) => {
                    parts.push(format!("{level}={}", Self::format_compact_number(*v)));
                }
                StructuredAlarmLimit::Configured => parts.push(format!("{level}=X")),
            }
        }
        parts.join(";")
    }

    pub fn from_codes(
        codes: &[String],
        unit: impl Into<String>,
        origin: impl Into<String>,
    ) -> Option<Self> {
        let mut out = Self {
            unit: unit.into(),
            origin: origin.into(),
            ..Self::default()
        };
        for raw in codes {
            let up = raw.trim().to_ascii_uppercase();
            if up.ends_with("HH") || up == "HH" || up == "HIHI" {
                out.hh = Some(StructuredAlarmLimit::Configured);
            } else if up.ends_with("LL") || up == "LL" || up == "LOLO" {
                out.ll = Some(StructuredAlarmLimit::Configured);
            } else if up.ends_with('H') || up == "H" || up == "HI" || up == "HIGH" {
                out.h = Some(StructuredAlarmLimit::Configured);
            } else if up.ends_with('L') || up == "L" || up == "LO" || up == "LOW" {
                out.l = Some(StructuredAlarmLimit::Configured);
            }
        }
        out.has_any().then_some(out)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HmiModel {
    #[serde(default)]
    pub metadata: DisplayMetadata,
    #[serde(default)]
    pub topology_confidence: TopologyConfidence,
    #[serde(default)]
    pub topology_verification: TopologyVerification,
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

impl HmiModel {
    /// Explicitly confirms process topology after human engineering review.
    pub fn confirm_topology(&mut self, reviewer: Option<String>) {
        self.topology_confidence = TopologyConfidence::Confirmed;
        self.topology_verification.human_reviewed = true;
        self.topology_verification.reviewed_by = reviewer;
        self.topology_verification.invalidated_reason = None;
    }

    /// Invalidates a prior topology confirmation whenever material changes occur.
    pub fn invalidate_topology_confirmation(&mut self, reason: impl Into<String>) {
        let msg = reason.into();
        if self.topology_confidence == TopologyConfidence::Confirmed {
            self.topology_confidence = TopologyConfidence::Unverified;
        }
        self.topology_verification.human_reviewed = false;
        self.topology_verification.invalidated_reason = Some(msg.clone());
        if !self.topology_notes.iter().any(|n| n == &msg) {
            self.topology_notes.push(msg);
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DisplayMetadata {
    #[serde(default)]
    pub doc_number: String, // ex: "PID-100-001"
    #[serde(default)]
    pub revision: String, // ex: "A"
    #[serde(default)]
    pub title: String, // ex: "PROCESS CIRCULATION PUMP A"
    #[serde(default)]
    pub primary_tag: String, // ex: "P-101A"
    #[serde(default)]
    pub module_code: String, // ex: "UNIT 100"
    #[serde(default)]
    pub project_name: String, // ex: "PROCESS PLANT HMI"
    #[serde(default)]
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
    #[serde(default)]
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
    #[serde(default)]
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub safety: Option<SafetyClassification>,
    #[serde(default)]
    pub status_chips: Vec<String>,
}

impl NavPackageNode {
    pub fn effective_safety(&self) -> SafetyClassification {
        SafetyClassification::resolve(self.safety.as_ref(), self.is_psd)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ValveKind {
    ManualIsolation,
    CheckNonReturn,
    ShutdownActuated {
        #[serde(default)]
        fail_mode: String,
        #[serde(default)]
        size: String,
        #[serde(default)]
        solenoid_tag: Option<String>,
    }, // XV / SDV / BDV / ESDV
    MotorOperated {
        #[serde(default)]
        fail_mode: String,
        #[serde(default)]
        size: String,
    }, // MOV (circular 'M' actuator)
    ControlModulating {
        #[serde(default)]
        fail_mode: String,
        #[serde(default)]
        size: String,
    }, // FV / PV / LV / AOV
    PressureSafetyAngle {
        #[serde(default)]
        setpoint: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        setting: Option<PressureSetting>,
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
        #[serde(default, skip_serializing_if = "Option::is_none")]
        burst_setting: Option<PressureSetting>,
    }, // PSE / RD
}

impl ValveKind {
    /// Returns the resolved `FailMode` for actuated/modulating valves (`Unknown` when unspecified).
    pub fn resolved_fail_mode(&self) -> FailMode {
        match self {
            Self::ShutdownActuated { fail_mode, .. }
            | Self::MotorOperated { fail_mode, .. }
            | Self::ControlModulating { fail_mode, .. }
            | Self::SolenoidTwoWay { fail_mode, .. }
            | Self::SolenoidThreeWay { fail_mode, .. } => FailMode::parse_explicit(fail_mode),
            _ => FailMode::Unknown,
        }
    }

    /// Resolves PSV setpoint without ever treating a bare engineering unit (`"barg"`) or
    /// placeholder text (`"RELIEF"`, `"N/S"`) as a confirmed numeric setpoint.
    pub fn psv_resolved_setting(&self) -> Option<PressureSetting> {
        match self {
            Self::PressureSafetyAngle {
                setpoint, setting, ..
            } => setting
                .clone()
                .or_else(|| PressureSetting::parse_explicit(setpoint)),
            _ => None,
        }
    }

    /// Formats the static SVG caption for a PSV (`SET <num> <unit>` when confirmed, or `SET PEND.`
    /// when missing/unparsed — never fabricating a setpoint from a bare unit or `"RELIEF"`).
    pub fn psv_display_caption(&self) -> Option<String> {
        let Self::PressureSafetyAngle { note, .. } = self else {
            return None;
        };
        let setting = self.psv_resolved_setting();
        let sp_text = setting
            .as_ref()
            .and_then(|s| s.formatted_value())
            .map(|v| format!("SET {v}"))
            .unwrap_or_else(|| "SET PEND.".to_string());
        Some(match note {
            Some(n) if !n.trim().is_empty() => format!("{sp_text} | {}", n.trim()),
            _ => sp_text,
        })
    }

    /// Resolves Rupture Disc burst pressure strictly separately from PSV setpoints.
    pub fn rupture_disc_resolved_setting(&self) -> Option<PressureSetting> {
        match self {
            Self::RuptureDisc {
                burst_pressure,
                burst_setting,
            } => burst_setting
                .clone()
                .or_else(|| PressureSetting::parse_explicit(burst_pressure)),
            _ => None,
        }
    }

    /// Formats static SVG caption for a Rupture Disc (`BURST <num> <unit>` when confirmed, else `None`).
    pub fn rupture_disc_display_caption(&self) -> Option<String> {
        let Self::RuptureDisc { .. } = self else {
            return None;
        };
        self.rupture_disc_resolved_setting()
            .and_then(|s| s.formatted_value())
            .map(|v| format!("BURST {v}"))
    }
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
    pub normal_state: Option<String>, // e.g. "NC", "LO", "LC" — strictly separate from fail_mode
    #[serde(default)]
    pub spec_break: Option<String>, // e.g. "380 barg (G2) | 16 barg (A2)"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub safety: Option<SafetyClassification>,
}

impl ValveNode {
    pub fn effective_safety(&self) -> SafetyClassification {
        self.safety
            .clone()
            .unwrap_or_else(SafetyClassification::unknown)
    }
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
    /// Default safe state: instrument/element has NO confirmed hydraulic/equipment association yet.
    /// Layout must NOT draw a confirmed hydraulic impulse connection until explicitly assigned.
    #[default]
    Unassigned,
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
        #[serde(default)]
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alarm_limits: Option<StructuredAlarmLimits>,
    #[serde(default)]
    pub is_psd: bool, // legacy compatibility flag — strictly synced with confirmed safety
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub safety: Option<SafetyClassification>,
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

impl InstrumentNode {
    pub fn effective_safety(&self) -> SafetyClassification {
        SafetyClassification::resolve(self.safety.as_ref(), self.is_psd)
    }

    /// True ONLY when safety classification explicitly confirms PSD/ESD/shutdown.
    pub fn has_confirmed_shutdown(&self) -> bool {
        self.effective_safety().is_confirmed_shutdown()
    }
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
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub line_number: String,
    #[serde(default)]
    pub sheet_ref: String,
    #[serde(default)]
    pub pipe_class: PipeClass,
    #[serde(default)]
    pub lane_hint: LaneHint,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipeEdge {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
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
#[derive(Debug, Clone, Default)]
pub struct SimpleInstrumentInput {
    pub tag: String,
    pub function: String,
    pub unit: String,
    pub description: String,
    pub alarms: Vec<String>,
    pub alarm_limits: Option<StructuredAlarmLimits>,
    pub safety: Option<SafetyClassification>,
    pub attached_to: Option<AttachmentRef>,
    pub fail_mode: Option<FailMode>,
    pub normal_state: Option<String>,
    pub relief_setting: Option<PressureSetting>,
    pub solenoid_ways: Option<u8>,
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

/// Classifies a pipe line number / service code into `MainProcess`, `AuxReliefLube`, `Drain`,
/// `Utility`, or `Sample`.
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
    if combined.contains("-SM-")
        || combined.contains("-SA-")
        || combined.contains("SAMPLE")
        || combined.contains("ANALYZER")
    {
        return PipeClass::Sample;
    }
    if combined.contains("-CW-")
        || combined.contains("-IA-")
        || combined.contains("-PA-")
        || combined.contains("-N2-")
        || combined.contains("-NW-")
        || combined.contains("-SW-")
        || combined.contains("-FW-")
        || combined.contains("-ST-")
        || combined.contains("-PW-")
        || combined.contains("UTILITY")
        || combined.contains("INSTRUMENT AIR")
        || combined.contains("PLANT AIR")
        || combined.contains("NITROGEN")
        || combined.contains("COOLING WATER")
        || combined.contains("STEAM")
    {
        return PipeClass::Utility;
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

/// Strips title-block field prefixes (`TITLE:`, `DRAWING TITLE:`, `TÍTULO:`) and generic
/// P&ID boilerplate phrases (`PIPING AND INSTRUMENTATION DIAGRAM`, `P&ID`,
/// `DIAGRAMA DE TUBULAÇÃO E INSTRUMENTAÇÃO`, etc.) so only the process description remains.
pub fn clean_pid_display_title(raw: &str) -> String {
    let mut s = raw
        .replace(['|', '_'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");

    const LABEL_PREFIXES: &[&str] = &[
        "DRAWING TITLE",
        "DOCUMENT TITLE",
        "DWG TITLE",
        "DOC TITLE",
        "TÍTULO DO DESENHO",
        "TITULO DO DESENHO",
        "TÍTULO",
        "TITULO",
        "TITLE",
    ];
    loop {
        let trimmed = s.trim_start_matches(|c: char| {
            c.is_whitespace() || matches!(c, ':' | '-' | '–' | '—' | '/' | '.')
        });
        let up = trimmed.to_uppercase();
        let mut matched_chars: Option<usize> = None;
        for prefix in LABEL_PREFIXES {
            if up.starts_with(prefix) {
                let p_chars = prefix.chars().count();
                let rest: String = trimmed.chars().skip(p_chars).collect();
                if rest.is_empty()
                    || rest.starts_with(':')
                    || rest.starts_with('-')
                    || rest.starts_with('–')
                    || rest.starts_with('—')
                    || rest.starts_with(' ')
                {
                    let has_sep = rest.trim_start().starts_with(':')
                        || rest.trim_start().starts_with('-')
                        || rest.trim_start().starts_with('–')
                        || rest.trim_start().starts_with('—');
                    if *prefix != "TITLE"
                        || has_sep
                        || rest.trim().to_uppercase().starts_with("PIPING")
                        || rest.trim().to_uppercase().starts_with("P&ID")
                        || rest.trim().to_uppercase().starts_with("DIAGRAMA")
                    {
                        matched_chars = Some(p_chars);
                        break;
                    }
                }
            }
        }
        if let Some(n_chars) = matched_chars {
            let next: String = trimmed.chars().skip(n_chars).collect();
            s = next
                .trim_start_matches(|c: char| {
                    c.is_whitespace() || matches!(c, ':' | '-' | '–' | '—' | '/')
                })
                .to_string();
        } else {
            s = trimmed.to_string();
            break;
        }
    }

    const BOILERPLATE_PHRASES: &[&str] = &[
        "PIPING AND INSTRUMENTATION DIAGRAM",
        "PIPING & INSTRUMENTATION DIAGRAM",
        "PIPING AND INSTRUMENT DIAGRAM",
        "PIPING & INSTRUMENT DIAGRAM",
        "PROCESS AND INSTRUMENTATION DIAGRAM",
        "PROCESS & INSTRUMENTATION DIAGRAM",
        "DIAGRAMA DE TUBULAÇÃO E INSTRUMENTAÇÃO",
        "DIAGRAMA DE TUBULACAO E INSTRUMENTACAO",
        "P&I DIAGRAM",
    ];
    for phrase in BOILERPLATE_PHRASES {
        let phrase_chars: Vec<char> = phrase.chars().collect();
        let plen = phrase_chars.len();
        loop {
            let chars: Vec<char> = s.chars().collect();
            let up_chars: Vec<char> = chars
                .iter()
                .map(|c| c.to_uppercase().next().unwrap_or(*c))
                .collect();
            if up_chars.len() < plen {
                break;
            }
            let mut found_at: Option<usize> = None;
            for start in 0..=(up_chars.len() - plen) {
                if up_chars[start..start + plen] == phrase_chars[..] {
                    let left_ok = start == 0 || !chars[start - 1].is_alphanumeric();
                    let end = start + plen;
                    let right_ok = end == chars.len() || !chars[end].is_alphanumeric();
                    if left_ok && right_ok {
                        found_at = Some(start);
                        break;
                    }
                }
            }
            if let Some(start) = found_at {
                let before: String = chars[..start].iter().collect();
                let after: String = chars[start + plen..].iter().collect();
                s = format!("{before} {after}")
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ");
            } else {
                break;
            }
        }
    }

    // Strip leading "P&ID" / "P & ID" when followed by a separator or descriptive text
    loop {
        let trimmed = s.trim_start_matches(|c: char| {
            c.is_whitespace() || matches!(c, ':' | '-' | '–' | '—' | '/' | '.')
        });
        let up = trimmed.to_uppercase();
        let strip_chars = if up.starts_with("P&ID") {
            Some(4usize)
        } else if up.starts_with("P & ID") {
            Some(6usize)
        } else {
            None
        };
        if let Some(char_count) = strip_chars {
            let byte_end = trimmed
                .char_indices()
                .nth(char_count)
                .map(|(idx, _)| idx)
                .unwrap_or(trimmed.len());
            let rest = &trimmed[byte_end..];
            if rest.is_empty()
                || rest.starts_with(' ')
                || rest.starts_with('-')
                || rest.starts_with(':')
                || rest.starts_with('/')
                || rest.starts_with('–')
                || rest.starts_with('—')
            {
                s = rest.to_string();
                continue;
            }
        }
        s = trimmed.to_string();
        break;
    }

    s.trim_matches(|c: char| {
        c.is_whitespace() || matches!(c, ':' | '-' | '–' | '—' | '/' | '.' | ',')
    })
    .split_whitespace()
    .collect::<Vec<_>>()
    .join(" ")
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

/// Returns true when `prefix` is clearly an ISA-5.1 measurement/control/indicator/switch/alarm
/// instrument prefix so description keywords like `"PUMP SUCTION PRESSURE"` or `"COOLER OUTLET TEMP"`
/// never hijack an instrument into an equipment or valve node (`AUD-C04`).
fn is_known_isa_instrument_prefix(prefix: &str) -> bool {
    if prefix.len() < 2 || !prefix.bytes().all(|b| b.is_ascii_uppercase()) {
        return false;
    }
    if matches!(
        prefix,
        "PV" | "TV"
            | "LV"
            | "FV"
            | "XV"
            | "HV"
            | "BV"
            | "GV"
            | "MV"
            | "CV"
            | "RV"
            | "SV"
            | "EV"
            | "UV"
            | "ZV"
            | "PCV"
            | "TCV"
            | "LCV"
            | "FCV"
            | "HCV"
            | "XCV"
            | "PSV"
            | "PRV"
            | "TSV"
            | "PSE"
            | "RD"
            | "SDV"
            | "BDV"
            | "ESDV"
            | "ESV"
            | "MOV"
            | "AOV"
            | "SOV"
            | "NRV"
            | "CKV"
            | "CHV"
            | "FE"
            | "FO"
            | "RO"
            | "HX"
            | "HE"
            | "EX"
            | "TK"
            | "EQ"
            | "GB"
            | "PU"
            | "FL"
            | "RX"
            | "PBE"
            | "PMP"
            | "PBA"
            | "PBB"
            | "PBC"
            | "PBD"
            | "PBG"
            | "PAT"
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
            | "HBG"
            | "HPL"
            | "HBE"
            | "HBC"
            | "HBA"
            | "HCA"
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
            | "FLT"
            | "STR"
            | "FIL"
            | "SPS"
    ) {
        return false;
    }
    let first = prefix.as_bytes()[0];
    if !matches!(
        first,
        b'P' | b'T'
            | b'L'
            | b'F'
            | b'A'
            | b'V'
            | b'Z'
            | b'S'
            | b'W'
            | b'Q'
            | b'X'
            | b'U'
            | b'H'
            | b'E'
            | b'I'
            | b'J'
            | b'K'
            | b'G'
            | b'D'
            | b'M'
            | b'Y'
            | b'B'
    ) {
        return false;
    }
    let tail = &prefix[1..];
    tail.bytes().all(|b| {
        matches!(
            b,
            b'D' | b'I'
                | b'T'
                | b'C'
                | b'R'
                | b'G'
                | b'E'
                | b'S'
                | b'A'
                | b'H'
                | b'L'
                | b'K'
                | b'Y'
                | b'Q'
                | b'O'
                | b'X'
                | b'Z'
                | b'W'
        )
    }) && (tail.contains('I')
        || tail.contains('T')
        || tail.contains('G')
        || tail.contains('S')
        || tail.contains('A')
        || tail.contains('C')
        || tail.contains('R')
        || tail.contains('E')
        || tail.contains('Y')
        || tail.contains('K'))
}

fn classify_equipment_kind(prefix: &str, desc_up: &str) -> Option<EquipmentKind> {
    if is_known_isa_instrument_prefix(prefix) {
        return None;
    }
    if matches!(
        prefix,
        "PBE" | "P" | "PMP" | "PU" | "PBA" | "PBB" | "PBC" | "PBD" | "PBG" | "PAT"
    ) || (prefix.len() <= 3 && desc_up.contains("PUMP"))
    {
        return Some(EquipmentKind::CentrifugalPump);
    }
    if matches!(
        prefix,
        "K" | "C"
            | "CMP"
            | "COMP"
            | "GB"
            | "KBA"
            | "KBB"
            | "KBC"
            | "KBE"
            | "CBA"
            | "CBB"
            | "CBC"
            | "CBD"
            | "CBE"
    ) || desc_up.contains("COMPRESSOR")
        || desc_up.contains("BLOWER")
    {
        return Some(EquipmentKind::Compressor);
    }
    if matches!(
        prefix,
        "E" | "HX" | "HE" | "EX" | "HBG" | "HPL" | "HBE" | "HBC" | "HBA" | "HCA"
    ) || desc_up.contains("EXCHANGER")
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
    if prefix == "TK" || (matches!(prefix, "T" | "D" | "V" | "EQ") && desc_up.contains("TANK")) {
        return Some(EquipmentKind::Tank);
    }
    if matches!(
        prefix,
        "V" | "D"
            | "T"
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
    ) || desc_up.contains("VESSEL")
        || desc_up.contains("SEPARATOR")
        || desc_up.contains("DRUM")
        || desc_up.contains("TANK")
    {
        if desc_up.contains("TANK") && !desc_up.contains("VESSEL") && !desc_up.contains("DRUM") {
            return Some(EquipmentKind::Tank);
        }
        if !desc_up.contains("VERTICAL")
            && (desc_up.contains("HORIZONTAL")
                || desc_up.contains("STORAGE")
                || desc_up.contains("SURGE")
                || desc_up.contains("RECEIVER"))
        {
            return Some(EquipmentKind::HorizontalVessel);
        }
        return Some(EquipmentKind::VerticalVessel);
    }
    if matches!(prefix, "R" | "RX" | "B" | "M" | "EQ" | "MPC") {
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

/// Infers explicit ISA alarm/trip codes directly from a tag prefix (e.g. `PAHH` -> `["PAHH"]`,
/// `PSHH` -> `["PSHH"]`, `LSL` -> `["LSL"]`) when no external Tag DB limits were provided.
/// Excludes `ZS*` valve position switches and `HS*` hand switches so travel/hand contacts are
/// not mislabeled as analog process alarms.
pub fn infer_tag_alarm_codes(prefix: &str) -> Vec<String> {
    let up = prefix.trim().to_ascii_uppercase();
    if up.len() < 3 || up.starts_with("ZS") || up.starts_with("HS") || up.ends_with('V') {
        return Vec::new();
    }
    let is_alarm_or_switch = up.ends_with("AHH")
        || up.ends_with("ALL")
        || up.ends_with("AH")
        || up.ends_with("AL")
        || up.ends_with("SHH")
        || up.ends_with("SLL")
        || up.ends_with("SH")
        || up.ends_with("SL");
    if is_alarm_or_switch {
        vec![up]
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
        topology_verification: TopologyVerification {
            source: TopologySource::OfflineHeuristic,
            extraction_coverage: ExtractionCoverage::OfflineFlat,
            conflict_count: 0,
            conflicts: Vec::new(),
            structural_validation_passed: None,
            human_reviewed: false,
            reviewed_by: None,
            invalidated_reason: None,
        },
        topology_notes: vec![
            "Topologia inferida heuristicamente a partir da lista de tags/coordenadas — não recuperada de grafo vetorial do P&ID."
                .to_string(),
        ],
        ..Default::default()
    };

    if instruments.is_empty() {
        return model;
    }

    let mut seen_tags: HashSet<String> = HashSet::new();
    let mut valves = Vec::new();
    let mut insts = Vec::new();
    let mut flow_elements = Vec::new();
    let mut detected_equipment: Vec<EquipmentNode> = Vec::new();
    let mut area_codes: HashSet<String> = HashSet::new();

    for (idx, item) in instruments.iter().enumerate() {
        let raw_tag = normalize_tag_canonical(&item.tag);
        let fn_key = normalize_tag_canonical(&item.function);
        if raw_tag.is_empty() {
            continue;
        }
        let tag = if seen_tags.insert(raw_tag.clone()) {
            raw_tag
        } else if !fn_key.is_empty()
            && fn_key.contains('-')
            && fn_key.chars().any(|c| c.is_ascii_digit())
            && seen_tags.insert(fn_key.clone())
        {
            fn_key
        } else {
            continue;
        };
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

        // SEG-P01: Never confirm PSD automatically from HH/LL alarms, prefixes (XV/ZS/ZSC/ZSO),
        // description text, or layer names. Use explicit safety classification if provided;
        // otherwise attach at most a non-confirming pending heuristic suggestion (`is_psd = false`).
        let safety = item.safety.clone().unwrap_or_else(|| {
            suggest_safety_heuristic(&eff_prefix, &item.description, &item.layer)
        });
        let is_psd = safety.is_confirmed_shutdown();

        let explicit_fail_mode = item
            .fail_mode
            .as_ref()
            .map(|fm| fm.short_code().to_string())
            .unwrap_or_default();
        let explicit_normal_state = item
            .normal_state
            .as_ref()
            .map(|s| s.trim().to_ascii_uppercase())
            .filter(|s| !s.is_empty());

        let spatial_discharge = x_pos.is_some_and(|x| x >= 0.52);

        // 1a. Motor-Operated Valves (MOV) — preserved as MotorOperated (never coerced to ShutdownActuated)
        if eff_prefix == "MOV" {
            let lane_hint = if layer_up.contains("FLARE") {
                LaneHint::Flare
            } else if layer_up.contains("RECYC") || desc_up.contains("RECYCLE") {
                LaneHint::Recycle
            } else {
                LaneHint::Main
            };
            valves.push(ValveNode {
                tag,
                kind: ValveKind::MotorOperated {
                    fail_mode: explicit_fail_mode,
                    size: String::new(),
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
                normal_state: explicit_normal_state,
                spec_break: None,
                safety: Some(safety),
            });
            continue;
        }

        // 1b. Solenoid Valves (SOV) — preserved as SolenoidTwoWay / SolenoidThreeWay (never ShutdownActuated)
        if eff_prefix == "SOV" {
            let is_three_way = item.solenoid_ways == Some(3)
                || desc_up.contains("3-WAY")
                || desc_up.contains("3 WAY")
                || desc_up.contains("THREE-WAY")
                || desc_up.contains("THREE WAY")
                || desc_up.contains("3 VIAS");
            let kind = if is_three_way {
                ValveKind::SolenoidThreeWay {
                    fail_mode: explicit_fail_mode,
                    size: String::new(),
                }
            } else {
                ValveKind::SolenoidTwoWay {
                    fail_mode: explicit_fail_mode,
                    size: String::new(),
                }
            };
            valves.push(ValveNode {
                tag,
                kind,
                line_ref: if layer_up.contains("DISCH")
                    || desc_up.contains("DISCHARGE")
                    || spatial_discharge
                {
                    "DISCHARGE".to_string()
                } else {
                    "MAIN PROCESS".to_string()
                },
                lane_hint: LaneHint::Main,
                order: (idx as u32) + 1,
                normal_state: explicit_normal_state,
                spec_break: None,
                safety: Some(safety),
            });
            continue;
        }

        // 1c. Shutdown / On-Off / Blowdown actuated valves — NEVER fabricate FC/FO without explicit evidence
        if matches!(
            eff_prefix.as_str(),
            "XV" | "SDV" | "BDV" | "ESDV" | "ESV" | "SSV"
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
                    fail_mode: explicit_fail_mode,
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
                normal_state: explicit_normal_state,
                spec_break: None,
                safety: Some(safety),
            });
            continue;
        }

        // 2. Modulating control valves — NEVER fabricate FO without explicit evidence
        if matches!(
            eff_prefix.as_str(),
            "FV" | "PV"
                | "LV"
                | "TV"
                | "CV"
                | "PCV"
                | "FCV"
                | "LCV"
                | "TCV"
                | "PDV"
                | "PDCV"
                | "AOV"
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
                    fail_mode: explicit_fail_mode,
                    size: String::new(),
                },
                line_ref: if spatial_discharge || lane_hint == LaneHint::Main {
                    "DISCHARGE".to_string()
                } else {
                    "CONTROL LOOP".to_string()
                },
                lane_hint,
                order: (idx as u32) + 1,
                normal_state: explicit_normal_state,
                spec_break: None,
                safety: Some(safety),
            });
            continue;
        }

        // 3. Check / Non-Return valves
        if matches!(eff_prefix.as_str(), "NRV" | "CKV" | "CHV" | "CVK")
            || (!is_known_isa_instrument_prefix(&eff_prefix)
                && (desc_up.contains("CHECK VALVE") || desc_up.contains("NON-RETURN")))
        {
            valves.push(ValveNode {
                tag,
                kind: ValveKind::CheckNonReturn,
                line_ref: "DISCHARGE".to_string(),
                lane_hint: LaneHint::Main,
                order: (idx as u32) + 1,
                normal_state: explicit_normal_state,
                spec_break: None,
                safety: None,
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
            let normal_state = explicit_normal_state.or_else(|| {
                if desc_up.contains("LOCKED OPEN") || desc_up.contains(" LO") {
                    Some("LO".to_string())
                } else if desc_up.contains("LOCKED CLOSED") || desc_up.contains(" LC") {
                    Some("LC".to_string())
                } else if desc_up.contains("NORMALLY CLOSED") || desc_up.contains(" NC") {
                    Some("NC".to_string())
                } else if desc_up.contains("NORMALLY OPEN") || desc_up.contains(" NO") {
                    Some("NO".to_string())
                } else {
                    None
                }
            });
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
                safety: None,
            });
            continue;
        }

        // 5. Pressure / Thermal safety relief valves — NEVER use bare unit or "RELIEF" as numeric setpoint
        if matches!(eff_prefix.as_str(), "PSV" | "PRV" | "TSV" | "RV") {
            let setting = item
                .relief_setting
                .clone()
                .or_else(|| PressureSetting::parse_explicit(&item.unit));
            let confirmed_sp = setting
                .as_ref()
                .and_then(|s| s.formatted_value())
                .unwrap_or_default();
            let relief_safety = item.safety.clone().unwrap_or_else(|| {
                SafetyClassification::confirmed(
                    vec![SafetyFunction::Relief],
                    SafetyProvenance::ImportedExplicitField,
                )
            });
            valves.push(ValveNode {
                tag,
                kind: ValveKind::PressureSafetyAngle {
                    setpoint: confirmed_sp,
                    setting,
                    note: None,
                },
                line_ref: "RELIEF HEADER".to_string(),
                lane_hint: LaneHint::Flare,
                order: (idx as u32) + 1,
                normal_state: explicit_normal_state,
                spec_break: None,
                safety: Some(relief_safety),
            });
            continue;
        }

        // 5b. Rupture discs (PSE / RD) — burst pressure strictly separate from PSV setpoint & bare unit
        if matches!(eff_prefix.as_str(), "PSE" | "RD")
            || (!is_known_isa_instrument_prefix(&eff_prefix) && desc_up.contains("RUPTURE DISC"))
        {
            let burst_setting = item
                .relief_setting
                .clone()
                .or_else(|| PressureSetting::parse_explicit(&item.unit));
            let confirmed_bp = burst_setting
                .as_ref()
                .and_then(|s| s.formatted_value())
                .unwrap_or_default();
            let rd_safety = item.safety.clone().unwrap_or_else(|| {
                SafetyClassification::confirmed(
                    vec![SafetyFunction::Relief],
                    SafetyProvenance::ImportedExplicitField,
                )
            });
            valves.push(ValveNode {
                tag,
                kind: ValveKind::RuptureDisc {
                    burst_pressure: confirmed_bp,
                    burst_setting,
                },
                line_ref: "RELIEF HEADER".to_string(),
                lane_hint: LaneHint::Flare,
                order: (idx as u32) + 1,
                normal_state: explicit_normal_state,
                spec_break: None,
                safety: Some(rd_safety),
            });
            continue;
        }

        // 6. Primary flow elements (Orifice / Venturi)
        if matches!(eff_prefix.as_str(), "FE" | "FO" | "RO")
            || (!is_known_isa_instrument_prefix(&eff_prefix) && desc_up.contains("VENTURI"))
        {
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

        // 8. Field gauges & DCS/SIS instrument data boxes
        // TOP-P02: Preserve explicit AttachmentRef when provided; leave Unassigned when neither
        // explicit attachment nor spatial/layer hint is present (never fabricate via round-robin).
        let is_local_gauge = matches!(eff_prefix.as_str(), "PG" | "TG" | "LG" | "FG");
        let attached_to = if let Some(explicit_att) = item
            .attached_to
            .as_ref()
            .filter(|a| !matches!(a, AttachmentRef::Unassigned))
        {
            explicit_att.clone()
        } else if layer_up.contains("AUX")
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
        } else {
            AttachmentRef::Unassigned
        };

        let tx_code = concise_transmitter_code(&eff_prefix, &fn_up);
        let alarm_limits = item.alarm_limits.clone().or_else(|| {
            if !item.alarms.is_empty() {
                StructuredAlarmLimits::from_codes(&item.alarms, item.unit.trim(), "simple_input")
            } else {
                None
            }
        });
        let alarms = if let Some(ref lim) = alarm_limits {
            lim.to_isa_codes(&tag)
        } else if !item.alarms.is_empty() {
            item.alarms.clone()
        } else {
            infer_tag_alarm_codes(&eff_prefix)
        };

        insts.push(InstrumentNode {
            tag,
            transmitter_tag: tx_code,
            unit: item.unit.trim().to_string(),
            alarms,
            alarm_limits,
            is_psd,
            safety: Some(safety),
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
                if matches!(inst.attached_to, AttachmentRef::Unassigned) {
                    inst.attached_to = AttachmentRef::MainDischarge;
                }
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
                if matches!(inst.attached_to, AttachmentRef::Unassigned) {
                    inst.attached_to = AttachmentRef::MainDischarge;
                }
            }
        }

        // Link confirmed PSD / ESD / FGS trip instruments (never local field gauges) to same-loop
        // shutdown/solenoid valves (`SDV`, `ESDV`, `BDV`, `XV`, `SSV`, `ESV`, `SOV`).
        if inst.controls_valve.is_none() && !inst.is_local_gauge {
            let inst_sk = inst.effective_safety().signal_safety_kind();
            const SHUTDOWN_VALVE_PREFIXES: &[&str] =
                &["ESDV", "ESV", "SDV", "BDV", "SSV", "XV", "SOV"];
            let matched_sdv = valves
                .iter()
                .find(|v| {
                    let (v_area, v_pref, v_suf) = extract_isa_parts(&v.tag);
                    let v_sk = v.effective_safety().signal_safety_kind();
                    (inst_sk != SignalSafetyKind::Normal || v_sk != SignalSafetyKind::Normal)
                        && SHUTDOWN_VALVE_PREFIXES.contains(&v_pref.as_str())
                        && (v_area == inst_area || v_area.is_none() || inst_area.is_none())
                        && v_suf == suffix
                })
                .or_else(|| {
                    let inst_has_letter = suffix.chars().any(|c| c.is_ascii_alphabetic());
                    if inst_has_letter {
                        return None;
                    }
                    valves.iter().find(|v| {
                        let (v_area, v_pref, v_suf) = extract_isa_parts(&v.tag);
                        let v_sk = v.effective_safety().signal_safety_kind();
                        let v_has_letter = v_suf.chars().any(|c| c.is_ascii_alphabetic());
                        !v_has_letter
                            && (inst_sk != SignalSafetyKind::Normal
                                || v_sk != SignalSafetyKind::Normal)
                            && SHUTDOWN_VALVE_PREFIXES.contains(&v_pref.as_str())
                            && v_area == inst_area
                            && loop_stem(&v_suf) == stem
                    })
                });
            if let Some(sdv) = matched_sdv {
                let eff_sk = inst_sk.merge(sdv.effective_safety().signal_safety_kind());
                inst.controls_valve = Some(sdv.tag.clone());
                model.control_signals.push(SignalEdge {
                    from_tag: inst.tag.clone(),
                    to_tag: sdv.tag.clone(),
                    label: eff_sk.as_str().to_ascii_uppercase(),
                    is_psd: eff_sk.is_shutdown(),
                });
            }
        }
    }

    // Set module_code only if all area-prefixed tags share one real area code
    if area_codes.len() == 1 {
        if let Some(area) = area_codes.into_iter().next() {
            model.metadata.module_code = format!("AREA {area}");
        }
    }

    // Promote first major process equipment (pump/compressor/exchanger/vessel/tank, preferring
    // physical equipment tags over ZZZ package headers) as primary, falling back to Generic,
    // then DuplexFilter; synthesize neutral process unit only if none detected.
    if let Some(prim_idx) = detected_equipment
        .iter()
        .position(|e| {
            !matches!(e.kind, EquipmentKind::DuplexFilter | EquipmentKind::Generic)
                && !e.tag.starts_with("ZZZ-")
        })
        .or_else(|| {
            detected_equipment.iter().position(|e| {
                !matches!(e.kind, EquipmentKind::DuplexFilter | EquipmentKind::Generic)
            })
        })
        .or_else(|| {
            detected_equipment
                .iter()
                .position(|e| e.kind != EquipmentKind::DuplexFilter)
        })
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
  "topology_confidence": "confirmed",
  "topology_verification": {
    "source": "synthetic_reference",
    "extraction_coverage": { "kind": "unknown" },
    "conflict_count": 0,
    "structural_validation_passed": true,
    "human_reviewed": true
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
      "extra_lines": ["RADIAL / AXIAL PROBES", "INTERLOCK REF. DOC"],
      "target_sheet": "003",
      "show_nav_button": true,
      "zone_hint": "top_left",
      "is_motor_panel": false,
      "is_psd": true,
      "safety": { "functions": ["psd"], "provenance": "source_document", "confirmation": "confirmed" },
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
      "safety": { "functions": ["process_control"], "provenance": "source_document", "confirmation": "confirmed" },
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
      "safety": { "functions": ["process_control", "psd"], "provenance": "source_document", "confirmation": "confirmed" },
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
      "spec_break": null,
      "safety": { "functions": ["psd"], "provenance": "source_document", "confirmation": "confirmed" }
    },
    {
      "tag": "PSV-101",
      "kind": { "type": "pressure_safety_angle", "setpoint": "25.0 barg", "setting": { "value": 25.0, "unit": "barg" }, "note": "THERMAL / OVERPRESSURE" },
      "line_ref": "04-FL-1005-A1",
      "lane_hint": "flare",
      "order": 3,
      "normal_state": null,
      "spec_break": null,
      "safety": { "functions": ["relief"], "provenance": "source_document", "confirmation": "confirmed" }
    },
    {
      "tag": "FV-103",
      "kind": { "type": "control_modulating", "fail_mode": "FO", "size": "4\"" },
      "line_ref": "04-PR-1003-B2",
      "lane_hint": "recycle",
      "order": 4,
      "normal_state": null,
      "spec_break": "25 barg (B2) | 10 barg (A1)",
      "safety": { "functions": ["process_control"], "provenance": "source_document", "confirmation": "confirmed" }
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
      "spec_break": null,
      "safety": { "functions": ["psd"], "provenance": "source_document", "confirmation": "confirmed" }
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
      "safety": { "functions": ["alarm", "psd"], "provenance": "source_document", "confirmation": "confirmed" },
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
      "safety": { "functions": ["alarm", "psd"], "provenance": "source_document", "confirmation": "confirmed" },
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
      "safety": { "functions": ["alarm"], "provenance": "source_document", "confirmation": "confirmed" },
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
      "safety": { "functions": ["alarm"], "provenance": "source_document", "confirmation": "confirmed" },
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
      "safety": { "functions": ["alarm", "psd"], "provenance": "source_document", "confirmation": "confirmed" },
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
      "safety": { "functions": ["alarm"], "provenance": "source_document", "confirmation": "confirmed" },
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
      "safety": { "functions": ["alarm", "psd"], "provenance": "source_document", "confirmation": "confirmed" },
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

#[cfg(test)]
mod v158_regression_tests {
    use super::*;

    #[test]
    fn pressure_setting_parse_explicit_never_panics_on_multibyte_utf8() {
        for raw in [
            "Nm³/h",
            "Sm³/h",
            "kg/m³",
            "ALÍVIO",
            "É",
            "SET: 14.5 barg",
            "BURST 12 barg",
        ] {
            let parsed = PressureSetting::parse_explicit(raw);
            assert!(parsed.is_some(), "expected Some for '{raw}'");
        }
        let giant = PressureSetting {
            value: Some(1e20),
            unit: "barg".into(),
            legacy_raw: None,
        };
        let formatted = giant.formatted_value().expect("finite giant value");
        assert!(!formatted.contains(&i64::MAX.to_string()));
    }

    #[test]
    fn esv_pdv_pdcv_classify_as_valves_not_instruments() {
        let inputs = vec![
            SimpleInstrumentInput {
                tag: "ESV-101".into(),
                ..Default::default()
            },
            SimpleInstrumentInput {
                tag: "PDV-102".into(),
                ..Default::default()
            },
            SimpleInstrumentInput {
                tag: "PDCV-103".into(),
                ..Default::default()
            },
        ];
        let model = model_from_simple_instruments("VALVE CLASSIFICATION", None, &inputs);
        assert_eq!(model.valves.len(), 3);
        assert!(model.instruments.is_empty());
        assert!(matches!(
            model.valves[0].kind,
            ValveKind::ShutdownActuated { .. }
        ));
        assert!(matches!(
            model.valves[1].kind,
            ValveKind::ControlModulating { .. }
        ));
        assert!(matches!(
            model.valves[2].kind,
            ValveKind::ControlModulating { .. }
        ));
    }

    #[test]
    fn clean_pid_display_title_handles_unicode_without_slicing_panic() {
        assert_eq!(
            clean_pid_display_title("P&ID - Bombas de Água"),
            "Bombas de Água"
        );
        assert_eq!(
            clean_pid_display_title("p&id: Sistema de Alívio"),
            "Sistema de Alívio"
        );
        let _ = clean_pid_display_title("ıstanbul P&ID");
    }
}
