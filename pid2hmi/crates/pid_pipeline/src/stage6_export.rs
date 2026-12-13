//! Stage 6 — Pure-Rust Rasterization (`resvg` + `tiny-skia`) to Lossless PNG & High-Quality JPG
//! and AVEVA PI Vision ZIP Packaging (`stage6_export.rs`).
//!
//! Produces:
//! 1. `3840 × 2160` 9-layer Vector SVG (4K Experion PKS)
//! 2. `3840 × 2160` Lossless RGB8 PNG & High-Quality RGB8 JPG (`Q = 96`)
//! 3. `3072 × 1806` Lossless RGB8 PNG & High-Quality RGB8 JPG (exact `0.8` uniform scale =
//!    `3072 × 1728` anchored at `y=0` over continuous `#C0C0C0` canvas with `78 px` bottom margin
//!    — AVEVA PI Vision standard)
//! 4. `<stem>_overlay_map.json`
//! 5. `<stem>_Experion_PIVision_Bundle.zip` (`Deflated` level 9 for SVG/JSON, `Stored` for PNG/JPG)

use crate::stage5_svg::OverlayManifest;
use image::codecs::jpeg::JpegEncoder;
use image::ExtendedColorType;
use resvg::tiny_skia::{Color, Pixmap, Transform};
use resvg::usvg::{self, fontdb};
use std::io::{Cursor, Write};
use std::sync::{Arc, OnceLock};
use thiserror::Error;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

pub const PNG_4K_WIDTH: u32 = 3840;
pub const PNG_4K_HEIGHT: u32 = 2160;

pub const PNG_PIVISION_WIDTH: u32 = 3072;
pub const PNG_PIVISION_HEIGHT: u32 = 1806;

pub const DEFAULT_JPG_QUALITY: u8 = 96;

pub const ASM_SILVER_R: u8 = 0xC0;
pub const ASM_SILVER_G: u8 = 0xC0;
pub const ASM_SILVER_B: u8 = 0xC0;

static EMBEDDED_DEJAVU_REGULAR: &[u8] = include_bytes!("../assets/fonts/DejaVuSans.ttf");
static EMBEDDED_DEJAVU_BOLD: &[u8] = include_bytes!("../assets/fonts/DejaVuSans-Bold.ttf");

static FONTDB_CACHE: OnceLock<Arc<fontdb::Database>> = OnceLock::new();
static FONT_RESOLVER_CACHE: OnceLock<usvg::FontdbResolver> = OnceLock::new();

#[derive(Debug, Error)]
pub enum ExportError {
    #[error("Failed parsing SVG with usvg: {0}")]
    SvgParse(String),
    #[error("Failed allocating raster surface ({0}x{1})")]
    PixmapAlloc(u32, u32),
    #[error("PNG encoding error: {0}")]
    PngEncode(String),
    #[error("JPEG encoding error: {0}")]
    JpegEncode(String),
    #[error("JSON serialization error: {0}")]
    JsonEncode(String),
    #[error("ZIP packaging error: {0}")]
    ZipPack(String),
}

#[derive(Debug, Clone)]
pub struct ExportBundle {
    pub stem: String,
    pub svg_filename: String,
    pub svg_bytes: Vec<u8>,
    pub png_4k_filename: String,
    pub png_4k_bytes: Vec<u8>,
    pub png_pivision_filename: String,
    pub png_pivision_bytes: Vec<u8>,
    pub jpg_4k_filename: String,
    pub jpg_4k_bytes: Vec<u8>,
    pub jpg_pivision_filename: String,
    pub jpg_pivision_bytes: Vec<u8>,
    pub overlay_filename: String,
    pub overlay_json_bytes: Vec<u8>,
    pub zip_filename: String,
    pub zip_bytes: Vec<u8>,
}

/// Initializes a shared `fontdb::Database` with OS system fonts (including Windows 11 `Segoe UI`
/// and `Arial`) plus embedded `DejaVu Sans` / `DejaVu Sans Bold` fallback bytes.
pub fn shared_fontdb() -> Arc<fontdb::Database> {
    FONTDB_CACHE
        .get_or_init(|| {
            let mut db = fontdb::Database::new();
            db.load_system_fonts();
            db.load_font_data(EMBEDDED_DEJAVU_REGULAR.to_vec());
            db.load_font_data(EMBEDDED_DEJAVU_BOLD.to_vec());
            db.set_sans_serif_family("DejaVu Sans");
            Arc::new(db)
        })
        .clone()
}

