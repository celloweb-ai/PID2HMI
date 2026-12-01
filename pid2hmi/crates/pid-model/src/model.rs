//! Estrutura principal PidModel.

use crate::instrument::Instrument;
use crate::ModelError;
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

    /// Adiciona um instrumento, rejeitando tags duplicadas.
    pub fn add_instrument(&mut self, instrument: Instrument) -> Result<(), ModelError> {
        let tag = instrument.tag.raw.clone();
        if self.instruments.iter().any(|i| i.tag.raw == tag) {
            return Err(ModelError::DuplicateTag(tag));
        }
        self.instruments.push(instrument);
        Ok(())
    }
}

impl Default for PidModel {
    fn default() -> Self {
        Self::new()
    }
}
