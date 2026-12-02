use crate::domain::Project;
use serde::{Deserialize, Serialize};
use std::io::Read;

pub const MAX_PROJECT_BYTES: usize = 32_000_000;
const MAX_RECORDS: usize = 10_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveKind {
    Project,
    Accepted,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    format: String,
    version: u32,
    project: Project,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Input {
    Versioned(Document),
    Legacy(Project),
}

pub fn validate(project: &Project) -> Result<(), String> {
    if project.name.len() > 4096 || project.instruments.len() > MAX_RECORDS {
        return Err("Project exceeds supported limits / Projeto excede os limites".into());
    }
    let mut sources = 0usize;
    for i in &project.instruments {
        if i.tag.trim().is_empty()
            || !matches!(i.decision.as_str(), "pending" | "accepted" | "rejected")
            || [&i.tag, &i.function, &i.unit, &i.layer, &i.handle]
                .iter()
                .any(|s| s.len() > 16_384)
            || [i.x, i.y].into_iter().flatten().any(|v| !v.is_finite())
        {
            return Err("Invalid project record / Registro de projeto inválido".into());
        }
        sources = sources.saturating_add(i.pdf_sources.len());
        if sources > 50_000 {
            return Err("Too many PDF sources / Excesso de origens PDF".into());
        }
        for s in &i.pdf_sources {
            if !(1..=20).contains(&s.page)
                || s.bbox.iter().chain(s.page_size.iter()).any(|v| !v.is_finite())
                || s.page_size.iter().any(|v| *v <= 0.0)
                || s.bbox[2] <= s.bbox[0]
                || s.bbox[3] <= s.bbox[1]
            {
                return Err("Invalid PDF provenance / Origem PDF inválida".into());
            }
        }
    }
    Ok(())
}

pub fn decode(source: &str) -> Result<Project, String> {
    if source.len() > MAX_PROJECT_BYTES {
        return Err("Project JSON exceeds 32 MB / JSON do projeto acima de 32 MB".into());
    }
    let input: Input = serde_json::from_str(source.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("Project JSON: {e}"))?;
    let project = match input {
        Input::Versioned(d) => {
            if d.format != "pid2hmi-desktop-project" || d.version != 1 {
                return Err("Unsupported project format/version / Formato ou versão não suportado".into());
            }
            d.project
        }
        Input::Legacy(p) => p,
    };
    validate(&project)?;
    Ok(project)
}

pub fn encode(project: &Project, kind: SaveKind) -> Result<String, String> {
    validate(project)?;
    let content = match kind {
        SaveKind::Project => serde_json::to_string_pretty(&Document {
            format: "pid2hmi-desktop-project".into(),
            version: 1,
            project: project.clone(),
        }),
        SaveKind::Accepted => {
            let mut export = project.clone();
            export.instruments.retain(|i| i.decision == "accepted");
            serde_json::to_string_pretty(&export)
        }
    }
    .map_err(|e| e.to_string())?;
    if content.len() > MAX_PROJECT_BYTES {
        return Err("Project JSON exceeds 32 MB / JSON do projeto acima de 32 MB".into());
    }
    Ok(content)
}

pub async fn read_file(
    label: &'static str,
    extension: &'static str,
    limit: usize,
) -> Result<Option<(String, String)>, String> {
    let Some(file) = rfd::AsyncFileDialog::new()
        .add_filter(label, &[extension])
        .pick_file()
        .await
    else {
        return Ok(None);
    };
    let path = file.path().to_path_buf();
    let name = file.file_name();
    let (tx, rx) = iced::futures::channel::oneshot::channel();
    std::thread::Builder::new()
        .name("project-read".into())
        .spawn(move || {
            let result = (|| {
                let mut bytes = Vec::new();
                std::fs::File::open(path)
                    .map_err(|e| e.to_string())?
                    .take(limit as u64 + 1)
                    .read_to_end(&mut bytes)
                    .map_err(|e| e.to_string())?;
                if bytes.len() > limit {
                    return Err(format!("File exceeds {limit} bytes / Arquivo excede o limite"));
                }
                let source = String::from_utf8(bytes)
                    .map_err(|_| "UTF-8 required / UTF-8 obrigatório".to_string())?;
                Ok(Some((name, source)))
            })();
            let _ = tx.send(result);
        })
        .map_err(|e| e.to_string())?;
    rx.await.map_err(|_| "File worker stopped / Worker de arquivo interrompido".to_string())?
}

pub async fn save_file(content: String, kind: SaveKind) -> Result<bool, String> {
    let name = match kind {
        SaveKind::Project => "pid2hmi-project.json",
        SaveKind::Accepted => "pid2hmi-accepted-export.json",
    };
    let Some(file) = rfd::AsyncFileDialog::new()
        .set_file_name(name)
        .add_filter("JSON", &["json"])
        .save_file()
        .await
    else {
        return Ok(false);
    };
    file.write(content.as_bytes()).await.map_err(|e| e.to_string())?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project() -> Project {
        let mut p = crate::domain::parse_dxf(
            "demo",
            "0\nTEXT\n5\nA1\n1\nPIT-9001-41\n0\nTEXT\n5\nA2\n1\nPIT-9001-41\n0\nTEXT\n5\nA3\n1\nPIT-9001-42\n0\nEOF\n",
        ).unwrap();
        p.instruments[0].decision = "accepted".into();
        p.instruments[1].decision = "rejected".into();
        p.instruments[0].function = "PI-9001-41".into();
        p.instruments[0].unit = "barg".into();
        p
    }

    #[test]
    fn complete_save_restores_all_decisions_and_occurrences() {
        let p = project();
        let restored = decode(&encode(&p, SaveKind::Project).unwrap()).unwrap();
        assert_eq!(restored.instruments.len(), 3);
        assert_eq!(restored.instruments[0].decision, "accepted");
        assert_eq!(restored.instruments[1].decision, "rejected");
        assert_eq!(restored.instruments[2].decision, "pending");
        assert_eq!(restored.instruments[1].handle, "A2");
        assert_eq!(restored.instruments[0].function, "PI-9001-41");
        assert_eq!(restored.instruments[0].unit, "barg");
    }

    #[test]
    fn export_filters_without_mutating_project() {
        let p = project();
        let export: Project = serde_json::from_str(&encode(&p, SaveKind::Accepted).unwrap()).unwrap();
        assert_eq!(export.instruments.len(), 1);
        assert_eq!(p.instruments.len(), 3);
        assert_eq!(p.instruments[1].decision, "rejected");
    }

    #[test]
    fn legacy_desktop_json_is_readable() {
        let p = project();
        assert_eq!(decode(&serde_json::to_string(&p).unwrap()).unwrap().instruments.len(), 3);
    }

    #[test]
    fn invalid_decisions_versions_and_json_are_rejected() {
        let mut p = project();
        p.instruments[0].decision = "acceptted".into();
        assert!(encode(&p, SaveKind::Project).is_err());
        assert!(decode(&serde_json::to_string(&p).unwrap()).is_err());
        let text = encode(&project(), SaveKind::Project).unwrap();
        assert!(decode(&text.replace("\"version\": 1", "\"version\": 2")).is_err());
        assert!(decode("{").is_err());
    }

    #[test]
    fn non_finite_coordinates_and_excess_records_are_rejected() {
        let mut p = project();
        p.instruments[0].x = Some(f64::NAN);
        assert!(encode(&p, SaveKind::Project).is_err());
        p.instruments[0].x = None;
        p.instruments = vec![p.instruments[0].clone(); MAX_RECORDS + 1];
        assert!(encode(&p, SaveKind::Project).is_err());
    }
}