fn shared_font_resolver() -> &'static usvg::FontdbResolver {
    FONT_RESOLVER_CACHE.get_or_init(|| usvg::FontdbResolver::new(shared_fontdb))
}

/// Parses the SVG string into a `usvg::Tree` backed by `shared_fontdb()` (`resvg 0.51` / `usvg 0.51`).
pub fn parse_svg_tree(svg: &str) -> Result<usvg::Tree, ExportError> {
    let opts = usvg::Options {
        font_family: "DejaVu Sans".to_string(),
        ..usvg::Options::default()
    };
    let resolvers = usvg::Resolvers {
        font: shared_font_resolver(),
        ..usvg::Resolvers::default()
    };
    usvg::Tree::from_str(svg, &opts, &resolvers).map_err(|e| ExportError::SvgParse(e.to_string()))
}

/// Renders a `usvg::Tree` into an RGB8 pixel buffer composited over solid `#C0C0C0` ASM silver.
fn render_tree_to_rgb8(
    tree: &usvg::Tree,
    width: u32,
    height: u32,
    scale: f32,
) -> Result<Vec<u8>, ExportError> {
    let mut pixmap = Pixmap::new(width, height).ok_or(ExportError::PixmapAlloc(width, height))?;
    pixmap.fill(Color::from_rgba8(
        ASM_SILVER_R,
        ASM_SILVER_G,
        ASM_SILVER_B,
        0xFF,
    ));
    let transform = if (scale - 1.0).abs() < f32::EPSILON {
        Transform::identity()
    } else {
        Transform::from_scale(scale, scale)
    };
    resvg::render(tree, transform, &mut pixmap.as_mut());

    let src = pixmap.data();
    let mut rgb = Vec::with_capacity((width as usize) * (height as usize) * 3);
    for px in src.as_chunks::<4>().0 {
        let a = px[3] as u32;
        if a == 255 {
            rgb.push(px[0]);
            rgb.push(px[1]);
            rgb.push(px[2]);
        } else if a == 0 {
            rgb.push(ASM_SILVER_R);
            rgb.push(ASM_SILVER_G);
            rgb.push(ASM_SILVER_B);
        } else {
            // Premultiplied alpha composite over #C0C0C0
            let inv_a = 255 - a;
            let r = (px[0] as u32) + ((ASM_SILVER_R as u32 * inv_a + 127) / 255);
            let g = (px[1] as u32) + ((ASM_SILVER_G as u32 * inv_a + 127) / 255);
            let b = (px[2] as u32) + ((ASM_SILVER_B as u32 * inv_a + 127) / 255);
            rgb.push(r.min(255) as u8);
            rgb.push(g.min(255) as u8);
            rgb.push(b.min(255) as u8);
        }
    }
    Ok(rgb)
}

/// Encodes an RGB8 pixel buffer as a lossless PNG with `Compression::Best` and adaptive filtering.
fn encode_rgb8_to_png(rgb: &[u8], w: u32, h: u32) -> Result<Vec<u8>, ExportError> {
    let mut out = Vec::with_capacity(rgb.len() / 8);
    {
        let mut encoder = png::Encoder::new(&mut out, w, h);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Best);
        encoder.set_adaptive_filter(png::AdaptiveFilterType::Adaptive);
        let mut writer = encoder
            .write_header()
            .map_err(|e| ExportError::PngEncode(e.to_string()))?;
        writer
            .write_image_data(rgb)
            .map_err(|e| ExportError::PngEncode(e.to_string()))?;
    }
    Ok(out)
}

/// Encodes an RGB8 pixel buffer as a high-quality baseline JPEG for AVEVA PI Vision backgrounds.
fn encode_rgb8_to_jpg(rgb: &[u8], w: u32, h: u32, quality: u8) -> Result<Vec<u8>, ExportError> {
    let mut out = Vec::with_capacity(rgb.len() / 12);
    let mut encoder = JpegEncoder::new_with_quality(&mut out, quality);
    encoder
        .encode(rgb, w, h, ExtendedColorType::Rgb8)
        .map_err(|e| ExportError::JpegEncode(e.to_string()))?;
    Ok(out)
}

