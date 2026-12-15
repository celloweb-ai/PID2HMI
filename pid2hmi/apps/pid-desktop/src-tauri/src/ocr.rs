//! Importação e extração OCR de P&IDs escaneados ou com texto CAD SHX traçado em curvas.
//!
//! Cadeia de motores 100% offline e sem dependências proprietárias:
//! 1. Windows 10/11: motor nativo `Windows.Media.Ocr` via WinRT (`windows 0.62`, zero downloads/DLLs),
//!    com passo horizontal (0°) + passo rotacionado (90° CW para texto vertical de P&ID).
//! 2. Opcional multiplataforma: `pid-ocr` (`oar-ocr` / PP-OCRv5 + PP-LCNet_x1_0_textline_ori) quando
//!    compilado com `--features ocr` e modelos configurados em `PID2HMI_OCR_MODELS_DIR`.
//! 3. Fallback Linux/macOS: `tesseract` CLI (TSV com bounding boxes) quando presente no PATH.

use crate::domain::{Catalog, Instrument, Project};
use crate::pdf::{
    append_unique_annotation_words, extract_project_from_pages_labeled_with_catalog, ExtractedPage,
    PdfSource, Word,
};
use base64::Engine;
use image::DynamicImage;
use pid_ocr::{extract_pid_tags_from_spans, OarOcrEngine, OcrModelConfig, OcrTagCandidate};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::OnceLock;

/// Entrada de um tile PNG rasterizado no frontend (`pdfjs-dist`) para OCR nativo em Rust.
#[derive(Debug, Clone, Deserialize)]
pub struct PdfOcrTileInput {
    /// Página (1-indexed).
    pub page: usize,
    /// Largura total da página PDF em pontos.
    pub page_width: f64,
    /// Altura total da página PDF em pontos.
    pub page_height: f64,
    /// Região da página `[x0, y0, x1, y1]` (topo-esquerda, em pontos PDF) coberta por este tile.
    pub rect_pt: [f64; 4],
    /// Imagem PNG codificada em base64 (sem prefixo `data:image/png;base64,`).
    pub png_base64: String,
}

/// Verifica se o binário `tesseract` está disponível no PATH (fallback Linux/macOS).
#[cfg(not(target_os = "windows"))]
fn has_tesseract_cli() -> bool {
    static HAS_TESS: OnceLock<bool> = OnceLock::new();
    *HAS_TESS.get_or_init(|| {
        std::process::Command::new("tesseract")
            .arg("--version")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    })
}

/// Indica se existe um motor OCR offline pronto para uso imediato nesta máquina.
pub fn is_native_ocr_available() -> bool {
    #[cfg(target_os = "windows")]
    {
        static HAS_WIN_OCR: OnceLock<bool> = OnceLock::new();
        *HAS_WIN_OCR.get_or_init(|| create_windows_ocr_engine().is_ok())
    }
    #[cfg(not(target_os = "windows"))]
    {
        pid_ocr::ocr_backend_enabled() || has_tesseract_cli()
    }
}

/// Nome amigável do motor OCR nativo ativo.
pub fn active_ocr_engine_name() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        "Windows.Media.Ocr"
    }
    #[cfg(not(target_os = "windows"))]
    {
        if pid_ocr::ocr_backend_enabled() {
            "PP-OCRv5 (oar-ocr)"
        } else if has_tesseract_cli() {
            "Tesseract CLI"
        } else {
            "unavailable"
        }
    }
}

/// Converte um bounding box reconhecido na imagem rotacionada 90° CW de volta para as
/// coordenadas da imagem original `(orig_w × orig_h)`.
///
/// Na rotação 90° CW (`image::DynamicImage::rotate90`), o ponto `(x, y)` vai para
/// `(rx, ry) = (H - y, x)`, logo a inversa é `x = ry` e `y = H - rx`.
pub fn unrotate_cw90_bbox(rb: [f64; 4], orig_w: f64, orig_h: f64) -> [f64; 4] {
    let x0 = rb[1].clamp(0.0, orig_w);
    let x1 = rb[3].clamp(x0, orig_w);
    let y0 = (orig_h - rb[2]).clamp(0.0, orig_h);
    let y1 = (orig_h - rb[0]).clamp(y0, orig_h);
    [x0, y0, x1, y1]
}

/// Converte um bounding box reconhecido na imagem rotacionada 270° CW (90° CCW) de volta para as
/// coordenadas da imagem original `(orig_w × orig_h)`.
///
/// Na rotação 270° CW (`image::DynamicImage::rotate270`), o ponto `(x, y)` vai para
/// `(rx, ry) = (y, W - x)`, logo a inversa é `x = W - ry` e `y = rx`.
pub fn unrotate_cw270_bbox(rb: [f64; 4], orig_w: f64, orig_h: f64) -> [f64; 4] {
    let x0 = (orig_w - rb[3]).clamp(0.0, orig_w);
    let x1 = (orig_w - rb[1]).clamp(x0, orig_w);
    let y0 = rb[0].clamp(0.0, orig_h);
    let y1 = rb[2].clamp(y0, orig_h);
    [x0, y0, x1, y1]
}

