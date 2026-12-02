//! Tela dedicada de gerenciamento da base de tags (`.xlsx`) no `pid-iced`.
//!
//! Separa estado de interface, filtros/ordenação/paginação, etapa interativa de
//! mapeamento de colunas, formulários CRUD manuais, confirmações de operações críticas
//! e workers assíncronos fora da thread principal da UI (`tokio::task::spawn_blocking`).

use iced::widget::{button, column, container, row, text, text_input, Column};
use iced::{Element, Length};
use pid_tags::{
    default_database_path, export_xlsx, generate_template_xlsx, import_xlsx_bytes,
    inspect_xlsx_bytes, load_database, save_database, AlarmLimit, AlarmLimits, ColumnMapping,
    ImportMode, ImportOptions, ImportReport, MappedField, SheetPreview, TagDatabase, TagRecord,
    TagStatus, ValidationConfig,
};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

/// Quantidade padrão de linhas exibidas por página na tabela (mantém a UI fluida com >3000 tags).
pub const DEFAULT_PAGE_SIZE: usize = 50;

/// Colunas disponíveis para ordenação na tabela da base de tags.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TagSortCol {
    Tag,
    Description,
    Unit,
    Ll,
    L,
    H,
    Hh,
    Status,
    UpdatedAt,
}

/// Filtro rápido por status do registro.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TagStatusFilter {
    All,
    Active,
    Inactive,
    Struck,
    Future,
}

impl TagStatusFilter {
    pub fn matches(self, status: &TagStatus) -> bool {
        match self {
            Self::All => true,
            Self::Active => matches!(status, TagStatus::Active),
            Self::Inactive => matches!(status, TagStatus::Inactive),
            Self::Struck => matches!(status, TagStatus::Struck),
            Self::Future => matches!(status, TagStatus::Future),
        }
    }
}

/// Tipo de banner de feedback exibido na tela de gerenciamento de tags.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedbackKind {
    Success,
    Warning,
    Error,
}

/// Confirmação explícita exigida antes de operações destrutivas ou críticas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PendingConfirmation {
    DeleteTag(String),
    ReplaceDatabase,
}

/// Dados carregados de um arquivo `.xlsx` aguardando conferência de mapeamento e confirmação.
#[derive(Debug, Clone)]
pub struct PendingXlsxImport {
    pub file_name: String,
    pub bytes: Arc<Vec<u8>>,
    pub preview: SheetPreview,
    pub mapping: ColumnMapping,
    pub mode: ImportMode,
}

/// Resultado de uma inspeção assíncrona de arquivo `.xlsx`.
#[derive(Debug, Clone)]
pub struct InspectedXlsx {
    pub file_name: String,
    pub bytes: Arc<Vec<u8>>,
    pub preview: SheetPreview,
}

/// Resultado de uma execução assíncrona de importação `.xlsx`.
#[derive(Debug, Clone)]
pub struct CompletedXlsxImport {
    pub db: TagDatabase,
    pub report: ImportReport,
    pub save_warning: Option<String>,
}

/// Estado do formulário de criação ou edição manual de um tag.
#[derive(Debug, Clone)]
pub struct TagFormState {
    /// Quando `Some(tag)`, está editando um registro existente; quando `None`, está criando novo.
    pub editing_original: Option<String>,
    pub tag: String,
    pub description: String,
    pub unit: String,
    pub ll: String,
    pub l: String,
    pub h: String,
    pub hh: String,
    pub status: TagStatus,
    pub extra_columns: BTreeMap<String, String>,
    pub error: Option<String>,
}

impl TagFormState {
    pub fn empty() -> Self {
        Self {
            editing_original: None,
            tag: String::new(),
            description: String::new(),
            unit: String::new(),
            ll: String::new(),
            l: String::new(),
            h: String::new(),
            hh: String::new(),
            status: TagStatus::Active,
            extra_columns: BTreeMap::new(),
            error: None,
        }
    }

    pub fn from_record(rec: &TagRecord) -> Self {
        Self {
            editing_original: Some(rec.tag.clone()),
            tag: rec.tag.clone(),
            description: rec.description.clone(),
            unit: rec.engineering_unit.clone(),
            ll: rec
                .alarms
                .ll
                .as_ref()
                .map(AlarmLimit::display_label)
                .unwrap_or_default(),
            l: rec
                .alarms
                .l
                .as_ref()
                .map(AlarmLimit::display_label)
                .unwrap_or_default(),
            h: rec
                .alarms
                .h
                .as_ref()
                .map(AlarmLimit::display_label)
                .unwrap_or_default(),
            hh: rec
                .alarms
                .hh
                .as_ref()
                .map(AlarmLimit::display_label)
                .unwrap_or_default(),
            status: rec.status.clone(),
            extra_columns: rec.extra_columns.clone(),
            error: None,
        }
    }

