//! Extração vetorial nativa de PDF em Rust puro via `pdf_oxide 0.3.78` (MIT OR Apache-2.0).
//!
//! Sem dependência externa de Poppler (`pdftotext`) no PATH. Extrai spans de texto com
//! bounding boxes, contabiliza caminhos vetoriais (`extract_paths`), classifica páginas
//! escaneadas (`classify_page`) e detecta texto traçado em contornos vetoriais para
//! sinalizar necessidade de OCR.

use crate::domain::{Instrument, Project};
use pdf_oxide::extractors::auto::PageKind;
use pdf_oxide::PdfDocument;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Read;
use std::path::Path;

/// Limite padrão de tamanho de arquivo PDF (64 MB, configurável via `PID2HMI_MAX_PDF_MB`).
pub const DEFAULT_MAX_PDF_BYTES: u64 = 64 * 1024 * 1024;
const MAX_PAGES: usize = 100;
const MAX_WORDS_PER_DOC: usize = 200_000;
const MAX_CANDIDATES: usize = 2_000;

/// Dimensão máxima (em pontos PDF) para considerar um caminho vetorial como "curto"
/// (típico de glifos convertidos em curvas / texto traçado em CAD).
const SHORT_PATH_MAX_DIM_PT: f64 = 18.0;

/// Limiar mínimo de caminhos vetoriais curtos em uma página sem texto extraído
/// para sinalizar provável texto traçado exigindo OCR.
pub const OUTLINED_TEXT_PATH_THRESHOLD: usize = 1_000;

const PREFIXES: &[&str] = &[
    "FT", "FIT", "FI", "FIC", "FG", "PT", "PIT", "PI", "PIC", "PG", "PCV", "PSV", "PVSV", "LT",
    "LIT", "LI", "LIC", "LG", "TT", "TIT", "TI", "TIC", "SDV", "XV", "SY", "XY", "SPG", "SPS",
    "SPH", "SPX", "SPD",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PdfSource {
    pub page: usize,
    pub bbox: [f64; 4],
    pub page_size: [f64; 2],
    pub coordinates: String,
    pub raw_text: String,
    pub method: String,
}

/// Motivo pelo qual uma página PDF requer OCR.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OcrReason {
    /// Página classificada como escaneada ou mista/imagem pelo classificador nativo `pdf_oxide`.
    ScannedOrImagePage,
    /// Página sem texto extraído, porém com milhares de caminhos vetoriais curtos (texto traçado).
    OutlinedVectorText { short_paths: usize },
}

/// Palavra normalizada em coordenadas topo-esquerda (`pt`, eixo Y para baixo).
#[derive(Debug, Clone)]
pub struct Word {
    pub text: String,
    pub b: [f64; 4],
}

impl Word {
    fn h(&self) -> f64 {
        (self.b[3] - self.b[1]).max(0.0)
    }

    fn cx(&self) -> f64 {
        (self.b[0] + self.b[2]) * 0.5
    }

    fn cy(&self) -> f64 {
        (self.b[1] + self.b[3]) * 0.5
    }
}

/// Dados extraídos de uma única página PDF antes da associação espacial de tags.
#[derive(Debug, Clone)]
pub struct ExtractedPage {
    pub width: f64,
    pub height: f64,
    pub words: Vec<Word>,
    pub total_paths: usize,
    pub short_paths: usize,
    pub ocr_reason: Option<OcrReason>,
}

/// Limite máximo de bytes permitido para leitura de PDF.
pub fn max_pdf_bytes() -> u64 {
    std::env::var("PID2HMI_MAX_PDF_MB")
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
        .filter(|&mb| mb > 0 && mb <= 1024)
        .map(|mb| mb * 1024 * 1024)
        .unwrap_or(DEFAULT_MAX_PDF_BYTES)
}

/// Determina se uma página sem texto possui indício de texto traçado em contornos vetoriais.
pub fn detect_outlined_text(word_count: usize, short_paths: usize) -> Option<OcrReason> {
    if word_count == 0 && short_paths >= OUTLINED_TEXT_PATH_THRESHOLD {
        Some(OcrReason::OutlinedVectorText { short_paths })
    } else {
        None
    }
}

