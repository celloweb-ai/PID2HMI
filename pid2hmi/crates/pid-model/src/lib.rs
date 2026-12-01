//! Modelo intermediario de engenharia para P&ID.

pub mod instrument;
pub mod model;

pub use instrument::Instrument;
pub use model::PidModel;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum ModelError {
    #[error("tag duplicada: {0}")]
    DuplicateTag(String),
}

pub type Result<T> = std::result::Result<T, ModelError>;

/// Decisao de revisao humana.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Decision {
    #[default]
    Pendente,
    Aceito,
    Corrigido,
    Rejeitado,
}

use serde::{Deserialize, Serialize};
