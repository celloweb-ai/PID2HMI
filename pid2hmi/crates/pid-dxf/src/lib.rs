//! Leitura de arquivos DXF para P&ID.

/// Representa uma entidade DXF genérica.
#[derive(Debug, Clone)]
pub struct DxfEntity {
    pub r#type: String,
    pub layer: String,
    pub handle: String,
    pub attributes: Vec<(String, String)>
}

/// Resultado de parsing do DXF.
pub struct Drawing {
    pub entities: Vec<DxfEntity>
}

impl Drawing {
    pub fn new() -> Self {
        Drawing { entities: Vec::new() }
    }
}

/// Erros do parser DXF.
#[derive(Debug, thiserror::Error)]
pub enum DxfError {
    #[error("erro de leitura do DXF: {0}")]
    ReadError(String),
    #[error("entidade invalida: {0}")]
    InvalidEntity(String),
}

pub type Result<T> = std::result::Result<T, DxfError>
