//! Estrutura da tag ISA-5.1.
//!
//! Aceita tags simples (`FIC-201`) e tags com area, unidade e sequencia
//! (`PCV-3326-04`, `PBE-3371A-01`, `LS-1150A1-01`). Antes de interpretar, o texto e
//! normalizado: espacos, quebras de linha, hifens duplicados e travessoes Unicode
//! (comuns em texto extraido de PDF) viram um unico `-`.
//! Quando o texto e recusado, o erro traz o motivo (`TagErrorKind`).
//! Nao foi compilado nem testado.

use std::sync::OnceLock;

use crate::{IsaError, TagErrorKind};
use regex::Regex;
use serde::{Deserialize, Serialize};

/// Tag de instrumento no formato ISA-5.1 (ex.: `FIC-201`, `PCV-3326-04`).
///
/// - `measured_variable`: primeira letra, que indica a variavel medida (ex.: `F`).
/// - `modifier`: letras seguintes, com modificadores e funcoes (ex.: `IC`, `T`, `CV`).
/// - `suffix`: tudo apos as letras, normalizado com hifen interno (ex.: `201`, `3326-04`,
///   `3371A-01`, `1150A1-01`).
/// - `raw`: texto original, sem espacos nas pontas.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct IsaTag {
    pub measured_variable: String,
    pub modifier: String,
    pub suffix: String,
    pub raw: String,
}

/// Partes do sufixo de uma tag.
///
/// `area` guarda o primeiro numero do sufixo. Com dois numeros (`PCV-3326-04`) ele e a
/// area; com um so (`FIC-201`) ele e o numero de malha. Use `area_code()` e
/// `loop_number()` para separar os dois casos.
///
/// Em `PBE-3371A-01`: area `3371`, unidade `A`, sequencia `01`.
/// Em `LS-1150A1-01`: area `1150`, unidade `A1`, sequencia `01`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagParts {
    pub area: String,
    pub unit: Option<String>,
    pub sequence: Option<String>,
    pub sequence_suffix: Option<String>,
}

impl TagParts {
    /// Numero de malha, quando a tag tem um unico numero (`FIC-201` -> `201`).
    pub fn loop_number(&self) -> Option<&str> {
        if self.sequence.is_none() {
            Some(&self.area)
        } else {
            None
        }
    }

    /// Area, quando a tag tem area e sequencia (`PCV-3326-04` -> `3326`).
    pub fn area_code(&self) -> Option<&str> {
        if self.sequence.is_some() {
            Some(&self.area)
        } else {
            None
        }
    }
}

impl IsaTag {
    /// Codigo normalizado, sempre com hifen (ex.: `FQI-5`, `LI-3326-17`).
    /// Quando a tag foi preservada em modo bruto (`measured_variable` e `modifier` vazios,
    /// ex.: tag com prefixo de unidade `10-PI-1211-05`), devolve `raw` intacto.
    pub fn full_code(&self) -> String {
        if self.measured_variable.is_empty() && self.modifier.is_empty() {
            if !self.raw.is_empty() {
                return self.raw.clone();
            }
            return self.suffix.clone();
        }
        format!(
            "{}{}-{}",
            self.measured_variable, self.modifier, self.suffix
        )
    }

    /// Letras de funcao completas (ex.: `PCV`, `PBE`).
    pub fn function_letters(&self) -> String {
        format!("{}{}", self.measured_variable, self.modifier)
    }

    /// Divide o sufixo em area, unidade e sequencia. Devolve `None` se o sufixo
    /// nao seguir o formato esperado (ex.: tag montada a mao).
    pub fn parts(&self) -> Option<TagParts> {
        let caps = suffix_regex().captures(&self.suffix)?;
        Some(TagParts {
            area: caps[1].to_string(),
            unit: caps.get(2).map(|m| m.as_str().to_string()),
            sequence: caps.get(3).map(|m| m.as_str().to_string()),
            sequence_suffix: caps.get(4).map(|m| m.as_str().to_string()),
        })
    }
}

#[allow(
    clippy::expect_used,
    reason = "regex literal constante validada pelo teste tag_regexes_compile"
)]
fn tag_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"^([A-Z])([A-Z]*)-?(\d+[A-Z]?\d*(?:-\d+[A-Z]?\d*)?)$")
            .expect("regex de tag invalida")
    })
}

