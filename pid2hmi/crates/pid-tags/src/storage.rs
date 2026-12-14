//! Persistência da base de tags em disco (JSON com escrita atômica e `sync_all`).

use crate::error::Result;
use crate::model::{TagDatabase, TAG_DB_SCHEMA_VERSION};
use crate::validation::canonical_tag_key;
use std::collections::BTreeMap;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static ATOMIC_TMP_SEQ: AtomicU64 = AtomicU64::new(0);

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

/// Grava `payload` de forma atômica em `path`:
/// 1. Cria diretório pai se necessário;
/// 2. Cria arquivo temporário irmão exclusivo (`.<filename>.<pid>.<seq>.tmp` com `create_new(true)`);
/// 3. Escreve todos os bytes e chama `sync_all()`;
/// 4. Substitui `path` via `rename`, removendo o temporário em caso de erro sem fallback não atômico.
pub fn write_file_atomic(path: &Path, payload: &[u8]) -> Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(parent)?;

    let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    let pid = std::process::id();

    let mut tmp_path = None;
    let mut tmp_file = None;
    for _ in 0..32 {
        let seq = ATOMIC_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let candidate = parent.join(format!(".{file_name}.{pid}.{seq}.tmp"));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(file) => {
                tmp_path = Some(candidate);
                tmp_file = Some(file);
                break;
            }
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(err.into()),
        }
    }

    let (tmp_path, mut file) = match (tmp_path, tmp_file) {
        (Some(p), Some(f)) => (p, f),
        _ => {
            return Err(std::io::Error::new(
                std::io::ErrorKind::AlreadyExists,
                "não foi possível alocar arquivo temporário exclusivo para escrita atômica",
            )
            .into());
        }
    };

    if let Err(err) = file.write_all(payload).and_then(|()| file.sync_all()) {
        drop(file);
        let _ = std::fs::remove_file(&tmp_path);
        return Err(err.into());
    }
    drop(file);

    if let Err(err) = std::fs::rename(&tmp_path, path) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(err.into());
    }
    Ok(())
}

/// Salva a base de tags em JSON de forma atômica (arquivo temporário exclusivo + `sync_all` + `rename`).
pub fn save_database(db: &TagDatabase, path: &Path) -> Result<()> {
    let payload = serde_json::to_vec_pretty(db)?;
    write_file_atomic(path, &payload)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{AlarmLimits, TagRecord, TagStatus};

    #[test]
    fn atomic_save_roundtrip_leaves_no_tmp_and_preserves_target_on_failure() {
        let dir = std::env::temp_dir().join(format!(
            "pid_tags_atomic_test_{}_{}",
            std::process::id(),
            ATOMIC_TMP_SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp test dir");

        let db_path = dir.join("tags_db.json");
        let mut db = TagDatabase::new();
        db.upsert_validated(TagRecord::new(
            "PIT-1001",
            "Pressão de descarga",
            "barg",
            AlarmLimits::default(),
            "test",
            TagStatus::Active,
        ));

        save_database(&db, &db_path).expect("initial atomic save");
        let reloaded = load_database(&db_path).expect("reload saved database");
        assert_eq!(reloaded.len(), 1);

        // Overwrite atomically and verify zero orphan `.tmp` files
        db.upsert_validated(TagRecord::new(
            "TIT-1002",
            "Temperatura de saída",
            "degC",
            AlarmLimits::default(),
            "test",
            TagStatus::Active,
        ));
        save_database(&db, &db_path).expect("second atomic save");
        let reloaded2 = load_database(&db_path).expect("reload updated database");
        assert_eq!(reloaded2.len(), 2);

        let leftover_tmps: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(
            leftover_tmps.is_empty(),
            "must not leave orphan .tmp files behind"
        );

        // Failure case: target path is a directory -> rename fails, original intact, no orphan .tmp
        let blocking_dir = dir.join("occupied_dir");
        std::fs::create_dir_all(&blocking_dir).expect("create blocking dir");
        assert!(
            save_database(&db, &blocking_dir).is_err(),
            "saving onto a directory must fail atomically"
        );
        assert!(blocking_dir.is_dir());
        let leftover_after_err: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(
            leftover_after_err.is_empty(),
            "failed atomic write must clean up temporary file"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
