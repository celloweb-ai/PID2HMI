//! Tipos de erro do crate `pid-tags`.

use thiserror::Error;

/// Erros estruturados das operações de importação, exportação, validação e persistência.
#[derive(Debug, Error)]
pub enum TagDbError {
    #[error("erro de I/O: {0}")]
    Io(#[from] std::io::Error),

    #[error("erro ao ler planilha Excel (.xlsx): {0}")]
    ExcelRead(String),

    #[error("erro ao gerar planilha Excel (.xlsx): {0}")]
    ExcelWrite(String),

    #[error("erro de serialização JSON: {0}")]
    Json(#[from] serde_json::Error),

    #[error("planilha inválida: {0}")]
    InvalidSheet(String),

    #[error("mapeamento de colunas incompleto: {0}")]
    InvalidMapping(String),

    #[error("validação falhou: {0}")]
    Validation(String),

    #[error("tag duplicado: {0}")]
    DuplicateTag(String),

    #[error("tag não encontrado: {0}")]
    NotFound(String),
}

pub type Result<T> = std::result::Result<T, TagDbError>;
