//! Leitura de arquivos DXF e DWG para P&ID via `acadrust`.

pub mod acadrust_adapter;
pub mod drawing;
pub mod entity;
pub mod error;

pub use acadrust_adapter::{
    is_binary_dxf_bytes, is_dwg_bytes, parse_cad_bytes, parse_cad_file, parse_cad_file_with_limit,
    strip_mtext_formatting,
};
pub use drawing::Drawing;
pub use entity::DxfEntity;
pub use error::DxfError;

/// Lê DXF ASCII completo (incluindo `BLOCKS`, `INSERT` e `ATTRIB` via `acadrust`) ou fragmentos DXF.
pub fn parse_dxf(content: &str) -> Result<Drawing> {
    parse_cad_bytes(content.as_bytes())
}

pub type Result<T> = std::result::Result<T, DxfError>;