#[allow(
    clippy::expect_used,
    reason = "regex literal constante validada pelo teste tag_regexes_compile"
)]
fn suffix_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"^(\d+)([A-Z]\d*)?(?:-(\d+)([A-Z]\d*)?)?$").expect("regex de sufixo invalida")
    })
}

#[allow(
    clippy::expect_used,
    reason = "regex literal constante validada pelo teste tag_regexes_compile"
)]
fn separator_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\s*-+\s*|\s+").expect("regex de separador invalida"))
}

/// Normaliza o texto de uma tag: troca travessoes Unicode por `-`, espacos Unicode por
/// espaco simples e colapsa qualquer sequencia de hifens e espacos em um unico `-`.
///
/// `PAHH-1150A1- 01` vira `PAHH-1150A1-01`, `PI-4170--03` vira `PI-4170-03` e
/// `LI 3326-17` vira `LI-3326-17`.
pub fn normalize_tag_text(input: &str) -> String {
    let mut s = String::with_capacity(input.len());
    for c in input.trim().chars() {
        match c {
            '\u{2010}'..='\u{2015}' | '\u{2212}' | '\u{FE63}' | '\u{FF0D}' => s.push('-'),
            c if c.is_whitespace() => s.push(' '),
            c => s.push(c),
        }
    }
    separator_regex().replace_all(&s, "-").into_owned()
}

/// Explica por que um texto ja normalizado nao e uma tag. Usado por `parse_tag`.
pub fn diagnose_tag(normalized: &str) -> TagErrorKind {
    let first = match normalized.chars().next() {
        None => return TagErrorKind::Empty,
        Some(c) => c,
    };
    if first.is_ascii_lowercase() {
        return TagErrorKind::Lowercase;
    }
    if !first.is_ascii_uppercase() {
        return TagErrorKind::StartsWithNonLetter;
    }
    for c in normalized.chars() {
        if c.is_ascii_lowercase() {
            return TagErrorKind::Lowercase;
        }
        if !(c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-') {
            return TagErrorKind::InvalidCharacter(c);
        }
    }
    if !normalized.chars().any(|c| c.is_ascii_digit()) {
        return TagErrorKind::MissingNumber;
    }
    if normalized.ends_with('-') {
        return TagErrorKind::TrailingSeparator;
    }
    let bytes = normalized.as_bytes();
    if bytes
        .windows(2)
        .any(|w| matches!(w, [b'-', c] if c.is_ascii_uppercase()))
    {
        return TagErrorKind::MultipleWords;
    }
    TagErrorKind::Malformed
}

