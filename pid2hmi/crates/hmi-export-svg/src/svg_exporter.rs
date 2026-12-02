//! Exportacao SVG generico.

use anyhow::Result;
use hmi_core::{ExportOptions, Exporter};
use pid_model::{Decision, PidModel};

pub struct SvgExporter;

impl Exporter for SvgExporter {
    fn export(&self, model: &PidModel) -> Result<String> {
        self.export_with_options(model, &ExportOptions::default())
    }

    fn export_with_options(&self, model: &PidModel, options: &ExportOptions) -> Result<String> {
        let instruments = self.filtered_instruments(model, options);
        let mut svg = String::from("<svg xmlns=\"http://www.w3.org/2000/svg\">");
        for inst in &instruments {
            let code = inst.tag.full_code();
            svg.push_str(&format!(
                "<circle cx=\"{}\" cy=\"{}\" r=\"20\" fill=\"#EDEFF0\" stroke=\"#5E6A74\" stroke-width=\"2\" /> <text x=\"{}\" y=\"{}\" font-size=\"12\" fill=\"#2B3640\" font-weight=\"bold\">{}</text>",
                inst.x, inst.y, inst.x, inst.y, code
            ));
            if options.include_metadata && !inst.symbol.is_empty() {
                svg.push_str(&format!(
                    " <title>Tag: {} | Simbolo: {} | Confianca: {:.2} | Origem: {}</title>",
                    code, inst.symbol, inst.confidence, inst.origin
                ));
            }
        }
        svg.push_str("</svg>");
        Ok(svg)
    }

    fn target_name(&self) -> &str {
        "svg"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pid_isa::parse_tag;
    use pid_model::Instrument;

    fn inst(tag: &str, x: f64, y: f64) -> Instrument {
        Instrument {
            tag: parse_tag(tag).expect("tag valida"),
            x,
            y,
            layer: "INSTRUMENTS".to_string(),
            symbol: String::new(),
            confidence: 0.0,
            origin: String::new(),
            decision: None,
        }
    }

    fn modelo(instrumentos: Vec<Instrument>) -> PidModel {
        let mut m = PidModel::new();
        for i in instrumentos {
            let _ = m.add_instrument(i);
        }
        m
    }

    #[test]
    fn modelo_vazio_gera_svg_vazio() {
        let exporter = SvgExporter;
        let svg = exporter.export(&modelo(vec![])).expect("deve exportar");
        assert!(svg.starts_with("<svg"));
        assert!(svg.ends_with("</svg>"));
        assert!(!svg.contains("<circle"));
    }

    #[test]
    fn cabecalho_svg_e_bem_formado() {
        let svg = SvgExporter.export(&modelo(vec![])).expect("deve exportar");
        assert_eq!(svg, "<svg xmlns=\"http://www.w3.org/2000/svg\"></svg>");
    }

    #[test]
    fn instrumento_gera_circle_e_texto() {
        let exporter = SvgExporter;
        let svg = exporter
            .export(&modelo(vec![inst("FT-101", 100.0, 200.0)]))
            .expect("deve exportar");
        assert!(svg.contains("cx=\"100\""));
        assert!(svg.contains("cy=\"200\""));
        assert!(svg.contains("FT-101"));
        assert!(svg.contains("<circle"));
        assert!(svg.contains("<text"));
    }

    #[test]
    fn rotulo_usa_o_codigo_normalizado() {
        let svg = SvgExporter
            .export(&modelo(vec![inst("LI 3326-17", 0.0, 0.0)]))
            .expect("deve exportar");
        assert!(svg.contains(">LI-3326-17</text>"));
        assert!(!svg.contains("LI 3326-17"));
    }

    #[test]
    fn pula_instrumentos_rejeitados() {
        let mut m = PidModel::new();
        let mut aceito = inst("FT-101", 10.0, 10.0);
        aceito.decision = Some(Decision::Aceito);
        let mut rejeitado = inst("PT-102", 20.0, 20.0);
        rejeitado.decision = Some(Decision::Rejeitado);
        let _ = m.add_instrument(aceito);
        let _ = m.add_instrument(rejeitado);

        let exporter = SvgExporter;
        let options = ExportOptions {
            skip_rejected: true,
            ..Default::default()
        };
        let svg = exporter
            .export_with_options(&m, &options)
            .expect("deve exportar");
        assert!(svg.contains("FT-101"));
        assert!(!svg.contains("PT-102"));
    }

    #[test]
    fn so_aceitos_quando_only_accepted() {
        let mut m = PidModel::new();
        let mut pendente = inst("FT-101", 10.0, 10.0);
        pendente.decision = Some(Decision::Pendente);
        let mut aceito = inst("PT-102", 20.0, 20.0);
        aceito.decision = Some(Decision::Aceito);
        let _ = m.add_instrument(pendente);
        let _ = m.add_instrument(aceito);

        let exporter = SvgExporter;
        let options = ExportOptions {
            only_accepted: true,
            ..Default::default()
        };
        let svg = exporter
            .export_with_options(&m, &options)
            .expect("deve exportar");
        assert!(!svg.contains("FT-101"));
        assert!(svg.contains("PT-102"));
    }

    #[test]
    fn inclui_metadados_quando_requested() {
        let mut inst = inst("FT-101", 50.0, 60.0);
        inst.symbol = "circle".to_string();
        inst.confidence = 0.85;
        inst.origin = "dxf".to_string();
        let m = modelo(vec![inst]);

        let exporter = SvgExporter;
        let options = ExportOptions {
            include_metadata: true,
            ..Default::default()
        };
        let svg = exporter
            .export_with_options(&m, &options)
            .expect("deve exportar");
        assert!(svg.contains("circle"));
        assert!(svg.contains("0.85"));
        assert!(svg.contains("dxf"));
    }
}
