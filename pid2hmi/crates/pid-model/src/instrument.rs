//! Instrumentos e tags.

use std::str::FromStr;

use pid_isa::IsaTag;
use serde::{Deserialize, Serialize};

/// Decisao de revisao humana sobre um item reconhecido.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Decision {
    #[default]
    Pendente,
    Aceito,
    Rejeitado,
}

impl FromStr for Decision {
    type Err = String;

    /// Aceita o nome da variante em qualquer caixa (`Aceito`, `aceito`).
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_lowercase().as_str() {
            "pendente" => Ok(Decision::Pendente),
            "aceito" => Ok(Decision::Aceito),
            "rejeitado" => Ok(Decision::Rejeitado),
            outro => Err(format!("decisao desconhecida: {}", outro)),
        }
    }
}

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
    /// Codigo normalizado da tag (ex: "FT-101"), igual para `FT 101` e `FT-101`.
    pub fn full_code(&self) -> String {
        self.tag.full_code()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pid_isa::parse_tag;

    #[test]
    fn decisao_ida_e_volta_pelo_nome() {
        for d in [Decision::Pendente, Decision::Aceito, Decision::Rejeitado] {
            assert_eq!(format!("{:?}", d).parse::<Decision>(), Ok(d));
        }
        assert_eq!(" ACEITO ".parse::<Decision>(), Ok(Decision::Aceito));
        assert!("talvez".parse::<Decision>().is_err());
        assert_eq!(Decision::default(), Decision::Pendente);
    }

    #[test]
    fn codigo_do_instrumento_e_normalizado() {
        let i = Instrument {
            tag: parse_tag("LI 3326-17").unwrap(),
            ..Instrument::default()
        };
        assert_eq!(i.full_code(), "LI-3326-17");
    }
}
