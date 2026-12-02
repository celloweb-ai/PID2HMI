//! Configuração de modelos ONNX para o pipeline PP-OCRv5 + PP-LCNet_x1_0_textline_ori.

use anyhow::{bail, Result};
use std::path::{Path, PathBuf};

pub const DEFAULT_MODELS_ENV: &str = "PID2HMI_OCR_MODELS_DIR";
pub const DEFAULT_DET_MODEL: &str = "PP-OCRv5_mobile_det.onnx";
pub const DEFAULT_REC_MODEL: &str = "PP-OCRv5_mobile_rec.onnx";
pub const DEFAULT_DICT_FILE: &str = "ppocrv5_dict.txt";
pub const DEFAULT_TEXTLINE_ORI_MODEL: &str = "PP-LCNet_x1_0_textline_ori.onnx";
pub const DEFAULT_DOC_ORI_MODEL: &str = "PP-LCNet_x1_0_doc_ori.onnx";

/// Caminhos dos artefatos ONNX e parâmetros de filtragem para OCR de P&IDs.
#[derive(Debug, Clone)]
pub struct OcrModelConfig {
    /// Modelo de detecção de caixas de texto (PP-OCRv5).
    pub det_model: PathBuf,
    /// Modelo de reconhecimento de texto (PP-OCRv5).
    pub rec_model: PathBuf,
    /// Dicionário de caracteres correspondente ao modelo de reconhecimento.
    pub dict_path: PathBuf,
    /// Classificador de orientação por linha de texto (`PP-LCNet_x1_0_textline_ori`)
    /// para corrigir tags rotacionados em 90°/270° (tubulações verticais).
    pub textline_ori_model: Option<PathBuf>,
    /// Classificador opcional de orientação global da página (`PP-LCNet_x1_0_doc_ori`).
    pub doc_ori_model: Option<PathBuf>,
    /// Confiança mínima (`0.0..=1.0`) para aceitar uma região OCR na extração de tags.
    pub min_confidence: f32,
}

impl OcrModelConfig {
    /// Monta a configuração padrão PP-OCRv5 + PP-LCNet_x1_0_textline_ori a partir de uma pasta local.
    pub fn from_models_dir(dir: impl AsRef<Path>) -> Self {
        let base = dir.as_ref();
        let doc_ori_candidate = base.join(DEFAULT_DOC_ORI_MODEL);
        Self {
            det_model: base.join(DEFAULT_DET_MODEL),
            rec_model: base.join(DEFAULT_REC_MODEL),
            dict_path: base.join(DEFAULT_DICT_FILE),
            textline_ori_model: Some(base.join(DEFAULT_TEXTLINE_ORI_MODEL)),
            doc_ori_model: doc_ori_candidate.exists().then_some(doc_ori_candidate),
            min_confidence: 0.50,
        }
    }

    /// Resolve a pasta de modelos a partir de `PID2HMI_OCR_MODELS_DIR` (ou `./ocr-models`).
    pub fn from_env() -> Self {
        let dir = std::env::var_os(DEFAULT_MODELS_ENV)
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("ocr-models"));
        Self::from_models_dir(dir)
    }

    /// Verifica se todos os arquivos obrigatórios (det, rec, dict e textline_ori quando configurado) existem.
    pub fn validate_files(&self) -> Result<()> {
        let mut missing = Vec::new();
        if !self.det_model.is_file() {
            missing.push(format!("det: {}", self.det_model.display()));
        }
        if !self.rec_model.is_file() {
            missing.push(format!("rec: {}", self.rec_model.display()));
        }
        if !self.dict_path.is_file() {
            missing.push(format!("dict: {}", self.dict_path.display()));
        }
        if let Some(ori) = &self.textline_ori_model {
            if !ori.is_file() {
                missing.push(format!("textline_ori: {}", ori.display()));
            }
        }
        if let Some(doc_ori) = &self.doc_ori_model {
            if !doc_ori.is_file() {
                missing.push(format!("doc_ori: {}", doc_ori.display()));
            }
        }

        if !missing.is_empty() {
            bail!(
                "OCR models not found (configure {DEFAULT_MODELS_ENV} with PP-OCRv5 + PP-LCNet_x1_0_textline_ori): {}",
                missing.join(", ")
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_models_dir_sets_pp_ocrv5_and_textline_ori_defaults() {
        let cfg = OcrModelConfig::from_models_dir("/tmp/nonexistent-pid2hmi-models");
        assert!(cfg.det_model.ends_with(DEFAULT_DET_MODEL));
        assert!(cfg.rec_model.ends_with(DEFAULT_REC_MODEL));
        assert!(cfg.dict_path.ends_with(DEFAULT_DICT_FILE));
        assert_eq!(
            cfg.textline_ori_model.as_deref(),
            Some(
                Path::new("/tmp/nonexistent-pid2hmi-models")
                    .join(DEFAULT_TEXTLINE_ORI_MODEL)
                    .as_path()
            )
        );
        let err = cfg
            .validate_files()
            .expect_err("modelos inexistentes devem gerar erro acionavel");
        let msg = err.to_string();
        assert!(msg.contains(DEFAULT_MODELS_ENV));
        assert!(msg.contains(DEFAULT_TEXTLINE_ORI_MODEL));
    }
}
