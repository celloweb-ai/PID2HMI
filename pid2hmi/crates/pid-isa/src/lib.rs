//! Parser e validacao de tags ISA-5.1.
//!
//! Nao foi compilado nem testado.

pub mod registry;
pub mod scan;
pub mod tables;
pub mod tag;
pub mod validator;

pub use registry::{
    heuristic_hmi_letters, HmiResolution, RegistryEntry, RegistryStatus, TagKey, TagRegistry,
};
pub use scan::{find_tags, find_tags_with, ScanOptions, TagMatch};
pub use tables::Tables;
pub use tag::{diagnose_tag, normalize_tag_text, parse_tag, IsaTag, TagParts};
pub use validator::{
    check_tag, is_alarm_designation, validate_tag, TagKind, TagReport, TagWarning,
};

pub type Result<T, E = IsaError> = std::result::Result<T, E>;

/// Motivo pelo qual um texto nao foi aceito como tag.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TagErrorKind {
    #[error("texto vazio")]
    Empty,
    #[error("deve comecar com letra maiuscula")]
    StartsWithNonLetter,
    #[error("letras minusculas nao sao aceitas")]
    Lowercase,
    #[error("caractere invalido {0:?}")]
    InvalidCharacter(char),
    #[error("falta o numero da malha")]
    MissingNumber,
    #[error("separador no fim da tag")]
    TrailingSeparator,
    #[error("mais de um grupo de letras (provavel texto livre ou codigo de linha)")]
    MultipleWords,
    #[error("formato nao reconhecido")]
    Malformed,
}

#[derive(Debug, thiserror::Error)]
pub enum IsaError {
    #[error("tag ISA-5.1 invalida: {0}")]
    InvalidTag(String),
    #[error("tag ISA-5.1 invalida {input:?}: {kind}")]
    Parse { input: String, kind: TagErrorKind },
    #[error("erro de regex: {0}")]
    Regex(String),
    #[error("registro de tags invalido: {0}")]
    Registry(String),
}
