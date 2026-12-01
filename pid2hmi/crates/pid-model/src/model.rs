//! Estrutura principal PidModel.

use crate::instrument::Instrument;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PidModel {
    pub instruments: Vec<Instrument>,
    pub version: String,
}

impl PidModel {
    pub fn new() -> Self {
        PidModel {
            instruments: Vec::new(),
            version: "0.1".to_string(),
        }
    }

    pub fn add_instrument(&mut self, instrument: Instrument) {
        self.instruments.push(instrument);
    }
}

use thiserror::Error;

#[derive(Debug, Error)]
pub enum ModelError {
    #[error("tag duplicada: {0}")]
    DuplicateTag(String),
}

pub type Result<T> = std::result::Result<T, ModelError>;
