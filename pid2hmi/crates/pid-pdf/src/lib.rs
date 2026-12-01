//! Entrada de P&IDs em PDF (vetorial e raster).
//!
//! Esqueleto: define tipos, o classificador de paginas e a API de extracao.
//! A extracao real (PDFium, OCR, deteccao de simbolos) ainda nao existe.

pub mod classify;
pub mod error;
pub mod extract;
pub mod types;

pub use classify::classify_page;
pub use error::{PdfError, Result};
pub use extract::extract_document;
pub use types::{
    BBox, Origin, PageKind, PageStats, PdfDocument, PdfEntity, PdfEntityKind, PdfPage, SourceRef,
};
