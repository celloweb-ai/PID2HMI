//! Prévia real de arquivos originais (CAD DXF/DWG, PDF e Imagens) e layout ISA-101 no WebView Tauri.

use crate::domain::Project;
use base64::Engine;
use image::ImageFormat;
use pdf_oxide::PdfDocument;
use serde::Serialize;
use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::io::Cursor;
use std::path::Path;

pub const VIEWPORT_W: f64 = 1200.0;
pub const VIEWPORT_H: f64 = 720.0;
const CAD_VIEW_W: f64 = 1600.0;
const CAD_VIEW_H: f64 = 1000.0;
const CAD_PAD: f64 = 48.0;
const MARGIN: f64 = 72.0;
const MAX_CAD_SEGMENTS: usize = 60_000;
const MAX_CAD_CIRCLES: usize = 8_000;
const MAX_CAD_TEXTS: usize = 1_500;
const MAX_IMAGE_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Debug, Clone, Serialize)]
pub struct CadTextItem {
    pub x: f64,
    pub y: f64,
    pub text: String,
}

/// Transformação afim WCS (Y-up) -> SVG (Y-down) usada para alinhar 1:1 geometria CAD e tags.
#[derive(Debug, Clone, Copy)]
pub struct CadTransform {
    pub min_x: f64,
    pub max_y: f64,
    pub scale: f64,
    pub offset_x: f64,
    pub offset_y: f64,
}

impl CadTransform {
    pub fn map(&self, x: f64, y: f64) -> (f64, f64) {
        (
            self.offset_x + (x - self.min_x) * self.scale,
            self.offset_y + (self.max_y - y) * self.scale,
        )
    }
}

/// Documento original renderizável na prévia (DXF/DWG vetorial, PDF nativo ou Imagem raster).
#[derive(Debug, Clone, Default, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SourcePreviewPayload {
    #[default]
    None,
    CadVector {
        file_name: String,
        width: f64,
        height: f64,
        entity_count: usize,
        lines_path: String,
        circles: Vec<[f64; 3]>,
        texts: Vec<CadTextItem>,
        truncated: bool,
    },
    PdfDocument {
        file_name: String,
        page_count: usize,
        pages: Vec<[f64; 2]>,
        pdf_base64: String,
    },
    RasterImage {
        file_name: String,
        mime: String,
        width: u32,
        height: u32,
        data_base64: String,
    },
}

