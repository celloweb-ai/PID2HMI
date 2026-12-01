//! Exportacao SVG para AVEVA PI Vision.

use hmi_core::Exporter;
use anyhow::Result;
use pid_model::PidModel;

pub struct PiVisionExporter;

impl Exporter for PiVisionExporter {
    fn export(&self, _model: &PidModel) -> Result<String> {
        Ok("<svg data-tag=\"\" data-confidence=\"\"/>".to_string())
    }

    fn target_name(&self) -> &str {
        "pivision"
    }
}
