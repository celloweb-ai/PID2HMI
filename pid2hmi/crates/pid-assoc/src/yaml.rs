//! Persistencia de associacoes em YAML.

use std::path::Path;

use pid_isa::IsaTag;
use pid_model::Decision;
use serde::{Deserialize, Serialize};

use crate::{TagSymbolAssociator, TagSymbolLink};

#[derive(Debug, Serialize, Deserialize)]
pub struct LinksFile {
    pub links: Vec<LinkEntry>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct LinkEntry {
    pub tag_raw: String,
    pub measured_variable: String,
    pub modifier: String,
    pub suffix: String,
    pub symbol_id: String,
    pub confidence: f64,
    pub trace: String,
    pub decision: String,
}

pub fn load_links_yaml(path: &Path) -> Result<TagSymbolAssociator, std::io::Error> {
    let text = std::fs::read_to_string(path)?;
    let file: LinksFile = serde_yaml::from_str(&text)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string()))?;
    let mut assoc = TagSymbolAssociator::new();
    for entry in file.links {
        let tag = IsaTag {
            measured_variable: entry.measured_variable,
            modifier: entry.modifier,
            suffix: entry.suffix,
            raw: entry.tag_raw.clone(),
        };
        let _ = assoc.associate(tag, &entry.symbol_id, entry.confidence, &entry.trace);
        let _ = assoc.set_decision(
            &entry.tag_raw,
            entry.decision.parse().unwrap_or(Decision::Pendente),
        );
    }
    Ok(assoc)
}

pub fn save_links_yaml(path: &Path, assoc: &TagSymbolAssociator) -> Result<(), std::io::Error> {
    let entries: Vec<LinkEntry> = assoc
        .iter()
        .map(|l| LinkEntry {
            tag_raw: l.tag.raw.clone(),
            measured_variable: l.tag.measured_variable.clone(),
            modifier: l.tag.modifier.clone(),
            suffix: l.tag.suffix.clone(),
            symbol_id: l.symbol_id.clone(),
            confidence: l.confidence,
            trace: l.trace.clone(),
            decision: format!("{:?}", l.decision),
        })
        .collect();
    let file = LinksFile { links: entries };
    let text = serde_yaml::to_string(&file)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string()))?;
    std::fs::write(path, text)
}
