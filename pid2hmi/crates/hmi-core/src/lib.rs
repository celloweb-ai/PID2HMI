//! Trait Exporter e mapeamento para plataformas alvo.

pub mod exporter;
pub mod mapping;
pub mod binding;

pub use exporter::{Exporter, ExportOptions};
pub use mapping::TargetMapping;
pub use binding::Binding;