/// Rasterizes the 4K SVG directly to `3840 × 2160` lossless RGB8 PNG bytes over `#C0C0C0`.
pub fn rasterize_4k_png(tree: &usvg::Tree) -> Result<Vec<u8>, ExportError> {
    let rgb = render_tree_to_rgb8(tree, PNG_4K_WIDTH, PNG_4K_HEIGHT, 1.0)?;
    encode_rgb8_to_png(&rgb, PNG_4K_WIDTH, PNG_4K_HEIGHT)
}

/// Rasterizes the 4K SVG directly to `3840 × 2160` high-quality RGB8 JPG bytes over `#C0C0C0`.
pub fn rasterize_4k_jpg(tree: &usvg::Tree) -> Result<Vec<u8>, ExportError> {
    let rgb = render_tree_to_rgb8(tree, PNG_4K_WIDTH, PNG_4K_HEIGHT, 1.0)?;
    encode_rgb8_to_jpg(&rgb, PNG_4K_WIDTH, PNG_4K_HEIGHT, DEFAULT_JPG_QUALITY)
}

/// Rasterizes the 4K SVG to `3072 × 1806` lossless RGB8 PNG bytes preserving exact `16:9` aspect
/// (`0.8` uniform scale → `3072 × 1728` anchored at `(0, 0)` with `78 px` bottom `#C0C0C0` margin).
pub fn rasterize_pivision_3072_png(tree: &usvg::Tree) -> Result<Vec<u8>, ExportError> {
    let scale = (PNG_PIVISION_WIDTH as f32) / (PNG_4K_WIDTH as f32); // exact 0.8
    let rgb = render_tree_to_rgb8(tree, PNG_PIVISION_WIDTH, PNG_PIVISION_HEIGHT, scale)?;
    encode_rgb8_to_png(&rgb, PNG_PIVISION_WIDTH, PNG_PIVISION_HEIGHT)
}

/// Rasterizes the 4K SVG to `3072 × 1806` high-quality RGB8 JPG bytes preserving exact `16:9` aspect
/// (`0.8` uniform scale → `3072 × 1728` anchored at `(0, 0)` with `78 px` bottom `#C0C0C0` margin).
pub fn rasterize_pivision_3072_jpg(tree: &usvg::Tree) -> Result<Vec<u8>, ExportError> {
    let scale = (PNG_PIVISION_WIDTH as f32) / (PNG_4K_WIDTH as f32); // exact 0.8
    let rgb = render_tree_to_rgb8(tree, PNG_PIVISION_WIDTH, PNG_PIVISION_HEIGHT, scale)?;
    encode_rgb8_to_jpg(
        &rgb,
        PNG_PIVISION_WIDTH,
        PNG_PIVISION_HEIGHT,
        DEFAULT_JPG_QUALITY,
    )
}

/// Sanitizes a document/equipment stem for cross-platform Windows 11 & Linux filenames.
pub fn sanitize_stem(raw: &str) -> String {
    let mut s: String = raw
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    while s.contains("__") {
        s = s.replace("__", "_");
    }
    let s = s.trim_matches('_').to_string();
    if s.is_empty() {
        "PID2HMI_Screen".to_string()
    } else {
        s
    }
}

