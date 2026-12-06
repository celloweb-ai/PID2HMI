//! Exportador AVEVA PI Vision:
//! - Fundo estático SVG (validado ≤ 2 MB) + lista de tags CSV/JSON (sem premissa falsa de `data-tag` dinâmico em SVG solto).
//! - Pacote AVEVA PI Vision Custom Symbol (controller AngularJS + template HTML + config HTML) para telas dinâmicas.

use anyhow::{ensure, Result};
use hmi_core::{ExportOptions, Exporter};
use pid_model::{Instrument, PidModel};

/// Limite máximo de tamanho de imagem SVG estática suportado pelo AVEVA PI Vision (2 MB).
pub const PI_VISION_MAX_SVG_BYTES: usize = 2 * 1024 * 1024;

const CANVAS_W: f64 = 1908.0;
const CANVAS_H: f64 = 1032.0;
const MARGIN: f64 = 72.0;

pub struct PiVisionExporter;

/// Entrega de fundo estático ≤ 2 MB acompanhada da lista estruturada de tags para vínculo no PI Vision.
#[derive(Debug, Clone)]
pub struct PiVisionStaticBundle {
    pub background_svg: String,
    pub tags_csv: String,
    pub tags_json: String,
    pub svg_bytes: usize,
    pub tag_count: usize,
}

/// Pacote AVEVA PI Vision Custom Symbol (extensibilidade oficial: AngularJS + HTML).
#[derive(Debug, Clone)]
pub struct PiVisionCustomSymbolPackage {
    pub symbol_name: String,
    pub controller_js: String,
    pub template_html: String,
    pub config_html: String,
    pub readme_txt: String,
}

