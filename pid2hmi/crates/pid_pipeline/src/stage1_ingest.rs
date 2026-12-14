//! Stage 1 — High-Resolution PDF Ingestion & Adaptive Overlapping Tiling (`stage1_ingest.rs`).
//!
//! Uses `pdfium-render` (dynamically binding `pdfium.dll` next to the Windows 11 `.exe` or in a
//! configured path) to extract vector text + render a `>= 5600 px` wide master image and slice it
//! into 8 normalized engineering tiles with 12%–18% overlap so tiny A1/A0 P&ID text stays crisp.
//!
//! Falls back gracefully to native Rust `pdf_oxide` for vector text & title-block metadata if
//! `pdfium.dll` is not installed alongside the executable.

use image::{DynamicImage, GenericImageView, ImageFormat};
use pdfium_render::prelude::*;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use thiserror::Error;

pub const DEFAULT_MIN_MASTER_WIDTH_PX: u32 = 5600;
/// Limite máximo explícito de pixels na rasterização PDFium ou abertura de imagens raster (48 MP).
pub const MAX_INGEST_PIXELS: u64 = 48_000_000;

#[derive(Debug, Error)]
pub enum IngestError {
    #[error("Source file not found: {0}")]
    FileNotFound(String),
    #[error("Failed reading PDF or image: {0}")]
    ReadFailed(String),
    #[error("Image encoding failed: {0}")]
    ImageEncode(String),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TileKind {
    TileHeader,
    TileTitleblock,
    TileNotes,
    TileTopLeft,
    TileTopMid,
    TileTopRight,
    TileBotMid,
    TileBotRight,
}

impl TileKind {
    pub const ALL: [TileKind; 8] = [
        TileKind::TileHeader,
        TileKind::TileTitleblock,
        TileKind::TileNotes,
        TileKind::TileTopLeft,
        TileKind::TileTopMid,
        TileKind::TileTopRight,
        TileKind::TileBotMid,
        TileKind::TileBotRight,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::TileHeader => "tile_header",
            Self::TileTitleblock => "tile_titleblock",
            Self::TileNotes => "tile_notes",
            Self::TileTopLeft => "tile_top_left",
            Self::TileTopMid => "tile_top_mid",
            Self::TileTopRight => "tile_top_right",
            Self::TileBotMid => "tile_bot_mid",
            Self::TileBotRight => "tile_bot_right",
        }
    }

    /// Normalized `(x0, y0, x1, y1)` bounds in `[0.0, 1.0]` with 12%–18% overlap between adjacent tiles.
    pub const fn normalized_bounds(self) -> (f32, f32, f32, f32) {
        match self {
            Self::TileHeader => (0.44, 0.02, 0.97, 0.16),
            Self::TileTitleblock => (0.65, 0.85, 0.98, 0.99),
            Self::TileNotes => (0.02, 0.85, 0.44, 0.99),
            Self::TileTopLeft => (0.03, 0.16, 0.43, 0.72),
            Self::TileTopMid => (0.36, 0.16, 0.66, 0.56),
            Self::TileTopRight => (0.60, 0.16, 0.97, 0.58),
            Self::TileBotMid => (0.34, 0.46, 0.68, 0.86),
            Self::TileBotRight => (0.60, 0.46, 0.97, 0.86),
        }
    }

    /// Role hint passed to Stage 2 VLM prompts for focused semantic extraction.
    pub const fn extraction_focus(self) -> &'static str {
        match self {
            Self::TileHeader => "Top equipment design specifications (flow, dP, power, configuration, material) and module box.",
            Self::TileTitleblock => "Title block: client, project name, display title, document number, revision.",
            Self::TileNotes => "Process & interlock notes (e.g. PSD 5s timing, bypasses, setpoints).",
            Self::TileTopLeft => "Suction side, inlet valves, strainers/filters, VMS & auxiliary monitoring panels.",
            Self::TileTopMid => "Auxiliary vessels/drums, seal/lube oil packages, and PSV overpressure relief.",
            Self::TileTopRight => "Flare header lines, minimum flow / recycle loop, control valves (FV) and shutdown valves (XV).",
            Self::TileBotMid => "Primary rotating equipment (pump/compressor + motor), nozzles (N1/N2), MCC/ICSS panels.",
            Self::TileBotRight => "Main discharge, check/NRV valves, flow elements (FE), closed/open/casing drains, and outbound connectors.",
        }
    }
}

