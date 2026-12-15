//! Tipos de erro do adaptador DXF/DWG.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum DxfError {
    #[error("erro de leitura do arquivo CAD: {0}")]
    ReadError(String),
}
