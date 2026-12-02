//! Gerenciador de associacoes tag -> simbolo.

use std::collections::HashMap;

use pid_geom::{IndexedPoint, Point, PointIndex};
use pid_isa::{normalize_tag_text, parse_tag, IsaTag};
use pid_model::Decision;
use pid_symbols::SymbolDictionary;

use crate::{LinkError, LinkResult};

/// Tag ISA posicionada no plano 2D do P&ID (coordenadas DXF/PDF).
#[derive(Debug, Clone)]
pub struct PositionedTag {
    pub tag: IsaTag,
    pub position: Point,
}

/// Simbolo P&ID posicionado no plano 2D com identificador do dicionario ISA.
#[derive(Debug, Clone)]
pub struct PositionedSymbol {
    pub symbol_id: String,
    pub position: Point,
}

#[derive(Debug, Clone)]
pub struct TagSymbolLink {
    pub tag: IsaTag,
    pub symbol_id: String,
    pub confidence: f64,
    pub trace: String,
    pub decision: Decision,
}

impl TagSymbolLink {
    pub fn new(tag: IsaTag, symbol_id: &str, confidence: f64, trace: &str) -> Self {
        TagSymbolLink {
            tag,
            symbol_id: symbol_id.to_string(),
            confidence: confidence.clamp(0.0, 1.0),
            trace: trace.to_string(),
            decision: Decision::Pendente,
        }
    }

    pub fn full_code(&self) -> String {
        self.tag.full_code()
    }
}

/// Chave de busca a partir de um texto digitado: usa o codigo normalizado da tag e, se o
/// texto nao for uma tag valida, so a normalizacao de espacos e hifens.
fn key_of(code: &str) -> String {
    parse_tag(code)
        .map(|t| t.full_code())
        .unwrap_or_else(|_| normalize_tag_text(code))
}

pub struct TagSymbolAssociator {
    links: HashMap<String, TagSymbolLink>, // chave = tag.full_code()
    dictionary: SymbolDictionary,
}

impl TagSymbolAssociator {
    pub fn new() -> Self {
        TagSymbolAssociator {
            links: HashMap::new(),
            dictionary: SymbolDictionary::with_isa51(),
        }
    }

    pub fn with_dictionary(dictionary: SymbolDictionary) -> Self {
        TagSymbolAssociator {
            links: HashMap::new(),
            dictionary,
        }
    }

    /// Associa uma tag a um simbolo do dicionario.
    /// Retorna erro se a tag ja estiver associada, em qualquer grafia (`FT 101` = `FT-101`).
    pub fn associate(
        &mut self,
        tag: IsaTag,
        symbol_id: &str,
        confidence: f64,
        trace: &str,
    ) -> LinkResult<TagSymbolLink> {
        let key = tag.full_code();
        if self.links.contains_key(&key) {
            return Err(LinkError::DuplicateTag(key));
        }
        if self.dictionary.find_by_id(symbol_id).is_none() {
            return Err(LinkError::UnknownSymbol(symbol_id.to_string()));
        }
        let link = TagSymbolLink::new(tag, symbol_id, confidence, trace);
        self.links.insert(key, link.clone());
        Ok(link)
    }

    /// Associa tags posicionadas aos simbolos mais proximos em `O((T + S) log S)` via R*-tree,
    /// substituindo varreduras `O(T * S)`. Ignora simbolos fora do dicionario e distancias acima de `max_distance`.
    pub fn associate_spatial(
        &mut self,
        tags: &[PositionedTag],
        symbols: &[PositionedSymbol],
        max_distance: f64,
    ) -> Vec<TagSymbolLink> {
        if !max_distance.is_finite() || max_distance < 0.0 || tags.is_empty() || symbols.is_empty()
        {
            return Vec::new();
        }

        let indexed_symbols: Vec<IndexedPoint<&str>> = symbols
            .iter()
            .filter(|s| {
                s.position.is_finite() && self.dictionary.find_by_id(&s.symbol_id).is_some()
            })
            .map(|s| IndexedPoint::new(s.position, s.symbol_id.as_str()))
            .collect();
        if indexed_symbols.is_empty() {
            return Vec::new();
        }

        let index = PointIndex::bulk_load(indexed_symbols);
        let mut created = Vec::new();

        for item in tags {
            if !item.position.is_finite() {
                continue;
            }
            let Some(nearest) = index.nearest(item.position) else {
                continue;
            };
            let dist = item.position.distance_to(&nearest.point);
            if dist > max_distance {
                continue;
            }
            let confidence = if max_distance > f64::EPSILON {
                (1.0 - (dist / max_distance) * 0.5).clamp(0.5, 1.0)
            } else {
                1.0
            };
            let trace = format!("rstar nearest (dist={dist:.2})");
            if let Ok(link) = self.associate(item.tag.clone(), nearest.data, confidence, &trace) {
                created.push(link);
            }
        }

        created
    }

    /// Busca o link pelo codigo da tag (ex: "FT-101" ou "FT 101").
    pub fn find_by_tag(&self, tag_code: &str) -> Option<&TagSymbolLink> {
        self.links.get(&key_of(tag_code))
    }

    /// Busca o link por id do simbolo.
    pub fn find_by_symbol(&self, symbol_id: &str) -> Option<&TagSymbolLink> {
        self.links.values().find(|l| l.symbol_id == symbol_id)
    }

