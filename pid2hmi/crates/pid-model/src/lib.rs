//! Modelo intermediario de engenharia para P&ID.

use crate::isa::IsaTag;
use serde::{Deserialize, Serialize};

/// Modelo intermediario que representa o P&ID de forma plataforma-agnostica.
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

/// Instrumento do P&ID.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Instrument {
    pub tag: IsaTag,
    pub x: f64,
    pub y: f64,
    pub layer: String,
}

#[derive(Debug, thiserror::Error)]
pub enum ModelError {
    #[error("tag duplicada: {0}")]
    DuplicateTag(String),
}

pub type Result<T> = std::result::Result<T, ModelError>
