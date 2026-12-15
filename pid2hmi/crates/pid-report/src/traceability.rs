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

/// Escapa e neutraliza uma célula CSV contra CSV/Formula Injection (OWASP).
///
/// Células iniciadas por `=`, `+`, `-`, `@`, `\t` ou `\r` recebem prefixo `'`
/// (exceto números negativos puros válidos, como `-12.50`), e valores contendo
/// `,`, `"`, `\n` ou `\r` são envolvidos em aspas duplas com escape `""`.
pub fn csv_escape(value: &str) -> String {
    let trimmed = value.trim_start();
    let is_pure_negative_number = trimmed.starts_with('-')
        && trimmed.len() > 1
        && trimmed.parse::<f64>().is_ok_and(f64::is_finite);
    let is_dangerous_char = |c: char| matches!(c, '=' | '+' | '-' | '@' | '\t' | '\r');
    let starts_dangerous = (value.chars().next().is_some_and(is_dangerous_char)
        || trimmed.chars().next().is_some_and(is_dangerous_char))
        && !is_pure_negative_number;

    let safe = if starts_dangerous {
        format!("'{value}")
    } else {
        value.to_string()
    };

    if safe.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", safe.replace('"', "\"\""))
    } else {
        safe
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

    /// Exporta a matriz de rastreabilidade em CSV UTF-8 com BOM (`\u{FEFF}`) para Excel pt-BR.
    pub fn to_csv_with_bom(&self) -> String {
        format!("\u{FEFF}{}", self.to_csv())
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

    #[test]
    fn csv_escape_neutralizes_formula_injection_and_preserves_negative_numbers() {
        let mut matrix = TraceabilityMatrix::new();
        matrix.entries.push(TraceEntry {
            tag: "=HYPERLINK(\"http://evil\")".into(),
            symbol: "+SUM(A1:A2)".into(),
            target: "pivision".into(),
            layer: "@cmd|' /C calc'!A0".into(),
            confidence: 0.85,
            decision: "Pendente".into(),
            origin: "-42.5".into(),
        });

        let csv = matrix.to_csv();
        assert!(
            csv.contains("\"'=HYPERLINK(\"\"http://evil\"\")\""),
            "formula tag must be neutralized with leading single quote: {csv}"
        );
        assert!(
            csv.contains("'+SUM(A1:A2)"),
            "leading + formula must be neutralized: {csv}"
        );
        assert!(
            csv.contains("'@cmd|' /C calc'!A0"),
            "leading @ formula must be neutralized: {csv}"
        );
        assert!(
            csv.contains(",-42.5\n"),
            "pure negative finite number must remain unprefixed: {csv}"
        );

        let bom_csv = matrix.to_csv_with_bom();
        assert!(bom_csv.starts_with('\u{FEFF}'));

        // Leading whitespace before '=' / '+' / '@' must also be neutralized (AUD-M08)
        assert_eq!(csv_escape(" =1+1"), "' =1+1");
        assert_eq!(csv_escape("  +SUM(A1:A2)"), "'  +SUM(A1:A2)");
        assert_eq!(csv_escape(" -42.5"), " -42.5");
    }
}