fn canonical(s: &str) -> Option<String> {
    pid_isa::parse_tag(s).ok().map(|t| t.full_code())
}

fn numeric(s: &str) -> bool {
    s.len() <= 32
        && s.bytes().take_while(|b| b.is_ascii_digit()).count() >= 3
        && canonical(&format!("PIT-{s}")).is_some()
}

fn emit(
    p: &mut Project,
    seen: &mut HashMap<String, usize>,
    tag: String,
    s: PdfSource,
) -> Result<(), String> {
    if let Some(&i) = seen.get(&tag) {
        p.instruments[i].pdf_sources.push(s);
    } else {
        if p.instruments.len() >= MAX_CANDIDATES {
            return Err(format!(
                "PDF: maximum {MAX_CANDIDATES} candidates / máximo de {MAX_CANDIDATES} candidatas"
            ));
        }
        seen.insert(tag.clone(), p.instruments.len());
        p.instruments.push(Instrument {
            tag,
            function: String::new(),
            unit: String::new(),
            description: String::new(),
            alarms: None,
            assignment_source: String::new(),
            decision: "pending".into(),
            layer: format!("PDF page {} — pt, top-left", s.page),
            handle: String::new(),
            x: Some(s.bbox[0]),
            y: Some(s.bbox[1]),
            pdf_sources: vec![s],
        });
    }
    Ok(())
}

/// Converte spans de texto extraídos pelo `pdf_oxide` (coordenadas PDF Y-up) em palavras
/// com bounding boxes normalizadas para origem topo-esquerda (Y-down).
fn spans_to_words(spans: &[pdf_oxide::layout::TextSpan], page_h: f64) -> Vec<Word> {
    let mut words = Vec::new();
    for span in spans {
        let trimmed = span.text.trim();
        if trimmed.is_empty() {
            continue;
        }
        let x0 = f64::from(span.bbox.x);
        let w = f64::from(span.bbox.width).max(0.0);
        let h = f64::from(span.bbox.height).max(0.0);
        let y_pdf = f64::from(span.bbox.y);
        if !x0.is_finite() || !w.is_finite() || !h.is_finite() || !y_pdf.is_finite() {
            continue;
        }
        let y_top = (page_h - (y_pdf + h)).clamp(0.0, page_h);
        let y_bot = (page_h - y_pdf).clamp(y_top, page_h);
        let effective_h = (y_bot - y_top).max(f64::from(span.font_size).max(1.0));
        let y_bot_adj = if y_bot > y_top {
            y_bot
        } else {
            (y_top + effective_h).min(page_h)
        };

        let total_chars = trimmed.chars().count().max(1) as f64;
        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        if parts.len() <= 1 {
            let x1 = if w > 0.0 {
                x0 + w
            } else {
                x0 + total_chars * effective_h * 0.5
            };
            words.push(Word {
                text: trimmed.to_string(),
                b: [x0, y_top, x1, y_bot_adj],
            });
            continue;
        }

        // Subdivide spans multi-palavra proporcionalmente à posição de caractere.
        let mut cursor_chars = 0usize;
        for token in parts {
            let token_chars = token.chars().count();
            let start_frac = cursor_chars as f64 / total_chars;
            let end_frac = ((cursor_chars + token_chars) as f64 / total_chars).min(1.0);
            let span_w = if w > 0.0 {
                w
            } else {
                total_chars * effective_h * 0.5
            };
            let tx0 = x0 + span_w * start_frac;
            let tx1 = (x0 + span_w * end_frac).max(tx0 + 1.0);
            words.push(Word {
                text: token.to_string(),
                b: [tx0, y_top, tx1, y_bot_adj],
            });
            cursor_chars += token_chars + 1;
        }
    }
    words
}