    /// Converte o formulário em [`TagRecord`], validando os quatro limites de alarme.
    pub fn to_record(&self) -> Result<TagRecord, String> {
        let ll = AlarmLimit::parse_cell(&self.ll).map_err(|e| format!("LL: {e}"))?;
        let l = AlarmLimit::parse_cell(&self.l).map_err(|e| format!("L: {e}"))?;
        let h = AlarmLimit::parse_cell(&self.h).map_err(|e| format!("H: {e}"))?;
        let hh = AlarmLimit::parse_cell(&self.hh).map_err(|e| format!("HH: {e}"))?;

        let mut rec = TagRecord::new(
            &self.tag,
            &self.description,
            &self.unit,
            AlarmLimits { ll, l, h, hh },
            if self.editing_original.is_some() {
                "manual-edit"
            } else {
                "manual"
            },
            self.status.clone(),
        );
        rec.extra_columns = self.extra_columns.clone();
        Ok(rec)
    }
}

/// Mensagens emitidas pela tela da base de tags.
#[derive(Debug, Clone)]
pub enum TagMsg {
    SearchTag(String),
    FilterDesc(String),
    FilterUnit(String),
    FilterStatus(TagStatusFilter),
    ClearFilters,
    SortBy(TagSortCol),
    PrevPage,
    NextPage,
    OpenImportXlsx,
    ImportInspected(Result<Option<Box<InspectedXlsx>>, String>),
    SelectImportSheet(String),
    SheetReinspected(Result<Box<SheetPreview>, String>),
    CycleFieldMapping(MappedField),
    SetImportMode(ImportMode),
    CancelPendingImport,
    RequestExecuteImport,
    ImportFinished(Result<Box<CompletedXlsxImport>, String>),
    ExportXlsx,
    ExportXlsxFinished(Result<Option<String>, String>),
    DownloadTemplate,
    TemplateFinished(Result<Option<String>, String>),
    OpenNewForm,
    OpenEditForm(String),
    FormTag(String),
    FormDesc(String),
    FormUnit(String),
    FormLl(String),
    FormL(String),
    FormH(String),
    FormHh(String),
    FormCycleStatus,
    SaveForm,
    CancelForm,
    RequestDeleteTag(String),
    ConfirmCriticalAction,
    CancelCriticalAction,
    ToggleErrors,
    ToggleAudit,
    Persisted(Result<(), String>),
    GenerateNormalizedScreen,
    SyncActiveProject,
}

/// Estado completo da tela de gerenciamento da base de tags.
pub struct TagsUiState {
    pub db: TagDatabase,
    pub db_path: PathBuf,
    pub search_tag: String,
    pub filter_desc: String,
    pub filter_unit: String,
    pub filter_status: TagStatusFilter,
    pub sort_col: TagSortCol,
    pub sort_asc: bool,
    pub page_index: usize,
    pub page_size: usize,
    pub pending_import: Option<PendingXlsxImport>,
    pub last_report: Option<ImportReport>,
    pub show_errors: bool,
    pub show_audit: bool,
    pub form: Option<TagFormState>,
    pub confirm_action: Option<PendingConfirmation>,
    pub feedback: Option<(FeedbackKind, String)>,
}

impl Default for TagsUiState {
    fn default() -> Self {
        let db_path = default_database_path();
        let db = load_database(&db_path).unwrap_or_default();
        Self {
            db,
            db_path,
            search_tag: String::new(),
            filter_desc: String::new(),
            filter_unit: String::new(),
            filter_status: TagStatusFilter::All,
            sort_col: TagSortCol::Tag,
            sort_asc: true,
            page_index: 0,
            page_size: DEFAULT_PAGE_SIZE,
            pending_import: None,
            last_report: None,
            show_errors: true,
            show_audit: false,
            form: None,
            confirm_action: None,
            feedback: None,
        }
    }
}

impl TagsUiState {
    /// Aplica busca, filtros e ordenação à base de tags.
    pub fn filtered_sorted_records(&self) -> Vec<&TagRecord> {
        let q_tag = self.search_tag.trim().to_lowercase();
        let q_desc = self.filter_desc.trim().to_lowercase();
        let q_unit = self.filter_unit.trim().to_lowercase();

        let mut list: Vec<&TagRecord> = self
            .db
            .iter()
            .filter(|rec| {
                if !self.filter_status.matches(&rec.status) {
                    return false;
                }
                if !q_tag.is_empty()
                    && !rec.tag.to_lowercase().contains(&q_tag)
                    && !rec
                        .function_tag()
                        .is_some_and(|ft| ft.to_lowercase().contains(&q_tag))
                {
                    return false;
                }
                if !q_desc.is_empty() && !rec.description.to_lowercase().contains(&q_desc) {
                    return false;
                }
                if !q_unit.is_empty() && !rec.engineering_unit.to_lowercase().contains(&q_unit) {
                    return false;
                }
                true
            })
            .collect();

        list.sort_by(|a, b| {
            let ord = match self.sort_col {
                TagSortCol::Tag => a.tag.cmp(&b.tag),
                TagSortCol::Description => a.description.cmp(&b.description),
                TagSortCol::Unit => a.engineering_unit.cmp(&b.engineering_unit),
                TagSortCol::Ll => cmp_alarm_opt(&a.alarms.ll, &b.alarms.ll),
                TagSortCol::L => cmp_alarm_opt(&a.alarms.l, &b.alarms.l),
                TagSortCol::H => cmp_alarm_opt(&a.alarms.h, &b.alarms.h),
                TagSortCol::Hh => cmp_alarm_opt(&a.alarms.hh, &b.alarms.hh),
                TagSortCol::Status => a.status.label_pt().cmp(b.status.label_pt()),
                TagSortCol::UpdatedAt => a.updated_at.cmp(&b.updated_at),
            };
            if self.sort_asc {
                ord
            } else {
                ord.reverse()
            }
        });

        list
    }

