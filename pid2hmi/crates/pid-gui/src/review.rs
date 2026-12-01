//! Painel de revisao humana usando egui/eframe.

use egui::Context;
use pid_isa::IsaTag;
use pid_model::{Instrument, PidModel};

/// Decisao do revisor sobre um instrumento.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Decision {
    #[default]
    Pendente,
    Aceito,
    Corrigido,
    Rejeitado,
}

/// Componente de revisao de um unico instrumento.
pub struct ReviewPanel<'a> {
    app: &'a mut super::ReviewApp,
}

impl<'a> ReviewPanel<'a> {
    pub fn new(app: &'a mut super::ReviewApp) -> Self {
        ReviewPanel { app }
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        let Some(i) = self.app.selecionado else {
            ui.label("Nenhum instrumento selecionado.");
            return;
        };
        let inst = &self.app.instrumentos[i];

        ui.heading("Revisao do instrumento");
        ui.separator();

        egui::Grid::new("grid_detalhes").striped(true).show(ui, |ui| {
            ui.label("Tag");
            ui.text_edit_singleline(&mut inst.tag.raw.clone());
            ui.end_row();

            ui.label("Variavel medida");
            ui.text_edit_singleline(&mut inst.tag.measured_variable.clone());
            ui.end_row();

            ui.label("Funcao");
            ui.text_edit_singleline(&mut inst.tag.modifier.clone());
            ui.end_row();

            ui.label("Sufixo");
            ui.text_edit_singleline(&mut inst.tag.suffix.clone());
            ui.end_row();

            ui.label("X");
            ui.add(egui::DragValue::new(&mut inst.x).speed(1.0));
            ui.end_row();

            ui.label("Y");
            ui.add(egui::DragValue::new(&mut inst.y).speed(1.0));
            ui.end_row();

            ui.label("Camada");
            ui.text_edit_singleline(&mut inst.layer.clone());
            ui.end_row();
        });

        ui.separator();
        ui.label("Decisao do revisor:");
        egui::ComboBox::from_label("Decisao")
            .selected_text(format!("{:?}", decisao_atual(inst)))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut decisao_mut(inst), Decision::Pendente, "Pendente");
                ui.selectable_value(&mut decisao_mut(inst), Decision::Aceito, "Aceito");
                ui.selectable_value(&mut decisao_mut(inst), Decision::Corrigido, "Corrigido");
                ui.selectable_value(&mut decisao_mut(inst), Decision::Rejeitado, "Rejeitado");
            });

        ui.separator();
        ui.horizontal(|ui| {
            if ui.button("Aceitar").clicked() {
                *decisao_mut(inst) = Decision::Aceito;
            }
            if ui.button("Corrigir").clicked() {
                *decisao_mut(inst) = Decision::Corrigido;
            }
            if ui.button("Rejeitar").clicked() {
                *decisao_mut(inst) = Decision::Rejeitado;
            }
        });

        ui.separator();
        if ui.button("Exportar modelo para JointJS").clicked() {
            let mut modelo = PidModel::new();
            for inst in &self.app.instrumentos {
                modelo.add_instrument(inst.clone());
            }
            // hmi_export_jointjs::JointJsExporter::default().export(&modelo)?;
            ui.label("Exportacao em desenvolvimento.");
        }
    }
}

fn decisao_atual(_inst: &Instrument) -> Decision {
    Decision::Pendente
}

fn decisao_mut<'a>(_inst: &'a mut Instrument) -> &'a mut Decision {
    static mut PENDENTE: Decision = Decision::Pendente;
    unsafe { &mut PENDENTE }
}
