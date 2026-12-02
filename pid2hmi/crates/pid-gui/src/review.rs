//! Painel de revisao humana usando egui/eframe.

use crate::ReviewApp;
use hmi_export_jointjs::JointJsExporter;
use pid_model::{Decision as ModelDecision, Instrument, PidModel};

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

        egui::Grid::new("grid_detalhes")
            .striped(true)
            .show(ui, |ui| {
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

                ui.label("Simbolo");
                ui.text_edit_singleline(&mut inst.symbol);
                ui.end_row();

                ui.label("Confianca (0-1)");
                ui.add(
                    egui::DragValue::new(&mut inst.confidence)
                        .speed(0.01)
                        .clamp_range(0.0..=1.0),
                );
                ui.end_row();

                ui.label("Origem");
                ui.text_edit_singleline(&mut inst.origin);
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
                if ui
                    .selectable_label(decisao_atual == ModelDecision::Pendente, "Pendente")
                    .clicked()
                {
                    decisao_atual = ModelDecision::Pendente;
                }
                if ui
                    .selectable_label(decisao_atual == ModelDecision::Aceito, "Aceito")
                    .clicked()
                {
                    decisao_atual = ModelDecision::Aceito;
                }
                if ui
                    .selectable_label(decisao_atual == ModelDecision::Corrigido, "Corrigido")
                    .clicked()
                {
                    decisao_atual = ModelDecision::Corrigido;
                }
                if ui
                    .selectable_label(decisao_atual == ModelDecision::Rejeitado, "Rejeitado")
                    .clicked()
                {
                    decisao_atual = ModelDecision::Rejeitado;
                }
            });
        self.app.set_decisao(i, decisao_atual);
        inst.decision = Some(decisao_atual);

        ui.separator();
        ui.horizontal(|ui| {
            if ui.button("Aceitar").clicked() {
                let d = ModelDecision::Aceito;
                self.app.set_decisao(i, d);
                inst.decision = Some(d);
            }
            if ui.button("Corrigir").clicked() {
                let d = ModelDecision::Corrigido;
                self.app.set_decisao(i, d);
                inst.decision = Some(d);
            }
            if ui.button("Rejeitar").clicked() {
                let d = ModelDecision::Rejeitado;
                self.app.set_decisao(i, d);
                inst.decision = Some(d);
            }
        });

        ui.separator();
        if ui.button("Exportar modelo para JointJS").clicked() {
            let mut modelo = PidModel::new();
            for (idx, inst) in self.app.instrumentos.iter().enumerate() {
                let decisao = self
                    .app
                    .decisoes
                    .get(&idx)
                    .copied()
                    .unwrap_or(ModelDecision::Pendente);
                if decisao == ModelDecision::Rejeitado {
                    continue;
                }
                match modelo.add_instrument(inst.clone()) {
                    Ok(_) => {}
                    Err(e) => {
                        ui.label(format!(
                            "Erro ao adicionar instrumento {}: {}",
                            inst.tag.raw, e
                        ));
                    }
                }
            }
            match JointJsExporter::default().export(&modelo) {
                Ok(json) => ui.label(format!("JointJS: {} bytes", json.len())),
                Err(e) => ui.label(format!("Erro ao exportar: {e}")),
            }
        }
    }
}
