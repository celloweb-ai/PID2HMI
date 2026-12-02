//! Importação assíncrona de P&IDs escaneados via `pid-ocr` (`oar-ocr`, Apache-2.0):
//! PP-OCRv5 + PP-LCNet_x1_0_textline_ori (suporte a tags rotacionados em 90°/270°).

use crate::domain::{Instrument, Project};
use crate::pdf::PdfSource;
use pid_ocr::{extract_pid_tags_from_spans, OarOcrEngine, OcrModelConfig, OcrTagCandidate};
use std::path::Path;

/// Abre diálogo nativo de imagem escaneada e executa o pipeline OCR fora da thread da UI.
pub async fn choose_scanned_image() -> Result<Option<Project>, String> {
    let Some(file) = rfd::AsyncFileDialog::new()
        .add_filter(
            "Scanned P&ID Image (PNG / JPG / TIFF / BMP / WebP)",
            &["png", "jpg", "jpeg", "tif", "tiff", "bmp", "webp"],
        )
        .pick_file()
        .await
    else {
        return Ok(None);
    };
    let path = file.path().to_path_buf();
    tokio::task::spawn_blocking(move || import_scanned_image(&path))
        .await
        .map_err(|e| format!("OCR worker failed / Worker OCR interrompido: {e}"))?
        .map(Some)
}

/// Executa OCR PP-OCRv5 + PP-LCNet_x1_0_textline_ori em uma imagem local.
pub fn import_scanned_image(path: &Path) -> Result<Project, String> {
    let config = OcrModelConfig::from_env();
    let engine = OarOcrEngine::new(&config).map_err(|e| e.to_string())?;
    let spans = engine
        .recognize_image_path(path, 1)
        .map_err(|e| e.to_string())?;
    let candidates = extract_pid_tags_from_spans(&spans, config.min_confidence);
    if candidates.is_empty() {
        return Err(
            "OCR finished with zero ISA tags above confidence threshold / OCR concluído sem tags ISA acima do limiar de confiança."
                .to_string(),
        );
    }
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("scanned-pid")
        .to_string();
    Ok(candidates_to_project(name, &candidates))
}

/// Converte candidatos OCR (incluindo tags rotacionados em 90°/270°) em `domain::Project`
/// com todas as tags em estado `pending` para revisão humana obrigatória.
pub fn candidates_to_project(name: String, candidates: &[OcrTagCandidate]) -> Project {
    let instruments = candidates
        .iter()
        .enumerate()
        .map(|(idx, cand)| {
            let cx = (cand.bbox[0] + cand.bbox[2]) * 0.5;
            let cy = (cand.bbox[1] + cand.bbox[3]) * 0.5;
            let method = match cand.orientation_deg {
                Some(deg) if cand.rotated => {
                    format!("ocr-pp-ocrv5-rot{:.0}", deg.rem_euclid(360.0))
                }
                _ => "ocr-pp-ocrv5".to_string(),
            };
            Instrument {
                tag: cand.tag_code.clone(),
                function: String::new(),
                unit: String::new(),
                description: String::new(),
                alarms: None,
                assignment_source: String::new(),
                decision: "pending".to_string(),
                layer: if cand.rotated {
                    "OCR_ROTATED".to_string()
                } else {
                    "OCR".to_string()
                },
                handle: format!("ocr-{}", idx + 1),
                x: Some(cx),
                y: Some(cy),
                pdf_sources: vec![PdfSource {
                    page: cand.page,
                    page_size: [0.0, 0.0],
                    bbox: cand.bbox,
                    method,
                    raw_text: format!("{} (conf={:.2})", cand.raw_text, cand.confidence),
                    coordinates: "image-px-top-left".to_string(),
                }],
            }
        })
        .collect();
    Project { name, instruments }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn candidates_to_project_preserves_rotated_90_270_tags_as_pending() {
        let candidates = vec![
            OcrTagCandidate {
                tag_code: "FT-101".into(),
                raw_text: "FT-101".into(),
                confidence: 0.93,
                bbox: [10.0, 20.0, 90.0, 40.0],
                orientation_deg: Some(0.0),
                rotated: false,
                page: 1,
            },
            OcrTagCandidate {
                tag_code: "PT-202".into(),
                raw_text: "PT-202".into(),
                confidence: 0.86,
                bbox: [200.0, 100.0, 220.0, 180.0],
                orientation_deg: Some(270.0),
                rotated: true,
                page: 1,
            },
        ];

        let project = candidates_to_project("scan.png".into(), &candidates);
        assert_eq!(project.instruments.len(), 2);
        assert_eq!(project.instruments[0].decision, "pending");
        assert_eq!(project.instruments[0].layer, "OCR");
        assert_eq!(project.instruments[0].pdf_sources[0].method, "ocr-pp-ocrv5");
        assert_eq!(project.instruments[1].layer, "OCR_ROTATED");
        assert_eq!(
            project.instruments[1].pdf_sources[0].method,
            "ocr-pp-ocrv5-rot270"
        );
    }
}