/// Estado interno da prévia do arquivo fonte (payload serializável + transform CAD para projeção).
#[derive(Debug, Clone, Default)]
pub struct SourceBackdrop {
    pub payload: SourcePreviewPayload,
    pub cad_transform: Option<CadTransform>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PreviewOccurrence {
    pub page: usize,
    pub bbox: [f64; 4],
}

#[derive(Debug, Clone, Serialize)]
pub struct PreviewItem {
    pub index: usize,
    pub tag: String,
    pub function: String,
    pub unit: String,
    pub description: String,
    pub alarms_summary: String,
    pub assignment_source: String,
    pub decision: crate::domain::ReviewDecision,
    pub layer: String,
    pub x: f64,
    pub y: f64,
    /// Página (1-indexed) quando extraído de PDF ou imagem OCR.
    pub page: Option<usize>,
    /// Caixa delimitadora principal `[x0, y0, x1, y1]` em coordenadas do documento original (pt em PDF, px em imagem).
    pub bbox: Option<[f64; 4]>,
    /// Todas as ocorrências espaciais desta tag no documento original (para destacar duplicatas na planta).
    pub occurrences: Vec<PreviewOccurrence>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct PreviewData {
    pub width: f64,
    pub height: f64,
    pub layers: Vec<String>,
    pub items: Vec<PreviewItem>,
    pub has_source_preview: bool,
    pub source_kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pdf_diagnostics: Option<crate::pdf::PdfDiagnostics>,
}

/// Constrói a prévia vetorial SVG de um desenho DXF/DWG (`acadrust`), preservando proporção
/// e invertendo o eixo Y para orientação natural de tela.
pub fn build_cad_source_preview(file_name: &str, drawing: &pid_dxf::Drawing) -> SourceBackdrop {
    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;

    let mut include_pt = |x: f64, y: f64| {
        if x.is_finite() && y.is_finite() {
            if x < min_x {
                min_x = x;
            }
            if x > max_x {
                max_x = x;
            }
            if y < min_y {
                min_y = y;
            }
            if y > max_y {
                max_y = y;
            }
        }
    };

    for e in &drawing.entities {
        if let (Some(x), Some(y)) = (e.start_x, e.start_y) {
            include_pt(x, y);
        }
        if let (Some(x), Some(y)) = (e.end_x, e.end_y) {
            include_pt(x, y);
        }
        if let (Some(cx), Some(cy), Some(r)) = (e.center_x, e.center_y, e.radius) {
            let r = r.abs();
            include_pt(cx - r, cy - r);
            include_pt(cx + r, cy + r);
        }
    }

    if !min_x.is_finite() || !max_x.is_finite() || !min_y.is_finite() || !max_y.is_finite() {
        return SourceBackdrop::default();
    }

    let span_x = (max_x - min_x).abs().max(1.0);
    let span_y = (max_y - min_y).abs().max(1.0);
    let usable_w = CAD_VIEW_W - 2.0 * CAD_PAD;
    let usable_h = CAD_VIEW_H - 2.0 * CAD_PAD;
    let scale = (usable_w / span_x).min(usable_h / span_y);
    let draw_w = span_x * scale;
    let draw_h = span_y * scale;
    let offset_x = (CAD_VIEW_W - draw_w) * 0.5;
    let offset_y = (CAD_VIEW_H - draw_h) * 0.5;
    let transform = CadTransform {
        min_x,
        max_y,
        scale,
        offset_x,
        offset_y,
    };

    let mut lines_path = String::new();
    let mut seg_count = 0usize;
    let mut circles = Vec::new();
    let mut texts = Vec::new();
    let mut truncated = false;

    for e in &drawing.entities {
        if let (Some(x1), Some(y1), Some(x2), Some(y2)) = (e.start_x, e.start_y, e.end_x, e.end_y) {
            if x1.is_finite() && y1.is_finite() && x2.is_finite() && y2.is_finite() {
                if seg_count < MAX_CAD_SEGMENTS {
                    let (sx1, sy1) = transform.map(x1, y1);
                    let (sx2, sy2) = transform.map(x2, y2);
                    let _ = write!(lines_path, "M{sx1:.1} {sy1:.1}L{sx2:.1} {sy2:.1}");
                    seg_count += 1;
                } else {
                    truncated = true;
                }
            }
        } else if let (Some(cx), Some(cy), Some(r)) = (e.center_x, e.center_y, e.radius) {
            if cx.is_finite() && cy.is_finite() && r.is_finite() {
                if circles.len() < MAX_CAD_CIRCLES {
                    let (scx, scy) = transform.map(cx, cy);
                    let sr = (r.abs() * scale).clamp(0.8, 400.0);
                    circles.push([
                        (scx * 10.0).round() / 10.0,
                        (scy * 10.0).round() / 10.0,
                        (sr * 10.0).round() / 10.0,
                    ]);
                } else {
                    truncated = true;
                }
            }
        } else if let (Some(x), Some(y), Some(content)) = (e.start_x, e.start_y, e.text_content()) {
            let clean = content.trim();
            if !clean.is_empty() && clean.len() <= 48 && x.is_finite() && y.is_finite() {
                if texts.len() < MAX_CAD_TEXTS {
                    let (sx, sy) = transform.map(x, y);
                    texts.push(CadTextItem {
                        x: (sx * 10.0).round() / 10.0,
                        y: (sy * 10.0).round() / 10.0,
                        text: clean.to_string(),
                    });
                } else {
                    truncated = true;
                }
            }
        }
    }

    SourceBackdrop {
        payload: SourcePreviewPayload::CadVector {
            file_name: file_name.to_string(),
            width: CAD_VIEW_W,
            height: CAD_VIEW_H,
            entity_count: drawing.entities.len(),
            lines_path,
            circles,
            texts,
            truncated,
        },
        cad_transform: Some(transform),
    }
}

/// Constrói o payload de prévia real para um arquivo PDF a partir de bytes já carregados em memória
/// (evita releitura dupla do disco em importações de PDF grandes — `AUD-M06`).
pub fn build_pdf_source_preview_from_bytes(
    file_name: &str,
    bytes: &[u8],
) -> Result<SourceBackdrop, String> {
    let limit = crate::pdf::max_pdf_bytes();
    if bytes.len() as u64 > limit {
        return Err(format!(
            "PDF excede o limite de {} MB para visualização.",
            limit / (1024 * 1024)
        ));
    }
    if bytes.len() < 5 || &bytes[..5] != b"%PDF-" {
        return Err("Assinatura PDF inválida.".into());
    }
    let doc = PdfDocument::from_bytes(bytes.to_vec())
        .map_err(|e| format!("Falha ao abrir PDF para prévia: {e}"))?;
    let page_count = doc.page_count().unwrap_or(1).clamp(1, 100);
    let mut pages = Vec::with_capacity(page_count);
    for idx in 0..page_count {
        let (x0, y0, x1, y1) = doc
            .get_page_media_box(idx)
            .unwrap_or((0.0, 0.0, 842.0, 595.0));
        let raw_w = f64::from((x1 - x0).abs()).max(1.0);
        let raw_h = f64::from((y1 - y0).abs()).max(1.0);
        let rot = doc.get_page_rotation(idx).unwrap_or(0).rem_euclid(360);
        let (w, h) = if rot == 90 || rot == 270 {
            (raw_h, raw_w)
        } else {
            (raw_w, raw_h)
        };
        pages.push([w, h]);
    }
    let pdf_base64 = base64::engine::general_purpose::STANDARD.encode(bytes);
    Ok(SourceBackdrop {
        payload: SourcePreviewPayload::PdfDocument {
            file_name: file_name.to_string(),
            page_count,
            pages,
            pdf_base64,
        },
        cad_transform: None,
    })
}

/// Decodifica bytes de imagem em memória com limites explícitos de dimensões/pixels (`V157-H12`)
/// para neutralizar bombas de descompressão PNG/JPEG/WebP/TIFF.
pub(crate) fn decode_image_bytes_bounded(
    raw_bytes: &[u8],
) -> Result<(image::DynamicImage, Option<ImageFormat>), String> {
    let format = image::guess_format(raw_bytes).ok();
    let mut reader = image::ImageReader::new(Cursor::new(raw_bytes))
        .with_guessed_format()
        .map_err(|e| format!("Falha ao identificar formato de imagem: {e}"))?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(16_384);
    limits.max_image_height = Some(16_384);
    limits.max_alloc = Some(256 * 1024 * 1024);
    reader.limits(limits);
    let (w, h) = reader
        .into_dimensions()
        .map_err(|e| format!("Falha ao ler dimensões da imagem: {e}"))?;
    let total_px = u64::from(w).saturating_mul(u64::from(h));
    if total_px > pid_pipeline::stage1_ingest::MAX_INGEST_PIXELS {
        return Err(format!(
            "Imagem excede o limite de segurança de {} MP ({w}x{h} = {total_px} px).",
            pid_pipeline::stage1_ingest::MAX_INGEST_PIXELS / 1_000_000
        ));
    }
    let mut reader2 = image::ImageReader::new(Cursor::new(raw_bytes))
        .with_guessed_format()
        .map_err(|e| format!("Falha ao identificar formato de imagem: {e}"))?;
    let mut limits2 = image::Limits::default();
    limits2.max_image_width = Some(16_384);
    limits2.max_image_height = Some(16_384);
    limits2.max_alloc = Some(256 * 1024 * 1024);
    reader2.limits(limits2);
    let decoded = reader2
        .decode()
        .map_err(|e| format!("Falha ao decodificar imagem: {e}"))?;
    Ok((decoded, format))
}

/// Constrói o payload de prévia real para imagens (PNG, JPEG, WebP direto; TIFF/BMP convertidos para PNG).
pub fn build_image_source_preview(path: &Path) -> Result<SourceBackdrop, String> {
    let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
    if meta.len() > MAX_IMAGE_BYTES {
        return Err("Imagem excede o limite de 64 MB.".into());
    }
    let raw_bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let (decoded, guessed_format) = decode_image_bytes_bounded(&raw_bytes)?;
    let width = decoded.width().max(1);
    let height = decoded.height().max(1);

    let (mime, out_bytes) = match guessed_format {
        Some(ImageFormat::Png) => ("image/png".to_string(), raw_bytes),
        Some(ImageFormat::Jpeg) => ("image/jpeg".to_string(), raw_bytes),
        Some(ImageFormat::WebP) => ("image/webp".to_string(), raw_bytes),
        _ => {
            let mut png_buf = Cursor::new(Vec::new());
            decoded
                .write_to(&mut png_buf, ImageFormat::Png)
                .map_err(|e| format!("Falha ao converter imagem para PNG: {e}"))?;
            ("image/png".to_string(), png_buf.into_inner())
        }
    };

    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "image.png".to_string());
    let data_base64 = base64::engine::general_purpose::STANDARD.encode(&out_bytes);
    Ok(SourceBackdrop {
        payload: SourcePreviewPayload::RasterImage {
            file_name,
            mime,
            width,
            height,
            data_base64,
        },
        cad_transform: None,
    })
}

/// Constrói posições dos instrumentos alinhadas ao documento original (CAD / PDF / Imagem)
/// ou em grade normalizada ISA-101 quando não há documento fonte.
pub fn build_preview_data(
    project: &Project,
    backdrop: &SourceBackdrop,
    pdf_diagnostics: Option<&crate::pdf::PdfDiagnostics>,
) -> PreviewData {
    let (has_source_preview, source_kind, vp_w, vp_h) = match &backdrop.payload {
        SourcePreviewPayload::None => (false, "none".to_string(), VIEWPORT_W, VIEWPORT_H),
        SourcePreviewPayload::CadVector { width, height, .. } => {
            (true, "cad_vector".to_string(), *width, *height)
        }
        SourcePreviewPayload::PdfDocument { pages, .. } => {
            let first = pages.first().copied().unwrap_or([842.0, 595.0]);
            (true, "pdf_document".to_string(), first[0], first[1])
        }
        SourcePreviewPayload::RasterImage { width, height, .. } => (
            true,
            "raster_image".to_string(),
            f64::from(*width),
            f64::from(*height),
        ),
    };

    if project.instruments.is_empty() {
        return PreviewData {
            width: vp_w,
            height: vp_h,
            layers: Vec::new(),
            items: Vec::new(),
            has_source_preview,
            source_kind,
            pdf_diagnostics: pdf_diagnostics.cloned(),
        };
    }

    let mut layers = BTreeSet::new();
    let mut xs = Vec::new();
    let mut ys = Vec::new();
    for inst in &project.instruments {
        layers.insert(if inst.layer.is_empty() {
            "DEFAULT".to_string()
        } else {
            inst.layer.clone()
        });
        if let (Some(x), Some(y)) = (inst.x, inst.y) {
            if x.is_finite() && y.is_finite() {
                xs.push(x);
                ys.push(y);
            }
        }
    }

    let min_x = xs.iter().copied().fold(f64::INFINITY, f64::min);
    let max_x = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let min_y = ys.iter().copied().fold(f64::INFINITY, f64::min);
    let max_y = ys.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let span_x = (max_x - min_x).abs();
    let span_y = (max_y - min_y).abs();
    let has_coords = !xs.is_empty() && (span_x > 1e-3 || span_y > 1e-3);

    let cols = ((project.instruments.len() as f64).sqrt().ceil() as usize).max(1);
    let rows = project.instruments.len().div_ceil(cols).max(1);
    let usable_w = VIEWPORT_W - 2.0 * MARGIN;
    let usable_h = VIEWPORT_H - 2.0 * MARGIN;

    let mut items = Vec::with_capacity(project.instruments.len());
    for (index, inst) in project.instruments.iter().enumerate() {
        let pdf_src = inst.pdf_sources.first();
        let page = pdf_src.map(|s| s.page);
        let bbox = pdf_src.map(|s| s.bbox);
        let occurrences: Vec<PreviewOccurrence> = inst
            .pdf_sources
            .iter()
            .map(|s| PreviewOccurrence {
                page: s.page,
                bbox: s.bbox,
            })
            .collect();

        let (x, y) = match (&backdrop.payload, backdrop.cad_transform) {
            (SourcePreviewPayload::CadVector { .. }, Some(tf)) => {
                if let (Some(rx), Some(ry)) = (inst.x, inst.y) {
                    if rx.is_finite() && ry.is_finite() {
                        tf.map(rx, ry)
                    } else {
                        grid_pos(index, cols, rows, usable_w, usable_h)
                    }
                } else {
                    grid_pos(index, cols, rows, usable_w, usable_h)
                }
            }
            (SourcePreviewPayload::PdfDocument { .. }, _)
            | (SourcePreviewPayload::RasterImage { .. }, _) => {
                if let Some(b) = bbox {
                    if b.iter().all(|v| v.is_finite()) {
                        ((b[0] + b[2]) * 0.5, (b[1] + b[3]) * 0.5)
                    } else {
                        grid_pos(index, cols, rows, usable_w, usable_h)
                    }
                } else if let (Some(rx), Some(ry)) = (inst.x, inst.y) {
                    if rx.is_finite() && ry.is_finite() {
                        (rx, ry)
                    } else {
                        grid_pos(index, cols, rows, usable_w, usable_h)
                    }
                } else {
                    grid_pos(index, cols, rows, usable_w, usable_h)
                }
            }
            _ => {
                if has_coords {
                    if let (Some(rx), Some(ry)) = (inst.x, inst.y) {
                        if rx.is_finite() && ry.is_finite() {
                            let nx = if span_x > 1e-3 {
                                MARGIN + ((rx - min_x) / span_x) * usable_w
                            } else {
                                VIEWPORT_W * 0.5
                            };
                            let ny = if span_y > 1e-3 {
                                MARGIN + ((ry - min_y) / span_y) * usable_h
                            } else {
                                VIEWPORT_H * 0.5
                            };
                            (nx, ny)
                        } else {
                            grid_pos(index, cols, rows, usable_w, usable_h)
                        }
                    } else {
                        grid_pos(index, cols, rows, usable_w, usable_h)
                    }
                } else {
                    grid_pos(index, cols, rows, usable_w, usable_h)
                }
            }
        };

        let layer = if inst.layer.is_empty() {
            "DEFAULT".to_string()
        } else {
            inst.layer.clone()
        };
        let alarms_summary = inst
            .alarms
            .as_ref()
            .filter(|a| a.has_any())
            .map(pid_tags::AlarmLimits::summary)
            .unwrap_or_default();

        items.push(PreviewItem {
            index,
            tag: inst.tag.clone(),
            function: inst.function.clone(),
            unit: inst.unit.clone(),
            description: inst.description.clone(),
            alarms_summary,
            assignment_source: inst.assignment_source.clone(),
            decision: inst.decision,
            layer,
            x,
            y,
            page,
            bbox,
            occurrences,
        });
    }

    PreviewData {
        width: vp_w,
        height: vp_h,
        layers: layers.into_iter().collect(),
        items,
        has_source_preview,
        source_kind,
        pdf_diagnostics: pdf_diagnostics.cloned(),
    }
}

fn grid_pos(index: usize, cols: usize, rows: usize, usable_w: f64, usable_h: f64) -> (f64, f64) {
    let c = index % cols;
    let r = index / cols;
    let x = if cols == 1 {
        VIEWPORT_W * 0.5
    } else {
        MARGIN + (c as f64 / (cols - 1) as f64) * usable_w
    };
    let y = if rows == 1 {
        VIEWPORT_H * 0.5
    } else {
        MARGIN + (r as f64 / (rows - 1) as f64) * usable_h
    };
    (x, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cad_source_preview_flips_y_and_aligns_geometry() {
        let dxf = "0\nSECTION\n2\nENTITIES\n0\nLINE\n8\nPIPES\n10\n0.0\n20\n0.0\n11\n100.0\n21\n50.0\n0\nCIRCLE\n8\nINSTR\n10\n50.0\n20\n50.0\n40\n5.0\n0\nTEXT\n8\nINSTR\n10\n50.0\n20\n50.0\n1\nPIT-101\n0\nENDSEC\n0\nEOF\n";
        let drawing = pid_dxf::parse_dxf(dxf).expect("valid dxf");
        let backdrop = build_cad_source_preview("sample.dxf", &drawing);
        match &backdrop.payload {
            SourcePreviewPayload::CadVector {
                lines_path,
                circles,
                texts,
                ..
            } => {
                assert!(!lines_path.is_empty());
                assert_eq!(circles.len(), 1);
                assert_eq!(texts.len(), 1);
            }
            other => panic!("expected CadVector, got {other:?}"),
        }
        let tf = backdrop.cad_transform.expect("transform");
        let (_, y_bottom) = tf.map(0.0, 0.0);
        let (_, y_top) = tf.map(0.0, 50.0);
        assert!(y_top < y_bottom, "CAD Y-up must map to SVG Y-down");
    }
}
