//! Busca de tags em texto livre (texto extraido de PDF ou de P&ID).
//!
//! `parse_tag` so aceita uma tag isolada. Aqui o texto inteiro e varrido e cada tag e
//! devolvida com a posicao no texto original. Tags compostas (`LG/LIT 3326-17`) viram uma
//! tag por funcao. Codigos de linha (`3326-002 VC1`, `02-ASC-2RBS`) sao descartados por
//! uma regra de contexto, e uma lista de letras de funcao conhecidas pode reforcar o filtro.
//! Hifen duplo e espaco depois do hifen (`PI-4170--03`, `PAHH-1150A1- 01`) sao aceitos.
//! Limites: tags quebradas em duas linhas nao sao unidas (junte as linhas antes) e a regra
//! de codigo de linha e heuristica. Nao foi compilado nem testado.

use std::collections::BTreeSet;
use std::ops::Range;
use std::sync::OnceLock;

use regex::Regex;

use crate::registry::TagRegistry;
use crate::tag::{parse_tag, IsaTag};

/// Uma tag encontrada no texto.
#[derive(Debug, Clone, PartialEq)]
pub struct TagMatch {
    /// Posicao em bytes no texto original.
    pub span: Range<usize>,
    /// Trecho do texto original.
    pub text: String,
    pub tag: IsaTag,
    /// A tag veio de uma forma composta (`LG/LIT 3326-17`).
    pub compound: bool,
}

#[derive(Debug, Clone)]
pub struct ScanOptions {
    /// Aceita letras minusculas (`li 3326-17`). Desligado por padrao, porque palavras comuns
    /// seguidas de numero viram falsos positivos.
    pub allow_lowercase: bool,
    /// Descarta candidatos que seguem um numero de linha (`3326-002 VC1`, `02-ASC`).
    pub reject_line_codes: bool,
    /// Se informado, so aceita tags cujas letras de funcao estejam no conjunto.
    pub function_letters: Option<BTreeSet<String>>,
}

impl Default for ScanOptions {
    fn default() -> Self {
        ScanOptions {
            allow_lowercase: false,
            reject_line_codes: true,
            function_letters: None,
        }
    }
}

impl ScanOptions {
    /// Usa como lista de permissao as letras de funcao do registro.
    pub fn with_registry(registry: &TagRegistry) -> Self {
        ScanOptions {
            function_letters: Some(registry.function_letters()),
            ..ScanOptions::default()
        }
    }
}

const CANDIDATE: &str =
    r"\b([A-Z]{1,6}(?:/[A-Z]{1,6})*)[ \t]*-*[ \t]*(\d+[A-Z]?\d*(?:[ \t]*-+[ \t]*\d+[A-Z]?\d*)?)\b";

#[allow(
    clippy::expect_used,
    reason = "regex literal constante validada pelo teste candidate_regex_compiles_for_both_modes"
)]
fn candidate_regex(ignore_case: bool) -> &'static Regex {
    static UPPER: OnceLock<Regex> = OnceLock::new();
    static ANY: OnceLock<Regex> = OnceLock::new();
    if ignore_case {
        ANY.get_or_init(|| {
            Regex::new(&format!("(?i){}", CANDIDATE)).expect("regex de candidato invalida")
        })
    } else {
        UPPER.get_or_init(|| Regex::new(CANDIDATE).expect("regex de candidato invalida"))
    }
}

/// Troca travessoes e espacos Unicode por equivalentes ASCII. Devolve o texto novo e, para
/// cada byte dele, a posicao em bytes do caractere de origem (mais um item final).
fn fold(text: &str) -> (String, Vec<usize>) {
    let mut out = String::with_capacity(text.len());
    let mut map = Vec::with_capacity(text.len() + 1);
    for (i, c) in text.char_indices() {
        let folded = match c {
            '\u{2010}'..='\u{2015}' | '\u{2212}' | '\u{FE63}' | '\u{FF0D}' => '-',
            c if c != '\n' && c != '\r' && c != '\t' && c != ' ' && c.is_whitespace() => ' ',
            c => c,
        };
        for _ in 0..folded.len_utf8() {
            map.push(i);
        }
        out.push(folded);
    }
    map.push(text.len());
    (out, map)
}