/// Projeta um bounding box em pixels dentro de um tile `(tile_w × tile_h)` para coordenadas
/// de página PDF `[x0, y0, x1, y1]` dentro de `rect_pt`.
pub fn project_tile_bbox_to_page(
    px_bbox: [f64; 4],
    tile_w: f64,
    tile_h: f64,
    rect_pt: [f64; 4],
) -> [f64; 4] {
    let sx = (rect_pt[2] - rect_pt[0]) / tile_w.max(1.0);
    let sy = (rect_pt[3] - rect_pt[1]) / tile_h.max(1.0);
    let x0 = rect_pt[0] + px_bbox[0] * sx;
    let y0 = rect_pt[1] + px_bbox[1] * sy;
    let x1 = rect_pt[0] + px_bbox[2] * sx;
    let y1 = rect_pt[1] + px_bbox[3] * sy;
    [x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1)]
}

#[cfg(target_os = "windows")]
fn create_windows_ocr_engine() -> Result<windows::Media::Ocr::OcrEngine, String> {
    use windows::Media::Ocr::OcrEngine;
    if let Ok(engine) = OcrEngine::TryCreateFromUserProfileLanguages() {
        return Ok(engine);
    }
    let langs = OcrEngine::AvailableRecognizerLanguages()
        .map_err(|e| format!("Windows OCR AvailableRecognizerLanguages: {e}"))?;
    let count = langs
        .Size()
        .map_err(|e| format!("Windows OCR language count: {e}"))?;
    if count == 0 {
        return Err(
            "Windows OCR indisponível: nenhum pacote de idioma OCR instalado no Windows."
                .to_string(),
        );
    }
    let first = langs
        .GetAt(0)
        .map_err(|e| format!("Windows OCR GetAt(0): {e}"))?;
    OcrEngine::TryCreateFromLanguage(&first)
        .map_err(|e| format!("Windows OCR TryCreateFromLanguage: {e}"))
}

#[cfg(target_os = "windows")]
fn recognize_single_pass_windows(
    engine: &windows::Media::Ocr::OcrEngine,
    img: &DynamicImage,
) -> Result<Vec<(String, [f64; 4])>, String> {
    use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap};
    use windows::Media::Ocr::OcrEngine;
    use windows::Storage::Streams::DataWriter;

    let max_dim = OcrEngine::MaxImageDimension().unwrap_or(2600).max(512);
    let orig_w = img.width().max(1);
    let orig_h = img.height().max(1);

    let (scaled_img, scale_back) = if orig_w > max_dim || orig_h > max_dim {
        let ratio = f64::from(max_dim) / f64::from(orig_w.max(orig_h));
        let nw = ((f64::from(orig_w) * ratio).round() as u32).max(1);
        let nh = ((f64::from(orig_h) * ratio).round() as u32).max(1);
        (
            img.resize_exact(nw, nh, image::imageops::FilterType::Triangle),
            1.0 / ratio,
        )
    } else {
        (img.clone(), 1.0)
    };

    let rgba = scaled_img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let mut bgra = Vec::with_capacity((w as usize) * (h as usize) * 4);
    for px in rgba.as_raw().as_chunks::<4>().0 {
        bgra.push(px[2]);
        bgra.push(px[1]);
        bgra.push(px[0]);
        bgra.push(255);
    }

    let writer = DataWriter::new().map_err(|e| format!("WinRT DataWriter: {e}"))?;
    writer
        .WriteBytes(&bgra)
        .map_err(|e| format!("WinRT WriteBytes: {e}"))?;
    let buffer = writer
        .DetachBuffer()
        .map_err(|e| format!("WinRT DetachBuffer: {e}"))?;
    let bitmap = SoftwareBitmap::CreateCopyWithAlphaFromBuffer(
        &buffer,
        BitmapPixelFormat::Bgra8,
        w as i32,
        h as i32,
        BitmapAlphaMode::Ignore,
    )
    .map_err(|e| format!("WinRT SoftwareBitmap: {e}"))?;

    let result = engine
        .RecognizeAsync(&bitmap)
        .map_err(|e| format!("Windows OCR RecognizeAsync: {e}"))?
        .join()
        .map_err(|e| format!("Windows OCR join: {e}"))?;

    let mut out = Vec::new();
    let lines = result
        .Lines()
        .map_err(|e| format!("Windows OCR Lines: {e}"))?;
    let line_count = lines
        .Size()
        .map_err(|e| format!("Windows OCR line count: {e}"))?;
    for li in 0..line_count {
        let line = lines
            .GetAt(li)
            .map_err(|e| format!("Windows OCR line {li}: {e}"))?;
        let words = line
            .Words()
            .map_err(|e| format!("Windows OCR Words: {e}"))?;
        let word_count = words
            .Size()
            .map_err(|e| format!("Windows OCR word count: {e}"))?;
        for wi in 0..word_count {
            let word = words
                .GetAt(wi)
                .map_err(|e| format!("Windows OCR word {wi}: {e}"))?;
            let text = word
                .Text()
                .map_err(|e| format!("Windows OCR Text: {e}"))?
                .to_string();
            let trimmed = text.trim();
            if trimmed.is_empty() {
                continue;
            }
            let rect = word
                .BoundingRect()
                .map_err(|e| format!("Windows OCR BoundingRect: {e}"))?;
            let x0 = f64::from(rect.X) * scale_back;
            let y0 = f64::from(rect.Y) * scale_back;
            let x1 = x0 + f64::from(rect.Width).max(1.0) * scale_back;
            let y1 = y0 + f64::from(rect.Height).max(1.0) * scale_back;
            if x0.is_finite() && y0.is_finite() && x1.is_finite() && y1.is_finite() {
                out.push((trimmed.to_string(), [x0, y0, x1, y1]));
            }
        }
    }
    Ok(out)
}