    /// Alterna o mapeamento de um campo entre os cabeçalhos disponíveis da planilha e `None`.
    pub fn cycle_mapping(&mut self, field: MappedField) {
        let Some(pending) = &mut self.pending_import else {
            return;
        };
        let headers: Vec<String> = pending
            .preview
            .headers
            .iter()
            .filter(|h| !h.trim().is_empty())
            .cloned()
            .collect();
        if headers.is_empty() {
            return;
        }
        let current = pending.mapping.get(field);
        let next = match current {
            None => headers.first().cloned(),
            Some(cur) => match headers.iter().position(|h| h == cur) {
                Some(idx) => headers.get(idx + 1).cloned(),
                None => headers.first().cloned(),
            },
        };
        pending.mapping.set(field, next);
    }

    /// Salva o formulário manual validando regras de obrigatoriedade, unicidade e `LL < L < H < HH`.
    pub fn commit_manual_form(&mut self) -> Result<String, String> {
        let Some(form) = self.form.clone() else {
            return Err("Nenhum formulário ativo".to_string());
        };
        let record = form.to_record()?;
        let tag_label = record.tag.clone();
        let cfg = ValidationConfig::default();

        let res = match &form.editing_original {
            Some(orig) => self.db.update_manual(orig, record, &cfg),
            None => self.db.insert_manual(record, &cfg),
        };
        match res {
            Ok(()) => {
                self.form = None;
                let msg = if form.editing_original.is_some() {
                    format!("Tag '{tag_label}' atualizado com sucesso.")
                } else {
                    format!("Tag '{tag_label}' cadastrado com sucesso.")
                };
                self.feedback = Some((FeedbackKind::Success, msg.clone()));
                Ok(msg)
            }
            Err(e) => {
                let err_text = e.to_string();
                if let Some(f) = &mut self.form {
                    f.error = Some(err_text.clone());
                }
                self.feedback = Some((FeedbackKind::Error, err_text.clone()));
                Err(err_text)
            }
        }
    }
}

fn cmp_alarm_opt(a: &Option<AlarmLimit>, b: &Option<AlarmLimit>) -> std::cmp::Ordering {
    match (a, b) {
        (None, None) => std::cmp::Ordering::Equal,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (Some(_), None) => std::cmp::Ordering::Less,
        (Some(AlarmLimit::Value(va)), Some(AlarmLimit::Value(vb))) => va.total_cmp(vb),
        (Some(AlarmLimit::Value(_)), Some(AlarmLimit::Configured)) => std::cmp::Ordering::Less,
        (Some(AlarmLimit::Configured), Some(AlarmLimit::Value(_))) => std::cmp::Ordering::Greater,
        (Some(AlarmLimit::Configured), Some(AlarmLimit::Configured)) => std::cmp::Ordering::Equal,
    }
}

/// Abre diálogo para escolher `.xlsx` e inspeciona cabeçalhos/abas fora da thread de UI.
pub async fn choose_and_inspect_xlsx() -> Result<Option<InspectedXlsx>, String> {
    let Some(file) = rfd::AsyncFileDialog::new()
        .add_filter("Excel (.xlsx)", &["xlsx"])
        .pick_file()
        .await
    else {
        return Ok(None);
    };
    let path = file.path().to_path_buf();
    let file_name = file.file_name();
    tokio::task::spawn_blocking(move || {
        let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
        let preview = inspect_xlsx_bytes(&bytes, None).map_err(|e| e.to_string())?;
        Ok(Some(InspectedXlsx {
            file_name,
            bytes: Arc::new(bytes),
            preview,
        }))
    })
    .await
    .map_err(|e| format!("Excel inspect task failed: {e}"))?
}

