//! Dicionario de simbolos ISA-5.1, catalogo de shapes HMI e reconhecedor.
//!
//! Nao foi compilado nem testado.

pub mod confidence;
pub mod dictionary;
pub mod hmi_catalog;
pub mod pid_legends;
pub mod recognizer;
pub mod yaml;

pub use confidence::Confidence;
pub use dictionary::{SymbolDef, SymbolDictionary};
pub use hmi_catalog::{HmiCatalog, HmiShapeDef};
pub use pid_legends::pid_legend_symbols;
pub use recognizer::SymbolRecognizer;
pub use yaml::{load_dictionary_yaml, save_dictionary_yaml};
