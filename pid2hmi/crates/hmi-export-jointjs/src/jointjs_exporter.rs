//! Exportacao JSON JointJS.
//!
//! Gera `{"cells": [...]}`, o formato aceito por `graph.fromJSON`. Cada
//! instrumento vira um `standard.Circle` com a tag como rotulo.
//!
//! Convencoes:
//! - as coordenadas do modelo sao o CENTRO do simbolo;
//! - o eixo Y e invertido (DXF cresce para cima, JointJS para baixo);
//! - o canto superior esquerdo do conjunto fica em `margin`;
//! - o `id` da celula e o codigo da tag; tags duplicadas geram erro.
//!
//! Nao foi compilado nem carregado em um JointJS real.

use std::collections::HashSet;

use anyhow::{bail, Result};
use hmi_core::{ExportOptions, Exporter};
use pid_model::{Decision, PidModel};
use serde_json::{json, Value};

#[derive(Debug, Clone, PartialEq)]
pub struct JointJsExporter {
    /// Fator aplicado as coordenadas do modelo (deve ser finito e maior que zero).
    pub scale: f64,
    /// Folga, em pixels, entre a borda do diagrama e o primeiro simbolo.
    pub margin: f64,
    /// Lado do circulo de cada instrumento, em pixels.
    pub symbol_size: f64,
}

impl Default for JointJsExporter {
    fn default() -> Self {
        JointJsExporter {
            scale: 1.0,
            margin: 40.0,
            symbol_size: 40.0,
        }
    }
}

impl JointJsExporter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Monta o objeto JSON do grafo, sem serializar para texto.
    pub fn to_value(&self, model: &PidModel) -> Result<Value> {
        self.to_value_with_options(model, &ExportOptions::default())
    }

    /// Monta o objeto JSON com opcoes de exportacao.
    pub fn to_value_with_options(
        &self,
        model: &PidModel,
        options: &ExportOptions,
    ) -> Result<Value> {
        if !(self.scale.is_finite() && self.scale > 0.0) {
            bail!("escala invalida: {}", self.scale);
        }
        if !(self.symbol_size.is_finite() && self.symbol_size > 0.0) {
            bail!("tamanho de simbolo invalido: {}", self.symbol_size);
        }
        if !(self.margin.is_finite() && self.margin >= 0.0) {
            bail!("margem invalida: {}", self.margin);
        }

        let instruments = self.filtered_instruments(model, options);

        for inst in &instruments {
            if !(inst.x.is_finite() && inst.y.is_finite()) {
                bail!("coordenadas invalidas na tag {}", inst.tag.full_code());
            }
        }

        let min_x = instruments
            .iter()
            .map(|i| i.x)
            .fold(f64::INFINITY, f64::min);
        let max_y = instruments
            .iter()
            .map(|i| i.y)
            .fold(f64::NEG_INFINITY, f64::max);
        let half = self.symbol_size / 2.0;

        let mut seen: HashSet<String> = HashSet::new();
        let mut cells: Vec<Value> = Vec::with_capacity(instruments.len());

        for inst in &instruments {
            let code = inst.tag.full_code();
            if !seen.insert(code.clone()) {
                bail!("tag duplicada: {}", code);
            }

            let cx = (inst.x - min_x) * self.scale + self.margin + half;
            let cy = (max_y - inst.y) * self.scale + self.margin + half;

            let mut data = json!({
                "measured_variable": inst.tag.measured_variable.clone(),
                "modifier": inst.tag.modifier.clone(),
                "suffix": inst.tag.suffix.clone(),
                "raw": inst.tag.raw.clone(),
                "layer": inst.layer.clone()
            });

            if options.include_metadata {
                if let Some(obj) = data.as_object_mut() {
                    obj.insert("symbol".into(), json!(inst.symbol));
                    obj.insert("confidence".into(), json!(inst.confidence));
                    obj.insert("origin".into(), json!(inst.origin));
                    obj.insert(
                        "decision".into(),
                        json!(format!("{:?}", inst.decision.unwrap_or(Decision::Pendente))),
                    );
                }
            }

            cells.push(json!({
                "id": code.clone(),
                "type": "standard.Circle",
                "position": { "x": cx - half, "y": cy - half },
                "size": { "width": self.symbol_size, "height": self.symbol_size },
                "attrs": {
                    "body": { "fill": "#EDEFF0", "stroke": "#5E6A74", "strokeWidth": 2 },
                    "label": { "text": code, "fill": "#2B3640", "fontSize": 12, "fontWeight": "bold" }
                },
                "data": data
            }));
        }

        Ok(json!({
            "cells": cells,
            "pid2hmiModelVersion": model.version.clone()
        }))
    }
}

impl Exporter for JointJsExporter {
    fn export(&self, model: &PidModel) -> Result<String> {
        let value = self.to_value(model)?;
        Ok(serde_json::to_string_pretty(&value)?)
    }

