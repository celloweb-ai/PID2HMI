//! Leitura de arquivos DXF para P&ID.

pub mod acadrust_adapter;
pub mod block_resolver;
pub mod drawing;
pub mod entity;
pub mod error;
pub mod parser;

pub use acadrust_adapter::{is_binary_dxf_bytes, is_dwg_bytes, parse_cad_bytes, parse_cad_file};
pub use drawing::Drawing;
pub use entity::DxfEntity;
pub use error::DxfError;

/// Lê DXF ASCII completo (incluindo `BLOCKS`, `INSERT` e `ATTRIB` via `acadrust`) ou fragmentos DXF.
pub fn parse_dxf(content: &str) -> Result<Drawing> {
    parse_cad_bytes(content.as_bytes())
}

pub type Result<T> = std::result::Result<T, DxfError>;
