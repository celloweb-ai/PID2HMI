//! Trait Exporter com metodos de exportacao.

use anyhow::Result;

pub trait Exporter {
    fn export(&self, model: &crate::pid_model::PidModel) -> Result<String>;
    fn target_name(&self) -> &str;
}
