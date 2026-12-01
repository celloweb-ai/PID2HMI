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

    /// Adiciona um instrumento, rejeitando tags duplicadas. A comparacao usa o codigo
    /// normalizado, entao `LI 3326-17` e `LI-3326-17` contam como a mesma tag.
    pub fn add_instrument(&mut self, instrument: Instrument) -> Result<(), ModelError> {
        let code = instrument.full_code();
        if self.instruments.iter().any(|i| i.full_code() == code) {
            return Err(ModelError::DuplicateTag(code));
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

#[cfg(test)]
mod tests {
    use super::*;
    use pid_isa::parse_tag;

    fn instrument(tag: &str) -> Instrument {
        Instrument {
            tag: parse_tag(tag).unwrap(),
            ..Instrument::default()
        }
    }

    #[test]
    fn rejeita_a_mesma_tag_em_grafias_diferentes() {
        let mut m = PidModel::new();
        m.add_instrument(instrument("LI-3326-17")).unwrap();
        match m.add_instrument(instrument("LI 3326-17")) {
            Err(ModelError::DuplicateTag(code)) => assert_eq!(code, "LI-3326-17"),
            outro => panic!("resultado inesperado: {:?}", outro),
        }
        assert_eq!(m.instruments.len(), 1);
    }

    #[test]
    fn aceita_tags_diferentes() {
        let mut m = PidModel::new();
        m.add_instrument(instrument("LI-3326-17")).unwrap();
        m.add_instrument(instrument("PI-3326-41")).unwrap();
        assert_eq!(m.instruments.len(), 2);
    }
}
