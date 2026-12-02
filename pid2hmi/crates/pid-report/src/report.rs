//! Relatorio de conferencia (CSV, texto estruturado).

use crate::TraceabilityMatrix;

pub struct ConferenceReport {
    pub total_tags: usize,
    pub mapped_tags: usize,
}

impl ConferenceReport {
    pub fn new(total: usize, mapped: usize) -> Self {
        ConferenceReport {
            total_tags: total,
            mapped_tags: mapped,
        }
    }

    /// Percentual de cobertura, limitado a 100.0.
    pub fn coverage_percent(&self) -> f64 {
        if self.total_tags == 0 {
            0.0
        } else {
            let pct = (self.mapped_tags as f64 / self.total_tags as f64) * 100.0;
            pct.min(100.0)
        }
    }

    /// Gera um resumo textual completo de conferencia e rastreabilidade.
    pub fn to_summary_text(&self, project_name: &str, matrix: &TraceabilityMatrix) -> String {
        let mut out = format!(
            "P&Id2HMI — Relatorio de Conferencia e Rastreabilidade\n\
             =====================================================\n\
             Projeto         : {project_name}\n\
             Total de tags   : {}\n\
             Tags mapeadas   : {}\n\
             Cobertura (%)   : {:.2}%\n\
             Entradas matriz : {}\n\n\
             Tag | Simbolo | Destino | Camada | Confianca | Decisao | Origem\n\
             ----------------------------------------------------------------\n",
            self.total_tags,
            self.mapped_tags,
            self.coverage_percent(),
            matrix.entries.len(),
        );
        for entry in &matrix.entries {
            out.push_str(&format!(
                "{} | {} | {} | {} | {:.2} | {} | {}\n",
                entry.tag,
                entry.symbol,
                entry.target,
                entry.layer,
                entry.confidence,
                entry.decision,
                entry.origin
            ));
        }
        out
    }
}