/// Reinspeciona outra aba do mesmo `.xlsx` fora da thread de UI.
pub async fn reinspect_sheet(
    bytes: Arc<Vec<u8>>,
    sheet_name: String,
) -> Result<SheetPreview, String> {
    tokio::task::spawn_blocking(move || {
        inspect_xlsx_bytes(&bytes, Some(&sheet_name)).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("Sheet inspect task failed: {e}"))?
}

/// Executa importação `.xlsx` + persistência JSON fora da thread de UI.
pub async fn execute_import_xlsx(
    mut db: TagDatabase,
    db_path: PathBuf,
    bytes: Arc<Vec<u8>>,
    file_name: String,
    options: ImportOptions,
) -> Result<CompletedXlsxImport, String> {
    tokio::task::spawn_blocking(move || {
        let report =
            import_xlsx_bytes(&mut db, &bytes, &file_name, &options).map_err(|e| e.to_string())?;
        let save_warning = save_database(&db, &db_path)
            .err()
            .map(|e| format!("Falha ao salvar base em disco: {e}"));
        Ok(CompletedXlsxImport {
            db,
            report,
            save_warning,
        })
    })
    .await
    .map_err(|e| format!("Excel import task failed: {e}"))?
}

/// Exporta toda a base de tags para um arquivo `.xlsx` escolhido pelo usuário.
pub async fn choose_and_export_xlsx(db: TagDatabase) -> Result<Option<String>, String> {
    let Some(file) = rfd::AsyncFileDialog::new()
        .set_file_name("pid2hmi-tags-export.xlsx")
        .add_filter("Excel (.xlsx)", &["xlsx"])
        .save_file()
        .await
    else {
        return Ok(None);
    };
    let path = file.path().to_path_buf();
    let display = file.file_name();
    let count = db.len();
    tokio::task::spawn_blocking(move || {
        export_xlsx(&db, &path).map_err(|e| e.to_string())?;
        Ok(Some(format!(
            "{count} tags exportados para {display} (compatível com reimportação)"
        )))
    })
    .await
    .map_err(|e| format!("Excel export task failed: {e}"))?
}

/// Gera e salva a planilha modelo padrão `.xlsx` para download.
pub async fn choose_and_save_template_xlsx() -> Result<Option<String>, String> {
    let Some(file) = rfd::AsyncFileDialog::new()
        .set_file_name("pid2hmi-modelo-tags.xlsx")
        .add_filter("Excel (.xlsx)", &["xlsx"])
        .save_file()
        .await
    else {
        return Ok(None);
    };
    let path = file.path().to_path_buf();
    let display = file.file_name();
    tokio::task::spawn_blocking(move || {
        generate_template_xlsx(&path).map_err(|e| e.to_string())?;
        Ok(Some(format!("Modelo padrão salvo em {display}")))
    })
    .await
    .map_err(|e| format!("Template export task failed: {e}"))?
}

/// Persiste a base em disco em background após operações manuais.
pub async fn persist_db_async(db: TagDatabase, path: PathBuf) -> Result<(), String> {
    tokio::task::spawn_blocking(move || save_database(&db, &path).map_err(|e| e.to_string()))
        .await
        .map_err(|e| format!("Persist task failed: {e}"))?
}

/// Renderiza a página completa de gerenciamento da base de tags.
pub fn view_tags_page<'a>(
    state: &'a TagsUiState,
    pt: bool,
    busy: bool,
    has_active_project: bool,
) -> Element<'a, TagMsg> {
    let t = |en: &'a str, p: &'a str| if pt { p } else { en };
    let ready = !busy;

    let filtered = state.filtered_sorted_records();
    let total_filtered = filtered.len();
    let total_pages = total_filtered.div_ceil(state.page_size.max(1)).max(1);
    let current_page = state.page_index.min(total_pages.saturating_sub(1));
    let start_idx = current_page * state.page_size;
    let end_idx = (start_idx + state.page_size).min(total_filtered);
    let page_slice = filtered.get(start_idx..end_idx).unwrap_or_default();

    let last_import_str = state
        .db
        .last_import_at
        .as_deref()
        .unwrap_or_else(|| t("Never imported", "Nenhuma importação realizada"));

    let mut root = Column::new().spacing(12);

    // 1. Resumo quantitativo e última importação
    let summary_cards = row![
        stat_card(
            t("Total tags", "Tags cadastrados"),
            state.db.len().to_string()
        ),
        stat_card(t("Active", "Ativos"), state.db.active_count().to_string()),
        stat_card(
            t("With alarms", "Com alarmes"),
            state.db.with_alarms_count().to_string()
        ),
        stat_card(
            t("Unique units", "Unidades únicas"),
            state.db.distinct_units().len().to_string()
        ),
        stat_card(
            t("Last import (UTC)", "Última importação (UTC)"),
            last_import_str.to_string()
        ),
    ]
    .spacing(10);
    root = root.push(summary_cards);

    // 2. Barra de ações principais
    let actions = row![
        button(t("Import Excel (.xlsx)", "Importar Excel (.xlsx)"))
            .on_press_maybe(ready.then_some(TagMsg::OpenImportXlsx)),
        button(t("Export Excel (.xlsx)", "Exportar Excel (.xlsx)"))
            .on_press_maybe((ready && !state.db.is_empty()).then_some(TagMsg::ExportXlsx)),
        button(t("Download Template", "Baixar Modelo (.xlsx)"))
            .on_press_maybe(ready.then_some(TagMsg::DownloadTemplate)),
        button(t("+ New Tag", "+ Novo Tag")).on_press_maybe(ready.then_some(TagMsg::OpenNewForm)),
        button(t("Generate HMI Screen", "Gerar Tela HMI Normalizada")).on_press_maybe(
            (ready && !filtered.is_empty()).then_some(TagMsg::GenerateNormalizedScreen)
        ),
        button(t("Sync Active Project", "Sincronizar Projeto Ativo")).on_press_maybe(
            (ready && has_active_project && !state.db.is_empty())
                .then_some(TagMsg::SyncActiveProject)
        ),
        button(t("Audit Log", "Histórico / Auditoria")).on_press(TagMsg::ToggleAudit),
    ]
    .spacing(8);
    root = root.push(actions);

    root = root.push(
        text(format!(
            "{}: {}",
            t("Local DB", "Base local persistida"),
            state.db_path.display()
        ))
        .size(12),
    );

    // 3. Banner de feedback (sucesso, alerta ou erro)
    if let Some((kind, msg)) = &state.feedback {
        let prefix = match kind {
            FeedbackKind::Success => t("[OK] ", "[SUCESSO] "),
            FeedbackKind::Warning => t("[ALERT] ", "[ALERTA] "),
            FeedbackKind::Error => t("[ERROR] ", "[ERRO] "),
        };
        root = root.push(container(text(format!("{prefix}{msg}")).size(13)).padding(8));
    }

    // 4. Confirmação explícita para operações críticas (exclusão ou substituição completa)
    if let Some(confirm) = &state.confirm_action {
        let prompt = match confirm {
            PendingConfirmation::DeleteTag(tag) => format!(
                "{} '{tag}'?",
                t(
                    "Confirm permanent deletion of tag",
                    "Confirmar exclusão permanente do tag"
                )
            ),
            PendingConfirmation::ReplaceDatabase => format!(
                "{} ({} -> {})",
                t(
                    "CRITICAL: Replace mode will discard existing tags not in the spreadsheet. Confirm?",
                    "CRÍTICO: o modo Substituir apagará os tags atuais e gravará apenas os da planilha. Confirmar?"
                ),
                state.db.len(),
                state
                    .pending_import
                    .as_ref()
                    .map_or(0, |p| p.preview.total_rows)
            ),
        };
        root = root.push(
            container(
                row![
                    text(prompt).size(13),
                    button(t("Confirm", "Confirmar"))
                        .on_press_maybe(ready.then_some(TagMsg::ConfirmCriticalAction)),
                    button(t("Cancel", "Cancelar")).on_press(TagMsg::CancelCriticalAction),
                ]
                .spacing(10),
            )
            .padding(10),
        );
    }

    // 5. Etapa interativa de mapeamento de colunas (quando há planilha .xlsx selecionada)
    if let Some(pending) = &state.pending_import {
        root = root.push(view_import_mapping_panel(pending, pt, ready));
    }

    // 6. Relatório detalhado da última importação (incluídos, atualizados, rejeitados + linhas com erro)
    if let Some(report) = &state.last_report {
        let mut rep_col = column![row![
            text(format!(
                "{}: {} | {}: {} | {}: {} | {}: {} | {}: {}",
                t("Sheet", "Aba"),
                report.sheet_name,
                t("Inserted", "Incluídos"),
                report.inserted,
                t("Updated", "Atualizados"),
                report.updated,
                t("Rejected", "Rejeitados"),
                report.rejected,
                t("Total DB", "Total na base"),
                report.total_tags_after
            ))
            .size(13),
            button(if state.show_errors {
                t("Hide errors", "Ocultar erros")
            } else {
                t("Show errors", "Ver erros")
            })
            .on_press(TagMsg::ToggleErrors),
            button(t(
                "Reprocess / Import Again",
                "Reprocessar / Nova Importação"
            ))
            .on_press_maybe(ready.then_some(TagMsg::OpenImportXlsx)),
        ]
        .spacing(10)]
        .spacing(6);

        if state.show_errors && !report.errors.is_empty() {
            for err in report.errors.iter().take(25) {
                rep_col = rep_col.push(
                    text(format!(
                        "  • {} {} | Tag='{}' | {}='{}': {}",
                        t("Row", "Linha"),
                        err.row_number,
                        err.tag,
                        t("Col", "Coluna"),
                        err.column,
                        err.message
                    ))
                    .size(12),
                );
            }
            if report.errors.len() > 25 {
                rep_col = rep_col.push(
                    text(format!(
                        "  … +{} {}",
                        report.errors.len() - 25,
                        t("more errors", "erros adicionais")
                    ))
                    .size(12),
                );
            }
        }
        root = root.push(container(rep_col).padding(10));
    }

    // 7. Formulário de inclusão / edição manual
    if let Some(form) = &state.form {
        root = root.push(view_manual_form(form, pt, ready));
    }

    // 8. Histórico de auditoria e rastreabilidade
    if state.show_audit {
        let mut aud = Column::new().spacing(4).push(
            text(t(
                "Import Traceability & Audit Log",
                "Rastreabilidade e Auditoria de Importações",
            ))
            .size(15),
        );
        if state.db.audit_log.is_empty() {
            aud = aud.push(
                text(t(
                    "No import operations recorded yet.",
                    "Nenhuma importação registrada ainda.",
                ))
                .size(12),
            );
        } else {
            for entry in state.db.audit_log.iter().rev().take(15) {
                let mode_lbl = match entry.mode {
                    ImportMode::Merge => t("Merge", "Mesclar"),
                    ImportMode::Replace => t("Replace", "Substituir"),
                };
                aud = aud.push(
                    text(format!(
                        "{} · {}={} · {}='{}' [{}] ({}) · +{} / ~{} / !{}",
                        entry.timestamp,
                        t("User", "Usuário"),
                        entry.user,
                        t("File", "Arquivo"),
                        entry.file_name,
                        entry.sheet_name,
                        mode_lbl,
                        entry.inserted,
                        entry.updated,
                        entry.rejected
                    ))
                    .size(12),
                );
            }
        }
        root = root.push(container(aud).padding(10));
    }

    // 9. Pesquisa, filtros e ordenação
    let filters_row = row![
        text_input(
            t("Search by tag...", "Pesquisar por tag..."),
            &state.search_tag
        )
        .on_input(TagMsg::SearchTag),
        text_input(
            t("Filter by description...", "Filtrar por descrição..."),
            &state.filter_desc
        )
        .on_input(TagMsg::FilterDesc),
        text_input(
            t(
                "Filter by unit (e.g. bar g)...",
                "Filtrar por unidade (ex.: bar g)..."
            ),
            &state.filter_unit
        )
        .on_input(TagMsg::FilterUnit),
        button(t("Clear", "Limpar")).on_press(TagMsg::ClearFilters),
    ]
    .spacing(8);
    root = root.push(filters_row);

    let status_bar = row![
        status_btn(state.filter_status, TagStatusFilter::All, t("All", "Todos")),
        status_btn(
            state.filter_status,
            TagStatusFilter::Active,
            t("Active", "Ativo")
        ),
        status_btn(
            state.filter_status,
            TagStatusFilter::Inactive,
            t("Inactive", "Inativo")
        ),
        status_btn(
            state.filter_status,
            TagStatusFilter::Struck,
            t("Struck", "Tachado")
        ),
        status_btn(
            state.filter_status,
            TagStatusFilter::Future,
            t("Future", "Futuro")
        ),
    ]
    .spacing(6);
    root = root.push(status_bar);

    // 10. Cabeçalho de ordenação por coluna
    let sort_header = row![
        sort_btn(state, TagSortCol::Tag, t("Tag", "Tag")),
        sort_btn(
            state,
            TagSortCol::Description,
            t("Description", "Descrição")
        ),
        sort_btn(state, TagSortCol::Unit, t("Unit", "Unidade")),
        sort_btn(state, TagSortCol::Ll, "LL"),
        sort_btn(state, TagSortCol::L, "L"),
        sort_btn(state, TagSortCol::H, "H"),
        sort_btn(state, TagSortCol::Hh, "HH"),
        sort_btn(state, TagSortCol::Status, t("Status", "Status")),
        sort_btn(state, TagSortCol::UpdatedAt, t("Updated", "Atualizado")),
    ]
    .spacing(6);
    root = root.push(sort_header);

    // 11. Paginação + Tabela de registros
    let pager = row![
        text(format!(
            "{}: {} ({}–{} / {} {} {} {})",
            t("Showing", "Exibindo"),
            total_filtered,
            if total_filtered == 0 {
                0
            } else {
                start_idx + 1
            },
            end_idx,
            t("page", "página"),
            current_page + 1,
            t("of", "de"),
            total_pages
        ))
        .size(12),
        button(t("← Prev", "← Anterior"))
            .on_press_maybe((current_page > 0).then_some(TagMsg::PrevPage)),
        button(t("Next →", "Próxima →"))
            .on_press_maybe((current_page + 1 < total_pages).then_some(TagMsg::NextPage)),
    ]
    .spacing(10);
    root = root.push(pager);

    if page_slice.is_empty() {
        root = root.push(
            text(if state.db.is_empty() {
                t(
                    "No tags loaded yet. Click 'Import Excel (.xlsx)' or '+ New Tag' to begin.",
                    "Nenhum tag cadastrado ainda. Clique em 'Importar Excel (.xlsx)' ou '+ Novo Tag' para começar.",
                )
            } else {
                t(
                    "No tags match the active search/filter criteria.",
                    "Nenhum tag corresponde aos filtros aplicados.",
                )
            })
            .size(13),
        );
    } else {
        let mut table = Column::new().spacing(4);
        for rec in page_slice {
            let ll = rec
                .alarms
                .ll
                .as_ref()
                .map(AlarmLimit::display_label)
                .unwrap_or_else(|| "—".into());
            let l = rec
                .alarms
                .l
                .as_ref()
                .map(AlarmLimit::display_label)
                .unwrap_or_else(|| "—".into());
            let h = rec
                .alarms
                .h
                .as_ref()
                .map(AlarmLimit::display_label)
                .unwrap_or_else(|| "—".into());
            let hh = rec
                .alarms
                .hh
                .as_ref()
                .map(AlarmLimit::display_label)
                .unwrap_or_else(|| "—".into());
            let status_txt = if pt {
                rec.status.label_pt()
            } else {
                rec.status.label_en()
            };
            let fn_suffix = rec
                .function_tag()
                .map(|ft| format!(" ({ft})"))
                .unwrap_or_default();
            let desc_short = truncate_str(&rec.description, 42);
            let upd_short = rec.updated_at.get(..19).unwrap_or(&rec.updated_at);

            table = table.push(
                row![
                    text(format!("{}{fn_suffix}", rec.tag))
                        .size(12)
                        .width(Length::FillPortion(2)),
                    text(desc_short).size(12).width(Length::FillPortion(3)),
                    text(&rec.engineering_unit)
                        .size(12)
                        .width(Length::FillPortion(1)),
                    text(format!("LL:{ll} L:{l} H:{h} HH:{hh}"))
                        .size(12)
                        .width(Length::FillPortion(3)),
                    text(format!("{status_txt} · {upd_short}"))
                        .size(11)
                        .width(Length::FillPortion(2)),
                    button(t("Edit", "Editar"))
                        .on_press_maybe(ready.then(|| TagMsg::OpenEditForm(rec.tag.clone()))),
                    button(t("Del", "Excluir"))
                        .on_press_maybe(ready.then(|| TagMsg::RequestDeleteTag(rec.tag.clone()))),
                ]
                .spacing(6),
            );
        }
        root = root.push(table);
    }

    root.into()
}

