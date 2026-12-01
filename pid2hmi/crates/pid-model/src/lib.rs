//! Modelo intermediario de engenharia para P&ID.

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub mod instrument;
pub mod model;

pub use instrument::Instrument;
pub use model::PidModel;
pub use instrument::Decision;

#[derive(Debug, Error)]
pub enum ModelError {
    #[error("tag duplicada: {0}")]
    DuplicateTag(String),
}

pub type Result<T> = std::result::Result<T, ModelError>;
