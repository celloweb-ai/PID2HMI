//! Trait Exporter e mapeamento para plataformas alvo.

use anyhow::Result;

pub trait Exporter {
    fn export(&self, model: &crate::pid_model::PidModel) -> Result<String>;
    fn target_name(&self) -> &str;
}

pub struct TargetMapping {
    pub name: String,
    pub format: String,
}

pub struct Binding {
    pub element_id: String,
    pub tag: String,
}
