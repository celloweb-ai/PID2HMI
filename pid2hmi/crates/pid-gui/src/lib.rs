//! Interface grafica de revisao humana (egui/eframe).

pub mod review;

pub use review::{Decision, ReviewApp, ReviewPanel};

use hmi_core::Exporter;
use pid_model::Instrument;

/// Estado compartilhado entre painel lateral e painel central.
pub struct ReviewApp {
    pub instrumentos: Vec<Instrument>,
    pub selecionado: Option<usize>,
    publico_decisoes: std::collections::HashMap<usize, Decision>,
}

impl ReviewApp {
    pub fn new() -> Self {
        ReviewApp {
            instrumentos: Vec::new(),
            selecionado: None,
            publico_decisoes: std::collections::HashMap::new(),
        }
    }

    pub fn carregar(&mut self, instrumentos: Vec<Instrument>) {
        self.instrumentos = instrumentos;
        self.publico_decisoes.clear();
        self.selecionado = if instrumentos.is_empty() { None } else { Some(0) };
    }

    pub fn decisao(&self, indice: usize) -> Decision {
        *self.publico_decisoes.get(&indice).unwrap_or(&Decision::Pendente)
    }

    pub fn set_decisao(&mut self, indice: usize, decisao: Decision) {
        self.publico_decisoes.insert(indice, decisao);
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
                egui::Grid::new("grid_instrumentos").striped(true).show(ui, |ui| {
                    for (i, inst) in self.instrumentos.iter().enumerate() {
                        let selecionado = self.selecionado == Some(i);
                        if ui.selectable_label(selecionado, &inst.tag.raw).clicked() {
                            self.selecionado = Some(i);
                        }
                        ui.label(&inst.layer);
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
pub fn exportar_para<E: Exporter>(exporter: &E, modelo: &pid_model::PidModel) -> anyhow::Result<String> {
    exporter.export(modelo)
}
