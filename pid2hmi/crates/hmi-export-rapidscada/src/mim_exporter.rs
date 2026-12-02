//! Exportacao Rapid SCADA (.mim).

use anyhow::Result;
use hmi_core::{ExportOptions, Exporter};
use pid_model::PidModel;

pub struct MimExporter;

impl Exporter for MimExporter {
    fn export(&self, model: &PidModel) -> Result<String> {
        self.export_with_options(model, &ExportOptions::default())
    }

    fn export_with_options(&self, model: &PidModel, options: &ExportOptions) -> Result<String> {
        let instruments = self.filtered_instruments(model, options);
        let mut lines: Vec<String> = vec!["[MIM]".to_string()];
        for inst in &instruments {
            lines.push(format!(
                "TAG={} X={} Y={} LAYER={}",
                inst.tag.raw, inst.x, inst.y, inst.layer
            ));
        }
        Ok(lines.join("\n") + "\n")
    }

    fn target_name(&self) -> &str {
        "rapidscada"
    }
}
