//! Algoritmo de associacao tag-simbolo.

use pid_isa::IsaTag;

#[derive(Debug, Clone)]
pub struct TagSymbolLink {
    pub tag: IsaTag,
    pub symbol_id: String,
    pub confidence: f64,
    pub trace: String,
}

pub fn associate(tag: IsaTag, symbol_id: &str, confidence: f64) -> TagSymbolLink {
    let trace = format!("associated {} with {}", tag.full_code(), symbol_id);
    TagSymbolLink {
        tag,
        symbol_id: symbol_id.to_string(),
        confidence,
        trace,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pid_isa::parse_tag;

    #[test]
    fn associa_tag_e_gera_trace() {
        let tag = parse_tag("FT-101").expect("tag valida");
        let link = associate(tag, "ft_circle", 0.8);
        assert_eq!(link.symbol_id, "ft_circle");
        assert_eq!(link.tag.full_code(), "FT-101");
        assert_eq!(link.trace, "associated FT-101 with ft_circle");
        assert!((link.confidence - 0.8).abs() < f64::EPSILON);
    }
}
