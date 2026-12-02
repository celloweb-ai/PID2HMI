//! Matriz de rastreabilidade tag -> simbolo -> tela.

use pid_model::PidModel;

/// Entrada da matriz de rastreabilidade.
#[derive(Debug, Clone)]
pub struct TraceEntry {
    pub tag: String,
    pub symbol: String,
    pub target: String,
    pub layer: String,
    pub confidence: f64,
    pub decision: String,
    pub origin: String,
}

/// Matriz de rastreabilidade tag -> simbolo -> tela.
#[derive(Debug, Clone, Default)]
pub struct TraceabilityMatrix {
    pub entries: Vec<TraceEntry>,
}

fn csv_escape(value: &str) -> String {
    if value.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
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
            layer: String::new(),
            confidence: 0.0,
            decision: String::new(),
            origin: String::new(),
        });
    }

    /// Gera a matriz a partir de um modelo PidModel usando destino padrao `pivision`.
    pub fn from_model(model: &PidModel) -> Self {
        Self::from_model_for_target(model, "pivision")
    }

    /// Gera a matriz a partir de um modelo PidModel especificando o alvo HMI de destino.
    pub fn from_model_for_target(model: &PidModel, target: &str) -> Self {
        let mut matrix = TraceabilityMatrix::new();
        for inst in &model.instruments {
            let decision = inst
                .decision
                .map(|d| format!("{d:?}"))
                .unwrap_or_else(|| "Pendente".to_string());
            matrix.entries.push(TraceEntry {
                tag: inst.full_code(),
                symbol: inst.symbol.clone(),
                target: target.to_string(),
                layer: inst.layer.clone(),
                confidence: inst.confidence,
                decision,
                origin: inst.origin.clone(),
            });
        }
        matrix
    }

    /// Exporta a matriz de rastreabilidade em formato CSV UTF-8.
    pub fn to_csv(&self) -> String {
        let mut out = String::from("tag,symbol,target,layer,confidence,decision,origin\n");
        for e in &self.entries {
            out.push_str(&format!(
                "{},{},{},{},{:.2},{},{}\n",
                csv_escape(&e.tag),
                csv_escape(&e.symbol),
                csv_escape(&e.target),
                csv_escape(&e.layer),
                e.confidence,
                csv_escape(&e.decision),
                csv_escape(&e.origin),
            ));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ConferenceReport;
    use pid_model::{Decision, Instrument};

    #[test]
    fn from_model_populates_entries() {
        let mut model = PidModel::new();
        model
            .add_instrument(Instrument {
                symbol: "S26".into(),
                layer: "INSTRUMENTS".into(),
                confidence: 0.9,
                origin: "dxf:10".into(),
                decision: Some(Decision::Aceito),
                ..Instrument::default()
            })
            .expect("instrumento unico");

        let matrix = TraceabilityMatrix::from_model(&model);
        assert_eq!(matrix.entries.len(), 1);
        assert_eq!(matrix.entries[0].symbol, "S26");
        assert_eq!(matrix.entries[0].target, "pivision");

        let csv = matrix.to_csv();
        assert!(csv.contains("tag,symbol,target,layer,confidence,decision,origin"));
        assert!(csv.contains("S26,pivision,INSTRUMENTS,0.90,Aceito,dxf:10"));

        let report = ConferenceReport::new(1, 1);
        let summary = report.to_summary_text("FPSO", &matrix);
        assert!(summary.contains("Cobertura (%)   : 100.00%"));
        assert!(summary.contains("S26"));
    }
}
