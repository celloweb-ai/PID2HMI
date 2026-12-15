//! Backend Tauri v2 do PID2HMI — reutiliza 100% do motor Rust do workspace.
//!
//! Estratégia Zero-Config:
//! - Catálogo industrial embutido (38+ unidades e aliases), sem exigir upload de JSON.
//! - Motor ISA-5.1 automático integrado, sem exigir upload de CSV de registro.
//! - Entrada única inteligente (PDF, DXF, DWG, Excel .xlsx ou imagem OCR) com
//!   carregamento imediato e Desfazer em 1 clique (sem banners burocráticos bloqueantes).
//! - Planilhas Excel com cabeçalhos reconhecidos são mescladas e aplicadas ao projeto
//!   automaticamente; o mapeamento manual só abre se houver colunas desconhecidas.

pub mod domain;
pub mod export;
pub mod ocr;
pub mod pdf;
pub mod preview;
pub mod quality;
pub mod symbols;

use domain::{AutoAssignOptions, AutoAssignReport, Catalog, Mapping, Project, ReviewDecision};
use export::{ExportTarget, ALL_TARGETS};
use pid_tags::{
    default_database_path, export_xlsx, generate_template_xlsx, import_xlsx_bytes,
    inspect_xlsx_bytes, load_database, save_database, validate_tag_record, AlarmLimit, AlarmLimits,
    ColumnMapping, ImportAuditEntry, ImportMode, ImportOptions, ImportReport, RowError,
    SheetPreview, TagDatabase, TagRecord, TagStatus, ValidationConfig,
};
use preview::{PreviewData, SourceBackdrop, SourcePreviewPayload};
use quality::QualityReport;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::Emitter;
use tokio::sync::RwLock;

#[derive(Debug, Clone, Serialize)]
pub struct ExperionPreviewDto {
    pub svg: String,
    pub layout_audit: pid_pipeline::LayoutAudit,
    pub overlay_manifest: pid_pipeline::OverlayManifest,
    pub qa_report: pid_pipeline::ExportValidationReport,
}

/// Resultado da validação ISA-5.1 inline para edição/inclusão de tags (P3 #10).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IsaTagValidationDto {
    pub valid: bool,
    pub normalized: String,
    pub measured_variable: String,
    pub function_letters: String,
    pub suffix: String,
    /// `"instrument"`, `"alarm_designation"` ou `"invalid"`.
    pub kind: String,
    pub warnings: Vec<String>,
    pub error: Option<String>,
    pub suggested_function: Option<String>,
    pub suggested_unit: Option<String>,
}

/// Valida sintaxe e tabelas ISA-5.1 de uma tag de instrumento de forma síncrona e determinística.
pub(crate) fn validate_isa_tag_sync(raw: &str, catalog: &Catalog) -> IsaTagValidationDto {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return IsaTagValidationDto {
            valid: false,
            normalized: String::new(),
            measured_variable: String::new(),
            function_letters: String::new(),
            suffix: String::new(),
            kind: "invalid".to_string(),
            warnings: Vec::new(),
            error: Some("Informe um tag ISA-5.1 (ex.: PIT-101, FIC-201, XV-301).".to_string()),
            suggested_function: None,
            suggested_unit: None,
        };
    }

    match pid_isa::parse_tag(trimmed) {
        Ok(parsed) => {
            if let Err(err) = pid_isa::validator::validate_tag(&parsed) {
                return IsaTagValidationDto {
                    valid: false,
                    normalized: parsed.full_code(),
                    measured_variable: parsed.measured_variable,
                    function_letters: String::new(),
                    suffix: parsed.suffix,
                    kind: "invalid".to_string(),
                    warnings: Vec::new(),
                    error: Some(err.to_string()),
                    suggested_function: None,
                    suggested_unit: None,
                };
            }
            let report = pid_isa::validator::check_tag(&parsed);
            let kind = match report.kind {
                pid_isa::validator::TagKind::Instrument => "instrument",
                pid_isa::validator::TagKind::AlarmDesignation => "alarm_designation",
            }
            .to_string();
            let warnings: Vec<String> = report
                .warnings
                .into_iter()
                .map(|w| match w {
                    pid_isa::validator::TagWarning::UserChoiceFirstLetter { letter } => format!(
                        "Primeira letra '{letter}' é de escolha do usuário na ISA-5.1 — confirme o significado."
                    ),
                    pid_isa::validator::TagWarning::UserChoiceSucceedingLetter {
                        letter,
                        position,
                    } => format!(
                        "Letra '{letter}' (pos. {}) é de escolha do usuário na ISA-5.1.",
                        position + 1
                    ),
                    pid_isa::validator::TagWarning::LetterNotAllowedHere { letter, position } => {
                        format!(
                            "Letra '{letter}' (pos. {}) fora da tabela padrão ISA-5.1.",
                            position + 1
                        )
                    }
                })
                .collect();
            let normalized = parsed.full_code();
            let function_letters = parsed.function_letters();
            let suggested_function = domain::infer_isa_hmi_function(&normalized);
            let suggested_unit = domain::infer_isa_default_unit(&normalized, catalog);

            IsaTagValidationDto {
                valid: true,
                normalized,
                measured_variable: parsed.measured_variable,
                function_letters,
                suffix: parsed.suffix,
                kind,
                warnings,
                error: None,
                suggested_function,
                suggested_unit,
            }
        }
        Err(err) => IsaTagValidationDto {
            valid: false,
            normalized: pid_pipeline::normalize_tag_canonical(trimmed),
            measured_variable: String::new(),
            function_letters: String::new(),
            suffix: String::new(),
            kind: "invalid".to_string(),
            warnings: Vec::new(),
            error: Some(err.to_string()),
            suggested_function: None,
            suggested_unit: None,
        },
    }
}