/// Processa páginas já extraídas (texto + estatísticas vetoriais) e monta o `Project`.
pub fn extract_project_from_pages(
    name: &str,
    pages: Vec<ExtractedPage>,
) -> Result<Project, String> {
    if pages.is_empty() || pages.len() > MAX_PAGES {
        return Err(format!(
            "PDF: expected 1–{MAX_PAGES} pages / esperado 1–{MAX_PAGES} páginas"
        ));
    }
    let mut p = Project {
        name: name.into(),
        instruments: vec![],
    };
    let mut seen = HashMap::new();
    let mut total_words = 0usize;
    let mut total_paths_all = 0usize;
    let mut short_paths_all = 0usize;
    let mut outlined_pages = Vec::new();
    let mut scanned_pages = Vec::new();

    for (page_no, page) in pages.into_iter().enumerate() {
        let size = [page.width, page.height];
        if !size[0].is_finite() || !size[1].is_finite() || size[0] <= 0.0 || size[1] <= 0.0 {
            return Err("PDF: invalid page size / tamanho de página inválido".into());
        }
        total_paths_all += page.total_paths;
        short_paths_all += page.short_paths;
        match page.ocr_reason {
            Some(OcrReason::OutlinedVectorText { short_paths }) => {
                outlined_pages.push((page_no + 1, short_paths, page.total_paths));
            }
            Some(OcrReason::ScannedOrImagePage) => {
                scanned_pages.push(page_no + 1);
            }
            None => {}
        }

        total_words += page.words.len();
        if total_words > MAX_WORDS_PER_DOC {
            return Err(format!("PDF: maximum {MAX_WORDS_PER_DOC} words exceeded"));
        }

        let words = page.words;
        let numbers: Vec<usize> = words
            .iter()
            .enumerate()
            .filter(|(_, w)| numeric(&w.text))
            .map(|(i, _)| i)
            .collect();
        if numbers.len() > 10_000 {
            return Err("PDF: too many numeric IDs on one page".into());
        }

        let mut proposals: HashMap<usize, Vec<usize>> = HashMap::new();
        for (i, w) in words.iter().enumerate() {
            if let Some(tag) =
                canonical(&w.text).filter(|_| pid_isa::normalize_tag_text(&w.text).contains('-'))
            {
                emit(
                    &mut p,
                    &mut seen,
                    tag,
                    PdfSource {
                        page: page_no + 1,
                        bbox: w.b,
                        page_size: size,
                        coordinates: "pt; origin=top-left; y=down; pdf_oxide native".into(),
                        raw_text: w.text.clone(),
                        method: "whole_word".into(),
                    },
                )?;
            }
            if w.text.split('/').count() > 3 || !w.text.split('/').all(|s| PREFIXES.contains(&s)) {
                continue;
            }
            let h = w.h();
            if h <= 0.0 {
                continue;
            }
            let matches: Vec<usize> = numbers
                .iter()
                .copied()
                .filter(|&j| {
                    let n = &words[j];
                    let dy = n.cy() - w.cy();
                    dy >= 0.6 * h
                        && dy <= 2.2 * h
                        && (n.cx() - w.cx()).abs() <= h
                        && n.h() >= 0.65 * h
                        && n.h() <= 1.5 * h
                })
                .collect();
            if matches.len() == 1 {
                proposals.entry(matches[0]).or_default().push(i);
            }
        }

        let mut pairs: Vec<(usize, Vec<usize>)> = proposals.into_iter().collect();
        pairs.sort_by_key(|(j, _)| *j);
        for (j, prefixes) in pairs {
            if prefixes.len() != 1 {
                continue;
            }
            let w = &words[prefixes[0]];
            let n = &words[j];
            let compound = w.text.contains('/');
            let joined = format!("{}-{}", w.text, n.text);
            let tag = if compound {
                joined
            } else {
                let Some(t) = canonical(&joined) else {
                    continue;
                };
                t
            };
            emit(
                &mut p,
                &mut seen,
                tag,
                PdfSource {
                    page: page_no + 1,
                    bbox: [
                        w.b[0].min(n.b[0]),
                        w.b[1].min(n.b[1]),
                        w.b[2].max(n.b[2]),
                        w.b[3].max(n.b[3]),
                    ],
                    page_size: size,
                    coordinates: "pt; origin=top-left; y=down; pdf_oxide native".into(),
                    raw_text: format!("{}\n{}", w.text, n.text),
                    method: if compound {
                        "spatial_compound_unresolved"
                    } else {
                        "spatial_candidate"
                    }
                    .into(),
                },
            )?;
        }
    }

    if p.instruments.is_empty() {
        if let Some((pg, count, total)) = outlined_pages.first() {
            return Err(format!(
                "PDF requires OCR: page {pg} has {count} short vector paths ({total} total) and no extractable text (traced/outlined text) / PDF exige OCR: página {pg} possui {count} caminhos vetoriais curtos ({total} no total) e zero texto extraído (texto traçado)"
            ));
        }
        if !scanned_pages.is_empty() {
            return Err(format!(
                "PDF requires OCR: scanned/image page(s) {:?} detected / PDF exige OCR: página(s) escaneada(s) {:?} detectada(s)",
                scanned_pages, scanned_pages
            ));
        }
        if total_paths_all > 0 {
            return Err(format!(
                "PDF: no supported text tags extracted ({total_paths_all} vector paths, {short_paths_all} short) / nenhuma tag textual suportada extraída ({total_paths_all} caminhos vetoriais, {short_paths_all} curtos)"
            ));
        }
        return Err(
            "PDF: no supported text tags extracted / nenhuma tag textual suportada extraída".into(),
        );
    }

    Ok(p)
}

