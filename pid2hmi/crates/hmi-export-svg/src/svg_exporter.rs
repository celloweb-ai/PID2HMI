//! Exportacao SVG generico.

use hmi_core::Exporter;
use anyhow::Result;
use pid_model::{Decision, Instrument, PidModel};

pub struct SvgExporter;

impl Exporter for SvgExporter {
    fn export(&self, model: &PidModel) -> Result<String> {
        let mut svg = String::from("<svg xmlns=\"http://www.w3.org/2000/svg\"\>");
        for inst in &model.instruments {
            if inst.decision == Some(Decision::Rejeitado) {
                continue;
            }
            svg.push_str(&format!(
                "<circle cx=\"{}\" cy=\"{}\" r=\"20\" fill=\"#EDEFF0\" stroke=\"#5E6A74\" stroke-width=\"2\" /> <text x=\"{}\" y=\"{}\" font-size=\"12\" fill=\"#2B3640\" font-weight=\"bold\">{}</text>",
                inst.x, inst.y, inst.x, inst.y, inst.tag.raw
            ));
        }
        svg.push_str("</svg>");
        Ok(svg)
    }

    fn target_name(&self) -> &str {
        "svg"
    }
}