/// Writes `bytes` to `path` atomically: data goes to a uniquely named temporary file in the SAME
/// directory, is flushed and `fsync`ed, then renamed over the target. On any failure the temporary
/// file is removed and a pre-existing target is left untouched (never partially overwritten).
pub fn write_file_atomic(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);

    let dir = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => std::path::PathBuf::from("."),
    };
    let file_name = path
        .file_name()
        .ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::InvalidInput, "path has no file name")
        })?
        .to_string_lossy()
        .to_string();
    let tmp = dir.join(format!(
        ".{file_name}.{}.{}.tmp",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));

    let result = (|| {
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

/// Executes full Stage 6: renders 4K and 3072×1806 surfaces once each, encodes lossless PNGs and
/// high-quality JPGs, serializes the overlay JSON, and packages all 6 AVEVA PI Vision artifacts
/// into a `.zip` archive in memory (`Deflated(9)` for SVG/JSON, `Stored` for PNG/JPG).
pub fn export_all_artifacts(
    stem_raw: &str,
    svg: &str,
    manifest: &OverlayManifest,
) -> Result<ExportBundle, ExportError> {
    let stem = sanitize_stem(stem_raw);
    let tree = parse_svg_tree(svg)?;

    let rgb_4k = render_tree_to_rgb8(&tree, PNG_4K_WIDTH, PNG_4K_HEIGHT, 1.0)?;
    let png_4k_bytes = encode_rgb8_to_png(&rgb_4k, PNG_4K_WIDTH, PNG_4K_HEIGHT)?;
    let jpg_4k_bytes =
        encode_rgb8_to_jpg(&rgb_4k, PNG_4K_WIDTH, PNG_4K_HEIGHT, DEFAULT_JPG_QUALITY)?;
    drop(rgb_4k);

    let pv_scale = (PNG_PIVISION_WIDTH as f32) / (PNG_4K_WIDTH as f32);
    let rgb_pv = render_tree_to_rgb8(&tree, PNG_PIVISION_WIDTH, PNG_PIVISION_HEIGHT, pv_scale)?;
    let png_pivision_bytes = encode_rgb8_to_png(&rgb_pv, PNG_PIVISION_WIDTH, PNG_PIVISION_HEIGHT)?;
    let jpg_pivision_bytes = encode_rgb8_to_jpg(
        &rgb_pv,
        PNG_PIVISION_WIDTH,
        PNG_PIVISION_HEIGHT,
        DEFAULT_JPG_QUALITY,
    )?;
    drop(rgb_pv);

    let overlay_json_bytes =
        serde_json::to_vec_pretty(manifest).map_err(|e| ExportError::JsonEncode(e.to_string()))?;
    let svg_bytes = svg.as_bytes().to_vec();

    let svg_filename = format!("{stem}_Experion_4K.svg");
    let png_4k_filename = format!("{stem}_Experion_4K.png");
    let png_pivision_filename = format!("{stem}_Experion_3072x1806.png");
    let jpg_4k_filename = format!("{stem}_Experion_4K.jpg");
    let jpg_pivision_filename = format!("{stem}_Experion_3072x1806.jpg");
    let overlay_filename = format!("{stem}_overlay_map.json");
    let zip_filename = format!("{stem}_Experion_PIVision_Bundle.zip");

    let mut zip_buf = Cursor::new(Vec::with_capacity(
        svg_bytes.len()
            + png_4k_bytes.len()
            + png_pivision_bytes.len()
            + jpg_4k_bytes.len()
            + jpg_pivision_bytes.len()
            + overlay_json_bytes.len(),
    ));
    {
        let mut zip = ZipWriter::new(&mut zip_buf);
        let text_opts = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .compression_level(Some(9));
        let raster_opts =
            SimpleFileOptions::default().compression_method(CompressionMethod::Stored);

        for (name, bytes, opts) in [
            (&svg_filename, &svg_bytes, text_opts),
            (&png_4k_filename, &png_4k_bytes, raster_opts),
            (&png_pivision_filename, &png_pivision_bytes, raster_opts),
            (&jpg_4k_filename, &jpg_4k_bytes, raster_opts),
            (&jpg_pivision_filename, &jpg_pivision_bytes, raster_opts),
            (&overlay_filename, &overlay_json_bytes, text_opts),
        ] {
            zip.start_file(name, opts)
                .map_err(|e| ExportError::ZipPack(e.to_string()))?;
            zip.write_all(bytes)
                .map_err(|e| ExportError::ZipPack(e.to_string()))?;
        }
        zip.finish()
            .map_err(|e| ExportError::ZipPack(e.to_string()))?;
    }

    Ok(ExportBundle {
        stem,
        svg_filename,
        svg_bytes,
        png_4k_filename,
        png_4k_bytes,
        png_pivision_filename,
        png_pivision_bytes,
        jpg_4k_filename,
        jpg_4k_bytes,
        jpg_pivision_filename,
        jpg_pivision_bytes,
        overlay_filename,
        overlay_json_bytes,
        zip_filename,
        zip_bytes: zip_buf.into_inner(),
    })
}
