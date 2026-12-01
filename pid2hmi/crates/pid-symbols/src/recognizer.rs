//! Reconhecimento de simbolos por forma e posicao.

pub struct SymbolRecognizer;

impl SymbolRecognizer {
    pub fn new() -> Self {
        SymbolRecognizer
    }

    pub fn recognize(&self, _shape: &str) -> Option<String> {
        None
    }
}
