//! Leitura de arquivos DXF para P&ID.

pub mod drawing;
pub mod entity;
pub mod block_resolver;
pub mod error;
pub mod parser;

pub use drawing::Drawing;
pub use entity::DxfEntity;
pub use error::DxfError;
pub use parser::parse_dxf;

pub type Result<T> = std::result::Result<T, DxfError>;
