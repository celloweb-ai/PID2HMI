//! Exportacao Rapid SCADA (.mim).

use hmi_core::Exporter;
use anyhow::Result;
use pid_model::PidModel;

pub struct MimExporter;

impl Exporter for MimExporter {
    fn export(&self, _model: &PidModel) -> Result<String> {
        Ok("[MIM]\n".to_string())
    }

    fn target_name(&self) -> &str {
        "rapidscada"
    }
}