fn escape_xml(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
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

fn escape_json_str(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn escape_csv_field(value: &str) -> String {
    if value.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

fn sanitize_symbol_name(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches('-');
    if trimmed.is_empty() {
        "pid2hmi-panel".to_string()
    } else {
        trimmed.to_string()
    }
}

fn validate_and_project(instruments: &[&Instrument]) -> Result<Vec<(f64, f64)>> {
    if instruments.is_empty() {
        return Ok(Vec::new());
    }
    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;

    for inst in instruments {
        ensure!(
            inst.x.is_finite() && inst.y.is_finite() && inst.confidence.is_finite(),
            "PI Vision: non-finite coordinates or confidence for {}",
            inst.full_code()
        );
        min_x = min_x.min(inst.x);
        max_x = max_x.max(inst.x);
        min_y = min_y.min(inst.y);
        max_y = max_y.max(inst.y);
    }

    let span_x = max_x - min_x;
    let span_y = max_y - min_y;
    let usable_w = CANVAS_W - 2.0 * MARGIN;
    let usable_h = CANVAS_H - 2.0 * MARGIN;
    let cols = ((instruments.len() as f64).sqrt().ceil() as usize).max(1);
    let rows = instruments.len().div_ceil(cols).max(1);

    let mut coords = Vec::with_capacity(instruments.len());
    for (idx, inst) in instruments.iter().enumerate() {
        let (cx, cy) = if span_x > 1e-6 || span_y > 1e-6 {
            let nx = if span_x > 1e-6 {
                (inst.x - min_x) / span_x
            } else {
                0.5
            };
            let ny = if span_y > 1e-6 {
                1.0 - (inst.y - min_y) / span_y
            } else {
                0.5
            };
            (MARGIN + nx * usable_w, MARGIN + ny * usable_h)
        } else {
            let col = idx % cols;
            let row = idx / cols;
            let nx = if cols > 1 {
                col as f64 / (cols - 1) as f64
            } else {
                0.5
            };
            let ny = if rows > 1 {
                row as f64 / (rows - 1) as f64
            } else {
                0.5
            };
            (MARGIN + nx * usable_w, MARGIN + ny * usable_h)
        };
        coords.push((cx, cy));
    }
    Ok(coords)
}

impl PiVisionExporter {
    /// Gera o pacote de fundo estático (SVG ≤ 2 MB) + lista de tags CSV e JSON.
    ///
    /// No AVEVA PI Vision, arquivos SVG avulsos são importados exclusivamente como imagem
    /// estática de fundo (limite de 2 MB); os vínculos de dados em tempo real devem ser
    /// associados a partir da lista de tags ou via Custom Symbol.
    pub fn export_static_bundle(
        &self,
        model: &PidModel,
        options: &ExportOptions,
    ) -> Result<PiVisionStaticBundle> {
        let instruments = self.filtered_instruments(model, options);
        let coords = validate_and_project(&instruments)?;

        let mut svg = String::with_capacity(2048);
        svg.push_str(&format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
             <!-- AVEVA PI Vision static background SVG (UARU ASM Silver / ISA-101, max 2 MB); live bindings require PI Vision tags or Custom Symbol -->\n\
             <svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{CANVAS_W:.0}\" height=\"{CANVAS_H:.0}\" viewBox=\"0 0 {CANVAS_W:.0} {CANVAS_H:.0}\" data-profile=\"uaru_fpso_experion_r530_ab1\">\n\
             <rect x=\"0\" y=\"0\" width=\"{CANVAS_W:.0}\" height=\"{CANVAS_H:.0}\" fill=\"#C0C0C0\" stroke=\"#5F5F5F\" stroke-width=\"1\" />\n"
        ));

        let mut csv =
            String::from("tag,layer,symbol,x_orig,y_orig,svg_x,svg_y,confidence,origin\n");
        let mut json_items = Vec::with_capacity(instruments.len());

        for (idx, (inst, (cx, cy))) in instruments.iter().zip(coords.iter()).enumerate() {
            let tag = inst.full_code();
            let tag_xml = escape_xml(&tag);
            let bg_id: String = tag
                .chars()
                .map(|c| {
                    if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                        c
                    } else {
                        '_'
                    }
                })
                .collect();
            let bg_id = if bg_id.is_empty() {
                format!("item_{idx}")
            } else {
                bg_id
            };
            let prefix = tag.split('-').next().unwrap_or("");
            let fill = if matches!(prefix, "SDV" | "BDV" | "ESDV" | "ESV" | "UZ") {
                "#CECECE"
            } else {
                "#DCDCDC"
            };
            svg.push_str(&format!(
                "<g id=\"bg_{bg_id}\">\
                 <circle cx=\"{cx:.1}\" cy=\"{cy:.1}\" r=\"20\" fill=\"{fill}\" stroke=\"#5F5F5F\" stroke-width=\"2\" />\
                 <line x1=\"{:.1}\" y1=\"{cy:.1}\" x2=\"{:.1}\" y2=\"{cy:.1}\" stroke=\"#5F5F5F\" stroke-width=\"1\" stroke-dasharray=\"4 3\" />\
                 <text x=\"{cx:.1}\" y=\"{:.1}\" text-anchor=\"middle\" font-family=\"Arial, 'Liberation Sans', sans-serif\" font-size=\"10\" font-weight=\"bold\" fill=\"#808080\">{tag_xml}</text>\
                 </g>\n",
                cx - 18.0,
                cx + 18.0,
                cy - 26.0
            ));

            csv.push_str(&format!(
                "{},{},{},{:.3},{:.3},{:.1},{:.1},{:.2},{}\n",
                escape_csv_field(&tag),
                escape_csv_field(&inst.layer),
                escape_csv_field(&inst.symbol),
                inst.x,
                inst.y,
                cx,
                cy,
                inst.confidence,
                escape_csv_field(&inst.origin),
            ));

            json_items.push(format!(
                "  {{\"tag\":{},\"layer\":{},\"symbol\":{},\"x\":{:.3},\"y\":{:.3},\"svg_x\":{:.1},\"svg_y\":{:.1},\"confidence\":{:.2},\"origin\":{}}}",
                escape_json_str(&tag),
                escape_json_str(&inst.layer),
                escape_json_str(&inst.symbol),
                inst.x,
                inst.y,
                cx,
                cy,
                inst.confidence,
                escape_json_str(&inst.origin),
            ));
        }

        svg.push_str("</svg>\n");
        let svg_bytes = svg.len();
        ensure!(
            svg_bytes <= PI_VISION_MAX_SVG_BYTES,
            "PI Vision: static SVG exceeds 2 MB limit ({svg_bytes} bytes > {PI_VISION_MAX_SVG_BYTES} bytes)"
        );

        let tags_json = format!("[\n{}\n]\n", json_items.join(",\n"));

        Ok(PiVisionStaticBundle {
            background_svg: svg,
            tags_csv: csv,
            tags_json,
            svg_bytes,
            tag_count: instruments.len(),
        })
    }

    /// Gera um pacote AVEVA PI Vision Custom Symbol (AngularJS + template HTML + config HTML)
    /// para exibição dinâmica real de tags no PI Vision.
    pub fn export_custom_symbol_package(
        &self,
        model: &PidModel,
        options: &ExportOptions,
        symbol_name: &str,
    ) -> Result<PiVisionCustomSymbolPackage> {
        let instruments = self.filtered_instruments(model, options);
        let coords = validate_and_project(&instruments)?;
        let safe_name = sanitize_symbol_name(symbol_name);

        let mut js_items = Vec::with_capacity(instruments.len());
        for (idx, (inst, (cx, cy))) in instruments.iter().zip(coords.iter()).enumerate() {
            js_items.push(format!(
                "      {{ index: {idx}, tag: {}, layer: {}, symbol: {}, x: {cx:.1}, y: {cy:.1} }}",
                escape_json_str(&inst.full_code()),
                escape_json_str(&inst.layer),
                escape_json_str(&inst.symbol),
            ));
        }

        let controller_js = format!(
            "(function (PV) {{\n\
             'use strict';\n\n\
             function symbolVis() {{}}\n\
             PV.deriveVisualizationFromBase(symbolVis);\n\n\
             var DEFAULT_INSTRUMENTS = [\n\
             {items}\n\
             ];\n\n\
             var definition = {{\n\
               typeName: '{safe_name}',\n\
               displayName: 'PID2HMI Process Symbol ({safe_name})',\n\
               datasourceBehavior: PV.Extensibility.Enums.DatasourceBehaviors.Multiple,\n\
               visObjectType: symbolVis,\n\
               getDefaultConfig: function () {{\n\
                 return {{\n\
                   DataShape: 'Table',\n\
                   Height: 540,\n\
                   Width: 960,\n\
                   BackgroundColor: '#C0C0C0',\n\
                   NormalStroke: '#5F5F5F',\n\
                   AlertStroke: '#EE3124'\n\
                 }};\n\
               }},\n\
               configOptions: function () {{\n\
                 return [{{\n\
                   title: 'Format PID2HMI Symbol',\n\
                   mode: 'format'\n\
                 }}];\n\
               }}\n\
             }};\n\n\
             symbolVis.prototype.init = function (scope) {{\n\
               scope.instruments = DEFAULT_INSTRUMENTS.map(function (item) {{\n\
                 return Object.assign({{ value: '---', timestamp: '', quality: 'pending' }}, item);\n\
               }});\n\
               this.onDataUpdate = function (data) {{\n\
                 if (!data || !Array.isArray(data.Rows)) {{ return; }}\n\
                 data.Rows.forEach(function (row, idx) {{\n\
                   if (scope.instruments[idx]) {{\n\
                     scope.instruments[idx].value = row.Value;\n\
                     scope.instruments[idx].timestamp = row.Time;\n\
                     scope.instruments[idx].quality = 'live';\n\
                   }}\n\
                 }});\n\
               }};\n\
             }};\n\n\
             PV.symbolCatalog.register(definition);\n\
             }})(window.PIVisualization);\n",
            items = js_items.join(",\n")
        );

        let template_html = format!(
            "<div class=\"pid2hmi-pivision-root\" ng-style=\"{{ 'background': config.BackgroundColor }}\" style=\"width:100%;height:100%;overflow:hidden;\">\n\
             \x20 <svg viewBox=\"0 0 {CANVAS_W:.0} {CANVAS_H:.0}\" style=\"width:100%;height:100%;\">\n\
             \x20   <g ng-repeat=\"inst in instruments track by inst.index\" ng-attr-transform=\"translate({{{{inst.x}}}},{{{{inst.y}}}})\">\n\
             \x20     <circle cx=\"0\" cy=\"0\" r=\"24\" fill=\"#E6EBEF\" ng-attr-stroke=\"{{{{inst.quality === 'live' ? config.NormalStroke : config.AlertStroke}}}}\" stroke-width=\"2\"></circle>\n\
             \x20     <line x1=\"-22\" y1=\"0\" x2=\"22\" y2=\"0\" stroke=\"#5E6A74\" stroke-width=\"1\"></line>\n\
             \x20     <text x=\"0\" y=\"-30\" text-anchor=\"middle\" font-family=\"sans-serif\" font-size=\"11\" font-weight=\"bold\" fill=\"#222B33\">{{{{inst.tag}}}}</text>\n\
             \x20     <text x=\"0\" y=\"5\" text-anchor=\"middle\" font-family=\"monospace\" font-size=\"10\" fill=\"#222B33\">{{{{inst.value}}}}</text>\n\
             \x20   </g>\n\
             \x20 </svg>\n\
             </div>\n"
        );

        let config_html = "<div class=\"c-side-pane t-toolbar\">\n\
            \x20 <span style=\"color:#fff;margin-left:10px;\">PID2HMI Display Style</span>\n\
            </div>\n\
            <div class=\"config-option-format\">\n\
            \x20 <pv-color-picker id=\"bgColor\" ng-model=\"config.BackgroundColor\" config=\"config\" colorkeyword=\"Background\"></pv-color-picker>\n\
            \x20 <pv-color-picker id=\"normalColor\" ng-model=\"config.NormalStroke\" config=\"config\" colorkeyword=\"Normal Stroke\"></pv-color-picker>\n\
            \x20 <pv-color-picker id=\"alertColor\" ng-model=\"config.AlertStroke\" config=\"config\" colorkeyword=\"Alert Stroke\"></pv-color-picker>\n\
            </div>\n"
            .to_string();

        let readme_txt = format!(
            "AVEVA PI Vision Custom Symbol Package (generated by PID2HMI)\n\
             =============================================================\n\
             Symbol Name : {safe_name}\n\
             Tags        : {}\n\n\
             Installation:\n\
             1. Copy sym-{safe_name}.js, sym-{safe_name}-template.html, and sym-{safe_name}-config.html\n\
                into <PIVisionInstallDir>\\Scripts\\app\\editor\\symbols\\ext\\\n\
             2. Clear browser cache and reload PI Vision.\n\
             3. Drag the corresponding PI Points/AF Attributes onto the symbol in the order listed in DEFAULT_INSTRUMENTS.\n\n\
             Note: Standalone SVGs uploaded into PI Vision are static backgrounds only (max 2 MB).\n\
             Use this Custom Symbol package for live data updates.\n",
            instruments.len()
        );

        Ok(PiVisionCustomSymbolPackage {
            symbol_name: safe_name,
            controller_js,
            template_html,
            config_html,
            readme_txt,
        })
    }
}

impl Exporter for PiVisionExporter {
    fn export(&self, model: &PidModel) -> Result<String> {
        self.export_with_options(model, &ExportOptions::default())
    }

    fn export_with_options(&self, model: &PidModel, options: &ExportOptions) -> Result<String> {
        Ok(self.export_static_bundle(model, options)?.background_svg)
    }

    fn target_name(&self) -> &str {
        "pivision"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pid_model::{Decision, Instrument};

    fn model() -> PidModel {
        let mut inst = Instrument::default();
        inst.tag.measured_variable = "F".into();
        inst.tag.modifier = "T".into();
        inst.tag.suffix = "101".into();
        inst.tag.raw = "FT 101".into();
        inst.x = 10.0;
        inst.y = 20.0;
        inst.layer = "INSTRUMENTS".into();
        inst.symbol = "S26".into();
        inst.decision = Some(Decision::Aceito);
        let mut model = PidModel::new();
        model.add_instrument(inst).expect("inst");
        model
    }

    #[test]
    fn static_bundle_is_under_2mb_and_has_no_bogus_data_tag_binding() {
        let bundle = PiVisionExporter
            .export_static_bundle(&model(), &ExportOptions::default())
            .expect("bundle");
        assert!(bundle.svg_bytes <= PI_VISION_MAX_SVG_BYTES);
        assert_eq!(bundle.tag_count, 1);
        assert!(bundle.background_svg.contains("FT-101"));
        assert!(!bundle.background_svg.contains("data-tag="));
        assert!(bundle.tags_csv.contains("FT-101,INSTRUMENTS,S26"));
        assert!(bundle.tags_json.contains("\"tag\":\"FT-101\""));
    }

    #[test]
    fn custom_symbol_package_generates_angularjs_controller_and_templates() {
        let pkg = PiVisionExporter
            .export_custom_symbol_package(&model(), &ExportOptions::default(), "FPSO Topsides")
            .expect("custom symbol");
        assert_eq!(pkg.symbol_name, "fpso-topsides");
        assert!(pkg
            .controller_js
            .contains("PV.symbolCatalog.register(definition)"));
        assert!(pkg.controller_js.contains("onDataUpdate"));
        assert!(pkg.controller_js.contains("\"FT-101\""));
        assert!(pkg
            .template_html
            .contains("ng-repeat=\"inst in instruments"));
        assert!(pkg.config_html.contains("pv-color-picker"));
        assert!(pkg
            .readme_txt
            .contains("Scripts\\app\\editor\\symbols\\ext\\"));
    }

    #[test]
    fn rejects_non_finite_numbers() {
        let mut m = model();
        m.instruments[0].x = f64::NAN;
        assert!(PiVisionExporter.export(&m).is_err());
        m.instruments[0].x = 0.0;
        m.instruments[0].confidence = f64::INFINITY;
        assert!(PiVisionExporter.export(&m).is_err());
    }

    #[test]
    fn applies_review_filters() {
        let mut m = model();
        let accepted = ExportOptions {
            only_accepted: true,
            ..Default::default()
        };
        assert!(PiVisionExporter
            .export_with_options(&m, &accepted)
            .expect("accepted")
            .contains("<circle"));
        m.instruments[0].decision = Some(Decision::Pendente);
        assert!(!PiVisionExporter
            .export_with_options(&m, &accepted)
            .expect("pending filtered")
            .contains("<circle"));
        m.instruments[0].decision = Some(Decision::Rejeitado);
        let skip = ExportOptions {
            skip_rejected: true,
            ..Default::default()
        };
        assert!(!PiVisionExporter
            .export_with_options(&m, &skip)
            .expect("rejected skipped")
            .contains("<circle"));
    }
}