fn trailing_digits(bytes: &[u8]) -> usize {
    bytes
        .iter()
        .rev()
        .take_while(|b| b.is_ascii_digit())
        .count()
}

/// O candidato que comeca em `start` segue um numero de linha? `last_end` e o fim da ultima
/// tag aceita: um candidato colado nela (`PIT 3326-41 PI 3326-42`) nao conta como codigo.
fn preceded_by_line_code(folded: &str, start: usize, last_end: Option<usize>) -> bool {
    let Some(prefix) = folded.get(..start) else {
        return false;
    };
    let before = prefix.trim_end_matches([' ', '\t']);
    if last_end == Some(before.len()) {
        return false;
    }
    let b = before.as_bytes();
    if b.is_empty() {
        return false;
    }
    // "02-ASC": digito e hifen colados no candidato.
    if before.len() == start && matches!(b, [.., prev, b'-'] if prev.is_ascii_digit()) {
        return true;
    }
    // "3326-002 VC1": dois numeros ligados por hifen logo antes do candidato.
    let second = trailing_digits(b);
    if second == 0 {
        return false;
    }
    let Some(rest) = b.get(..b.len().saturating_sub(second)) else {
        return false;
    };
    let Some(before_hyphen) = rest.strip_suffix(b"-") else {
        return false;
    };
    trailing_digits(before_hyphen) > 0
}

/// Varre o texto com as opcoes padrao.
pub fn find_tags(text: &str) -> Vec<TagMatch> {
    find_tags_with(text, &ScanOptions::default())
}

