//! Instrumentos e tags.

use crate::Decision;
use pid_isa::IsaTag;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Instrument {
    pub tag: IsaTag,
    pub x: f64,
    pub y: f64,
    pub layer: String,
    /// Simbolo ISA-5.1 associado (ex: circulo, manometro, transmissor).
    pub symbol: String,
    /// Confianca do reconhecimento, entre 0.0 e 1.0.
    pub confidence: f64,
    /// Origem do dado (ex: "DXF", "manual", "importacao").
    pub origin: String,
    /// Decisao de revisao humana associada a este instrumento.
    pub decision: Option<Decision>,
}

impl Default for Instrument {
    fn default() -> Self {
        Instrument {
            tag: IsaTag::default(),
            x: 0.0,
            y: 0.0,
            layer: String::new(),
            symbol: String::new(),
            confidence: 0.0,
            origin: String::new(),
            decision: None,
        }
    }
}

impl Instrument {
    /// Codigo completo da tag (ex: "FT-101").
    pub fn full_code(&self) -> String {
        self.tag.raw.clone()
    }
}