fn view_import_mapping_panel<'a>(
    pending: &'a PendingXlsxImport,
    pt: bool,
    ready: bool,
) -> Element<'a, TagMsg> {
    let t = |en: &'a str, p: &'a str| if pt { p } else { en };
    let mut panel = Column::new().spacing(8);

    panel = panel.push(
        text(format!(
            "{}: {} ({} {})",
            t(
                "Excel Import — Column Mapping",
                "Importação Excel — Mapeamento de Colunas"
            ),
            pending.file_name,
            pending.preview.total_rows,
            t("rows detected", "linhas detectadas")
        ))
        .size(15),
    );

    if pending.preview.needs_manual_mapping {
        panel = panel.push(
            text(t(
                "Some columns did not match default names automatically. Click any field below to map it to a spreadsheet column.",
                "Algumas colunas têm nomes diferentes do padrão. Clique nos campos abaixo para associar cada coluna da planilha.",
            ))
            .size(12),
        );
    }

    // Seleção de aba
    let mut sheet_row = row![text(t("Sheet:", "Aba:")).size(12)].spacing(6);
    for sheet in &pending.preview.sheet_names {
        let active = sheet == &pending.preview.selected_sheet;
        let label = if active {
            format!("● {sheet}")
        } else {
            format!("○ {sheet}")
        };
        sheet_row = sheet_row.push(
            button(text(label).size(12))
                .on_press_maybe(ready.then(|| TagMsg::SelectImportSheet(sheet.clone()))),
        );
    }
    panel = panel.push(sheet_row);

    // Modo de importação (Mesclar vs Substituir)
    let mode_row = row![
        text(t("Mode:", "Modo:")).size(12),
        button(text(format!(
            "{} {}",
            if pending.mode == ImportMode::Merge {
                "●"
            } else {
                "○"
            },
            t(
                "Merge (update existing, add new, keep others)",
                "Mesclar (atualiza existentes, inclui novos, preserva ausentes)"
            )
        )))
        .on_press(TagMsg::SetImportMode(ImportMode::Merge)),
        button(text(format!(
            "{} {}",
            if pending.mode == ImportMode::Replace {
                "●"
            } else {
                "○"
            },
            t(
                "Replace entire base (requires confirmation)",
                "Substituir toda a base (exige confirmação)"
            )
        )))
        .on_press(TagMsg::SetImportMode(ImportMode::Replace)),
    ]
    .spacing(8);
    panel = panel.push(mode_row);

    // Botões de mapeamento de colunas (clique cicla entre os cabeçalhos da planilha)
    let map_btn = |field: MappedField, label: &str| {
        let current = pending
            .mapping
            .get(field)
            .unwrap_or_else(|| t("(unmapped)", "(não mapeado)"));
        button(text(format!("{label}: {current}")).size(12))
            .on_press(TagMsg::CycleFieldMapping(field))
    };

    panel = panel.push(
        row![
            map_btn(MappedField::Tag, t("Tag* (Key)", "Tag* (Chave)")),
            map_btn(MappedField::Description, t("Description", "Descrição")),
            map_btn(MappedField::Unit, t("Unit", "Unidade")),
            map_btn(MappedField::Status, t("Status", "Status")),
        ]
        .spacing(6),
    );
    panel = panel.push(
        row![
            map_btn(MappedField::AlarmLL, "LL"),
            map_btn(MappedField::AlarmL, "L"),
            map_btn(MappedField::AlarmH, "H"),
            map_btn(MappedField::AlarmHH, "HH"),
        ]
        .spacing(6),
    );

    let extras = pending.mapping.extra_headers(&pending.preview.headers);
    if !extras.is_empty() {
        panel = panel.push(
            text(format!(
                "{}: {}",
                t(
                    "Additional columns preserved automatically",
                    "Colunas adicionais preservadas automaticamente"
                ),
                extras.join(", ")
            ))
            .size(12),
        );
    }

    if !pending.preview.sample_rows.is_empty() {
        panel = panel.push(text(t("Sample rows:", "Amostra das primeiras linhas:")).size(12));
        for sample in pending.preview.sample_rows.iter().take(3) {
            panel = panel.push(text(format!("  {}", sample.join(" | "))).size(11));
        }
    }

    let can_run = ready && pending.mapping.tag.is_some();
    panel = panel.push(
        row![
            button(t("Execute Import", "Executar Importação"))
                .on_press_maybe(can_run.then_some(TagMsg::RequestExecuteImport)),
            button(t("Cancel", "Cancelar")).on_press(TagMsg::CancelPendingImport),
        ]
        .spacing(10),
    );

    container(panel).padding(10).into()
}

