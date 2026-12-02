mod domain;
mod export;
mod ocr;
mod pdf;
mod preview;
mod quality;
mod symbols;
mod tags_ui;

use domain::{AutoAssignOptions, AutoAssignReport, Catalog, Mapping, Project};
use export::{ExportTarget, ALL_TARGETS};
use iced::widget::{
    button, canvas, checkbox, column, container, image, row, scrollable, text, text_input, Column,
};
use iced::{Element, Length, Task, Theme};
use preview::{PreviewCanvas, PreviewEvent, PreviewLayout, PreviewState, RenderedSvg};
use quality::{QualityReport, UnitConflictKind};
use std::sync::Arc;
use symbols::{SymbolFilter, THIRD_PARTY_CREDITS};
use tags_ui::{
    FeedbackKind, PendingConfirmation, PendingXlsxImport, TagFormState, TagMsg, TagsUiState,
};

#[derive(Debug, Clone, Copy, PartialEq)]
enum Page {
    Overview,
    Projects,
    Import,
    Review,
    TagDatabase,
    Registry,
    Units,
    Symbols,
    Mapping,
    Preview,
    Export,
    Quality,
    Activity,
    Settings,
}
const PAGES: [(Page, &str, &str); 14] = [
    (Page::Overview, "Overview", "Visão geral"),
    (Page::Projects, "Projects", "Projetos"),
    (Page::Import, "Import DXF / PDF", "Importar DXF / PDF"),
    (Page::Review, "Review", "Revisão"),
    (Page::TagDatabase, "Tag database", "Base de Tags"),
    (Page::Registry, "HMI registry", "Registro HMI"),
    (Page::Units, "Unit catalog", "Catálogo de unidades"),
    (Page::Symbols, "Symbols", "Símbolos"),
    (Page::Mapping, "Mapping", "Mapeamento"),
    (Page::Preview, "Preview", "Prévia"),
    (Page::Export, "Export", "Exportar"),
    (Page::Quality, "Quality", "Qualidade"),
    (Page::Activity, "Activity", "Atividade"),
    (Page::Settings, "Settings & About", "Configurações e Sobre"),
];
#[derive(Debug, Clone, Copy)]
enum Kind {
    Dxf,
    Registry,
    Units,
}
#[derive(Debug, Clone)]
enum LoadedPayload {
    Cad(Project),
    Registry(Vec<Mapping>),
    Units(Catalog),
}
#[derive(Debug, Clone)]
enum Msg {
    Nav(Page),
    Language,
    Theme,
    Search(String),
    Name(String),
    Select(usize),
    InspectInReview(usize),
    Decision(&'static str),
    Open(Kind),
    Loaded(Result<Option<LoadedPayload>, String>),
    OpenPdf,
    PdfLoaded(Result<Option<Project>, String>),
    OpenOcr,
    OcrLoaded(Result<Option<Project>, String>),
    Confirm,
    Cancel,
    Expand(bool),
    ToggleAutoAssign(bool),
    ToggleIsaHeuristic(bool),
    AutoAssignNow,
    Map,
    Accepted(bool),
    ExportSelectTarget(ExportTarget),
    ExportIncludeMetadata(bool),
    ExportRun,
    ExportFinished(Result<Option<String>, String>),
    Preview(PreviewEvent),
    PreviewZoomIn,
    PreviewZoomOut,
    PreviewResetView,
    PreviewToggleLayer(String),
    PreviewToggleSvg(bool),
    PreviewToggleVectors(bool),
    PreviewToggleGrid(bool),
    PreviewSvgRendered(u64, Result<RenderedSvg, String>),
    SymbolFilterChanged(SymbolFilter),
    SymbolSearch(String),
    SymbolSelect(&'static str),
    SymbolPreviewRendered(u64, Result<RenderedSvg, String>),
    Tags(TagMsg),
}
struct App {
    page: Page,
    pt: bool,
    dark: bool,
    project: Project,
    registry: Vec<Mapping>,
    catalog: Catalog,
    query: String,
    selected: Option<usize>,
    status: String,
    events: Vec<String>,
    busy: bool,
    staged: Option<Project>,
    staged_report: Option<AutoAssignReport>,
    auto_assign_on_import: bool,
    allow_isa_heuristic: bool,
    expand: bool,
    accepted_only: bool,
    export_target: ExportTarget,
    export_include_metadata: bool,
    preview: PreviewState,
    preview_layout: Arc<PreviewLayout>,
    symbol_filter: SymbolFilter,
    symbol_query: String,
    selected_symbol_id: &'static str,
    symbol_preview: Option<RenderedSvg>,
    symbol_preview_rev: u64,
    tags_ui: TagsUiState,
}
impl Default for App {
    fn default() -> Self {
        Self {
            page: Page::Overview,
            pt: false,
            dark: true,
            project: Project::default(),
            registry: vec![],
            catalog: Catalog::default(),
            query: String::new(),
            selected: None,
            status: String::new(),
            events: vec![],
            busy: false,
            staged: None,
            staged_report: None,
            auto_assign_on_import: true,
            allow_isa_heuristic: true,
            expand: false,
            accepted_only: true,
            export_target: ExportTarget::FuxaSvg,
            export_include_metadata: true,
            preview: PreviewState::default(),
            preview_layout: Arc::new(PreviewLayout::default()),
            symbol_filter: SymbolFilter::All,
            symbol_query: String::new(),
            selected_symbol_id: "fuxa-centrifugal-pump",
            symbol_preview: None,
            symbol_preview_rev: 0,
            tags_ui: TagsUiState::default(),
        }
    }
}
impl App {
    fn t<'a>(&self, en: &'a str, pt: &'a str) -> &'a str {
        if self.pt {
            pt
        } else {
            en
        }
    }
    fn theme(&self) -> Theme {
        if self.dark {
            Theme::Dark
        } else {
            Theme::Light
        }
    }
    fn log(&mut self, message: String) {
        self.status = message.clone();
        self.events.push(message);
    }
    fn auto_assign_options(&self) -> AutoAssignOptions {
        AutoAssignOptions {
            allow_isa_heuristic: self.allow_isa_heuristic,
            expand_registry_multiple: self.expand,
        }
    }
    fn stage_imported_project(&mut self, project: Project) {
        if self.auto_assign_on_import {
            let options = self.auto_assign_options();
            let (assigned, report) = domain::auto_assign_hmi_and_units(
                &project,
                &self.tags_ui.db,
                &self.registry,
                &self.catalog,
                &options,
            );
            self.staged = Some(assigned);
            self.staged_report = Some(report);
        } else {
            self.staged = Some(project);
            self.staged_report = None;
        }
    }
    fn assignment_source_label(&self, src: &str) -> String {
        if src.is_empty() {
            return "—".into();
        }
        src.split('+')
            .map(|part| match part {
                "tag_db" => self.t("Tag DB", "Base de Tags"),
                "registry" => self.t("Registry", "Registro"),
                "isa_heuristic" => "ISA-5.1",
                "manual" => self.t("Manual", "Manual"),
                other => other,
            })
            .collect::<Vec<_>>()
            .join(" + ")
    }
    fn refresh_preview(&mut self) -> Task<Msg> {
        let layout = preview::build_layout(&self.project);
        self.preview.sync_layers(&layout.layers);
        self.preview.clear_all_caches();
        let svg = preview::build_preview_svg(&layout, &self.preview.hidden_layers, self.dark);
        self.preview.svg_source = svg.clone();
        self.preview.svg_error = None;
        self.preview_layout = Arc::new(layout);

        if self.project.instruments.is_empty() {
            self.preview.rendered_svg = None;
            self.preview.rendering_svg = false;
            return Task::none();
        }

        let revision = self.preview.next_revision();
        self.preview.rendering_svg = true;
        Task::perform(
            preview::rasterize_svg_async(revision, svg, 1280),
            |(r, res)| Msg::PreviewSvgRendered(r, res),
        )
    }
    fn refresh_symbol_preview(&mut self) -> Task<Msg> {
        let Some(sym) = symbols::find_symbol(self.selected_symbol_id) else {
            self.symbol_preview = None;
            return Task::none();
        };
        self.symbol_preview_rev = self.symbol_preview_rev.saturating_add(1);
        let rev = self.symbol_preview_rev;
        let svg = sym.svg.to_string();
        Task::perform(preview::rasterize_svg_async(rev, svg, 220), |(r, res)| {
            Msg::SymbolPreviewRendered(r, res)
        })
    }
    fn update(&mut self, message: Msg) -> Task<Msg> {
        match message {
            Msg::Nav(p) => {
                self.page = p;
                self.query.clear();
                if p == Page::Preview
                    && !self.project.instruments.is_empty()
                    && self.preview.rendered_svg.is_none()
                    && !self.preview.rendering_svg
                {
                    return self.refresh_preview();
                }
                if p == Page::Symbols && self.symbol_preview.is_none() {
                    return self.refresh_symbol_preview();
                }
            }
            Msg::Language => self.pt = !self.pt,
            Msg::Theme => {
                self.dark = !self.dark;
                return self.refresh_preview();
            }
            Msg::Search(s) => self.query = s,
            Msg::Name(s) => self.project.name = s,
            Msg::Select(n) => {
                self.selected = Some(n);
                self.preview.clear_overlay();
            }
            Msg::InspectInReview(n) => {
                self.selected = Some(n);
                self.page = Page::Review;
                self.query.clear();
                self.preview.clear_overlay();
            }
            Msg::Expand(b) => self.expand = b,
            Msg::ToggleAutoAssign(b) => self.auto_assign_on_import = b,
            Msg::ToggleIsaHeuristic(b) => self.allow_isa_heuristic = b,
            Msg::AutoAssignNow => {
                if !self.busy && self.staged.is_none() && !self.project.instruments.is_empty() {
                    let options = self.auto_assign_options();
                    let (assigned, report) = domain::auto_assign_hmi_and_units(
                        &self.project,
                        &self.tags_ui.db,
                        &self.registry,
                        &self.catalog,
                        &options,
                    );
                    let msg = if self.pt {
                        format!(
                            "Atribuição automática pronta: {}/{} funções HMI, {}/{} unidades (Base: {} · Registro: {} · ISA-5.1: {}). Confirme a substituição.",
                            report.functions_assigned,
                            report.total,
                            report.units_assigned,
                            report.total,
                            report.from_tag_db,
                            report.from_registry,
                            report.from_isa_heuristic,
                        )
                    } else {
                        format!(
                            "Auto-assignment preview ready: {}/{} HMI functions, {}/{} units (Tag DB: {} · Registry: {} · ISA-5.1: {}). Confirm replacement.",
                            report.functions_assigned,
                            report.total,
                            report.units_assigned,
                            report.total,
                            report.from_tag_db,
                            report.from_registry,
                            report.from_isa_heuristic,
                        )
                    };
                    self.staged = Some(assigned);
                    self.staged_report = Some(report);
                    self.log(msg);
                }
            }
            Msg::Accepted(b) => self.accepted_only = b,
            Msg::Decision(d) => {
                if let Some(n) = self.selected {
                    if let Some(i) = self.project.instruments.get_mut(n) {
                        i.decision = d.into();
                    }
                    self.log(format!(
                        "{}: {d}",
                        self.t("Review decision", "Decisão de revisão")
                    ));
                    return self.refresh_preview();
                }
            }
            Msg::OpenPdf => {
                if self.busy || self.staged.is_some() {
                    return Task::none();
                }
                self.busy = true;
                return Task::perform(pdf::choose(), Msg::PdfLoaded);
            }
            Msg::PdfLoaded(result) => {
                self.busy = false;
                match result {
                    Ok(Some(p)) => {
                        self.stage_imported_project(p);
                        self.log(self.t("PDF preview ready. Confirm replacement; spatial matches and compounds require review.", "Prévia PDF pronta. Confirme a substituição; associações espaciais e tags compostas exigem revisão.").into());
                    }
                    Ok(None) => {}
                    Err(e) => self.log(e),
                }
            }
            Msg::OpenOcr => {
                if self.busy || self.staged.is_some() {
                    return Task::none();
                }
                self.busy = true;
                return Task::perform(ocr::choose_scanned_image(), Msg::OcrLoaded);
            }
            Msg::OcrLoaded(result) => {
                self.busy = false;
                match result {
                    Ok(Some(p)) => {
                        self.stage_imported_project(p);
                        self.log(
                            self.t(
                                "OCR (PP-OCRv5 + textline orientation) preview ready. Confirm replacement and review rotated tags.",
                                "Prévia OCR (PP-OCRv5 + orientação de linha) pronta. Confirme a substituição e revise as tags rotacionadas.",
                            )
                            .into(),
                        );
                    }
                    Ok(None) => {}
                    Err(e) => self.log(e),
                }
            }
            Msg::Open(kind) => {
                if self.busy || self.staged.is_some() {
                    return Task::none();
                }
                self.busy = true;
                let catalog = self.catalog.clone();
                return Task::perform(open_and_parse(kind, catalog), Msg::Loaded);
            }
            Msg::Loaded(result) => {
                self.busy = false;
                match result {
                    Err(e) => self.log(e),
                    Ok(None) => {}
                    Ok(Some(LoadedPayload::Cad(project))) => {
                        self.stage_imported_project(project);
                        self.log(
                            self.t(
                                "CAD file parsed in background. Confirm replacement.",
                                "Arquivo CAD processado em segundo plano. Confirme a substituição.",
                            )
                            .into(),
                        );
                    }
                    Ok(Some(LoadedPayload::Registry(rows))) => {
                        self.registry = rows;
                        self.log(
                            self.t("HMI registry CSV loaded.", "CSV do registro HMI carregado.")
                                .into(),
                        );
                    }
                    Ok(Some(LoadedPayload::Units(catalog))) => {
                        self.catalog = catalog;
                        self.registry.clear();
                        self.log(
                            self.t(
                                "Unit catalog replaced (registry cleared; project mappings preserved).",
                                "Catálogo de unidades substituído (registro limpo; vínculos do projeto preservados).",
                            )
                            .into(),
                        );
                    }
                }
            }
            Msg::Confirm => {
                if self.busy {
                    return Task::none();
                }
                if let Some(p) = self.staged.take() {
                    self.staged_report = None;
                    self.project = p;
                    self.selected = None;
                    self.preview.reset_view();
                    self.page = Page::Review;
                    self.log(
                        self.t(
                            "Project replacement confirmed",
                            "Substituição do projeto confirmada",
                        )
                        .into(),
                    );
                    return self.refresh_preview();
                }
            }
            Msg::Cancel => {
                self.staged = None;
                self.staged_report = None;
            }
            Msg::Map => {
                if !self.busy && self.staged.is_none() {
                    self.staged = Some(domain::enrich(&self.project, &self.registry, self.expand));
                    self.staged_report = None;
                    self.log(
                        self.t(
                            "Registry mapping preview ready. Confirm replacement.",
                            "Prévia de vínculos do registro pronta. Confirme a substituição.",
                        )
                        .into(),
                    );
                }
            }
            Msg::ExportSelectTarget(target) => {
                self.export_target = target;
            }
            Msg::ExportIncludeMetadata(include) => {
                self.export_include_metadata = include;
            }
            Msg::ExportRun => {
                if self.busy {
                    return Task::none();
                }
                self.busy = true;
                return Task::perform(
                    export::export_via_dialog(
                        self.project.clone(),
                        self.export_target,
                        self.accepted_only,
                        self.export_include_metadata,
                    ),
                    Msg::ExportFinished,
                );
            }
            Msg::ExportFinished(result) => {
                self.busy = false;
                match result {
                    Ok(Some(summary)) => {
                        self.log(format!("{}: {summary}", self.t("Exported", "Exportado")))
                    }
                    Ok(None) => {}
                    Err(e) => self.log(e),
                }
            }
            Msg::Preview(event) => match event {
                PreviewEvent::Pan(delta) => self.preview.apply_pan(delta),
                PreviewEvent::ZoomAt {
                    factor,
                    anchor,
                    bounds,
                } => self.preview.apply_zoom_at(factor, anchor, bounds),
                PreviewEvent::Select(idx) => {
                    self.selected = Some(idx);
                    self.preview.clear_overlay();
                }
            },
            Msg::PreviewZoomIn => self.preview.apply_zoom_centered(1.25),
            Msg::PreviewZoomOut => self.preview.apply_zoom_centered(1.0 / 1.25),
            Msg::PreviewResetView => self.preview.reset_view(),
            Msg::PreviewToggleLayer(layer) => {
                self.preview.toggle_layer(&layer);
                let svg = preview::build_preview_svg(
                    &self.preview_layout,
                    &self.preview.hidden_layers,
                    self.dark,
                );
                self.preview.svg_source = svg.clone();
                if !self.project.instruments.is_empty() {
                    let revision = self.preview.next_revision();
                    self.preview.rendering_svg = true;
                    return Task::perform(
                        preview::rasterize_svg_async(revision, svg, 1280),
                        |(r, res)| Msg::PreviewSvgRendered(r, res),
                    );
                }
            }
            Msg::PreviewToggleSvg(show) => {
                self.preview.show_svg_backdrop = show;
                self.preview.clear_all_caches();
            }
            Msg::PreviewToggleVectors(show) => {
                self.preview.show_vector_layers = show;
                self.preview.clear_all_caches();
            }
            Msg::PreviewToggleGrid(show) => {
                self.preview.show_grid = show;
                self.preview.clear_all_caches();
            }
            Msg::PreviewSvgRendered(rev, result) => {
                if rev != self.preview.svg_revision {
                    return Task::none();
                }
                self.preview.rendering_svg = false;
                match result {
                    Ok(rendered) => {
                        self.preview.rendered_svg = Some(rendered);
                        self.preview.svg_error = None;
                        self.preview.clear_svg_cache();
                    }
                    Err(e) => {
                        self.preview.rendered_svg = None;
                        self.preview.svg_error = Some(e);
                    }
                }
            }
            Msg::SymbolFilterChanged(filter) => {
                self.symbol_filter = filter;
                if let Some(first) = symbols::filtered_symbols(filter, &self.symbol_query).first() {
                    self.selected_symbol_id = first.id;
                    return self.refresh_symbol_preview();
                }
            }
            Msg::SymbolSearch(q) => {
                self.symbol_query = q;
            }
            Msg::SymbolSelect(id) => {
                self.selected_symbol_id = id;
                return self.refresh_symbol_preview();
            }
            Msg::SymbolPreviewRendered(rev, result) => {
                if rev != self.symbol_preview_rev {
                    return Task::none();
                }
                match result {
                    Ok(rendered) => self.symbol_preview = Some(rendered),
                    Err(e) => {
                        self.symbol_preview = None;
                        self.log(e);
                    }
                }
            }
            Msg::Tags(tag_msg) => return self.update_tags(tag_msg),
        }
        Task::none()
    }

    fn update_tags(&mut self, msg: TagMsg) -> Task<Msg> {
        match msg {
            TagMsg::SearchTag(s) => {
                self.tags_ui.search_tag = s;
                self.tags_ui.page_index = 0;
            }
            TagMsg::FilterDesc(s) => {
                self.tags_ui.filter_desc = s;
                self.tags_ui.page_index = 0;
            }
            TagMsg::FilterUnit(s) => {
                self.tags_ui.filter_unit = s;
                self.tags_ui.page_index = 0;
            }
            TagMsg::FilterStatus(st) => {
                self.tags_ui.filter_status = st;
                self.tags_ui.page_index = 0;
            }
            TagMsg::ClearFilters => {
                self.tags_ui.search_tag.clear();
                self.tags_ui.filter_desc.clear();
                self.tags_ui.filter_unit.clear();
                self.tags_ui.filter_status = tags_ui::TagStatusFilter::All;
                self.tags_ui.page_index = 0;
            }
            TagMsg::SortBy(col) => {
                if self.tags_ui.sort_col == col {
                    self.tags_ui.sort_asc = !self.tags_ui.sort_asc;
                } else {
                    self.tags_ui.sort_col = col;
                    self.tags_ui.sort_asc = true;
                }
            }
            TagMsg::PrevPage => {
                self.tags_ui.page_index = self.tags_ui.page_index.saturating_sub(1);
            }
            TagMsg::NextPage => {
                self.tags_ui.page_index = self.tags_ui.page_index.saturating_add(1);
            }
            TagMsg::OpenImportXlsx => {
                if self.busy {
                    return Task::none();
                }
                self.busy = true;
                return Task::perform(tags_ui::choose_and_inspect_xlsx(), |r| {
                    Msg::Tags(TagMsg::ImportInspected(r.map(|opt| opt.map(Box::new))))
                });
            }
            TagMsg::ImportInspected(res) => {
                self.busy = false;
                match res {
                    Ok(Some(inspected)) => {
                        let inspected = *inspected;
                        let mapping = inspected.preview.suggested_mapping.clone();
                        let needs = inspected.preview.needs_manual_mapping;
                        let rows = inspected.preview.total_rows;
                        let sheet = inspected.preview.selected_sheet.clone();
                        let fname = inspected.file_name.clone();
                        self.tags_ui.pending_import = Some(PendingXlsxImport {
                            file_name: inspected.file_name,
                            bytes: inspected.bytes,
                            preview: inspected.preview,
                            mapping,
                            mode: pid_tags::ImportMode::Merge,
                        });
                        self.tags_ui.confirm_action = None;
                        let note = if needs {
                            format!("Planilha '{fname}' (aba '{sheet}', {rows} linhas) carregada. Revise o mapeamento de colunas antes de importar.")
                        } else {
                            format!("Planilha '{fname}' (aba '{sheet}', {rows} linhas) pronta para importação.")
                        };
                        self.tags_ui.feedback = Some((
                            if needs {
                                FeedbackKind::Warning
                            } else {
                                FeedbackKind::Success
                            },
                            note.clone(),
                        ));
                        self.log(note);
                    }
                    Ok(None) => {}
                    Err(e) => {
                        self.tags_ui.feedback = Some((FeedbackKind::Error, e.clone()));
                        self.log(e);
                    }
                }
            }
            TagMsg::SelectImportSheet(sheet_name) => {
                if self.busy {
                    return Task::none();
                }
                if let Some(pending) = &self.tags_ui.pending_import {
                    self.busy = true;
                    let bytes = Arc::clone(&pending.bytes);
                    return Task::perform(tags_ui::reinspect_sheet(bytes, sheet_name), |r| {
                        Msg::Tags(TagMsg::SheetReinspected(r.map(Box::new)))
                    });
                }
            }
            TagMsg::SheetReinspected(res) => {
                self.busy = false;
                match res {
                    Ok(preview) => {
                        let preview = *preview;
                        if let Some(pending) = &mut self.tags_ui.pending_import {
                            pending.mapping = preview.suggested_mapping.clone();
                            pending.preview = preview;
                        }
                    }
                    Err(e) => {
                        self.tags_ui.feedback = Some((FeedbackKind::Error, e.clone()));
                        self.log(e);
                    }
                }
            }
            TagMsg::CycleFieldMapping(field) => {
                self.tags_ui.cycle_mapping(field);
            }
            TagMsg::SetImportMode(mode) => {
                if let Some(pending) = &mut self.tags_ui.pending_import {
                    pending.mode = mode;
                }
            }
            TagMsg::CancelPendingImport => {
                self.tags_ui.pending_import = None;
                self.tags_ui.confirm_action = None;
            }
            TagMsg::RequestExecuteImport => {
                if self.busy {
                    return Task::none();
                }
                let Some(pending) = &self.tags_ui.pending_import else {
                    return Task::none();
                };
                if pending.mode == pid_tags::ImportMode::Replace && !self.tags_ui.db.is_empty() {
                    self.tags_ui.confirm_action = Some(PendingConfirmation::ReplaceDatabase);
                    return Task::none();
                }
                return self.launch_pending_xlsx_import();
            }
            TagMsg::ImportFinished(res) => {
                self.busy = false;
                match res {
                    Ok(completed) => {
                        let completed = *completed;
                        let summary = format!(
                            "Importação concluída ({}): {} incluídos, {} atualizados, {} rejeitados. Total na base: {}.",
                            completed.report.sheet_name,
                            completed.report.inserted,
                            completed.report.updated,
                            completed.report.rejected,
                            completed.report.total_tags_after
                        );
                        let kind =
                            if completed.report.rejected > 0 || completed.save_warning.is_some() {
                                FeedbackKind::Warning
                            } else {
                                FeedbackKind::Success
                            };
                        let full_msg = match completed.save_warning {
                            Some(w) => format!("{summary} ({w})"),
                            None => summary,
                        };
                        self.tags_ui.db = completed.db;
                        self.tags_ui.last_report = Some(completed.report);
                        self.tags_ui.pending_import = None;
                        self.tags_ui.confirm_action = None;
                        self.tags_ui.page_index = 0;
                        self.tags_ui.feedback = Some((kind, full_msg.clone()));
                        self.log(full_msg);
                    }
                    Err(e) => {
                        self.tags_ui.feedback = Some((FeedbackKind::Error, e.clone()));
                        self.log(e);
                    }
                }
            }
            TagMsg::ExportXlsx => {
                if self.busy {
                    return Task::none();
                }
                self.busy = true;
                let snapshot = self.tags_ui.db.clone();
                return Task::perform(tags_ui::choose_and_export_xlsx(snapshot), |r| {
                    Msg::Tags(TagMsg::ExportXlsxFinished(r))
                });
            }
            TagMsg::ExportXlsxFinished(res) => {
                self.busy = false;
                match res {
                    Ok(Some(msg)) => {
                        self.tags_ui.feedback = Some((FeedbackKind::Success, msg.clone()));
                        self.log(msg);
                    }
                    Ok(None) => {}
                    Err(e) => {
                        self.tags_ui.feedback = Some((FeedbackKind::Error, e.clone()));
                        self.log(e);
                    }
                }
            }
            TagMsg::DownloadTemplate => {
                if self.busy {
                    return Task::none();
                }
                self.busy = true;
                return Task::perform(tags_ui::choose_and_save_template_xlsx(), |r| {
                    Msg::Tags(TagMsg::TemplateFinished(r))
                });
            }
            TagMsg::TemplateFinished(res) => {
                self.busy = false;
                match res {
                    Ok(Some(msg)) => {
                        self.tags_ui.feedback = Some((FeedbackKind::Success, msg.clone()));
                        self.log(msg);
                    }
                    Ok(None) => {}
                    Err(e) => {
                        self.tags_ui.feedback = Some((FeedbackKind::Error, e.clone()));
                        self.log(e);
                    }
                }
            }
            TagMsg::OpenNewForm => {
                self.tags_ui.form = Some(TagFormState::empty());
            }
            TagMsg::OpenEditForm(tag) => {
                if let Some(rec) = self.tags_ui.db.get(&tag) {
                    self.tags_ui.form = Some(TagFormState::from_record(rec));
                }
            }
            TagMsg::FormTag(s) => {
                if let Some(f) = &mut self.tags_ui.form {
                    f.tag = s;
                }
            }
            TagMsg::FormDesc(s) => {
                if let Some(f) = &mut self.tags_ui.form {
                    f.description = s;
                }
            }
            TagMsg::FormUnit(s) => {
                if let Some(f) = &mut self.tags_ui.form {
                    f.unit = s;
                }
            }
            TagMsg::FormLl(s) => {
                if let Some(f) = &mut self.tags_ui.form {
                    f.ll = s;
                }
            }
            TagMsg::FormL(s) => {
                if let Some(f) = &mut self.tags_ui.form {
                    f.l = s;
                }
            }
            TagMsg::FormH(s) => {
                if let Some(f) = &mut self.tags_ui.form {
                    f.h = s;
                }
            }
            TagMsg::FormHh(s) => {
                if let Some(f) = &mut self.tags_ui.form {
                    f.hh = s;
                }
            }
            TagMsg::FormCycleStatus => {
                if let Some(f) = &mut self.tags_ui.form {
                    f.status = match f.status {
                        pid_tags::TagStatus::Active => pid_tags::TagStatus::Inactive,
                        pid_tags::TagStatus::Inactive => pid_tags::TagStatus::Struck,
                        pid_tags::TagStatus::Struck => pid_tags::TagStatus::Future,
                        pid_tags::TagStatus::Future | pid_tags::TagStatus::Custom(_) => {
                            pid_tags::TagStatus::Active
                        }
                    };
                }
            }
            TagMsg::SaveForm => match self.tags_ui.commit_manual_form() {
                Ok(msg) => {
                    self.log(msg);
                    return Task::perform(
                        tags_ui::persist_db_async(
                            self.tags_ui.db.clone(),
                            self.tags_ui.db_path.clone(),
                        ),
                        |r| Msg::Tags(TagMsg::Persisted(r)),
                    );
                }
                Err(err) => {
                    self.log(err);
                }
            },
            TagMsg::CancelForm => {
                self.tags_ui.form = None;
            }
            TagMsg::RequestDeleteTag(tag) => {
                self.tags_ui.confirm_action = Some(PendingConfirmation::DeleteTag(tag));
            }
            TagMsg::CancelCriticalAction => {
                self.tags_ui.confirm_action = None;
            }
            TagMsg::ConfirmCriticalAction => {
                let Some(action) = self.tags_ui.confirm_action.take() else {
                    return Task::none();
                };
                match action {
                    PendingConfirmation::DeleteTag(tag) => match self.tags_ui.db.remove(&tag) {
                        Ok(_) => {
                            let msg = format!("Tag '{tag}' removido da base.");
                            self.tags_ui.feedback = Some((FeedbackKind::Success, msg.clone()));
                            self.log(msg);
                            return Task::perform(
                                tags_ui::persist_db_async(
                                    self.tags_ui.db.clone(),
                                    self.tags_ui.db_path.clone(),
                                ),
                                |r| Msg::Tags(TagMsg::Persisted(r)),
                            );
                        }
                        Err(e) => {
                            let msg = e.to_string();
                            self.tags_ui.feedback = Some((FeedbackKind::Error, msg.clone()));
                            self.log(msg);
                        }
                    },
                    PendingConfirmation::ReplaceDatabase => {
                        return self.launch_pending_xlsx_import();
                    }
                }
            }
            TagMsg::ToggleErrors => {
                self.tags_ui.show_errors = !self.tags_ui.show_errors;
            }
            TagMsg::ToggleAudit => {
                self.tags_ui.show_audit = !self.tags_ui.show_audit;
            }
            TagMsg::Persisted(res) => {
                if let Err(e) = res {
                    let msg = format!("Aviso de persistência local: {e}");
                    self.tags_ui.feedback = Some((FeedbackKind::Warning, msg.clone()));
                    self.log(msg);
                }
            }
            TagMsg::GenerateNormalizedScreen => {
                let filtered = self.tags_ui.filtered_sorted_records();
                if filtered.is_empty() {
                    return Task::none();
                }
                let selected: Vec<&pid_tags::TagRecord> = filtered.into_iter().take(200).collect();
                let count = selected.len();
                let proj =
                    domain::project_from_tag_records("Tela Normalizada (Base de Tags)", &selected);
                self.project = proj;
                self.selected = None;
                self.preview.reset_view();
                self.export_target = ExportTarget::NormalizedHmiSvg;
                self.page = Page::Preview;
                let msg = format!(
                    "Tela HMI normalizada gerada a partir de {count} tags da base (pronta para prévia e exportação)."
                );
                self.tags_ui.feedback = Some((FeedbackKind::Success, msg.clone()));
                self.log(msg);
                return self.refresh_preview();
            }
            TagMsg::SyncActiveProject => {
                let (enriched, matched) =
                    domain::enrich_from_tag_database(&self.project, &self.tags_ui.db);
                self.project = enriched;
                let msg = format!(
                    "Projeto sincronizado com a Base de Tags: {matched} instrumentos atualizados com descrição, unidade e limites de alarme."
                );
                self.tags_ui.feedback = Some((FeedbackKind::Success, msg.clone()));
                self.log(msg);
                return self.refresh_preview();
            }
        }
        Task::none()
    }

    fn launch_pending_xlsx_import(&mut self) -> Task<Msg> {
        let Some(pending) = &self.tags_ui.pending_import else {
            return Task::none();
        };
        self.busy = true;
        let db = self.tags_ui.db.clone();
        let db_path = self.tags_ui.db_path.clone();
        let bytes = Arc::clone(&pending.bytes);
        let file_name = pending.file_name.clone();
        let options = pid_tags::ImportOptions {
            sheet_name: Some(pending.preview.selected_sheet.clone()),
            mapping: Some(pending.mapping.clone()),
            mode: pending.mode,
            validation: pid_tags::ValidationConfig::default(),
            user: None,
        };
        Task::perform(
            tags_ui::execute_import_xlsx(db, db_path, bytes, file_name, options),
            |r| Msg::Tags(TagMsg::ImportFinished(r.map(Box::new))),
        )
    }
    fn table(&self) -> Element<'_, Msg> {
        let mut table = column![row![
            text("Tag").width(180),
            text("Function Tag").width(180),
            text(self.t("Unit / decision", "Unidade / decisão")).width(200),
            text(self.t("Source", "Origem"))
        ]
        .spacing(12)]
        .spacing(8);
        for (n, i) in self.project.instruments.iter().enumerate() {
            let src_label = self.assignment_source_label(&i.assignment_source);
            if format!("{} {} {} {}", i.tag, i.function, i.unit, src_label)
                .to_lowercase()
                .contains(&self.query.to_lowercase())
            {
                let decision = match i.decision.as_str() {
                    "accepted" => self.t("Accepted", "Aceito"),
                    "rejected" => self.t("Rejected", "Rejeitado"),
                    _ => self.t("Pending", "Pendente"),
                };
                let fn_display = if i.function.is_empty() {
                    "—"
                } else {
                    i.function.as_str()
                };
                let unit_display = if i.unit.is_empty() {
                    "—"
                } else {
                    i.unit.as_str()
                };
                table = table.push(
                    row![
                        button(text(&i.tag))
                            .on_press_maybe(self.staged.is_none().then_some(Msg::Select(n)))
                            .width(180),
                        text(fn_display).width(180),
                        text(format!("{unit_display} / {decision}")).width(200),
                        text(src_label)
                    ]
                    .spacing(12),
                );
            }
        }
        table.into()
    }
    fn view_overview(&self) -> Element<'_, Msg> {
        let accepted = self
            .project
            .instruments
            .iter()
            .filter(|i| i.decision == "accepted")
            .count();
        let pending = self
            .project
            .instruments
            .iter()
            .filter(|i| i.decision != "accepted" && i.decision != "rejected")
            .count();
        column![
            text(format!(
                "{}: {}",
                self.t("Project", "Projeto"),
                if self.project.name.is_empty() {
                    self.t("(unnamed)", "(sem nome)")
                } else {
                    self.project.name.as_str()
                }
            )),
            text(format!(
                "{}: {}",
                self.t("Instruments", "Instrumentos"),
                self.project.instruments.len()
            ))
            .size(24),
            row![
                text(format!("{}: {accepted}", self.t("Accepted", "Aceitos"))),
                text(format!("{}: {pending}", self.t("Pending", "Pendentes"))),
                text(format!(
                    "{}: {}",
                    self.t("Registry rows", "Linhas do registro"),
                    self.registry.len()
                )),
                text(format!(
                    "{}: {}",
                    self.t("Unit catalog", "Catálogo de unidades"),
                    self.catalog.units.len()
                )),
            ]
            .spacing(20),
            text(self.t(
                "Source → parser → review → registry → explicit HMI mapping → graphical SVG preview → export",
                "Origem → parser → revisão → registro → vínculo HMI explícito → prévia gráfica SVG → exportação"
            )),
            text(self.t(
                "Semantic ISA validation and commissioning require independent engineering sign-off.",
                "Validação semântica ISA e comissionamento exigem aprovação independente de engenharia."
            ))
        ]
        .spacing(18)
        .into()
    }
    fn view_quality(&self) -> Element<'_, Msg> {
        let report = QualityReport::compute(&self.project, &self.registry, &self.catalog);
        let mut c = column![
            text(self.t(
                "Engineering review & data quality metrics (live from current project, registry and unit catalog).",
                "Métricas reais de revisão e qualidade (calculadas do projeto, registro HMI e catálogo atuais)."
            )),
            row![
                container(column![
                    text(self.t("Total tags", "Total de tags")).size(12),
                    text(format!("{}", report.total)).size(24),
                ])
                .padding(12)
                .style(container::rounded_box),
                container(column![
                    text(self.t("Accepted", "Aceitos")).size(12),
                    text(format!(
                        "{} ({:.1}%)",
                        report.accepted,
                        report.accepted_pct()
                    ))
                    .size(22),
                ])
                .padding(12)
                .style(container::rounded_box),
                container(column![
                    text(self.t("Rejected", "Rejeitados")).size(12),
                    text(format!(
                        "{} ({:.1}%)",
                        report.rejected,
                        report.rejected_pct()
                    ))
                    .size(22),
                ])
                .padding(12)
                .style(container::rounded_box),
                container(column![
                    text(self.t("Pending", "Pendentes")).size(12),
                    text(format!(
                        "{} ({:.1}%)",
                        report.pending,
                        report.pending_pct()
                    ))
                    .size(22),
                ])
                .padding(12)
                .style(container::rounded_box),
            ]
            .spacing(12),
            row![
                container(column![
                    text(self.t("Mapped HMI functions", "Funções HMI vinculadas")).size(12),
                    text(format!(
                        "{} ({:.1}%)",
                        report.mapped,
                        report.mapped_pct()
                    ))
                    .size(20),
                ])
                .padding(12)
                .style(container::rounded_box),
                container(column![
                    text(self.t("Orphan tags (no HMI function)", "Tags órfãs (sem função HMI)"))
                        .size(12),
                    text(format!(
                        "{} ({} {})",
                        report.orphans.len(),
                        report.orphans_missing_in_registry,
                        self.t("absent from CSV", "ausentes no CSV")
                    ))
                    .size(20),
                ])
                .padding(12)
                .style(container::rounded_box),
                container(column![
                    text(self.t("Unit conflicts / alerts", "Conflitos / alertas de unidade"))
                        .size(12),
                    text(format!("{}", report.unit_conflicts.len())).size(20),
                ])
                .padding(12)
                .style(container::rounded_box),
            ]
            .spacing(12),
        ]
        .spacing(16);

