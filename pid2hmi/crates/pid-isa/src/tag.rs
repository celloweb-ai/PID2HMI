//! Estrutura da tag ISA-5.1.
//!
//! Aceita tags simples (`FIC-201`) e tags com area, letra de unidade e sequencia
//! (`PCV-3326-04`, `PBE-3371A-01`), inclusive com espaco ou quebra de linha no lugar
//! do hifen (`LI 3326-17`, `PIT\n3326-43`), como saem da extracao de PDF.
//! Nao foi compilado nem testado.

use std::sync::OnceLock;

use crate::IsaError;
use regex::Regex;
use serde::{Deserialize, Serialize};

/// Tag de instrumento no formato ISA-5.1 (ex.: `FIC-201`, `PCV-3326-04`).
///
/// - `measured_variable`: primeira letra, que indica a variavel medida (ex.: `F`).
/// - `modifier`: letras seguintes, com modificadores e funcoes (ex.: `IC`, `T`, `CV`).
/// - `suffix`: tudo apos as letras, normalizado com hifen interno (ex.: `201`, `3326-04`, `3371A-01`).
/// - `raw`: texto original, sem espacos nas pontas.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct IsaTag {
    pub measured_variable: String,
    pub modifier: String,
    pub suffix: String,
    pub raw: String,
}

/// Partes numericas do sufixo de uma tag.
///
/// Em `PCV-3326-04`: area `3326`, sequencia `04`.
/// Em `PBE-3371A-01`: area `3371`, letra de unidade `A`, sequencia `01`.
/// Em `FIC-201` (sem segundo numero): area `201`, sem sequencia.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagParts {
    pub area: String,
    pub unit_letter: Option<char>,
    pub sequence: Option<String>,
    pub sequence_letter: Option<char>,
}

impl IsaTag {
    /// Codigo normalizado, sempre com hifen (ex.: `FQI-5`, `LI-3326-17`).
    pub fn full_code(&self) -> String {
        format!("{}{}-{}", self.measured_variable, self.modifier, self.suffix)
    }

    /// Letras de funcao completas (ex.: `PCV`, `PBE`).
    pub fn function_letters(&self) -> String {
        format!("{}{}", self.measured_variable, self.modifier)
    }

    /// Divide o sufixo em area, letra de unidade e sequencia. Devolve `None` se o sufixo
    /// nao seguir o formato esperado (ex.: tag montada a mao).
    pub fn parts(&self) -> Option<TagParts> {
        let caps = suffix_regex().captures(&self.suffix)?;
        Some(TagParts {
            area: caps[1].to_string(),
            unit_letter: caps.get(2).and_then(|m| m.as_str().chars().next()),
            sequence: caps.get(3).map(|m| m.as_str().to_string()),
            sequence_letter: caps.get(4).and_then(|m| m.as_str().chars().next()),
        })
    }
}

fn tag_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"^([A-Z])([A-Z]*)\s*-?\s*(\d+[A-Z]?(?:-\d+[A-Z]?)?)$")
            .expect("regex de tag invalida")
    })
}

fn suffix_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"^(\d+)([A-Z])?(?:-(\d+)([A-Z])?)?$").expect("regex de sufixo invalida")
    })
}

pub fn parse_tag(input: &str) -> Result<IsaTag, IsaError> {
    let text = input.trim();
    let caps = tag_regex()
        .captures(text)
        .ok_or_else(|| IsaError::InvalidTag(input.to_string()))?;
    Ok(IsaTag {
        measured_variable: caps[1].to_string(),
        modifier: caps[2].to_string(),
        suffix: caps[3].to_string(),
        raw: text.to_string(),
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

    #[test]
    fn tag_com_area_e_sequencia() {
        let tag = parse_tag("PCV-3326-04").expect("tag valida");
        assert_eq!(tag.function_letters(), "PCV");
        assert_eq!(tag.suffix, "3326-04");
        assert_eq!(tag.full_code(), "PCV-3326-04");
        let p = tag.parts().expect("partes");
        assert_eq!(p.area, "3326");
        assert_eq!(p.unit_letter, None);
        assert_eq!(p.sequence.as_deref(), Some("04"));

        let pi = parse_tag("PI-3326-43").expect("tag valida");
        assert_eq!(pi.function_letters(), "PI");
        assert_eq!(pi.parts().expect("partes").sequence.as_deref(), Some("43"));
    }

    #[test]
    fn tag_com_letra_de_unidade() {
        let tag = parse_tag("PBE-3371A-01").expect("tag valida");
        assert_eq!(tag.function_letters(), "PBE");
        let p = tag.parts().expect("partes");
        assert_eq!(p.area, "3371");
        assert_eq!(p.unit_letter, Some('A'));
        assert_eq!(p.sequence.as_deref(), Some("01"));

        let xy = parse_tag("XY-3371A-99").expect("tag valida");
        assert_eq!(xy.function_letters(), "XY");
        assert_eq!(xy.parts().expect("partes").sequence.as_deref(), Some("99"));
    }

    #[test]
    fn tag_do_pdf_com_espaco_ou_quebra_de_linha() {
        let li = parse_tag("LI 3326-17").expect("tag valida");
        assert_eq!(li.raw, "LI 3326-17");
        assert_eq!(li.full_code(), "LI-3326-17");

        let pit = parse_tag("PIT\n3326-43").expect("tag valida");
        assert_eq!(pit.full_code(), "PIT-3326-43");

        let com_bordas = parse_tag("  FT-101 \n").expect("tag valida");
        assert_eq!(com_bordas.raw, "FT-101");
    }

    #[test]
    fn sufixo_simples_nao_tem_sequencia() {
        let p = parse_tag("FIC-201").expect("tag valida").parts().expect("partes");
        assert_eq!(p.area, "201");
        assert_eq!(p.sequence, None);
    }

    #[test]
    fn rejeita_codigos_de_linha_e_sufixos_soltos() {
        assert!(parse_tag("3326-002 VC1").is_err());
        assert!(parse_tag("02-ASC-2RBS").is_err());
        assert!(parse_tag("FIC-201-").is_err());
        assert!(parse_tag("").is_err());
    }
}
