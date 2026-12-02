//! Ponte entre a base de tags e a geração de telas HMI normalizadas (ISA-101).
//!
//! Fornece faceplates padronizados com identificação do tag, descrição, unidade de
//! engenharia, valor de processo, faixa normal de operação, limites operacionais e
//! indicadores visuais de alarme (LL, L, H, HH), além de renderização SVG direta.

use crate::model::{AlarmLimit, AlarmLimits, TagDatabase, TagRecord, TagStatus};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Severidade ISA-101 de um indicador de alarme na tela normalizada.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AlarmSeverity {
    /// Trip / prioridade crítica (LL, HH).
    CriticalTrip,
    /// Alarme operacional (L, H).
    WarningAlarm,
}

/// Indicador visual de alarme associado a um nível (LL, L, H ou HH).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AlarmIndicator {
    pub level: String,
    pub severity: AlarmSeverity,
    pub limit: AlarmLimit,
    pub label: String,
    pub color_hex: String,
}

/// Elemento gráfico padronizado (faceplate ISA-101) pronto para renderização em tela HMI.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NormalizedTagFaceplate {
    pub tag: String,
    pub function_tag: Option<String>,
    pub description: String,
    pub engineering_unit: String,
    /// Valor de processo formatado para prévia de engenharia (ponto médio da faixa normal ou `"---.-"`).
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

/// Modelo estruturado de uma tela HMI normalizada gerada diretamente a partir da base de tags.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NormalizedScreenModel {
    pub title: String,
    pub faceplates: Vec<NormalizedTagFaceplate>,
}