#[cfg(not(target_os = "windows"))]
fn write_secure_temp_png(
    prefix: &str,
    seq: u64,
    img: &DynamicImage,
) -> Result<std::path::PathBuf, String> {
    let tmp_dir = std::env::temp_dir();
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp_path = tmp_dir.join(format!("{prefix}_{}_{stamp}_{seq}.png", std::process::id()));
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let file = opts
        .open(&tmp_path)
        .map_err(|e| format!("Falha ao criar tile temporário OCR seguro: {e}"))?;
    let mut writer = std::io::BufWriter::new(file);
    if let Err(e) = img.write_to(&mut writer, image::ImageFormat::Png) {
        drop(writer);
        let _ = std::fs::remove_file(&tmp_path);
        return Err(format!("Falha ao gravar tile temporário OCR: {e}"));
    }
    Ok(tmp_path)
}

#[cfg(not(target_os = "windows"))]
fn recognize_single_pass_tesseract(img: &DynamicImage) -> Result<Vec<(String, [f64; 4])>, String> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);

    if !has_tesseract_cli() {
        return Err(
            "OCR offline não disponível nesta plataforma (instale `tesseract` no PATH ou compile com `--features ocr`)."
                .to_string(),
        );
    }
    let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp_path = write_secure_temp_png("pid2hmi_ocr", seq, img)?;

    let output = std::process::Command::new("tesseract")
        .arg(&tmp_path)
        .arg("stdout")
        .args(["--psm", "11", "tsv"])
        .output();
    let _ = std::fs::remove_file(&tmp_path);

    let output = output.map_err(|e| format!("Falha ao executar tesseract: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Tesseract retornou erro: {}", stderr.trim()));
    }
    let tsv = String::from_utf8_lossy(&output.stdout);
    let mut out = Vec::new();
    for (idx, line) in tsv.lines().enumerate() {
        if idx == 0 {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        if cols.len() < 12 {
            continue;
        }
        let conf: f32 = cols[10].trim().parse().unwrap_or(-1.0);
        let text = cols[11].trim();
        if conf < 25.0 || text.is_empty() {
            continue;
        }
        let left: f64 = cols[6].trim().parse().unwrap_or(0.0);
        let top: f64 = cols[7].trim().parse().unwrap_or(0.0);
        let width: f64 = cols[8].trim().parse::<f64>().unwrap_or(1.0).max(1.0);
        let height: f64 = cols[9].trim().parse::<f64>().unwrap_or(1.0).max(1.0);
        out.push((text.to_string(), [left, top, left + width, top + height]));
    }
    Ok(out)
}

#[cfg(not(target_os = "windows"))]
fn recognize_single_pass_oar(
    engine: &OarOcrEngine,
    min_confidence: f32,
    img: &DynamicImage,
) -> Result<Vec<(String, [f64; 4])>, String> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static OAR_COUNTER: AtomicU64 = AtomicU64::new(0);

    let seq = OAR_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp_path = write_secure_temp_png("pid2hmi_oar", seq, img)?;
    let spans = engine.recognize_image_path(&tmp_path, 1);
    let _ = std::fs::remove_file(&tmp_path);
    let spans = spans.map_err(|e| e.to_string())?;
    Ok(spans
        .into_iter()
        .filter(|s| s.confidence >= min_confidence && !s.text.trim().is_empty())
        .map(|s| (s.text.trim().to_string(), s.bbox))
        .collect())
}

type RawOcrWord = (String, [f64; 4], bool);

/// Sessão de motor OCR reutilizada entre todos os tiles de um lote (`AUD-H07`).
enum OcrBatchSession {
    #[cfg(target_os = "windows")]
    Windows(windows::Media::Ocr::OcrEngine),
    #[cfg(not(target_os = "windows"))]
    Oar {
        engine: OarOcrEngine,
        min_confidence: f32,
    },
    #[cfg(not(target_os = "windows"))]
    Tesseract,
}

