use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Instrument {
    pub tag: String,
    pub function: String,
    pub unit: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alarms: Option<pid_tags::AlarmLimits>,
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
/// Limite padrão de tamanho de arquivo CAD DXF/DWG (64 MB, configurável via `PID2HMI_MAX_CAD_MB`).
pub const DEFAULT_MAX_CAD_BYTES: u64 = 64 * 1024 * 1024;
/// Limite padrão para arquivos de texto auxiliares (CSV do registro e JSON do catálogo).
pub const DEFAULT_MAX_TEXT_BYTES: u64 = 16 * 1024 * 1024;
const MAX_CANDIDATES: usize = 20_000;

/// Limite máximo de bytes permitido para leitura de DXF/DWG (fonte única de verdade).
pub fn max_cad_bytes() -> u64 {
    std::env::var("PID2HMI_MAX_CAD_MB")
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
        .filter(|&mb| mb > 0 && mb <= 1024)
        .map(|mb| mb * 1024 * 1024)
        .unwrap_or(DEFAULT_MAX_CAD_BYTES)
}

/// Faz o parse e validação de um catálogo de unidades JSON fora da thread de UI.
pub fn parse_units_catalog(source: &str) -> Result<Catalog, String> {
    let catalog = serde_json::from_str::<Catalog>(source).map_err(|e| e.to_string())?;
    catalog.validate()?;
    Ok(catalog)
}

fn drawing_to_project(name: &str, drawing: pid_dxf::Drawing) -> Result<Project, String> {
    let mut out = Project {
        name: name.into(),
        instruments: vec![],
    };
    let mut seen = HashSet::new();
    for entity in drawing.entities {
        if let Some(content) = entity.text_content() {
            for found in pid_isa::find_tags(&content) {
                let tag = found.tag.full_code();
                if seen.insert(tag.clone()) {
                    if out.instruments.len() >= MAX_CANDIDATES {
                        return Err(format!(
                            "Maximum {MAX_CANDIDATES} candidates / Máximo de {MAX_CANDIDATES} candidatas"
                        ));
                    }
                    out.instruments.push(Instrument {
                        tag,
                        function: String::new(),
                        unit: String::new(),
                        description: String::new(),
                        alarms: None,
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
    }
    if out.instruments.is_empty() {
        return Err("No candidate tags / Nenhuma tag candidata".into());
    }
    Ok(out)
}

/// Enriquece os instrumentos de um `Project` com dados da base de tags (`pid_tags::TagDatabase`):
/// preenche descrição, unidade de engenharia, limites de alarme (LL, L, H, HH) e `Function Tag`
/// quando disponíveis, retornando `(projeto_enriquecido, quantidade_atualizada)`.
pub fn enrich_from_tag_database(project: &Project, db: &pid_tags::TagDatabase) -> (Project, usize) {
    let mut out = project.clone();
    let mut matched = 0usize;
    for inst in &mut out.instruments {
        let rec = db.get(&inst.tag).or_else(|| {
            if !inst.function.is_empty() {
                db.get(&inst.function)
            } else {
                None
            }
        });
        if let Some(tag_rec) = rec {
            matched += 1;
            if !tag_rec.description.is_empty() {
                inst.description = tag_rec.description.clone();
            }
            if !tag_rec.engineering_unit.is_empty() {
                inst.unit = tag_rec.engineering_unit.clone();
            }
            if inst.function.is_empty() {
                if let Some(ft) = tag_rec.function_tag() {
                    inst.function = ft.to_string();
                }
            }
            if tag_rec.alarms.has_any() {
                inst.alarms = Some(tag_rec.alarms.clone());
            }
        }
    }
    (out, matched)
}

/// Gera um `Project` normalizado diretamente a partir de registros da base de tags
/// sem necessidade de cadastro manual de cada tag.
pub fn project_from_tag_records(name: &str, records: &[&pid_tags::TagRecord]) -> Project {
    let cols = ((records.len() as f64).sqrt().ceil() as usize).max(1);
    let instruments = records
        .iter()
        .enumerate()
        .map(|(idx, rec)| {
            let col = idx % cols;
            let row = idx / cols;
            let layer = rec
                .extra_columns
                .get("Seção")
                .or_else(|| rec.extra_columns.get("Secao"))
                .or_else(|| rec.extra_columns.get("Section"))
                .cloned()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "TAG_DB".to_string());
            let decision = match rec.status {
                pid_tags::TagStatus::Active => "accepted",
                pid_tags::TagStatus::Struck => "rejected",
                _ => "pending",
            }
            .to_string();
            Instrument {
                tag: rec.tag.clone(),
                function: rec.function_tag().unwrap_or_default().to_string(),
                unit: rec.engineering_unit.clone(),
                description: rec.description.clone(),
                alarms: rec.alarms.has_any().then(|| rec.alarms.clone()),
                decision,
                layer,
                handle: format!("tagdb-{}", idx + 1),
                x: Some(col as f64 * 120.0 + 60.0),
                y: Some(row as f64 * 110.0 + 60.0),
                pdf_sources: Vec::new(),
            }
        })
        .collect();
    Project {
        name: name.to_string(),
        instruments,
    }
}

/// Lê um arquivo DXF (ASCII/Binário) ou DWG do disco via `memmap2` + `acadrust`,
/// resolvendo `BLOCKS`, `INSERT` e `ATTRIB` com limite configurável.
pub fn parse_cad_file(path: &std::path::Path) -> Result<Project, String> {
    let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
    let limit = max_cad_bytes();
    if meta.len() > limit {
        return Err(format!(
            "CAD file exceeds {} MB limit / Arquivo CAD excede o limite de {} MB",
            limit / (1024 * 1024),
            limit / (1024 * 1024)
        ));
    }
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "drawing.dxf".to_string());
    let drawing = pid_dxf::parse_cad_file(path).map_err(|e| e.to_string())?;
    drawing_to_project(&name, drawing)
}

/// Lê DXF ASCII (com ou sem `BLOCKS`) a partir de texto em memória.
#[cfg(test)]
fn parse_dxf(name: &str, source: &str) -> Result<Project, String> {
    let limit = max_cad_bytes();
    if source.len() as u64 > limit {
        return Err(format!(
            "CAD content exceeds {} MB limit / Conteúdo CAD excede o limite de {} MB",
            limit / (1024 * 1024),
            limit / (1024 * 1024)
        ));
    }
    let drawing = pid_dxf::parse_dxf(source).map_err(|e| e.to_string())?;
    drawing_to_project(name, drawing)
}

#[cfg(test)]
mod tests {
    use super::*;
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
    fn blocks_section_is_accepted_not_rejected() {
        let dxf = "0\nSECTION\n2\nBLOCKS\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nTEXT\n8\nINSTRUMENTS\n10\n50.0\n20\n75.0\n1\nFT-101\n0\nENDSEC\n0\nEOF\n";
        let project = parse_dxf("with_blocks.dxf", dxf).expect("BLOCKS deve ser aceito");
        assert_eq!(project.instruments.len(), 1);
        assert_eq!(project.instruments[0].tag, "FT-101");
    }

    #[test]
    fn tag_database_enriches_project_and_generates_normalized_project() {
        let mut db = pid_tags::TagDatabase::new();
        let mut rec = pid_tags::TagRecord::new(
            "FT-101",
            "Vazão principal da unidade",
            "m3/hr",
            pid_tags::AlarmLimits {
                ll: Some(pid_tags::AlarmLimit::Value(10.0)),
                l: Some(pid_tags::AlarmLimit::Value(20.0)),
                h: Some(pid_tags::AlarmLimit::Value(80.0)),
                hh: Some(pid_tags::AlarmLimit::Value(95.0)),
            },
            "manual",
            pid_tags::TagStatus::Active,
        );
        rec.extra_columns
            .insert("Function Tag".into(), "FI-101".into());
        rec.extra_columns.insert("Seção".into(), "Topside".into());
        db.upsert_validated(rec);

        let dxf = "0\nTEXT\n1\nFT-101\n0\nEOF\n";
        let base = parse_dxf("demo.dxf", dxf).unwrap();
        let (enriched, count) = enrich_from_tag_database(&base, &db);
        assert_eq!(count, 1);
        assert_eq!(enriched.instruments[0].unit, "m3/hr");
        assert_eq!(enriched.instruments[0].function, "FI-101");
        assert_eq!(
            enriched.instruments[0].description,
            "Vazão principal da unidade"
        );
        assert!(enriched.instruments[0].alarms.is_some());

        let recs: Vec<&pid_tags::TagRecord> = db.iter().collect();
        let generated = project_from_tag_records("Auto Screen", &recs);
        assert_eq!(generated.instruments.len(), 1);
        assert_eq!(generated.instruments[0].layer, "Topside");
        assert_eq!(generated.instruments[0].decision, "accepted");
    }
}
