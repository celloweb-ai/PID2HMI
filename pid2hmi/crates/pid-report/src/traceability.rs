//! Matriz de rastreabilidade tag -> simbolo -> tela.

use pid_model::PidModel;

/// Entrada da matriz de rastreabilidade.
pub struct TraceEntry {
    pub tag: String,
    pub symbol: String,
    pub target: String,
}

/// Matriz de rastreabilidade tag -> simbolo -> tela.
pub struct TraceabilityMatrix {
    pub entries: Vec<TraceEntry>,
}

impl TraceabilityMatrix {
    pub fn new() -> Self {
        TraceabilityMatrix {
            entries: Vec::new(),
        }
    }

    /// Adiciona uma vinculacao tag -> simbolo -> tela.
    pub fn add(&mut self, tag: &str, symbol: &str, target: &str) {
        self.entries.push(TraceEntry {
            tag: tag.to_string(),
            symbol: symbol.to_string(),
            target: target.to_string(),
        });
    }

    /// Gera a matriz a partir de um modelo PidModel, com o codigo normalizado da tag.
    pub fn from_model(model: &PidModel) -> Self {
        let mut matrix = TraceabilityMatrix::new();
        for inst in &model.instruments {
            matrix.add(&inst.full_code(), &inst.symbol, "pivision");
        }
        matrix
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pid_model::Instrument;

    #[test]
    fn from_model_populates_entries() {
        let mut model = PidModel::new();
        model
            .add_instrument(Instrument {
                symbol: "S26".into(),
                ..Instrument::default()
            })
            .expect("instrumento unico");

        let matrix = TraceabilityMatrix::from_model(&model);
        assert_eq!(matrix.entries.len(), 1);
        assert_eq!(matrix.entries[0].symbol, "S26");
        assert_eq!(matrix.entries[0].target, "pivision");
    }
}