#[derive(Debug, Clone)]
pub struct IngestConfig {
    pub min_master_width_px: u32,
    pub page_index: usize,
    pub pdfium_dir: Option<PathBuf>,
    pub save_tiles_to_temp: bool,
    pub job_id: String,
}

impl Default for IngestConfig {
    fn default() -> Self {
        Self {
            min_master_width_px: DEFAULT_MIN_MASTER_WIDTH_PX,
            page_index: 0,
            pdfium_dir: None,
            save_tiles_to_temp: false,
            job_id: "default".to_string(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct RenderedTile {
    pub kind: TileKind,
    pub width_px: u32,
    pub height_px: u32,
    pub normalized_bounds: (f32, f32, f32, f32),
    pub png_bytes: Vec<u8>,
    pub saved_path: Option<PathBuf>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VectorMetadataHints {
    pub doc_number: Option<String>,
    pub revision: Option<String>,
    pub module_code: Option<String>,
    pub title: Option<String>,
    pub detected_tags: Vec<String>,
    #[serde(default)]
    pub detected_tag_coords: std::collections::HashMap<String, (f64, f64)>,
    pub watermarks_stripped: usize,
}

#[derive(Debug, Clone)]
pub struct IngestResult {
    pub page_width_pt: f32,
    pub page_height_pt: f32,
    pub master_width_px: u32,
    pub master_height_px: u32,
    pub used_pdfium: bool,
    pub diagnostic: String,
    pub cleaned_text: String,
    pub hints: VectorMetadataHints,
    pub tiles: Vec<RenderedTile>,
}

/// Strips engineering watermarks (`UNCONTROLLED WHEN PRINTED`, etc.) and extracts reliable
/// title-block metadata hints from the native PDF text layer.
pub fn parse_vector_text_hints(raw_text: &str) -> (String, VectorMetadataHints) {
    let watermark_patterns = [
        "UNCONTROLLED WHEN PRINTED",
        "UNCONTROLLED COPY",
        "FOR INFORMATION ONLY",
        "ISSUED FOR REVIEW",
        "NOT FOR CONSTRUCTION",
    ];
    let mut watermarks_stripped = 0usize;
    let mut cleaned_lines = Vec::new();
    for line in raw_text.lines() {
        let up = line.trim().to_ascii_uppercase();
        if watermark_patterns.iter().any(|w| up.contains(w)) {
            watermarks_stripped += 1;
            continue;
        }
        if !line.trim().is_empty() {
            cleaned_lines.push(line.trim());
        }
    }
    let cleaned = cleaned_lines.join("\n");

    static DOC_RE: std::sync::OnceLock<Option<Regex>> = std::sync::OnceLock::new();
    static REV_RE: std::sync::OnceLock<Option<Regex>> = std::sync::OnceLock::new();
    static MOD_RE: std::sync::OnceLock<Option<Regex>> = std::sync::OnceLock::new();
    static TAG_RE: std::sync::OnceLock<Option<Regex>> = std::sync::OnceLock::new();

    let doc_re = DOC_RE
        .get_or_init(|| Regex::new(r"\b\d{4}-[A-Z0-9]{2,5}-[A-Z0-9]{2,6}-\d{3,5}-\d{2,4}\b").ok());
    let rev_re = REV_RE
        .get_or_init(|| Regex::new(r"(?i)\bREV(?:ISION)?\.?\s*[:\-]?\s*([A-Z0-9]{1,3})\b").ok());
    let mod_re = MOD_RE.get_or_init(|| Regex::new(r"(?i)\b(MODULE\s+[A-Z0-9]{1,4})\b").ok());
    let tag_re = TAG_RE.get_or_init(|| {
        Regex::new(
            r"\b((?:\d{1,3}-)?(?:[A-Z]{2,5}|[PKCEVDTRFM])-\d{3,5}[A-Z0-9]{0,2}(?:-[A-Z0-9]{1,4})?[A-Z]?)\b",
        )
        .ok()
    });

    let doc_number = doc_re
        .as_ref()
        .and_then(|re| re.find(&cleaned))
        .map(|m| m.as_str().to_string());
    let revision = rev_re
        .as_ref()
        .and_then(|re| re.captures(&cleaned))
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().to_ascii_uppercase());
    let module_code = mod_re
        .as_ref()
        .and_then(|re| re.captures(&cleaned))
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().to_ascii_uppercase());

    let mut detected_tags = Vec::new();
    if let Some(re) = tag_re.as_ref() {
        for cap in re.captures_iter(&cleaned) {
            if let Some(m) = cap.get(1) {
                let t = m.as_str().to_string();
                let first = t.split('-').next().unwrap_or("");
                if matches!(
                    first,
                    "API"
                        | "ISO"
                        | "ANSI"
                        | "ASME"
                        | "NFPA"
                        | "ISA"
                        | "REV"
                        | "DOC"
                        | "DWG"
                        | "PID"
                ) {
                    continue;
                }
                if !detected_tags.contains(&t) {
                    detected_tags.push(t);
                }
            }
        }
    }

    let title = extract_title_hint_from_text(&cleaned);

    (
        cleaned,
        VectorMetadataHints {
            doc_number,
            revision,
            module_code,
            title,
            detected_tags,
            detected_tag_coords: std::collections::HashMap::new(),
            watermarks_stripped,
        },
    )
}

fn extract_title_hint_from_text(cleaned: &str) -> Option<String> {
    let lines: Vec<&str> = cleaned
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let pick_clean_line = |raw: &str| -> Option<String> {
        let c = crate::ir::clean_pid_display_title(raw);
        if c.chars().count() >= 6 && c.chars().filter(|ch| ch.is_alphabetic()).count() >= 4 {
            Some(c)
        } else {
            None
        }
    };
    for (idx, line) in lines.iter().enumerate() {
        let up = line.to_uppercase();
        if let Some((head, tail)) = line.split_once(':') {
            let head_up = head.trim().to_uppercase();
            if matches!(
                head_up.as_str(),
                "DRAWING TITLE" | "DOCUMENT TITLE" | "DWG TITLE" | "TITLE" | "TÍTULO" | "TITULO"
            ) {
                if let Some(c) = pick_clean_line(tail) {
                    return Some(c);
                }
                for offset in 1..=2 {
                    if let Some(next) = lines.get(idx + offset) {
                        if let Some(c) = pick_clean_line(next) {
                            return Some(c);
                        }
                    }
                }
            }
        }
        if matches!(
            up.trim_end_matches(':').trim(),
            "DRAWING TITLE" | "DOCUMENT TITLE" | "DWG TITLE" | "TITLE" | "TÍTULO" | "TITULO"
        ) {
            for offset in 1..=2 {
                if let Some(next) = lines.get(idx + offset) {
                    if let Some(c) = pick_clean_line(next) {
                        return Some(c);
                    }
                }
            }
        }
    }
    None
}

/// Crops a high-resolution master `DynamicImage` into the 8 canonical overlapping engineering tiles.
pub fn slice_image_into_tiles(
    master: &DynamicImage,
    save_dir: Option<&Path>,
) -> Result<Vec<RenderedTile>, IngestError> {
    let (mw, mh) = master.dimensions();
    if mw == 0 || mh == 0 {
        return Err(IngestError::ReadFailed(
            "Cannot slice zero-dimension master image into tiles".to_string(),
        ));
    }
    if let Some(dir) = save_dir {
        std::fs::create_dir_all(dir)?;
    }

    let mut tiles = Vec::with_capacity(TileKind::ALL.len());
    for kind in TileKind::ALL {
        let (x0, y0, x1, y1) = kind.normalized_bounds();
        let px0 = ((x0 * mw as f32).floor() as u32).min(mw.saturating_sub(1));
        let py0 = ((y0 * mh as f32).floor() as u32).min(mh.saturating_sub(1));
        let px1 = ((x1 * mw as f32).ceil() as u32).clamp(px0 + 1, mw);
        let py1 = ((y1 * mh as f32).ceil() as u32).clamp(py0 + 1, mh);
        let cw = (px1 - px0).max(1);
        let ch = (py1 - py0).max(1);

        let sub = master.crop_imm(px0, py0, cw, ch);
        let mut png_bytes = Vec::new();
        sub.write_to(&mut Cursor::new(&mut png_bytes), ImageFormat::Png)
            .map_err(|e| IngestError::ImageEncode(e.to_string()))?;

        let saved_path = if let Some(dir) = save_dir {
            let p = dir.join(format!("{}.png", kind.name()));
            std::fs::write(&p, &png_bytes)?;
            Some(p)
        } else {
            None
        };

        tiles.push(RenderedTile {
            kind,
            width_px: cw,
            height_px: ch,
            normalized_bounds: (x0, y0, x1, y1),
            png_bytes,
            saved_path,
        });
    }
    Ok(tiles)
}

/// Attempts to bind `pdfium.dll` / `libpdfium.so` from explicit dir, exe dir, cwd, or system library path.
fn bind_pdfium(explicit_dir: Option<&Path>) -> Result<Pdfium, String> {
    if let Some(dir) = explicit_dir {
        if let Ok(b) = Pdfium::bind_to_library(Pdfium::pdfium_platform_library_name_at_path(dir)) {
            return Ok(Pdfium::new(b));
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            if let Ok(b) =
                Pdfium::bind_to_library(Pdfium::pdfium_platform_library_name_at_path(exe_dir))
            {
                return Ok(Pdfium::new(b));
            }
        }
    }
    if let Ok(b) = Pdfium::bind_to_library(Pdfium::pdfium_platform_library_name_at_path("./")) {
        return Ok(Pdfium::new(b));
    }
    Pdfium::bind_to_system_library()
        .map(Pdfium::new)
        .map_err(|e| e.to_string())
}

/// Executes Stage 1 on a PDF file (or raster image if extension is `.png`/`.jpg`/`.jpeg`).
/// Uses `std::env::temp_dir().join("pid2hmi").join(job_id)` when `save_tiles_to_temp` is enabled.
pub fn ingest_pid_file(path: &Path, cfg: &IngestConfig) -> Result<IngestResult, IngestError> {
    if !path.exists() {
        return Err(IngestError::FileNotFound(path.display().to_string()));
    }

    let save_dir = if cfg.save_tiles_to_temp {
        Some(std::env::temp_dir().join("pid2hmi").join(&cfg.job_id))
    } else {
        None
    };

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    // Direct raster image ingestion (PNG/JPG/TIFF/BMP/WEBP) -> adaptive 8 tiles
    if matches!(
        ext.as_str(),
        "png" | "jpg" | "jpeg" | "tif" | "tiff" | "bmp" | "webp"
    ) {
        let (dim_w, dim_h) =
            image::image_dimensions(path).map_err(|e| IngestError::ReadFailed(e.to_string()))?;
        let total_px = u64::from(dim_w).saturating_mul(u64::from(dim_h));
        if total_px > MAX_INGEST_PIXELS {
            return Err(IngestError::ReadFailed(format!(
                "Raster image dimensions {dim_w}x{dim_h} ({total_px} px) exceed maximum allowed budget ({MAX_INGEST_PIXELS} px)"
            )));
        }
        let img = image::open(path).map_err(|e| IngestError::ReadFailed(e.to_string()))?;
        let (w, h) = img.dimensions();
        if u64::from(w).saturating_mul(u64::from(h)) > MAX_INGEST_PIXELS {
            return Err(IngestError::ReadFailed(format!(
                "Decoded raster image {w}x{h} exceeds maximum allowed budget ({MAX_INGEST_PIXELS} px)"
            )));
        }
        let tiles = slice_image_into_tiles(&img, save_dir.as_deref())?;
        return Ok(IngestResult {
            page_width_pt: w as f32,
            page_height_pt: h as f32,
            master_width_px: w,
            master_height_px: h,
            used_pdfium: false,
            diagnostic: format!(
                "Raster P&ID ingested ({w}x{h}px) into {} overlapping tiles.",
                tiles.len()
            ),
            cleaned_text: String::new(),
            hints: VectorMetadataHints::default(),
            tiles,
        });
    }

    // Primary path: PDFium dynamic high-resolution rendering (>= 5600 px) + text extraction
    if let Ok(pdfium) = bind_pdfium(cfg.pdfium_dir.as_deref()) {
        let doc = pdfium
            .load_pdf_from_file(path, None)
            .map_err(|e| IngestError::ReadFailed(e.to_string()))?;
        let page_idx = i32::try_from(cfg.page_index).unwrap_or(0);
        let page = doc
            .pages()
            .get(page_idx)
            .map_err(|e| IngestError::ReadFailed(e.to_string()))?;

        let w_pt = page.width().value.max(1.0);
        let h_pt = page.height().value.max(1.0);
        const MAX_MASTER_HEIGHT_PX: f32 = 12_000.0;
        let max_scale_h = MAX_MASTER_HEIGHT_PX / h_pt;
        let max_scale_pixels =
            ((MAX_INGEST_PIXELS as f64) / (f64::from(w_pt) * f64::from(h_pt))).sqrt() as f32;
        let scale = (cfg.min_master_width_px as f32 / w_pt)
            .max(1.0)
            .min(max_scale_h.max(1.0))
            .min(max_scale_pixels.max(0.25));
        let target_w = ((w_pt * scale).round() as i32).max(512);

        let raw_text = page.text().map(|t| t.all()).unwrap_or_default();
        let (cleaned_text, mut hints) = parse_vector_text_hints(&raw_text);
        if let Ok(text_page) = page.text() {
            for seg in text_page.segments().iter() {
                let seg_text = seg.text();
                if seg_text.trim().is_empty() {
                    continue;
                }
                let (_, seg_hints) = parse_vector_text_hints(&seg_text);
                if seg_hints.detected_tags.is_empty() {
                    continue;
                }
                let b = seg.bounds();
                let cx = ((b.left().value + b.right().value) * 0.5 / w_pt).clamp(0.0, 1.0) as f64;
                // PDF Y is bottom-up; convert to top-down normalized [0.0, 1.0]
                let cy = (1.0 - ((b.bottom().value + b.top().value) * 0.5 / h_pt)).clamp(0.0, 1.0)
                    as f64;
                for tag in seg_hints.detected_tags {
                    hints.detected_tag_coords.entry(tag).or_insert((cx, cy));
                }
            }
        }

        let render_cfg = PdfRenderConfig::new()
            .set_target_width(target_w)
            .render_form_data(true)
            .render_annotations(true);
        let master = page
            .render_with_config(&render_cfg)
            .map_err(|e| IngestError::ReadFailed(e.to_string()))?
            .as_image()
            .map_err(|e| IngestError::ReadFailed(e.to_string()))?;
        let (mw, mh) = master.dimensions();
        if u64::from(mw).saturating_mul(u64::from(mh)) > MAX_INGEST_PIXELS {
            return Err(IngestError::ReadFailed(format!(
                "PDFium rasterized dimensions {mw}x{mh} exceed maximum allowed budget ({MAX_INGEST_PIXELS} px)"
            )));
        }
        let tiles = slice_image_into_tiles(&master, save_dir.as_deref())?;

        return Ok(IngestResult {
            page_width_pt: w_pt,
            page_height_pt: h_pt,
            master_width_px: mw,
            master_height_px: mh,
            used_pdfium: true,
            diagnostic: format!(
                "PDFium rendered {mw}x{mh}px master (scale {scale:.2}x) and {} overlapping tiles.",
                tiles.len()
            ),
            cleaned_text,
            hints,
            tiles,
        });
    }

    // Fallback path: pure-Rust `pdf_oxide` vector text + metadata extraction when pdfium.dll is absent
    let doc = pdf_oxide::PdfDocument::open(path)
        .map_err(|e| IngestError::ReadFailed(format!("pdf_oxide fallback error: {e}")))?;
    let raw_text = doc.extract_text(cfg.page_index).unwrap_or_default();
    let (cleaned_text, hints) = parse_vector_text_hints(&raw_text);

    Ok(IngestResult {
        page_width_pt: 2384.0,  // ISO A1 landscape default
        page_height_pt: 1684.0,
        master_width_px: 0,
        master_height_px: 0,
        used_pdfium: false,
        diagnostic: "pdfium.dll not found next to executable; extracted vector text via native Rust pdf_oxide fallback (place pdfium.dll next to PID2HMI.exe to enable 5600px VLM tiling).".to_string(),
        cleaned_text,
        hints,
        tiles: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_title_hint_handles_unicode_portuguese_accented_prefix() {
        let (_, hints) = parse_vector_text_hints("Título: Bomba de Processo\nREV 0A");
        assert_eq!(hints.title.as_deref(), Some("Bomba de Processo"));

        let (_, hints_lower) = parse_vector_text_hints("título: Sistema de Água Produzida");
        assert_eq!(
            hints_lower.title.as_deref(),
            Some("Sistema de Água Produzida")
        );

        let (_, hints_next_line) =
            parse_vector_text_hints("Título:\nCompressor de Gás Combustível");
        assert_eq!(
            hints_next_line.title.as_deref(),
            Some("Compressor de Gás Combustível")
        );
    }
}
