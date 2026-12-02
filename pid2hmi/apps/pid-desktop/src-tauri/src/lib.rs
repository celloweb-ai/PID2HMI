//! Backend Tauri v2 do PID2HMI — reutiliza 100% do motor Rust do workspace.
//!
//! Todas as operações de leitura de arquivo (CAD DXF/DWG, PDF, OCR, XLSX) e
//! exportação executam em threads de background (`tokio::task::spawn_blocking`),
//! sem jamais bloquear a UI nem usar `unwrap()`/`expect()` em código de produção.

pub mod domain;
pub mod export;
pub mod ocr;
pub mod pdf;
pub mod preview;
pub mod quality;
pub mod symbols;

use domain::{AutoAssignOptions, AutoAssignReport, Catalog, Mapping, Project};
use export::{ExportTarget, ALL_TARGETS};
use pid_tags::{
    default_database_path, export_xlsx, generate_template_xlsx, import_xlsx_bytes,
    inspect_xlsx_bytes, load_database, save_database, validate_tag_record, AlarmLimit, AlarmLimits,
    ColumnMapping, ImportAuditEntry, ImportMode, ImportOptions, ImportReport, RowError,
    SheetPreview, TagDatabase, TagRecord, TagStatus, ValidationConfig,
};
use preview::PreviewData;
use quality::QualityReport;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::RwLock;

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

struct BackendState {
    project: Project,
    staged: Option<Project>,
    staged_report: Option<AutoAssignReport>,
    registry: Vec<Mapping>,
    catalog: Catalog,
    auto_assign_on_import: bool,
    allow_isa_heuristic: bool,
    expand_registry_multiple: bool,
    tag_db: TagDatabase,
    tag_db_path: PathBuf,
    pending_xlsx: Option<PendingXlsx>,
    last_import_report: Option<ImportReportDto>,
    events: Vec<String>,
}

impl BackendState {
    fn new() -> Self {
        let tag_db_path = default_database_path();
        let tag_db = load_database(&tag_db_path).unwrap_or_default();
        Self {
            project: Project::default(),
            staged: None,
            staged_report: None,
            registry: Vec::new(),
            catalog: Catalog::default(),
            auto_assign_on_import: true,
            allow_isa_heuristic: true,
            expand_registry_multiple: false,
            tag_db,
            tag_db_path,
            pending_xlsx: None,
            last_import_report: None,
            events: vec!["PID2HMI inicializado.".to_string()],
        }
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
        }
    }

    fn stage_imported(&mut self, raw: Project) {
        if self.auto_assign_on_import {
            let options = self.auto_assign_options();
            let (assigned, report) = domain::auto_assign_hmi_and_units(
                &raw,
                &self.tag_db,
                &self.registry,
                &self.catalog,
                &options,
            );
            self.staged = Some(assigned);
            self.staged_report = Some(report);
        } else {
            self.staged = Some(raw);
            self.staged_report = None;
        }
    }

    fn snapshot(&self) -> AppSnapshot {
        let quality = QualityReport::compute(&self.project, &self.registry, &self.catalog);
        let preview = preview::build_preview_data(&self.project);
        let tag_records: Vec<TagRecord> = self.tag_db.iter().cloned().collect();
        let audit_log = self.tag_db.audit_log.clone();
        let last_tag_import = self.tag_db.last_import_at.clone();

        AppSnapshot {
            project: self.project.clone(),
            staged: self.staged.clone(),
            staged_report: self.staged_report.clone(),
            registry: self.registry.clone(),
            catalog: self.catalog.clone(),
            auto_assign_on_import: self.auto_assign_on_import,
            allow_isa_heuristic: self.allow_isa_heuristic,
            expand_registry_multiple: self.expand_registry_multiple,
            quality,
            preview,
            tag_records,
            tag_db_count: self.tag_db.len(),
            last_tag_import,
            audit_log,
            last_import_report: self.last_import_report.clone(),
            events: self.events.clone(),
            ocr_enabled: pid_ocr::ocr_backend_enabled(),
        }
    }
}

pub struct ManagedState(RwLock<BackendState>);

