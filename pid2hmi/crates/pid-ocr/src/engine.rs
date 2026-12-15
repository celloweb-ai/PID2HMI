//! Motor de inferência `oar-ocr` (Apache-2.0) com PP-OCRv5 + PP-LCNet_x1_0_textline_ori.

use crate::config::OcrModelConfig;
use crate::postprocess::OcrTextSpan;
use anyhow::Result;
use std::path::Path;

/// Indica em tempo de compilação se o backend nativo `oar-ocr` (ONNX Runtime) está habilitado.
pub const fn ocr_backend_enabled() -> bool {
    cfg!(feature = "oar-ocr")
}

#[cfg(feature = "oar-ocr")]
mod imp {
    use super::*;
    use anyhow::Context;
    use oar_ocr::oarocr::{OAROCRBuilder, OAROCR};
    use oar_ocr::utils::load_image;

    /// Wrapper seguro sobre `oar_ocr::oarocr::OAROCR` configurado para P&IDs escaneados.
    pub struct OarOcrEngine {
        pipeline: OAROCR,
    }

    impl OarOcrEngine {
        /// Inicializa o pipeline PP-OCRv5 + PP-LCNet_x1_0_textline_ori (tags 90°/270°).
        pub fn new(config: &OcrModelConfig) -> Result<Self> {
            config.validate_files()?;

            let mut builder = OAROCRBuilder::new(
                config.det_model.clone(),
                config.rec_model.clone(),
                config.dict_path.clone(),
            );
            if let Some(ori) = &config.textline_ori_model {
                builder = builder.with_text_line_orientation_classification(ori.clone());
            }
            if let Some(doc_ori) = &config.doc_ori_model {
                builder = builder.with_document_image_orientation_classification(doc_ori.clone());
            }

            let pipeline = builder
                .build()
                .map_err(|e| anyhow::anyhow!("Failed to build oar-ocr pipeline: {e}"))?;
            Ok(Self { pipeline })
        }

        /// Executa OCR em um arquivo de imagem (PNG, JPEG, BMP, TIFF, WebP).
        pub fn recognize_image_path(&self, path: &Path, page: usize) -> Result<Vec<OcrTextSpan>> {
            let image = load_image(path).with_context(|| {
                format!("Failed to load scanned P&ID image: {}", path.display())
            })?;
            let results = self
                .pipeline
                .predict(vec![image])
                .map_err(|e| anyhow::anyhow!("oar-ocr inference failed: {e}"))?;

            let mut spans = Vec::new();
            if let Some(first) = results.into_iter().next() {
                for region in first.text_regions {
                    let Some((text, confidence)) = region.text_with_confidence() else {
                        continue;
                    };
                    let bb = &region.bounding_box;
                    spans.push(OcrTextSpan {
                        text: text.to_string(),
                        confidence,
                        bbox: [
                            f64::from(bb.x_min()),
                            f64::from(bb.y_min()),
                            f64::from(bb.x_max()),
                            f64::from(bb.y_max()),
                        ],
                        orientation_deg: region.orientation_angle,
                        page,
                    });
                }
            }
            Ok(spans)
        }
    }
}

#[cfg(not(feature = "oar-ocr"))]
mod imp {
    use super::*;
    use anyhow::bail;

    /// Stub compilável quando a feature `oar-ocr` não está habilitada.
    pub struct OarOcrEngine;

    impl OarOcrEngine {
        pub fn new(config: &OcrModelConfig) -> Result<Self> {
            let _ = config;
            bail!(
                "OCR backend (oar-ocr + PP-OCRv5 + PP-LCNet_x1_0_textline_ori) is not enabled in this build. Rebuild with `--features oar-ocr` (or `--features ocr` in pid-desktop)."
            )
        }

        pub fn recognize_image_path(&self, path: &Path, _page: usize) -> Result<Vec<OcrTextSpan>> {
            bail!("OCR backend not enabled; cannot process {}", path.display())
        }
    }
}

pub use imp::OarOcrEngine;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engine_reports_missing_models_or_disabled_feature_cleanly() {
        let cfg = OcrModelConfig::from_models_dir("/tmp/nonexistent-pid2hmi-ocr-models");
        let err = match OarOcrEngine::new(&cfg) {
            Ok(_) => panic!("deve falhar sem arquivos ONNX"),
            Err(e) => e,
        };
        let msg = err.to_string();
        if ocr_backend_enabled() {
            assert!(msg.contains("OCR models not found"));
        } else {
            assert!(msg.contains("--features oar-ocr"));
        }
    }
}