impl OcrBatchSession {
    fn open() -> Result<Self, String> {
        #[cfg(target_os = "windows")]
        {
            Ok(Self::Windows(create_windows_ocr_engine()?))
        }
        #[cfg(not(target_os = "windows"))]
        {
            if pid_ocr::ocr_backend_enabled() {
                let config = OcrModelConfig::from_env();
                if config.validate_files().is_ok() {
                    if let Ok(engine) = OarOcrEngine::new(&config) {
                        return Ok(Self::Oar {
                            engine,
                            min_confidence: config.min_confidence,
                        });
                    }
                }
            }
            Ok(Self::Tesseract)
        }
    }

    fn engine_name(&self) -> &'static str {
        match self {
            #[cfg(target_os = "windows")]
            Self::Windows(_) => "Windows.Media.Ocr",
            #[cfg(not(target_os = "windows"))]
            Self::Oar { .. } => "PP-OCRv5 (oar-ocr)",
            #[cfg(not(target_os = "windows"))]
            Self::Tesseract => "Tesseract CLI",
        }
    }

    fn max_native_dim(&self) -> u32 {
        match self {
            #[cfg(target_os = "windows")]
            Self::Windows(_) => windows::Media::Ocr::OcrEngine::MaxImageDimension()
                .unwrap_or(2600)
                .max(512),
            #[cfg(not(target_os = "windows"))]
            Self::Oar { .. } | Self::Tesseract => 4096,
        }
    }

    fn run_pass(&self, img: &DynamicImage) -> Result<Vec<(String, [f64; 4])>, String> {
        match self {
            #[cfg(target_os = "windows")]
            Self::Windows(engine) => recognize_single_pass_windows(engine, img),
            #[cfg(not(target_os = "windows"))]
            Self::Oar {
                engine,
                min_confidence,
            } => recognize_single_pass_oar(engine, *min_confidence, img),
            #[cfg(not(target_os = "windows"))]
            Self::Tesseract => recognize_single_pass_tesseract(img),
        }
    }
}

/// Calcula grade de tiles sobrepostos garantindo 100% de cobertura da imagem,
/// mesmo para plantas A0/A1 escaneadas a 300+ DPI (> 8220 px).
pub fn compute_ocr_tile_rects(orig_w: u32, orig_h: u32) -> Vec<(u32, u32, u32, u32)> {
    let w = orig_w.max(1);
    let h = orig_h.max(1);
    let target_step = 1600u32;
    let overlap = 220u32;
    let cols = w.div_ceil(target_step).clamp(1, 6);
    let rows = h.div_ceil(target_step).clamp(1, 6);
    let step_x = w.div_ceil(cols);
    let step_y = h.div_ceil(rows);
    let mut rects = Vec::with_capacity((cols * rows) as usize);
    for r in 0..rows {
        for c in 0..cols {
            let x0 = (c * step_x).saturating_sub(if c > 0 { overlap } else { 0 });
            let y0 = (r * step_y).saturating_sub(if r > 0 { overlap } else { 0 });
            let x1 = if c + 1 == cols {
                w
            } else {
                ((c + 1) * step_x + overlap).min(w)
            };
            let y1 = if r + 1 == rows {
                h
            } else {
                ((r + 1) * step_y + overlap).min(h)
            };
            rects.push((x0, y0, x1, y1));
        }
    }
    rects
}

/// Reconhece palavras em uma imagem (passo 0° horizontal + passos 90° CW e 270° CW para texto vertical CAD).
fn recognize_image_words_raw(
    session: &OcrBatchSession,
    img: &DynamicImage,
    include_vertical_pass: bool,
) -> Result<(Vec<RawOcrWord>, &'static str), String> {
    let orig_w = f64::from(img.width().max(1));
    let orig_h = f64::from(img.height().max(1));
    let engine = session.engine_name();

    let horiz = session.run_pass(img)?;
    let mut out: Vec<RawOcrWord> = horiz.into_iter().map(|(t, b)| (t, b, false)).collect();

    if include_vertical_pass {
        let mut push_rotated =
            |rot_words: Vec<(String, [f64; 4])>, unrotate: fn([f64; 4], f64, f64) -> [f64; 4]| {
                for (text, rb) in rot_words {
                    let orig_b = unrotate(rb, orig_w, orig_h);
                    let cx = (orig_b[0] + orig_b[2]) * 0.5;
                    let cy = (orig_b[1] + orig_b[3]) * 0.5;
                    let dup = out.iter().any(|(et, eb, _)| {
                        et.eq_ignore_ascii_case(&text)
                            && ((eb[0] + eb[2]) * 0.5 - cx).abs() <= 14.0
                            && ((eb[1] + eb[3]) * 0.5 - cy).abs() <= 14.0
                    });
                    if !dup {
                        out.push((text, orig_b, true));
                    }
                }
            };

        let rotated90 = img.rotate90();
        if let Ok(rot_words) = session.run_pass(&rotated90) {
            push_rotated(rot_words, unrotate_cw90_bbox);
        }
        let rotated270 = img.rotate270();
        if let Ok(rot_words) = session.run_pass(&rotated270) {
            push_rotated(rot_words, unrotate_cw270_bbox);
        }
    }

    Ok((out, engine))
}

