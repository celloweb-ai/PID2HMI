mod domain;
mod mapping;
mod pdf;
mod project_file;
use domain::{Catalog, Mapping, Project};
use iced::widget::{button, checkbox, column, container, row, scrollable, text, text_input, Column};
use iced::{Element, Length, Task, Theme};
use project_file::SaveKind;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Page {
    Overview, Projects, Import, Review, Registry, Units, Symbols, Mapping,
    Preview, Export, Quality, Activity, Settings,
}
const PAGES: [(Page, &str, &str); 13] = [
    (Page::Overview, "Overview", "Visão geral"),
    (Page::Projects, "Projects", "Projetos"),
    (Page::Import, "Import DXF / PDF", "Importar DXF / PDF"),
    (Page::Review, "Review", "Revisão"),
    (Page::Registry, "HMI registry", "Registro HMI"),
    (Page::Units, "Unit catalog", "Catálogo de unidades"),
    (Page::Symbols, "Symbols", "Símbolos"),
    (Page::Mapping, "Mapping", "Mapeamento"),
    (Page::Preview, "Preview", "Prévia"),
    (Page::Export, "Export", "Exportar"),
    (Page::Quality, "Quality", "Qualidade"),
    (Page::Activity, "Activity", "Atividade"),
    (Page::Settings, "Settings & help", "Configurações e ajuda"),
];
#[derive(Debug, Clone, Copy)]
enum Kind { Dxf, Registry, Units, Project }
#[derive(Debug, Clone)]
enum Msg {
    Nav(Page), Language, Theme, Search(String), Name(String), Select(usize),
    Decision(&'static str), Open(Kind),
    Loaded(Kind, Result<Option<(String, String)>, String>),
    OpenPdf, PdfLoaded(Result<Option<Project>, String>),
    Confirm, Cancel, Expand(bool), Map, Mapped(Result<Project, String>), Save(SaveKind),
    Saved(SaveKind, Result<bool, String>),
}
struct App {
    page: Page, pt: bool, dark: bool, project: Project,
    registry: Vec<Mapping>, mapping_index: mapping::Index, catalog: Catalog, query: String,
    selected: Option<usize>, status: String, events: Vec<String>,
    busy: bool, staged: Option<Project>, staged_from_disk: bool,
    expand: bool, dirty: bool,
}
impl Default for App {
    fn default() -> Self {
        Self {
            page: Page::Overview, pt: false, dark: true,
            project: Project::default(), registry: vec![], mapping_index: mapping::Index::default(),
            catalog: Catalog::default(), query: String::new(), selected: None, status: String::new(),
            events: vec![], busy: false, staged: None, staged_from_disk: false,
            expand: false, dirty: false,
        }
    }
}
impl App {
    fn t<'a>(&self, en: &'a str, pt: &'a str) -> &'a str {
        if self.pt { pt } else { en }
    }
    fn theme(&self) -> Theme {
        if self.dark { Theme::Dark } else { Theme::Light }
    }
    fn ready(&self) -> bool { !self.busy && self.staged.is_none() }
    fn log(&mut self, message: String) {
        self.status = message.clone();
        self.events.push(message);
        if self.events.len() > 1000 { self.events.remove(0); }
    }
    fn update(&mut self, message: Msg) -> Task<Msg> {
        match message {
            Msg::Nav(p) => { self.page = p; self.query.clear(); }
            Msg::Language => self.pt = !self.pt,
            Msg::Theme => self.dark = !self.dark,
            Msg::Search(s) => self.query = s,
            Msg::Name(s) => {
                if self.ready() && self.project.name != s {
                    self.project.name = s; self.dirty = true;
                }
            }
            Msg::Select(n) => { if self.ready() { self.selected = Some(n); } }
            Msg::Expand(b) => { if self.ready() { self.expand = b; } }
            Msg::Decision(d) => {
                if self.ready() && matches!(d, "accepted" | "rejected" | "pending") {
                    if let Some(i) = self.selected.and_then(|n| self.project.instruments.get_mut(n)) {
                        i.decision = d.into(); self.dirty = true;
                        self.log(format!("{}: {d}", self.t("Review decision", "Decisão de revisão")));
                    }
                }
            }
            Msg::OpenPdf => {
                if !self.ready() { return Task::none(); }
                self.busy = true;
                return Task::perform(pdf::choose(), Msg::PdfLoaded);
            }
            Msg::PdfLoaded(result) => {
                self.busy = false;
                match result {
                    Ok(Some(p)) => {
                        self.staged = Some(p); self.staged_from_disk = false;
                        self.log(self.t("PDF preview ready; confirm replacement. Spatial candidates require review.", "Prévia PDF pronta; confirme a substituição. Candidatas espaciais exigem revisão.").into());
                    }
                    Ok(None) => {}
                    Err(e) => self.log(e),
                }
            }
            Msg::Open(kind) => {
                if !self.ready() { return Task::none(); }
                self.busy = true;
                let (label, ext, limit) = match kind {
                    Kind::Dxf => ("DXF", "dxf", 2_000_000),
                    Kind::Registry => ("CSV", "csv", 2_000_000),
                    Kind::Units => ("JSON", "json", 2_000_000),
                    Kind::Project => ("Project JSON", "json", project_file::MAX_PROJECT_BYTES),
                };
                return Task::perform(project_file::read_file(label, ext, limit), move |r| Msg::Loaded(kind, r));
            }
            Msg::Loaded(kind, result) => {
                self.busy = false;
                match result {
                    Err(e) => self.log(e),
                    Ok(None) => {}
                    Ok(Some((name, content))) => {
                        let result: Result<(), String> = match kind {
                            Kind::Dxf => domain::parse_dxf(&name, &content).map(|p| {
                                self.staged = Some(p); self.staged_from_disk = false;
                            }),
                            Kind::Project => project_file::decode(&content).map(|p| {
                                self.staged = Some(p); self.staged_from_disk = true;
                            }),
                            Kind::Registry => domain::registry(&content, &self.catalog).and_then(|r| {
                                let index = mapping::Index::new(&r)?;
                                self.registry = r; self.mapping_index = index; Ok(())
                            }),
                            Kind::Units => serde_json::from_str::<Catalog>(&content)
                                .map_err(|e| e.to_string()).and_then(|c| {
                                    c.validate()?; self.catalog = c; self.registry.clear();
                                    self.mapping_index = mapping::Index::default(); Ok(())
                                }),
                        };
                        match result {
                            Ok(()) => self.log(self.t("Loaded. Project replacement requires confirmation. Catalog replacement clears registry, not existing project mappings.", "Carregado. Substituição do projeto exige confirmação. Substituir catálogo limpa o registro, não os vínculos existentes.").into()),
                            Err(e) => self.log(e),
                        }
                    }
                }
            }
            Msg::Confirm => {
                if self.busy { return Task::none(); }
                if let Some(p) = self.staged.take() {
                    self.project = p; self.selected = None; self.query.clear();
                    self.dirty = !self.staged_from_disk; self.staged_from_disk = false;
                    self.page = Page::Review;
                    self.log(self.t("Project replacement confirmed", "Substituição do projeto confirmada").into());
                }
            }
            Msg::Cancel => {
                if !self.busy { self.staged = None; self.staged_from_disk = false; }
            }
            Msg::Map => {
                if !self.ready() { return Task::none(); }
                self.busy = true;
                self.log(self.t("Preparing bounded mapping preview…", "Preparando prévia de mapeamento com limites…").into());
                return Task::perform(
                    mapping::prepare(self.project.clone(), self.mapping_index.clone(), self.expand),
                    Msg::Mapped,
                );
            }
            Msg::Mapped(result) => {
                self.busy = false;
                match result {
                    Ok(p) => {
                        self.staged = Some(p); self.staged_from_disk = false;
                        self.log(self.t("Mapping preview ready. Confirm replacement.", "Prévia de mapeamento pronta. Confirme a substituição.").into());
                    }
                    Err(e) => self.log(e),
                }
            }
            Msg::Save(kind) => {
                if self.busy { return Task::none(); }
                match project_file::encode(&self.project, kind) {
                    Ok(content) => {
                        self.busy = true;
                        return Task::perform(project_file::save_file(content, kind), move |r| Msg::Saved(kind, r));
                    }
                    Err(e) => self.log(e),
                }
            }
            Msg::Saved(kind, result) => {
                self.busy = false;
                match result {
                    Ok(true) => {
                        if kind == SaveKind::Project { self.dirty = false; }
                        let message = match kind {
                            SaveKind::Project => self.t("Complete project saved", "Projeto completo salvo"),
                            SaveKind::Accepted => self.t("Accepted records exported; project save state unchanged", "Aceitos exportados; estado de salvamento do projeto inalterado"),
                        };
                        self.log(message.into());
                    }
                    Ok(false) => {}
                    Err(e) => self.log(e),
                }
            }
        }
        Task::none()
    }
    fn table(&self) -> Element<'_, Msg> {
        let query = self.query.to_lowercase();
        let mut table = column![row![text("Tag").width(200), text("Function Tag").width(200), text(self.t("Unit / decision", "Unidade / decisão"))].spacing(12)].spacing(8);
        for (n, i) in self.project.instruments.iter().enumerate() {
            if format!("{} {} {}", i.tag, i.function, i.unit).to_lowercase().contains(&query) {
                let decision = match i.decision.as_str() {
                    "accepted" => self.t("Accepted", "Aceito"),
                    "rejected" => self.t("Rejected", "Rejeitado"),
                    _ => self.t("Pending", "Pendente"),
                };
                table = table.push(row![
                    button(text(&i.tag)).on_press_maybe(self.ready().then_some(Msg::Select(n))).width(200),
                    text(&i.function).width(200), text(format!("{} / {}", i.unit, decision))
                ].spacing(12));
            }
        }
        table.into()
    }
    fn view(&self) -> Element<'_, Msg> {
        let ready = self.ready();
        let mut nav = column![text("PID2HMI").size(26), text("ICED / DESKTOP").size(12)].spacing(9).padding(18).width(215);
        for (p, en, pt) in PAGES {
            nav = nav.push(button(text(format!("{} {}", if p == self.page { "›" } else { " " }, self.t(en, pt)))).on_press(Msg::Nav(p)).width(Length::Fill));
        }
        let title = PAGES.iter().find(|p| p.0 == self.page).map(|p| self.t(p.1, p.2)).unwrap_or("PID2HMI");
        let mut body = column![
            row![text(title).size(28).width(Length::Fill), button(self.t("PT-BR", "EN-US")).on_press(Msg::Language), button(self.t("Light / Dark", "Claro / Escuro")).on_press(Msg::Theme)].spacing(12),
            text(&self.status)
        ].spacing(20).padding(24).width(Length::Fill);
        if self.dirty {
            body = body.push(text(self.t("Unsaved project changes. Save the complete project before closing or replacing it.", "Alterações não salvas. Salve o projeto completo antes de fechar ou substituí-lo.")));
        }
        if self.busy { body = body.push(text(self.t("Operation in progress…", "Operação em andamento…"))); }
        if let Some(p) = &self.staged {
            body = body.push(container(column![
                text(format!("{}: {} · {}", self.t("Pending replacement — records", "Substituição pendente — registros"), p.instruments.len(), p.name)),
                text(p.instruments.iter().take(12).map(|i| i.tag.as_str()).collect::<Vec<_>>().join(", ")),
                text(self.t("Confirm discards the current project. Save it first if needed. JSON restores stored decisions; new imports remain pending.", "Confirmar descarta o projeto atual. Salve-o antes, se necessário. JSON restaura decisões salvas; novas importações ficam pendentes.")),
                row![button(self.t("Confirm replacement", "Confirmar substituição")).on_press_maybe((!self.busy).then_some(Msg::Confirm)), button(self.t("Cancel", "Cancelar")).on_press_maybe((!self.busy).then_some(Msg::Cancel)), button(self.t("Save current project", "Salvar projeto atual")).on_press_maybe((!self.busy).then_some(Msg::Save(SaveKind::Project)))].spacing(12)
            ].spacing(10)).padding(16).style(container::rounded_box));
        }
        let content: Element<'_, Msg> = match self.page {
            Page::Overview | Page::Quality => {
                let accepted = self.project.instruments.iter().filter(|i| i.decision == "accepted").count();
                column![text(format!("{}: {}", self.t("Project", "Projeto"), self.project.name)), text(format!("{}: {}", self.t("Records", "Registros"), self.project.instruments.len())).size(24), text(format!("{}: {accepted}", self.t("Accepted", "Aceitos"))), text(self.t("Source → parser → review → registry → explicit HMI mapping → JSON", "Origem → parser → revisão → registro → vínculo HMI explícito → JSON")), text(self.t("Semantic ISA validation and commissioning are not evaluated.", "Validação semântica ISA e comissionamento não avaliados."))].spacing(20).into()
            }
            Page::Projects => column![
                text_input(self.t("Project name", "Nome do projeto"), &self.project.name).on_input(Msg::Name),
                button(self.t("Open project JSON…", "Abrir projeto JSON…")).on_press_maybe(ready.then_some(Msg::Open(Kind::Project))),
                button(self.t("Save complete project…", "Salvar projeto completo…")).on_press_maybe((!self.busy).then_some(Msg::Save(SaveKind::Project))),
                text(self.t("Complete saves include all records, decisions, mappings and source references. Catalog, registry and UI preferences remain session-only.", "O salvamento completo inclui todos os registros, decisões, vínculos e referências de origem. Catálogo, registro e preferências da interface valem somente para a sessão."))
            ].spacing(12).into(),
            Page::Import => column![
                text(self.t("Local UTF-8 ASCII DXF, up to 2 MB; no BLOCKS section.", "DXF ASCII UTF-8 local, até 2 MB; sem seção BLOCKS.")),
                button(self.t("Choose DXF file", "Selecionar arquivo DXF")).on_press_maybe(ready.then_some(Msg::Open(Kind::Dxf))),
                button(self.t("Choose PDF file", "Selecionar arquivo PDF")).on_press_maybe(ready.then_some(Msg::OpenPdf)),
                text(self.t("PDF requires local Poppler pdftotext; max 2 MB / 20 pages. Text candidates only; no OCR, symbols or topology. Spatial matches may be wrong.", "PDF requer Poppler pdftotext local; máximo 2 MB / 20 páginas. Somente candidatas textuais; sem OCR, símbolos ou topologia. Associações espaciais podem estar incorretas.")),
                text(self.t("Tags remain candidates. Function and unit are not inferred.", "Tags permanecem candidatas. Função e unidade não são inferidas."))
            ].spacing(18).into(),
            Page::Review => {
                let mut c = column![text_input(self.t("Search tags", "Buscar tags"), &self.query).on_input(Msg::Search), self.table()].spacing(14);
                if let Some(i) = self.selected.and_then(|n| self.project.instruments.get(n)) {
                    c = c.push(text(format!("{} · {} · handle {} · X={:?} Y={:?}", i.tag, i.layer, i.handle, i.x, i.y)))
                        .push(row![button(self.t("Accept", "Aceitar")).on_press_maybe(ready.then_some(Msg::Decision("accepted"))), button(self.t("Reject", "Rejeitar")).on_press_maybe(ready.then_some(Msg::Decision("rejected"))), button(self.t("Pending", "Pendente")).on_press_maybe(ready.then_some(Msg::Decision("pending")))].spacing(10));
                    for s in &i.pdf_sources {
                        c = c.push(text(format!("PDF · p.{} · {} · bbox {:?} · {} · {}", s.page, s.method, s.bbox, s.coordinates, s.raw_text.replace('\n', " / "))));
                    }
                }
                c.into()
            }
            Page::Registry => {
                let mut c = column![button(self.t("Load registry CSV", "Carregar CSV do registro")).on_press_maybe(ready.then_some(Msg::Open(Kind::Registry))), text("tag_no_norm,function_tag_norm,unit_canonical,description,status")].spacing(12);
                for m in &self.registry { c = c.push(text(format!("{} → {} [{}] · {} · {}", m.tag_no_norm, m.function_tag_norm, m.unit_canonical, m.status, m.description))); }
                c.into()
            }
            Page::Units => {
                let mut c = column![text(self.t("Aliases only. No value conversion. bar ≠ barg.", "Somente aliases. Sem conversão de valores. bar ≠ barg.")), button(self.t("Replace catalog JSON (clears registry)", "Substituir catálogo JSON (limpa registro)")).on_press_maybe(ready.then_some(Msg::Open(Kind::Units)))].spacing(12);
                for u in &self.catalog.units { c = c.push(text(format!("{} ← {}", u.canonical, u.aliases.join(", ")))); }
                c.into()
            }
            Page::Mapping => {
                let mut c = column![
                    text(self.t("Active rows only; no heuristics. Existing mappings preserved.", "Somente ativos; sem heurística. Vínculos existentes preservados.")),
                    text(self.t("Limits: 32 pairs/tag, 10000 output records, 50000 PDF sources, 8 MB compact data.", "Limites: 32 pares/tag, 10000 registros de saída, 50000 origens PDF, 8 MB de dados compactos.")),
                    checkbox(self.expand).label(self.t("Expand multiple function/unit pairs", "Expandir múltiplos pares função/unidade")).on_toggle(Msg::Expand)
                ].spacing(12);
                for i in self.project.instruments.iter().filter(|i| i.function.is_empty()) {
                    let matches = self.mapping_index.get(&i.tag).iter().map(|(f, u)| format!("{f} [{u}]")).collect::<Vec<_>>().join("; ");
                    c = c.push(text(format!("{} → {}", i.tag, matches)));
                }
                c.push(button(self.t("Prepare mapping preview", "Preparar prévia de vínculos")).on_press_maybe(ready.then_some(Msg::Map))).into()
            }
            Page::Export => column![
                button(self.t("Save complete project…", "Salvar projeto completo…")).on_press_maybe((!self.busy).then_some(Msg::Save(SaveKind::Project))),
                button(self.t("Export accepted records only…", "Exportar somente registros aceitos…")).on_press_maybe((!self.busy).then_some(Msg::Save(SaveKind::Accepted))),
                text(self.t("Accepted-only export is not a complete backup and does not mark the project as saved.", "A exportação de aceitos não é um backup completo e não marca o projeto como salvo.")),
                text(self.t("Desktop DTO JSON only; not CLI PidModel or previous Leptos JSON. Target exporters not connected.", "Somente DTO JSON desktop; não é PidModel CLI nem JSON Leptos anterior. Exportadores de destino não conectados."))
            ].spacing(18).into(),
            Page::Activity => {
                let mut c = Column::new().spacing(10);
                for e in self.events.iter().rev() { c = c.push(text(e)); }
                c.into()
            }
            Page::Symbols => text(self.t("Symbol catalog integration pending; no certified ISA symbol library bundled.", "Integração ao catálogo de símbolos pendente; sem biblioteca ISA certificada incluída.")).into(),
            Page::Preview => column![text(self.t("Graphical canvas pending. Table fallback; original coordinates available in review and JSON.", "Canvas gráfico pendente. Prévia em tabela; coordenadas originais na revisão e JSON.")), self.table()].spacing(18).into(),
            Page::Settings => text(self.t("Language/theme are session settings. No telemetry or live plant connection. No accessibility certification. Persistent settings, undo, close-confirmation and graphical canvas remain pending. Project JSON restore is available in Projects.", "Idioma/tema valem para a sessão. Sem telemetria ou conexão com a planta. Sem certificação de acessibilidade. Preferências persistentes, desfazer, confirmação de fechamento e canvas gráfico pendentes. Restauração JSON disponível em Projetos.")).into(),
        };
        body = body.push(content).push(text(self.t("ENGINEERING REVIEW · Not a live control system", "REVISÃO DE ENGENHARIA · Não é controle ao vivo")).size(12));
        row![scrollable(nav).height(Length::Fill), scrollable(body).width(Length::Fill).height(Length::Fill)].into()
    }
}
fn main() -> iced::Result {
    iced::application(App::default, App::update, App::view)
        .title("PID2HMI · Engineering review")
        .theme(App::theme)
        .window_size((1280., 820.))
        .run()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn staged_app() -> App {
        let mut app = App::default();
        app.project.name = "current".into();
        app.dirty = true;
        app.staged = Some(Project { name: "replacement".into(), instruments: vec![] });
        app
    }

    #[test]
    fn cancel_preserves_current_project_and_dirty_state() {
        let mut app = staged_app();
        let _ = app.update(Msg::Cancel);
        assert_eq!(app.project.name, "current");
        assert!(app.dirty && app.staged.is_none());
    }

    #[test]
    fn confirm_restored_project_resets_selection_and_dirty_state() {
        let mut app = staged_app();
        app.staged_from_disk = true;
        app.selected = Some(5);
        let _ = app.update(Msg::Confirm);
        assert_eq!(app.project.name, "replacement");
        assert!(!app.dirty);
        assert!(app.selected.is_none());
    }

    #[test]
    fn failed_restore_preserves_current_project() {
        let mut app = App::default();
        app.project.name = "current".into();
        app.dirty = true;
        app.busy = true;
        let _ = app.update(Msg::Loaded(Kind::Project, Ok(Some(("bad.json".into(), "{".into())))));
        assert_eq!(app.project.name, "current");
        assert!(app.dirty && app.staged.is_none() && !app.busy);
    }

    #[test]
    fn only_successful_full_save_clears_dirty_state() {
        let mut app = App::default();
        app.dirty = true;
        let _ = app.update(Msg::Saved(SaveKind::Accepted, Ok(true)));
        assert!(app.dirty);
        let _ = app.update(Msg::Saved(SaveKind::Project, Ok(false)));
        assert!(app.dirty);
        let _ = app.update(Msg::Saved(SaveKind::Project, Err("write failed".into())));
        assert!(app.dirty);
        let _ = app.update(Msg::Saved(SaveKind::Project, Ok(true)));
        assert!(!app.dirty);
    }

    #[test]
    fn edits_are_blocked_while_saving_or_staging() {
        let mut app = staged_app();
        let _ = app.update(Msg::Name("lost edit".into()));
        assert_eq!(app.project.name, "current");
        let _ = app.update(Msg::Cancel);
        app.busy = true;
        let _ = app.update(Msg::Name("lost edit".into()));
        assert_eq!(app.project.name, "current");
    }

    #[test]
    fn failed_mapping_preserves_current_project_and_dirty_state() {
        let mut app = App::default();
        app.project.name = "current".into();
        app.dirty = true; app.busy = true;
        let _ = app.update(Msg::Mapped(Err("limit exceeded".into())));
        assert_eq!(app.project.name, "current");
        assert!(app.dirty && app.staged.is_none() && !app.busy);
    }

    #[test]
    fn mapping_result_requires_confirmation() {
        let mut app = App::default();
        app.project.name = "current".into();
        app.busy = true;
        let _ = app.update(Msg::Mapped(Ok(Project { name: "mapped".into(), instruments: vec![] })));
        assert_eq!(app.project.name, "current");
        assert!(app.staged.is_some() && !app.busy);
        let _ = app.update(Msg::Confirm);
        assert_eq!(app.project.name, "mapped");
        assert!(app.dirty);
    }
}
