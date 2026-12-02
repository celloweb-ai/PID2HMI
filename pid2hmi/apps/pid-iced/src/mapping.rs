use crate::domain::{Mapping, Project};
use crate::project_file::{self, SaveKind};
use std::collections::HashMap;

const MAX_ROWS: usize = 10_000;
const MAX_PAIRS: usize = 32;
const MAX_RECORDS: usize = 10_000;
const MAX_SOURCES: usize = 50_000;
const MAX_COMPACT_BYTES: usize = 8_000_000;

#[derive(Debug, Clone, Default)]
pub struct Index {
    pairs: HashMap<String, Vec<(String, String)>>,
}

impl Index {
    pub fn new(rows: &[Mapping]) -> Result<Self, String> {
        if rows.len() > MAX_ROWS {
            return Err("Mapping: maximum 10000 registry rows / máximo de 10000 linhas".into());
        }
        let mut index = Self::default();
        for row in rows.iter().filter(|r| r.status == "active") {
            if row.tag_no_norm.is_empty() || row.function_tag_norm.is_empty()
                || [&row.tag_no_norm, &row.function_tag_norm, &row.unit_canonical]
                    .iter().any(|s| s.len() > 16_384)
            {
                return Err("Mapping: invalid active row / linha ativa inválida".into());
            }
            let pairs = index.pairs.entry(row.tag_no_norm.clone()).or_default();
            if pairs.iter().any(|(f, u)| f == &row.function_tag_norm && u == &row.unit_canonical) {
                continue;
            }
            if pairs.len() >= MAX_PAIRS {
                return Err(format!("Mapping: maximum {MAX_PAIRS} distinct pairs per tag / pares distintos por tag: {}", row.tag_no_norm));
            }
            pairs.push((row.function_tag_norm.clone(), row.unit_canonical.clone()));
        }
        Ok(index)
    }

    pub fn get(&self, tag: &str) -> &[(String, String)] {
        self.pairs.get(tag).map(Vec::as_slice).unwrap_or(&[])
    }
}

pub fn enrich(project: &Project, index: &Index, expand: bool) -> Result<Project, String> {
    project_file::validate(project)?;
    let mut records = 0usize;
    let mut sources = 0usize;
    let mut bytes = 0usize;
    for i in &project.instruments {
        let pairs = index.get(&i.tag);
        let apply = i.function.is_empty() && (pairs.len() == 1 || (expand && !pairs.is_empty()));
        let copies = if apply { pairs.len() } else { 1 };
        records = records.saturating_add(copies);
        sources = sources.saturating_add(i.pdf_sources.len().saturating_mul(copies));
        let record_bytes = serde_json::to_vec(i).map_err(|e| e.to_string())?.len();
        bytes = bytes.saturating_add(record_bytes.saturating_mul(copies));
        if apply {
            for pair in pairs {
                bytes = bytes.saturating_add(serde_json::to_vec(pair).map_err(|e| e.to_string())?.len());
            }
        }
        if records > MAX_RECORDS || sources > MAX_SOURCES || bytes > MAX_COMPACT_BYTES {
            return Err("Mapping preview exceeds limits: 10000 records, 50000 PDF sources or 8 MB compact data / Prévia excede os limites; projeto atual preservado".into());
        }
    }
    let mut out = Project { name: project.name.clone(), instruments: Vec::with_capacity(records) };
    for i in &project.instruments {
        let pairs = index.get(&i.tag);
        if i.function.is_empty() && (pairs.len() == 1 || (expand && !pairs.is_empty())) {
            for (function, unit) in pairs {
                let mut mapped = i.clone();
                mapped.function.clone_from(function);
                mapped.unit.clone_from(unit);
                mapped.decision = "pending".into();
                out.instruments.push(mapped);
            }
        } else {
            out.instruments.push(i.clone());
        }
    }
    // A confirmed preview must remain saveable by the project-file module.
    project_file::encode(&out, SaveKind::Project)?;
    Ok(out)
}

