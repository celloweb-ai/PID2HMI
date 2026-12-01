//! Exportacao SVG para AVEVA PI Vision.

use hmi_core::{ExportOptions, Exporter};
use anyhow::Result;
use pid_model::PidModel;

pub struct PiVisionExporter;

impl Exporter for PiVisionExporter {
    fn export(&self, model: &PidModel) -> Result<String> {
        self.export_with_options(model, &ExportOptions::default())
    }

    fn export_with_options(&self, model: &PidModel, options: &ExportOptions) -> Result<String> {
        let instruments = self.filtered_instruments(model, options);
        let mut svg = String::from("<svg xmlns=\"http://www.w3.org/2000/svg\"\>");
        for inst in &instruments {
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
