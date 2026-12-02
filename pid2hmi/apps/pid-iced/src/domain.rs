use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Instrument {
    pub tag: String,
    pub function: String,
    pub unit: String,
    pub decision: String,
    pub layer: String,
    pub handle: String,
    pub x: Option<f64>,
    pub y: Option<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pdf_sources: Vec<crate::pdf::PdfSource>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Project {
    pub name: String,
    pub instruments: Vec<Instrument>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Unit {
    pub canonical: String,
    pub aliases: Vec<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Catalog {
    pub units: Vec<Unit>,
}
impl Default for Catalog {
    fn default() -> Self {
        let values: &[(&str, &[&str])] = &[
            ("barg", &["bar g"]),
            ("bar", &[]),
            ("bar/min", &[]),
            ("m3/h", &["m3/hr", "m³/h"]),
            ("l/h", &["L/h"]),
            ("degC", &["°C"]),
            ("mm", &[]),
            ("m", &[]),
            ("%", &[]),
            ("mm/s", &[]),
            ("ppm", &[]),
        ];
        Self {
            units: values
                .iter()
                .map(|(c, a)| Unit {
                    canonical: (*c).into(),
                    aliases: a.iter().map(|s| (*s).into()).collect(),
                })
                .collect(),
        }
    }
}
impl Catalog {
    pub fn validate(&self) -> Result<(), String> {
        if self.units.is_empty() || self.units.len() > 1000 {
            return Err("Invalid catalog size / Tamanho de catálogo inválido".into());
        }
        let mut seen = HashSet::new();
        for u in &self.units {
            for s in std::iter::once(&u.canonical).chain(u.aliases.iter()) {
                if s.is_empty() || s != s.trim() || !seen.insert(s) {
                    return Err("Invalid or duplicated alias / Alias inválido ou duplicado".into());
                }
            }
        }
        Ok(())
    }
    pub fn normalize(&self, value: &str) -> Option<String> {
        let v = value.trim();
        if v.is_empty() {
            return Some(String::new());
        }
        self.units
            .iter()
            .find(|u| u.canonical == v || u.aliases.iter().any(|a| a == v))
            .map(|u| u.canonical.clone())
    }
}
#[derive(Debug, Clone, Deserialize)]
pub struct Mapping {
    pub tag_no_norm: String,
    pub function_tag_norm: String,
    pub unit_canonical: String,
    pub description: String,
    pub status: String,
}
pub fn registry(source: &str, catalog: &Catalog) -> Result<Vec<Mapping>, String> {
    catalog.validate()?;
    let mut reader = csv::Reader::from_reader(source.trim_start_matches('\u{feff}').as_bytes());
    let mut out = Vec::new();
    for (n, record) in reader.deserialize::<Mapping>().enumerate() {
        if n >= 10000 {
            return Err("Maximum 10000 rows / Máximo de 10000 registros".into());
        }
        let mut m = record.map_err(|e| e.to_string())?;
        m.tag_no_norm = pid_isa::parse_tag(&m.tag_no_norm)
            .map_err(|e| e.to_string())?
            .full_code();
        m.function_tag_norm = pid_isa::parse_tag(&m.function_tag_norm)
            .map_err(|e| e.to_string())?
            .full_code();
        m.unit_canonical = catalog
            .normalize(&m.unit_canonical)
            .ok_or_else(|| format!("Unknown unit / Unidade desconhecida: {}", m.unit_canonical))?;
        m.status = match m.status.trim().to_lowercase().as_str() {
            "active" | "ativo" => "active",
            "struck" | "tachado / excluído" => "struck",
            "future" | "future scope" | "future scope (tachado)" => "future",
            _ => return Err("Unknown status / Status desconhecido".into()),
        }
        .into();
        out.push(m);
    }
    if out.is_empty() {
        return Err("Empty registry / Registro vazio".into());
    }
    Ok(out)
}
pub fn candidates<'a>(tag: &str, rows: &'a [Mapping]) -> Vec<&'a Mapping> {
    let mut seen = HashSet::new();
    rows.iter()
        .filter(|m| {
            m.tag_no_norm == tag
                && m.status == "active"
                && seen.insert((&m.function_tag_norm, &m.unit_canonical))
        })
        .collect()
}
pub fn enrich(project: &Project, rows: &[Mapping], expand: bool) -> Project {
    let mut out = project.clone();
    out.instruments.clear();
    for i in &project.instruments {
        let matches = candidates(&i.tag, rows);
        if i.function.is_empty() && (matches.len() == 1 || (expand && !matches.is_empty())) {
            for m in matches {
                let mut n = i.clone();
                n.function = m.function_tag_norm.clone();
                n.unit = m.unit_canonical.clone();
                n.decision = "pending".into();
                out.instruments.push(n);
            }
        } else {
            out.instruments.push(i.clone());
        }
    }
    out
}
pub fn parse_dxf(name: &str, source: &str) -> Result<Project, String> {
    if source.len() > 2_000_000 || source.starts_with("AutoCAD Binary DXF") || source.contains('\0')
    {
        return Err("Unsupported DXF or over 2 MB / DXF não suportado ou acima de 2 MB".into());
    }
    let lines: Vec<&str> = source.lines().collect();
    if lines
        .windows(2)
        .any(|p| p[0].trim() == "2" && p[1].trim() == "BLOCKS")
    {
        return Err(
            "BLOCKS require instance resolution / BLOCKS exigem resolução de instâncias".into(),
        );
    }
    let drawing = pid_dxf::parse_dxf(source).map_err(|e| e.to_string())?;
    let mut out = Project {
        name: name.into(),
        instruments: vec![],
    };
    for entity in drawing.entities {
        if let Some(content) = entity.text_content() {
            // A repeated tag in another entity is a separate reviewable occurrence.
            let mut seen_in_entity = HashSet::new();
            for found in pid_isa::find_tags(&content) {
                let tag = found.tag.full_code();
                if !seen_in_entity.insert(tag.clone()) {
                    continue;
                }
                if out.instruments.len() >= 2000 {
                    return Err(
                        "Maximum 2000 candidate occurrences / Máximo de 2000 ocorrências candidatas"
                            .into(),
                    );
                }
                out.instruments.push(Instrument {
                    tag,
                    function: String::new(),
                    unit: String::new(),
                    decision: "pending".into(),
                    layer: entity.layer.clone(),
                    handle: entity.handle.clone(),
                    x: entity.start_x,
                    y: entity.start_y,
                    pdf_sources: Vec::new(),
                });
            }
        }
    }
    if out.instruments.is_empty() {
        return Err("No candidate tags / Nenhuma tag candidata".into());
    }
    Ok(out)
}
#[cfg(test)]
mod tests {
    use super::*;

    fn occurrence(handle: &str, layer: &str, x: usize, tag: &str) -> String {
        format!("0\nTEXT\n5\n{handle}\n8\n{layer}\n10\n{x}\n20\n20\n1\n{tag}\n")
    }

    #[test]
    fn units_preserve_reference() {
        let c = Catalog::default();
        c.validate().unwrap();
        assert_eq!(c.normalize("bar g").unwrap(), "barg");
        assert_eq!(c.normalize("bar").unwrap(), "bar");
        assert!(c.normalize("BARG").is_none());
        assert_eq!(c.normalize("").unwrap(), "");
    }

    #[test]
    fn conflicting_alias_rejected() {
        let c = Catalog {
            units: vec![Unit {
                canonical: "bar".into(),
                aliases: vec!["bar".into()],
            }],
        };
        assert!(c.validate().is_err());
    }

    #[test]
    fn expansion_is_explicit() {
        let project = parse_dxf("demo", "0\nTEXT\n1\nPIT-9001-41\n0\nEOF\n").unwrap();
        let rows = registry("tag_no_norm,function_tag_norm,unit_canonical,description,status\nPIT-9001-41,PI-9001-41,barg,demo,Ativo\nPIT-9001-41,PK-9001-41,bar/min,demo,Ativo\n", &Catalog::default()).unwrap();
        assert!(enrich(&project, &rows, false).instruments[0]
            .function
            .is_empty());
        assert_eq!(enrich(&project, &rows, true).instruments.len(), 2);
    }

    #[test]
    fn future_excluded() {
        let m = Mapping {
            tag_no_norm: "PIT-1".into(),
            function_tag_norm: "PI-1".into(),
            unit_canonical: "barg".into(),
            description: String::new(),
            status: "future".into(),
        };
        assert!(candidates("PIT-1", &[m]).is_empty());
    }

    #[test]
    fn repeated_dxf_tags_preserve_entity_provenance() {
        let source = occurrence("A1", "L1", 10, "PIT-9001-41")
            + &occurrence("A2", "L2", 30, "PIT-9001-41")
            + "0\nEOF\n";
        let p = parse_dxf("repeated", &source).unwrap();
        assert_eq!(p.instruments.len(), 2);
        assert_eq!(p.instruments[0].tag, p.instruments[1].tag);
        assert_eq!(p.instruments[0].handle, "A1");
        assert_eq!(p.instruments[1].handle, "A2");
        assert_eq!(p.instruments[0].layer, "L1");
        assert_eq!(p.instruments[1].layer, "L2");
        assert_eq!(p.instruments[0].x, Some(10.0));
        assert_eq!(p.instruments[1].x, Some(30.0));
        assert!(p.instruments.iter().all(|i| i.decision == "pending"));
    }

    #[test]
    fn repeated_tag_mentions_within_one_entity_do_not_duplicate_rows() {
        let source = occurrence("A1", "L1", 10, "PIT-9001-41 PIT-9001-41")
            + "0\nEOF\n";
        assert_eq!(parse_dxf("same-entity", &source).unwrap().instruments.len(), 1);
    }

    #[test]
    fn occurrence_limit_applies_even_when_tags_are_identical() {
        let source = (0..2001)
            .map(|n| occurrence(&format!("{n:X}"), "L1", n, "PIT-9001-41"))
            .collect::<String>()
            + "0\nEOF\n";
        assert!(source.len() < 2_000_000);
        assert!(parse_dxf("too-many", &source).is_err());
    }

    #[test]
    fn dxf_occurrences_survive_json_round_trip() {
        let source = occurrence("A1", "L1", 10, "PIT-9001-41")
            + &occurrence("A2", "L2", 30, "PIT-9001-41")
            + "0\nEOF\n";
        let p = parse_dxf("repeated", &source).unwrap();
        let json = serde_json::to_string(&p).unwrap();
        let restored: Project = serde_json::from_str(&json).unwrap();
        assert_eq!(restored.instruments.len(), 2);
        assert_eq!(restored.instruments[1].handle, "A2");
        assert_eq!(restored.instruments[1].layer, "L2");
        assert_eq!(restored.instruments[1].x, Some(30.0));
    }
}
