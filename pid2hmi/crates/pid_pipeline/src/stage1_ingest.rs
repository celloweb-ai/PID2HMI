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

    /// Normalized `(x0, y0, x1, y1)` bounds in `[0.0, 1.0]` covering 100% of the sheet with
    /// 12%–18% overlap between adjacent tiles (zero blind spots).
    pub const fn normalized_bounds(self) -> (f32, f32, f32, f32) {
        match self {
            Self::TileHeader => (0.40, 0.00, 1.00, 0.20),
            Self::TileTitleblock => (0.44, 0.82, 1.00, 1.00),
            Self::TileNotes => (0.00, 0.68, 0.50, 1.00),
            Self::TileTopLeft => (0.00, 0.00, 0.48, 0.72),
            Self::TileTopMid => (0.36, 0.14, 0.68, 0.58),
            Self::TileTopRight => (0.60, 0.14, 1.00, 0.58),
            Self::TileBotMid => (0.30, 0.46, 0.70, 0.90),
            Self::TileBotRight => (0.60, 0.46, 1.00, 0.90),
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
            r"\b((?:\d{1,3}-)?(?:[A-Z]{2,5}|[PKCEVDTRFM])-\d{2,5}[A-Z0-9]{0,2}(?:-[A-Z0-9]{1,4})?[A-Z]?)\b",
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
        } else if matches!(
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

/// Computes lowercase hex SHA-256 (FIPS 180-4) without external crate dependencies.
pub(crate) fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = Vec::with_capacity((data.len() + 9).div_ceil(64) * 64);
    msg.extend_from_slice(data);
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for block_start in (0..msg.len()).step_by(64) {
        let chunk = &msg[block_start..block_start + 64];
        let mut w = [0u32; 64];
        for (i, slot) in w.iter_mut().enumerate().take(16) {
            let off = i * 4;
            *slot =
                u32::from_be_bytes([chunk[off], chunk[off + 1], chunk[off + 2], chunk[off + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        let next = [a, b, c, d, e, f, g, hh];
        for (slot, delta) in h.iter_mut().zip(next) {
            *slot = slot.wrapping_add(delta);
        }
    }

    let mut out = String::with_capacity(64);
    for word in h {
        use std::fmt::Write;
        let _ = write!(&mut out, "{word:08x}");
    }
    out
}

/// Verifies the SHA-256 digest of a dynamic PDFium library before `LoadLibrary`/`dlopen`.
pub(crate) fn verify_pdfium_sha256(lib_path: &Path, expected_hex: &str) -> Result<(), String> {
    let expected = expected_hex.trim().to_ascii_lowercase();
    if expected.len() != 64 || !expected.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(
            "PID2HMI_PDFIUM_SHA256 inválido: esperado hash SHA-256 hexadecimal de 64 caracteres."
                .to_string(),
        );
    }
    let bytes = std::fs::read(lib_path).map_err(|e| {
        format!(
            "Falha ao ler biblioteca PDFium '{}' para verificação SHA-256: {e}",
            lib_path.display()
        )
    })?;
    let actual = sha256_hex(&bytes);
    if actual != expected {
        return Err(format!(
            "SHA-256 da biblioteca PDFium '{}' diverge do esperado em PID2HMI_PDFIUM_SHA256.",
            lib_path.display()
        ));
    }
    Ok(())
}

/// Sanitizes `job_id` to a single safe path component (`[A-Za-z0-9_-]`), preventing path traversal.
pub(crate) fn sanitize_job_id(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(64)
        .collect();
    if cleaned.is_empty() {
        "default".to_string()
    } else {
        cleaned
    }
}

/// Detects Windows UNC (`\\server\share`, `\\?\UNC\...`), mixed-slash UNC (`\/server\share`),
/// or NT/Win32 device paths (`\\.\...`, `\??\...`) to prevent SMB NTLM leakage and arbitrary
/// remote DLL loading. Allows valid extended-length local drive paths like `\\?\C:\...`.
pub fn is_unc_or_device_path_str(raw: &str) -> bool {
    let normalized = raw.trim().replace('/', "\\");
    if normalized.is_empty() {
        return false;
    }
    let up = normalized.to_ascii_uppercase();
    if up.starts_with("\\\\?\\UNC\\") || up.starts_with("\\\\.\\") || up.starts_with("\\??\\") {
        return true;
    }
    if let Some(rest) = normalized.strip_prefix("\\\\?\\") {
        let bytes = rest.as_bytes();
        let is_drive = bytes.len() >= 3
            && bytes[0].is_ascii_alphabetic()
            && bytes[1] == b':'
            && bytes[2] == b'\\';
        return !is_drive;
    }
    normalized.starts_with("\\\\")
}

/// Attempts to bind `pdfium.dll` / `libpdfium.so` from explicit dir, exe dir, or system library path.
///
/// Security:
/// - Never auto-loads `./pdfium.dll` from the current working directory (prevents Windows DLL hijacking).
/// - Rejects UNC/device paths on `explicit_dir` (prevents SMB/NTLM hash leaks and remote DLL loading).
/// - Requires `PID2HMI_PDFIUM_SHA256` to be explicitly pinned whenever a custom `explicit_dir` is provided.
/// - When `PID2HMI_PDFIUM_SHA256` is configured, verifies the candidate file's SHA-256 BEFORE loading
///   and disables unverified system-library fallback.
fn bind_pdfium(explicit_dir: Option<&Path>) -> Result<Pdfium, String> {
    let pinned_sha = std::env::var("PID2HMI_PDFIUM_SHA256")
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty());

    let mut candidate_paths: Vec<PathBuf> = Vec::new();
    if let Some(dir) = explicit_dir {
        let dir_str = dir.to_string_lossy();
        if is_unc_or_device_path_str(&dir_str) {
            return Err(
                "PDFium security policy: caminhos UNC ou de dispositivo são bloqueados para pdfium_dir."
                    .to_string(),
            );
        }
        if pinned_sha.is_none() {
            return Err(
                "PDFium security policy: pdfium_dir customizado exige PID2HMI_PDFIUM_SHA256 definido (verificação SHA-256 obrigatória antes de carregar DLL externa)."
                    .to_string(),
            );
        }
        candidate_paths.push(Pdfium::pdfium_platform_library_name_at_path(dir));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            let exe_lib = Pdfium::pdfium_platform_library_name_at_path(exe_dir);
            if !candidate_paths.contains(&exe_lib) {
                candidate_paths.push(exe_lib);
            }
        }
    }

    let mut last_err: Option<String> = None;
    for lib_path in &candidate_paths {
        if !lib_path.exists() {
            continue;
        }
        if let Some(ref expected) = pinned_sha {
            verify_pdfium_sha256(lib_path, expected)?;
        }
        match Pdfium::bind_to_library(lib_path) {
            Ok(b) => return Ok(Pdfium::new(b)),
            Err(e) => {
                last_err = Some(format!("{}: {e}", lib_path.display()));
            }
        }
    }

    if pinned_sha.is_some() {
        return Err(last_err.unwrap_or_else(|| {
            "PID2HMI_PDFIUM_SHA256 definido, mas nenhuma biblioteca PDFium foi encontrada no diretório configurado ou ao lado do executável (fallback do sistema desabilitado).".to_string()
        }));
    }

    Pdfium::bind_to_system_library()
        .map(Pdfium::new)
        .map_err(|e| match last_err {
            Some(prev) => format!("{prev}; system: {e}"),
            None => e.to_string(),
        })
}

/// Executes Stage 1 on a PDF file (or raster image if extension is `.png`/`.jpg`/`.jpeg`/`.tif`/`.bmp`/`.webp`).
/// Uses `std::env::temp_dir().join("pid2hmi").join(sanitized_job_id)` when `save_tiles_to_temp` is enabled.
pub fn ingest_pid_file(path: &Path, cfg: &IngestConfig) -> Result<IngestResult, IngestError> {
    if !path.exists() {
        return Err(IngestError::FileNotFound(path.display().to_string()));
    }

    let save_dir = if cfg.save_tiles_to_temp {
        Some(
            std::env::temp_dir()
                .join("pid2hmi")
                .join(sanitize_job_id(&cfg.job_id)),
        )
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
    let pdfium_err = match bind_pdfium(cfg.pdfium_dir.as_deref()) {
        Ok(pdfium) => {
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
                .min(max_scale_h.max(0.25))
                .min((max_scale_pixels * 0.995).max(0.1));
            let max_w_for_budget = ((MAX_INGEST_PIXELS as f64 / f64::from(h_pt / w_pt))
                .sqrt()
                .floor() as i32)
                .max(1);
            let target_w = ((w_pt * scale).floor() as i32)
                .clamp(1, max_w_for_budget)
                .max(512.min(max_w_for_budget));

            let (cleaned_text, hints) = if let Ok(text_page) = page.text() {
                let raw_text = text_page.all();
                let (cleaned_text, mut hints) = parse_vector_text_hints(&raw_text);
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
                    let cx =
                        ((b.left().value + b.right().value) * 0.5 / w_pt).clamp(0.0, 1.0) as f64;
                    // PDF Y is bottom-up; convert to top-down normalized [0.0, 1.0]
                    let cy = (1.0 - ((b.bottom().value + b.top().value) * 0.5 / h_pt))
                        .clamp(0.0, 1.0) as f64;
                    for tag in seg_hints.detected_tags {
                        let key = crate::ir::normalize_tag_canonical(&tag);
                        hints.detected_tag_coords.entry(key).or_insert((cx, cy));
                    }
                }
                (cleaned_text, hints)
            } else {
                parse_vector_text_hints("")
            };

            let render_cfg = PdfRenderConfig::new()
                .set_target_width(target_w)
                .set_maximum_height(MAX_MASTER_HEIGHT_PX as i32)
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
        Err(err) => {
            if err.contains("PDFium security policy")
                || (std::env::var("PID2HMI_PDFIUM_SHA256")
                    .ok()
                    .is_some_and(|v| !v.trim().is_empty())
                    && err.contains("SHA-256"))
            {
                return Err(IngestError::ReadFailed(err));
            }
            err
        }
    };

    // Fallback path: pure-Rust `pdf_oxide` vector text + metadata extraction when pdfium.dll is absent
    let doc = pdf_oxide::PdfDocument::open(path)
        .map_err(|e| IngestError::ReadFailed(format!("pdf_oxide fallback error: {e}")))?;
    let raw_text = doc.extract_text(cfg.page_index).map_err(|e| {
        IngestError::ReadFailed(format!(
            "pdf_oxide failed extracting page {}: {e}",
            cfg.page_index
        ))
    })?;
    let (cleaned_text, hints) = parse_vector_text_hints(&raw_text);

    Ok(IngestResult {
        page_width_pt: 2384.0,  // ISO A1 landscape default
        page_height_pt: 1684.0,
        master_width_px: 0,
        master_height_px: 0,
        used_pdfium: false,
        diagnostic: format!(
            "PDFium unavailable ({pdfium_err}); extracted vector text via native Rust pdf_oxide fallback (place pdfium.dll next to PID2HMI.exe to enable 5600px VLM tiling)."
        ),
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
