//! Ponte entre a base de tags e a geração de telas HMI normalizadas conforme o perfil
//! UARU FPSO / ASM Silver / ISA-101 (`uaru_rules.json` — `4103-50-6200-G18-0007-001` Rev AB1).
//!
//! Aplica paleta neutra ASM Silver (`#C0C0C0`), caixas de dados `#DDDDDD`, preenchimento 2D
//! plano `#DCDCDC` (sem gradientes 3D nem linhas piscantes), tipografia `Arial` / `Liberation Sans`,
//! precisão decimal `D3`/`D2`/`D1`/`D0`, atuadores de segurança PROC-08 neutralizados (`#CECECE`)
//! e geometria oficial `1908×1032`.

use crate::model::{AlarmLimit, AlarmLimits, TagDatabase, TagRecord, TagStatus};
use crate::uaru_rules::{default_uaru_rules, UaruRules};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Severidade ISA-101 / ISA-18.2 de um indicador de alarme na tela normalizada.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AlarmSeverity {
    /// Trip / prioridade urgente (LL, HH).
    CriticalTrip,
    /// Alarme operacional (L, H).
    WarningAlarm,
}

/// Indicador de limite de alarme associado a um nível (LL, L, H ou HH).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AlarmIndicator {
    pub level: String,
    pub severity: AlarmSeverity,
    pub limit: AlarmLimit,
    pub label: String,
    pub color_hex: String,
}

/// Elemento gráfico padronizado (faceplate ASM/ISA-101) pronto para renderização em tela HMI.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NormalizedTagFaceplate {
    pub tag: String,
    pub function_tag: Option<String>,
    pub description: String,
    pub engineering_unit: String,
    /// Valor de processo formatado conforme regras decimais `D3/D2/D1/D0` (`uaru_rules.json`) ou `"------"`.
    pub process_value_preview: String,
    pub alarms: AlarmLimits,
    /// Faixa normal de operação `(L, H)` quando ambos os limites são numéricos.
    pub normal_band: Option<(f64, f64)>,
    /// Faixa operacional completa `(min, max)` considerando todos os limites numéricos presentes.
    pub operational_range: Option<(f64, f64)>,
    pub alarm_indicators: Vec<AlarmIndicator>,
    pub status: TagStatus,
    pub extra_columns: BTreeMap<String, String>,
}

/// Modelo estruturado de uma tela HMI normalizada gerada diretamente a partir do P&ID ou base de tags.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NormalizedScreenModel {
    pub title: String,
    pub faceplates: Vec<NormalizedTagFaceplate>,
}

