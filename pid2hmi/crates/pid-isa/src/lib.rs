//! Parser e validacao de tags ISA-5.1.

pub mod tag;
pub mod tables;
pub mod validator;

pub use tag::{normalize_tag_text, parse_tag, IsaTag, TagParts};
pub use tables::Tables;
pub use validator::validate_tag;

pub type Result<T, E = IsaError> = std::result::Result<T, E>;

#[derive(Debug, thiserror::Error)]
pub enum IsaError {
    #[error("tag ISA-5.1 invalida: {0}")]
    InvalidTag(String),
    #[error("erro de regex: {0}")]
    Regex(String),
}