    fn export_with_options(&self, model: &PidModel, options: &ExportOptions) -> Result<String> {
        let value = self.to_value_with_options(model, options)?;
        Ok(serde_json::to_string_pretty(&value)?)
    }

    fn target_name(&self) -> &str {
        "jointjs"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pid_isa::parse_tag;
    use pid_model::Instrument;

    fn inst(tag: &str, x: f64, y: f64) -> Instrument {
        Instrument {
            tag: parse_tag(tag).expect("tag valida"),
            x,
            y,
            layer: "INSTRUMENTS".to_string(),
            symbol: String::new(),
            confidence: 0.0,
            origin: String::new(),
            decision: None,
        }
    }

    fn modelo(instrumentos: Vec<Instrument>) -> PidModel {
        let mut m = PidModel::new();
        for i in instrumentos {
            let _ = m.add_instrument(i);
        }
        m
    }

    fn exportar(exp: &JointJsExporter, m: &PidModel) -> Value {
        let texto = exp.export(m).expect("deve exportar");
        serde_json::from_str(&texto).expect("saida deve ser JSON valido")
    }

    #[test]
    fn modelo_vazio_gera_cells_vazio() {
        let v = exportar(&JointJsExporter::default(), &PidModel::new());
        assert_eq!(v["cells"].as_array().map(|a| a.len()), Some(0));
    }

    #[test]
    fn instrumento_vira_circulo_com_rotulo_da_tag() {
        let v = exportar(
            &JointJsExporter::default(),
            &modelo(vec![inst("FT-101", 500.0, 300.0)]),
        );
        let c = &v["cells"][0];
        assert_eq!(c["id"], "FT-101");
        assert_eq!(c["type"], "standard.Circle");
        assert_eq!(c["attrs"]["label"]["text"], "FT-101");
        assert_eq!(c["data"]["layer"], "INSTRUMENTS");
        assert_eq!(c["size"]["width"].as_f64(), Some(40.0));
    }

    #[test]
    fn unico_instrumento_fica_na_margem() {
        let v = exportar(
            &JointJsExporter::default(),
            &modelo(vec![inst("FT-101", 500.0, 300.0)]),
        );
        assert_eq!(v["cells"][0]["position"]["x"].as_f64(), Some(40.0));
        assert_eq!(v["cells"][0]["position"]["y"].as_f64(), Some(40.0));
    }

    #[test]
    fn eixo_y_e_invertido() {
        let m = modelo(vec![inst("FT-101", 0.0, 0.0), inst("FT-102", 100.0, 100.0)]);
        let v = exportar(&JointJsExporter::default(), &m);
        assert_eq!(v["cells"][0]["position"]["x"].as_f64(), Some(40.0));
        assert_eq!(v["cells"][0]["position"]["y"].as_f64(), Some(140.0));
        assert_eq!(v["cells"][1]["position"]["x"].as_f64(), Some(140.0));
        assert_eq!(v["cells"][1]["position"]["y"].as_f64(), Some(40.0));
    }

    #[test]
    fn escala_multiplica_as_distancias() {
        let exp = JointJsExporter {
            scale: 2.0,
            ..JointJsExporter::default()
        };
        let m = modelo(vec![inst("FT-101", 0.0, 0.0), inst("FT-102", 100.0, 100.0)]);
        let v = exportar(&exp, &m);
        assert_eq!(v["cells"][1]["position"]["x"].as_f64(), Some(240.0));
        assert_eq!(v["cells"][0]["position"]["y"].as_f64(), Some(240.0));
    }

    #[test]
    fn tag_duplicada_gera_erro() {
        // O PidModel ja rejeita duplicatas em add_instrument; aqui o modelo e montado direto
        // para exercitar a defesa do exportador.
        let mut m = PidModel::new();
        m.instruments = vec![inst("FT-101", 0.0, 0.0), inst("FT101", 10.0, 10.0)];
        let erro = JointJsExporter::default()
            .export(&m)
            .expect_err("deve falhar");
        assert!(erro.to_string().contains("FT-101"));
    }

    #[test]
    fn coordenada_nao_finita_gera_erro() {
        let m = modelo(vec![inst("FT-101", f64::NAN, 0.0)]);
        assert!(JointJsExporter::default().export(&m).is_err());
    }

    #[test]
    fn configuracao_invalida_gera_erro() {
        let m = modelo(vec![inst("FT-101", 0.0, 0.0)]);
        let escala_zero = JointJsExporter {
            scale: 0.0,
            ..JointJsExporter::default()
        };
        assert!(escala_zero.export(&m).is_err());
        let margem_negativa = JointJsExporter {
            margin: -1.0,
            ..JointJsExporter::default()
        };
        assert!(margem_negativa.export(&m).is_err());
    }

    #[test]
    fn nome_do_alvo() {
        assert_eq!(JointJsExporter::default().target_name(), "jointjs");
    }
}