/// Constrói um [`NormalizedTagFaceplate`] a partir de um [`TagRecord`], aplicando as regras
/// decimais `D3/D2/D1/D0` e paleta oficial de alarmes (`#EE3124` / `#FFC627` / `#00BFBF`).
pub fn faceplate_from_record(rec: &TagRecord) -> NormalizedTagFaceplate {
    let rules = default_uaru_rules();
    let normal_band = rec.alarms.normal_operating_band();
    let operational_range = rec.alarms.operational_range();

    let process_value_preview = match normal_band {
        Some((low, high)) => rules.format_process_value((low + high) * 0.5),
        None => match operational_range {
            Some((lo, hi)) => rules.format_process_value((lo + hi) * 0.5),
            None => "------".to_string(),
        },
    };

    let urgent_hex = rules.palette.abnormal_alarms.urgent_alarm.hex_or("#EE3124");
    let high_hex = rules.palette.abnormal_alarms.high_alarm.hex_or("#FFC627");
    let low_hex = rules.palette.abnormal_alarms.low_alarm.hex_or("#00BFBF");

    let mut alarm_indicators = Vec::new();
    let specs: [(&'static str, Option<&AlarmLimit>, AlarmSeverity, &str); 4] = [
        (
            "LL",
            rec.alarms.ll.as_ref(),
            AlarmSeverity::CriticalTrip,
            urgent_hex,
        ),
        (
            "L",
            rec.alarms.l.as_ref(),
            AlarmSeverity::WarningAlarm,
            low_hex,
        ),
        (
            "H",
            rec.alarms.h.as_ref(),
            AlarmSeverity::WarningAlarm,
            high_hex,
        ),
        (
            "HH",
            rec.alarms.hh.as_ref(),
            AlarmSeverity::CriticalTrip,
            urgent_hex,
        ),
    ];

    for (level, limit_opt, severity, color_hex) in specs {
        if let Some(limit) = limit_opt {
            alarm_indicators.push(AlarmIndicator {
                level: level.to_string(),
                severity,
                limit: limit.clone(),
                label: format!("{level}: {}", limit.display_label()),
                color_hex: color_hex.to_string(),
            });
        }
    }

    NormalizedTagFaceplate {
        tag: rec.tag.clone(),
        function_tag: rec.function_tag().map(ToString::to_string),
        description: rec.description.clone(),
        engineering_unit: rec.engineering_unit.clone(),
        process_value_preview,
        alarms: rec.alarms.clone(),
        normal_band,
        operational_range,
        alarm_indicators,
        status: rec.status.clone(),
        extra_columns: rec.extra_columns.clone(),
    }
}

/// Constrói um modelo de tela normalizada a partir de um subconjunto de tags.
pub fn build_screen_from_tags(title: &str, tags: &[&TagRecord]) -> NormalizedScreenModel {
    NormalizedScreenModel {
        title: title.to_string(),
        faceplates: tags.iter().map(|r| faceplate_from_record(r)).collect(),
    }
}

/// Constrói uma tela normalizada a partir de todos os tags ativos da base (com limite máximo opcional).
pub fn build_active_screen_from_db(
    title: &str,
    db: &TagDatabase,
    limit: Option<usize>,
) -> NormalizedScreenModel {
    let iter = db.iter().filter(|r| r.status == TagStatus::Active);
    let selected: Vec<&TagRecord> = match limit {
        Some(max) => iter.take(max).collect(),
        None => iter.collect(),
    };
    build_screen_from_tags(title, &selected)
}

/// Renderiza uma tela HMI normalizada em estrita conformidade com `uaru_rules.json`:
/// - Fundo obrigatório ASM Silver (`#C0C0C0`), zero gradientes 3D, zero linhas piscantes;
/// - Dimensão oficial `1908×1032` px (expande verticalmente caso haja muitos faceplates);
/// - Barra de título `#DDDDDD`, `Arial` Bold 16pt `#000000` centralizada;
/// - Tagname em `Arial` Bold 10pt `#808080`, unidade de engenharia sempre visível em `Arial` 10pt `#000000`;
/// - Caixa de valor PV `#DDDDDD`, `Arial` Regular 12pt `#000000`, sem separador de milhares (`D3/D2/D1/D0`);
/// - Linhas de processo `#5F5F5F` (3px principal / 1px tracejado curto para sinal de instrumento);
/// - Atuadores de segurança PROC-08 (`BDV`/`SDV`/`ESDV`/`UZ`/`FGS`) neutralizados em `#CECECE` com rótulo `#000000`;
/// - Estado normal 100% neutro (sem cores anormais de alarme decorativas no fundo estático).
pub fn render_uaru_screen_svg(screen: &NormalizedScreenModel, rules: &UaruRules) -> String {
    let p = &rules.palette.neutral;
    let display_bg = p.display_background.hex_or("#C0C0C0");
    let frame_bg = p.object_frame_background.hex_or("#DDDDDD");
    let equip_fill = p.equipment_fill.hex_or("#DCDCDC");
    let tag_color = p.tagname_text.hex_or("#808080");
    let static_text = p.static_text.hex_or("#000000");
    let line_color = rules.drawing_rules.line_color_hex.as_str();
    let ce_normal = p.ce_matrix_normal.hex_or("#ADADAD");
    let safety_fill = rules
        .safety_topology_proc08
        .neutral_actuator_fill_hex
        .as_str();
    let safety_text = rules
        .safety_topology_proc08
        .neutral_actuator_text_hex
        .as_str();
    let font_stack = rules.font_family_stack();

    let title_pt = rules.typography.styles.display_title.size_pt;
    let tag_pt = rules.typography.styles.tagname.size_pt;
    let tag_max_chars = rules.typography.styles.tagname.max_chars;
    let eu_pt = rules.typography.styles.static_and_eu.size_pt;
    let pv_pt = rules.typography.styles.dynamic_pv_sp_op.size_pt;
    let main_line_px = rules.drawing_rules.main_process_line_px;
    let signal_line_px = rules.drawing_rules.instrument_signal_line_px;

    let template_w = f64::from(rules.geometry_and_crop.official_template_px.width);
    let template_h = f64::from(rules.geometry_and_crop.official_template_px.height);

    let cols: usize = 6;
    let margin = 28.0_f64;
    let gap = 18.0_f64;
    let header_h = 56.0_f64;
    let bus_band_h = 26.0_f64;
    let card_w = ((template_w - margin * 2.0 - (cols - 1) as f64 * gap) / cols as f64).floor();
    let card_h = 152.0_f64;

    let count = screen.faceplates.len();
    let rows = count.div_ceil(cols).max(1);
    let width = template_w;
    let content_h = header_h
        + bus_band_h
        + margin * 2.0
        + rows as f64 * (card_h + 22.0)
        + (rows.saturating_sub(1)) as f64 * gap;
    let height = content_h.max(template_h);

    let audit_items: Vec<(String, String, String)> = screen
        .faceplates
        .iter()
        .map(|fp| {
            (
                fp.tag.clone(),
                fp.function_tag.clone().unwrap_or_default(),
                fp.engineering_unit.clone(),
            )
        })
        .collect();
    let compliance = rules.audit_instruments(&screen.title, &audit_items);

    let mut svg = String::with_capacity(4096 + count * 1100);
    svg.push_str(&format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width:.0}\" height=\"{height:.0}\" viewBox=\"0 0 {width:.0} {height:.0}\" data-profile=\"{}\" data-doc=\"{}\" data-rev=\"{}\">",
        escape_xml(&rules.profile_id),
        escape_xml(&rules.metadata.document_number),
        escape_xml(&rules.metadata.revision)
    ));

    // Fundo obrigatório ASM Silver (#C0C0C0), flat 2D (sem gradientes 3D).
    svg.push_str(&format!(
        "<rect x=\"0\" y=\"0\" width=\"{width:.0}\" height=\"{height:.0}\" fill=\"{display_bg}\" />"
    ));

    // Barra de título (#DDDDDD, Arial Bold 16pt #000000, centralizada).
    let escaped_title = escape_xml(&screen.title);
    let area_hint = compliance
        .detected_areas
        .first()
        .map(|a| format!(" | {a}"))
        .unwrap_or_default();
    svg.push_str(&format!(
        "<rect x=\"0\" y=\"0\" width=\"{width:.0}\" height=\"{header_h:.0}\" fill=\"{frame_bg}\" stroke=\"{line_color}\" stroke-width=\"1\" />"
    ));
    svg.push_str(&format!(
        "<text x=\"{:.1}\" y=\"30\" text-anchor=\"middle\" font-family=\"{font_stack}\" font-size=\"{title_pt}\" font-weight=\"bold\" fill=\"{static_text}\">{escaped_title}</text>",
        width * 0.5
    ));
    svg.push_str(&format!(
        "<text x=\"{:.1}\" y=\"47\" text-anchor=\"middle\" font-family=\"{font_stack}\" font-size=\"{eu_pt}\" fill=\"{tag_color}\">UARU ASM/ISA-101 ({} Rev {}) · {count} objects (limit {}){}</text>",
        width * 0.5,
        escape_xml(&rules.metadata.document_number),
        escape_xml(&rules.metadata.revision),
        rules.qa_performance_limits.max_data_bound_objects,
        escape_xml(&area_hint)
    ));

    // Barramento principal de processo por linha (#5F5F5F, 3px, fluxo esquerda -> direita).
    for row in 0..rows {
        let bus_y = header_h + margin + row as f64 * (card_h + 22.0 + gap) + 8.0;
        svg.push_str(&format!(
            "<line x1=\"{margin:.1}\" y1=\"{bus_y:.1}\" x2=\"{:.1}\" y2=\"{bus_y:.1}\" stroke=\"{line_color}\" stroke-width=\"{main_line_px}\" />",
            width - margin
        ));
    }

    for (idx, fp) in screen.faceplates.iter().enumerate() {
        let col = idx % cols;
        let row = idx / cols;
        let x = margin + col as f64 * (card_w + gap);
        let bus_y = header_h + margin + row as f64 * (card_h + 22.0 + gap) + 8.0;
        let y = bus_y + 14.0;

        let tag_xml = escape_xml(&fp.tag);
        let unit_xml = escape_xml(&fp.engineering_unit);
        let desc_short = truncate_chars(&fp.description, 36);
        let desc_xml = escape_xml(&desc_short);
        let pv_xml = escape_xml(&fp.process_value_preview);

        let safety_label = rules.safety_actuator_label(&fp.tag).or_else(|| {
            fp.function_tag
                .as_deref()
                .and_then(|ft| rules.safety_actuator_label(ft))
        });

        svg.push_str(&format!(
            "<g data-tag=\"{tag_xml}\" data-unit=\"{unit_xml}\">"
        ));

        // Linha de sinal de instrumento (#5F5F5F, 1px, short_dashed) conectando ao barramento.
        let drop_x = x + card_w * 0.5;
        svg.push_str(&format!(
            "<line x1=\"{drop_x:.1}\" y1=\"{bus_y:.1}\" x2=\"{drop_x:.1}\" y2=\"{y:.1}\" stroke=\"{line_color}\" stroke-width=\"{signal_line_px}\" stroke-dasharray=\"4 3\" />"
        ));

        // Moldura 2D plana do equipamento / faceplate (#DCDCDC, borda #5F5F5F).
        svg.push_str(&format!(
            "<rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{card_w:.1}\" height=\"{card_h:.1}\" fill=\"{equip_fill}\" stroke=\"{line_color}\" stroke-width=\"1\" />"
        ));

        // Tagname (Arial Bold 10pt #808080, respeitando limite de 16 caracteres).
        let primary_label = match &fp.function_tag {
            Some(ft) if ft != &fp.tag => format!("{} ({})", fp.tag, ft),
            _ => fp.tag.clone(),
        };
        let shown_tag = if primary_label.chars().count() > tag_max_chars + 10 {
            truncate_chars(&primary_label, tag_max_chars + 10)
        } else {
            primary_label
        };
        svg.push_str(&format!(
            "<text x=\"{:.1}\" y=\"{:.1}\" font-family=\"{font_stack}\" font-size=\"{tag_pt}\" font-weight=\"bold\" fill=\"{tag_color}\">{}</text>",
            x + 10.0,
            y + 20.0,
            escape_xml(&shown_tag)
        ));

        // Atuador de segurança PROC-08 neutralizado (#CECECE + texto #000000, nunca deletado).
        if let Some(act_lbl) = safety_label {
            let ax = x + card_w - 48.0;
            let ay = y + 7.0;
            svg.push_str(&format!(
                "<rect x=\"{ax:.1}\" y=\"{ay:.1}\" width=\"38\" height=\"18\" fill=\"{safety_fill}\" stroke=\"{line_color}\" stroke-width=\"1\" />"
            ));
            svg.push_str(&format!(
                "<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\" font-family=\"{font_stack}\" font-size=\"9\" font-weight=\"bold\" fill=\"{safety_text}\">{act_lbl}</text>",
                ax + 19.0,
                ay + 12.5
            ));
        }

        // Descrição estática (Arial Regular 10pt #000000).
        svg.push_str(&format!(
            "<text x=\"{:.1}\" y=\"{:.1}\" font-family=\"{font_stack}\" font-size=\"9\" fill=\"{static_text}\">{desc_xml}</text>",
            x + 10.0,
            y + 35.0
        ));

        // Caixa dinâmica de PV (#DDDDDD, Arial Regular 12pt #000000) + EU sempre visível (Arial 10pt #000000).
        let pv_box_w = (card_w - 94.0).max(110.0);
        svg.push_str(&format!(
            "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{pv_box_w:.1}\" height=\"28\" fill=\"{frame_bg}\" stroke=\"{line_color}\" stroke-width=\"1\" />",
            x + 10.0,
            y + 44.0
        ));
        svg.push_str(&format!(
            "<text x=\"{:.1}\" y=\"{:.1}\" font-family=\"{font_stack}\" font-size=\"{pv_pt}\" fill=\"{static_text}\">{pv_xml}</text>",
            x + 18.0,
            y + 63.0
        ));
        svg.push_str(&format!(
            "<text x=\"{:.1}\" y=\"{:.1}\" font-family=\"{font_stack}\" font-size=\"{eu_pt}\" fill=\"{static_text}\">{unit_xml}</text>",
            x + 16.0 + pv_box_w,
            y + 63.0
        ));

        // Escala analógica neutra ASM (preserva escala S1 sem cor anormal estática).
        let bar_x = x + 10.0;
        let bar_y = y + 82.0;
        let bar_w = card_w - 20.0;
        let bar_h = 12.0;
        svg.push_str(&format!(
            "<rect x=\"{bar_x:.1}\" y=\"{bar_y:.1}\" width=\"{bar_w:.1}\" height=\"{bar_h:.1}\" fill=\"{display_bg}\" stroke=\"{line_color}\" stroke-width=\"0.8\" />"
        ));
        if let Some((min_v, max_v)) = fp.operational_range {
            let span = (max_v - min_v).max(1e-6);
            if let Some((low, high)) = fp.normal_band {
                let nb_x = bar_x + ((low - min_v) / span).clamp(0.0, 1.0) * bar_w;
                let nb_w =
                    (((high - low) / span).clamp(0.05, 1.0) * bar_w).min(bar_x + bar_w - nb_x);
                svg.push_str(&format!(
                    "<rect x=\"{nb_x:.1}\" y=\"{bar_y:.1}\" width=\"{nb_w:.1}\" height=\"{bar_h:.1}\" fill=\"{ce_normal}\" />"
                ));
            }
            for limit_opt in [&fp.alarms.ll, &fp.alarms.l, &fp.alarms.h, &fp.alarms.hh] {
                if let Some(v) = limit_opt.as_ref().and_then(AlarmLimit::as_number) {
                    let tx = bar_x + ((v - min_v) / span).clamp(0.0, 1.0) * bar_w;
                    svg.push_str(&format!(
                        "<line x1=\"{tx:.1}\" y1=\"{:.1}\" x2=\"{tx:.1}\" y2=\"{:.1}\" stroke=\"{line_color}\" stroke-width=\"1.5\" />",
                        bar_y - 2.0,
                        bar_y + bar_h + 2.0
                    ));
                }
            }
        }

        // Limites configurados (LL, L, H, HH) em paleta neutra ASM (#DDDDDD/#C0C0C0 + texto #000000):
        // cores de alarme (#EE3124, #FFC627, #00BFBF) são reservadas apenas para condição anormal ativa.
        let badge_y = y + 106.0;
        let badge_gap = 6.0;
        let badge_w = ((card_w - 20.0 - 3.0 * badge_gap) / 4.0).floor();
        for (bi, (lvl, limit_opt)) in [
            ("LL", &fp.alarms.ll),
            ("L", &fp.alarms.l),
            ("H", &fp.alarms.h),
            ("HH", &fp.alarms.hh),
        ]
        .iter()
        .enumerate()
        {
            let bx = x + 10.0 + bi as f64 * (badge_w + badge_gap);
            let (fill, txt_color, lbl) = match limit_opt {
                Some(lim) => (
                    frame_bg,
                    static_text,
                    format!("{lvl}:{}", truncate_chars(&lim.display_label(), 6)),
                ),
                None => (display_bg, tag_color, format!("{lvl}:—")),
            };
            svg.push_str(&format!(
                "<rect x=\"{bx:.1}\" y=\"{badge_y:.1}\" width=\"{badge_w:.1}\" height=\"24\" fill=\"{fill}\" stroke=\"{line_color}\" stroke-width=\"0.8\" />"
            ));
            svg.push_str(&format!(
                "<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\" font-family=\"{font_stack}\" font-size=\"8.5\" font-weight=\"bold\" fill=\"{txt_color}\">{}</text>",
                bx + badge_w * 0.5,
                badge_y + 15.0,
                escape_xml(&lbl)
            ));
        }

        svg.push_str(&format!(
            "<title>Tag: {tag_xml} | {desc_xml} | Unit: {unit_xml} | Alarms: {}</title></g>",
            escape_xml(&fp.alarms.summary())
        ));
    }

    svg.push_str("</svg>");
    svg
}

