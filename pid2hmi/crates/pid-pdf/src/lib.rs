//! Entrada de P&IDs em PDF (vetorial e raster).
//!
//! Estado: o nucleo de geometria (`path`) e o classificador de paginas sao
//! puros e testaveis. O backend PDFium fica atras da feature `pdfium` e ainda
//! nao foi compilado nem executado. O caminho raster (OCR) nao existe.

pub mod classify;
pub mod error;
pub mod extract;
pub mod path;
pub mod types;

#[cfg(feature = "pdfium")]
pub mod pdfium_backend;

pub use classify::classify_page;
pub use error::{PdfError, Result};
pub use extract::extract_document;
pub use path::{path_to_entities, Affine, PathResult, PathSeg};
pub use types::{
    BBox, Origin, PageKind, PageStats, PdfDocument, PdfEntity, PdfEntityKind, PdfPage, SourceRef,
};