/// Extrai páginas de um `PdfDocument` nativo do `pdf_oxide`.
fn extract_pages_from_doc(doc: &PdfDocument) -> Result<Vec<ExtractedPage>, String> {
    let count = doc
        .page_count()
        .map_err(|e| format!("PDF: failed to read page count: {e}"))?;
    if count == 0 || count > MAX_PAGES {
        return Err(format!(
            "PDF: expected 1–{MAX_PAGES} pages (found {count}) / esperado 1–{MAX_PAGES} páginas"
        ));
    }

    let mut pages = Vec::with_capacity(count);
    for idx in 0..count {
        let (x0, y0, x1, y1) = doc
            .get_page_media_box(idx)
            .unwrap_or((0.0, 0.0, 612.0, 792.0));
        let width = f64::from((x1 - x0).abs()).max(1.0);
        let height = f64::from((y1 - y0).abs()).max(1.0);

        let spans = doc
            .extract_spans(idx)
            .map_err(|e| format!("PDF: span extraction failed on page {}: {e}", idx + 1))?;
        let words = spans_to_words(&spans, height);

        let paths = doc.extract_paths(idx).unwrap_or_default();
        let total_paths = paths.len();
        let short_paths = paths
            .iter()
            .filter(|p| {
                let pw = f64::from(p.bbox.width).abs();
                let ph = f64::from(p.bbox.height).abs();
                let max_dim = pw.max(ph);
                max_dim > 0.0 && max_dim <= SHORT_PATH_MAX_DIM_PT
            })
            .count();

        let ocr_reason = if let Some(reason) = detect_outlined_text(words.len(), short_paths) {
            Some(reason)
        } else {
            match doc.classify_page(idx) {
                Ok(cls)
                    if matches!(
                        cls.kind,
                        PageKind::Scanned | PageKind::ImageText | PageKind::Mixed
                    ) =>
                {
                    Some(OcrReason::ScannedOrImagePage)
                }
                _ => None,
            }
        };

        pages.push(ExtractedPage {
            width,
            height,
            words,
            total_paths,
            short_paths,
            ocr_reason,
        });
    }

    Ok(pages)
}

/// Importa um PDF diretamente a partir de bytes em memória usando `pdf_oxide` (Rust puro).
pub fn import_bytes(name: &str, bytes: Vec<u8>) -> Result<Project, String> {
    let limit = max_pdf_bytes();
    if bytes.len() as u64 > limit {
        return Err(format!(
            "PDF exceeds {} MB limit / PDF excede o limite de {} MB",
            limit / (1024 * 1024),
            limit / (1024 * 1024)
        ));
    }
    if bytes.len() < 5 || &bytes[..5] != b"%PDF-" {
        return Err("Invalid PDF signature / Assinatura PDF inválida".into());
    }
    let doc = PdfDocument::from_bytes(bytes)
        .map_err(|e| format!("PDF parse failed / falha ao abrir PDF: {e}"))?;
    let pages = extract_pages_from_doc(&doc)?;
    extract_project_from_pages(name, pages)
}

