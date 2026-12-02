//! Painel de revisao humana usando egui/eframe.

use crate::ReviewApp;
use hmi_core::Exporter;
use hmi_export_jointjs::JointJsExporter;
use pid_model::{Decision as ModelDecision, PidModel};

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
        let mut decisao_atual = self.app.decisao(i);

        // Limit the instrument borrow before updating the application state.
        {
            let Some(inst) = self.app.instrumentos.get_mut(i) else {
                ui.label("Selecao de instrumento invalida.");
                return;
            };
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
        }

        ui.separator();
        ui.label("Decisao do revisor:");
        egui::ComboBox::from_label("Decisao")
            .selected_text(format!("{:?}", decisao_atual))
            .show_ui(ui, |ui| {
                for decision in [
                    ModelDecision::Pendente,
                    ModelDecision::Aceito,
                    ModelDecision::Rejeitado,
                ] {
                    ui.selectable_value(&mut decisao_atual, decision, format!("{:?}", decision));
                }
            });

        ui.horizontal(|ui| {
            if ui.button("Aceitar").clicked() {
                decisao_atual = ModelDecision::Aceito;
            }
            if ui.button("Pendente").clicked() {
                decisao_atual = ModelDecision::Pendente;
            }
            if ui.button("Rejeitar").clicked() {
                decisao_atual = ModelDecision::Rejeitado;
            }
        });
        self.app.set_decisao(i, decisao_atual);

        ui.separator();
        if ui.button("Exportar modelo para JointJS").clicked() {
            let mut modelo = PidModel::new();
            for (idx, inst) in self.app.instrumentos.iter().enumerate() {
                let decisao = self.app.decisao(idx);
                if decisao == ModelDecision::Rejeitado {
                    continue;
                }
                let mut instrument = inst.clone();
                instrument.decision = Some(decisao);
                if let Err(e) = modelo.add_instrument(instrument) {
                    ui.label(format!(
                        "Erro ao adicionar instrumento {}: {}",
                        inst.tag.raw, e
                    ));
                }
            }
            match JointJsExporter::default().export(&modelo) {
                Ok(json) => ui.label(format!("JointJS: {} bytes", json.len())),
                Err(e) => ui.label(format!("Erro ao exportar: {e}")),
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pid_model::Instrument;

    fn render(app: &mut ReviewApp) {
        let context = egui::Context::default();
        let _ = context.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ReviewPanel::new(app).show(ui);
            });
        });
    }

    #[test]
    fn no_selection_renders_without_panic() {
        render(&mut ReviewApp::new());
    }

    #[test]
    fn invalid_selection_renders_without_panic() {
        let mut app = ReviewApp::new();
        app.carregar(vec![Instrument::default()]);
        app.selecionado = Some(42);
        render(&mut app);
        assert!(app.decisoes.is_empty());
    }

    #[test]
    fn valid_selection_keeps_decision_consistent() {
        let mut app = ReviewApp::new();
        app.carregar(vec![Instrument::default()]);
        app.set_decisao(0, ModelDecision::Aceito);
        render(&mut app);
        assert_eq!(app.decisao(0), ModelDecision::Aceito);
        assert_eq!(app.instrumentos[0].decision, Some(ModelDecision::Aceito));
    }
}
