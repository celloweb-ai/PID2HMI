//! Extracao de entidades de um PDF.
//!
//! Sem a feature `pdfium` devolve `NotImplemented`. Com a feature, usa o
//! backend PDFium (apenas caminho vetorial; sem OCR).

#[cfg(not(feature = "pdfium"))]
use crate::error::PdfError;
use crate::error::Result;
use crate::types::PdfDocument;

#[cfg(feature = "pdfium")]
pub fn extract_document(bytes: &[u8]) -> Result<PdfDocument> {
    crate::pdfium_backend::extract_with_pdfium(bytes)
}

#[cfg(not(feature = "pdfium"))]
pub fn extract_document(_bytes: &[u8]) -> Result<PdfDocument> {
    Err(PdfError::NotImplemented)
}

#[cfg(all(test, not(feature = "pdfium")))]
mod tests {
    use super::*;

    #[test]
    fn sem_feature_pdfium_devolve_not_implemented() {
        assert!(matches!(
            extract_document(b"%PDF-1.7"),
            Err(PdfError::NotImplemented)
        ));
    }
}
