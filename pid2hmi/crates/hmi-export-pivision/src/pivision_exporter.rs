//! Exportacao SVG para AVEVA PI Vision.

use crate::hmi_core::Exporter;
use anyhow::Result;

pub struct PiVisionExporter;

impl Exporter for PiVisionExporter {
    fn export(&self, _model: &crate::pid_model::PidModel) -> Result<String> {
        Ok("<svg data-tag=\"\" data-confidence=\"\"/>".to_string())
    }

    fn target_name(&self) -> &str {
        "pivision"
    }
}
