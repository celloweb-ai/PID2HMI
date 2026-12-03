//! Gerenciamento modular da base de tags de instrumentação e equipamentos.
//!
//! Arquitetura separada por responsabilidade:
//! - [`model`]: entidades de domínio (`TagRecord`, `AlarmLimits`, `TagDatabase`, auditoria).
//! - [`validation`]: validação de campos obrigatórios, formatos numéricos e consistência `LL < L < H < HH`.
//! - [`mapping`]: detecção automática e mapeamento configurável de colunas de planilhas `.xlsx`.
//! - [`import`]: serviço de inspeção e importação Excel (`.xlsx`) via `calamine` (MIT).
//! - [`export`]: serviço de exportação Excel (`.xlsx`) e geração de modelo padrão via `rust_xlsxwriter` (MIT OR Apache-2.0).
//! - [`storage`]: persistência atômica da base em disco (JSON).
//! - [`screen_gen`]: ponte para geração de telas HMI normalizadas (ISA-101) a partir da base de tags.

pub mod error;
pub mod export;
pub mod import;
pub mod mapping;
pub mod model;
pub mod screen_gen;
pub mod storage;
pub mod uaru_rules;
pub mod validation;

pub use error::{Result, TagDbError};
pub use export::{
    export_xlsx, export_xlsx_bytes, generate_template_xlsx, generate_template_xlsx_bytes,
};
pub use import::{
    import_xlsx, import_xlsx_bytes, inspect_xlsx, inspect_xlsx_bytes, ImportOptions, ImportReport,
    SheetPreview,
};
pub use mapping::{auto_detect_mapping, normalize_header, ColumnMapping, MappedField};
pub use model::{
    AlarmLimit, AlarmLimits, ImportAuditEntry, ImportMode, RowError, TagDatabase, TagRecord,
    TagStatus,
};
pub use screen_gen::{
    build_screen_from_tags, render_normalized_screen_svg, render_uaru_screen_svg, AlarmIndicator,
    AlarmSeverity, NormalizedScreenModel, NormalizedTagFaceplate,
};
pub use storage::{default_database_path, load_database, save_database};
pub use uaru_rules::{
    default_uaru_rules, HmiComplianceReport, UaruRules, EMBEDDED_UARU_RULES_JSON,
};
pub use validation::{
    canonical_tag_key, validate_alarm_consistency, validate_tag_record, ValidationConfig,
};
