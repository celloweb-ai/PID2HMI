//! Associacao tag-simbolo com confianca e rastreabilidade.

use crate::isa::IsaTag;

#[derive(Debug, Clone)]
pub struct TagSymbolLink {
    pub tag: IsaTag,
    pub symbol_id: String,
    pub confidence: f64,
    pub trace: String,
}

pub fn associate(tag: IsaTag, symbol_id: &str, confidence: f64) -> TagSymbolLink {
    TagSymbolLink {
        tag,
        symbol_id: symbol_id.to_string(),
        confidence,
        trace: format!("associated {} with {}", tag.full_code(), symbol_id),
    }
}
