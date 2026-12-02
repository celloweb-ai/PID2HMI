//! Carga e gravacao do dicionario em YAML (ex: config/isa51_symbols.yaml).

use std::io::{Error, ErrorKind};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::dictionary::{SymbolDef, SymbolDictionary};

#[derive(Debug, Serialize, Deserialize)]
struct SymbolsFile {
    symbols: Vec<SymbolDef>,
}

pub fn load_dictionary_yaml(path: &Path) -> Result<SymbolDictionary, Error> {
    let text = std::fs::read_to_string(path)?;
    let file: SymbolsFile = serde_yaml::from_str(&text)
        .map_err(|e| Error::new(ErrorKind::InvalidData, e.to_string()))?;
    let mut dict = SymbolDictionary::new();
    for s in file.symbols {
        dict.add(s);
    }
    Ok(dict)
}

pub fn save_dictionary_yaml(path: &Path, dict: &SymbolDictionary) -> Result<(), Error> {
    let file = SymbolsFile {
        symbols: dict.iter().cloned().collect(),
    };
    let text = serde_yaml::to_string(&file)
        .map_err(|e| Error::new(ErrorKind::InvalidData, e.to_string()))?;
    std::fs::write(path, text)
}