/// Importa um arquivo PDF do disco de forma nativa (sem Poppler).
pub fn import(path: &Path) -> Result<Project, String> {
    let path = path.canonicalize().map_err(|e| e.to_string())?;
    let meta = path.metadata().map_err(|e| e.to_string())?;
    let limit = max_pdf_bytes();
    if !path.is_file() || meta.len() > limit {
        return Err(format!(
            "PDF: maximum {} MB / máximo de {} MB",
            limit / (1024 * 1024),
            limit / (1024 * 1024)
        ));
    }
    let mut header = [0u8; 5];
    std::fs::File::open(&path)
        .and_then(|mut f| f.read_exact(&mut header))
        .map_err(|e| e.to_string())?;
    if &header != b"%PDF-" {
        return Err("Invalid PDF signature / Assinatura PDF inválida".into());
    }
    let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "document.pdf".to_string());
    import_bytes(&name, bytes)
}

/// Abre o diálogo nativo e executa a extração PDF em thread de background via `tokio::task::spawn_blocking`.
pub async fn choose() -> Result<Option<Project>, String> {
    let Some(file) = rfd::AsyncFileDialog::new()
        .add_filter("PDF", &["pdf"])
        .pick_file()
        .await
    else {
        return Ok(None);
    };
    let path = file.path().to_path_buf();
    tokio::task::spawn_blocking(move || import(&path))
        .await
        .map_err(|e| format!("PDF worker failed / Worker PDF interrompido: {e}"))?
        .map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(text: &str, x: f64, y: f64) -> Word {
        Word {
            text: text.into(),
            b: [x, y, x + 12.0, y + 6.0],
        }
    }

    fn page(words: Vec<Word>) -> ExtractedPage {
        ExtractedPage {
            width: 200.0,
            height: 200.0,
            words,
            total_paths: 0,
            short_paths: 0,
            ocr_reason: None,
        }
    }

    /// Constrói um PDF 1.4 vetorial mínimo em memória contendo texto e linhas reais.
    fn minimal_vector_pdf(stream: &str) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"%PDF-1.4\n");
        let mut offsets = Vec::new();

        let objs = [
            "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n".to_string(),
            "2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n".to_string(),
            "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>\nendobj\n".to_string(),
            "4 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n".to_string(),
            format!(
                "5 0 obj\n<< /Length {} >>\nstream\n{}\nendstream\nendobj\n",
                stream.len(),
                stream
            ),
        ];

        for obj in &objs {
            offsets.push(out.len());
            out.extend_from_slice(obj.as_bytes());
        }

        let xref_offset = out.len();
        out.extend_from_slice(format!("xref\n0 {}\n", objs.len() + 1).as_bytes());
        out.extend_from_slice(b"0000000000 65535 f \n");
        for off in offsets {
            out.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{}\n%%EOF\n",
                objs.len() + 1,
                xref_offset
            )
            .as_bytes(),
        );
        out
    }

    #[test]
    fn native_pdf_oxide_extracts_whole_and_split_tags_and_paths() {
        // Linha vetorial + tag inteira + tag dividida verticalmente em coordenadas PDF (Y-up)
        let stream = "1 w 20 300 m 220 300 l S\n\
                      BT /F1 10 Tf 50 320 Td (FT-101) Tj ET\n\
                      BT /F1 10 Tf 150 320 Td (PIT) Tj -10 -12 Td (3326-41) Tj ET";
        let bytes = minimal_vector_pdf(stream);
        let doc = PdfDocument::from_bytes(bytes.clone()).expect("PDF valido");
        let pages = extract_pages_from_doc(&doc).expect("extracao nativa");
        assert_eq!(pages.len(), 1);
        assert!(pages[0].total_paths >= 1, "deve extrair caminhos vetoriais");

        let project = import_bytes("synthetic.pdf", bytes).expect("import_bytes deve funcionar");
        let tags: Vec<&str> = project.instruments.iter().map(|i| i.tag.as_str()).collect();
        assert!(tags.contains(&"FT-101"), "faltou FT-101 em {tags:?}");
        assert!(
            tags.contains(&"PIT-3326-41"),
            "faltou PIT-3326-41 em {tags:?}"
        );
    }

    #[test]
    fn outlined_vector_text_triggers_ocr_requirement() {
        let mut p = page(Vec::new());
        p.total_paths = 2_400;
        p.short_paths = 2_100;
        p.ocr_reason = detect_outlined_text(p.words.len(), p.short_paths);
        assert_eq!(
            p.ocr_reason,
            Some(OcrReason::OutlinedVectorText { short_paths: 2_100 })
        );

        let err = extract_project_from_pages("traced.pdf", vec![p])
            .expect_err("pagina com texto tracado deve exigir OCR");
        assert!(err.contains("OCR"));
        assert!(err.contains("2100"));
    }

    #[test]
    fn split_is_pending() {
        let p = extract_project_from_pages(
            "test",
            vec![page(vec![
                word("PIT", 10.0, 10.0),
                word("3326-41", 10.0, 16.0),
            ])],
        )
        .unwrap();
        let i = &p.instruments[0];
        assert_eq!(i.tag, "PIT-3326-41");
        assert_eq!(i.decision, "pending");
        assert!(i.function.is_empty() && i.unit.is_empty());
        assert_eq!(i.pdf_sources[0].bbox, [10.0, 10.0, 22.0, 22.0]);
    }

    #[test]
    fn compound_not_expanded() {
        let p = extract_project_from_pages(
            "test",
            vec![page(vec![
                word("LG/LIT", 10.0, 10.0),
                word("3326-17", 10.0, 16.0),
            ])],
        )
        .unwrap();
        assert_eq!(p.instruments.len(), 1);
        assert_eq!(p.instruments[0].tag, "LG/LIT-3326-17");
        assert_eq!(
            p.instruments[0].pdf_sources[0].method,
            "spatial_compound_unresolved"
        );
    }

    #[test]
    fn ambiguous_number_rejected() {
        assert!(extract_project_from_pages(
            "test",
            vec![page(vec![
                word("PIT", 10.0, 10.0),
                word("3326-41", 10.0, 16.0),
                word("3326-42", 11.0, 16.0),
            ])],
        )
        .is_err());
    }

    #[test]
    fn shared_number_rejected() {
        assert!(extract_project_from_pages(
            "test",
            vec![page(vec![
                word("PIT", 10.0, 10.0),
                word("PI", 11.0, 10.0),
                word("3326-41", 10.0, 16.0),
            ])],
        )
        .is_err());
    }

    #[test]
    fn duplicates_keep_sources() {
        let p = extract_project_from_pages(
            "test",
            vec![page(vec![
                word("PIT-3326-41", 10.0, 10.0),
                word("PIT-3326-41", 70.0, 10.0),
            ])],
        )
        .unwrap();
        assert_eq!(p.instruments.len(), 1);
        assert_eq!(p.instruments[0].pdf_sources.len(), 2);
    }

    #[test]
    fn empty_and_invalid_signature_rejected() {
        assert!(extract_project_from_pages("test", vec![page(Vec::new())]).is_err());
        assert!(import_bytes("bad.pdf", b"NOT_A_PDF".to_vec()).is_err());
    }

    #[test]
    fn pages_limited() {
        let too_many = (0..=MAX_PAGES).map(|_| page(Vec::new())).collect();
        assert!(extract_project_from_pages("test", too_many).is_err());
    }

    #[test]
    fn source_serializes() {
        let p =
            extract_project_from_pages("test", vec![page(vec![word("PIT-3326-41", 10.0, 10.0)])])
                .unwrap();
        let s = serde_json::to_string(&p).unwrap();
        assert!(s.contains("pdf_sources"));
        let q: Project = serde_json::from_str(&s).unwrap();
        assert_eq!(q.instruments[0].pdf_sources.len(), 1);
    }

    #[test]
    #[ignore = "requires local reference PDF; PDF is not distributed"]
    fn local_reference_pdf() {
        let file = std::env::var_os("PID2HMI_TEST_PDF").expect("Set PID2HMI_TEST_PDF");
        let p = import(Path::new(&file)).unwrap();
        for t in [
            "PIT-3326-41",
            "PIT-3326-42",
            "PIT-3326-43",
            "PCV-3326-01",
            "PCV-3326-04",
            "LG/LIT-3326-17",
            "SPG-332611",
            "XY-3371A-99",
        ] {
            assert!(p.instruments.iter().any(|i| i.tag == t), "Missing {t}");
        }
        assert!(p.instruments.iter().all(|i| i.decision == "pending"
            && i.function.is_empty()
            && i.unit.is_empty()
            && !i.pdf_sources.is_empty()));
    }
}
