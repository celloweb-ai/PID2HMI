//! Tipos de erro do parser DXF.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum DxfError {
    #[error("erro de leitura do DXF: {0}")]
    ReadError(String),
    #[error("entidade invalida: {0}")]
    InvalidEntity(String),
    #[error("bloco nao encontrado: {0}")]
    BlockNotFound(String),
}