pub async fn prepare(project: Project, index: Index, expand: bool) -> Result<Project, String> {
    let (tx, rx) = iced::futures::channel::oneshot::channel();
    std::thread::Builder::new().name("mapping-preview".into()).spawn(move || {
        let _ = tx.send(enrich(&project, &index, expand));
    }).map_err(|e| e.to_string())?;
    rx.await.map_err(|_| "Mapping worker stopped / Worker de mapeamento interrompido".to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project() -> Project {
        crate::domain::parse_dxf("demo", "0\nTEXT\n5\nA1\n1\nPIT-9001-41\n0\nEOF\n").unwrap()
    }

    fn row(n: usize) -> Mapping {
        Mapping {
            tag_no_norm: "PIT-9001-41".into(),
            function_tag_norm: format!("PI-{n}"),
            unit_canonical: "barg".into(),
            description: String::new(), status: "active".into(),
        }
    }

    #[test]
    fn expansion_requires_explicit_opt_in_and_resets_decisions() {
        let mut p = project();
        p.instruments[0].decision = "accepted".into();
        let index = Index::new(&[row(1), row(2)]).unwrap();
        assert!(enrich(&p, &index, false).unwrap().instruments[0].function.is_empty());
        let mapped = enrich(&p, &index, true).unwrap();
        assert_eq!(mapped.instruments.len(), 2);
        assert!(mapped.instruments.iter().all(|i| i.decision == "pending" && i.handle == "A1"));
        assert_eq!(p.instruments[0].decision, "accepted");
        assert!(p.instruments[0].function.is_empty());
    }

    #[test]
    fn existing_mapping_is_preserved() {
        let mut p = project();
        p.instruments[0].function = "PI-99".into();
        p.instruments[0].unit = "bar".into();
        p.instruments[0].decision = "accepted".into();
        let mapped = enrich(&p, &Index::new(&[row(1), row(2)]).unwrap(), true).unwrap();
        assert_eq!(mapped.instruments.len(), 1);
        assert_eq!(mapped.instruments[0].function, "PI-99");
        assert_eq!(mapped.instruments[0].unit, "bar");
        assert_eq!(mapped.instruments[0].decision, "accepted");
    }

    #[test]
    fn duplicates_and_inactive_rows_do_not_expand() {
        let mut inactive = row(2);
        inactive.status = "future".into();
        let index = Index::new(&[row(1), row(1), inactive]).unwrap();
        assert_eq!(index.get("PIT-9001-41").len(), 1);
        assert!(index.get("unknown").is_empty());
        let p = enrich(&project(), &index, false).unwrap();
        assert_eq!(p.instruments.len(), 1);
        assert_eq!(p.instruments[0].function, "PI-1");
    }

    #[test]
    fn per_tag_pair_limit_is_enforced() {
        assert!(Index::new(&(0..MAX_PAIRS).map(row).collect::<Vec<_>>()).is_ok());
        assert!(Index::new(&(0..=MAX_PAIRS).map(row).collect::<Vec<_>>()).is_err());
    }

    #[test]
    fn projected_record_limit_rejects_without_mutating_input() {
        let mut p = project();
        p.instruments = vec![p.instruments[0].clone(); MAX_RECORDS];
        let index = Index::new(&[row(1), row(2)]).unwrap();
        assert!(enrich(&p, &index, true).is_err());
        assert_eq!(p.instruments.len(), MAX_RECORDS);
        assert!(p.instruments.iter().all(|i| i.function.is_empty()));
    }

    #[test]
    fn projected_byte_limit_is_enforced() {
        let mut p = project();
        p.instruments[0].layer = "x".repeat(5000);
        p.instruments = vec![p.instruments[0].clone(); 2000];
        assert!(enrich(&p, &Index::default(), false).is_err());
    }
}