pub fn parse_tag(input: &str) -> Result<IsaTag, IsaError> {
    let normalized = normalize_tag_text(input);
    match tag_regex().captures(&normalized) {
        Some(caps) => Ok(IsaTag {
            measured_variable: caps[1].to_string(),
            modifier: caps[2].to_string(),
            suffix: caps[3].to_string(),
            raw: input.trim().to_string(),
        }),
        None => Err(IsaError::Parse {
            input: input.to_string(),
            kind: diagnose_tag(&normalized),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn motivo(texto: &str) -> TagErrorKind {
        match parse_tag(texto) {
            Err(IsaError::Parse { kind, .. }) => kind,
            outro => panic!("esperava erro de parse para {:?}, veio {:?}", texto, outro),
        }
    }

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
        assert_eq!(p.unit, None);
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
        assert_eq!(p.unit.as_deref(), Some("A"));
        assert_eq!(p.sequence.as_deref(), Some("01"));

        let xy = parse_tag("XY-3371A-99").expect("tag valida");
        assert_eq!(xy.function_letters(), "XY");
        assert_eq!(xy.parts().expect("partes").sequence.as_deref(), Some("99"));
    }

    #[test]
    fn unidade_com_digito_depois_da_letra() {
        let ls = parse_tag("LS-1150A1-01").expect("tag valida");
        assert_eq!(ls.function_letters(), "LS");
        assert_eq!(ls.suffix, "1150A1-01");
        let p = ls.parts().expect("partes");
        assert_eq!(p.area, "1150");
        assert_eq!(p.unit.as_deref(), Some("A1"));
        assert_eq!(p.sequence.as_deref(), Some("01"));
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
    fn normaliza_espaco_apos_hifen_e_hifen_duplo() {
        let pahh = parse_tag("PAHH-1150A1- 01").expect("tag valida");
        assert_eq!(pahh.full_code(), "PAHH-1150A1-01");
        assert_eq!(pahh.raw, "PAHH-1150A1- 01");

        let pi = parse_tag("PI-4170--03").expect("tag valida");
        assert_eq!(pi.full_code(), "PI-4170-03");
        assert_eq!(pi.parts().expect("partes").sequence.as_deref(), Some("03"));
    }

    #[test]
    fn normaliza_travessao_e_espaco_unicode() {
        let en_dash = parse_tag("PI\u{2013}3326\u{2013}41").expect("tag valida");
        assert_eq!(en_dash.full_code(), "PI-3326-41");

        let nbsp = parse_tag("LI\u{00A0}3326-17").expect("tag valida");
        assert_eq!(nbsp.full_code(), "LI-3326-17");

        let hifen_nao_separavel = parse_tag("FIT\u{2011}3346\u{2011}54").expect("tag valida");
        assert_eq!(hifen_nao_separavel.full_code(), "FIT-3346-54");
    }

    #[test]
    fn normalize_tag_text_colapsa_separadores() {
        assert_eq!(normalize_tag_text("  PAHH-1150A1- 01 "), "PAHH-1150A1-01");
        assert_eq!(normalize_tag_text("LI 3326-17"), "LI-3326-17");
        assert_eq!(normalize_tag_text("PI-4170--03"), "PI-4170-03");
        assert_eq!(normalize_tag_text("A  -  B"), "A-B");
    }

    #[test]
    fn full_code_e_estavel_ao_reinterpretar() {
        for texto in [
            "PCV-3326-04",
            "LS-1150A1-01",
            "PI-4170--03",
            "LI 3326-17",
            "FQI5",
        ] {
            let a = parse_tag(texto).expect("tag valida");
            let b = parse_tag(&a.full_code()).expect("full_code valido");
            assert_eq!(a.full_code(), b.full_code(), "{}", texto);
        }
    }

    #[test]
    fn sufixo_simples_nao_tem_sequencia() {
        let p = parse_tag("FIC-201")
            .expect("tag valida")
            .parts()
            .expect("partes");
        assert_eq!(p.area, "201");
        assert_eq!(p.sequence, None);
    }

    #[test]
    fn malha_ou_area_conforme_o_numero_de_campos() {
        let simples = parse_tag("FIC-201")
            .expect("tag valida")
            .parts()
            .expect("partes");
        assert_eq!(simples.loop_number(), Some("201"));
        assert_eq!(simples.area_code(), None);

        let composta = parse_tag("PCV-3326-04")
            .expect("tag valida")
            .parts()
            .expect("partes");
        assert_eq!(composta.loop_number(), None);
        assert_eq!(composta.area_code(), Some("3326"));
    }

    #[test]
    fn rejeita_codigos_de_linha_e_sufixos_soltos() {
        assert!(parse_tag("3326-002 VC1").is_err());
        assert!(parse_tag("02-ASC-2RBS").is_err());
        assert!(parse_tag("FIC-201-").is_err());
        assert!(parse_tag("ICSS MCC XY 3371A-99").is_err());
        assert!(parse_tag("-").is_err());
        assert!(parse_tag("").is_err());
    }

    #[test]
    fn erro_informa_o_motivo() {
        assert_eq!(motivo(""), TagErrorKind::Empty);
        assert_eq!(motivo("ft-101"), TagErrorKind::Lowercase);
        assert_eq!(motivo("123"), TagErrorKind::StartsWithNonLetter);
        assert_eq!(motivo("3326-002 VC1"), TagErrorKind::StartsWithNonLetter);
        assert_eq!(motivo("-"), TagErrorKind::StartsWithNonLetter);
        assert_eq!(motivo("FIC-"), TagErrorKind::MissingNumber);
        assert_eq!(motivo("FIC-201-"), TagErrorKind::TrailingSeparator);
        assert_eq!(motivo("ICSS MCC XY 3371A-99"), TagErrorKind::MultipleWords);
        assert_eq!(
            motivo("LG/LIT 3326-17"),
            TagErrorKind::InvalidCharacter('/')
        );
    }

    #[test]
    fn erro_guarda_o_texto_original() {
        match parse_tag("LG/LIT 3326-17") {
            Err(IsaError::Parse { input, .. }) => assert_eq!(input, "LG/LIT 3326-17"),
            outro => panic!("resultado inesperado: {:?}", outro),
        }
    }

    #[test]
    fn tag_regexes_compile() {
        assert!(tag_regex().is_match("FT-101"));
        assert!(suffix_regex().is_match("3326A1-41"));
        assert!(separator_regex().is_match(" -- "));
    }
}
