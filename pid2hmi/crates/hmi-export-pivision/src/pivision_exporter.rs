//! Exportacao SVG para AVEVA PI Vision.

use hmi_core::Exporter;
use anyhow::Result;
use pid_model::{Decision, PidModel};

pub struct PiVisionExporter;

impl Exporter for PiVisionExporter {
    fn export(&self, model: &PidModel) -> Result<String> {
        let mut svg = String::from("<svg xmlns=\"http://www.w3.org/2000/svg\"\>");
        for inst in &model.instruments {
            if inst.decision == Some(Decision::Rejeitado) {
                continue;
            }
            svg.push_str(&format!(
                "<circle data-tag=\"{}\" data-confidence=\"{:.2}\" cx=\"{}\" cy=\"{}\" r=\"20\" />",
                inst.tag.raw, inst.confidence, inst.x, inst.y
            ));
        }
        svg.push_str("</svg>");
        Ok(svg)
    }

    fn target_name(&self) -> &str {
        "pivision"
    }
}
