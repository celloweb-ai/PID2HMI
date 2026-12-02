mod domain;
mod pdf;
use domain::{Catalog, Mapping, Project};
use iced::widget::{
    button, checkbox, column, container, row, scrollable, text, text_input, Column,
};
use iced::{Element, Length, Task, Theme};

#[derive(Debug, Clone, Copy, PartialEq)]
enum Page {
    Overview,
    Projects,
    Import,
    Review,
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
enum Kind {
    Dxf,
    Registry,
    Units,
}
#[derive(Debug, Clone)]
enum Msg {
    Nav(Page),
    Language,
    Theme,
    Search(String),
    Name(String),
    Select(usize),
    Decision(&'static str),
    Open(Kind),
    Loaded(Kind, Result<Option<(String, String)>, String>),
    OpenPdf,
    PdfLoaded(Result<Option<Project>, String>),
    Confirm,
    Cancel,
    Expand(bool),
    Map,
    Save,
    Accepted(bool),
    Saved(Result<bool, String>),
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
    expand: bool,
    accepted_only: bool,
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
            expand: false,
            accepted_only: true,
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
    fn update(&mut self, message: Msg) -> Task<Msg> {
        match message {
            Msg::Nav(p) => {
                self.page = p;
                self.query.clear();
            }
            Msg::Language => self.pt = !self.pt,
            Msg::Theme => self.dark = !self.dark,
            Msg::Search(s) => self.query = s,
            Msg::Name(s) => self.project.name = s,
            Msg::Select(n) => self.selected = Some(n),
            Msg::Expand(b) => self.expand = b,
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
                        self.staged = Some(p);
                        self.log(self.t("PDF preview ready. Confirm replacement; spatial matches and compounds require review.", "Prévia PDF pronta. Confirme a substituição; associações espaciais e tags compostas exigem revisão.").into());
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
                return Task::perform(read_file(kind), move |r| Msg::Loaded(kind, r));
            }
            Msg::Loaded(kind, result) => {
                self.busy = false;
                match result {
                    Err(e) => self.log(e),
                    Ok(None) => {}
                    Ok(Some((name, content))) => {
                        let result: Result<(), String> = match kind {
                            Kind::Dxf => domain::parse_dxf(&name, &content).map(|p| {
                                self.staged = Some(p);
                            }),
                            Kind::Registry => domain::registry(&content, &self.catalog).map(|r| {
                                self.registry = r;
                            }),
                            Kind::Units => serde_json::from_str::<Catalog>(&content)
                                .map_err(|e| e.to_string())
                                .and_then(|c| {
                                    c.validate()?;
                                    self.catalog = c;
                                    self.registry.clear();
                                    Ok(())
                                }),
                        };
                        match result {
       Ok(()) => self.log(self.t("Loaded. DXF requires confirmation; replacing catalog clears registry, not project mappings.", "Carregado. DXF exige confirmação; substituir catálogo limpa o registro, não vínculos do projeto.").into()),
       Err(e) => self.log(e),
      }
                    }
                }
            }
            Msg::Confirm => {
                if self.busy {
                    return Task::none();
                }
                if let Some(p) = self.staged.take() {
                    self.project = p;
                    self.selected = None;
                    self.page = Page::Review;
                    self.log(
                        self.t(
                            "Project replacement confirmed",
                            "Substituição do projeto confirmada",
                        )
                        .into(),
                    );
                }
            }
            Msg::Cancel => self.staged = None,
            Msg::Map => {
                if !self.busy && self.staged.is_none() {
                    self.staged = Some(domain::enrich(&self.project, &self.registry, self.expand));
                    self.log(
                        self.t(
                            "Preview ready. Confirm replacement.",
                            "Prévia pronta. Confirme a substituição.",
                        )
                        .into(),
                    );
                }
            }
            Msg::Save => {
                if self.busy {
                    return Task::none();
                }
                let mut p = self.project.clone();
                if self.accepted_only {
                    p.instruments.retain(|i| i.decision == "accepted");
                }
                match serde_json::to_string_pretty(&p) {
                    Ok(content) => {
                        self.busy = true;
                        return Task::perform(save_file(content), Msg::Saved);
                    }
                    Err(e) => self.log(e.to_string()),
                }
            }
            Msg::Saved(result) => {
                self.busy = false;
                match result {
                    Ok(true) => {
                        self.log(self.t("Project JSON saved", "JSON do projeto salvo").into())
                    }
                    Ok(false) => {}
                    Err(e) => self.log(e),
                }
            }
        }
        Task::none()
    }
    fn table(&self) -> Element<'_, Msg> {
        let mut table = column![row![
            text("Tag").width(200),
            text("Function Tag").width(200),
            text(self.t("Unit / decision", "Unidade / decisão"))
        ]
        .spacing(12)]
        .spacing(8);
        for (n, i) in self.project.instruments.iter().enumerate() {
            if format!("{} {} {}", i.tag, i.function, i.unit)
                .to_lowercase()
                .contains(&self.query.to_lowercase())
            {
                let decision = match i.decision.as_str() {
                    "accepted" => self.t("Accepted", "Aceito"),
                    "rejected" => self.t("Rejected", "Rejeitado"),
                    _ => self.t("Pending", "Pendente"),
                };
                table = table.push(
                    row![
                        button(text(&i.tag))
                            .on_press_maybe(self.staged.is_none().then_some(Msg::Select(n)))
                            .width(200),
                        text(&i.function).width(200),
                        text(format!("{} / {}", i.unit, decision))
                    ]
                    .spacing(12),
                );
            }
        }
        table.into()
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
            body = body.push(container(column![text(format!("{}: {} · {}",self.t("Pending replacement — records", "Substituição pendente — registros"),p.instruments.len(),p.name)),text(p.instruments.iter().take(12).map(|i|i.tag.as_str()).collect::<Vec<_>>().join(", ")),text(self.t("Imported tags remain pending. No automatic HMI function or unit assignment.","Tags importadas ficam pendentes. Sem atribuição automática de função HMI ou unidade.")),row![button(self.t("Confirm replacement","Confirmar substituição")).on_press(Msg::Confirm),button(self.t("Cancel","Cancelar")).on_press(Msg::Cancel)].spacing(12)].spacing(10)).padding(16).style(container::rounded_box));
        }
        let content: Element<'_, Msg> = match self.page {
   Page::Overview | Page::Quality => {
    let accepted = self.project.instruments.iter().filter(|i|i.decision == "accepted").count();
    column![text(format!("{}: {}",self.t("Project","Projeto"),self.project.name)),text(format!("{}: {}",self.t("Instruments","Instrumentos"),self.project.instruments.len())).size(24),text(format!("{}: {accepted}",self.t("Accepted","Aceitos"))),text(self.t("Source → parser → review → registry → explicit HMI mapping → JSON", "Origem → parser → revisão → registro → vínculo HMI explícito → JSON")),text(self.t("Semantic ISA validation and commissioning are not evaluated.", "Validação semântica ISA e comissionamento não avaliados."))].spacing(20).into()
   },
   Page::Projects => column![text_input(self.t("Project name","Nome do projeto"),&self.project.name).on_input(Msg::Name),text(self.t("One in-memory project. Save JSON before replacing it.","Um projeto em memória. Salve JSON antes de substituí-lo."))].spacing(12).into(),
   Page::Import => column![text(self.t("Local UTF-8 ASCII DXF, up to 2 MB; no BLOCKS section.","DXF ASCII UTF-8 local, até 2 MB; sem seção BLOCKS.")),button(self.t("Choose DXF file","Selecionar arquivo DXF")).on_press_maybe(ready.then_some(Msg::Open(Kind::Dxf))),button(self.t("Choose PDF file","Selecionar arquivo PDF")).on_press_maybe(ready.then_some(Msg::OpenPdf)),text(self.t("PDF: local Poppler pdftotext required; max 2 MB / 20 pages. Text candidates only; no OCR, symbols or topology. Spatial matches may be incomplete or wrong.","PDF: requer Poppler pdftotext local; máximo 2 MB / 20 páginas. Somente candidatas textuais; sem OCR, símbolos ou topologia. Associações espaciais podem estar incompletas ou incorretas.")),text(self.t("Tags remain candidates. Function and unit are not inferred.","Tags permanecem candidatas. Função e unidade não são inferidas."))].spacing(18).into(),
   Page::Review => {
    let mut c = column![text_input(self.t("Search tags","Buscar tags"),&self.query).on_input(Msg::Search),self.table()].spacing(14);
    if let Some(i) = self.selected.and_then(|n|self.project.instruments.get(n)) {
     c = c.push(text(format!("{} · {} · handle {} · X={:?} Y={:?}",i.tag,i.layer,i.handle,i.x,i.y)))
      .push(row![button(self.t("Accept","Aceitar")).on_press_maybe(ready.then_some(Msg::Decision("accepted"))),button(self.t("Reject","Rejeitar")).on_press_maybe(ready.then_some(Msg::Decision("rejected"))),button(self.t("Pending","Pendente")).on_press_maybe(ready.then_some(Msg::Decision("pending")))].spacing(10));
     for s in &i.pdf_sources {
      c = c.push(text(format!("PDF · p.{} · {} · bbox {:?} · {} · {}",s.page,s.method,s.bbox,s.coordinates,s.raw_text.replace('\n'," / "))));
     }
    } c.into()
   },
   Page::Registry => {
    let mut c = column![button(self.t("Load registry CSV","Carregar CSV do registro")).on_press_maybe(ready.then_some(Msg::Open(Kind::Registry))),text("tag_no_norm,function_tag_norm,unit_canonical,description,status")].spacing(12);
    for m in &self.registry { c = c.push(text(format!("{} → {} [{}] · {} · {}",m.tag_no_norm,m.function_tag_norm,m.unit_canonical,m.status,m.description))); } c.into()
   },
   Page::Units => {
    let mut c = column![text(self.t("Aliases only. No value conversion. bar ≠ barg.","Somente aliases. Sem conversão de valores. bar ≠ barg.")),button(self.t("Replace catalog JSON (clears registry)","Substituir catálogo JSON (limpa registro)")).on_press_maybe(ready.then_some(Msg::Open(Kind::Units)))].spacing(12);
    for u in &self.catalog.units { c = c.push(text(format!("{} ← {}",u.canonical,u.aliases.join(", ")))); } c.into()
   },
   Page::Mapping => {
    let mut c = column![text(self.t("Active rows only; no heuristics. Existing mappings preserved.","Somente ativos; sem heurística. Vínculos existentes preservados.")),checkbox(self.expand).label(self.t("Expand multiple function/unit pairs","Expandir múltiplos pares função/unidade")).on_toggle(Msg::Expand)].spacing(12);
    for i in self.project.instruments.iter().filter(|i|i.function.is_empty()) {
     let matches = domain::candidates(&i.tag,&self.registry).iter().map(|m|format!("{} [{}]",m.function_tag_norm,m.unit_canonical)).collect::<Vec<_>>().join("; ");
     c = c.push(text(format!("{} → {}",i.tag,matches)));
    }
    c.push(button(self.t("Prepare mapping preview","Preparar prévia de vínculos")).on_press_maybe(ready.then_some(Msg::Map))).into()
   },
   Page::Export => column![checkbox(self.accepted_only).label(self.t("Accepted only","Somente aceitos")).on_toggle(Msg::Accepted),button(self.t("Save project JSON…","Salvar JSON do projeto…")).on_press_maybe((!self.busy).then_some(Msg::Save)),text(self.t("Desktop DTO JSON only; not CLI PidModel or previous Leptos JSON. Target exporters not connected.","Somente DTO JSON desktop; não é PidModel CLI nem JSON Leptos anterior. Exportadores de destino não conectados."))].spacing(18).into(),
   Page::Activity => { let mut c = Column::new().spacing(10); for e in self.events.iter().rev() { c = c.push(text(e)); } c.into() },
   Page::Symbols => text(self.t("Symbol catalog integration pending; no certified ISA symbol library bundled.","Integração ao catálogo de símbolos pendente; sem biblioteca ISA certificada incluída.")).into(),
   Page::Preview => column![text(self.t("Graphical canvas port pending. Table fallback; original coordinates available in review and JSON.","Canvas gráfico pendente. Prévia em tabela; coordenadas originais na revisão e JSON.")),self.table()].spacing(18).into(),
   Page::Settings => text(self.t("Language/theme are session settings. No telemetry or live plant connection. No accessibility certification. JSON restore, persistent settings, undo and graphical canvas remain pending.","Idioma/tema valem para a sessão. Sem telemetria ou conexão com a planta. Sem certificação de acessibilidade. Restauração JSON, preferências persistentes, desfazer e canvas gráfico pendentes.")).into(),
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
}
async fn read_file(kind: Kind) -> Result<Option<(String, String)>, String> {
    let (label, extension) = match kind {
        Kind::Dxf => ("DXF", "dxf"),
        Kind::Registry => ("CSV", "csv"),
        Kind::Units => ("JSON", "json"),
    };
    let Some(file) = rfd::AsyncFileDialog::new()
        .add_filter(label, &[extension])
        .pick_file()
        .await
    else {
        return Ok(None);
    };
    if std::fs::metadata(file.path())
        .map_err(|e| e.to_string())?
        .len()
        > 2_000_000
    {
        return Err("Maximum 2 MB / Máximo de 2 MB".into());
    }
    let name = file.file_name();
    let bytes = file.read().await;
    if bytes.len() > 2_000_000 {
        return Err("Maximum 2 MB / Máximo de 2 MB".into());
    }
    let source =
        String::from_utf8(bytes).map_err(|_| "UTF-8 required / UTF-8 obrigatório".to_string())?;
    Ok(Some((name, source)))
}
async fn save_file(content: String) -> Result<bool, String> {
    let Some(file) = rfd::AsyncFileDialog::new()
        .set_file_name("pid2hmi-project.json")
        .add_filter("JSON", &["json"])
        .save_file()
        .await
    else {
        return Ok(false);
    };
    file.write(content.as_bytes())
        .await
        .map_err(|e| e.to_string())?;
    Ok(true)
}
fn main() -> iced::Result {
    iced::application(App::default, App::update, App::view)
        .title("PID2HMI · Engineering review")
        .theme(App::theme)
        .window_size((1280., 820.))
        .run()
}
