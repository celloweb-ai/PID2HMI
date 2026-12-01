//! Trait Exporter com metodos de exportacao.

use anyhow::Result;
use pid_model::PidModel;

pub trait Exporter {
    fn export(&self, model: &PidModel) -> Result<String>;
    fn target_name(&self) -> &str;
}