/// Limite máximo de páginas aceitas em `ocr_pdf_tiles` (alinhado ao `MAX_PAGES` de `pdf.rs`).
pub const MAX_OCR_PDF_PAGES: usize = 100;
/// Limite máximo de bytes Base64 por tile PNG enviado via IPC (`16 MiB`).
pub const MAX_TILE_BASE64_BYTES: usize = 16 * 1024 * 1024;
/// Limite máximo acumulado de bytes Base64 em um lote OCR (`128 MiB`).
pub const MAX_TOTAL_OCR_BATCH_BYTES: usize = 128 * 1024 * 1024;

/// Executa OCR nativo sobre tiles PNG renderizados de um PDF (`pdfjs-dist`),
/// reprojeta cada palavra para coordenadas da página PDF e extrai tags ISA-5.1 + bolhas.
#[cfg(test)]
pub fn ocr_pdf_tiles(
    name: &str,
    tiles: Vec<PdfOcrTileInput>,
) -> Result<(Project, usize, String), String> {
    ocr_pdf_tiles_with_catalog(name, tiles, &Catalog::default())
}

/// Variante de [`ocr_pdf_tiles`] que utiliza o catálogo de unidades ativo da sessão.
pub fn ocr_pdf_tiles_with_catalog(
    name: &str,
    tiles: Vec<PdfOcrTileInput>,
    catalog: &Catalog,
) -> Result<(Project, usize, String), String> {
    if tiles.is_empty() {
        return Err("Nenhum tile PNG recebido para OCR.".to_string());
    }
    if tiles.len() > 160 {
        return Err("Limite máximo de 160 tiles por execução OCR excedido.".to_string());
    }

    let mut total_batch_bytes = 0usize;
    for tile in &tiles {
        if tile.page < 1 || tile.page > MAX_OCR_PDF_PAGES {
            return Err(format!(
                "Número de página inválido no tile OCR ({}): permitido entre 1 e {MAX_OCR_PDF_PAGES}.",
                tile.page
            ));
        }
        if !tile.page_width.is_finite()
            || !tile.page_height.is_finite()
            || tile.page_width <= 0.0
            || tile.page_height <= 0.0
            || !tile.rect_pt.iter().all(|v| v.is_finite())
            || tile.rect_pt[2] <= tile.rect_pt[0]
            || tile.rect_pt[3] <= tile.rect_pt[1]
        {
            return Err(format!(
                "Dimensões ou retângulo inválidos ou não finitos no tile OCR da página {}.",
                tile.page
            ));
        }
        let clean_len = tile
            .png_base64
            .split_once(',')
            .map(|(_, rhs)| rhs)
            .unwrap_or(&tile.png_base64)
            .trim()
            .len();
        if clean_len == 0 {
            return Err(format!(
                "Payload PNG Base64 vazio no tile OCR da página {}.",
                tile.page
            ));
        }
        if clean_len > MAX_TILE_BASE64_BYTES {
            return Err(format!(
                "Tile OCR da página {} excede o limite de {} bytes Base64 ({} bytes).",
                tile.page, MAX_TILE_BASE64_BYTES, clean_len
            ));
        }
        total_batch_bytes = total_batch_bytes.saturating_add(clean_len);
        if total_batch_bytes > MAX_TOTAL_OCR_BATCH_BYTES {
            return Err(format!(
                "Lote OCR excede o limite total de {} bytes Base64.",
                MAX_TOTAL_OCR_BATCH_BYTES
            ));
        }
    }

    let session = OcrBatchSession::open()?;
    let mut pages_map: BTreeMap<usize, (f64, f64, Vec<Word>)> = BTreeMap::new();
    let mut engine_name = session.engine_name().to_string();
    let mut total_ocr_words = 0usize;

    for tile in tiles {
        let clean_b64 = tile
            .png_base64
            .split_once(',')
            .map(|(_, rhs)| rhs)
            .unwrap_or(&tile.png_base64);
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(clean_b64.trim())
            .map_err(|e| format!("Falha ao decodificar PNG do tile OCR: {e}"))?;
        let (img, _) = crate::preview::decode_image_bytes_bounded(&bytes)
            .map_err(|e| format!("Imagem PNG inválida no tile OCR: {e}"))?;
        let tile_w = f64::from(img.width().max(1));
        let tile_h = f64::from(img.height().max(1));

        let (raw_words, eng) = recognize_image_words_raw(&session, &img, true)?;
        engine_name = eng.to_string();

        let page_words: Vec<Word> = raw_words
            .into_iter()
            .map(|(text, px_b, is_rot)| Word {
                text,
                b: project_tile_bbox_to_page(px_b, tile_w, tile_h, tile.rect_pt),
                rotated: Some(is_rot),
            })
            .collect();

        let entry = pages_map.entry(tile.page).or_insert_with(|| {
            (
                tile.page_width.max(1.0),
                tile.page_height.max(1.0),
                Vec::new(),
            )
        });
        total_ocr_words += append_unique_annotation_words(&mut entry.2, page_words);
    }

    let max_page = pages_map.keys().copied().max().unwrap_or(1);
    let mut extracted_pages = Vec::with_capacity(max_page);
    for page_no in 1..=max_page {
        if let Some((w, h, words)) = pages_map.remove(&page_no) {
            extracted_pages.push(ExtractedPage {
                width: w,
                height: h,
                words,
                annotation_words: 0,
                total_paths: 0,
                short_paths: 0,
                ocr_reason: None,
            });
        } else {
            extracted_pages.push(ExtractedPage {
                width: 842.0,
                height: 595.0,
                words: Vec::new(),
                annotation_words: 0,
                total_paths: 0,
                short_paths: 0,
                ocr_reason: None,
            });
        }
    }

    let coord_label = format!("pt; origin=top-left; y=down; {engine_name} tiled");
    let project = match extract_project_from_pages_labeled_with_catalog(
        name,
        extracted_pages,
        &coord_label,
        catalog,
    ) {
        Ok((proj, _)) => proj,
        Err(err)
            if err.contains("Nenhum")
                || err.contains("nenhum")
                || err.contains("No ")
                || err.contains("sem texto") =>
        {
            Project {
                name: name.to_string(),
                instruments: Vec::new(),
                review_initialized: false,
            }
        }
        Err(err) => return Err(err),
    };
    Ok((project, total_ocr_words, engine_name))
}

