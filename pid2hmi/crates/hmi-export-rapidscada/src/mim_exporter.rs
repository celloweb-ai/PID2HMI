//! Exportacao Rapid SCADA (.mim).

use hmi_core::Exporter;
use anyhow::Result;
use pid_model::{Decision, PidModel};

pub struct MimExporter;

impl Exporter for MimExporter {
    fn export(&self, model: &PidModel) -> Result<String> {
        let mut lines: Vec<String> = vec!["[MIM]".to_string()];
        for inst in &model.instruments {
            if inst.decision == Some(Decision::Rejeitado) {
                continue;
            }
            lines.push(format!("TAG={} X={} Y={} LAYER={}", inst.tag.raw, inst.x, inst.y, inst.layer));
        }
        Ok(lines.join("\n") + "\n")
    }

    fn target_name(&self) -> &str {
        "rapidscada"
    }
}
