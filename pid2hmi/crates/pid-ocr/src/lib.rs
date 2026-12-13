//! OCR para P&IDs escaneados usando `oar-ocr 0.11.1` (`Apache-2.0`) com:
//! - **PP-OCRv5** (`PP-OCRv5_mobile_det.onnx` + `PP-OCRv5_mobile_rec.onnx` + `ppocrv5_dict.txt`)
//! - **PP-LCNet_x1_0_textline_ori** (`PP-LCNet_x1_0_textline_ori.onnx`) para leitura de tags
//!   rotacionados em 90°/270° (típicos em tubulações verticais de P&IDs industriais).
//!
//! O motor ONNX Runtime fica atrás da feature flag `oar-ocr` para manter o build padrão leve,
//! permitindo validação dedicada de `ort-sys` em Linux e Windows MSVC.

pub mod config;
pub mod engine;
pub mod postprocess;

pub use config::{
    OcrModelConfig, DEFAULT_DET_MODEL, DEFAULT_DICT_FILE, DEFAULT_DOC_ORI_MODEL,
    DEFAULT_MODELS_ENV, DEFAULT_REC_MODEL, DEFAULT_TEXTLINE_ORI_MODEL,
};
pub use engine::{ocr_backend_enabled, OarOcrEngine};
pub use postprocess::{
    bbox_iou, extract_pid_tags_from_spans, fuse_overlapping_tile_spans_wbf, is_rotated_90_or_270,
    OcrTagCandidate, OcrTextSpan,
};