struct PendingXlsx {
    file_name: String,
    bytes: Arc<Vec<u8>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SheetPreviewDto {
    pub sheet_names: Vec<String>,
    pub selected_sheet: String,
    pub header_row_number: usize,
    pub headers: Vec<String>,
    pub sample_rows: Vec<Vec<String>>,
    pub total_rows: usize,
    pub suggested_mapping: ColumnMapping,
    pub needs_manual_mapping: bool,
}

impl From<SheetPreview> for SheetPreviewDto {
    fn from(p: SheetPreview) -> Self {
        Self {
            sheet_names: p.sheet_names,
            selected_sheet: p.selected_sheet,
            header_row_number: p.header_row_number,
            headers: p.headers,
            sample_rows: p.sample_rows,
            total_rows: p.total_rows,
            suggested_mapping: p.suggested_mapping,
            needs_manual_mapping: p.needs_manual_mapping,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ImportReportDto {
    pub file_name: String,
    pub sheet_name: String,
    pub mode: ImportMode,
    pub inserted: usize,
    pub updated: usize,
    pub rejected: usize,
    pub total_tags_after: usize,
    pub errors: Vec<RowError>,
}

impl From<ImportReport> for ImportReportDto {
    fn from(r: ImportReport) -> Self {
        Self {
            file_name: r.audit_entry.file_name,
            sheet_name: r.sheet_name,
            mode: r.mode,
            inserted: r.inserted,
            updated: r.updated,
            rejected: r.rejected,
            total_tags_after: r.total_tags_after,
            errors: r.errors,
        }
    }
}

/// Resultado de uma importação unificada inteligente (clique único ou drag & drop).
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SmartImportResult {
    /// P&ID importado e carregado diretamente no projeto (com Undo disponível).
    ProjectLoaded {
        snapshot: AppSnapshot,
        summary_pt: String,
        summary_en: String,
    },
    /// Planilha `.xlsx` reconhecida, importada automaticamente e aplicada ao projeto atual.
    XlsxAutoImported {
        snapshot: AppSnapshot,
        summary_pt: String,
        summary_en: String,
    },
    /// Planilha `.xlsx` possui colunas não reconhecidas e precisa de mapeamento assistido.
    XlsxNeedsMapping { inspect: XlsxInspectDto },
    /// Arquivo auxiliar avançado (CSV / JSON) carregado.
    ReferenceLoaded {
        snapshot: AppSnapshot,
        summary_pt: String,
        summary_en: String,
    },
}

struct BackendState {
    project: Project,
    previous_project: Option<Project>,
    source_backdrop: Arc<SourceBackdrop>,
    previous_backdrop: Option<Arc<SourceBackdrop>>,
    pdf_diagnostics: Option<pdf::PdfDiagnostics>,
    previous_pdf_diagnostics: Option<Option<pdf::PdfDiagnostics>>,
    source_revision: u64,
    last_auto_assign: Option<AutoAssignReport>,
    registry: Vec<Mapping>,
    catalog: Catalog,
    auto_assign_on_import: bool,
    allow_isa_heuristic: bool,
    auto_accept_resolved: bool,
    expand_registry_multiple: bool,
    tag_db: TagDatabase,
    previous_tag_db: Option<TagDatabase>,
    tag_db_path: PathBuf,
    session_path: PathBuf,
    has_unsaved_changes: bool,
    session_restored: bool,
    pending_xlsx: Option<PendingXlsx>,
    last_import_report: Option<ImportReportDto>,
    experion_model: Option<pid_pipeline::HmiModel>,
    previous_experion_model: Option<Option<pid_pipeline::HmiModel>>,
    last_source_path: Option<PathBuf>,
    previous_source_path: Option<Option<PathBuf>>,
    events: Vec<String>,
}

impl BackendState {
    fn new() -> Self {
        let tag_db_path = default_database_path();
        let mut startup_events = vec![
            "PID2HMI pronto (catálogo industrial ISA-5.1 + pipeline Experion 4K ativos)."
                .to_string(),
        ];
        let tag_db = match load_database(&tag_db_path) {
            Ok(db) => db,
            Err(err) => {
                if tag_db_path.exists() {
                    let ts = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_secs())
                        .unwrap_or(0);
                    let backup_path =
                        tag_db_path.with_file_name(format!("tags_db.json.corrupt.{ts}.bak"));
                    match std::fs::copy(&tag_db_path, &backup_path) {
                        Ok(_) => startup_events.push(format!(
                            "ATENÇÃO: falha ao carregar Base de Tags ({err}). Backup preservado em '{}'; iniciando base vazia.",
                            backup_path.display()
                        )),
                        Err(copy_err) => startup_events.push(format!(
                            "ATENÇÃO: falha ao carregar Base de Tags ({err}) e ao criar backup ({copy_err}); iniciando base vazia."
                        )),
                    }
                } else {
                    startup_events.push(format!(
                        "ATENÇÃO: falha ao inicializar Base de Tags ({err}); iniciando base vazia."
                    ));
                }
                TagDatabase::default()
            }
        };
        let session_path = domain::default_session_path();
        let mut state = Self {
            project: Project::default(),
            previous_project: None,
            source_backdrop: Arc::new(SourceBackdrop::default()),
            previous_backdrop: None,
            pdf_diagnostics: None,
            previous_pdf_diagnostics: None,
            source_revision: 0,
            last_auto_assign: None,
            registry: Vec::new(),
            catalog: Catalog::default(),
            auto_assign_on_import: true,
            allow_isa_heuristic: true,
            auto_accept_resolved: true,
            expand_registry_multiple: false,
            tag_db,
            previous_tag_db: None,
            tag_db_path,
            session_path: session_path.clone(),
            has_unsaved_changes: false,
            session_restored: false,
            pending_xlsx: None,
            last_import_report: None,
            experion_model: None,
            previous_experion_model: None,
            last_source_path: None,
            previous_source_path: None,
            events: startup_events,
        };

        match domain::load_session_result_from_path(&session_path) {
            Ok(Some(restored)) => {
                let tag_count = restored.project.instruments.len();
                state.project = restored.project;
                state.experion_model = restored.experion_model;
                state.registry = restored.registry;
                if restored.catalog.validate().is_ok() {
                    state.catalog = restored.catalog;
                }
                state.auto_assign_on_import = restored.auto_assign_on_import;
                state.allow_isa_heuristic = restored.allow_isa_heuristic;
                state.auto_accept_resolved = restored.auto_accept_resolved;
                state.expand_registry_multiple = restored.expand_registry_multiple;
                let mut unc_blocked = false;
                state.last_source_path = restored.last_source_path.map(PathBuf::from).filter(|p| {
                    if domain::is_unc_or_device_path(p) {
                        unc_blocked = true;
                        false
                    } else {
                        p.is_file()
                    }
                });
                if unc_blocked {
                    state.log(
                        "ATENÇÃO: caminho de origem UNC/dispositivo na sessão restaurada foi ignorado por segurança.",
                    );
                }
                state.session_restored = true;
                state.has_unsaved_changes = false;
                state.log(format!(
                    "Sessão anterior restaurada automaticamente ({tag_count} tags)."
                ));
            }
            Ok(None) => {}
            Err(err) => {
                state.log(format!(
                    "ATENÇÃO: não foi possível restaurar a sessão anterior ({err}). Iniciando sessão limpa."
                ));
            }
        }
        state
    }

    fn to_persisted_session(&self) -> domain::PersistedSession {
        domain::PersistedSession {
            schema_version: domain::SESSION_SCHEMA_VERSION,
            project: self.project.clone(),
            experion_model: self.experion_model.clone(),
            registry: self.registry.clone(),
            catalog: self.catalog.clone(),
            auto_assign_on_import: self.auto_assign_on_import,
            allow_isa_heuristic: self.allow_isa_heuristic,
            auto_accept_resolved: self.auto_accept_resolved,
            expand_registry_multiple: self.expand_registry_multiple,
            last_source_path: self
                .last_source_path
                .as_ref()
                .map(|p| p.to_string_lossy().into_owned()),
        }
    }

    fn mark_dirty_and_autosave(&mut self) {
        self.has_unsaved_changes = true;
        let session = self.to_persisted_session();
        let save_res = match tokio::runtime::Handle::try_current() {
            Ok(h) if h.runtime_flavor() == tokio::runtime::RuntimeFlavor::MultiThread => {
                tokio::task::block_in_place(|| {
                    domain::save_session_to_path(&self.session_path, &session)
                })
            }
            _ => domain::save_session_to_path(&self.session_path, &session),
        };
        if let Err(err) = save_res {
            self.log(format!(
                "ATENÇÃO: falha ao salvar sessão automaticamente: {err}"
            ));
        }
    }

    fn mark_clean_and_save(&mut self) -> Result<(), String> {
        let session = self.to_persisted_session();
        match tokio::runtime::Handle::try_current() {
            Ok(h) if h.runtime_flavor() == tokio::runtime::RuntimeFlavor::MultiThread => {
                tokio::task::block_in_place(|| {
                    domain::save_session_to_path(&self.session_path, &session)
                })
            }
            _ => domain::save_session_to_path(&self.session_path, &session),
        }?;
        self.has_unsaved_changes = false;
        Ok(())
    }

    fn clear_session_inner(&mut self) {
        self.project = Project::default();
        self.previous_project = None;
        self.source_backdrop = Arc::new(SourceBackdrop::default());
        self.previous_backdrop = None;
        self.pdf_diagnostics = None;
        self.previous_pdf_diagnostics = None;
        self.experion_model = None;
        self.previous_experion_model = None;
        self.last_source_path = None;
        self.previous_source_path = None;
        self.previous_tag_db = None;
        self.pending_xlsx = None;
        self.last_auto_assign = None;
        self.has_unsaved_changes = false;
        self.session_restored = false;
        self.source_revision = self.source_revision.saturating_add(1);
        if let Err(err) = domain::clear_session_at_path(&self.session_path) {
            self.has_unsaved_changes = true;
            self.log(format!(
                "ATENÇÃO: falha ao remover arquivo de sessão anterior: {err}"
            ));
        }
        self.log("Sessão reiniciada.");
    }

    fn apply_auto_assign_settings(
        &mut self,
        auto_assign_on_import: bool,
        allow_isa_heuristic: bool,
        auto_accept_resolved: bool,
        expand_registry_multiple: bool,
    ) {
        self.auto_assign_on_import = auto_assign_on_import;
        self.allow_isa_heuristic = allow_isa_heuristic;
        self.auto_accept_resolved = auto_accept_resolved;
        self.expand_registry_multiple = expand_registry_multiple;
        let session = self.to_persisted_session();
        if let Err(err) = domain::save_session_to_path(&self.session_path, &session) {
            self.has_unsaved_changes = true;
            self.log(format!(
                "ATENÇÃO: falha ao salvar configurações da sessão: {err}"
            ));
        }
    }

    fn import_tag_database_json_and_persist(
        &mut self,
        raw: &str,
    ) -> Result<(usize, usize, usize), String> {
        let mut candidate = self.tag_db.clone();
        let counts = merge_tag_database_json(&mut candidate, raw)?;
        persist_tag_db(&candidate, &self.tag_db_path)?;
        self.tag_db = candidate;
        self.previous_tag_db = None;
        Ok(counts)
    }

    fn log(&mut self, msg: impl Into<String>) {
        self.events.push(msg.into());
        if self.events.len() > 200 {
            let overflow = self.events.len() - 200;
            self.events.drain(..overflow);
        }
    }

    fn auto_assign_options(&self) -> AutoAssignOptions {
        AutoAssignOptions {
            allow_isa_heuristic: self.allow_isa_heuristic,
            expand_registry_multiple: self.expand_registry_multiple,
            auto_accept_resolved: self.auto_accept_resolved,
        }
    }

    fn push_undo_snapshot(&mut self) {
        self.previous_project = Some(self.project.clone());
        self.previous_backdrop = Some(Arc::clone(&self.source_backdrop));
        self.previous_pdf_diagnostics = Some(self.pdf_diagnostics.clone());
        self.previous_experion_model = Some(self.experion_model.clone());
        self.previous_source_path = Some(self.last_source_path.clone());
        self.previous_tag_db = None;
    }

    fn push_undo_snapshot_with_tag_db(&mut self) {
        self.push_undo_snapshot();
        self.previous_tag_db = Some(self.tag_db.clone());
    }

    fn has_active_workspace(&self) -> bool {
        !self.project.instruments.is_empty()
            || !matches!(self.source_backdrop.payload, SourcePreviewPayload::None)
            || self.experion_model.is_some()
    }

    /// Aplica atribuição automática e carrega imediatamente o projeto + prévia do arquivo fonte.
    fn load_imported_project(
        &mut self,
        raw: Project,
        backdrop: SourceBackdrop,
        pdf_diagnostics: Option<pdf::PdfDiagnostics>,
        source_path: Option<PathBuf>,
    ) -> Option<AutoAssignReport> {
        if self.has_active_workspace() {
            self.push_undo_snapshot();
        }
        self.source_backdrop = Arc::new(backdrop);
        self.pdf_diagnostics = pdf_diagnostics;
        self.experion_model = None;
        self.last_source_path = source_path;
        self.source_revision = self.source_revision.saturating_add(1);
        let report = if self.auto_assign_on_import && !raw.instruments.is_empty() {
            let options = self.auto_assign_options();
            let (assigned, report) = domain::auto_assign_hmi_and_units(
                &raw,
                &self.tag_db,
                &self.registry,
                &self.catalog,
                &options,
            );
            self.project = assigned;
            self.last_auto_assign = Some(report.clone());
            Some(report)
        } else {
            self.project = raw;
            self.last_auto_assign = None;
            None
        };
        self.session_restored = false;
        self.mark_dirty_and_autosave();
        report
    }

    fn invalidate_topology_confirmation(&mut self, reason: &str) {
        if let Some(ref mut model) = self.experion_model {
            model.invalidate_topology_confirmation(reason);
        }
    }

    fn snapshot(&self) -> AppSnapshot {
        let quality = QualityReport::compute(&self.project, &self.registry, &self.catalog);
        let preview = preview::build_preview_data(
            &self.project,
            &self.source_backdrop,
            self.pdf_diagnostics.as_ref(),
        );
        let tag_records: Vec<TagRecord> = self.tag_db.iter().cloned().collect();
        let audit_log = self.tag_db.audit_log.clone();
        let last_tag_import = self.tag_db.last_import_at.clone();
        let resolved_export_stem =
            export::resolve_project_export_stem(&self.project, self.experion_model.as_ref());
        let (topology_confidence, topology_verification) = self
            .experion_model
            .as_ref()
            .map(|m| (m.topology_confidence, m.topology_verification.clone()))
            .unwrap_or_else(|| {
                (
                    pid_pipeline::TopologyConfidence::Unverified,
                    pid_pipeline::TopologyVerification::default(),
                )
            });

        AppSnapshot {
            project: self.project.clone(),
            can_undo: self.previous_project.is_some(),
            has_experion_model: self.experion_model.is_some(),
            has_unsaved_changes: self.has_unsaved_changes,
            session_restored: self.session_restored,
            topology_confidence,
            topology_verification,
            resolved_export_stem,
            source_revision: self.source_revision,
            last_auto_assign: self.last_auto_assign.clone(),
            registry: self.registry.clone(),
            catalog: self.catalog.clone(),
            auto_assign_on_import: self.auto_assign_on_import,
            allow_isa_heuristic: self.allow_isa_heuristic,
            auto_accept_resolved: self.auto_accept_resolved,
            expand_registry_multiple: self.expand_registry_multiple,
            quality,
            preview,
            tag_records,
            tag_db_count: self.tag_db.len(),
            last_tag_import,
            audit_log,
            last_import_report: self.last_import_report.clone(),
            events: self.events.clone(),
            ocr_enabled: ocr::is_native_ocr_available(),
        }
    }
}

/// Estado gerenciado com lock assíncrono de estado (`0`) e mutex dedicado para serializar
/// mutações + persistência em disco da Base de Tags (`1`, elimina TOCTOU — `AUD-M01`).
pub struct ManagedState(RwLock<BackendState>, tokio::sync::Mutex<()>);

impl ManagedState {
    pub fn new() -> Self {
        Self(
            RwLock::new(BackendState::new()),
            tokio::sync::Mutex::new(()),
        )
    }
}

impl Default for ManagedState {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct AppSnapshot {
    pub project: Project,
    pub can_undo: bool,
    pub has_experion_model: bool,
    pub has_unsaved_changes: bool,
    pub session_restored: bool,
    pub topology_confidence: pid_pipeline::TopologyConfidence,
    pub topology_verification: pid_pipeline::TopologyVerification,
    pub resolved_export_stem: String,
    pub source_revision: u64,
    pub last_auto_assign: Option<AutoAssignReport>,
    pub registry: Vec<Mapping>,
    pub catalog: Catalog,
    pub auto_assign_on_import: bool,
    pub allow_isa_heuristic: bool,
    pub auto_accept_resolved: bool,
    pub expand_registry_multiple: bool,
    pub quality: QualityReport,
    pub preview: PreviewData,
    pub tag_records: Vec<TagRecord>,
    pub tag_db_count: usize,
    pub last_tag_import: Option<String>,
    pub audit_log: Vec<ImportAuditEntry>,
    pub last_import_report: Option<ImportReportDto>,
    pub events: Vec<String>,
    pub ocr_enabled: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExportTargetInfo {
    pub id: ExportTarget,
    pub label_en: String,
    pub label_pt: String,
    pub note_en: String,
    pub note_pt: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SymbolItemDto {
    pub id: String,
    pub name_en: String,
    pub name_pt: String,
    pub category: String,
    pub source_label: String,
    pub license: String,
    pub attribution: String,
    pub svg: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CreditDto {
    pub name: String,
    pub license: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct StaticMetadata {
    pub export_targets: Vec<ExportTargetInfo>,
    pub symbols: Vec<SymbolItemDto>,
    pub credits: Vec<CreditDto>,
}

#[derive(Debug, Clone, Serialize)]
pub struct XlsxInspectDto {
    pub file_name: String,
    pub preview: SheetPreviewDto,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpsertTagInput {
    pub original_tag: Option<String>,
    pub tag: String,
    pub description: String,
    pub engineering_unit: String,
    pub function_tag: Option<String>,
    pub ll: String,
    pub l: String,
    pub h: String,
    pub hh: String,
    pub status: String,
    #[serde(default)]
    pub extra_columns: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateInstrumentInput {
    pub index: usize,
    pub function: String,
    pub unit: String,
    pub description: String,
    pub decision: ReviewDecision,
    /// When `true`, replaces `inst.alarms` using `alarm_ll`/`alarm_l`/`alarm_h`/`alarm_hh` (empty clears alarms).
    #[serde(default)]
    pub update_alarms: bool,
    #[serde(default)]
    pub alarm_ll: String,
    #[serde(default)]
    pub alarm_l: String,
    #[serde(default)]
    pub alarm_h: String,
    #[serde(default)]
    pub alarm_hh: String,
    /// When `Some`, replaces `inst.safety` with the reviewer's explicit safety classification (SEG-P02).
    #[serde(default)]
    pub safety: Option<pid_pipeline::SafetyClassification>,
    /// When `Some`, updates `inst.attached_to` (TOP-P02).
    #[serde(default)]
    pub attached_to: Option<pid_pipeline::AttachmentRef>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AddInstrumentInput {
    pub tag: String,
    pub function: String,
    pub unit: String,
    pub description: String,
    pub layer: String,
    #[serde(default)]
    pub safety: Option<pid_pipeline::SafetyClassification>,
    #[serde(default)]
    pub attached_to: Option<pid_pipeline::AttachmentRef>,
}

#[tauri::command]
async fn get_state(state: tauri::State<'_, ManagedState>) -> Result<AppSnapshot, String> {
    Ok(state.0.read().await.snapshot())
}

#[tauri::command]
async fn save_session(state: tauri::State<'_, ManagedState>) -> Result<AppSnapshot, String> {
    let mut s = state.0.write().await;
    s.mark_clean_and_save()?;
    s.session_restored = false;
    s.log("Sessão de trabalho salva no disco.");
    Ok(s.snapshot())
}

#[tauri::command]
async fn clear_session(state: tauri::State<'_, ManagedState>) -> Result<AppSnapshot, String> {
    let mut s = state.0.write().await;
    s.clear_session_inner();
    Ok(s.snapshot())
}

#[tauri::command]
async fn validate_isa_tag(
    raw: String,
    state: tauri::State<'_, ManagedState>,
) -> Result<IsaTagValidationDto, String> {
    let catalog = state.0.read().await.catalog.clone();
    Ok(validate_isa_tag_sync(&raw, &catalog))
}

#[tauri::command]
fn get_static_metadata() -> StaticMetadata {
    let export_targets = ALL_TARGETS
        .iter()
        .map(|&t| ExportTargetInfo {
            id: t,
            label_en: t.label_en().to_string(),
            label_pt: t.label_pt().to_string(),
            note_en: t.technical_note(false),
            note_pt: t.technical_note(true),
        })
        .collect();

    let symbols = symbols::SYMBOLS
        .iter()
        .map(|s| SymbolItemDto {
            id: s.id.to_string(),
            name_en: s.name_en.to_string(),
            name_pt: s.name_pt.to_string(),
            category: s.category.to_string(),
            source_label: s.source.label().to_string(),
            license: s.source.license().to_string(),
            attribution: s.source.attribution().to_string(),
            svg: s.svg.to_string(),
        })
        .collect();

    let mut credits: Vec<CreditDto> = symbols::THIRD_PARTY_CREDITS
        .iter()
        .map(|(n, l, d)| CreditDto {
            name: (*n).to_string(),
            license: (*l).to_string(),
            description: (*d).to_string(),
        })
        .collect();
    credits.push(CreditDto {
        name: "Tauri v2".into(),
        license: "Apache-2.0 OR MIT".into(),
        description: "Shell desktop multiplataforma com WebView nativo e backend 100% Rust.".into(),
    });

    StaticMetadata {
        export_targets,
        symbols,
        credits,
    }
}

#[tauri::command]
async fn set_project_name(
    name: String,
    state: tauri::State<'_, ManagedState>,
) -> Result<AppSnapshot, String> {
    let mut s = state.0.write().await;
    if s.project.name != name {
        // Do not overwrite the single-slot project undo snapshot on incremental keystroke renames (V157-M15).
        s.project.name = name;
        s.mark_dirty_and_autosave();
    }
    Ok(s.snapshot())
}

#[tauri::command]
async fn set_auto_assign_settings(
    auto_assign_on_import: bool,
    allow_isa_heuristic: bool,
    auto_accept_resolved: bool,
    expand_registry_multiple: bool,
    state: tauri::State<'_, ManagedState>,
) -> Result<AppSnapshot, String> {
    let mut s = state.0.write().await;
    s.apply_auto_assign_settings(
        auto_assign_on_import,
        allow_isa_heuristic,
        auto_accept_resolved,
        expand_registry_multiple,
    );
    Ok(s.snapshot())
}

#[tauri::command]
async fn get_source_preview(
    state: tauri::State<'_, ManagedState>,
) -> Result<SourcePreviewPayload, String> {
    Ok(state.0.read().await.source_backdrop.payload.clone())
}

#[allow(clippy::too_many_arguments)]
async fn finish_pid_import(
    parsed: Project,
    backdrop: SourceBackdrop,
    pdf_diagnostics: Option<pdf::PdfDiagnostics>,
    source_path: Option<PathBuf>,
    kind_label: &str,
    notice_pt: Option<String>,
    notice_en: Option<String>,
    state: &tauri::State<'_, ManagedState>,
) -> Result<SmartImportResult, String> {
    let name = parsed.name.clone();
    let mut s = state.0.write().await;
    let report = s.load_imported_project(parsed, backdrop, pdf_diagnostics, source_path);
    let total = s.project.instruments.len();
    let accepted = s
        .project
        .instruments
        .iter()
        .filter(|i| i.decision == ReviewDecision::Accepted)
        .count();
    let pending = s
        .project
        .instruments
        .iter()
        .filter(|i| i.decision == ReviewDecision::Pending)
        .count();
    let (summary_pt, summary_en) = if let (Some(pt), Some(en)) = (notice_pt, notice_en) {
        (pt, en)
    } else if let Some(r) = report {
        (
            format!(
                "{name}: {accepted} prontos, {pending} para revisar ({} unidades atribuídas).",
                r.units_assigned
            ),
            format!(
                "{name}: {accepted} ready, {pending} to review ({} units assigned).",
                r.units_assigned
            ),
        )
    } else {
        (
            format!("{kind_label} '{name}' carregado ({total} tags)."),
            format!("{kind_label} '{name}' loaded ({total} tags)."),
        )
    };
    s.log(summary_pt.clone());
    let snap = s.snapshot();
    Ok(SmartImportResult::ProjectLoaded {
        snapshot: snap,
        summary_pt,
        summary_en,
    })
}

async fn import_xlsx_smart_inner(
    path: PathBuf,
    force_manual_mapping: bool,
    state: &tauri::State<'_, ManagedState>,
) -> Result<SmartImportResult, String> {
    validate_local_import_path(&path)?;
    let (file_name, bytes, preview) = tokio::task::spawn_blocking(move || {
        let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("tags.xlsx")
            .to_string();
        let preview = inspect_xlsx_bytes(&bytes, None).map_err(|e| e.to_string())?;
        Ok::<_, String>((file_name, Arc::new(bytes), preview))
    })
    .await
    .map_err(|e| format!("XLSX inspect worker failed: {e}"))??;

    // Se cabeçalhos foram reconhecidos e o usuário não pediu mapeamento manual, importa em 1 clique!
    let can_auto_import = !force_manual_mapping
        && !preview.needs_manual_mapping
        && preview.suggested_mapping.tag.is_some();

    if can_auto_import {
        let _tag_db_guard = state.1.lock().await;
        let sheet_name = preview.selected_sheet.clone();
        let mapping = preview.suggested_mapping.clone();
        let (mut db, db_path) = {
            let s = state.0.read().await;
            (s.tag_db.clone(), s.tag_db_path.clone())
        };
        let bytes_clone = Arc::clone(&bytes);
        let file_name_clone = file_name.clone();
        let (updated_db, report) = tokio::task::spawn_blocking(move || {
            let options = ImportOptions {
                sheet_name: Some(sheet_name),
                mapping: Some(mapping),
                mode: ImportMode::Merge,
                validation: ValidationConfig::default(),
                user: None,
            };
            let report = import_xlsx_bytes(&mut db, &bytes_clone, &file_name_clone, &options)
                .map_err(|e| e.to_string())?;
            persist_tag_db(&db, &db_path)?;
            Ok::<_, String>((db, report))
        })
        .await
        .map_err(|e| format!("XLSX auto-import worker failed: {e}"))??;

        let mut s = state.0.write().await;
        s.push_undo_snapshot_with_tag_db();
        s.tag_db = updated_db;
        s.pending_xlsx = None;

        // Se já houver um P&ID aberto, aplica automaticamente os dados da planilha ao projeto!
        let mut enriched_count = 0usize;
        if !s.project.instruments.is_empty() {
            let options = s.auto_assign_options();
            let (enriched, _) = domain::enrich_from_tag_database(&s.project, &s.tag_db, &s.catalog);
            let (assigned, auto_rep) = domain::auto_assign_hmi_and_units(
                &enriched,
                &s.tag_db,
                &s.registry,
                &s.catalog,
                &options,
            );
            enriched_count = auto_rep.from_tag_db;
            s.project = assigned;
            s.project.review_initialized = true;
            s.last_auto_assign = Some(auto_rep);
            s.invalidate_topology_confirmation(
                "Planilha Excel importada e aplicada aos tags do projeto",
            );
            s.mark_dirty_and_autosave();
        }

        let summary_pt = if enriched_count > 0 {
            format!(
                "Excel '{file_name}' importado ({} novos, {} atualizados) e aplicado a {enriched_count} tag(s) do P&ID.",
                report.inserted, report.updated
            )
        } else {
            format!(
                "Excel '{file_name}' importado automaticamente ({} novos, {} atualizados, {} na base).",
                report.inserted, report.updated, report.total_tags_after
            )
        };
        let summary_en = if enriched_count > 0 {
            format!(
                "Excel '{file_name}' imported ({} added, {} updated) and applied to {enriched_count} P&ID tag(s).",
                report.inserted, report.updated
            )
        } else {
            format!(
                "Excel '{file_name}' auto-imported ({} added, {} updated, {} total in DB).",
                report.inserted, report.updated, report.total_tags_after
            )
        };
        s.log(summary_pt.clone());
        s.last_import_report = Some(report.into());
        return Ok(SmartImportResult::XlsxAutoImported {
            snapshot: s.snapshot(),
            summary_pt,
            summary_en,
        });
    }

    let dto = XlsxInspectDto {
        file_name: file_name.clone(),
        preview: preview.into(),
    };
    state.0.write().await.pending_xlsx = Some(PendingXlsx { file_name, bytes });
    Ok(SmartImportResult::XlsxNeedsMapping { inspect: dto })
}

/// Valida um caminho local antes de iniciar qualquer importação (`import_any_path_inner` /
/// `import_dropped_file`): bloqueia caminhos UNC/dispositivo, exige arquivo regular existente
/// e verifica o teto de tamanho compatível com a extensão antes de disparar o worker.
pub(crate) fn validate_local_import_path(path: &std::path::Path) -> Result<(), String> {
    if domain::is_unc_or_device_path(path) {
        return Err(
            "Caminhos de rede UNC (\\\\servidor\\...) ou dispositivos Windows não são permitidos na importação local. Copie o arquivo para um disco local."
                .into(),
        );
    }
    let meta = std::fs::metadata(path).map_err(|e| {
        format!(
            "Não foi possível acessar o arquivo '{}': {e}",
            path.display()
        )
    })?;
    if !meta.is_file() {
        return Err(format!(
            "O caminho informado '{}' não é um arquivo regular.",
            path.display()
        ));
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    let max_bytes: u64 = match ext.as_str() {
        "pdf" => pdf::max_pdf_bytes(),
        "dxf" | "dwg" => domain::max_cad_bytes(),
        "xlsx" => pid_tags::import::MAX_XLSX_BYTES as u64,
        "csv" | "json" => domain::DEFAULT_MAX_TEXT_BYTES,
        _ => 64 * 1024 * 1024,
    };
    if meta.len() > max_bytes {
        return Err(format!(
            "Arquivo '.{ext}' excede o limite de segurança de {} MB ({} bytes).",
            max_bytes / (1024 * 1024),
            meta.len()
        ));
    }
    Ok(())
}

async fn import_any_path_inner(
    path: PathBuf,
    state: &tauri::State<'_, ManagedState>,
) -> Result<SmartImportResult, String> {
    validate_local_import_path(&path)?;
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "document".to_string());

    match ext.as_str() {
        "dxf" | "dwg" => {
            let catalog = state.0.read().await.catalog.clone();
            let (parsed, backdrop) = tokio::task::spawn_blocking(move || {
                let (proj, drawing) =
                    domain::parse_cad_file_with_drawing_and_catalog(&path, &catalog)?;
                let backdrop = preview::build_cad_source_preview(&proj.name, &drawing);
                Ok::<_, String>((proj, backdrop))
            })
            .await
            .map_err(|e| format!("CAD worker failed: {e}"))??;
            let (n_pt, n_en) = if parsed.instruments.is_empty() {
                (
                    Some(format!(
                        "Desenho CAD '{file_name}' aberto na prévia (nenhuma tag ISA textual encontrada)."
                    )),
                    Some(format!(
                        "CAD drawing '{file_name}' opened in preview (no textual ISA tags found)."
                    )),
                )
            } else {
                (None, None)
            };
            finish_pid_import(parsed, backdrop, None, None, "CAD", n_pt, n_en, state).await
        }
        "pdf" => {
            let source_path = path.clone();
            let fname_clone = file_name.clone();
            let catalog = state.0.read().await.catalog.clone();
            let (parsed, backdrop, diagnostics, notice) = tokio::task::spawn_blocking(move || {
                // Lê o PDF uma única vez do disco e reutiliza os bytes para prévia + extração (`AUD-M06`).
                let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
                let backdrop = preview::build_pdf_source_preview_from_bytes(&fname_clone, &bytes)?;
                match pdf::import_bytes_with_diagnostics_and_catalog(&fname_clone, bytes, &catalog)
                {
                    Ok((proj, diag)) => Ok::<_, String>((proj, backdrop, Some(diag), None)),
                    Err(err) => {
                        let empty = Project {
                            name: fname_clone,
                            instruments: Vec::new(),
                            review_initialized: false,
                        };
                        Ok((empty, backdrop, None, Some(err)))
                    }
                }
            })
            .await
            .map_err(|e| format!("PDF worker failed: {e}"))??;
            let (n_pt, n_en) = match notice {
                Some(reason) => (
                    Some(format!("PDF '{file_name}' aberto na prévia · {reason}")),
                    Some(format!("PDF '{file_name}' opened in preview · {reason}")),
                ),
                None => match diagnostics.as_ref().filter(|d| d.has_ocr_warning()) {
                    Some(diag) => (
                        Some(format!(
                            "PDF '{file_name}': {} tag(s) · {}",
                            parsed.instruments.len(),
                            diag.warning_pt().unwrap_or_default()
                        )),
                        Some(format!(
                            "PDF '{file_name}': {} tag(s) · {}",
                            parsed.instruments.len(),
                            diag.warning_en().unwrap_or_default()
                        )),
                    ),
                    None => (None, None),
                },
            };
            finish_pid_import(
                parsed,
                backdrop,
                diagnostics,
                Some(source_path),
                "PDF",
                n_pt,
                n_en,
                state,
            )
            .await
        }
        "png" | "jpg" | "jpeg" | "tif" | "tiff" | "bmp" | "webp" => {
            let source_path = path.clone();
            let fname_clone = file_name.clone();
            let catalog = state.0.read().await.catalog.clone();
            let (parsed, backdrop, notice) = tokio::task::spawn_blocking(move || {
                let backdrop = preview::build_image_source_preview(&path)?;
                match ocr::import_scanned_image_with_catalog(&path, &catalog) {
                    Ok(proj) => Ok::<_, String>((proj, backdrop, None)),
                    Err(err) => {
                        let empty = Project {
                            name: fname_clone,
                            instruments: Vec::new(),
                            review_initialized: false,
                        };
                        let notes = if ocr::is_native_ocr_available() {
                            let engine = ocr::active_ocr_engine_name();
                            (
                                format!(
                                    "Imagem carregada na prévia · OCR ({engine}) não encontrou tags ISA-5.1: {err}"
                                ),
                                format!(
                                    "Image loaded in preview · OCR ({engine}) found no ISA-5.1 tags: {err}"
                                ),
                            )
                        } else {
                            (
                                "Imagem carregada na prévia (extração automática OCR indisponível nesta plataforma — no Windows 10/11 o OCR nativo é automático).".to_string(),
                                "Image loaded in preview (automatic offline OCR unavailable on this platform — native OCR runs automatically on Windows 10/11).".to_string(),
                            )
                        };
                        Ok((empty, backdrop, Some(notes)))
                    }
                }
            })
            .await
            .map_err(|e| format!("Image worker failed: {e}"))??;
            let (n_pt, n_en) = match notice {
                Some((pt, en)) => (Some(pt), Some(en)),
                None => (None, None),
            };
            finish_pid_import(
                parsed,
                backdrop,
                None,
                Some(source_path),
                "Imagem",
                n_pt,
                n_en,
                state,
            )
            .await
        }
        "xlsx" => import_xlsx_smart_inner(path, false, state).await,
        "csv" => {
            let snap = load_registry_from_path_inner(path, state).await?;
            let count = snap.registry.len();
            Ok(SmartImportResult::ReferenceLoaded {
                snapshot: snap,
                summary_pt: format!("Registro HMI CSV carregado ({count} linhas)."),
                summary_en: format!("HMI Registry CSV loaded ({count} rows)."),
            })
        }
        "json" => import_json_smart_inner(path, state).await,
        _ => Err(format!(
            "Formato '.{ext}' não suportado. Use PDF, DXF, DWG, Excel (.xlsx), CSV, JSON ou imagem (PNG/JPG/TIFF/WEBP)."
        )),
    }
}

/// Detecta automaticamente o tipo de JSON importado:
/// 1. Catálogo de Unidades (`{ "units": [...] }`)
/// 2. Modelo Sinótico Experion PKS (`pid_pipeline::HmiModel` com `metadata` + `instruments`/`equipment`)
/// 3. Base de Tags (`pid_tags::TagDatabase` com `records`)
async fn import_json_smart_inner(
    path: PathBuf,
    state: &tauri::State<'_, ManagedState>,
) -> Result<SmartImportResult, String> {
    let raw = tokio::task::spawn_blocking(move || {
        let meta = std::fs::metadata(&path).map_err(|e| e.to_string())?;
        if meta.len() > domain::DEFAULT_MAX_TEXT_BYTES {
            return Err("Arquivo JSON excede o limite de 16 MB.".into());
        }
        std::fs::read_to_string(&path).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("JSON worker failed: {e}"))??;

    let val: serde_json::Value =
        serde_json::from_str(&raw).map_err(|e| format!("JSON inválido: {e}"))?;

    // 1. Catálogo de Unidades (`{ "units": [...] }`)
    if val.get("units").is_some() {
        let catalog = domain::parse_units_catalog(&raw)?;
        let count = catalog.units.len();
        let mut s = state.0.write().await;
        s.catalog = catalog;
        s.mark_dirty_and_autosave();
        s.log(format!(
            "Catálogo de unidades carregado ({count} unidades canônicas)."
        ));
        let snap = s.snapshot();
        return Ok(SmartImportResult::ReferenceLoaded {
            snapshot: snap,
            summary_pt: format!("Catálogo de unidades atualizado ({count} unidades)."),
            summary_en: format!("Unit catalog updated ({count} units)."),
        });
    }

    // 2. Modelo Sinótico Experion PKS (`pid_pipeline::HmiModel`)
    if val.get("metadata").is_some() {
        let model: pid_pipeline::HmiModel = serde_json::from_str(&raw)
            .map_err(|e| format!("JSON de modelo sinótico Experion (HmiModel) inválido: {e}"))?;
        let snap = load_hmi_model_into_state(model, "hmi_model_json", state).await;
        let count = snap.project.instruments.len();
        return Ok(SmartImportResult::ProjectLoaded {
            snapshot: snap,
            summary_pt: format!(
                "Modelo sinótico Experion JSON carregado ({count} itens prontos para Prévia 4K e Exportação PI Vision)."
            ),
            summary_en: format!(
                "Experion synoptic JSON model loaded ({count} items ready for 4K Preview and PI Vision Export)."
            ),
        });
    }

    // 3. Base de Tags (`pid_tags::TagDatabase`)
    if val.get("records").is_some() {
        let _tag_db_guard = state.1.lock().await;
        let mut s = state.0.write().await;
        let (inserted, updated, rejected) = s.import_tag_database_json_and_persist(&raw)?;
        s.log(format!(
            "Base de Tags JSON importada ({inserted} incluídos, {updated} atualizados, {rejected} rejeitados)."
        ));
        let snap = s.snapshot();
        return Ok(SmartImportResult::ReferenceLoaded {
            snapshot: snap,
            summary_pt: format!(
                "Base de Tags JSON importada ({inserted} incluídos, {updated} atualizados, {rejected} rejeitados)."
            ),
            summary_en: format!(
                "Tag Database JSON imported ({inserted} inserted, {updated} updated, {rejected} rejected)."
            ),
        });
    }

    Err(
        "Estrutura JSON não reconhecida. Use Catálogo de Unidades ({\"units\":[...]}), Modelo Sinótico Experion ({\"metadata\":{...}}) ou Base de Tags ({\"records\":{...}})."
            .into(),
    )
}

/// Validates and merges a serialized [`TagDatabase`] JSON into `target`, preserving
/// existing non-empty fields when the incoming JSON has blank fields (IMP-08 / IMP-14).
pub(crate) fn merge_tag_database_json(
    target: &mut TagDatabase,
    raw: &str,
) -> Result<(usize, usize, usize), String> {
    let imported_db: pid_tags::TagDatabase = serde_json::from_str(raw)
        .map_err(|e| format!("JSON de Base de Tags (TagDatabase) inválido: {e}"))?;
    let validation_cfg = ValidationConfig::default();
    let mut inserted = 0usize;
    let mut updated = 0usize;
    let mut rejected = 0usize;
    let mut valid_records = Vec::new();
    for rec in imported_db.records.values() {
        if validate_tag_record(rec, &validation_cfg).is_ok() {
            valid_records.push(rec.clone());
        } else {
            rejected += 1;
        }
    }
    if valid_records.is_empty() && rejected > 0 {
        return Err(format!(
            "Nenhum registro válido encontrado no JSON de Base de Tags ({rejected} rejeitado(s) na validação)."
        ));
    }
    for rec in valid_records {
        match target.merge_validated(rec, true) {
            Ok(true) => inserted += 1,
            Ok(false) => updated += 1,
            Err(_) => rejected += 1,
        }
    }
    Ok((inserted, updated, rejected))
}

fn structured_alarms_to_tag_limits(
    al: &pid_pipeline::StructuredAlarmLimits,
) -> Option<AlarmLimits> {
    if !al.has_any() {
        return None;
    }
    let map_lim = |l: &Option<pid_pipeline::StructuredAlarmLimit>| {
        l.as_ref().map(|v| match v {
            pid_pipeline::StructuredAlarmLimit::Value(n) => AlarmLimit::Value(*n),
            pid_pipeline::StructuredAlarmLimit::Configured => AlarmLimit::Configured,
        })
    };
    Some(AlarmLimits {
        ll: map_lim(&al.ll),
        l: map_lim(&al.l),
        h: map_lim(&al.h),
        hh: map_lim(&al.hh),
    })
}

pub(crate) fn project_from_hmi_model(
    model: &pid_pipeline::HmiModel,
    source_tag: &str,
    catalog: &Catalog,
) -> Project {
    let mut instruments = Vec::new();
    let is_vlm = source_tag == "vlm_extraction";
    let default_decision = if is_vlm {
        ReviewDecision::Pending
    } else {
        ReviewDecision::Accepted
    };
    for (idx, inst) in model.instruments.iter().enumerate() {
        let unit = catalog
            .normalize(&inst.unit)
            .unwrap_or_else(|| inst.unit.clone());
        let description = if let Some(note) = &inst.detail_note {
            note.clone()
        } else if inst.alarms.is_empty() {
            model.metadata.title.clone()
        } else {
            format!("{} ({})", model.metadata.title, inst.alarms.join("/"))
        };
        let eff_safety = inst.effective_safety();
        let alarms = inst
            .alarm_limits
            .as_ref()
            .and_then(structured_alarms_to_tag_limits)
            .or_else(|| alarm_limits_from_codes(&inst.alarms));
        instruments.push(domain::Instrument {
            tag: inst.tag.clone(),
            function: inst.transmitter_tag.clone().unwrap_or_default(),
            unit,
            description,
            alarms,
            assignment_source: source_tag.to_string(),
            decision: default_decision,
            layer: if eff_safety.is_confirmed_shutdown() {
                "SIS_PSD".to_string()
            } else {
                "INSTRUMENTS".to_string()
            },
            handle: format!("MDL-I-{idx}"),
            x: Some(200.0 + (idx as f64) * 85.0),
            y: Some(260.0),
            pdf_sources: Vec::new(),
            safety: eff_safety,
            attached_to: inst.attached_to.clone(),
        });
    }
    for (idx, v) in model.valves.iter().enumerate() {
        instruments.push(domain::Instrument {
            tag: v.tag.clone(),
            function: "VALVE".to_string(),
            unit: String::new(),
            description: v.line_ref.clone(),
            alarms: None,
            assignment_source: source_tag.to_string(),
            decision: default_decision,
            layer: "VALVES".to_string(),
            handle: format!("MDL-V-{idx}"),
            x: Some(200.0 + (idx as f64) * 75.0),
            y: Some(460.0),
            pdf_sources: Vec::new(),
            safety: v.effective_safety(),
            attached_to: pid_pipeline::AttachmentRef::Unassigned,
        });
    }

    Project {
        name: if model.metadata.primary_tag.trim().is_empty() {
            model.metadata.title.clone()
        } else {
            format!("{} ({})", model.metadata.title, model.metadata.primary_tag)
        },
        instruments,
        review_initialized: !is_vlm,
    }
}

async fn load_hmi_model_into_state(
    model: pid_pipeline::HmiModel,
    source_tag: &str,
    state: &tauri::State<'_, ManagedState>,
) -> AppSnapshot {
    let inst_count = model.instruments.len();
    let valve_count = model.valves.len();
    let conn_count = model.connectors.len();
    let mut s = state.0.write().await;
    let proj = project_from_hmi_model(&model, source_tag, &s.catalog);

    if s.has_active_workspace() {
        s.push_undo_snapshot();
    }
    let primary = model.metadata.primary_tag.clone();
    s.project = proj;
    s.experion_model = Some(model);
    s.source_backdrop = Arc::new(SourceBackdrop::default());
    s.pdf_diagnostics = None;
    s.last_source_path = None;
    s.source_revision = s.source_revision.saturating_add(1);
    s.session_restored = false;
    s.mark_dirty_and_autosave();
    s.log(format!(
        "Modelo sinótico Experion '{primary}' carregado ({inst_count} instrumentos, {valve_count} válvulas, {conn_count} conectores)."
    ));
    s.snapshot()
}

/// Diálogo único e inteligente que aceita qualquer P&ID (PDF/DXF/DWG/Imagem), planilha Excel (.xlsx), CSV ou JSON.
#[tauri::command]
async fn pick_and_import_any(
    state: tauri::State<'_, ManagedState>,
) -> Result<Option<SmartImportResult>, String> {
    let Some(file) = rfd::AsyncFileDialog::new()
        .add_filter(
            "P&ID, Planilha ou Modelo (PDF, DXF, DWG, XLSX, CSV, JSON, Imagem)",
            &[
                "pdf", "dxf", "dwg", "xlsx", "csv", "json", "png", "jpg", "jpeg", "tif", "tiff",
                "bmp", "webp",
            ],
        )
        .pick_file()
        .await
    else {
        return Ok(None);
    };
    let result = import_any_path_inner(file.path().to_path_buf(), &state).await?;
    Ok(Some(result))
}

#[tauri::command]
async fn import_dropped_file(
    path: String,
    state: tauri::State<'_, ManagedState>,
) -> Result<SmartImportResult, String> {
    import_any_path_inner(PathBuf::from(path), &state).await
}

#[tauri::command]
async fn undo_last_import(state: tauri::State<'_, ManagedState>) -> Result<AppSnapshot, String> {
    let _tag_db_guard = state.1.lock().await;
    let mut s = state.0.write().await;
    if let Some(prev) = s.previous_project.take() {
        s.project = prev;
        if let Some(prev_bg) = s.previous_backdrop.take() {
            s.source_backdrop = prev_bg;
            s.source_revision = s.source_revision.saturating_add(1);
        }
        if let Some(prev_diag) = s.previous_pdf_diagnostics.take() {
            s.pdf_diagnostics = prev_diag;
        }
        if let Some(prev_model) = s.previous_experion_model.take() {
            s.experion_model = prev_model;
        } else {
            s.experion_model = None;
        }
        if let Some(prev_src) = s.previous_source_path.take() {
            s.last_source_path = prev_src;
        }
        if let Some(prev_db) = s.previous_tag_db.take() {
            if prev_db.records != s.tag_db.records {
                if let Err(err) = persist_tag_db(&prev_db, &s.tag_db_path) {
                    s.log(format!(
                        "ATENÇÃO: falha ao reverter base de tags em disco durante Undo: {err}"
                    ));
                } else {
                    s.tag_db = prev_db;
                }
            }
        }
        s.last_auto_assign = None;
        s.mark_dirty_and_autosave();
        s.log("Última alteração de projeto desfeita.");
    }
    Ok(s.snapshot())
}

#[tauri::command]
async fn run_auto_assign(state: tauri::State<'_, ManagedState>) -> Result<AppSnapshot, String> {
    let mut s = state.0.write().await;
    if s.project.instruments.is_empty() {
        return Err("Nenhum instrumento carregado no projeto atual.".into());
    }
    s.push_undo_snapshot();
    let options = s.auto_assign_options();
    let (assigned, report) =
        domain::auto_assign_hmi_and_units(&s.project, &s.tag_db, &s.registry, &s.catalog, &options);
    s.log(format!(
        "Atribuição automática aplicada: {}/{} funções HMI, {}/{} unidades (Base: {} · Registro: {} · ISA-5.1: {}).",
        report.functions_assigned,
        report.total,
        report.units_assigned,
        report.total,
        report.from_tag_db,
        report.from_registry,
        report.from_isa_heuristic
    ));
    s.project = assigned;
    s.project.review_initialized = true;
    s.invalidate_topology_confirmation("Atribuição automática alterou os tags do projeto");
    s.last_auto_assign = Some(report);
    s.mark_dirty_and_autosave();
    Ok(s.snapshot())
}

#[tauri::command]
async fn run_registry_mapping(
    state: tauri::State<'_, ManagedState>,
) -> Result<AppSnapshot, String> {
    let mut s = state.0.write().await;
    s.push_undo_snapshot();
    s.project = domain::enrich(&s.project, &s.registry, s.expand_registry_multiple);
    s.project.review_initialized = true;
    s.invalidate_topology_confirmation("Mapeamento do Registro HMI alterou os tags do projeto");
    s.mark_dirty_and_autosave();
    s.log("Mapeamento do Registro HMI aplicado ao projeto.");
    Ok(s.snapshot())
}

pub(crate) fn apply_instrument_update(
    project: &mut Project,
    catalog: &Catalog,
    input: &UpdateInstrumentInput,
) -> Result<(String, ReviewDecision), String> {
    let Some(inst) = project.instruments.get_mut(input.index) else {
        return Err("Instrumento não encontrado.".into());
    };
    let next_fn = input.function.trim().to_string();
    let next_unit_raw = input.unit.trim().to_string();
    let next_unit = if next_unit_raw.is_empty() {
        String::new()
    } else {
        catalog.normalize(&next_unit_raw).unwrap_or(next_unit_raw)
    };
    let next_desc = input.description.trim().to_string();
    let next_alarms = if input.update_alarms {
        let parsed = AlarmLimits {
            ll: AlarmLimit::parse_cell(&input.alarm_ll)?,
            l: AlarmLimit::parse_cell(&input.alarm_l)?,
            h: AlarmLimit::parse_cell(&input.alarm_h)?,
            hh: AlarmLimit::parse_cell(&input.alarm_hh)?,
        };
        if parsed.has_any() {
            pid_tags::validate_alarm_consistency(&parsed).map_err(|e| e.to_string())?;
            Some(parsed)
        } else {
            None
        }
    } else {
        inst.alarms.clone()
    };
    let normalized_input_safety = input.safety.as_ref().map(|next_s| {
        let mut s_norm = next_s.clone();
        if s_norm.confirmation == pid_pipeline::SafetyConfirmation::Confirmed
            && s_norm.functions.is_empty()
        {
            if let Some(sf) = s_norm
                .suggested_function
                .take()
                .or(inst.safety.suggested_function)
            {
                if sf != pid_pipeline::SafetyFunction::Unknown && !s_norm.functions.contains(&sf) {
                    s_norm.functions.push(sf);
                }
            }
        }
        s_norm
    });
    let safety_changed = normalized_input_safety
        .as_ref()
        .is_some_and(|next_s| *next_s != inst.safety);
    let attach_changed = input
        .attached_to
        .as_ref()
        .is_some_and(|next_a| *next_a != inst.attached_to);
    let changed_assignment = inst.function != next_fn
        || inst.unit != next_unit
        || inst.alarms != next_alarms
        || safety_changed
        || attach_changed;
    inst.function = next_fn;
    inst.unit = next_unit;
    inst.description = next_desc;
    inst.alarms = next_alarms;
    if let Some(next_safety) = normalized_input_safety {
        inst.safety = next_safety;
    }
    if let Some(next_attached) = &input.attached_to {
        inst.attached_to = next_attached.clone();
    }
    inst.decision = input.decision;
    if changed_assignment {
        inst.assignment_source = "manual".into();
    }
    let res = (inst.tag.clone(), inst.decision);
    project.review_initialized = true;
    Ok(res)
}

pub(crate) fn apply_bulk_decision(
    project: &mut Project,
    indices: &[usize],
    decision: impl Into<ReviewDecision>,
) -> (usize, ReviewDecision) {
    let normalized = decision.into();
    let mut count = 0usize;
    for &idx in indices {
        if let Some(inst) = project.instruments.get_mut(idx) {
            inst.decision = normalized;
            count += 1;
        }
    }
    if count > 0 {
        project.review_initialized = true;
    }
    (count, normalized)
}

pub(crate) fn apply_bulk_safety(
    project: &mut Project,
    indices: &[usize],
    safety: &pid_pipeline::SafetyClassification,
) -> usize {
    let mut count = 0usize;
    for &idx in indices {
        if let Some(inst) = project.instruments.get_mut(idx) {
            let mut next_s = safety.clone();
            if next_s.confirmation == pid_pipeline::SafetyConfirmation::Confirmed
                && next_s.functions.is_empty()
            {
                if let Some(sf) = next_s
                    .suggested_function
                    .take()
                    .or(inst.safety.suggested_function)
                {
                    if sf != pid_pipeline::SafetyFunction::Unknown
                        && !next_s.functions.contains(&sf)
                    {
                        next_s.functions.push(sf);
                    }
                }
            }
            inst.safety = next_s;
            inst.assignment_source = "manual".into();
            count += 1;
        }
    }
    if count > 0 {
        project.review_initialized = true;
    }
    count
}

#[tauri::command]
async fn update_instrument(
    input: UpdateInstrumentInput,
    state: tauri::State<'_, ManagedState>,
) -> Result<AppSnapshot, String> {
    let mut s = state.0.write().await;
    let catalog = s.catalog.clone();
    let mut candidate = s.project.clone();
    let (tag, dec) = apply_instrument_update(&mut candidate, &catalog, &input)?;
    s.push_undo_snapshot();
    s.project = candidate;
    s.invalidate_topology_confirmation(&format!("Tag {tag} editado na revisão"));
    s.mark_dirty_and_autosave();
    s.log(format!("Instrumento {tag} atualizado ({dec})."));
    Ok(s.snapshot())
}

#[tauri::command]
async fn add_instrument(
    input: AddInstrumentInput,
    state: tauri::State<'_, ManagedState>,
) -> Result<AppSnapshot, String> {
    let tag = pid_pipeline::normalize_tag_canonical(&input.tag);
    if tag.is_empty() {
        return Err("Informe um tag válido (ex.: PI-101, P-101A, XV-102).".into());
    }
    let mut s = state.0.write().await;
    s.push_undo_snapshot();
    let catalog = s.catalog.clone();
    let raw_unit = input.unit.trim().to_string();
    let unit = if raw_unit.is_empty() {
        domain::infer_isa_default_unit(&tag, &catalog).unwrap_or_default()
    } else {
        catalog.normalize(&raw_unit).unwrap_or(raw_unit)
    };
    let function = if input.function.trim().is_empty() {
        domain::infer_isa_hmi_function(&tag).unwrap_or_default()
    } else {
        input.function.trim().to_string()
    };
    let layer = if input.layer.trim().is_empty() {
        "MANUAL".to_string()
    } else {
        input.layer.trim().to_string()
    };
    let idx = s.project.instruments.len();
    if s.project.name.trim().is_empty() {
        s.project.name = "PROCESS HMI SCREEN".to_string();
    }
    s.project.instruments.push(domain::Instrument {
        tag: tag.clone(),
        function,
        unit,
        description: input.description.trim().to_string(),
        alarms: None,
        assignment_source: "manual".to_string(),
        decision: ReviewDecision::Accepted,
        layer,
        handle: format!("MAN-{idx}"),
        x: None,
        y: None,
        pdf_sources: Vec::new(),
        safety: input.safety.unwrap_or_default(),
        attached_to: input.attached_to.unwrap_or_default(),
    });
    s.project.review_initialized = true;
    s.invalidate_topology_confirmation(&format!("Tag manual {tag} adicionado"));
    s.mark_dirty_and_autosave();
    s.log(format!("Tag {tag} adicionado manualmente ao projeto."));
    Ok(s.snapshot())
}

#[tauri::command]
async fn bulk_set_decision(
    indices: Vec<usize>,
    decision: ReviewDecision,
    state: tauri::State<'_, ManagedState>,
) -> Result<AppSnapshot, String> {
    let mut s = state.0.write().await;
    if !indices.is_empty() {
        s.push_undo_snapshot();
    }
    let (count, normalized) = apply_bulk_decision(&mut s.project, &indices, decision);
    if count > 0 {
        s.invalidate_topology_confirmation("Decisão em lote alterou escopo do projeto");
        s.mark_dirty_and_autosave();
    }
    s.log(format!(
        "Decisão em lote aplicada: {count} tag(s) marcados como '{normalized}'."
    ));
    Ok(s.snapshot())
}

#[tauri::command]
async fn bulk_set_safety(
    indices: Vec<usize>,
    safety: pid_pipeline::SafetyClassification,
    state: tauri::State<'_, ManagedState>,
) -> Result<AppSnapshot, String> {
    let mut s = state.0.write().await;
    if !indices.is_empty() {
        s.push_undo_snapshot();
    }
    let count = apply_bulk_safety(&mut s.project, &indices, &safety);
    if count > 0 {
        s.invalidate_topology_confirmation("Classificação de segurança alterada em lote");
        s.mark_dirty_and_autosave();
    }
    s.log(format!(
        "Classificação de segurança aplicada em lote a {count} tag(s) ({:?}).",
        safety.confirmation
    ));
    Ok(s.snapshot())
}

/// Sincroniza os vínculos hidráulicos (`attached_to`) materializados no `HmiModel` de volta
/// para `project.instruments` quando o instrumento ainda estiver `Unassigned`, evitando que
/// renderizações posteriores (ou merges de OCR) sobrescrevam as conexões de processo para
/// `Unassigned` e movam os instrumentos para a zona auxiliar sem ligação à linha.
fn sync_materialized_attachments_to_project(project: &mut Project, model: &pid_pipeline::HmiModel) {
    let by_tag: std::collections::HashMap<String, pid_pipeline::AttachmentRef> = model
        .instruments
        .iter()
        .filter(|n| !matches!(n.attached_to, pid_pipeline::AttachmentRef::Unassigned))
        .map(|n| {
            (
                pid_pipeline::normalize_tag_canonical(&n.tag),
                n.attached_to.clone(),
            )
        })
        .collect();
    if by_tag.is_empty() {
        return;
    }
    for inst in &mut project.instruments {
        if matches!(inst.attached_to, pid_pipeline::AttachmentRef::Unassigned) {
            let key = pid_pipeline::normalize_tag_canonical(&inst.tag);
            if let Some(att) = by_tag.get(&key) {
                inst.attached_to = att.clone();
            }
        }
    }
}

fn confirm_topology_inner(state: &mut BackendState, note: Option<String>) -> Result<(), String> {
    if state.experion_model.is_none() && state.project.instruments.is_empty() {
        return Err("Nenhum modelo ou tag carregado para confirmar topologia.".into());
    }
    state.push_undo_snapshot();
    if state.experion_model.is_none() {
        let materialized = export::project_to_hmi_model(&state.project, false, None);
        sync_materialized_attachments_to_project(&mut state.project, &materialized);
        state.experion_model = Some(materialized);
    } else if let Some(ref model) = state.experion_model {
        sync_materialized_attachments_to_project(&mut state.project, model);
    }
    if let Some(ref mut model) = state.experion_model {
        model.confirm_topology(note);
    }
    state.mark_dirty_and_autosave();
    state.log("Topologia confirmada explicitamente pelo revisor de engenharia.");
    Ok(())
}

#[tauri::command]
async fn confirm_topology(
    note: Option<String>,
    state: tauri::State<'_, ManagedState>,
) -> Result<AppSnapshot, String> {
    let mut s = state.0.write().await;
    confirm_topology_inner(&mut s, note)?;
    Ok(s.snapshot())
}

fn confirm_pending_safety_suggestions_inner(
    state: &mut BackendState,
    note: Option<String>,
) -> usize {
    let has_pending = state.project.instruments.iter().any(|inst| {
        inst.decision != ReviewDecision::Rejected
            && inst.safety.confirmation == pid_pipeline::SafetyConfirmation::SuggestedPending
            && inst.safety.suggested_function.is_some()
    });
    if !has_pending {
        return 0;
    }
    state.push_undo_snapshot();
    let mut confirmed_count = 0usize;
    for inst in &mut state.project.instruments {
        if inst.decision == ReviewDecision::Rejected {
            continue;
        }
        if inst.safety.confirmation == pid_pipeline::SafetyConfirmation::SuggestedPending
            && inst.safety.suggested_function.is_some()
        {
            inst.safety.confirm_suggestion(note.clone());
            inst.assignment_source = "manual".into();
            confirmed_count += 1;
        }
    }
    if confirmed_count > 0 {
        state.project.review_initialized = true;
        if let Some(prev_model) = state.experion_model.take() {
            sync_materialized_attachments_to_project(&mut state.project, &prev_model);
            let was_topo_confirmed =
                prev_model.topology_confidence == pid_pipeline::TopologyConfidence::Confirmed;
            let prev_reviewer = prev_model.topology_verification.reviewed_by.clone();
            let mut next_model =
                export::project_to_hmi_model(&state.project, false, Some(&prev_model));
            if was_topo_confirmed {
                next_model.confirm_topology(prev_reviewer);
            }
            state.experion_model = Some(next_model);
        }
        state.mark_dirty_and_autosave();
        state.log(format!(
            "Classificação de segurança PSD/ESD/F&G confirmada manualmente em {confirmed_count} tag(s)."
        ));
    }
    confirmed_count
}

#[tauri::command]
async fn confirm_pending_safety_suggestions(
    note: Option<String>,
    state: tauri::State<'_, ManagedState>,
) -> Result<AppSnapshot, String> {
    let mut s = state.0.write().await;
    confirm_pending_safety_suggestions_inner(&mut s, note);
    Ok(s.snapshot())
}

async fn load_registry_from_path_inner(
    path: PathBuf,
    state: &tauri::State<'_, ManagedState>,
) -> Result<AppSnapshot, String> {
    validate_local_import_path(&path)?;
    let catalog = state.0.read().await.catalog.clone();
    let rows = tokio::task::spawn_blocking(move || {
        let meta = std::fs::metadata(&path).map_err(|e| e.to_string())?;
        if meta.len() > domain::DEFAULT_MAX_TEXT_BYTES {
            return Err("Arquivo CSV do registro excede o limite de 16 MB.".into());
        }
        let source = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
        domain::registry(&source, &catalog)
    })
    .await
    .map_err(|e| format!("Registry worker failed: {e}"))??;
    let count = rows.len();
    let mut s = state.0.write().await;
    s.registry = rows;
    s.mark_dirty_and_autosave();
    s.log(format!("Registro HMI CSV carregado ({count} linhas)."));
    Ok(s.snapshot())
}

#[tauri::command]
async fn pick_and_load_registry(
    state: tauri::State<'_, ManagedState>,
) -> Result<Option<AppSnapshot>, String> {
    let Some(file) = rfd::AsyncFileDialog::new()
        .add_filter("CSV", &["csv"])
        .pick_file()
        .await
    else {
        return Ok(None);
    };
    let snap = load_registry_from_path_inner(file.path().to_path_buf(), &state).await?;
    Ok(Some(snap))
}

async fn load_units_from_path_inner(
    path: PathBuf,
    state: &tauri::State<'_, ManagedState>,
) -> Result<AppSnapshot, String> {
    validate_local_import_path(&path)?;
    let catalog = tokio::task::spawn_blocking(move || {
        let meta = std::fs::metadata(&path).map_err(|e| e.to_string())?;
        if meta.len() > domain::DEFAULT_MAX_TEXT_BYTES {
            return Err("Arquivo JSON do catálogo excede o limite de 16 MB.".into());
        }
        let source = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
        domain::parse_units_catalog(&source)
    })
    .await
    .map_err(|e| format!("Units worker failed: {e}"))??;
    let count = catalog.units.len();
    let mut s = state.0.write().await;
    s.catalog = catalog;
    s.mark_dirty_and_autosave();
    s.log(format!(
        "Catálogo de unidades substituído ({count} unidades canônicas)."
    ));
    Ok(s.snapshot())
}

#[tauri::command]
async fn pick_and_load_units(
    state: tauri::State<'_, ManagedState>,
) -> Result<Option<AppSnapshot>, String> {
    let Some(file) = rfd::AsyncFileDialog::new()
        .add_filter("JSON", &["json"])
        .pick_file()
        .await
    else {
        return Ok(None);
    };
    let snap = load_units_from_path_inner(file.path().to_path_buf(), &state).await?;
    Ok(Some(snap))
}

#[tauri::command]
async fn export_project(
    target: ExportTarget,
    accepted_only: bool,
    state: tauri::State<'_, ManagedState>,
) -> Result<Option<String>, String> {
    let (project, experion_model) = {
        let s = state.0.read().await;
        (s.project.clone(), s.experion_model.clone())
    };
    let result = export::export_via_dialog(project, target, accepted_only, experion_model).await?;
    if let Some(summary) = &result {
        let mut s = state.0.write().await;
        if let Err(err) = s.mark_clean_and_save() {
            s.has_unsaved_changes = true;
            s.log(format!(
                "ATENÇÃO: exportação concluída, mas houve falha ao salvar sessão automaticamente: {err}"
            ));
        }
        s.log(format!("Exportado: {summary}"));
    }
    Ok(result)
}

#[tauri::command]
async fn render_experion_4k_preview(
    accepted_only: bool,
    state: tauri::State<'_, ManagedState>,
) -> Result<ExperionPreviewDto, String> {
    let (project, cached_model) = {
        let s = state.0.read().await;
        (s.project.clone(), s.experion_model.clone())
    };
    if cached_model.is_none() && project.instruments.is_empty() {
        return Err(
            "Nenhum P&ID carregado. Importe um arquivo ou clique em 'Carregar Demo (P-101A)'."
                .into(),
        );
    }

    tokio::task::spawn_blocking(move || {
        let model = export::project_to_hmi_model(&project, accepted_only, cached_model.as_ref());
        let (plan, layout_audit, rendered) =
            pid_pipeline::render_model_preview_sync(&model).map_err(|e| e.to_string())?;
        let qa_report =
            pid_pipeline::validate_export_pre_write(&model, &plan, &layout_audit, &rendered);
        Ok::<ExperionPreviewDto, String>(ExperionPreviewDto {
            svg: rendered.svg,
            layout_audit,
            overlay_manifest: rendered.overlay_manifest,
            qa_report,
        })
    })
    .await
    .map_err(|e| format!("Experion 4K preview worker failed: {e}"))?
}

fn alarm_limits_from_codes(codes: &[String]) -> Option<AlarmLimits> {
    let mut limits = AlarmLimits::default();
    let mut any = false;
    for raw in codes {
        let up = raw.trim().to_ascii_uppercase();
        if up.ends_with("HH") || up == "HH" {
            limits.hh = Some(AlarmLimit::Configured);
            any = true;
        } else if up.ends_with("LL") || up == "LL" {
            limits.ll = Some(AlarmLimit::Configured);
            any = true;
        } else if up.ends_with('H') || up == "H" {
            limits.h = Some(AlarmLimit::Configured);
            any = true;
        } else if up.ends_with('L') || up == "L" {
            limits.l = Some(AlarmLimit::Configured);
            any = true;
        }
    }
    any.then_some(limits)
}

#[tauri::command]
async fn load_sample_process_demo(
    state: tauri::State<'_, ManagedState>,
) -> Result<AppSnapshot, String> {
    let model = pid_pipeline::sample_process_pump_model();
    Ok(load_hmi_model_into_state(model, "demo_fixture", &state).await)
}

pub(crate) const MAX_TAGS_PER_GENERATED_SCREEN: usize = 200;

/// Validates whether a VLM extraction request is permitted under the explicit consent
/// and endpoint security policy (`SEG-02`, `SEG-03`, `SEG-04`, `AUD-H12` Ollama localhost).
pub(crate) fn validate_vlm_export_request(
    vlm_config: Option<&pid_pipeline::VlmConfig>,
    vlm_consent_acknowledged: bool,
) -> Result<bool, String> {
    let Some(cfg) = vlm_config else {
        return Ok(false);
    };
    let endpoint = cfg.endpoint_url.trim();
    if endpoint.is_empty() {
        return Ok(false);
    }
    let is_loopback = tauri::Url::parse(endpoint).ok().is_some_and(|u| {
        matches!(u.scheme(), "http" | "https")
            && matches!(u.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))
    });
    let wants_vlm = !cfg.api_key.trim().is_empty() || is_loopback;
    if !wants_vlm {
        return Ok(false);
    }
    if !vlm_consent_acknowledged {
        return Err(
            "Consentimento explícito necessário antes de transmitir imagens do P&ID ao endpoint VLM."
                .into(),
        );
    }
    pid_pipeline::validate_vlm_endpoint(endpoint).map_err(|e| e.to_string())?;
    Ok(true)
}

/// Formats the user-facing summary for an Experion 4K ZIP export, explicitly surfacing
/// residual overlaps, partial tile failures, entity conflicts, and unverified/inferred topology.
pub(crate) fn format_pipeline_export_summary(
    file_name: &str,
    output: &pid_pipeline::PipelineRunOutput,
) -> String {
    let mut warnings = Vec::new();
    let overlaps = output.layout_audit.residual_overlaps.len();
    if overlaps > 0 {
        warnings.push(format!("{overlaps} colisão(ões) residual(is)"));
    }
    if !output.extraction_audit.failed_tiles.is_empty() {
        warnings.push(format!(
            "extração parcial ({}/{} tiles falharam)",
            output.extraction_audit.failed_tiles.len(),
            output.extraction_audit.tiles_expected
        ));
    }
    if !output.extraction_audit.entity_conflicts.is_empty() {
        warnings.push(format!(
            "{} conflito(s) de entidade",
            output.extraction_audit.entity_conflicts.len()
        ));
    }
    if output.model.topology_confidence != pid_pipeline::TopologyConfidence::Confirmed {
        let label = match output.model.topology_confidence {
            pid_pipeline::TopologyConfidence::Unverified => "topologia não verificada",
            pid_pipeline::TopologyConfidence::Partial => "topologia parcial",
            pid_pipeline::TopologyConfidence::Inferred => "topologia inferida (offline)",
            pid_pipeline::TopologyConfidence::Confirmed => "confirmada",
        };
        warnings.push(label.to_string());
    }
    if !output.qa_report.warnings.is_empty() {
        warnings.push(format!(
            "{} aviso(s) QA não bloqueante(s)",
            output.qa_report.warnings.len()
        ));
    }
    let warn_prefix = if warnings.is_empty() {
        String::new()
    } else {
        format!("ATENÇÃO [{}] · ", warnings.join("; "))
    };
    format!(
        "{warn_prefix}{file_name} ({} overlays PI Vision · {overlaps} colisões residuais · SVG 4K + PNG/JPG 3840×2160 & 3072×1806 + JSON)",
        output.overlay_manifest.overlays.len()
    )
}

/// Builds a normalized screen project from `tag_db` using the default unit catalog (test wrapper).
#[cfg(test)]
pub(crate) fn build_screen_from_tag_db(
    tag_db: &TagDatabase,
    tags: &[String],
) -> Result<(Project, usize, usize), String> {
    build_screen_from_tag_db_with_catalog(tag_db, tags, &Catalog::default())
}

/// Builds a normalized screen project from `tag_db` using the active session catalog (`AUD-M04`),
/// filtering to `TagStatus::Active` when `tags` is empty and reporting whether the 200-tag cap truncated results (`IMP-15`).
pub(crate) fn build_screen_from_tag_db_with_catalog(
    tag_db: &TagDatabase,
    tags: &[String],
    catalog: &Catalog,
) -> Result<(Project, usize, usize), String> {
    let all_candidates: Vec<&TagRecord> = if tags.is_empty() {
        tag_db
            .iter()
            .filter(|r| r.status == TagStatus::Active)
            .collect()
    } else {
        tags.iter().filter_map(|t| tag_db.get(t)).collect()
    };
    let total_eligible = all_candidates.len();
    if total_eligible == 0 {
        return Err("Nenhum tag ativo/selecionado disponível na base para gerar a tela.".into());
    }
    let capped: Vec<&TagRecord> = all_candidates
        .into_iter()
        .take(MAX_TAGS_PER_GENERATED_SCREEN)
        .collect();
    let count = capped.len();
    let omitted = total_eligible.saturating_sub(count);
    let proj = domain::project_from_tag_records_with_catalog(
        "Tela Normalizada (Base de Tags)",
        &capped,
        catalog,
    );
    Ok((proj, count, omitted))
}

/// Executa extração opcional via VLM na Etapa 1 (Importação), ANTES da Etapa 2 (Revisão),
/// preservando Undo e o backdrop original para que toda edição humana subsequente seja respeitada
/// na exportação final (`AUD-C09`).
#[tauri::command]
async fn run_vlm_extraction_on_source(
    app: tauri::AppHandle,
    vlm_config: pid_pipeline::VlmConfig,
    vlm_consent_acknowledged: bool,
    pdfium_dir: Option<String>,
    state: tauri::State<'_, ManagedState>,
) -> Result<SmartImportResult, String> {
    let wants_vlm = validate_vlm_export_request(Some(&vlm_config), vlm_consent_acknowledged)?;
    if !wants_vlm {
        return Err(
            "Informe a URL do endpoint VLM (e API key para endpoints remotos) antes de executar a extração."
                .into(),
        );
    }

    let cleaned_pdfium_dir = pdfium_dir
        .map(|d| d.trim().to_string())
        .filter(|d| !d.is_empty())
        .or_else(|| {
            std::env::var("PID2HMI_PDFIUM_DIR")
                .ok()
                .map(|d| d.trim().to_string())
                .filter(|d| !d.is_empty())
        });
    if let Some(ref dir_str) = cleaned_pdfium_dir {
        let dir_path = PathBuf::from(dir_str);
        if domain::is_unc_or_device_path(&dir_path) {
            return Err(
                "Caminhos UNC (\\\\servidor\\...) ou de dispositivo são bloqueados para pdfium_dir por segurança."
                    .into(),
            );
        }
        let has_pin = std::env::var("PID2HMI_PDFIUM_SHA256")
            .ok()
            .is_some_and(|v| !v.trim().is_empty());
        if !has_pin {
            return Err(
                "Diretório customizado de PDFium exige PID2HMI_PDFIUM_SHA256 definido (verificação SHA-256 obrigatória). Para uso automático sem pin, coloque pdfium.dll ao lado de PID2HMI.exe."
                    .into(),
            );
        }
    }

    let (source_path, fallback_title, start_rev) = {
        let s = state.0.read().await;
        let Some(src) = s.last_source_path.clone() else {
            return Err(
                "Importe primeiro um P&ID em PDF ou imagem antes de executar a extração VLM."
                    .into(),
            );
        };
        if !src.is_file() {
            return Err(format!(
                "Arquivo de origem '{}' não encontrado em disco.",
                src.display()
            ));
        }
        let ext = src
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase)
            .unwrap_or_default();
        if !matches!(
            ext.as_str(),
            "pdf" | "png" | "jpg" | "jpeg" | "tif" | "tiff" | "bmp" | "webp"
        ) {
            return Err(format!(
                "Extração VLM suporta apenas PDF ou imagem raster (arquivo atual: '.{ext}')."
            ));
        }
        let title = if s.project.name.trim().is_empty() {
            src.file_stem()
                .and_then(|n| n.to_str())
                .unwrap_or("PROCESS HMI")
                .to_string()
        } else {
            s.project.name.clone()
        };
        (src, title, s.source_revision)
    };

    let _ = app.emit(
        "pid2hmi://pipeline-progress",
        &pid_pipeline::PipelineProgress {
            stage: pid_pipeline::PipelineStage::Ingest,
            percent: 15,
            message: "Renderizando tiles de alta resolução do P&ID para extração VLM...".into(),
        },
    );

    let ingest_cfg = pid_pipeline::IngestConfig {
        pdfium_dir: cleaned_pdfium_dir.map(PathBuf::from),
        ..pid_pipeline::IngestConfig::default()
    };
    let ingest = tokio::task::spawn_blocking(move || {
        pid_pipeline::ingest_pid_file(&source_path, &ingest_cfg)
    })
    .await
    .map_err(|e| format!("VLM ingest worker failed: {e}"))?
    .map_err(|e| format!("Falha ao preparar tiles do P&ID para VLM: {e}"))?;

    let _ = app.emit(
        "pid2hmi://pipeline-progress",
        &pid_pipeline::PipelineProgress {
            stage: pid_pipeline::PipelineStage::Extract,
            percent: 55,
            message: format!(
                "Executando extração VLM em {} tile(s)...",
                ingest.tiles.len()
            ),
        },
    );

    let (vlm_model, audit) =
        pid_pipeline::extract_from_ingest_with_vlm(&ingest, &vlm_config, &fallback_title)
            .await
            .map_err(|e| format!("Extração VLM falhou: {e}"))?;

    let _ = app.emit(
        "pid2hmi://pipeline-progress",
        &pid_pipeline::PipelineProgress {
            stage: pid_pipeline::PipelineStage::Extract,
            percent: 100,
            message: "Extração VLM concluída. Revise tags e topologia na Etapa 2.".into(),
        },
    );

    let mut s = state.0.write().await;
    if s.source_revision != start_rev {
        return Err(
            "O arquivo de origem ou sessão mudou enquanto a extração VLM estava em andamento; resultado descartado para proteger o projeto ativo."
                .into(),
        );
    }
    s.push_undo_snapshot();
    let vlm_project = project_from_hmi_model(&vlm_model, "vlm_extraction", &s.catalog);
    let total_tags = vlm_project.instruments.len();
    s.project = vlm_project;
    s.experion_model = Some(vlm_model);
    s.source_revision = s.source_revision.saturating_add(1);
    s.last_auto_assign = None;
    s.session_restored = false;
    s.mark_dirty_and_autosave();

    let failed = audit.failed_tiles.len();
    let conflicts = audit.entity_conflicts.len();
    let summary_pt = if failed > 0 || conflicts > 0 {
        format!(
            "ATENÇÃO: Extração VLM concluída ({total_tags} itens · {failed} tile(s) com falha · {conflicts} conflito(s)). Revise na Etapa 2 antes de exportar."
        )
    } else {
        format!(
            "Extração VLM concluída ({total_tags} itens extraídos). Prossiga para a Etapa 2 (Revisar)."
        )
    };
    let summary_en = if failed > 0 || conflicts > 0 {
        format!(
            "WARNING: VLM extraction completed ({total_tags} items · {failed} failed tile(s) · {conflicts} conflict(s)). Review in Step 2 before exporting."
        )
    } else {
        format!(
            "VLM extraction completed ({total_tags} items extracted). Proceed to Step 2 (Review)."
        )
    };
    s.log(summary_pt.clone());
    let snap = s.snapshot();
    Ok(SmartImportResult::ProjectLoaded {
        snapshot: snap,
        summary_pt,
        summary_en,
    })
}

/// Exporta o pacote completo AVEVA PI Vision + Experion 4K ZIP SEMPRE a partir do projeto revisado
/// pelo usuário (`AUD-C09`), validando o QA Gate bloqueante ANTES de abrir o diálogo Salvar (`AUD-H20`).
#[tauri::command]
async fn export_experion_pipeline_zip(
    app: tauri::AppHandle,
    accepted_only: bool,
    state: tauri::State<'_, ManagedState>,
) -> Result<Option<String>, String> {
    let (project, cached_model) = {
        let s = state.0.read().await;
        (s.project.clone(), s.experion_model.clone())
    };

    let has_scoped = project
        .instruments
        .iter()
        .any(|i| export::is_instrument_in_export_scope(i, accepted_only));
    let model = export::project_to_hmi_model(&project, accepted_only, cached_model.as_ref());
    if !has_scoped
        && model.instruments.is_empty()
        && model.valves.is_empty()
        && model.equipment.is_empty()
    {
        return Err(
            "Nenhum instrumento pronto para exportar. Importe um P&ID (ou carregue a demo P-101A) antes de gerar o pacote AVEVA PI Vision."
                .into(),
        );
    }

    let safe_stem = export::resolve_export_stem(&project, &model);
    let default_zip = format!("{safe_stem}_Experion_PIVision_Bundle.zip");

    let app_for_events = app.clone();
    let progress_cb = move |p: pid_pipeline::PipelineProgress| {
        let _ = app_for_events.emit("pid2hmi://pipeline-progress", &p);
    };

    // Gera e executa QA Gate bloqueante ANTES de abrir o diálogo Salvar do SO (`AUD-H20`).
    let output = pid_pipeline::run_pipeline_from_model(model, safe_stem, progress_cb)
        .await
        .map_err(|e| e.to_string())?;

    let Some(file) = rfd::AsyncFileDialog::new()
        .set_file_name(&default_zip)
        .add_filter("Experion 4K + PI Vision ZIP", &["zip"])
        .save_file()
        .await
    else {
        return Ok(None);
    };

    let dest_path = file.path().to_path_buf();
    let file_name = file.file_name();
    let zip_bytes = output.bundle.zip_bytes.clone();
    tokio::task::spawn_blocking(move || pid_pipeline::write_file_atomic(&dest_path, &zip_bytes))
        .await
        .map_err(|e| format!("Atomic write worker failed: {e}"))?
        .map_err(|e| format!("Falha ao gravar pacote ZIP: {e}"))?;

    let summary = format_pipeline_export_summary(&file_name, &output);
    {
        let mut s = state.0.write().await;
        if let Err(err) = s.mark_clean_and_save() {
            s.has_unsaved_changes = true;
            s.log(format!(
                "ATENÇÃO: pacote Experion 4K exportado, mas houve falha ao salvar sessão automaticamente: {err}"
            ));
        }
        s.log(format!("Pipeline Experion 4K exportado: {summary}"));
    }
    Ok(Some(summary))
}

// --- Tag Database (.xlsx) Commands ---

#[tauri::command]
async fn pick_and_import_xlsx_smart(
    force_manual_mapping: bool,
    state: tauri::State<'_, ManagedState>,
) -> Result<Option<SmartImportResult>, String> {
    let Some(file) = rfd::AsyncFileDialog::new()
        .add_filter("Planilha Excel (.xlsx)", &["xlsx"])
        .pick_file()
        .await
    else {
        return Ok(None);
    };
    let result =
        import_xlsx_smart_inner(file.path().to_path_buf(), force_manual_mapping, &state).await?;
    Ok(Some(result))
}

#[tauri::command]
async fn switch_xlsx_sheet(
    sheet_name: String,
    state: tauri::State<'_, ManagedState>,
) -> Result<XlsxInspectDto, String> {
    let (file_name, bytes) = {
        let s = state.0.read().await;
        let Some(pending) = &s.pending_xlsx else {
            return Err("Nenhuma planilha pendente carregada.".into());
        };
        (pending.file_name.clone(), Arc::clone(&pending.bytes))
    };
    let bytes_clone = Arc::clone(&bytes);
    let preview = tokio::task::spawn_blocking(move || {
        inspect_xlsx_bytes(&bytes_clone, Some(&sheet_name)).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("XLSX sheet worker failed: {e}"))??;

    Ok(XlsxInspectDto {
        file_name,
        preview: preview.into(),
    })
}

#[tauri::command]
async fn commit_xlsx_import(
    sheet_name: String,
    mapping: ColumnMapping,
    mode: ImportMode,
    state: tauri::State<'_, ManagedState>,
) -> Result<AppSnapshot, String> {
    let _tag_db_guard = state.1.lock().await;
    let (mut db, db_path, bytes, file_name) = {
        let s = state.0.read().await;
        let Some(pending) = &s.pending_xlsx else {
            return Err("Nenhuma planilha pendente para importar.".into());
        };
        (
            s.tag_db.clone(),
            s.tag_db_path.clone(),
            Arc::clone(&pending.bytes),
            pending.file_name.clone(),
        )
    };

    let (updated_db, report) = tokio::task::spawn_blocking(move || {
        let options = ImportOptions {
            sheet_name: Some(sheet_name),
            mapping: Some(mapping),
            mode,
            validation: ValidationConfig::default(),
            user: None,
        };
        let report =
            import_xlsx_bytes(&mut db, &bytes, &file_name, &options).map_err(|e| e.to_string())?;
        persist_tag_db(&db, &db_path)?;
        Ok::<_, String>((db, report))
    })
    .await
    .map_err(|e| format!("XLSX import worker failed: {e}"))??;

    let mut s = state.0.write().await;
    s.push_undo_snapshot_with_tag_db();
    s.tag_db = updated_db;
    s.pending_xlsx = None;
    if !s.project.instruments.is_empty() {
        let options = s.auto_assign_options();
        let (enriched, _) = domain::enrich_from_tag_database(&s.project, &s.tag_db, &s.catalog);
        let (assigned, auto_rep) = domain::auto_assign_hmi_and_units(
            &enriched,
            &s.tag_db,
            &s.registry,
            &s.catalog,
            &options,
        );
        s.project = assigned;
        s.project.review_initialized = true;
        s.last_auto_assign = Some(auto_rep);
        s.invalidate_topology_confirmation(
            "Planilha Excel importada e aplicada aos tags do projeto",
        );
        s.mark_dirty_and_autosave();
    }
    s.log(format!(
        "Base de tags atualizada: {} incluídos, {} atualizados, {} rejeitados.",
        report.inserted, report.updated, report.rejected
    ));
    s.last_import_report = Some(report.into());
    Ok(s.snapshot())
}

#[tauri::command]
async fn cancel_xlsx_import(state: tauri::State<'_, ManagedState>) -> Result<(), String> {
    state.0.write().await.pending_xlsx = None;
    Ok(())
}

fn persist_tag_db(db: &TagDatabase, db_path: &Path) -> Result<(), String> {
    save_database(db, db_path).map_err(|e| format!("Falha ao salvar base de tags em disco: {e}"))
}

fn apply_upsert_and_persist(
    db: &TagDatabase,
    db_path: &Path,
    original_tag: Option<&str>,
    rec: TagRecord,
) -> Result<TagDatabase, String> {
    let mut candidate = db.clone();
    if let Some(orig) = original_tag.filter(|o| *o != rec.tag) {
        let _ = candidate.remove(orig);
    }
    candidate.upsert_validated(rec);
    persist_tag_db(&candidate, db_path)?;
    Ok(candidate)
}

fn apply_delete_and_persist(
    db: &TagDatabase,
    db_path: &Path,
    tag: &str,
) -> Result<TagDatabase, String> {
    let mut candidate = db.clone();
    candidate.remove(tag).map_err(|e| e.to_string())?;
    persist_tag_db(&candidate, db_path)?;
    Ok(candidate)
}

#[tauri::command]
async fn upsert_tag_record(
    input: UpsertTagInput,
    state: tauri::State<'_, ManagedState>,
) -> Result<AppSnapshot, String> {
    let tag = input.tag.trim().to_string();
    if tag.is_empty() {
        return Err("O campo Tag é obrigatório.".into());
    }
    let alarms = AlarmLimits {
        ll: AlarmLimit::parse_cell(&input.ll)?,
        l: AlarmLimit::parse_cell(&input.l)?,
        h: AlarmLimit::parse_cell(&input.h)?,
        hh: AlarmLimit::parse_cell(&input.hh)?,
    };
    let mut extra = input.extra_columns;
    if let Some(ft) = input.function_tag {
        // Remove todas as chaves legadas de função HMI antes de gravar/limpar (`AUD-H23`).
        for legacy_key in [
            "Function Tag",
            "function_tag",
            "Function_Tag",
            "Função HMI",
            "Funcao HMI",
            "Funcao_HMI",
        ] {
            extra.remove(legacy_key);
        }
        let trimmed = ft.trim();
        if !trimmed.is_empty() {
            extra.insert("Function Tag".into(), trimmed.to_string());
        }
    }
    let mut rec = TagRecord::new(
        tag.clone(),
        input.description.trim(),
        input.engineering_unit.trim(),
        alarms,
        "manual",
        TagStatus::parse_str(&input.status),
    );
    rec.extra_columns = extra;
    validate_tag_record(&rec, &ValidationConfig::default()).map_err(|e| e.to_string())?;

    let _tag_db_guard = state.1.lock().await;
    let (db_snapshot, db_path) = {
        let s = state.0.read().await;
        (s.tag_db.clone(), s.tag_db_path.clone())
    };
    let orig = input.original_tag.clone();
    let updated_db = tokio::task::spawn_blocking(move || {
        apply_upsert_and_persist(&db_snapshot, &db_path, orig.as_deref(), rec)
    })
    .await
    .map_err(|e| format!("Falha na tarefa de persistência da base de tags: {e}"))??;

    let mut s = state.0.write().await;
    s.tag_db = updated_db;
    s.previous_tag_db = None;
    s.log(format!("Tag '{tag}' salvo na base de tags."));
    Ok(s.snapshot())
}

#[tauri::command]
async fn delete_tag_record(
    tag: String,
    state: tauri::State<'_, ManagedState>,
) -> Result<AppSnapshot, String> {
    let _tag_db_guard = state.1.lock().await;
    let (db_snapshot, db_path) = {
        let s = state.0.read().await;
        (s.tag_db.clone(), s.tag_db_path.clone())
    };
    let tag_clone = tag.clone();
    let updated_db = tokio::task::spawn_blocking(move || {
        apply_delete_and_persist(&db_snapshot, &db_path, &tag_clone)
    })
    .await
    .map_err(|e| format!("Falha na tarefa de persistência da base de tags: {e}"))??;

    let mut s = state.0.write().await;
    s.tag_db = updated_db;
    s.previous_tag_db = None;
    s.log(format!("Tag '{tag}' removido da base de tags."));
    Ok(s.snapshot())
}

#[tauri::command]
async fn export_tags_xlsx(state: tauri::State<'_, ManagedState>) -> Result<Option<String>, String> {
    let Some(file) = rfd::AsyncFileDialog::new()
        .set_file_name("pid2hmi_base_tags.xlsx")
        .add_filter("Planilha Excel (.xlsx)", &["xlsx"])
        .save_file()
        .await
    else {
        return Ok(None);
    };
    let db = state.0.read().await.tag_db.clone();
    let path = file.path().to_path_buf();
    let path_str = path.display().to_string();
    let count = db.len();
    tokio::task::spawn_blocking(move || export_xlsx(&db, &path).map_err(|e| e.to_string()))
        .await
        .map_err(|e| format!("Export XLSX worker failed: {e}"))??;
    state.0.write().await.log(format!(
        "Base de tags exportada ({count} tags) → {path_str}"
    ));
    Ok(Some(path_str))
}

#[tauri::command]
async fn download_tags_template() -> Result<Option<String>, String> {
    let Some(file) = rfd::AsyncFileDialog::new()
        .set_file_name("pid2hmi_modelo_tags.xlsx")
        .add_filter("Planilha Excel (.xlsx)", &["xlsx"])
        .save_file()
        .await
    else {
        return Ok(None);
    };
    let path = file.path().to_path_buf();
    let path_str = path.display().to_string();
    tokio::task::spawn_blocking(move || generate_template_xlsx(&path).map_err(|e| e.to_string()))
        .await
        .map_err(|e| format!("Template worker failed: {e}"))??;
    Ok(Some(path_str))
}

#[tauri::command]
async fn enrich_project_from_db(
    state: tauri::State<'_, ManagedState>,
) -> Result<AppSnapshot, String> {
    let mut s = state.0.write().await;
    if s.project.instruments.is_empty() {
        return Err("Importe um P&ID antes de enriquecer o projeto.".into());
    }
    s.push_undo_snapshot();
    let (enriched, matched) = domain::enrich_from_tag_database(&s.project, &s.tag_db, &s.catalog);
    s.project = enriched;
    s.project.review_initialized = true;
    s.invalidate_topology_confirmation("Projeto enriquecido a partir da Base de Tags");
    s.mark_dirty_and_autosave();
    s.log(format!(
        "Projeto enriquecido com a Base de Tags ({matched} tag(s) atualizados)."
    ));
    Ok(s.snapshot())
}

#[tauri::command]
async fn generate_screen_from_tags(
    tags: Vec<String>,
    state: tauri::State<'_, ManagedState>,
) -> Result<AppSnapshot, String> {
    let mut s = state.0.write().await;
    let (proj, count, omitted) =
        build_screen_from_tag_db_with_catalog(&s.tag_db, &tags, &s.catalog)?;
    if s.has_active_workspace() {
        s.push_undo_snapshot();
    }
    s.project = proj;
    s.experion_model = None;
    s.last_source_path = None;
    s.source_backdrop = Arc::new(SourceBackdrop::default());
    s.pdf_diagnostics = None;
    s.source_revision = s.source_revision.saturating_add(1);
    s.last_auto_assign = None;
    s.session_restored = false;
    s.mark_dirty_and_autosave();
    if omitted > 0 {
        s.log(format!(
            "ATENÇÃO: Tela normalizada gerada com limite de {MAX_TAGS_PER_GENERATED_SCREEN} tags ({count} incluídos, {omitted} omitido(s))."
        ));
    } else {
        s.log(format!(
            "Tela normalizada gerada a partir da Base de Tags ({count} instrumentos)."
        ));
    }
    Ok(s.snapshot())
}

#[derive(Debug, Clone, Deserialize)]
pub struct ExternalPdfWordInput {
    pub text: String,
    pub bbox: [f64; 4],
    #[serde(default)]
    pub rotated: Option<bool>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ExternalPdfPageInput {
    pub page: usize,
    pub width: f64,
    pub height: f64,
    pub words: Vec<ExternalPdfWordInput>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PdfAugmentResult {
    pub snapshot: AppSnapshot,
    pub added_tags: usize,
    pub total_tags: usize,
    pub source_words: usize,
    pub engine: String,
}

fn apply_augmented_project(
    state: &mut BackendState,
    incoming: Project,
    engine_label: &str,
    source_words: usize,
) -> PdfAugmentResult {
    let prev_name = state.project.name.clone();
    let mut candidate = state.project.clone();
    let (added, mutated) = pdf::merge_extracted_into_project(&mut candidate, incoming);
    let title_updated = candidate.name != prev_name;
    if title_updated {
        let cleaned = pid_pipeline::clean_pid_display_title(&candidate.name);
        if !cleaned.is_empty() {
            candidate.name = cleaned;
        }
    }
    if added > 0 || mutated || title_updated {
        state.push_undo_snapshot();
        state.project = candidate;
    }
    if added > 0 || mutated {
        // Recomputa vínculos hidráulicos/espaciais no próximo render Experion 4K para que
        // tags novos OU unidades/alarmes/segurança atualizados pelo OCR reflitam imediatamente (`AUD-H02`).
        if let Some(prev_model) = state.experion_model.take() {
            sync_materialized_attachments_to_project(&mut state.project, &prev_model);
        }
    }
    if added > 0 && state.auto_assign_on_import {
        let options = state.auto_assign_options();
        let (assigned, report) = domain::auto_assign_hmi_and_units(
            &state.project,
            &state.tag_db,
            &state.registry,
            &state.catalog,
            &options,
        );
        state.project = assigned;
        state.last_auto_assign = Some(report);
    }
    let total = state.project.instruments.len();
    if title_updated {
        state.log(format!(
            "{engine_label}: título extraído do selo do P&ID -> '{}'.",
            state.project.name
        ));
    }
    if added > 0 || mutated || title_updated {
        state.mark_dirty_and_autosave();
    }
    if added > 0 {
        state.log(format!(
            "{engine_label}: +{added} tag(s) recuperado(s) ({total} no total · {source_words} palavras analisadas)."
        ));
    } else if mutated {
        state.log(format!(
            "{engine_label}: unidades/alarmes/segurança enriquecidos em tags existentes ({source_words} palavras analisadas)."
        ));
    }
    PdfAugmentResult {
        snapshot: state.snapshot(),
        added_tags: added,
        total_tags: total,
        source_words,
        engine: engine_label.to_string(),
    }
}

/// Recebe palavras e anotações extraídas pelo `pdfjs-dist` (Form XObjects, CID/ToUnicode,
/// `/Rotate`, `/Annots` indiretos) e mescla novos tags no projeto PDF ativo sem recarregar o canvas.
/// Valida `expected_source_revision` para impedir corrupção cross-projeto (`AUD-C10`).
#[tauri::command]
async fn augment_pdf_from_words(
    pages: Vec<ExternalPdfPageInput>,
    source_label: Option<String>,
    expected_source_revision: Option<u64>,
    state: tauri::State<'_, ManagedState>,
) -> Result<PdfAugmentResult, String> {
    let label = source_label
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "PDF.js".to_string());
    let (project_name, catalog) = {
        let s = state.0.read().await;
        if let Some(expected) = expected_source_revision {
            if s.source_revision != expected {
                return Err(format!(
                    "stale_source_revision: revisão esperada {expected}, atual {}.",
                    s.source_revision
                ));
            }
        }
        let pname = if s.project.name.trim().is_empty() {
            "document.pdf".to_string()
        } else {
            s.project.name.clone()
        };
        (pname, s.catalog.clone())
    };
    const MAX_EXTERNAL_WORDS: usize = 50_000;
    let source_words: usize = pages.iter().map(|p| p.words.len()).sum();
    if source_words > MAX_EXTERNAL_WORDS {
        return Err(format!(
            "Limite máximo de {MAX_EXTERNAL_WORDS} palavras excedido em augment_pdf_from_words ({source_words})."
        ));
    }
    if source_words == 0 {
        let s = state.0.read().await;
        return Ok(PdfAugmentResult {
            total_tags: s.project.instruments.len(),
            snapshot: s.snapshot(),
            added_tags: 0,
            source_words: 0,
            engine: label,
        });
    }

    if pages.len() > ocr::MAX_OCR_PDF_PAGES {
        return Err(format!(
            "Limite máximo de {} páginas excedido em augment_pdf_from_words ({}).",
            ocr::MAX_OCR_PDF_PAGES,
            pages.len()
        ));
    }
    for p in &pages {
        if p.page < 1 || p.page > ocr::MAX_OCR_PDF_PAGES {
            return Err(format!(
                "Número de página inválido ({}): permitido entre 1 e {}.",
                p.page,
                ocr::MAX_OCR_PDF_PAGES
            ));
        }
        if !p.width.is_finite() || !p.height.is_finite() || p.width <= 0.0 || p.height <= 0.0 {
            return Err(format!(
                "Dimensões não finitas ou inválidas na página {}.",
                p.page
            ));
        }
    }

    let label_clone = label.clone();
    let incoming = tokio::task::spawn_blocking(move || {
        let max_page = pages
            .iter()
            .map(|p| p.page)
            .max()
            .unwrap_or(1)
            .min(ocr::MAX_OCR_PDF_PAGES);
        let mut by_page: std::collections::BTreeMap<usize, ExternalPdfPageInput> =
            std::collections::BTreeMap::new();
        for p in pages {
            by_page
                .entry(p.page)
                .and_modify(|existing| {
                    existing.width = existing.width.max(p.width);
                    existing.height = existing.height.max(p.height);
                    existing.words.extend(p.words.iter().cloned());
                })
                .or_insert(p);
        }
        let mut extracted_pages = Vec::with_capacity(max_page);
        for pg in 1..=max_page {
            if let Some(p) = by_page.remove(&pg) {
                let words = p
                    .words
                    .into_iter()
                    .filter(|w| !w.text.trim().is_empty() && w.bbox.iter().all(|v| v.is_finite()))
                    .map(|w| pdf::Word {
                        text: w.text,
                        b: w.bbox,
                        rotated: w.rotated,
                    })
                    .collect();
                extracted_pages.push(pdf::ExtractedPage {
                    width: p.width.max(1.0),
                    height: p.height.max(1.0),
                    words,
                    annotation_words: 0,
                    total_paths: 0,
                    short_paths: 0,
                    ocr_reason: None,
                });
            } else {
                extracted_pages.push(pdf::ExtractedPage {
                    width: 842.0,
                    height: 595.0,
                    words: Vec::new(),
                    annotation_words: 0,
                    total_paths: 0,
                    short_paths: 0,
                    ocr_reason: None,
                });
            }
        }
        let coord = format!("pt; origin=top-left; y=down; {label_clone}");
        match pdf::extract_project_from_pages_labeled_with_catalog(
            &project_name,
            extracted_pages,
            &coord,
            &catalog,
        ) {
            Ok((proj, _)) => Ok::<Project, String>(proj),
            Err(_) => Ok(Project {
                name: project_name,
                instruments: Vec::new(),
                review_initialized: false,
            }),
        }
    })
    .await
    .map_err(|e| format!("PDF.js augment worker failed: {e}"))??;

    let mut s = state.0.write().await;
    if let Some(expected) = expected_source_revision {
        if s.source_revision != expected {
            return Err(format!(
                "stale_source_revision: documento alterado durante augment_pdf_from_words (esperado {expected}, atual {}).",
                s.source_revision
            ));
        }
    }
    Ok(apply_augmented_project(
        &mut s,
        incoming,
        &label,
        source_words,
    ))
}

/// Executa OCR nativo offline (`Windows.Media.Ocr` no Windows 10/11 ou `tesseract`/PP-OCRv5)
/// sobre tiles PNG em alta resolução renderizados no frontend via `pdfjs-dist`, recuperando
/// tags de fontes CAD SHX traçadas em curvas e PDFs escaneados.
/// Valida `expected_source_revision` para impedir corrupção cross-projeto (`AUD-C10`).
#[tauri::command]
async fn ocr_pdf_tiles(
    tiles: Vec<ocr::PdfOcrTileInput>,
    expected_source_revision: Option<u64>,
    state: tauri::State<'_, ManagedState>,
) -> Result<PdfAugmentResult, String> {
    let (project_name, catalog) = {
        let s = state.0.read().await;
        if let Some(expected) = expected_source_revision {
            if s.source_revision != expected {
                return Err(format!(
                    "stale_source_revision: revisão esperada {expected}, atual {}.",
                    s.source_revision
                ));
            }
        }
        let pname = if s.project.name.trim().is_empty() {
            "document.pdf".to_string()
        } else {
            s.project.name.clone()
        };
        (pname, s.catalog.clone())
    };
    let (incoming, source_words, engine) = tokio::task::spawn_blocking(move || {
        ocr::ocr_pdf_tiles_with_catalog(&project_name, tiles, &catalog)
    })
    .await
    .map_err(|e| format!("PDF OCR worker failed: {e}"))??;

    let mut s = state.0.write().await;
    if let Some(expected) = expected_source_revision {
        if s.source_revision != expected {
            return Err(format!(
                "stale_source_revision: documento alterado durante OCR (esperado {expected}, atual {}).",
                s.source_revision
            ));
        }
    }
    Ok(apply_augmented_project(
        &mut s,
        incoming,
        &engine,
        source_words,
    ))
}

#[tauri::command]
fn force_exit_app(app: tauri::AppHandle) {
    app.exit(0);
}

/// Inicia a aplicação desktop Tauri v2.
pub fn run() {
    let result = tauri::Builder::default()
        .manage(ManagedState::new())
        .invoke_handler(tauri::generate_handler![
            get_state,
            save_session,
            clear_session,
            validate_isa_tag,
            get_source_preview,
            get_static_metadata,
            set_project_name,
            set_auto_assign_settings,
            pick_and_import_any,
            import_dropped_file,
            undo_last_import,
            run_auto_assign,
            run_registry_mapping,
            update_instrument,
            add_instrument,
            bulk_set_decision,
            bulk_set_safety,
            confirm_topology,
            confirm_pending_safety_suggestions,
            pick_and_load_registry,
            pick_and_load_units,
            export_project,
            render_experion_4k_preview,
            load_sample_process_demo,
            run_vlm_extraction_on_source,
            export_experion_pipeline_zip,
            pick_and_import_xlsx_smart,
            switch_xlsx_sheet,
            commit_xlsx_import,
            cancel_xlsx_import,
            upsert_tag_record,
            delete_tag_record,
            export_tags_xlsx,
            download_tags_template,
            enrich_project_from_db,
            generate_screen_from_tags,
            augment_pdf_from_words,
            ocr_pdf_tiles,
            force_exit_app,
        ])
        .run(tauri::generate_context!());

    if let Err(err) = result {
        eprintln!("Erro fatal ao iniciar PID2HMI Desktop: {err}");
    }
}

#[cfg(test)]
mod template_tests {
    use super::*;
    use std::path::PathBuf;

    fn templates_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../../templates")
    }

    #[test]
    fn all_repo_templates_parse_and_validate_cleanly() {
        let dir = templates_dir();

        // 1. Catalog JSON
        let units_raw = std::fs::read_to_string(dir.join("catalogo_unidades_modelo.json"))
            .expect("read catalogo_unidades_modelo.json");
        let catalog: Catalog =
            serde_json::from_str(&units_raw).expect("parse catalogo_unidades_modelo.json");
        catalog
            .validate()
            .expect("catalogo_unidades_modelo.json must be valid");
        assert!(catalog.units.len() >= 20);

        // 2. Registry CSV
        let csv_raw = std::fs::read_to_string(dir.join("registro_hmi_modelo.csv"))
            .expect("read registro_hmi_modelo.csv");
        let rows = domain::registry(&csv_raw, &catalog)
            .expect("registro_hmi_modelo.csv must parse cleanly");
        assert!(rows.len() >= 10);

        // 3. Experion HmiModel JSON -> 4K SVG + empty PI Vision boxes + 0 overlaps
        let model_raw = std::fs::read_to_string(dir.join("modelo_sinotico_experion.json"))
            .expect("read modelo_sinotico_experion.json");
        let model: pid_pipeline::HmiModel =
            serde_json::from_str(&model_raw).expect("parse modelo_sinotico_experion.json");
        let mut plan = pid_pipeline::compute_layout(&model);
        let audit = pid_pipeline::resolve_collisions(&mut plan);
        let svg_out = pid_pipeline::render_experion_4k_svg(&plan)
            .expect("render modelo_sinotico_experion.json");
        assert!(svg_out.svg.len() < 2 * 1024 * 1024);
        assert!(
            audit.residual_overlaps.is_empty(),
            "modelo_sinotico_experion.json should have 0 overlaps: {:?}",
            audit.residual_overlaps
        );
        assert!(svg_out.overlay_manifest.overlays.len() >= 8);
        assert!(!svg_out.svg.contains(">OPEN / CLS</text>"));
        assert!(!svg_out.svg.contains(">% OP</text>"));

        // 4. TagDatabase JSON
        let db_raw = std::fs::read_to_string(dir.join("base_tags_modelo.json"))
            .expect("read base_tags_modelo.json");
        let db: TagDatabase = serde_json::from_str(&db_raw).expect("parse base_tags_modelo.json");
        assert!(db.len() >= 5);

        // 5. Excel .xlsx template
        let xlsx_path = dir.join("base_tags_modelo.xlsx");
        let preview =
            pid_tags::inspect_xlsx(&xlsx_path, None).expect("inspect base_tags_modelo.xlsx");
        assert!(!preview.needs_manual_mapping);
        let mut temp_db = TagDatabase::new();
        let options = ImportOptions {
            sheet_name: Some(preview.selected_sheet.clone()),
            mapping: Some(preview.suggested_mapping.clone()),
            mode: ImportMode::Merge,
            validation: ValidationConfig::default(),
            user: Some("test".to_string()),
        };
        let report = pid_tags::import_xlsx(&mut temp_db, &xlsx_path, &options)
            .expect("import base_tags_modelo.xlsx");
        assert_eq!(report.rejected, 0);
        assert!(report.inserted >= 2);

        // 6. DXF P&ID template
        let dxf_path = dir.join("pid_processo_modelo.dxf");
        let (proj, _drawing) =
            domain::parse_cad_file_with_drawing(&dxf_path).expect("import pid_processo_modelo.dxf");
        assert!(
            proj.instruments.len() >= 6,
            "expected >= 6 tags in pid_processo_modelo.dxf, got {}",
            proj.instruments.len()
        );
    }
}

#[cfg(test)]
mod persistence_tests {
    use super::*;

    fn unique_occupied_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "pid2hmi_p2hr1_{label}_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).expect("create occupied test directory");
        dir
    }

    fn test_backend_state(tag_db_path: PathBuf, session_path: PathBuf) -> BackendState {
        BackendState {
            project: Project::default(),
            previous_project: None,
            source_backdrop: Arc::new(SourceBackdrop::default()),
            previous_backdrop: None,
            pdf_diagnostics: None,
            previous_pdf_diagnostics: None,
            source_revision: 0,
            last_auto_assign: None,
            registry: Vec::new(),
            catalog: Catalog::default(),
            auto_assign_on_import: true,
            allow_isa_heuristic: true,
            auto_accept_resolved: true,
            expand_registry_multiple: false,
            tag_db: TagDatabase::new(),
            previous_tag_db: None,
            tag_db_path,
            session_path,
            has_unsaved_changes: false,
            session_restored: false,
            pending_xlsx: None,
            last_import_report: None,
            experion_model: None,
            previous_experion_model: None,
            last_source_path: None,
            previous_source_path: None,
            events: Vec::new(),
        }
    }

    fn sample_tag(tag: &str) -> TagRecord {
        TagRecord::new(
            tag.to_string(),
            "Pressão de descarga",
            "barg",
            AlarmLimits::default(),
            "test",
            TagStatus::Active,
        )
    }

    #[test]
    fn tag_db_persistence_errors_are_propagated_not_silenced() {
        let occupied = unique_occupied_dir("tag_db");
        let mut db = TagDatabase::new();
        db.upsert_validated(sample_tag("PI-101"));

        // 1. Direct save helper (used by import_xlsx_smart_inner & commit_xlsx_import)
        let err = persist_tag_db(&db, &occupied)
            .expect_err("saving TagDatabase onto an existing directory must fail");
        assert!(
            err.contains("Falha ao salvar base de tags"),
            "unexpected error: {err}"
        );

        // 2. Upsert helper must fail and leave original TagDatabase untouched
        let err = apply_upsert_and_persist(&db, &occupied, None, sample_tag("TI-201"))
            .expect_err("upsert must propagate persistence failure");
        assert!(err.contains("Falha ao salvar base de tags"));
        assert_eq!(db.len(), 1);
        assert!(db.records.contains_key("PI-101"));

        // 3. Delete helper must fail and leave original TagDatabase untouched
        let err = apply_delete_and_persist(&db, &occupied, "PI-101")
            .expect_err("delete must propagate persistence failure");
        assert!(err.contains("Falha ao salvar base de tags"));
        assert!(db.records.contains_key("PI-101"));

        // 4. JSON smart import helper must fail and not mutate state.tag_db
        let mut state = test_backend_state(occupied.clone(), occupied.join("session.json"));
        let mut incoming = TagDatabase::new();
        incoming.upsert_validated(sample_tag("FI-301"));
        let raw_json = serde_json::to_string(&incoming).expect("serialize incoming TagDatabase");
        let err = state
            .import_tag_database_json_and_persist(&raw_json)
            .expect_err("JSON tag DB import must propagate persistence failure");
        assert!(err.contains("Falha ao salvar base de tags"));
        assert!(
            state.tag_db.is_empty(),
            "in-memory tag_db must remain unmodified when disk write fails"
        );

        let _ = std::fs::remove_dir_all(&occupied);
    }

    #[test]
    fn session_persistence_errors_log_warning_and_keep_unsaved_flag() {
        let occupied = unique_occupied_dir("session");
        let mut state = test_backend_state(occupied.join("tags_db.json"), occupied.clone());

        // 1. set_auto_assign_settings against occupied directory logs warning & sets unsaved flag
        state.apply_auto_assign_settings(false, true, false, true);
        assert!(
            state.has_unsaved_changes,
            "has_unsaved_changes must be true when session save fails"
        );
        assert!(
            state
                .events
                .iter()
                .any(|e| e.contains("ATENÇÃO") && e.contains("configurações da sessão")),
            "expected explicit warning in state.events, got: {:?}",
            state.events
        );

        // 2. clear_session against occupied directory logs warning & sets unsaved flag
        state.events.clear();
        state.has_unsaved_changes = false;
        state.clear_session_inner();
        assert!(
            state.has_unsaved_changes,
            "has_unsaved_changes must remain true when clearing session file fails"
        );
        assert!(
            state
                .events
                .iter()
                .any(|e| e.contains("ATENÇÃO") && e.contains("remover arquivo de sessão")),
            "expected explicit warning in state.events, got: {:?}",
            state.events
        );

        let _ = std::fs::remove_dir_all(&occupied);
    }

    #[test]
    fn confirm_topology_and_post_ocr_augment_preserve_process_line_connections() {
        let tmp = unique_occupied_dir("ocr_conn");
        let mut state = test_backend_state(tmp.join("tags_db.json"), tmp.join("session.json"));
        state.auto_assign_on_import = true;
        state.project = Project {
            name: "TITLE: PIPING AND INSTRUMENTATION DIAGRAM 10 AI LI LING".to_string(),
            instruments: vec![
                domain::Instrument {
                    tag: "P-1161".to_string(),
                    description: "CENTRIFUGAL PUMP".to_string(),
                    decision: ReviewDecision::Accepted,
                    x: Some(500.0),
                    y: Some(400.0),
                    ..Default::default()
                },
                domain::Instrument {
                    tag: "TI-1161-05".to_string(),
                    function: "TI-1161-05".to_string(),
                    unit: "degC".to_string(),
                    decision: ReviewDecision::Accepted,
                    x: Some(200.0),
                    y: Some(400.0),
                    ..Default::default()
                },
                domain::Instrument {
                    tag: "PIT-1161-15".to_string(),
                    function: "PI-1161-15".to_string(),
                    unit: "barg".to_string(),
                    decision: ReviewDecision::Accepted,
                    x: Some(780.0),
                    y: Some(400.0),
                    ..Default::default()
                },
            ],
            review_initialized: true,
        };

        // 1. Confirm topology — materialized attachments must sync back to state.project.instruments
        confirm_topology_inner(&mut state, Some("revisado".to_string()))
            .expect("confirm_topology must succeed");
        let ti = state
            .project
            .instruments
            .iter()
            .find(|i| i.tag == "TI-1161-05")
            .expect("TI-1161-05 present");
        assert_eq!(ti.attached_to, pid_pipeline::AttachmentRef::MainSuction);
        let pit = state
            .project
            .instruments
            .iter()
            .find(|i| i.tag == "PIT-1161-15")
            .expect("PIT-1161-15 present");
        assert_eq!(pit.attached_to, pid_pipeline::AttachmentRef::MainDischarge);

        // Rendering right after confirm_topology must preserve process-line connections AND suppress duplicate card IDs
        let model_after_confirm =
            export::project_to_hmi_model(&state.project, false, state.experion_model.as_ref());
        let (plan_confirm, _audit, rendered_confirm) =
            pid_pipeline::render_model_preview_sync(&model_after_confirm).expect("render ok");
        assert!(
            plan_confirm
                .signals
                .iter()
                .any(|s| s.from_tag == "TI-1161-05" && s.to_tag == "PROCESS_LINE"),
            "TI-1161-05 must keep PROCESS_LINE connection after confirm_topology"
        );
        assert!(
            plan_confirm
                .signals
                .iter()
                .any(|s| s.from_tag == "PIT-1161-15" && s.to_tag == "PROCESS_LINE"),
            "PIT-1161-15 must keep PROCESS_LINE connection after confirm_topology"
        );
        assert_eq!(
            rendered_confirm.svg.matches(">TI-1161-05</text>").count(),
            1
        );
        assert_eq!(
            rendered_confirm.svg.matches(">PI-1161-15</text>").count(),
            0
        );
        assert!(!rendered_confirm
            .svg
            .contains("PIPING AND INSTRUMENTATION DIAGRAM"));

        // 2. Simulate OCR discovering additional instruments after topology confirmation
        let incoming = Project {
            name: "TITLE: PIPING AND INSTRUMENTATION DIAGRAM 10 AI LI LING".to_string(),
            instruments: vec![
                domain::Instrument {
                    tag: "PDI-1161-08".to_string(),
                    unit: "bar".to_string(),
                    decision: ReviewDecision::Pending,
                    x: Some(260.0),
                    y: Some(410.0),
                    ..Default::default()
                },
                domain::Instrument {
                    tag: "TIT-1161-10".to_string(),
                    unit: "degC".to_string(),
                    decision: ReviewDecision::Pending,
                    x: Some(820.0),
                    y: Some(410.0),
                    ..Default::default()
                },
            ],
            review_initialized: false,
        };
        let aug = apply_augmented_project(&mut state, incoming, "Windows OCR", 42);
        assert_eq!(aug.added_tags, 2);
        assert!(
            state.experion_model.is_none(),
            "stale experion_model must be cleared when OCR adds new tags"
        );

        let model_after_ocr =
            export::project_to_hmi_model(&state.project, false, state.experion_model.as_ref());
        let (plan_ocr, _audit, _rendered_ocr) =
            pid_pipeline::render_model_preview_sync(&model_after_ocr).expect("render ok");
        for tag in ["TI-1161-05", "PIT-1161-15", "TIT-1161-10"] {
            assert!(
                plan_ocr
                    .signals
                    .iter()
                    .any(|s| s.from_tag == tag && s.to_tag == "PROCESS_LINE"),
                "instrument {tag} must have a PROCESS_LINE connection after OCR"
            );
        }

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn confirm_pending_safety_suggestions_renders_psd_esd_badges_interlocks_and_alarms() {
        let tmp = unique_occupied_dir("safety_confirm");
        let mut state = test_backend_state(tmp.join("tags_db.json"), tmp.join("session.json"));
        state.project = Project {
            name: "FUEL GAS SCRUBBER".to_string(),
            instruments: vec![
                domain::Instrument {
                    tag: "V-3419".to_string(),
                    description: "SCRUBBER VESSEL".to_string(),
                    decision: ReviewDecision::Accepted,
                    x: Some(500.0),
                    y: Some(400.0),
                    ..Default::default()
                },
                domain::Instrument {
                    tag: "PIT-3419-01".to_string(),
                    unit: "barg".to_string(),
                    alarms: Some(pid_tags::AlarmLimits {
                        ll: Some(pid_tags::AlarmLimit::Configured),
                        l: Some(pid_tags::AlarmLimit::Configured),
                        h: Some(pid_tags::AlarmLimit::Configured),
                        hh: Some(pid_tags::AlarmLimit::Configured),
                    }),
                    decision: ReviewDecision::Accepted,
                    x: Some(260.0),
                    y: Some(400.0),
                    safety: pid_pipeline::SafetyClassification::suggested(
                        pid_pipeline::SafetyFunction::Psd,
                        Some("PSD no P&ID".into()),
                    ),
                    ..Default::default()
                },
                domain::Instrument {
                    tag: "SDV-3419-01".to_string(),
                    decision: ReviewDecision::Accepted,
                    x: Some(320.0),
                    y: Some(420.0),
                    safety: pid_pipeline::SafetyClassification::suggested(
                        pid_pipeline::SafetyFunction::Psd,
                        Some("SDV no P&ID".into()),
                    ),
                    ..Default::default()
                },
                domain::Instrument {
                    tag: "TIT-3419-02".to_string(),
                    unit: "degC".to_string(),
                    decision: ReviewDecision::Accepted,
                    x: Some(760.0),
                    y: Some(400.0),
                    safety: pid_pipeline::SafetyClassification::suggested(
                        pid_pipeline::SafetyFunction::Esd,
                        Some("ESD no P&ID".into()),
                    ),
                    ..Default::default()
                },
                domain::Instrument {
                    tag: "ESDV-3419-02".to_string(),
                    decision: ReviewDecision::Accepted,
                    x: Some(820.0),
                    y: Some(420.0),
                    safety: pid_pipeline::SafetyClassification::suggested(
                        pid_pipeline::SafetyFunction::Esd,
                        Some("ESDV no P&ID".into()),
                    ),
                    ..Default::default()
                },
            ],
            review_initialized: true,
        };

        let confirmed =
            confirm_pending_safety_suggestions_inner(&mut state, Some("revisor".into()));
        assert_eq!(confirmed, 4);

        let model =
            export::project_to_hmi_model(&state.project, false, state.experion_model.as_ref());
        let (_plan, _audit, rendered) =
            pid_pipeline::render_model_preview_sync(&model).expect("render ok");
        assert!(rendered.svg.contains(r#"data-safety-badge="PSD""#));
        assert!(rendered.svg.contains(r#"data-safety-badge="ESD""#));
        assert!(rendered.svg.contains(r#"data-signal-safety="psd""#));
        assert!(rendered.svg.contains(r#"data-signal-safety="esd""#));
        assert!(rendered.svg.contains(">PALL/PAL/PAH/PAHH</text>"));

        let _ = std::fs::remove_dir_all(&tmp);
    }
}

#[cfg(test)]
mod qa_tests;
