//! Exportacao JSON JointJS.

use hmi_core::Exporter;
use anyhow::Result;
use pid_model::PidModel;

pub struct JointJsExporter;

impl Exporter for JointJsExporter {
    fn export(&self, _model: &PidModel) -> Result<String> {
        Ok("{}".to_string())
    }

    fn target_name(&self) -> &str {
        "jointjs"
    }
}