/// Varre o texto e devolve as tags na ordem em que aparecem.
pub fn find_tags_with(text: &str, options: &ScanOptions) -> Vec<TagMatch> {
    let (folded, map) = fold(text);
    let regex = candidate_regex(options.allow_lowercase);
    let mut found = Vec::new();
    let mut last_end: Option<usize> = None;

    for caps in regex.captures_iter(&folded) {
        let Some(whole) = caps.get(0) else {
            continue;
        };
        if options.reject_line_codes && preceded_by_line_code(&folded, whole.start(), last_end) {
            continue;
        }
        let (Some(m_letters), Some(m_suffix)) = (caps.get(1), caps.get(2)) else {
            continue;
        };
        let letters = m_letters.as_str().to_uppercase();
        let suffix = m_suffix.as_str().to_uppercase();
        let compound = letters.contains('/');
        let (Some(&orig_start), Some(&orig_end)) = (map.get(whole.start()), map.get(whole.end()))
        else {
            continue;
        };
        let span = orig_start..orig_end;
        let Some(original_slice) = text.get(span.clone()) else {
            continue;
        };
        let original = original_slice.to_string();

        let mut produced = false;
        for part in letters.split('/') {
            if let Some(allowed) = &options.function_letters {
                if !allowed.contains(part) {
                    continue;
                }
            }
            if let Ok(mut tag) = parse_tag(&format!("{}-{}", part, suffix)) {
                tag.raw = original.clone();
                found.push(TagMatch {
                    span: span.clone(),
                    text: original.clone(),
                    tag,
                    compound,
                });
                produced = true;
            }
        }
        if produced {
            last_end = Some(whole.end());
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::{RegistryEntry, RegistryStatus};

    fn codes(matches: &[TagMatch]) -> Vec<String> {
        matches.iter().map(|m| m.tag.full_code()).collect()
    }

    #[test]
    fn tag_com_espaco() {
        let m = find_tags("LI 3326-17");
        assert_eq!(codes(&m), vec!["LI-3326-17"]);
        assert_eq!(m[0].span, 0..10);
        assert_eq!(m[0].text, "LI 3326-17");
        assert!(!m[0].compound);
    }

    #[test]
    fn tag_no_meio_de_uma_frase_com_posicao() {
        let m = find_tags("Ver LI-3326-17 agora, (PI-3326-41).");
        assert_eq!(codes(&m), vec!["LI-3326-17", "PI-3326-41"]);
        assert_eq!(m[0].span, 4..14);
        assert_eq!(
            &"Ver LI-3326-17 agora, (PI-3326-41)."[m[1].span.clone()],
            "PI-3326-41"
        );
    }

    #[test]
    fn pega_so_a_tag_no_fim_de_um_texto_de_referencia() {
        let m = find_tags("ICSS MCC XY 3371A-99");
        assert_eq!(codes(&m), vec!["XY-3371A-99"]);
        assert_eq!(m[0].text, "XY 3371A-99");
    }

    #[test]
    fn tag_composta_vira_uma_tag_por_funcao() {
        let m = find_tags("LG/LIT 3326-17");
        assert_eq!(codes(&m), vec!["LG-3326-17", "LIT-3326-17"]);
        assert!(m.iter().all(|x| x.compound));
        assert!(m.iter().all(|x| x.text == "LG/LIT 3326-17"));
    }

    #[test]
    fn descarta_codigos_de_linha() {
        assert!(find_tags("3326-002 VC1").is_empty());
        assert!(find_tags("02-ASC-2RBS").is_empty());
    }

    #[test]
    fn codigo_de_linha_desligado_aceita_o_candidato() {
        let opts = ScanOptions {
            reject_line_codes: false,
            ..ScanOptions::default()
        };
        assert_eq!(codes(&find_tags_with("3326-002 VC1", &opts)), vec!["VC-1"]);
    }

    #[test]
    fn tags_seguidas_nao_sao_confundidas_com_codigo_de_linha() {
        let m = find_tags("PIT 3326-41 PI 3326-42");
        assert_eq!(codes(&m), vec!["PIT-3326-41", "PI-3326-42"]);
    }

    #[test]
    fn hifen_duplo_e_espaco_apos_hifen() {
        let m = find_tags("PI-4170--03 e PAHH-1150A1- 01");
        assert_eq!(codes(&m), vec!["PI-4170-03", "PAHH-1150A1-01"]);
        assert_eq!(m[0].text, "PI-4170--03");
        assert_eq!(m[1].text, "PAHH-1150A1- 01");
    }

    #[test]
    fn travessao_unicode_mantem_o_trecho_original() {
        let texto = "PI\u{2013}3326\u{2013}41";
        let m = find_tags(texto);
        assert_eq!(codes(&m), vec!["PI-3326-41"]);
        assert_eq!(m[0].span, 0..texto.len());
        assert_eq!(m[0].text, texto);
    }

    #[test]
    fn espaco_nao_separavel_entre_letras_e_numero() {
        let m = find_tags("LI\u{00A0}3326-17");
        assert_eq!(codes(&m), vec!["LI-3326-17"]);
    }

    #[test]
    fn minusculas_so_com_a_opcao() {
        assert!(find_tags("li 3326-17").is_empty());
        let opts = ScanOptions {
            allow_lowercase: true,
            ..ScanOptions::default()
        };
        assert_eq!(
            codes(&find_tags_with("li 3326-17", &opts)),
            vec!["LI-3326-17"]
        );
    }

    #[test]
    fn lista_de_letras_conhecidas_reforca_o_filtro() {
        let mut letters = BTreeSet::new();
        letters.insert("PI".to_string());
        let opts = ScanOptions {
            function_letters: Some(letters),
            ..ScanOptions::default()
        };
        let m = find_tags_with("PI 3326-41 e VC1 FOO 12", &opts);
        assert_eq!(codes(&m), vec!["PI-3326-41"]);
    }

    #[test]
    fn opcoes_a_partir_do_registro() {
        let registry = TagRegistry::from_entries(vec![RegistryEntry::new(
            "PIT-3326-41",
            "PI-3326-41",
            "barg",
            "descricao",
            RegistryStatus::Active,
        )]);
        let opts = ScanOptions::with_registry(&registry);
        let m = find_tags_with("PIT 3326-41, PI 3326-41 e XYZ 12", &opts);
        assert_eq!(codes(&m), vec!["PIT-3326-41", "PI-3326-41"]);
    }

    #[test]
    fn texto_sem_tags() {
        assert!(find_tags("").is_empty());
        assert!(find_tags("WATER CLARIFIER STORAGE TANK").is_empty());
    }

    #[test]
    fn candidate_regex_compiles_for_both_modes() {
        assert!(candidate_regex(false).is_match("FT-101"));
        assert!(candidate_regex(true).is_match("ft-101"));
    }
}