/// Constrói um [`NormalizedTagFaceplate`] a partir de um [`TagRecord`] da base.
pub fn faceplate_from_record(rec: &TagRecord) -> NormalizedTagFaceplate {
    let normal_band = rec.alarms.normal_operating_band();
    let operational_range = rec.alarms.operational_range();

    let process_value_preview = match normal_band {
        Some((low, high)) => format!("{:.1}", (low + high) * 0.5),
        None => match operational_range {
            Some((lo, hi)) => format!("{:.1}", (lo + hi) * 0.5),
            None => "---.-".to_string(),
        },
    };

    let mut alarm_indicators = Vec::new();
    let specs: [(
        &'static str,
        Option<&AlarmLimit>,
        AlarmSeverity,
        &'static str,
    ); 4] = [
        (
            "LL",
            rec.alarms.ll.as_ref(),
            AlarmSeverity::CriticalTrip,
            "#D9383A",
        ),
        (
            "L",
            rec.alarms.l.as_ref(),
            AlarmSeverity::WarningAlarm,
            "#D9822B",
        ),
        (
            "H",
            rec.alarms.h.as_ref(),
            AlarmSeverity::WarningAlarm,
            "#D9822B",
        ),
        (
            "HH",
            rec.alarms.hh.as_ref(),
            AlarmSeverity::CriticalTrip,
            "#D9383A",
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

/// Constrói um modelo de tela normalizada a partir de um subconjunto de tags da base.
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

/// Renderiza uma tela HMI normalizada (ISA-101 de alto desempenho) em SVG vetorial limpo.
///
/// Cada cartão inclui:
/// - Identificação do tag (e `Function Tag` quando presente);
/// - Descrição truncada de forma legível;
/// - Campo de valor de processo (PV) + unidade de engenharia;
/// - Barra analógica com faixa normal de operação (`L..H`) e limites operacionais (`LL..HH`);
/// - Indicadores visuais de alarme (`LL`, `L`, `H`, `HH`).
pub fn render_normalized_screen_svg(screen: &NormalizedScreenModel, dark: bool) -> String {
    let cols: usize = 4;
    let card_w = 240.0_f64;
    let card_h = 152.0_f64;
    let gap = 16.0_f64;
    let margin = 24.0_f64;
    let header_h = 52.0_f64;

    let count = screen.faceplates.len();
    let rows = count.div_ceil(cols).max(1);
    let width = margin * 2.0 + cols as f64 * card_w + (cols.saturating_sub(1)) as f64 * gap;
    let height =
        header_h + margin * 2.0 + rows as f64 * card_h + (rows.saturating_sub(1)) as f64 * gap;

    let (bg, card_bg, card_border, text_main, text_sub, bar_bg, normal_band_fill) = if dark {
        (
            "#181D22", "#222930", "#3D4852", "#E6ECF2", "#9FB0C0", "#2F3942", "#4E6A7D",
        )
    } else {
        (
            "#ECEFF2", "#F8FAFC", "#B8C4CF", "#1E2832", "#52606D", "#DCE3EA", "#9EB4C7",
        )
    };

    let mut svg = String::with_capacity(4096 + count * 900);
    svg.push_str(&format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{:.0}\" height=\"{:.0}\" viewBox=\"0 0 {:.0} {:.0}\">",
        width, height, width, height
    ));
    svg.push_str(&format!(
        "<rect x=\"0\" y=\"0\" width=\"{:.0}\" height=\"{:.0}\" fill=\"{bg}\" />",
        width, height
    ));

    // Cabeçalho da tela normalizada
    let escaped_title = escape_xml(&screen.title);
    svg.push_str(&format!(
        "<rect x=\"0\" y=\"0\" width=\"{:.0}\" height=\"{:.0}\" fill=\"{card_bg}\" stroke=\"{card_border}\" stroke-width=\"1\" />",
        width, header_h
    ));
    svg.push_str(&format!(
        "<text x=\"{:.0}\" y=\"32\" font-family=\"sans-serif\" font-size=\"16\" font-weight=\"bold\" fill=\"{text_main}\">PID2HMI · {escaped_title} ({count} tags)</text>",
        margin
    ));

    for (idx, fp) in screen.faceplates.iter().enumerate() {
        let col = idx % cols;
        let row = idx / cols;
        let x = margin + col as f64 * (card_w + gap);
        let y = header_h + margin + row as f64 * (card_h + gap);

        let tag_xml = escape_xml(&fp.tag);
        let unit_xml = escape_xml(&fp.engineering_unit);
        let desc_short = truncate_chars(&fp.description, 32);
        let desc_xml = escape_xml(&desc_short);
        let pv_xml = escape_xml(&fp.process_value_preview);

        svg.push_str(&format!(
            "<g data-tag=\"{tag_xml}\" data-unit=\"{unit_xml}\">"
        ));
        svg.push_str(&format!(
            "<rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{card_w:.1}\" height=\"{card_h:.1}\" rx=\"6\" fill=\"{card_bg}\" stroke=\"{card_border}\" stroke-width=\"1.2\" />"
        ));

        // Identificação do Tag + Function Tag
        let header_line = match &fp.function_tag {
            Some(ft) if ft != &fp.tag => format!("{tag_xml} ({})", escape_xml(ft)),
            _ => tag_xml.clone(),
        };
        svg.push_str(&format!(
            "<text x=\"{:.1}\" y=\"{:.1}\" font-family=\"sans-serif\" font-size=\"12\" font-weight=\"bold\" fill=\"{text_main}\">{header_line}</text>",
            x + 12.0,
            y + 22.0
        ));

        // Descrição
        svg.push_str(&format!(
            "<text x=\"{:.1}\" y=\"{:.1}\" font-family=\"sans-serif\" font-size=\"9.5\" fill=\"{text_sub}\">{desc_xml}</text>",
            x + 12.0,
            y + 38.0
        ));

        // Valor de processo (PV) + Unidade de Engenharia
        svg.push_str(&format!(
            "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"136\" height=\"28\" rx=\"4\" fill=\"{bar_bg}\" stroke=\"{card_border}\" stroke-width=\"0.8\" />",
            x + 12.0,
            y + 48.0
        ));
        svg.push_str(&format!(
            "<text x=\"{:.1}\" y=\"{:.1}\" font-family=\"monospace\" font-size=\"14\" font-weight=\"bold\" fill=\"{text_main}\">{pv_xml}</text>",
            x + 20.0,
            y + 67.0
        ));
        svg.push_str(&format!(
            "<text x=\"{:.1}\" y=\"{:.1}\" font-family=\"sans-serif\" font-size=\"11\" fill=\"{text_sub}\">{unit_xml}</text>",
            x + 156.0,
            y + 67.0
        ));

        // Barra analógica de faixa normal e limites operacionais
        let bar_x = x + 12.0;
        let bar_y = y + 86.0;
        let bar_w = card_w - 24.0;
        let bar_h = 14.0;
        svg.push_str(&format!(
            "<rect x=\"{bar_x:.1}\" y=\"{bar_y:.1}\" width=\"{bar_w:.1}\" height=\"{bar_h:.1}\" rx=\"3\" fill=\"{bar_bg}\" />"
        ));

        if let Some((min_v, max_v)) = fp.operational_range {
            let span = (max_v - min_v).max(1e-6);
            if let Some((low, high)) = fp.normal_band {
                let nb_x = bar_x + ((low - min_v) / span).clamp(0.0, 1.0) * bar_w;
                let nb_w =
                    (((high - low) / span).clamp(0.05, 1.0) * bar_w).min(bar_x + bar_w - nb_x);
                svg.push_str(&format!(
                    "<rect x=\"{nb_x:.1}\" y=\"{bar_y:.1}\" width=\"{nb_w:.1}\" height=\"{bar_h:.1}\" fill=\"{normal_band_fill}\" />"
                ));
            }
            for (limit_opt, color) in [
                (&fp.alarms.ll, "#D9383A"),
                (&fp.alarms.l, "#D9822B"),
                (&fp.alarms.h, "#D9822B"),
                (&fp.alarms.hh, "#D9383A"),
            ] {
                if let Some(v) = limit_opt.as_ref().and_then(AlarmLimit::as_number) {
                    let tx = bar_x + ((v - min_v) / span).clamp(0.0, 1.0) * bar_w;
                    svg.push_str(&format!(
                        "<line x1=\"{tx:.1}\" y1=\"{:.1}\" x2=\"{tx:.1}\" y2=\"{:.1}\" stroke=\"{color}\" stroke-width=\"2\" />",
                        bar_y - 2.0,
                        bar_y + bar_h + 2.0
                    ));
                }
            }
        }

        // Indicadores visuais de alarme (LL, L, H, HH)
        let badge_y = y + 112.0;
        let badge_w = 50.0;
        let badge_gap = 5.0;
        for (bi, (lvl, limit_opt, active_color)) in [
            ("LL", &fp.alarms.ll, "#D9383A"),
            ("L", &fp.alarms.l, "#D9822B"),
            ("H", &fp.alarms.h, "#D9822B"),
            ("HH", &fp.alarms.hh, "#D9383A"),
        ]
        .iter()
        .enumerate()
        {
            let bx = x + 12.0 + bi as f64 * (badge_w + badge_gap);
            let (fill, stroke, txt_color, lbl) = match limit_opt {
                Some(lim) => (
                    *active_color,
                    *active_color,
                    "#FFFFFF",
                    format!("{lvl}:{}", truncate_chars(&lim.display_label(), 5)),
                ),
                None => (bar_bg, card_border, text_sub, format!("{lvl}:—")),
            };
            svg.push_str(&format!(
                "<rect x=\"{bx:.1}\" y=\"{badge_y:.1}\" width=\"{badge_w:.1}\" height=\"24\" rx=\"3\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"0.8\" />"
            ));
            svg.push_str(&format!(
                "<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\" font-family=\"sans-serif\" font-size=\"8.5\" font-weight=\"bold\" fill=\"{txt_color}\">{}</text>",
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
