//! Backend PDFium (feature `pdfium`).
//!
//! ATENCAO: este arquivo NAO foi compilado nem executado. Pontos a verificar
//! na primeira compilacao:
//! - nomes exatos de `PdfPathSegments::iter`, `PdfPathSegmentType` e `PdfPoints::value`;
//! - se as coordenadas dos segmentos estao no espaco do objeto (aqui assume-se
//!   que sim e aplica-se `path.matrix()`);
//! - objetos `XObjectForm` (blocos achatados) NAO sao percorridos.

use pdfium_render::prelude::{PdfPageObject, PdfPageObjectCommon, PdfPathSegmentType, Pdfium};

use crate::classify::classify_page;
use crate::error::{PdfError, Result};
use crate::path::{path_to_entities, Affine, PathSeg};
use crate::types::{
    Origin, PageStats, PdfDocument, PdfEntity, PdfEntityKind, PdfPage, SourceRef,
};

fn bind() -> Result<Pdfium> {
    let bindings = Pdfium::bind_to_library(Pdfium::pdfium_platform_library_name_at_path("./"))
        .or_else(|_| Pdfium::bind_to_system_library())
        .map_err(|e| PdfError::PdfiumUnavailable(e.to_string()))?;
    Ok(Pdfium::new(bindings))
}

fn vector_source(page: usize) -> SourceRef {
    SourceRef {
        page,
        origin: Origin::PdfVector,
        bbox: None,
        confidence: 1.0,
    }
}

pub fn extract_with_pdfium(bytes: &[u8]) -> Result<PdfDocument> {
    let pdfium = bind()?;
    let document = pdfium
        .load_pdf_from_byte_slice(bytes, None)
        .map_err(|e| PdfError::InvalidPdf(e.to_string()))?;

    let mut pages = Vec::new();

    for (index, page) in document.pages().iter().enumerate() {
        let width_pt = page.width().value as f64;
        let height_pt = page.height().value as f64;
        let page_area = (width_pt * height_pt).max(1.0);

        let mut stats = PageStats {
            path_objects: 0,
            text_objects: 0,
            image_objects: 0,
            image_area_ratio: 0.0,
        };
        let mut image_area = 0.0_f64;
        let mut entities: Vec<PdfEntity> = Vec::new();

        for object in page.objects().iter() {
            match &object {
                PdfPageObject::Path(path) => {
                    stats.path_objects += 1;

                    let matrix = path
                        .matrix()
                        .map(|m| Affine {
                            a: m.a() as f64,
                            b: m.b() as f64,
                            c: m.c() as f64,
                            d: m.d() as f64,
                            e: m.e() as f64,
                            f: m.f() as f64,
                        })
                        .unwrap_or(Affine::IDENTITY);

                    let mut segs: Vec<PathSeg> = Vec::new();
                    for seg in path.segments().iter() {
                        let (px, py) = seg.point();
                        let (x, y) = (px.value as f64, py.value as f64);
                        match seg.segment_type() {
                            PdfPathSegmentType::MoveTo => segs.push(PathSeg::MoveTo(x, y)),
                            PdfPathSegmentType::LineTo => segs.push(PathSeg::LineTo(x, y)),
                            PdfPathSegmentType::BezierTo => {
                                segs.push(PathSeg::BezierPoint(x, y))
                            }
                            _ => {}
                        }
                        if seg.is_close() {
                            segs.push(PathSeg::Close);
                        }
                    }

                    for kind in path_to_entities(&segs, &matrix).entities {
                        entities.push(PdfEntity {
                            kind,
                            source: vector_source(index),
                        });
                    }
                }
                PdfPageObject::Text(text) => {
                    stats.text_objects += 1;
                    let content = text.text();
                    if content.trim().is_empty() {
                        continue;
                    }
                    let (x, y) = text.get_translation();
                    entities.push(PdfEntity {
                        kind: PdfEntityKind::Text {
                            x: x.value as f64,
                            y: y.value as f64,
                            content,
                        },
                        source: vector_source(index),
                    });
                }
                PdfPageObject::Image(image) => {
                    stats.image_objects += 1;
                    if let (Ok(w), Ok(h)) = (image.width(), image.height()) {
                        image_area += (w.value as f64) * (h.value as f64);
                    }
                }
                _ => {}
            }
        }

        stats.image_area_ratio = (image_area / page_area).min(1.0);
        let kind = classify_page(&stats);

        pages.push(PdfPage {
            index,
            width_pt,
            height_pt,
            kind,
            entities,
        });
    }

    Ok(PdfDocument { pages })
}
