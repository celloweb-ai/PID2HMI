//! Integração opt-in: valida antes de gerar qualquer artefato.
//! Preserva o renderizador legado; não certifica layout nem dinâmica UARU.
use std::collections::{BTreeMap, BTreeSet};
use anyhow::{anyhow, ensure, Result};
use hmi_core::{ExportOptions, Exporter};
use pid_model::PidModel;
use crate::{PiVisionExporter, PiVisionStaticBundle, PiVisionCustomSymbolPackage};
use crate::uaru::{validate_display_name, check_limit, Domain, LimitStatus, TraceRow, PERFORMANCE_LIMITS};

#[derive(Debug, Clone)]
pub struct UaruExportContext {
    pub display: String,
    pub domain: Domain,
    pub traces: Vec<TraceRow>,
    /// Contagens de engenharia revisadas; ausência nunca equivale a zero.
    pub performance: BTreeMap<String, usize>,
}

#[derive(Debug, Clone)]
pub struct UaruExportResult<T> {
    pub artifact: T,
    pub warnings: Vec<String>,
    pub traces: Vec<TraceRow>,
}

impl UaruExportContext {
    pub fn preflight(&self, model: &PidModel, options: &ExportOptions) -> Result<Vec<String>> {
        validate_display_name(&self.display, self.domain).map_err(|e| anyhow!("UARU: {e}"))?;
        let instruments = PiVisionExporter.filtered_instruments(model, options);
        ensure!(!instruments.is_empty(), "UARU: nenhum instrumento selecionado");
        let mut selected = BTreeSet::new();
        for inst in instruments {
            ensure!(inst.x.is_finite() && inst.y.is_finite() && inst.confidence.is_finite(), "UARU: coordenadas ou confiança inválidas");
            ensure!(selected.insert(inst.full_code()), "UARU: tag duplicada no modelo");
        }
        let mut mapped = BTreeSet::new();
        for row in &self.traces {
            row.validate(self.domain).map_err(|e| anyhow!("UARU {}: {e}", row.pid_tag))?;
            ensure!(row.display == self.display, "UARU: rastreabilidade de outra tela");
            ensure!(mapped.insert(row.pid_tag.clone()), "UARU: tag duplicada na rastreabilidade");
        }
        ensure!(selected == mapped, "UARU: tags selecionadas e rastreabilidade divergentes");
        for key in self.performance.keys() {
            ensure!(check_limit(key, 0).is_some(), "UARU: métrica não suportada: {key}");
        }
        let mut warnings = Vec::new();
        for (metric, _) in PERFORMANCE_LIMITS {
            let count = self.performance.get(*metric).ok_or_else(|| anyhow!("UARU: contagem ausente: {metric}"))?;
            match check_limit(metric, *count) {
                Some(LimitStatus::Fail) => return Err(anyhow!("UARU: limite excedido: {metric}={count}")),
                Some(LimitStatus::Warning) => warnings.push(format!("UARU: próximo do limite: {metric}={count}")),
                Some(LimitStatus::Pass) => {},
                None => return Err(anyhow!("UARU: limite desconhecido: {metric}")),
            }
        }
        ensure!(self.performance["total"] >= selected.len(), "UARU: total menor que quantidade de instrumentos");
        warnings.push("Pré-validação de engenharia apenas: renderizador legado sem layout ou dinâmica UARU homologados; contagens declaradas não são medição PI Vision.".into());
        Ok(warnings)
    }
}

impl PiVisionExporter {
    pub fn export_uaru_static_bundle(&self, model: &PidModel, options: &ExportOptions, context: &UaruExportContext) -> Result<UaruExportResult<PiVisionStaticBundle>> {
        let warnings = context.preflight(model, options)?;
        let artifact = self.export_static_bundle(model, options)?;
        Ok(UaruExportResult { artifact, warnings, traces: context.traces.clone() })
    }

    pub fn export_uaru_custom_symbol_package(&self, model: &PidModel, options: &ExportOptions, context: &UaruExportContext) -> Result<UaruExportResult<PiVisionCustomSymbolPackage>> {
        let warnings = context.preflight(model, options)?;
        let artifact = self.export_custom_symbol_package(model, options, &context.display)?;
        Ok(UaruExportResult { artifact, warnings, traces: context.traces.clone() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pid_model::Instrument;
    fn fixture() -> (PidModel, UaruExportContext) {
        let mut inst = Instrument::default();
        inst.tag.measured_variable = "F".into();
        inst.tag.modifier = "T".into();
        inst.tag.suffix = "101".into();
        let tag = inst.full_code();
        let mut model = PidModel::new();
        model.add_instrument(inst).unwrap();
        let display = "L3-8200-PRO-501".to_string();
        let row = TraceRow { pid_document: "TEST-PID".into(), pid_tag: tag, honeywell_shape: "UARUCDADataAcqlibhpati01.sha".into(), display: display.clone(), pi_af_path: "TEST-ONLY-PI-PATH".into(), engineering_unit: Some("m3/h".into()), analog: true, reviewed: true };
        let mut performance: BTreeMap<String, usize> = PERFORMANCE_LIMITS.iter().map(|(key, _)| (key.to_string(), 0)).collect();
        performance.insert("total".into(), 10);
        (model, UaruExportContext { display, domain: Domain::Marine, traces: vec![row], performance })
    }
    #[test]
    fn both_export_paths_validate_before_generation() {
        let (model, mut ctx) = fixture();
        let options = ExportOptions::default();
        assert!(PiVisionExporter.export_uaru_static_bundle(&model, &options, &ctx).is_ok());
        assert!(PiVisionExporter.export_uaru_custom_symbol_package(&model, &options, &ctx).is_ok());
        ctx.traces[0].reviewed = false;
        assert!(PiVisionExporter.export_uaru_static_bundle(&model, &options, &ctx).is_err());
        assert!(PiVisionExporter.export_uaru_custom_symbol_package(&model, &options, &ctx).is_err());
    }
    #[test]
    fn rejects_missing_metrics_excess_and_tag_mismatch() {
        let (model, ctx) = fixture();
        let options = ExportOptions::default();
        let mut missing = ctx.clone();
        missing.performance.remove("bound");
        assert!(missing.preflight(&model, &options).is_err());
        let mut excess = ctx.clone();
        excess.performance.insert("bound".into(), 701);
        assert!(excess.preflight(&model, &options).is_err());
        let mut mismatch = ctx;
        mismatch.traces[0].pid_tag = "WRONG".into();
        assert!(mismatch.preflight(&model, &options).is_err());
    }
}
