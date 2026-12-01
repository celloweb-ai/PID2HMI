//! Tipos do modelo de entrada vindo de PDF.

/// Tipo predominante de uma pagina.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageKind {
    Empty,
    Vector,
    Raster,
    Mixed,
}

/// Contagens e area usadas para classificar uma pagina.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageStats {
    pub path_objects: usize,
    pub text_objects: usize,
    pub image_objects: usize,
    /// Fracao da area da pagina coberta por imagens, de 0.0 a 1.0.
    pub image_area_ratio: f64,
}

/// Origem de uma entidade.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    PdfVector,
    PdfRaster,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BBox {
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
}

/// Referencia de rastreabilidade (substitui o handle do DXF).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SourceRef {
    /// Indice da pagina, a partir de 0.
    pub page: usize,
    pub origin: Origin,
    pub bbox: Option<BBox>,
    /// De 0.0 a 1.0. Entidades vetoriais exatas usam 1.0.
    pub confidence: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PdfEntityKind {
    Line { x1: f64, y1: f64, x2: f64, y2: f64 },
    Circle { cx: f64, cy: f64, r: f64 },
    Text { x: f64, y: f64, content: String },
}

#[derive(Debug, Clone, PartialEq)]
pub struct PdfEntity {
    pub kind: PdfEntityKind,
    pub source: SourceRef,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PdfPage {
    pub index: usize,
    pub width_pt: f64,
    pub height_pt: f64,
    pub kind: PageKind,
    pub entities: Vec<PdfEntity>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PdfDocument {
    pub pages: Vec<PdfPage>,
}