impl ManagedState {
    pub fn new() -> Self {
        Self(RwLock::new(BackendState::new()))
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
    pub staged: Option<Project>,
    pub staged_report: Option<AutoAssignReport>,
    pub registry: Vec<Mapping>,
    pub catalog: Catalog,
    pub auto_assign_on_import: bool,
    pub allow_isa_heuristic: bool,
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
    pub is_directory: bool,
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
    pub decision: String,
}

fn parse_tag_status(raw: &str) -> TagStatus {
    match raw.trim().to_ascii_lowercase().as_str() {
        "active" | "ativo" => TagStatus::Active,
        "inactive" | "inativo" => TagStatus::Inactive,
        "struck" | "tachado" => TagStatus::Struck,
        "future" | "futuro" => TagStatus::Future,
        other => TagStatus::Custom(other.to_string()),
    }
}

#[tauri::command]
async fn get_state(state: tauri::State<'_, ManagedState>) -> Result<AppSnapshot, String> {
    Ok(state.0.read().await.snapshot())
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
            is_directory: t.is_folder_bundle(),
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
    s.project.name = name;
    Ok(s.snapshot())
}

#[tauri::command]
async fn set_auto_assign_settings(
    auto_assign_on_import: bool,
    allow_isa_heuristic: bool,
    expand_registry_multiple: bool,
    state: tauri::State<'_, ManagedState>,
) -> Result<AppSnapshot, String> {
    let mut s = state.0.write().await;
    s.auto_assign_on_import = auto_assign_on_import;
    s.allow_isa_heuristic = allow_isa_heuristic;
    s.expand_registry_multiple = expand_registry_multiple;
    Ok(s.snapshot())
}

async fn import_cad_from_path_inner(
    path: PathBuf,
    state: &tauri::State<'_, ManagedState>,
) -> Result<AppSnapshot, String> {
    let parsed = tokio::task::spawn_blocking(move || domain::parse_cad_file(&path))
        .await
        .map_err(|e| format!("CAD worker failed: {e}"))??;
    let mut s = state.0.write().await;
    let count = parsed.instruments.len();
    let name = parsed.name.clone();
    s.stage_imported(parsed);
    s.log(format!("CAD '{name}' importado ({count} candidatos)."));
    Ok(s.snapshot())
}

#[tauri::command]
async fn pick_and_import_cad(
    state: tauri::State<'_, ManagedState>,
) -> Result<Option<AppSnapshot>, String> {
    let Some(file) = rfd::AsyncFileDialog::new()
        .add_filter("CAD (DXF / DWG)", &["dxf", "dwg"])
        .pick_file()
        .await
    else {
        return Ok(None);
    };
    let snap = import_cad_from_path_inner(file.path().to_path_buf(), &state).await?;
    Ok(Some(snap))
}

#[tauri::command]
async fn import_cad_path(
    path: String,
    state: tauri::State<'_, ManagedState>,
) -> Result<AppSnapshot, String> {
    import_cad_from_path_inner(PathBuf::from(path), &state).await
}

async fn import_pdf_from_path_inner(
    path: PathBuf,
    state: &tauri::State<'_, ManagedState>,
) -> Result<AppSnapshot, String> {
    let parsed = tokio::task::spawn_blocking(move || pdf::import(&path))
        .await
        .map_err(|e| format!("PDF worker failed: {e}"))??;
    let mut s = state.0.write().await;
    let count = parsed.instruments.len();
    let name = parsed.name.clone();
    s.stage_imported(parsed);
    s.log(format!("PDF '{name}' processado ({count} candidatos)."));
    Ok(s.snapshot())
}

#[tauri::command]
async fn pick_and_import_pdf(
    state: tauri::State<'_, ManagedState>,
) -> Result<Option<AppSnapshot>, String> {
    let Some(file) = rfd::AsyncFileDialog::new()
        .add_filter("PDF", &["pdf"])
        .pick_file()
        .await
    else {
        return Ok(None);
    };
    let snap = import_pdf_from_path_inner(file.path().to_path_buf(), &state).await?;
    Ok(Some(snap))
}

#[tauri::command]
async fn import_pdf_path(
    path: String,
    state: tauri::State<'_, ManagedState>,
) -> Result<AppSnapshot, String> {
    import_pdf_from_path_inner(PathBuf::from(path), &state).await
}

async fn import_ocr_from_path_inner(
    path: PathBuf,
    state: &tauri::State<'_, ManagedState>,
) -> Result<AppSnapshot, String> {
    let parsed = tokio::task::spawn_blocking(move || ocr::import_scanned_image(&path))
        .await
        .map_err(|e| format!("OCR worker failed: {e}"))??;
    let mut s = state.0.write().await;
    let count = parsed.instruments.len();
    let name = parsed.name.clone();
    s.stage_imported(parsed);
    s.log(format!("OCR '{name}' processado ({count} candidatos)."));
    Ok(s.snapshot())
}

#[tauri::command]
async fn pick_and_import_ocr(
    state: tauri::State<'_, ManagedState>,
) -> Result<Option<AppSnapshot>, String> {
    let Some(file) = rfd::AsyncFileDialog::new()
        .add_filter(
            "Scanned P&ID Image",
            &["png", "jpg", "jpeg", "tif", "tiff", "bmp", "webp"],
        )
        .pick_file()
        .await
    else {
        return Ok(None);
    };
    let snap = import_ocr_from_path_inner(file.path().to_path_buf(), &state).await?;
    Ok(Some(snap))
}

#[tauri::command]
async fn import_ocr_path(
    path: String,
    state: tauri::State<'_, ManagedState>,
) -> Result<AppSnapshot, String> {
    import_ocr_from_path_inner(PathBuf::from(path), &state).await
}

#[tauri::command]
async fn import_dropped_file(
    path: String,
    state: tauri::State<'_, ManagedState>,
) -> Result<AppSnapshot, String> {
    let ext = Path::new(&path)
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    match ext.as_str() {
        "dxf" | "dwg" => import_cad_from_path_inner(PathBuf::from(path), &state).await,
        "pdf" => import_pdf_from_path_inner(PathBuf::from(path), &state).await,
        "png" | "jpg" | "jpeg" | "tif" | "tiff" | "bmp" | "webp" => {
            import_ocr_from_path_inner(PathBuf::from(path), &state).await
        }
        "csv" => load_registry_from_path_inner(PathBuf::from(path), &state).await,
        "json" => load_units_from_path_inner(PathBuf::from(path), &state).await,
        _ => Err(format!(
            "Formato '.{ext}' não suportado na área de importação. Use DXF, DWG, PDF, PNG/JPG/TIFF, CSV ou JSON (para Excel .xlsx, use a aba Base de Tags)."
        )),
    }
}

#[tauri::command]
async fn confirm_staged(state: tauri::State<'_, ManagedState>) -> Result<AppSnapshot, String> {
    let mut s = state.0.write().await;
    if let Some(proj) = s.staged.take() {
        s.staged_report = None;
        let count = proj.instruments.len();
        s.project = proj;
        s.log(format!(
            "Substituição do projeto confirmada ({count} tags)."
        ));
    }
    Ok(s.snapshot())
}

#[tauri::command]
async fn cancel_staged(state: tauri::State<'_, ManagedState>) -> Result<AppSnapshot, String> {
    let mut s = state.0.write().await;
    s.staged = None;
    s.staged_report = None;
    s.log("Substituição pendente cancelada.");
    Ok(s.snapshot())
}

#[tauri::command]
async fn run_auto_assign(state: tauri::State<'_, ManagedState>) -> Result<AppSnapshot, String> {
    let mut s = state.0.write().await;
    if s.project.instruments.is_empty() {
        return Err("Nenhum instrumento carregado no projeto atual.".into());
    }
    let options = s.auto_assign_options();
    let (assigned, report) =
        domain::auto_assign_hmi_and_units(&s.project, &s.tag_db, &s.registry, &s.catalog, &options);
    s.log(format!(
        "Atribuição automática: {}/{} funções HMI, {}/{} unidades (Base: {} · Registro: {} · ISA-5.1: {}).",
        report.functions_assigned,
        report.total,
        report.units_assigned,
        report.total,
        report.from_tag_db,
        report.from_registry,
        report.from_isa_heuristic
    ));
    s.staged = Some(assigned);
    s.staged_report = Some(report);
    Ok(s.snapshot())
}

#[tauri::command]
async fn run_registry_mapping(
    state: tauri::State<'_, ManagedState>,
) -> Result<AppSnapshot, String> {
    let mut s = state.0.write().await;
    let enriched = domain::enrich(&s.project, &s.registry, s.expand_registry_multiple);
    s.staged = Some(enriched);
    s.staged_report = None;
    s.log("Prévia de mapeamento estrito pelo Registro HMI pronta.");
    Ok(s.snapshot())
}

#[tauri::command]
async fn update_instrument(
    input: UpdateInstrumentInput,
    state: tauri::State<'_, ManagedState>,
) -> Result<AppSnapshot, String> {
    let mut s = state.0.write().await;
    let catalog = s.catalog.clone();
    let Some(inst) = s.project.instruments.get_mut(input.index) else {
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
    let changed_assignment = inst.function != next_fn || inst.unit != next_unit;
    inst.function = next_fn;
    inst.unit = next_unit;
    inst.description = next_desc;
    inst.decision = match input.decision.as_str() {
        "accepted" => "accepted".into(),
        "rejected" => "rejected".into(),
        _ => "pending".into(),
    };
    if changed_assignment {
        inst.assignment_source = "manual".into();
    }
    let tag = inst.tag.clone();
    let dec = inst.decision.clone();
    s.log(format!("Instrumento {tag} atualizado ({dec})."));
    Ok(s.snapshot())
}

#[tauri::command]
async fn bulk_set_decision(
    indices: Vec<usize>,
    decision: String,
    state: tauri::State<'_, ManagedState>,
) -> Result<AppSnapshot, String> {
    let normalized = match decision.as_str() {
        "accepted" => "accepted",
        "rejected" => "rejected",
        _ => "pending",
    };
    let mut s = state.0.write().await;
    let mut count = 0usize;
    for idx in indices {
        if let Some(inst) = s.project.instruments.get_mut(idx) {
            inst.decision = normalized.to_string();
            count += 1;
        }
    }
    s.log(format!(
        "Decisão em lote aplicada: {count} tag(s) marcados como '{normalized}'."
    ));
    Ok(s.snapshot())
}

async fn load_registry_from_path_inner(
    path: PathBuf,
    state: &tauri::State<'_, ManagedState>,
) -> Result<AppSnapshot, String> {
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
    s.registry.clear();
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
    include_metadata: bool,
    state: tauri::State<'_, ManagedState>,
) -> Result<Option<String>, String> {
    let project = state.0.read().await.project.clone();
    let result =
        export::export_via_dialog(project, target, accepted_only, include_metadata).await?;
    if let Some(summary) = &result {
        let mut s = state.0.write().await;
        s.log(format!("Exportado: {summary}"));
    }
    Ok(result)
}

// --- Tag Database (.xlsx) Commands ---

async fn inspect_xlsx_from_path_inner(
    path: PathBuf,
    state: &tauri::State<'_, ManagedState>,
) -> Result<XlsxInspectDto, String> {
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

    let dto = XlsxInspectDto {
        file_name: file_name.clone(),
        preview: preview.into(),
    };
    let mut s = state.0.write().await;
    s.pending_xlsx = Some(PendingXlsx { file_name, bytes });
    Ok(dto)
}

#[tauri::command]
async fn pick_and_inspect_xlsx(
    state: tauri::State<'_, ManagedState>,
) -> Result<Option<XlsxInspectDto>, String> {
    let Some(file) = rfd::AsyncFileDialog::new()
        .add_filter("Planilha Excel (.xlsx)", &["xlsx"])
        .pick_file()
        .await
    else {
        return Ok(None);
    };
    let dto = inspect_xlsx_from_path_inner(file.path().to_path_buf(), &state).await?;
    Ok(Some(dto))
}

#[tauri::command]
async fn inspect_xlsx_path(
    path: String,
    state: tauri::State<'_, ManagedState>,
) -> Result<XlsxInspectDto, String> {
    inspect_xlsx_from_path_inner(PathBuf::from(path), &state).await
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
        let _ = save_database(&db, &db_path);
        Ok::<_, String>((db, report))
    })
    .await
    .map_err(|e| format!("XLSX import worker failed: {e}"))??;

