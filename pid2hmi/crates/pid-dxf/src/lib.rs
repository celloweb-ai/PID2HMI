//! Leitura de arquivos DXF para P&ID.

pub mod drawing;
pub mod entity;
pub mod block_resolver;
pub mod error;

pub use drawing::Drawing;
pub use entity::DxfEntity;
pub use error::DxfError;

pub type Result<T> = std::result::Result<T, DxfError>;
