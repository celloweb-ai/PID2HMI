//! Exportacao SVG generico.

use hmi_core::Exporter;
use anyhow::Result;
use pid_model::PidModel;

pub struct SvgExporter;

impl Exporter for SvgExporter {
    fn export(&self, _model: &PidModel) -> Result<String> {
        Ok("<svg xmlns=\"http://www.w3.org/2000/svg\"/>".to_string())
    }

    fn target_name(&self) -> &str {
        "svg"
    }
}
