//! Extracao de entidades de um PDF.
//!
//! Stub: o caminho vetorial (PDFium) e o raster (OCR e deteccao de simbolos)
//! serao implementados em fases proprias.

use crate::error::{PdfError, Result};
use crate::types::PdfDocument;

pub fn extract_document(_bytes: &[u8]) -> Result<PdfDocument> {
    Err(PdfError::NotImplemented)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracao_ainda_nao_implementada() {
        assert!(matches!(
            extract_document(b"%PDF-1.7"),
            Err(PdfError::NotImplemented)
        ));
    }
}