/// Executa OCR em uma imagem P&ID local usando o catálogo padrão.
#[cfg(test)]
#[allow(dead_code)]
pub fn import_scanned_image(path: &Path) -> Result<Project, String> {
    import_scanned_image_with_catalog(path, &Catalog::default())
}

/// Executa OCR em uma imagem P&ID local:
/// 1. Se `oar-ocr` (PP-OCRv5) estiver compilado e com modelos disponíveis, roteia seus spans
///    pelo motor espacial completo (`extract_project_from_pages_labeled_with_catalog`) para preservar
///    unidades, alarmes, segurança e carimbo.
/// 2. Caso contrário, executa OCR nativo em tiles sobrepostos (`Windows.Media.Ocr` no Windows 10/11
///    ou `tesseract` CLI no Linux/macOS) e extrai bolhas/tags ISA-5.1 pelo motor espacial completo.
pub fn import_scanned_image_with_catalog(
    path: &Path,
    catalog: &Catalog,
) -> Result<Project, String> {
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("scanned-pid")
        .to_string();

    let raw_bytes =
        std::fs::read(path).map_err(|e| format!("Falha ao ler imagem para OCR: {e}"))?;
    let (img, _) = crate::preview::decode_image_bytes_bounded(&raw_bytes)
        .map_err(|e| format!("Falha ao abrir imagem para OCR: {e}"))?;
    let orig_w = img.width().max(1);
    let orig_h = img.height().max(1);

    if pid_ocr::ocr_backend_enabled() {
        let config = OcrModelConfig::from_env();
        if let Ok(engine) = OarOcrEngine::new(&config) {
            if let Ok(spans) = engine.recognize_image_path(path, 1) {
                let words: Vec<Word> = spans
                    .iter()
                    .filter(|s| s.confidence >= config.min_confidence && !s.text.trim().is_empty())
                    .map(|s| {
                        let rot = s.orientation_deg.is_some_and(|d| {
                            let norm = d.rem_euclid(360.0);
                            (norm - 90.0).abs() <= 35.0 || (norm - 270.0).abs() <= 35.0
                        });
                        Word {
                            text: s.text.trim().to_string(),
                            b: s.bbox,
                            rotated: Some(rot),
                        }
                    })
                    .collect();
                if !words.is_empty() {
                    let page = ExtractedPage {
                        width: f64::from(orig_w),
                        height: f64::from(orig_h),
                        words,
                        annotation_words: 0,
                        total_paths: 0,
                        short_paths: 0,
                        ocr_reason: None,
                    };
                    if let Ok((mut project, _)) = extract_project_from_pages_labeled_with_catalog(
                        &name,
                        vec![page],
                        "image-px-top-left; PP-OCRv5 (oar-ocr)",
                        catalog,
                    ) {
                        if !project.instruments.is_empty() {
                            for inst in &mut project.instruments {
                                inst.layer = "OCR".to_string();
                            }
                            return Ok(project);
                        }
                    }
                }
                let candidates = extract_pid_tags_from_spans(&spans, config.min_confidence);
                if !candidates.is_empty() {
                    return Ok(candidates_to_project(name, &candidates));
                }
            }
        }
    }

    // Subdivide imagens grandes em tiles sobrepostos cobrindo 100% da folha (inclusive A0 300+ DPI).
    let session = OcrBatchSession::open()?;
    let max_native_dim = session.max_native_dim();
    let tile_rects = compute_ocr_tile_rects(orig_w, orig_h);
    let mut page_words: Vec<Word> = Vec::new();
    let mut engine_name = session.engine_name();

    for (x0, y0, x1, y1) in tile_rects {
        let cw = x1.saturating_sub(x0).max(1);
        let ch = y1.saturating_sub(y0).max(1);
        let mut crop = img.crop_imm(x0, y0, cw, ch);

        // Amplia recortes pequenos para ler bolhas finas sem ultrapassar o teto nativo do OCR
        // (evita upscale seguido de downscale borrado em Windows.Media.Ocr).
        let max_side = cw.max(ch);
        let upscale = if max_side < 1400 && max_side < max_native_dim {
            let factor = (f64::from(max_native_dim) / f64::from(max_side)).min(2.0);
            if factor > 1.05 {
                let nw = ((f64::from(cw) * factor).round() as u32).clamp(1, max_native_dim);
                let nh = ((f64::from(ch) * factor).round() as u32).clamp(1, max_native_dim);
                crop = crop.resize_exact(nw, nh, image::imageops::FilterType::CatmullRom);
                f64::from(nw) / f64::from(cw)
            } else {
                1.0
            }
        } else {
            1.0
        };

        let (raw_words, eng) = recognize_image_words_raw(&session, &crop, true)?;
        engine_name = eng;
        let mapped: Vec<Word> = raw_words
            .into_iter()
            .map(|(text, b, is_rot)| Word {
                text,
                b: [
                    f64::from(x0) + b[0] / upscale,
                    f64::from(y0) + b[1] / upscale,
                    f64::from(x0) + b[2] / upscale,
                    f64::from(y0) + b[3] / upscale,
                ],
                rotated: Some(is_rot),
            })
            .collect();
        append_unique_annotation_words(&mut page_words, mapped);
    }

    let page = ExtractedPage {
        width: f64::from(orig_w),
        height: f64::from(orig_h),
        words: page_words,
        annotation_words: 0,
        total_paths: 0,
        short_paths: 0,
        ocr_reason: None,
    };
    let label = format!("image-px-top-left; {engine_name}");
    let (mut project, _) =
        extract_project_from_pages_labeled_with_catalog(&name, vec![page], &label, catalog)?;
    for inst in &mut project.instruments {
        inst.layer = "OCR".to_string();
    }
    Ok(project)
}