        c = c.push(
            text(format!(
                "{} ({})",
                self.t("Orphan tags", "Tags órfãs"),
                report.orphans.len()
            ))
            .size(18),
        );
        if report.orphans.is_empty() {
            c = c.push(text(self.t(
                "No orphan tags in current project.",
                "Nenhuma tag órfã no projeto atual.",
            )));
        } else {
            for orphan in report.orphans.into_iter().take(40) {
                let badge = if orphan.missing_in_registry {
                    self.t(
                        "not in active CSV registry",
                        "ausente no registro CSV ativo",
                    )
                } else if report.registry_loaded {
                    self.t(
                        "unmapped (candidates in CSV)",
                        "sem vínculo (candidatas no CSV)",
                    )
                } else {
                    self.t(
                        "unmapped (no CSV loaded)",
                        "sem vínculo (CSV não carregado)",
                    )
                };
                c = c.push(
                    row![
                        button(text(orphan.tag))
                            .on_press(Msg::InspectInReview(orphan.index))
                            .width(180),
                        text(orphan.layer).width(160),
                        text(badge),
                    ]
                    .spacing(12),
                );
            }
        }

        c = c.push(
            text(format!(
                "{} ({})",
                self.t("Unit conflicts", "Conflitos de unidade"),
                report.unit_conflicts.len()
            ))
            .size(18),
        );
        if report.unit_conflicts.is_empty() {
            c = c.push(text(self.t(
                "No unit conflicts detected.",
                "Nenhum conflito de unidade detectado.",
            )));
        } else {
            for conflict in report.unit_conflicts.into_iter().take(40) {
                let detail = match &conflict.kind {
                    UnitConflictKind::UnknownOrNonCanonical {
                        assigned,
                        canonical: Some(canon),
                    } => format!(
                        "{}: '{}' → '{}'",
                        self.t("Non-canonical unit", "Unidade não canônica"),
                        assigned,
                        canon
                    ),
                    UnitConflictKind::UnknownOrNonCanonical {
                        assigned,
                        canonical: None,
                    } => format!(
                        "{}: '{}'",
                        self.t("Unit outside catalog", "Unidade fora do catálogo"),
                        assigned
                    ),
                    UnitConflictKind::RegistryAmbiguity { units } => format!(
                        "{}: {}",
                        self.t(
                            "Multiple active units in registry",
                            "Múltiplas unidades ativas no registro"
                        ),
                        units.join(" vs ")
                    ),
                    UnitConflictKind::RegistryMismatch {
                        assigned,
                        registry_units,
                    } => format!(
                        "{}: '{}' ≠ [{}]",
                        self.t(
                            "Assigned unit differs from registry",
                            "Unidade atribuída diverge do registro"
                        ),
                        assigned,
                        registry_units.join(", ")
                    ),
                    UnitConflictKind::MissingUnitOnAccepted => self
                        .t(
                            "Accepted tag without engineering unit",
                            "Tag aceita sem unidade de engenharia",
                        )
                        .to_string(),
                };
                c = c.push(
                    row![
                        button(text(conflict.tag))
                            .on_press(Msg::InspectInReview(conflict.index))
                            .width(180),
                        text(conflict.function).width(160),
                        text(detail),
                    ]
                    .spacing(12),
                );
            }
        }

