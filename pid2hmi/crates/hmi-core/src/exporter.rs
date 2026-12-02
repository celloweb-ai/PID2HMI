//! Trait Exporter com metodos de exportacao e opcoes de filtramento.

use anyhow::Result;
use pid_model::{Decision, PidModel};

/// Opcoes de exportacao para um alvo HMI.
#[derive(Debug, Clone, Default)]
pub struct ExportOptions {
    /// Se true, so exporta instrumentos com decisao Aceito.
    pub only_accepted: bool,
    /// Se true, pula instrumentos com decisao Rejeitado.
    pub skip_rejected: bool,
    /// Se true, inclui simbolo, confianca e origem na saida.
    pub include_metadata: bool,
}

pub trait Exporter {
    fn export(&self, model: &PidModel) -> Result<String>;

    /// Exporta com opcoes personalizadas.
    fn export_with_options(&self, model: &PidModel, options: &ExportOptions) -> Result<String> {
        let _ = options;
        self.export(model)
    }

    fn target_name(&self) -> &str;

    /// Retorna os instrumentos filtrados conforme as opcoes.
    fn filtered_instruments<'a>(
        &self,
        model: &'a PidModel,
        options: &ExportOptions,
    ) -> Vec<&'a pid_model::Instrument> {
        model
            .instruments
            .iter()
            .filter(|inst| {
                if options.only_accepted && inst.decision != Some(Decision::Aceito) {
                    return false;
                }
                if options.skip_rejected && inst.decision == Some(Decision::Rejeitado) {
                    return false;
                }
                true
            })
            .collect()
    }
}