    /// Lista todos os links.
    pub fn iter(&self) -> impl Iterator<Item = &TagSymbolLink> {
        self.links.values()
    }

    /// Atualiza a decisao de revisao de um link.
    pub fn set_decision(&mut self, tag_code: &str, decision: Decision) -> LinkResult<()> {
        let link = self
            .links
            .get_mut(&key_of(tag_code))
            .ok_or_else(|| LinkError::NotFound(tag_code.to_string()))?;
        link.decision = decision;
        Ok(())
    }

    /// Retorna apenas links com decisao Aceito.
    pub fn accepted(&self) -> Vec<&TagSymbolLink> {
        self.links
            .values()
            .filter(|l| l.decision == Decision::Aceito)
            .collect()
    }

    /// Retorna apenas links com decisao Rejeitado.
    pub fn rejected(&self) -> Vec<&TagSymbolLink> {
        self.links
            .values()
            .filter(|l| l.decision == Decision::Rejeitado)
            .collect()
    }

    pub fn len(&self) -> usize {
        self.links.len()
    }

    pub fn is_empty(&self) -> bool {
        self.links.is_empty()
    }

    pub fn dictionary(&self) -> &SymbolDictionary {
        &self.dictionary
    }
}

impl Default for TagSymbolAssociator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn associa_e_busca() {
        let mut a = TagSymbolAssociator::new();
        let tag = parse_tag("FT-101").unwrap();
        let link = a.associate(tag, "S26", 0.9, "extraido do DXF").unwrap();
        assert_eq!(link.symbol_id, "S26");
        assert!(a.find_by_tag("FT-101").is_some());
    }

    #[test]
    fn rejeita_tag_duplicada() {
        let mut a = TagSymbolAssociator::new();
        let tag = parse_tag("FT-101").unwrap();
        a.associate(tag, "S26", 0.9, "x").unwrap();
        let tag2 = parse_tag("FT-101").unwrap();
        assert!(a.associate(tag2, "S27", 0.8, "y").is_err());
    }

    #[test]
    fn mesma_tag_em_grafias_diferentes_e_duplicada() {
        let mut a = TagSymbolAssociator::new();
        a.associate(parse_tag("FT-101").unwrap(), "S26", 0.9, "x")
            .unwrap();
        let r = a.associate(parse_tag("FT 101").unwrap(), "S27", 0.8, "y");
        assert!(matches!(r, Err(LinkError::DuplicateTag(c)) if c == "FT-101"));
        assert_eq!(a.len(), 1);
    }

    #[test]
    fn busca_e_decisao_aceitam_outras_grafias() {
        let mut a = TagSymbolAssociator::new();
        a.associate(parse_tag("FT-101").unwrap(), "S26", 0.9, "x")
            .unwrap();
        assert!(a.find_by_tag("FT 101").is_some());
        assert!(a.find_by_tag("FT-102").is_none());
        a.set_decision("FT 101", Decision::Aceito).unwrap();
        assert_eq!(a.accepted().len(), 1);
        assert!(a.set_decision("FT-999", Decision::Aceito).is_err());
    }

    #[test]
    fn rejeita_simbolo_desconhecido() {
        let mut a = TagSymbolAssociator::new();
        let tag = parse_tag("FT-101").unwrap();
        assert!(a.associate(tag, "S99", 0.5, "x").is_err());
    }

    #[test]
    fn filtra_por_decisao() {
        let mut a = TagSymbolAssociator::new();
        let t1 = parse_tag("FT-101").unwrap();
        let t2 = parse_tag("PT-102").unwrap();
        a.associate(t1, "S26", 0.9, "x").unwrap();
        a.associate(t2, "S27", 0.8, "y").unwrap();
        a.set_decision("FT-101", Decision::Aceito).unwrap();
        a.set_decision("PT-102", Decision::Rejeitado).unwrap();
        assert_eq!(a.accepted().len(), 1);
        assert_eq!(a.rejected().len(), 1);
    }

    #[test]
    fn associa_espacialmente_via_rstar_respeitando_raio_e_dicionario() {
        let mut a = TagSymbolAssociator::new();
        let tags = vec![
            PositionedTag {
                tag: parse_tag("FT-101").unwrap(),
                position: Point::new(10.0, 10.0),
            },
            PositionedTag {
                tag: parse_tag("PT-202").unwrap(),
                position: Point::new(100.0, 100.0),
            },
            PositionedTag {
                tag: parse_tag("TT-303").unwrap(),
                position: Point::new(500.0, 500.0),
            },
        ];
        let symbols = vec![
            PositionedSymbol {
                symbol_id: "UNKNOWN_ID".into(),
                position: Point::new(10.5, 10.0),
            },
            PositionedSymbol {
                symbol_id: "S26".into(),
                position: Point::new(12.0, 10.0),
            },
            PositionedSymbol {
                symbol_id: "S27".into(),
                position: Point::new(101.0, 100.0),
            },
        ];

        let links = a.associate_spatial(&tags, &symbols, 15.0);
        assert_eq!(links.len(), 2);
        assert_eq!(a.find_by_tag("FT-101").unwrap().symbol_id, "S26");
        assert_eq!(a.find_by_tag("PT-202").unwrap().symbol_id, "S27");
        assert!(a.find_by_tag("TT-303").is_none());
        assert!(a.find_by_tag("FT-101").unwrap().confidence > 0.8);
    }
}
