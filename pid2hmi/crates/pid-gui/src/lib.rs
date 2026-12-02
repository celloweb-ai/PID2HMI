//! Interface grafica de revisao humana (egui/eframe).

pub mod review;

pub use pid_model::Decision;
pub use review::{ReviewApp, ReviewPanel};

use hmi_core::Exporter;
use pid_isa::IsaTag;
use pid_model::{Decision as ModelDecision, Instrument, PidModel};

/// Estado compartilhado entre painel lateral e painel central.
pub struct ReviewApp {
    pub instrumentos: Vec<Instrument>,
    pub selecionado: Option<usize>,
    pub decisoes: std::collections::HashMap<usize, ModelDecision>,
}

impl ReviewApp {
    pub fn new() -> Self {
        ReviewApp {
            instrumentos: Vec::new(),
            selecionado: None,
            decisoes: std::collections::HashMap::new(),
        }
    }

    pub fn carregar(&mut self, instrumentos: Vec<Instrument>) {
        self.instrumentos = instrumentos;
        self.decisoes.clear();
        self.selecionado = if instrumentos.is_empty() {
            None
        } else {
            Some(0)
        };
    }

    pub fn decisao(&self, indice: usize) -> ModelDecision {
        *self
            .decisoes
            .get(&indice)
            .unwrap_or(&ModelDecision::Pendente)
    }

    pub fn set_decisao(&mut self, indice: usize, decisao: ModelDecision) {
        self.decisoes.insert(indice, decisao);
    }

    /// Valida a tag de um instrumento com o parser ISA-5.1.
    pub fn validar_tag(&self, indice: usize) -> bool {
        let Some(inst) = self.instrumentos.get(indice) else {
            return false;
        };
        pid_isa::parse_tag(&inst.tag.raw).is_ok()
    }

    /// Retorna true se pelo menos um instrumento tem decisao Aceito.
    pub fn tem_aceito(&self) -> bool {
        self.decisoes.values().any(|d| *d == ModelDecision::Aceito)
    }
}

impl Default for ReviewApp {
    fn default() -> Self {
        Self::new()
    }
}

impl eframe::App for ReviewApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::SidePanel::left("lista_instrumentos")
            .resizable(true)
            .default_width(260.0)
            .show(ctx, |ui| {
                ui.heading("Instrumentos");
                egui::Grid::new("grid_instrumentos")
                    .striped(true)
                    .show(ui, |ui| {
                        for (i, inst) in self.instrumentos.iter().enumerate() {
                            let selecionado = self.selecionado == Some(i);
                            let valida = self.validar_tag(i);
                            let decisao = self.decisao(i);
                            let label = if valida {
                                inst.tag.raw.clone()
                            } else {
                                format!("{} (tag invalida)", inst.tag.raw)
                            };
                            if ui.selectable_label(selecionado, &label).clicked() {
                                self.selecionado = Some(i);
                            }
                            ui.label(&inst.layer);
                            ui.label(format!("{:?}", decisao));
                            ui.end_row();
                        }
                    });
                ui.separator();
                if ui.button("Carregar exemplo").clicked() {
                    self.carregar(vec![
                        Instrument {
                            tag: pid_isa::IsaTag {
                                measured_variable: "F".into(),
                                modifier: "T".into(),
                                suffix: "101".into(),
                                raw: "FT-101".into(),
                            },
                            x: 100.0,
                            y: 200.0,
                            layer: "INSTRUMENTS".into(),
                            symbol: "circle".into(),
                            confidence: 1.0,
                            origin: "exemplo".into(),
                            decision: None,
                        },
                        Instrument {
                            tag: pid_isa::IsaTag {
                                measured_variable: "F".into(),
                                modifier: "IC".into(),
                                suffix: "201".into(),
                                raw: "FIC-201".into(),
                            },
                            x: 300.0,
                            y: 200.0,
                            layer: "INSTRUMENTS".into(),
                            symbol: "circle".into(),
                            confidence: 1.0,
                            origin: "exemplo".into(),
                            decision: None,
                        },
                    ]);
                }
            });

        egui::CentralPanel::default().show(ctx, |ui| {
            ReviewPanel::new(self).show(ui);
        });
    }
}

/// Exportacao do modelo para um alvo HMI.
#[allow(dead_code)]
pub fn exportar_para<E: Exporter>(exporter: &E, modelo: &PidModel) -> anyhow::Result<String> {
    exporter.export(modelo)
}
