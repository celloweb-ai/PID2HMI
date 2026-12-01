//! Painel de revisao humana usando egui/eframe.

use pid_model::{Instrument, PidModel};
use crate::ReviewApp;
use crate::Decision;
use hmi_export_jointjs::JointJsExporter;

/// Componente de revisao de um unico instrumento.
pub struct ReviewPanel<'a> {
    app: &'a mut ReviewApp,
}

impl<'a> ReviewPanel<'a> {
    pub fn new(app: &'a mut ReviewApp) -> Self {
        ReviewPanel { app }
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        let Some(i) = self.app.selecionado else {
            ui.label("Nenhum instrumento selecionado.");
            return;
        };
        let inst = &mut self.app.instrumentos[i];

        ui.heading("Revisao do instrumento");
        ui.separator();

        egui::Grid::new("grid_detalhes").striped(true).show(ui, |ui| {
            ui.label("Tag");
            ui.text_edit_singleline(&mut inst.tag.raw);
            ui.end_row();

            ui.label("Variavel medida");
            ui.text_edit_singleline(&mut inst.tag.measured_variable);
            ui.end_row();

            ui.label("Funcao");
            ui.text_edit_singleline(&mut inst.tag.modifier);
            ui.end_row();

            ui.label("Sufixo");
            ui.text_edit_singleline(&mut inst.tag.suffix);
            ui.end_row();

            ui.label("X");
            ui.add(egui::DragValue::new(&mut inst.x).speed(1.0));
            ui.end_row();

            ui.label("Y");
            ui.add(egui::DragValue::new(&mut inst.y).speed(1.0));
            ui.end_row();

            ui.label("Camada");
            ui.text_edit_singleline(&mut inst.layer);
            ui.end_row();
        });

        ui.separator();
        ui.label("Decisao do revisor:");
        let mut decisao_atual = self.app.decisao(i);
        egui::ComboBox::from_label("Decisao")
            .selected_text(format!("{:?}", decisao_atual))
            .show_ui(ui, |ui| {
                if ui.selectable_label(decisao_atual == Decision::Pendente, "Pendente").clicked() {
                    decisao_atual = Decision::Pendente;
                }
                if ui.selectable_label(decisao_atual == Decision::Aceito, "Aceito").clicked() {
                    decisao_atual = Decision::Aceito;
                }
                if ui.selectable_label(decisao_atual == Decision::Corrigido, "Corrigido").clicked() {
                    decisao_atual = Decision::Corrigido;
                }
                if ui.selectable_label(decisao_atual == Decision::Rejeitado, "Rejeitado").clicked() {
                    decisao_atual = Decision::Rejeitado;
                }
            });
        self.app.set_decisao(i, decisao_atual);

        ui.separator();
        ui.horizontal(|ui| {
            if ui.button("Aceitar").clicked() {
                self.app.set_decisao(i, Decision::Aceito);
            }
            if ui.button("Corrigir").clicked() {
                self.app.set_decisao(i, Decision::Corrigido);
            }
            if ui.button("Rejeitar").clicked() {
                self.app.set_decisao(i, Decision::Rejeitado);
            }
        });

        ui.separator();
        if ui.button("Exportar modelo para JointJS").clicked() {
            let mut modelo = PidModel::new();
            for inst in &self.app.instrumentos {
                modelo.add_instrument(inst.clone());
            }
            match JointJsExporter::default().export(&modelo) {
                Ok(json) => ui.label(format!("JointJS: {} bytes", json.len())),
                Err(e) => ui.label(format!("Erro ao exportar: {e}")),
            }
        }
    }
}