    let mut s = state.0.write().await;
    s.tag_db = updated_db;
    s.pending_xlsx = None;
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
        let trimmed = ft.trim();
        if !trimmed.is_empty() {
            extra.insert("Function Tag".into(), trimmed.to_string());
        } else {
            extra.remove("Function Tag");
        }
    }
    let mut rec = TagRecord::new(
        tag.clone(),
        input.description.trim(),
        input.engineering_unit.trim(),
        alarms,
        "manual",
        parse_tag_status(&input.status),
    );
    rec.extra_columns = extra;
    validate_tag_record(&rec, &ValidationConfig::default()).map_err(|e| e.to_string())?;

    let (db_clone, db_path) = {
        let mut s = state.0.write().await;
        if let Some(orig) = input.original_tag.filter(|o| o != &tag) {
            let _ = s.tag_db.remove(&orig);
        }
        s.tag_db.upsert_validated(rec);
        s.log(format!("Tag '{tag}' salvo na base de tags."));
        (s.tag_db.clone(), s.tag_db_path.clone())
    };
    let _ = tokio::task::spawn_blocking(move || save_database(&db_clone, &db_path)).await;
    Ok(state.0.read().await.snapshot())
}

#[tauri::command]
async fn delete_tag_record(
    tag: String,
    state: tauri::State<'_, ManagedState>,
) -> Result<AppSnapshot, String> {
    let (db_clone, db_path) = {
        let mut s = state.0.write().await;
        s.tag_db.remove(&tag).map_err(|e| e.to_string())?;
        s.log(format!("Tag '{tag}' removido da base de tags."));
        (s.tag_db.clone(), s.tag_db_path.clone())
    };
    let _ = tokio::task::spawn_blocking(move || save_database(&db_clone, &db_path)).await;
    Ok(state.0.read().await.snapshot())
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
    let (enriched, matched) = domain::enrich_from_tag_database(&s.project, &s.tag_db);
    s.project = enriched;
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
    let records: Vec<&TagRecord> = if tags.is_empty() {
        s.tag_db.iter().take(200).collect()
    } else {
        tags.iter()
            .filter_map(|t| s.tag_db.get(t))
            .take(200)
            .collect()
    };
    if records.is_empty() {
        return Err("Nenhum tag disponível na base para gerar a tela.".into());
    }
    let count = records.len();
    let proj = domain::project_from_tag_records("Tela Normalizada (Base de Tags)", &records);
    s.project = proj;
    s.staged = None;
    s.staged_report = None;
    s.log(format!(
        "Tela normalizada gerada a partir da Base de Tags ({count} instrumentos)."
    ));
    Ok(s.snapshot())
}

/// Inicia a aplicação desktop Tauri v2.
pub fn run() {
    let result = tauri::Builder::default()
        .manage(ManagedState::new())
        .invoke_handler(tauri::generate_handler![
            get_state,
            get_static_metadata,
            set_project_name,
            set_auto_assign_settings,
            pick_and_import_cad,
            import_cad_path,
            pick_and_import_pdf,
            import_pdf_path,
            pick_and_import_ocr,
            import_ocr_path,
            import_dropped_file,
            confirm_staged,
            cancel_staged,
            run_auto_assign,
            run_registry_mapping,
            update_instrument,
            bulk_set_decision,
            pick_and_load_registry,
            pick_and_load_units,
            export_project,
            pick_and_inspect_xlsx,
            inspect_xlsx_path,
            switch_xlsx_sheet,
            commit_xlsx_import,
            cancel_xlsx_import,
            upsert_tag_record,
            delete_tag_record,
            export_tags_xlsx,
            download_tags_template,
            enrich_project_from_db,
            generate_screen_from_tags,
        ])
        .run(tauri::generate_context!());

    if let Err(err) = result {
        eprintln!("Erro fatal ao iniciar PID2HMI Desktop: {err}");
    }
}
