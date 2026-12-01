//! Dicionario de simbolos YAML.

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