fn view_manual_form<'a>(form: &'a TagFormState, pt: bool, ready: bool) -> Element<'a, TagMsg> {
    let t = |en: &'a str, p: &'a str| if pt { p } else { en };
    let title = match &form.editing_original {
        Some(orig) => format!("{} '{orig}'", t("Edit Tag", "Editar Tag")),
        None => t("New Tag Record", "Novo Registro de Tag").to_string(),
    };
    let status_lbl = if pt {
        form.status.label_pt()
    } else {
        form.status.label_en()
    };

    let mut col = column![
        text(title).size(15),
        row![
            text_input(t("Tag* (e.g. PIT-1001-08)", "Tag* (ex.: PIT-1001-08)"), &form.tag)
                .on_input(TagMsg::FormTag),
            text_input(
                t("Engineering Unit (e.g. bar g)", "Unidade de Engenharia (ex.: bar g)"),
                &form.unit
            )
            .on_input(TagMsg::FormUnit),
            button(text(format!("{}: {status_lbl}", t("Status", "Status"))))
                .on_press(TagMsg::FormCycleStatus),
        ]
        .spacing(8),
        text_input(t("Description", "Descrição"), &form.description).on_input(TagMsg::FormDesc),
        row![
            text_input("LL (num ou X)", &form.ll).on_input(TagMsg::FormLl),
            text_input("L (num ou X)", &form.l).on_input(TagMsg::FormL),
            text_input("H (num ou X)", &form.h).on_input(TagMsg::FormH),
            text_input("HH (num ou X)", &form.hh).on_input(TagMsg::FormHh),
        ]
        .spacing(8),
        text(t(
            "Numeric limits must strictly satisfy LL < L < H < HH. Use 'X' for configured alarms without numeric setpoint.",
            "Limites numéricos devem obedecer estritamente LL < L < H < HH. Use 'X' para alarme configurado sem setpoint numérico."
        ))
        .size(11),
    ]
    .spacing(8);

    if !form.extra_columns.is_empty() {
        let extras_txt = form
            .extra_columns
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join(" · ");
        col = col.push(
            text(format!(
                "{}: {extras_txt}",
                t("Preserved extra columns", "Colunas extras preservadas")
            ))
            .size(11),
        );
    }

    if let Some(err) = &form.error {
        col = col.push(text(format!("{} {err}", t("[ERROR]", "[ERRO]"))).size(12));
    }

    col = col.push(
        row![
            button(t("Save Tag", "Salvar Tag")).on_press_maybe(ready.then_some(TagMsg::SaveForm)),
            button(t("Cancel", "Cancelar")).on_press(TagMsg::CancelForm),
        ]
        .spacing(10),
    );

    container(col).padding(10).into()
}