/// Renderiza tela HMI normalizada usando as regras oficiais embutidas UARU ASM Silver / ISA-101.
pub fn render_normalized_screen_svg(screen: &NormalizedScreenModel, _dark: bool) -> String {
    render_uaru_screen_svg(screen, default_uaru_rules())
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    let mut chars = s.chars();
    let collected: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{collected}…")
    } else {
        collected
    }
}

fn escape_xml(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uaru_svg_enforces_asm_silver_palette_template_and_proc08_neutralization() {
        let mut r1 = TagRecord::new(
            "PIT-2482-01",
            "HP2 Compressor Suction Pressure",
            "barg",
            AlarmLimits {
                ll: Some(AlarmLimit::Value(1.5)),
                l: Some(AlarmLimit::Value(3.0)),
                h: Some(AlarmLimit::Value(12.0)),
                hh: Some(AlarmLimit::Value(15.0)),
            },
            "test",
            TagStatus::Active,
        );
        r1.extra_columns
            .insert("Function Tag".into(), "PI-2482-01".into());
        let r2 = TagRecord::new(
            "SDV-2482-02",
            "Suction Shutdown Valve",
            "",
            AlarmLimits::default(),
            "test",
            TagStatus::Active,
        );

        let screen = build_screen_from_tags("L2-24-PRO-001", &[&r1, &r2]);
        let svg = render_uaru_screen_svg(&screen, default_uaru_rules());

        assert!(svg.contains("width=\"1908\""));
        assert!(svg.contains("fill=\"#C0C0C0\""));
        assert!(svg.contains("fill=\"#DDDDDD\""));
        assert!(svg.contains("fill=\"#DCDCDC\""));
        assert!(svg.contains("fill=\"#CECECE\""));
        assert!(svg.contains("stroke=\"#5F5F5F\""));
        assert!(svg.contains("stroke-dasharray=\"4 3\""));
        assert!(svg.contains("Arial, 'Liberation Sans', sans-serif"));
        assert!(svg.contains(">PSD<"));
        // Normal static display must never paint decorative 3D gradients or abnormal alarm colors
        assert!(!svg.contains("linearGradient"));
        assert!(!svg.contains("#EE3124"));
        assert!(!svg.contains("#FFC627"));
        assert!(!svg.contains("#00BFBF"));
        // D2 precision for midpoint (3.0 + 12.0)/2 = 7.50
        assert!(svg.contains(">7.50<"));
    }
}
