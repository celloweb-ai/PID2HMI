//! Exportacao SVG generico.

use hmi_core::{ExportOptions, Exporter};
use anyhow::Result;
use pid_model::{Decision, PidModel};

pub struct SvgExporter;

impl Exporter for SvgExporter {
    fn export(&self, model: &PidModel) -> Result<String> {
        self.export_with_options(model, &ExportOptions::default())
    }

    fn export_with_options(&self, model: &PidModel, options: &ExportOptions) -> Result<String> {
        let instruments = self.filtered_instruments(model, options);
        let mut svg = String::from("<svg xmlns=\"http://www.w3.org/2000/svg\"\>");
        for inst in &instruments {
            svg.push_str(&format!(
                "<circle cx=\"{}\" cy=\"{}\" r=\"20\" fill=\"#EDEFF0\" stroke=\"#5E6A74\" stroke-width=\"2\" /> <text x=\"{}\" y=\"{}\" font-size=\"12\" fill=\"#2B3640\" font-weight=\"bold\">{}</text>",
                inst.x, inst.y, inst.x, inst.y, inst.tag.raw
            ));
            if options.include_metadata && !inst.symbol.is_empty() {
                svg.push_str(&format!(
                    " <title>Tag: {} | Simbolo: {} | Confianca: {:.2} | Origem: {}</title>",
                    inst.tag.raw, inst.symbol, inst.confidence, inst.origin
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
