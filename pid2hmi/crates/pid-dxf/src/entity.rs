//! Entidades DXF (LINE, CIRCLE, INSERT, ATTRIB, etc.).

#[derive(Debug, Clone)]
pub struct DxfEntity {
    pub r#type: String,
    pub layer: String,
    pub handle: String,
    pub attributes: Vec<(String, String)>,
    pub start_x: Option<f64>,
    pub start_y: Option<f64>,
    pub end_x: Option<f64>,
    pub end_y: Option<f64>,
    pub center_x: Option<f64>,
    pub center_y: Option<f64>,
    pub radius: Option<f64>,
    pub block_name: Option<String>,
}

impl DxfEntity {
    pub fn new(r#type: &str, layer: &str, handle: &str) -> Self {
        DxfEntity {
            r#type: r#type.to_string(),
            layer: layer.to_string(),
            handle: handle.to_string(),
            attributes: Vec::new(),
            start_x: None,
            start_y: None,
            end_x: None,
            end_y: None,
            center_x: None,
            center_y: None,
            radius: None,
            block_name: None,
        }
    }

    pub fn set_attribute(&mut self, key: &str, value: &str) {
        self.attributes.push((key.to_string(), value.to_string()));
    }

    pub fn get_attribute(&self, key: &str) -> Option<&String> {
        self.attributes
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v)
    }

    /// Texto visivel da entidade, quando ela carrega texto.
    ///
    /// - `TEXT`: o valor do codigo de grupo 1.
    /// - `MTEXT`: os trechos do codigo 3 seguidos do codigo 1, sem os codigos de formatacao
    ///   (`\P` vira quebra de linha, `{\fArial;...}` perde o prefixo de fonte).
    /// - `ATTRIB`: o valor do atributo.
    ///
    /// Os valores do parser vem sem espacos nas pontas de cada linha do DXF; um espaco que
    /// caia exatamente na fronteira entre dois trechos de MTEXT se perde.
    pub fn text_content(&self) -> Option<String> {
        match self.r#type.as_str() {
            "TEXT" => self.get_attribute("text").cloned(),
            "ATTRIB" => self.get_attribute("value").cloned(),
            "MTEXT" => {
                let mut raw = String::new();
                for (k, v) in &self.attributes {
                    if k == "text_chunk" {
                        raw.push_str(v);
                    }
                }
                if let Some(last) = self.get_attribute("text") {
                    raw.push_str(last);
                }
                if raw.is_empty() {
                    None
                } else if self.get_attribute("mtext_stripped").is_some() {
                    Some(raw)
                } else {
                    Some(strip_mtext_codes(&raw))
                }
            }
            _ => None,
        }
    }
}

/// Remove os codigos de formatacao de MTEXT, mantendo o texto e as quebras de linha.
fn strip_mtext_codes(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        match c {
            '{' | '}' => {}
            '\\' => match chars.next() {
                Some('P') | Some('p') => out.push('\n'),
                Some('~') => out.push(' '),
                Some('\\') => out.push('\\'),
                Some('{') => out.push('{'),
                Some('}') => out.push('}'),
                Some('L') | Some('l') | Some('O') | Some('o') | Some('K') | Some('k') => {}
                Some(_) => {
                    for n in chars.by_ref() {
                        if n == ';' {
                            break;
                        }
                    }
                }
                None => {}
            },
            _ => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texto_simples() {
        let mut e = DxfEntity::new("TEXT", "INSTRUMENTS", "1");
        e.set_attribute("text", "FT-101");
        assert_eq!(e.text_content().as_deref(), Some("FT-101"));
    }

    #[test]
    fn valor_do_atributo() {
        let mut e = DxfEntity::new("ATTRIB", "INSTRUMENTS", "1");
        e.set_attribute("tag", "TAG");
        e.set_attribute("value", "LIT-3326-17");
        assert_eq!(e.text_content().as_deref(), Some("LIT-3326-17"));
    }

    #[test]
    fn mtext_junta_trechos_e_remove_formatacao() {
        let mut e = DxfEntity::new("MTEXT", "0", "");
        e.set_attribute("text_chunk", "{\\fArial|b0;FT-101}\\P");
        e.set_attribute("text", "{\\C1;PT-102}");
        assert_eq!(e.text_content().as_deref(), Some("FT-101\nPT-102"));
    }

    #[test]
    fn codigos_simples_de_mtext() {
        assert_eq!(strip_mtext_codes("A\\~B"), "A B");
        assert_eq!(strip_mtext_codes("\\Lsub\\l"), "sub");
        assert_eq!(strip_mtext_codes("\\\\{x\\}"), "\\x}");
    }

    #[test]
    fn entidade_sem_texto() {
        let e = DxfEntity::new("LINE", "0", "");
        assert_eq!(e.text_content(), None);
        assert_eq!(DxfEntity::new("TEXT", "0", "").text_content(), None);
        assert_eq!(DxfEntity::new("MTEXT", "0", "").text_content(), None);
    }
}