        c.into()
    }
    fn view_preview(&self) -> Element<'_, Msg> {
        if self.project.instruments.is_empty() {
            return column![
                text(self.t(
                    "Interactive SVG + Canvas preview (resvg 0.50.0 + per-layer iced::widget::canvas::Cache).",
                    "Prévia gráfica interativa SVG + Canvas (resvg 0.50.0 + iced::widget::canvas::Cache por camada)."
                )),
                text(self.t(
                    "Import a DXF or PDF file and confirm the project to inspect layers, pan/zoom and rendered SVG.",
                    "Importe um arquivo DXF ou PDF e confirme o projeto para inspecionar camadas, pan/zoom e SVG renderizado."
                ))
            ]
            .spacing(14)
            .into();
        }

        let render_info = if self.preview.rendering_svg {
            self.t("Rendering SVG via resvg…", "Renderizando SVG via resvg…")
                .to_string()
        } else if let Some(err) = &self.preview.svg_error {
            format!("SVG error: {err}")
        } else if let Some(rendered) = &self.preview.rendered_svg {
            format!(
                "resvg {}×{} px · zoom {:.0}%",
                rendered.width,
                rendered.height,
                self.preview.zoom * 100.0
            )
        } else {
            format!("zoom {:.0}%", self.preview.zoom * 100.0)
        };

        let toolbar = row![
            button(text("+")).on_press(Msg::PreviewZoomIn),
            button(text("−")).on_press(Msg::PreviewZoomOut),
            button(text(self.t("Reset", "Resetar"))).on_press(Msg::PreviewResetView),
            checkbox(self.preview.show_svg_backdrop)
                .label(self.t("SVG (resvg)", "SVG (resvg)"))
                .on_toggle(Msg::PreviewToggleSvg),
            checkbox(self.preview.show_vector_layers)
                .label(self.t("Vector layers", "Camadas vetoriais"))
                .on_toggle(Msg::PreviewToggleVectors),
            checkbox(self.preview.show_grid)
                .label(self.t("Grid", "Grade"))
                .on_toggle(Msg::PreviewToggleGrid),
            text(render_info),
        ]
        .spacing(12);

        let mut layer_row = row![text(self.t("Layers:", "Camadas:"))].spacing(10);
        for layer in &self.preview_layout.layers {
            let visible = self.preview.is_layer_visible(layer);
            let layer_name = layer.clone();
            layer_row = layer_row.push(
                checkbox(visible)
                    .label(layer.as_str())
                    .on_toggle(move |_| Msg::PreviewToggleLayer(layer_name.clone())),
            );
        }

        let canvas_widget = canvas(PreviewCanvas {
            state: &self.preview,
            layout: Arc::clone(&self.preview_layout),
            selected: self.selected,
            dark: self.dark,
        })
        .width(Length::Fill)
        .height(Length::Fixed(480.0));

        let mut out = column![
            toolbar,
            layer_row,
            container(Element::from(canvas_widget).map(Msg::Preview))
                .padding(4)
                .style(container::rounded_box),
            text(self.t(
                "Drag to pan · Mouse wheel to zoom · Click an instrument bubble to select.",
                "Arraste para mover (pan) · Roda do mouse para zoom · Clique em uma bolha para selecionar."
            ))
            .size(12),
        ]
        .spacing(12);

        if let Some(idx) = self.selected {
            if let Some(inst) = self.project.instruments.get(idx) {
                let ready = !self.busy && self.staged.is_none();
                out = out.push(
                    container(
                        row![
                            text(format!(
                                "{} · {} · {} [{}] · ({:?}, {:?}) · {}",
                                inst.tag,
                                inst.layer,
                                if inst.function.is_empty() {
                                    "—"
                                } else {
                                    inst.function.as_str()
                                },
                                inst.unit,
                                inst.x,
                                inst.y,
                                inst.decision
                            ))
                            .width(Length::Fill),
                            button(self.t("Accept", "Aceitar"))
                                .on_press_maybe(ready.then_some(Msg::Decision("accepted"))),
                            button(self.t("Reject", "Rejeitar"))
                                .on_press_maybe(ready.then_some(Msg::Decision("rejected"))),
                            button(self.t("Review", "Revisar")).on_press(Msg::InspectInReview(idx)),
                        ]
                        .spacing(10),
                    )
                    .padding(10)
                    .style(container::rounded_box),
                );
            }
        }

        out.into()
    }
    fn view(&self) -> Element<'_, Msg> {
        let ready = !self.busy && self.staged.is_none();
        let mut nav = column![text("PID2HMI").size(26), text("ICED / DESKTOP").size(12)]
            .spacing(9)
            .padding(18)
            .width(215);
        for (p, en, pt) in PAGES {
            nav = nav.push(
                button(text(format!(
                    "{} {}",
                    if p == self.page { "›" } else { " " },
                    self.t(en, pt)
                )))
                .on_press(Msg::Nav(p))
                .width(Length::Fill),
            );
        }
        let title = PAGES
            .iter()
            .find(|p| p.0 == self.page)
            .map(|p| self.t(p.1, p.2))
            .unwrap_or("PID2HMI");
        let mut body = column![
            row![
                text(title).size(28).width(Length::Fill),
                button(self.t("PT-BR", "EN-US")).on_press(Msg::Language),
                button(self.t("Light / Dark", "Claro / Escuro")).on_press(Msg::Theme)
            ]
            .spacing(12),
            text(&self.status)
        ]
        .spacing(20)
        .padding(24)
        .width(Length::Fill);
        if self.busy {
            body = body.push(text(self.t(
                "File operation in progress…",
                "Operação de arquivo em andamento…",
            )));
        }
        if let Some(p) = &self.staged {
            let sample = p
                .instruments
                .iter()
                .take(8)
                .map(|i| {
                    if !i.function.is_empty() && !i.unit.is_empty() {
                        format!("{} → {} [{}]", i.tag, i.function, i.unit)
                    } else if !i.function.is_empty() {
                        format!("{} → {}", i.tag, i.function)
                    } else {
                        i.tag.clone()
                    }
                })
                .collect::<Vec<_>>()
                .join(", ");
            let summary_line = if let Some(r) = &self.staged_report {
                if self.pt {
                    format!(
                        "Atribuição automática: {}/{} funções HMI, {}/{} unidades (Base de Tags: {} · Registro: {} · ISA-5.1: {} · Sem atribuição: {}). Tags importadas permanecem pendentes para revisão de engenharia.",
                        r.functions_assigned,
                        r.total,
                        r.units_assigned,
                        r.total,
                        r.from_tag_db,
                        r.from_registry,
                        r.from_isa_heuristic,
                        r.unresolved,
                    )
                } else {
                    format!(
                        "Auto-assigned: {}/{} HMI functions, {}/{} units (Tag DB: {} · Registry: {} · ISA-5.1: {} · Unresolved: {}). Imported tags remain pending for engineering review.",
                        r.functions_assigned,
                        r.total,
                        r.units_assigned,
                        r.total,
                        r.from_tag_db,
                        r.from_registry,
                        r.from_isa_heuristic,
                        r.unresolved,
                    )
                }
            } else {
                self.t(
                    "Imported tags remain pending for engineering review. Automatic assignment is disabled or registry-only preview.",
                    "Tags importadas permanecem pendentes para revisão de engenharia. Atribuição automática desativada ou prévia somente do registro.",
                )
                .to_string()
            };
            body = body.push(
                container(
                    column![
                        text(format!(
                            "{}: {} · {}",
                            self.t(
                                "Pending replacement — records",
                                "Substituição pendente — registros"
                            ),
                            p.instruments.len(),
                            p.name
                        )),
                        text(sample),
                        text(summary_line),
                        row![
                            button(self.t("Confirm replacement", "Confirmar substituição"))
                                .on_press(Msg::Confirm),
                            button(self.t("Cancel", "Cancelar")).on_press(Msg::Cancel)
                        ]
                        .spacing(12)
                    ]
                    .spacing(10),
                )
                .padding(16)
                .style(container::rounded_box),
            );
        }
        let content: Element<'_, Msg> = match self.page {
            Page::Overview => self.view_overview(),
            Page::Quality => self.view_quality(),
            Page::Projects => column![
                text_input(self.t("Project name", "Nome do projeto"), &self.project.name)
                    .on_input(Msg::Name),
                text(self.t(
                    "One in-memory project. Save JSON before replacing it.",
                    "Um projeto em memória. Salve JSON antes de substituí-lo."
                ))
            ]
            .spacing(12)
            .into(),
            Page::Import => column![
                text(self.t(
                    "CAD DXF (ASCII/Binary) & DWG (R12–R2018+) via acadrust + mmap, up to 64 MB (configurable); resolves BLOCKS, INSERT and ATTRIB.",
                    "CAD DXF (ASCII/Binário) e DWG (R12–R2018+) via acadrust + mmap, até 64 MB (configurável); resolve BLOCKS, INSERT e ATTRIB."
                )),
                button(self.t("Choose DXF / DWG file", "Selecionar arquivo DXF / DWG"))
                    .on_press_maybe(ready.then_some(Msg::Open(Kind::Dxf))),
                button(self.t("Choose PDF file", "Selecionar arquivo PDF"))
                    .on_press_maybe(ready.then_some(Msg::OpenPdf)),
                text(self.t(
                    "PDF: native pure-Rust pdf_oxide extraction (no Poppler required); up to 64 MB / 100 pages. Detects scanned pages and traced/outlined vector text requiring OCR.",
                    "PDF: extração nativa em Rust puro via pdf_oxide (sem Poppler); até 64 MB / 100 páginas. Detecta páginas escaneadas e texto traçado em contornos vetoriais que exigem OCR."
                )),
                button(self.t(
                    "Choose scanned P&ID image (OCR)",
                    "Selecionar imagem P&ID escaneada (OCR)"
                ))
                .on_press_maybe(ready.then_some(Msg::OpenOcr)),
                text(if pid_ocr::ocr_backend_enabled() {
                    self.t(
                        "OCR active (oar-ocr Apache-2.0): PP-OCRv5 + PP-LCNet_x1_0_textline_ori for 90°/270° rotated tags (PID2HMI_OCR_MODELS_DIR).",
                        "OCR ativo (oar-ocr Apache-2.0): PP-OCRv5 + PP-LCNet_x1_0_textline_ori para tags rotacionados em 90°/270° (PID2HMI_OCR_MODELS_DIR).",
                    )
                } else {
                    self.t(
                        "OCR optional backend (oar-ocr PP-OCRv5 + PP-LCNet_x1_0_textline_ori): build with `--features ocr` and set PID2HMI_OCR_MODELS_DIR.",
                        "Backend OCR opcional (oar-ocr PP-OCRv5 + PP-LCNet_x1_0_textline_ori): compile com `--features ocr` e defina PID2HMI_OCR_MODELS_DIR.",
                    )
                }),
                checkbox(self.auto_assign_on_import)
                    .label(self.t(
                        "Auto-assign HMI function & unit on import (Tag DB → HMI Registry → ISA-5.1)",
                        "Atribuir função HMI e unidade automaticamente ao importar (Base de Tags → Registro HMI → ISA-5.1)"
                    ))
                    .on_toggle(Msg::ToggleAutoAssign),
                checkbox(self.allow_isa_heuristic)
                    .label(self.t(
                        "Allow ISA-5.1 heuristic fallback when tag is not in Tag DB or HMI Registry",
                        "Permitir heurística ISA-5.1 quando o tag não constar na Base de Tags nem no Registro HMI"
                    ))
                    .on_toggle(Msg::ToggleIsaHeuristic),
                text(self.t(
                    "Priority: Tag Database → Active HMI Registry → ISA-5.1 heuristic (analog default units validated against catalog). All imported tags remain pending for engineering review.",
                    "Prioridade: Base de Tags → Registro HMI ativo → heurística ISA-5.1 (unidades analógicas padrão validadas no catálogo). Todas as tags importadas permanecem pendentes para revisão de engenharia."
                ))
            ]
            .spacing(16)
            .into(),
            Page::Review => {
                let mut c = column![
                    row![
                        text_input(self.t("Search tags", "Buscar tags"), &self.query)
                            .on_input(Msg::Search)
                            .width(Length::Fill),
                        button(self.t(
                            "Auto-assign HMI & units",
                            "Atribuir HMI e unidades"
                        ))
                        .on_press_maybe(
                            (ready && !self.project.instruments.is_empty())
                                .then_some(Msg::AutoAssignNow)
                        )
                    ]
                    .spacing(12),
                    self.table()
                ]
                .spacing(14);
                if let Some(i) = self.selected.and_then(|n| self.project.instruments.get(n)) {
                    c = c
                        .push(text(format!(
                            "{} · {} · handle {} · X={:?} Y={:?}",
                            i.tag, i.layer, i.handle, i.x, i.y
                        )))
                        .push(text(format!(
                            "Function Tag: {} · {}: {} · {}: {}",
                            if i.function.is_empty() {
                                "—"
                            } else {
                                i.function.as_str()
                            },
                            self.t("Unit", "Unidade"),
                            if i.unit.is_empty() {
                                "—"
                            } else {
                                i.unit.as_str()
                            },
                            self.t("Assignment source", "Origem da atribuição"),
                            self.assignment_source_label(&i.assignment_source)
                        )))
                        .push(
                            row![
                                button(self.t("Accept", "Aceitar"))
                                    .on_press_maybe(ready.then_some(Msg::Decision("accepted"))),
                                button(self.t("Reject", "Rejeitar"))
                                    .on_press_maybe(ready.then_some(Msg::Decision("rejected"))),
                                button(self.t("Pending", "Pendente"))
                                    .on_press_maybe(ready.then_some(Msg::Decision("pending")))
                            ]
                            .spacing(10),
                        );
                    if !i.description.is_empty() {
                        c = c.push(text(format!(
                            "{}: {}",
                            self.t("Description", "Descrição"),
                            i.description
                        )));
                    }
                    if let Some(alarms) = i.alarms.as_ref().filter(|a| a.has_any()) {
                        c = c.push(text(format!(
                            "{}: {}",
                            self.t("Alarm limits", "Limites de alarme"),
                            alarms.summary()
                        )));
                    }
                    for s in &i.pdf_sources {
                        c = c.push(text(format!(
                            "PDF · p.{} · {} · bbox {:?} · {} · {}",
                            s.page,
                            s.method,
                            s.bbox,
                            s.coordinates,
                            s.raw_text.replace('\n', " / ")
                        )));
                    }
                }
                c.into()
            }
            Page::TagDatabase => tags_ui::view_tags_page(
                &self.tags_ui,
                self.pt,
                self.busy,
                !self.project.instruments.is_empty(),
            )
            .map(Msg::Tags),
            Page::Registry => {
                let mut c = column![
                    button(self.t("Load registry CSV", "Carregar CSV do registro"))
                        .on_press_maybe(ready.then_some(Msg::Open(Kind::Registry))),
                    text("tag_no_norm,function_tag_norm,unit_canonical,description,status")
                ]
                .spacing(12);
                for m in &self.registry {
                    c = c.push(text(format!(
                        "{} → {} [{}] · {} · {}",
                        m.tag_no_norm,
                        m.function_tag_norm,
                        m.unit_canonical,
                        m.status,
                        m.description
                    )));
                }
                c.into()
            }
            Page::Units => {
                let mut c = column![
                    text(self.t(
                        "Aliases only. No value conversion. bar ≠ barg.",
                        "Somente aliases. Sem conversão de valores. bar ≠ barg."
                    )),
                    button(self.t(
                        "Replace catalog JSON (clears registry)",
                        "Substituir catálogo JSON (limpa registro)"
                    ))
                    .on_press_maybe(ready.then_some(Msg::Open(Kind::Units)))
                ]
                .spacing(12);
                for u in &self.catalog.units {
                    c = c.push(text(format!("{} ← {}", u.canonical, u.aliases.join(", "))));
                }
                c.into()
            }
            Page::Mapping => {
                let mut c = column![
                    text(self.t(
                        "Existing mappings are preserved. Run automatic assignment (Tag DB → Registry → ISA-5.1) or strict Registry-only mapping.",
                        "Vínculos existentes são preservados. Execute a atribuição automática (Base de Tags → Registro → ISA-5.1) ou mapeamento estrito somente pelo Registro."
                    )),
                    checkbox(self.expand)
                        .label(self.t(
                            "Expand multiple function/unit pairs",
                            "Expandir múltiplos pares função/unidade"
                        ))
                        .on_toggle(Msg::Expand),
                    checkbox(self.allow_isa_heuristic)
                        .label(self.t(
                            "Allow ISA-5.1 heuristic fallback when not found in Tag DB / Registry",
                            "Permitir heurística ISA-5.1 quando não encontrado na Base de Tags / Registro"
                        ))
                        .on_toggle(Msg::ToggleIsaHeuristic)
                ]
                .spacing(12);
                for i in self
                    .project
                    .instruments
                    .iter()
                    .filter(|i| i.function.is_empty())
                {
                    let db_match = self.tags_ui.db.get(&i.tag).filter(|r| {
                        !matches!(
                            r.status,
                            pid_tags::TagStatus::Struck | pid_tags::TagStatus::Future
                        )
                    });
                    let matches = domain::candidates(&i.tag, &self.registry)
                        .iter()
                        .map(|m| format!("{} [{}]", m.function_tag_norm, m.unit_canonical))
                        .collect::<Vec<_>>()
                        .join("; ");
                    let preview_label = if let Some(rec) = db_match {
                        let fn_part = rec
                            .function_tag()
                            .map(str::to_string)
                            .or_else(|| {
                                self.allow_isa_heuristic
                                    .then(|| domain::infer_isa_hmi_function(&i.tag))
                                    .flatten()
                            })
                            .unwrap_or_else(|| "—".into());
                        let unit_part = self
                            .catalog
                            .normalize(&rec.engineering_unit)
                            .unwrap_or_else(|| rec.engineering_unit.trim().to_string());
                        if unit_part.is_empty() {
                            format!("{fn_part} ({})", self.t("Tag DB", "Base de Tags"))
                        } else {
                            format!(
                                "{fn_part} [{unit_part}] ({})",
                                self.t("Tag DB", "Base de Tags")
                            )
                        }
                    } else if !matches.is_empty() {
                        matches
                    } else if self.allow_isa_heuristic {
                        match (
                            domain::infer_isa_hmi_function(&i.tag),
                            domain::infer_isa_default_unit(&i.tag, &self.catalog),
                        ) {
                            (Some(f), Some(u)) => format!("{f} [{u}] (ISA-5.1)"),
                            (Some(f), None) => format!("{f} (ISA-5.1)"),
                            _ => "—".into(),
                        }
                    } else {
                        "—".into()
                    };
                    c = c.push(text(format!("{} → {}", i.tag, preview_label)));
                }
                c.push(
                    row![
                        button(self.t(
                            "Auto-assign (Tag DB → Registry → ISA-5.1)",
                            "Atribuir automaticamente (Base → Registro → ISA-5.1)"
                        ))
                        .on_press_maybe(
                            (ready && !self.project.instruments.is_empty())
                                .then_some(Msg::AutoAssignNow)
                        ),
                        button(self.t(
                            "Prepare registry-only preview",
                            "Preparar prévia somente do registro",
                        ))
                        .on_press_maybe(ready.then_some(Msg::Map))
                    ]
                    .spacing(12),
                )
                .into()
            }
            Page::Export => self.view_export(),
            Page::Activity => {
                let mut c = Column::new().spacing(10);
                for e in self.events.iter().rev() {
                    c = c.push(text(e));
                }
                c.into()
            }
            Page::Symbols => self.view_symbols(),
            Page::Preview => self.view_preview(),
            Page::Settings => self.view_settings(),
        };
        body = body.push(content).push(
            text(self.t(
                "ENGINEERING REVIEW · Not a live control system",
                "REVISÃO DE ENGENHARIA · Não é controle ao vivo",
            ))
            .size(12),
        );
        row![
            scrollable(nav).height(Length::Fill),
            scrollable(body).width(Length::Fill).height(Length::Fill)
        ]
        .into()
    }

    fn view_symbols(&self) -> Element<'_, Msg> {
        let filtered = symbols::filtered_symbols(self.symbol_filter, &self.symbol_query);

        let filters = row![
            button(text(format!(
                "{} {}",
                if self.symbol_filter == SymbolFilter::All {
                    "●"
                } else {
                    "○"
                },
                self.t("All", "Todos")
            )))
            .on_press(Msg::SymbolFilterChanged(SymbolFilter::All)),
            button(text(format!(
                "{} FUXA Shapes (MIT)",
                if self.symbol_filter == SymbolFilter::FuxaShapes {
                    "●"
                } else {
                    "○"
                }
            )))
            .on_press(Msg::SymbolFilterChanged(SymbolFilter::FuxaShapes)),
            button(text(format!(
                "{} HMI Library (CC BY 4.0)",
                if self.symbol_filter == SymbolFilter::HmiLibrary {
                    "●"
                } else {
                    "○"
                }
            )))
            .on_press(Msg::SymbolFilterChanged(SymbolFilter::HmiLibrary)),
        ]
        .spacing(10);

        let mut list = Column::new().spacing(8);
        for sym in &filtered {
            let marker = if sym.id == self.selected_symbol_id {
                "› "
            } else {
                "  "
            };
            let title = if self.pt { sym.name_pt } else { sym.name_en };
            list = list.push(
                button(text(format!(
                    "{marker}{title} · {} [{}]",
                    sym.category,
                    sym.source.license()
                )))
                .on_press(Msg::SymbolSelect(sym.id))
                .width(Length::Fill),
            );
        }
        if filtered.is_empty() {
            list = list.push(text(self.t(
                "No symbols match the current filter.",
                "Nenhum símbolo corresponde ao filtro atual.",
            )));
        }

        let mut detail = Column::new().spacing(10).width(Length::Fill);
        if let Some(sym) = symbols::find_symbol(self.selected_symbol_id) {
            let title = if self.pt { sym.name_pt } else { sym.name_en };
            detail = detail.push(text(title).size(20)).push(text(format!(
                "ID: {} · {} · {}",
                sym.id,
                sym.category,
                sym.source.label()
            )));
            if let Some(rendered) = &self.symbol_preview {
                detail = detail.push(
                    container(image(rendered.handle.clone()).width(180).height(180)).padding(8),
                );
            } else {
                detail = detail.push(text(self.t(
                    "Rendering SVG preview via resvg…",
                    "Renderizando prévia SVG via resvg…",
                )));
            }
            detail = detail
                .push(text(sym.source.attribution()).size(12))
                .push(
                    text(self.t(
                        "Permissive clean-room SVG library; no symbols scraped from official ANSI/ISA PDFs.",
                        "Biblioteca SVG permissiva; nenhum símbolo foi extraído de PDFs oficiais ANSI/ISA.",
                    ))
                    .size(12),
                );
        }

        column![
            text(self.t(
                "Embedded permissive SVG symbol library curated from FUXA Shapes (MIT) and HMI Library (CC BY 4.0).",
                "Biblioteca embutida de símbolos SVG permissivos curada de FUXA Shapes (MIT) e HMI Library (CC BY 4.0).",
            )),
            filters,
            text_input(
                self.t(
                    "Search symbols by name, category or license",
                    "Buscar símbolos por nome, categoria ou licença",
                ),
                &self.symbol_query,
            )
            .on_input(Msg::SymbolSearch),
            row![
                scrollable(list).width(Length::FillPortion(5)).height(360),
                container(detail).width(Length::FillPortion(5)).padding(12),
            ]
            .spacing(16),
        ]
        .spacing(14)
        .into()
    }

    fn view_settings(&self) -> Element<'_, Msg> {
        let mut credits = column![
            text("PID2HMI · Desktop (MIT)").size(20),
            text(self.t(
                "Language and theme are session settings. No telemetry or live plant connection.",
                "Idioma e tema valem para a sessão. Sem telemetria ou conexão ao vivo com a planta.",
            )),
            text(self.t(
                "About, Credits & Third-Party Licenses",
                "Sobre, Créditos e Licenças de Terceiros",
            ))
            .size(18),
        ]
        .spacing(10);

        for (name, license, note) in THIRD_PARTY_CREDITS {
            credits = credits.push(
                column![
                    text(format!("{name} ({license})")).size(14),
                    text(*note).size(12),
                ]
                .spacing(2),
            );
        }

        credits
            .push(
                text(self.t(
                    "Compliance: 100% MIT-compatible dependencies (MIT, Apache-2.0, BSD, ISC, CC BY 4.0, unmodified MPL-2.0). Zero GPL/AGPL linked crates.",
                    "Conformidade: dependências 100% compatíveis com MIT (MIT, Apache-2.0, BSD, ISC, CC BY 4.0, MPL-2.0 sem edição). Zero crates GPL/AGPL linkados.",
                ))
                .size(12),
            )
            .into()
    }

    fn view_export(&self) -> Element<'_, Msg> {
        let eligible = self
            .project
            .instruments
            .iter()
            .filter(|i| {
                if self.accepted_only {
                    i.decision == "accepted"
                } else {
                    i.decision != "rejected"
                }
            })
            .count();

        let mut target_list = Column::new().spacing(8);
        for &target in ALL_TARGETS {
            let marker = if target == self.export_target {
                "●"
            } else {
                "○"
            };
            let label = if self.pt {
                target.label_pt()
            } else {
                target.label_en()
            };
            target_list = target_list.push(
                button(text(format!("{marker} {label}")))
                    .on_press(Msg::ExportSelectTarget(target))
                    .width(Length::Fill),
            );
        }

        let action_label = if self.export_target.is_folder_bundle() {
            self.t("Export bundle to folder…", "Exportar pacote para pasta…")
        } else {
            self.t("Export file…", "Exportar arquivo…")
        };

        column![
            text(self.t(
                "Choose a SCADA/HMI, DEXPI 2.0.1, report, or desktop JSON target. All serialization and file writes run off the UI thread.",
                "Escolha o alvo SCADA/HMI, DEXPI 2.0.1, relatório ou JSON desktop. Toda serialização e gravação roda fora da thread principal da UI.",
            )),
            target_list,
            text(self.export_target.technical_note(self.pt)).size(13),
            row![
                checkbox(self.accepted_only)
                    .label(self.t("Accepted only", "Somente aceitos"))
                    .on_toggle(Msg::Accepted),
                checkbox(self.export_include_metadata)
                    .label(self.t(
                        "Include traceability metadata",
                        "Incluir metadados de rastreabilidade"
                    ))
                    .on_toggle(Msg::ExportIncludeMetadata),
            ]
            .spacing(16),
            text(format!(
                "{}: {eligible} / {}",
                self.t("Eligible instruments", "Instrumentos elegíveis"),
                self.project.instruments.len()
            )),
            button(action_label).on_press_maybe((!self.busy).then_some(Msg::ExportRun)),
        ]
        .spacing(14)
        .into()
    }
}
async fn open_and_parse(kind: Kind, catalog: Catalog) -> Result<Option<LoadedPayload>, String> {
    let dialog = match kind {
        Kind::Dxf => rfd::AsyncFileDialog::new().add_filter("CAD (DXF / DWG)", &["dxf", "dwg"]),
        Kind::Registry => rfd::AsyncFileDialog::new().add_filter("CSV", &["csv"]),
        Kind::Units => rfd::AsyncFileDialog::new().add_filter("JSON", &["json"]),
    };
    let Some(file) = dialog.pick_file().await else {
        return Ok(None);
    };
    let path = file.path().to_path_buf();
    tokio::task::spawn_blocking(move || match kind {
        Kind::Dxf => domain::parse_cad_file(&path).map(LoadedPayload::Cad),
        Kind::Registry => {
            let meta = std::fs::metadata(&path).map_err(|e| e.to_string())?;
            if meta.len() > domain::DEFAULT_MAX_TEXT_BYTES {
                return Err(format!(
                    "CSV exceeds {} MB limit / CSV excede o limite de {} MB",
                    domain::DEFAULT_MAX_TEXT_BYTES / (1024 * 1024),
                    domain::DEFAULT_MAX_TEXT_BYTES / (1024 * 1024)
                ));
            }
            let content = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
            domain::registry(&content, &catalog).map(LoadedPayload::Registry)
        }
        Kind::Units => {
            let meta = std::fs::metadata(&path).map_err(|e| e.to_string())?;
            if meta.len() > domain::DEFAULT_MAX_TEXT_BYTES {
                return Err(format!(
                    "JSON exceeds {} MB limit / JSON excede o limite de {} MB",
                    domain::DEFAULT_MAX_TEXT_BYTES / (1024 * 1024),
                    domain::DEFAULT_MAX_TEXT_BYTES / (1024 * 1024)
                ));
            }
            let content = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
            domain::parse_units_catalog(&content).map(LoadedPayload::Units)
        }
    })
    .await
    .map_err(|e| format!("File worker failed / Worker de arquivo interrompido: {e}"))?
    .map(Some)
}
fn main() -> iced::Result {
    iced::application(App::default, App::update, App::view)
        .title("PID2HMI · Engineering review")
        .theme(App::theme)
        .window_size((1280., 820.))
        .run()
}
