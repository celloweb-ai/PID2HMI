//! Persistência da base de tags em disco (JSON com escrita atômica).

use crate::error::Result;
use crate::model::{TagDatabase, TAG_DB_SCHEMA_VERSION};
use crate::validation::canonical_tag_key;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Resolve o caminho padrão de persistência da base de tags do PID2HMI.
///
/// Pode ser sobrescrito pela variável de ambiente `PID2HMI_TAGS_DB`.
pub fn default_database_path() -> PathBuf {
    if let Ok(custom) = std::env::var("PID2HMI_TAGS_DB") {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }

    if let Ok(appdata) = std::env::var("APPDATA") {
        let trimmed = appdata.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed).join("PID2HMI").join("tags_db.json");
        }
    }

    if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
        let trimmed = xdg.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed).join("pid2hmi").join("tags_db.json");
        }
    }

    if let Ok(home) = std::env::var("HOME") {
        let trimmed = home.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed)
                .join(".local")
                .join("share")
                .join("pid2hmi")
                .join("tags_db.json");
        }
    }

    PathBuf::from("pid2hmi_tags_db.json")
}

/// Salva a base de tags em JSON de forma atômica (arquivo temporário irmão + rename).
pub fn save_database(db: &TagDatabase, path: &Path) -> Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let payload = serde_json::to_vec_pretty(db)?;
    let tmp_path = path.with_extension("json.tmp");
    std::fs::write(&tmp_path, &payload)?;
    if std::fs::rename(&tmp_path, path).is_err() {
        // Fallback para sistemas de arquivos onde rename sobre arquivo existente falha.
        std::fs::write(path, &payload)?;
        let _ = std::fs::remove_file(&tmp_path);
    }
    Ok(())
}

/// Carrega a base de tags de um arquivo JSON, garantindo unicidade das chaves canônicas.
pub fn load_database(path: &Path) -> Result<TagDatabase> {
    if !path.exists() {
        return Ok(TagDatabase::new());
    }
    let bytes = std::fs::read(path)?;
    let mut loaded: TagDatabase = serde_json::from_slice(&bytes)?;
    if loaded.schema_version == 0 {
        loaded.schema_version = TAG_DB_SCHEMA_VERSION;
    }

    let mut normalized = BTreeMap::new();
    for (_, rec) in loaded.records {
        let key = canonical_tag_key(&rec.tag);
        if !key.is_empty() {
            normalized.insert(key, rec);
        }
    }
    loaded.records = normalized;
    Ok(loaded)
}
