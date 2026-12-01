//! Estrutura da tag ISA-5.1.

use crate::IsaError;
use serde::{Deserialize, Serialize};

/// Tag de instrumento no formato ISA-5.1 (ex.: `FIC-201`).
///
/// - `measured_variable`: primeira letra, que indica a variavel medida (ex.: `F`).
/// - `modifier`: letras seguintes, com modificadores e funcoes (ex.: `IC`, `T`, `DT`).
/// - `suffix`: numero de identificacao da malha (ex.: `201`).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct IsaTag {
    pub measured_variable: String,
    pub modifier: String,
    pub suffix: String,
    pub raw: String,
}

impl IsaTag {
    pub fn full_code(&self) -> String {
        format!("{}{}-{}", self.measured_variable, self.modifier, self.suffix)
    }
}

pub fn parse_tag(input: &str) -> Result<IsaTag, IsaError> {
    let re = regex::Regex::new(r"^([A-Z])([A-Z]*)-?(\d+)$")
        .map_err(|e| IsaError::Regex(e.to_string()))?;
    let caps = re.captures(input).ok_or_else(|| IsaError::InvalidTag(input.to_string()))?;
    Ok(IsaTag {
        measured_variable: caps[1].to_string(),
        modifier: caps.get(2).map_or("".to_string(), |m| m.as_str().to_string()),
        suffix: caps[3].to_string(),
        raw: input.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separa_variavel_medida_e_funcoes() {
        let tag = parse_tag("FIC-201").expect("tag valida");
        assert_eq!(tag.measured_variable, "F");
        assert_eq!(tag.modifier, "IC");
        assert_eq!(tag.suffix, "201");
        assert_eq!(tag.full_code(), "FIC-201");
    }

    #[test]
    fn transmissor_simples() {
        let tag = parse_tag("FT-101").expect("tag valida");
        assert_eq!(tag.measured_variable, "F");
        assert_eq!(tag.modifier, "T");
        assert_eq!(tag.suffix, "101");
    }

    #[test]
    fn aceita_tag_sem_hifen_e_normaliza() {
        let tag = parse_tag("FQI5").expect("tag valida");
        assert_eq!(tag.measured_variable, "F");
        assert_eq!(tag.modifier, "QI");
        assert_eq!(tag.full_code(), "FQI-5");
    }

    #[test]
    fn rejeita_tags_invalidas() {
        assert!(parse_tag("ft-101").is_err());
        assert!(parse_tag("123").is_err());
        assert!(parse_tag("FIC-").is_err());
    }
}
