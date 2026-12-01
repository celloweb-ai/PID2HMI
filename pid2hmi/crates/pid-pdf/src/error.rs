//! Tipos de erro da entrada PDF.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum PdfError {
    #[error("extracao de PDF nao disponivel (compile com a feature `pdfium`)")]
    NotImplemented,
    #[error("biblioteca PDFium indisponivel: {0}")]
    PdfiumUnavailable(String),
    #[error("PDF invalido: {0}")]
    InvalidPdf(String),
    #[error("pagina {0} fora do intervalo")]
    PageOutOfRange(usize),
}

pub type Result<T> = std::result::Result<T, PdfError>;
