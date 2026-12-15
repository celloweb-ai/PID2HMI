//! Regras de qualidade HMI — Perfil Honeywell Experion PKS / ASM Consortium / ISA-101.
//!
//! Carrega a especificação embutida `assets/experion_asm_rules.json` (ASM Guidelines,
//! ANSI/ISA-101.01, ANSI/ISA-18.2, ANSI/ISA-5.1) e disponibiliza paleta ASM Silver (`#C0C0C0`),
//! tipografia (`Arial` / `Liberation Sans`), regras de casas decimais (`D3`/`D2`/`D1`/`D0`),
//! topologia de segurança neutralizada (`#CECECE`), whitelist de unidades de engenharia,
//! áreas de processo genéricas e auditoria de limites QA.

use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

/// JSON de perfil Experion PKS / ASM / ISA-101 embutido em tempo de compilação (100% offline).
pub const EMBEDDED_HMI_RULES_JSON: &str = include_str!("../assets/experion_asm_rules.json");

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct HmiProfileMetadata {
    pub document_number: String,
    pub document_title: String,
    pub revision: String,
    pub project: String,
    pub dcs_platform: String,
    pub standards: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ColorEntry {
    pub rgb: Option<[u8; 3]>,
    pub hex: Option<String>,
    #[serde(default)]
    pub role: String,
}

impl ColorEntry {
    pub fn hex_or<'a>(&'a self, fallback: &'a str) -> &'a str {
        self.hex.as_deref().unwrap_or(fallback)
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct NeutralPalette {
    pub display_background: ColorEntry,
    pub object_frame_background: ColorEntry,
    pub equipment_fill: ColorEntry,
    pub tagname_text: ColorEntry,
    pub static_text: ColorEntry,
    pub process_lines: ColorEntry,
    pub equipment_inactive: ColorEntry,
    pub equipment_active: ColorEntry,
    pub ce_matrix_normal: ColorEntry,
    pub ce_matrix_active: ColorEntry,
    pub safety_actuator_neutral: ColorEntry,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AbnormalAlarmPalette {
    pub urgent_alarm: ColorEntry,
    pub high_alarm: ColorEntry,
    pub low_alarm: ColorEntry,
    pub error_bad_pv: ColorEntry,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct HmiPalette {
    pub background_snap_tolerance: u8,
    pub neutral: NeutralPalette,
    pub abnormal_alarms: AbnormalAlarmPalette,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct DecimalPrecisionRule {
    pub code: String,
    pub min_inclusive: f64,
    pub max_exclusive: Option<f64>,
    pub decimals: usize,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct DisplayTitleStyle {
    pub weight: String,
    pub size_pt: u16,
    pub color: String,
    pub background: String,
    pub align: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TagnameStyle {
    pub weight: String,
    pub size_pt: u16,
    pub color: String,
    pub max_chars: usize,
    pub recommended_chars: usize,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct StaticAndEuStyle {
    pub weight: String,
    pub size_pt: u16,
    pub color: String,
    pub eu_always_visible_policy: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct DynamicPvStyle {
    pub weight: String,
    pub size_pt: u16,
    pub color: String,
    pub background: String,
    pub max_positions: usize,
    pub thousands_separator: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TypographyStyles {
    pub display_title: DisplayTitleStyle,
    pub tagname: TagnameStyle,
    pub static_and_eu: StaticAndEuStyle,
    pub dynamic_pv_sp_op: DynamicPvStyle,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct HmiTypography {
    pub primary_font: String,
    pub open_source_metric_fallback: String,
    pub styles: TypographyStyles,
    pub decimal_precision_rules: Vec<DecimalPrecisionRule>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct HmiDrawingRules {
    pub line_color_hex: String,
    pub main_process_line_px: u16,
    pub utility_line_px: u16,
    pub instrument_signal_line_px: u16,
    pub instrument_signal_style: String,
    pub avoid_3d_gradients: bool,
    pub avoid_blinking_lines: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TemplateSize {
    pub width: u32,
    pub height: u32,
    pub aspect_ratio: f64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct GeometryAndCrop {
    pub official_template_px: TemplateSize,
    pub navigation_label_max_chars: usize,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SafetyTopologyRules {
    pub valve_types: Vec<String>,
    pub actuator_labels_neutralize_never_delete: Vec<String>,
    pub neutral_actuator_fill_hex: String,
    pub neutral_actuator_text_hex: String,
    pub preserve_stem_annotations: Vec<String>,
    pub sis_override_indicators: Vec<String>,
    pub fgs_detector_types: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ProcessAreaEntry {
    pub group: String,
    pub name: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct NamingConvention {
    pub display_name_regex: String,
    pub process_area_codes: BTreeMap<String, ProcessAreaEntry>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct QaPerformanceLimits {
    pub max_data_bound_objects: usize,
    pub max_total_objects: usize,
    pub max_vector_graphic_objects: usize,
    pub max_groups_and_embedded_shapes: usize,
    pub max_trend_controls: usize,
    pub callup_time_100_params_sec: f64,
    pub callup_time_700_params_sec: f64,
}

/// Conjunto completo de regras de qualidade HMI Experion PKS / ASM / ISA-101 (`experion_asm_rules.json`).
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct HmiRules {
    pub schema_version: String,
    pub profile_id: String,
    pub metadata: HmiProfileMetadata,
    pub palette: HmiPalette,
    pub typography: HmiTypography,
    pub drawing_rules: HmiDrawingRules,
    pub geometry_and_crop: GeometryAndCrop,
    pub safety_topology: SafetyTopologyRules,
    pub engineering_units_whitelist: Vec<String>,
    pub naming_convention: NamingConvention,
    pub qa_performance_limits: QaPerformanceLimits,
}

/// Resultado da auditoria de conformidade de uma tela HMI contra `experion_asm_rules.json`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HmiComplianceReport {
    pub profile_id: String,
    pub document_number: String,
    pub revision: String,
    pub data_bound_objects: usize,
    pub max_data_bound_objects: usize,
    pub estimated_total_objects: usize,
    pub max_total_objects: usize,
    pub estimated_groups: usize,
    pub max_groups_and_embedded_shapes: usize,
    pub tagnames_over_max: Vec<String>,
    pub tagnames_over_recommended: Vec<String>,
    pub non_whitelisted_units: Vec<String>,
    pub missing_eu_count: usize,
    pub safety_actuators_neutralized: usize,
    pub detected_areas: Vec<String>,
    pub display_name_valid: bool,
    pub compliant: bool,
}

/// Retorna a instância singleton das regras Experion PKS / ASM / ISA-101 carregadas do JSON embutido.
#[allow(
    clippy::expect_used,
    reason = "experion_asm_rules.json embutido em tempo de compilacao e validado por testes unitarios"
)]
pub fn default_hmi_rules() -> &'static HmiRules {
    static RULES: OnceLock<HmiRules> = OnceLock::new();
    RULES.get_or_init(|| {
        serde_json::from_str(EMBEDDED_HMI_RULES_JSON)
            .expect("experion_asm_rules.json embutido deve ser JSON valido")
    })
}

impl HmiRules {
    /// Pilha de fontes SVG conforme `typography.primary_font` + `open_source_metric_fallback`.
    pub fn font_family_stack(&self) -> String {
        format!(
            "{}, '{}', sans-serif",
            self.typography.primary_font, self.typography.open_source_metric_fallback
        )
    }

    /// Formata um valor analógico de processo seguindo `decimal_precision_rules` (`D3/D2/D1/D0`),
    /// sem separador de milhares e limitado a `max_positions` caracteres (7).
    pub fn format_process_value(&self, value: f64) -> String {
        if !value.is_finite() {
            return "------".to_string();
        }
        let abs = value.abs();
        let decimals = self
            .typography
            .decimal_precision_rules
            .iter()
            .find(|r| abs >= r.min_inclusive && r.max_exclusive.is_none_or(|max| abs < max))
            .map(|r| r.decimals)
            .unwrap_or(1);

        let formatted = format!("{value:.decimals$}");
        let max_pos = self.typography.styles.dynamic_pv_sp_op.max_positions.max(1);
        if formatted.chars().count() <= max_pos {
            return formatted;
        }
        for d in (0..decimals).rev() {
            let candidate = format!("{value:.d$}");
            if candidate.chars().count() <= max_pos {
                return candidate;
            }
        }
        let rounded = format!("{value:.0}");
        if rounded.chars().count() <= max_pos {
            rounded
        } else {
            let sci = format!("{value:.1e}");
            if sci.chars().count() <= max_pos {
                sci
            } else {
                rounded
            }
        }
    }

    /// Verifica se uma unidade de engenharia pertence à whitelist padrão Experion/ISA-101.
    pub fn is_whitelisted_unit(&self, unit: &str) -> bool {
        let trimmed = unit.trim();
        if trimmed.is_empty() {
            return true;
        }
        if self
            .engineering_units_whitelist
            .iter()
            .any(|u| u == trimmed)
        {
            return true;
        }
        let lower = trimmed.to_ascii_lowercase();
        self.engineering_units_whitelist
            .iter()
            .any(|u| u.to_ascii_lowercase() == lower)
            || matches!(
                lower.as_str(),
                "degc" | "°c" | "degf" | "°f" | "kg/h" | "mm/s" | "min" | "s" | "h" | "l/h"
            )
    }

    /// Identifica se uma tag pertence a uma família de atuadores/detectores de segurança
    /// candidatos (`BDV`, `SDV`, `ESDV`, `ESV`, `UZ`, `FGS`), inclusive com prefixo numérico de unidade
    /// (ex.: `10-SDV-2401`), devolvendo o rótulo candidato (`ESD`, `PSD` ou `FGS`).
    ///
    /// **SEG-P01:** Este método é puramente auxiliar de auditoria/neutralização visual (`#CECECE`) e
    /// **NUNCA** confirma automaticamente PSD/ESD no modelo sinótico; `XV` genérica é excluída para
    /// não fabricar classificação PSD a partir de válvula liga-desliga comum.
    pub fn safety_actuator_label(&self, tag: &str) -> Option<&'static str> {
        let upper = tag.trim().to_ascii_uppercase();
        let mut parts = upper.split('-');
        let first = parts.next().unwrap_or(upper.as_str());
        let prefix = if !first.is_empty() && first.bytes().all(|b| b.is_ascii_digit()) {
            parts.next().unwrap_or(first)
        } else {
            first
        };
        if prefix == "ESDV" || prefix == "ESV" || prefix == "BDV" || prefix == "UZ" {
            return Some("ESD");
        }
        if prefix == "SDV" {
            return Some("PSD");
        }
        if self
            .safety_topology
            .fgs_detector_types
            .iter()
            .any(|t| t.eq_ignore_ascii_case(prefix))
            || prefix.starts_with("FGS")
        {
            return Some("FGS");
        }
        None
    }

    /// Indica se o tag/função representa uma válvula ou elemento discreto que não exige
    /// unidade de engenharia (EU) contínua na auditoria `missing_eu_count`.
    pub fn is_discrete_valve_or_actuator_tag(&self, tag: &str) -> bool {
        let upper = tag.trim().to_ascii_uppercase();
        if upper == "VALVE" {
            return true;
        }
        let mut parts = upper.split('-');
        let first = parts.next().unwrap_or(upper.as_str());
        let prefix = if !first.is_empty() && first.bytes().all(|b| b.is_ascii_digit()) {
            parts.next().unwrap_or(first)
        } else {
            first
        };
        matches!(
            prefix,
            "XV" | "HV"
                | "MOV"
                | "AOV"
                | "SOV"
                | "SDV"
                | "BDV"
                | "ESDV"
                | "ESV"
                | "SSV"
                | "UZ"
                | "FV"
                | "PV"
                | "LV"
                | "TV"
                | "CV"
                | "PCV"
                | "FCV"
                | "LCV"
                | "TCV"
                | "PDV"
                | "PDCV"
                | "PSV"
                | "PRV"
                | "PSE"
                | "RD"
                | "NRV"
                | "CHV"
                | "CHK"
                | "BV"
                | "GV"
                | "MV"
                | "ZS"
                | "ZSC"
                | "ZSO"
                | "ZSL"
                | "ZSH"
                | "HS"
                | "XY"
                | "UY"
        )
    }

    /// Extrai o código de área de processo (2 dígitos) de uma tag (ex.: `PIT-2401` -> área `24`)
    /// e devolve a descrição da tabela `naming_convention.process_area_codes`.
    pub fn process_area_for_tag(&self, tag: &str) -> Option<(String, &ProcessAreaEntry)> {
        let digits: String = tag
            .split('-')
            .skip(1)
            .find_map(|seg| {
                let d: String = seg.chars().take_while(char::is_ascii_digit).collect();
                (d.len() >= 4).then_some(d)
            })
            .unwrap_or_default();
        let area_code = digits.get(..2)?;
        self.naming_convention
            .process_area_codes
            .get(area_code)
            .map(|entry| (area_code.to_string(), entry))
    }

    /// Verifica se o nome da tela segue `naming_convention.display_name_regex`
    /// (ex.: `L2-24-PRO-001` ou `L3-2420C-PKG-001`).
    pub fn is_valid_display_name(&self, name: &str) -> bool {
        static DEFAULT_RE: OnceLock<Option<Regex>> = OnceLock::new();
        let pattern = self.naming_convention.display_name_regex.as_str();
        if pattern == default_hmi_rules().naming_convention.display_name_regex {
            return DEFAULT_RE
                .get_or_init(|| Regex::new(pattern).ok())
                .as_ref()
                .is_some_and(|re| re.is_match(name.trim()));
        }
        Regex::new(pattern)
            .map(|re| re.is_match(name.trim()))
            .unwrap_or(false)
    }

    /// Audita uma lista de instrumentos `(tag, function, unit)` contra todos os critérios QA de
    /// `experion_asm_rules.json` (limites de objetos/grupos, comprimento de tag, unidades, segurança e áreas).
    pub fn audit_instruments(
        &self,
        display_name: &str,
        items: &[(String, String, String)],
    ) -> HmiComplianceReport {
        let max_chars = self.typography.styles.tagname.max_chars;
        let rec_chars = self.typography.styles.tagname.recommended_chars;
        let limits = &self.qa_performance_limits;

        let mut tagnames_over_max = Vec::new();
        let mut tagnames_over_recommended = Vec::new();
        let mut non_whitelisted_units_set = BTreeSet::new();
        let mut missing_eu_count = 0usize;
        let mut safety_actuators_neutralized = 0usize;
        let mut areas_set = BTreeSet::new();

        for (tag, function, unit) in items {
            let display_tag = if function.trim().is_empty() {
                tag.trim()
            } else {
                function.trim()
            };
            let len = display_tag.chars().count();
            if len > max_chars {
                tagnames_over_max.push(display_tag.to_string());
            } else if len > rec_chars {
                tagnames_over_recommended.push(display_tag.to_string());
            }

            if unit.trim().is_empty() {
                if self.safety_actuator_label(tag).is_none()
                    && self.safety_actuator_label(display_tag).is_none()
                    && !self.is_discrete_valve_or_actuator_tag(tag)
                    && !self.is_discrete_valve_or_actuator_tag(display_tag)
                {
                    missing_eu_count += 1;
                }
            } else if !self.is_whitelisted_unit(unit) {
                non_whitelisted_units_set.insert(unit.trim().to_string());
            }

            if self.safety_actuator_label(tag).is_some()
                || self.safety_actuator_label(display_tag).is_some()
            {
                safety_actuators_neutralized += 1;
            }

            if let Some((code, entry)) = self.process_area_for_tag(tag) {
                areas_set.insert(format!("{code} — {}: {}", entry.group, entry.name));
            }
        }

        let data_bound_objects = items.len();
        let estimated_groups = items.len() + 2;
        let estimated_total_objects = items.len().saturating_mul(5) + 6;
        let non_whitelisted_units: Vec<String> = non_whitelisted_units_set.into_iter().collect();

        let compliant = data_bound_objects <= limits.max_data_bound_objects
            && estimated_total_objects <= limits.max_total_objects
            && estimated_groups <= limits.max_groups_and_embedded_shapes
            && tagnames_over_max.is_empty()
            && non_whitelisted_units.is_empty();

        HmiComplianceReport {
            profile_id: self.profile_id.clone(),
            document_number: self.metadata.document_number.clone(),
            revision: self.metadata.revision.clone(),
            data_bound_objects,
            max_data_bound_objects: limits.max_data_bound_objects,
            estimated_total_objects,
            max_total_objects: limits.max_total_objects,
            estimated_groups,
            max_groups_and_embedded_shapes: limits.max_groups_and_embedded_shapes,
            tagnames_over_max,
            tagnames_over_recommended,
            non_whitelisted_units,
            missing_eu_count,
            safety_actuators_neutralized,
            detected_areas: areas_set.into_iter().collect(),
            display_name_valid: self.is_valid_display_name(display_name),
            compliant,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_hmi_rules_parse_and_match_spec() {
        let r = default_hmi_rules();
        assert_eq!(r.profile_id, "experion_pks_asm_isa101");
        assert_eq!(r.palette.neutral.display_background.hex_or(""), "#C0C0C0");
        assert_eq!(
            r.palette.neutral.object_frame_background.hex_or(""),
            "#DDDDDD"
        );
        assert_eq!(r.palette.neutral.process_lines.hex_or(""), "#5F5F5F");
        assert_eq!(
            r.palette.neutral.safety_actuator_neutral.hex_or(""),
            "#CECECE"
        );
        assert_eq!(r.geometry_and_crop.official_template_px.width, 1908);
        assert_eq!(r.geometry_and_crop.official_template_px.height, 1032);
        assert_eq!(r.qa_performance_limits.max_data_bound_objects, 700);
    }

    #[test]
    fn decimal_precision_rules_follow_d3_d2_d1_d0() {
        let r = default_hmi_rules();
        assert_eq!(r.format_process_value(0.4567), "0.457"); // D3
        assert_eq!(r.format_process_value(5.236), "5.24"); // D2
        assert_eq!(r.format_process_value(42.68), "42.7"); // D1
        assert_eq!(r.format_process_value(1250.4), "1250"); // D0, no thousands separator
        assert_eq!(r.format_process_value(f64::NAN), "------");
    }

    #[test]
    fn process_area_safety_actuator_and_qa_audit_work() {
        let r = default_hmi_rules();
        assert_eq!(r.safety_actuator_label("SDV-2401-01"), Some("PSD"));
        assert_eq!(r.safety_actuator_label("BDV-2401-02"), Some("ESD"));
        assert_eq!(r.safety_actuator_label("UZ-2410C-01"), Some("ESD"));
        assert_eq!(r.safety_actuator_label("PGD-5100-01"), Some("FGS"));
        assert_eq!(r.safety_actuator_label("PIT-2401-01"), None);

        let (area_code, area) = r
            .process_area_for_tag("PIT-2401-01")
            .expect("area 24 conhecida");
        assert_eq!(area_code, "24");
        assert!(area.name.contains("HP Compression"));

        assert!(r.is_valid_display_name("L2-24-PRO-001"));
        assert!(r.is_valid_display_name("L3-2420C-PKG-001"));
        assert!(!r.is_valid_display_name("random_screen.pdf"));

        assert!(r.is_whitelisted_unit("barg"));
        assert!(r.is_whitelisted_unit("MMSCFD"));
        assert!(r.is_whitelisted_unit("LEL%"));
        assert!(!r.is_whitelisted_unit("xyz_invalid"));

        let report = r.audit_instruments(
            "L2-24-PRO-001",
            &[
                ("PIT-2401-01".into(), "PI-2401-01".into(), "barg".into()),
                ("SDV-2401-02".into(), "SDV-2401-02".into(), "".into()),
            ],
        );
        assert!(report.compliant);
        assert!(report.display_name_valid);
        assert_eq!(report.safety_actuators_neutralized, 1);
        assert_eq!(report.detected_areas.len(), 1);
    }

    #[test]
    fn large_values_never_truncate_magnitude_and_unit_prefixed_safety_tags_match() {
        let r = default_hmi_rules();
        let big = r.format_process_value(12_345_678.0);
        assert_ne!(big, "1234567");
        assert!(big == "1.2e7" || big == "12345678");
        assert_eq!(r.safety_actuator_label("10-SDV-2401-01"), Some("PSD"));
        assert_eq!(r.safety_actuator_label("04-BDV-1001-02"), Some("ESD"));
    }
}