fn stat_card<'a>(label: &'a str, value: String) -> Element<'a, TagMsg> {
    container(column![text(label).size(11), text(value).size(16)].spacing(2))
        .padding(8)
        .into()
}

fn status_btn<'a>(
    current: TagStatusFilter,
    target: TagStatusFilter,
    label: &'a str,
) -> Element<'a, TagMsg> {
    let prefix = if current == target { "●" } else { "○" };
    button(text(format!("{prefix} {label}")).size(12))
        .on_press(TagMsg::FilterStatus(target))
        .into()
}

fn sort_btn<'a>(state: &'a TagsUiState, col: TagSortCol, label: &'a str) -> Element<'a, TagMsg> {
    let arrow = if state.sort_col == col {
        if state.sort_asc {
            " ▲"
        } else {
            " ▼"
        }
    } else {
        ""
    };
    button(text(format!("{label}{arrow}")).size(11))
        .on_press(TagMsg::SortBy(col))
        .into()
}

fn truncate_str(s: &str, max_chars: usize) -> String {
    let mut chars = s.chars();
    let out: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{out}…")
    } else {
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filtering_sorting_and_manual_form_validation_work() {
        let mut ui = TagsUiState {
            db: TagDatabase::new(),
            db_path: PathBuf::from("/tmp/unused_test_db.json"),
            ..TagsUiState::default()
        };

        // Cria dois tags válidos manualmente
        let mut f1 = TagFormState::empty();
        f1.tag = "PT-200".into();
        f1.description = "Pressão descarga".into();
        f1.unit = "bar g".into();
        f1.ll = "1.0".into();
        f1.l = "2.5".into();
        f1.h = "8.0".into();
        f1.hh = "10.0".into();
        ui.form = Some(f1);
        assert!(ui.commit_manual_form().is_ok());

        let mut f2 = TagFormState::empty();
        f2.tag = "TT-100".into();
        f2.description = "Temperatura entrada".into();
        f2.unit = "deg C".into();
        f2.h = "X".into();
        f2.status = TagStatus::Future;
        ui.form = Some(f2);
        assert!(ui.commit_manual_form().is_ok());

        // Rejeita inconsistência LL >= L
        let mut bad = TagFormState::empty();
        bad.tag = "LT-300".into();
        bad.unit = "%".into();
        bad.ll = "40".into();
        bad.l = "20".into();
        ui.form = Some(bad);
        assert!(ui.commit_manual_form().is_err());

        // Ordenação padrão por Tag (ascendente): PT-200 < TT-100
        let all = ui.filtered_sorted_records();
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].tag, "PT-200");
        assert_eq!(all[1].tag, "TT-100");

        // Filtro por status Active
        ui.filter_status = TagStatusFilter::Active;
        let active = ui.filtered_sorted_records();
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].tag, "PT-200");

        // Filtro por unidade
        ui.filter_status = TagStatusFilter::All;
        ui.filter_unit = "deg".into();
        let by_unit = ui.filtered_sorted_records();
        assert_eq!(by_unit.len(), 1);
        assert_eq!(by_unit[0].tag, "TT-100");
    }
}