/// Converte candidatos OCR (incluindo tags rotacionados em 90°/270°) em `domain::Project`
/// com todas as tags em estado `pending` para revisão humana obrigatória.
pub fn candidates_to_project(name: String, candidates: &[OcrTagCandidate]) -> Project {
    let instruments = candidates
        .iter()
        .enumerate()
        .map(|(idx, cand)| {
            let cx = (cand.bbox[0] + cand.bbox[2]) * 0.5;
            let cy = (cand.bbox[1] + cand.bbox[3]) * 0.5;
            let method = match cand.orientation_deg {
                Some(deg) if cand.rotated => {
                    format!("ocr-pp-ocrv5-rot{:.0}", deg.rem_euclid(360.0))
                }
                _ => "ocr-pp-ocrv5".to_string(),
            };
            Instrument {
                tag: cand.tag_code.clone(),
                function: String::new(),
                unit: String::new(),
                description: String::new(),
                alarms: None,
                assignment_source: String::new(),
                decision: crate::domain::ReviewDecision::Pending,
                layer: if cand.rotated {
                    "OCR_ROTATED".to_string()
                } else {
                    "OCR".to_string()
                },
                handle: format!("ocr-{}", idx + 1),
                x: Some(cx),
                y: Some(cy),
                pdf_sources: vec![PdfSource {
                    page: cand.page,
                    page_size: [0.0, 0.0],
                    bbox: cand.bbox,
                    method,
                    raw_text: format!("{} (conf={:.2})", cand.raw_text, cand.confidence),
                    coordinates: "image-px-top-left".to_string(),
                }],
                ..Default::default()
            }
        })
        .collect();
    Project {
        name,
        instruments,
        review_initialized: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn candidates_to_project_preserves_rotated_90_270_tags_as_pending() {
        let candidates = vec![
            OcrTagCandidate {
                tag_code: "FT-101".into(),
                raw_text: "FT-101".into(),
                confidence: 0.93,
                bbox: [10.0, 20.0, 90.0, 40.0],
                orientation_deg: Some(0.0),
                rotated: false,
                page: 1,
            },
            OcrTagCandidate {
                tag_code: "PT-202".into(),
                raw_text: "PT-202".into(),
                confidence: 0.86,
                bbox: [200.0, 100.0, 220.0, 180.0],
                orientation_deg: Some(270.0),
                rotated: true,
                page: 1,
            },
        ];

        let project = candidates_to_project("scan.png".into(), &candidates);
        assert_eq!(project.instruments.len(), 2);
        assert_eq!(project.instruments[0].decision, "pending");
        assert_eq!(project.instruments[0].layer, "OCR");
        assert_eq!(project.instruments[0].pdf_sources[0].method, "ocr-pp-ocrv5");
        assert_eq!(project.instruments[1].layer, "OCR_ROTATED");
        assert_eq!(
            project.instruments[1].pdf_sources[0].method,
            "ocr-pp-ocrv5-rot270"
        );
    }

    #[test]
    fn unrotate_cw90_maps_bbox_back_to_original_image() {
        // Imagem original 400×200: um ponto em (100, 50) vai em 90° CW para (200 - 50, 100) = (150, 100).
        // Retângulo original [100, 30, 120, 50] -> rotacionado [150, 100, 170, 120].
        let orig = unrotate_cw90_bbox([150.0, 100.0, 170.0, 120.0], 400.0, 200.0);
        assert!((orig[0] - 100.0).abs() < 1e-6);
        assert!((orig[1] - 30.0).abs() < 1e-6);
        assert!((orig[2] - 120.0).abs() < 1e-6);
        assert!((orig[3] - 50.0).abs() < 1e-6);
    }

    #[test]
    fn unrotate_cw270_maps_bbox_back_to_original_image() {
        // Imagem original 400×200: um ponto em (100, 30) vai em 270° CW para (30, 400 - 100) = (30, 300).
        // Retângulo original [100, 30, 120, 50] -> rotacionado [30, 280, 50, 300].
        let orig = unrotate_cw270_bbox([30.0, 280.0, 50.0, 300.0], 400.0, 200.0);
        assert!((orig[0] - 100.0).abs() < 1e-6);
        assert!((orig[1] - 30.0).abs() < 1e-6);
        assert!((orig[2] - 120.0).abs() < 1e-6);
        assert!((orig[3] - 50.0).abs() < 1e-6);
    }

    #[test]
    fn project_tile_bbox_maps_pixels_to_pdf_points() {
        let pt = project_tile_bbox_to_page(
            [100.0, 200.0, 300.0, 400.0],
            1000.0,
            1000.0,
            [200.0, 100.0, 600.0, 500.0],
        );
        assert!((pt[0] - 240.0).abs() < 1e-6);
        assert!((pt[1] - 180.0).abs() < 1e-6);
        assert!((pt[2] - 320.0).abs() < 1e-6);
        assert!((pt[3] - 260.0).abs() < 1e-6);
    }

    #[test]
    fn ocr_tile_grid_covers_full_high_dpi_a0_scan() {
        let (w, h) = (14_000u32, 9_900u32);
        let rects = compute_ocr_tile_rects(w, h);
        assert!(!rects.is_empty());
        assert_eq!(rects.iter().map(|r| r.0).min(), Some(0));
        assert_eq!(rects.iter().map(|r| r.1).min(), Some(0));
        assert_eq!(rects.iter().map(|r| r.2).max(), Some(w));
        assert_eq!(rects.iter().map(|r| r.3).max(), Some(h));
        for (x0, y0, x1, y1) in rects {
            assert!(x0 < x1 && x1 <= w);
            assert!(y0 < y1 && y1 <= h);
        }
    }

    #[test]
    fn ocr_pdf_tiles_rejects_huge_page_number_without_oom() {
        let tile = PdfOcrTileInput {
            page: 10_000_000,
            page_width: 842.0,
            page_height: 595.0,
            rect_pt: [0.0, 0.0, 842.0, 595.0],
            png_base64: "AAAA".to_string(),
        };
        let err = ocr_pdf_tiles("huge.pdf", vec![tile])
            .expect_err("page number above MAX_OCR_PDF_PAGES must be rejected");
        assert!(err.contains("100") || err.contains("página inválido"));
    }

    #[test]
    fn ocr_pdf_tiles_rejects_oversized_base64_payload() {
        let oversized = "A".repeat(MAX_TILE_BASE64_BYTES + 16);
        let tile = PdfOcrTileInput {
            page: 1,
            page_width: 842.0,
            page_height: 595.0,
            rect_pt: [0.0, 0.0, 842.0, 595.0],
            png_base64: oversized,
        };
        let err = ocr_pdf_tiles("oversized.pdf", vec![tile])
            .expect_err("base64 payload above MAX_TILE_BASE64_BYTES must be rejected");
        assert!(err.contains("excede o limite"));
    }

    #[test]
    fn ocr_pdf_tiles_rejects_non_finite_geometry() {
        let tile = PdfOcrTileInput {
            page: 1,
            page_width: f64::NAN,
            page_height: 595.0,
            rect_pt: [0.0, 0.0, 842.0, 595.0],
            png_base64: "AAAA".to_string(),
        };
        let err = ocr_pdf_tiles("nan.pdf", vec![tile])
            .expect_err("non-finite dimensions must be rejected");
        assert!(err.contains("não finitos"));
    }
}
