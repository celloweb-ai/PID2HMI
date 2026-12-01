//! Consulta de simbolos no dicionario.
//!
//! Ainda nao reconhece geometria: apenas consulta por id, nome e texto.

use crate::dictionary::{SymbolDef, SymbolDictionary};

pub struct SymbolRecognizer {
    dictionary: SymbolDictionary,
}

impl SymbolRecognizer {
    pub fn new() -> Self {
        SymbolRecognizer {
            dictionary: SymbolDictionary::with_isa51(),
        }
    }

    pub fn with_dictionary(dictionary: SymbolDictionary) -> Self {
        SymbolRecognizer { dictionary }
    }

    pub fn dictionary(&self) -> &SymbolDictionary {
        &self.dictionary
    }

    pub fn recognize_by_id(&self, id: &str) -> Option<&SymbolDef> {
        self.dictionary.find_by_id(id)
    }

    /// Busca por trecho (sem diferenciar maiusculas) em nome, forma ou letras ISA.
    pub fn search(&self, text: &str) -> Vec<&SymbolDef> {
        let t = text.to_lowercase();
        if t.is_empty() {
            return Vec::new();
        }
        self.dictionary
            .iter()
            .filter(|s| {
                s.name.to_lowercase().contains(&t)
                    || s.shape.to_lowercase().contains(&t)
                    || s.isa_letters.to_lowercase().contains(&t)
            })
            .collect()
    }
}

impl Default for SymbolRecognizer {
    fn default() -> Self {
        Self::new()
    }
}
