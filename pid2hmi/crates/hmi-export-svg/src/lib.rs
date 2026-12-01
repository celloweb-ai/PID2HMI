//! Exportacao SVG generico.

use crate::hmi_core::Exporter;
use anyhow::Result;

pub struct SvgExporter;

impl Exporter for SvgExporter {
    fn export(&self, _model: &crate::pid_model::PidModel) -> Result<String> {
        Ok("<svg xmlns=\"http://www.w3.org/2000/svg\"/>".to_string())
    }

    fn target_name(&self) -> &str {
        "svg"
    }
}
