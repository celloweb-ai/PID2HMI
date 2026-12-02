//! Trait Exporter e mapeamento para plataformas alvo.

pub mod binding;
pub mod exporter;
pub mod mapping;

pub use binding::Binding;
pub use exporter::{ExportOptions, Exporter};
pub use mapping::TargetMapping;
