//! Associacao tag-simbolo com confianca e rastreabilidade.

pub mod associator;
pub mod yaml;

pub use associator::{PositionedSymbol, PositionedTag, TagSymbolAssociator, TagSymbolLink};
pub use yaml::{load_links_yaml, save_links_yaml};

#[derive(Debug, thiserror::Error)]
pub enum LinkError {
    #[error("ja existe associacao para a tag {0}")]
    DuplicateTag(String),
    #[error("tag nao encontrada: {0}")]
    NotFound(String),
    #[error("simbolo nao encontrado no dicionario: {0}")]
    UnknownSymbol(String),
    #[error("erro de IO: {0}")]
    Io(#[from] std::io::Error),
}

pub type LinkResult<T> = std::result::Result<T, LinkError>;
