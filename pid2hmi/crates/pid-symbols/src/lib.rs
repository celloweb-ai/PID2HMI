//! Dicionario de simbolos ISA-5.1 e reconhecedor.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SymbolDef {
    pub id: String,
    pub name: String,
    pub category: String,
    pub shape: String,
}

pub struct SymbolDictionary {
    symbols: Vec<SymbolDef>,
}

impl SymbolDictionary {
    pub fn new() -> Self {
        SymbolDictionary { symbols: Vec::new() }
    }

    pub fn add(&mut self, def: SymbolDef) {
        self.symbols.push(def);
    }

    pub fn find_by_id(&self, id: &str) -> Option<&SymbolDef> {
        self.symbols.iter().find(|s| s.id == id)
    }
}

pub struct SymbolRecognizer;

impl SymbolRecognizer {
    pub fn recognize(&self, _shape: &str) -> Option<String> {
        None
    }
}

pub struct Confidence(pub f64)
