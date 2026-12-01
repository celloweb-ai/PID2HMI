//! Exportacao JSON JointJS.

use crate::hmi_core::Exporter;
use anyhow::Result;

pub struct JointJsExporter;

impl Exporter for JointJsExporter {
    fn export(&self, _model: &crate::pid_model::PidModel) -> Result<String> {
        Ok("{}".to_string())
    }

    fn target_name(&self) -> &str {
        "jointjs"
    }
}
