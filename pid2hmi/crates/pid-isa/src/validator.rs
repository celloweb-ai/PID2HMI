//! Validacao de tags conforme a norma ISA-5.1.
//!
//! `validate_tag` so recusa tags estruturalmente quebradas. `check_tag` confere as letras
//! contra as tabelas e devolve avisos, sem recusar tags de projeto fora da norma.
//! Nao foi compilado nem testado.

use crate::tables::{
    is_first_letter_user_choice, is_succeeding_letter, is_succeeding_user_choice,
    is_variable_modifier,
};
use crate::tag::IsaTag;
use crate::IsaError;

/// Classe da funcao identificada pelas letras da tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TagKind {
    Instrument,
    /// Designacao de alarme (LAH, LALL, PAHH...), nao um instrumento fisico.
    AlarmDesignation,
}

/// Aviso sobre uma letra da tag. `position` e o indice (a partir de 0) nas letras de funcao.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TagWarning {
    /// Primeira letra que a norma deixa para o usuario (C, D, G, M, N, O).
    UserChoiceFirstLetter { letter: char },
    /// Letra seguinte que a norma deixa para o usuario (B, N).
    UserChoiceSucceedingLetter { letter: char, position: usize },
    /// Letra que a tabela nao permite nessa posicao (F e J depois do modificador).
    LetterNotAllowedHere { letter: char, position: usize },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagReport {
    pub kind: TagKind,
    pub warnings: Vec<TagWarning>,
}

/// As letras de funcao formam uma designacao de alarme (terminam em AH, AL, AHH ou ALL)?
pub fn is_alarm_designation(letters: &str) -> bool {
    ['A', 'H', 'L'].iter().all(|c| c.is_ascii_uppercase())
        && ["AHH", "ALL", "AH", "AL"]
            .iter()
            .any(|s| letters.ends_with(s) && letters.len() > s.len())
}

/// Confere as letras da tag contra as tabelas da ISA-5.1.
pub fn check_tag(tag: &IsaTag) -> TagReport {
    let letters = tag.function_letters();
    let mut warnings = Vec::new();

    if let Some(first) = letters.chars().next() {
        if is_first_letter_user_choice(first) {
            warnings.push(TagWarning::UserChoiceFirstLetter { letter: first });
        }
    }
    for (position, letter) in letters.chars().enumerate().skip(1) {
        if is_succeeding_user_choice(letter) {
            warnings.push(TagWarning::UserChoiceSucceedingLetter { letter, position });
        }
        let allowed =
            is_succeeding_letter(letter) || (position == 1 && is_variable_modifier(letter));
        if !allowed {
            warnings.push(TagWarning::LetterNotAllowedHere { letter, position });
        }
    }

    let kind = if is_alarm_designation(&letters) {
        TagKind::AlarmDesignation
    } else {
        TagKind::Instrument
    };
    TagReport { kind, warnings }
}

/// Recusa tags estruturalmente quebradas: a variavel medida deve ser uma unica letra A-Z.
pub fn validate_tag(tag: &IsaTag) -> Result<(), IsaError> {
    let mut chars = tag.measured_variable.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) if c.is_ascii_uppercase() => Ok(()),
        _ => Err(IsaError::InvalidTag(tag.raw.clone())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tag::parse_tag;

    #[test]
    fn aceita_tag_valida() {
        let tag = parse_tag("FT-101").expect("tag valida");
        assert!(validate_tag(&tag).is_ok());
    }

    #[test]
    fn rejeita_variavel_medida_vazia() {
        let tag = IsaTag {
            measured_variable: String::new(),
            modifier: String::new(),
            suffix: "1".to_string(),
            raw: "-1".to_string(),
        };
        assert!(validate_tag(&tag).is_err());
    }

    #[test]
    fn rejeita_variavel_medida_com_mais_de_uma_letra() {
        let tag = IsaTag {
            measured_variable: "PT".to_string(),
            modifier: String::new(),
            suffix: "1".to_string(),
            raw: "PT-1".to_string(),
        };
        assert!(validate_tag(&tag).is_err());
    }

    #[test]
    fn instrumentos_comuns_nao_geram_aviso() {
        for texto in [
            "PIT-1001-08",
            "TIT-1001-09",
            "FIT-1561-01",
            "LIT-3326-17",
            "PDIT-1001-01",
            "LT-1001-01",
            "AIT-7201-03",
            "VT-1001-01",
            "PDIC-1001-01",
            "PK-2071-08",
            "FQI-1040-51",
            "ZSO-1001-01",
            "PCV-3326-04",
            "SDV-3326-08",
            "LS-1150A1-01",
        ] {
            let r = check_tag(&parse_tag(texto).expect("tag valida"));
            assert_eq!(r.kind, TagKind::Instrument, "{}", texto);
            assert!(r.warnings.is_empty(), "{}: {:?}", texto, r.warnings);
        }
    }

    #[test]
    fn designacoes_de_alarme_sao_classificadas() {
        for texto in [
            "LALL-1150A1-01",
            "PAHH-1150A1-01",
            "LAH-1001-01",
            "TAL-1001-01",
        ] {
            let r = check_tag(&parse_tag(texto).expect("tag valida"));
            assert_eq!(r.kind, TagKind::AlarmDesignation, "{}", texto);
        }
        assert!(!is_alarm_designation("AH"));
        assert!(!is_alarm_designation("LSH"));
        assert!(!is_alarm_designation("LSHH"));
        assert!(!is_alarm_designation("PIT"));
    }

    #[test]
    fn letra_de_escolha_do_usuario_gera_aviso() {
        let pump = check_tag(&parse_tag("PBE-3371A-01").expect("tag valida"));
        assert_eq!(
            pump.warnings,
            vec![TagWarning::UserChoiceSucceedingLetter {
                letter: 'B',
                position: 1
            }]
        );

        let dens = check_tag(&parse_tag("DT-1001").expect("tag valida"));
        assert_eq!(
            dens.warnings,
            vec![TagWarning::UserChoiceFirstLetter { letter: 'D' }]
        );
    }

    #[test]
    fn letra_fora_de_posicao_gera_aviso() {
        let r = check_tag(&parse_tag("PCJ-1001").expect("tag valida"));
        assert_eq!(
            r.warnings,
            vec![TagWarning::LetterNotAllowedHere {
                letter: 'J',
                position: 2
            }]
        );
    }
}
