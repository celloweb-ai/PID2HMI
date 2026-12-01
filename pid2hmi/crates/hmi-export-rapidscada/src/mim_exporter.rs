//! Exportacao Rapid SCADA (.mim).

use crate::hmi_core::Exporter;
use anyhow::Result;

pub struct MimExporter;

impl Exporter for MimExporter {
    fn export(&self, _model: &crate::pid_model::PidModel) -> Result<String> {
        Ok("[MIM]\n".to_string())
    }

    fn target_name(&self) -> &str {
        "rapidscada"
    }
}
