//! Extração vetorial nativa de PDF em Rust puro via `pdf_oxide 0.3.78` (MIT OR Apache-2.0).
//!
//! Sem dependência externa de Poppler (`pdftotext`) no PATH. Extrai spans de texto e
//! anotações CAD SHX (`/Annots`, incluindo UTF-16BE do AutoCAD `PDFSHX=1`) com bounding
//! boxes, reconstrói palavras fragmentadas, associa bolhas ISA-5.1 divididas (verticais,
//! horizontais, 3 linhas e rotacionadas 90°/270°), contabiliza caminhos vetoriais
//! (`extract_paths`), classifica páginas escaneadas (`classify_page`) e detecta PDFs
//! totalmente ou parcialmente traçados em curvas SHX (híbridos) para sinalizar OCR.

use crate::domain::{Instrument, Project};
use pdf_oxide::extractors::auto::PageKind;
use pdf_oxide::object::Object;
use pdf_oxide::PdfDocument;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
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

/// Limiar mínimo de caminhos vetoriais curtos para sinalizar PDF híbrido
/// (títulos em fonte TrueType + textos de instrumentos em fonte CAD SHX traçada).
pub const HYBRID_OUTLINED_PATH_THRESHOLD: usize = 2_500;

/// Razão mínima `short_paths / word_count` para caracterizar PDF híbrido com texto SHX traçado.
const HYBRID_SHORT_PATHS_PER_WORD: usize = 25;

/// Abreviações comuns de tubulação, notas e carimbo de P&ID que NÃO são tags de instrumentos ISA-5.1.
const NON_INSTRUMENT_ABBREVS: &[&str] = &[
    "TO", "IN", "IS", "AT", "AS", "BY", "IF", "OR", "OF", "ON", "NO", "NC", "UP", "HI", "LO", "TP",
    "LP", "HP", "MP", "RF", "BW", "SW", "WN", "SO", "BL", "FL", "SS", "CS", "VC", "DN", "NB", "PN",
    "CL", "ID", "OD", "JB", "TB", "IO", "AC", "DC", "HZ", "KW", "MW", "KG", "MM", "CM", "API",
    "PSI", "BAR", "TYP", "REF", "REV", "STD", "SCH", "NPS", "ESD", "PSD", "DCS", "PLC", "SIS",
    "HMI", "UCP", "MCC", "FGS", "BMS", "UPS", "RPM", "BPD", "GPM", "LPH", "MIN", "MAX", "QTY",
    "REQ", "AUX", "EXT", "INT", "SYS", "VNT", "DRN", "STM", "WTR", "AIR", "NIT", "PIG", "GAS",
    "OIL", "MOD", "DWG", "FIG", "TAB", "SEC", "POS", "TAG", "END", "ALL", "ANY", "FOR", "NOT",
    "AND", "THE", "PER", "VIA", "OUT", "SET", "RUN", "OFF", "USE", "SEE", "NEW", "OLD", "NOM",
    "CAP", "MAT", "CSO", "CSC", "VFD", "VSD", "DOL", "LCP", "RTJ", "NPT", "FLG", "PSIG", "BARG",
    "DEGC", "DEGF", "SCFM", "ACFM", "ANSI", "ASME", "ISO", "NOTE", "SPEC", "LINE", "PIPE", "SKID",
    "PUMP", "TANK", "VENT", "FROM", "AREA", "UNIT", "SIZE", "FLOW", "TEMP", "HIGH", "OPEN", "TRIP",
    "STOP", "LINK", "PART", "TYPE", "DATA", "MAIN", "SEAL", "LUBE", "FIRE", "FUEL", "HOLD", "DONE",
    "AUTO", "HAND", "CLASS", "STAGE", "TRAIN", "MODEC",
];

/// Prefixos industriais amplamente usados em P&IDs (ISA-5.1 + segurança/válvulas/especialidades),
/// incluindo códigos com letras de escolha do usuário que aparecem em projetos offshore/FPSO.
const KNOWN_INDUSTRIAL_PREFIXES: &[&str] = &[
    // Vazão (Flow)
    "FT", "FIT", "FI", "FIC", "FG", "FE", "FS", "FSH", "FSL", "FSHH", "FSLL", "FA", "FAH", "FAL",
    "FAHH", "FALL", "FR", "FY", "FK", "FQ", "FQI", "FQT", "FQIT", "FQIC", "FDT", "FDIT", "FDI",
    "FDIC", "FV", "FCV", "FDCV", "FO", // Pressão (Pressure)
    "PT", "PIT", "PI", "PIC", "PG", "PE", "PS", "PSH", "PSL", "PSHH", "PSLL", "PA", "PAH", "PAL",
    "PAHH", "PALL", "PR", "PY", "PK", "PDT", "PDIT", "PDI", "PDIC", "PDG", "PDS", "PDSH", "PDSL",
    "PDA", "PDAH", "PDAL", "PV", "PCV", "PDCV", "PSV", "PVSV", "PRV", "PSE",
    // Nível (Level)
    "LT", "LIT", "LI", "LIC", "LG", "LE", "LS", "LSH", "LSL", "LSHH", "LSLL", "LA", "LAH", "LAL",
    "LAHH", "LALL", "LR", "LY", "LK", "LDT", "LDIT", "LDI", "LV", "LCV", "LDCV",
    // Temperatura (Temperature)
    "TT", "TIT", "TI", "TIC", "TG", "TE", "TW", "TS", "TSH", "TSL", "TSHH", "TSLL", "TA", "TAH",
    "TAL", "TAHH", "TALL", "TR", "TY", "TK", "TDT", "TDIT", "TDI", "TDIC", "TV", "TCV", "TDCV",
    // Análise / Vibração / Peso / Velocidade / Tempo / Elétrica
    "AT", "AIT", "AI", "AIC", "AE", "AS", "ASH", "ASL", "AA", "AAH", "AAL", "AR", "AY", "VT", "VIT",
    "VI", "VE", "VS", "VSH", "VSL", "VSHH", "VSLL", "VA", "VAH", "VAL", "VAHH", "VALL", "VR", "VY",
    "WT", "WIT", "WI", "WIC", "WE", "WS", "WA", "ST", "SIT", "SI", "SC", "SIC", "SE", "SS", "SSH",
    "SSL", "SA", "SAH", "SAL", "SY", "KT", "KIT", "KI", "KIC", "KS", "KA", "KY", "ET", "EIT", "EI",
    "ES", "EA", "IT", "IIT", "II", "IS", "IA", "JT", "JIT", "JI", "JS", "JA", "YT", "YIT", "YI",
    "YS", "YA", "YC", "YV", "BT", "BIT", "BI", "BS", "BA", "BE",
    // Posição, Multivariável, Não-classificado, Comando Manual
    "ZT", "ZIT", "ZI", "ZS", "ZSO", "ZSC", "ZSH", "ZSL", "ZY", "ZV", "UZ", "UI", "UA", "UY", "UC",
    "UIC", "US", "USH", "USL", "UV", "XT", "XIT", "XI", "XC", "XIC", "XS", "XSH", "XSL", "XA",
    "XAH", "XAL", "XY", "XV", "HS", "HI", "HC", "HIC", "HY", "HA", "HV",
    // Válvulas de bloqueio / segurança / especialidades industriais
    "SDV", "BDV", "ESDV", "ESV", "MOV", "AOV", "SOV", "HOV", "POV", "CV", "RV", "RO", "SPG", "SPS",
    "SPH", "SPX", "SPD", "SPA", "SPB", "SPC", "SPE", "SPF", "SPI", "SPL", "SPM", "SPN", "SPP",
    "SPR", "SPT", "SPV",
    // Variáveis definidas pelo usuário amplamente usadas (densidade, condutividade, umidade)
    "DT", "DIT", "DI", "DIC", "DS", "DA", "GT", "GIT", "GI", "MT", "MIT", "MI",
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

/// Diagnóstico detalhado da extração de texto/vetores de um PDF de P&ID.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PdfDiagnostics {
    pub page_count: usize,
    pub text_words: usize,
    pub annotation_words: usize,
    pub total_paths: usize,
    pub short_paths: usize,
    pub hybrid_outlined_pages: Vec<usize>,
    pub outlined_pages: Vec<usize>,
    pub scanned_pages: Vec<usize>,
}

#[allow(dead_code)]
impl PdfDiagnostics {
    /// Retorna `true` se o PDF possui páginas escaneadas ou com texto CAD SHX traçado em curvas.
    pub fn has_ocr_warning(&self) -> bool {
        !self.hybrid_outlined_pages.is_empty()
            || !self.outlined_pages.is_empty()
            || !self.scanned_pages.is_empty()
    }

    /// Mensagem diagnóstica em português quando parte ou todo o texto do PDF está traçado/escaneado.
    pub fn warning_pt(&self) -> Option<String> {
        if !self.hybrid_outlined_pages.is_empty() {
            return Some(format!(
                "PDF híbrido detectado (pág. {:?}): {} palavras textuais + {} traços vetoriais curtos (fonte CAD SHX convertida em curvas sem camada de texto). Apenas os textos TrueType puderam ser lidos diretamente — para capturar 100% dos instrumentos, exporte o PDF com texto pesquisável (PDFSHX=1 ou TrueType), importe o DXF/DWG original ou use OCR.",
                self.hybrid_outlined_pages,
                self.text_words + self.annotation_words,
                self.short_paths
            ));
        }
        if !self.outlined_pages.is_empty() {
            return Some(format!(
                "PDF com texto traçado em curvas (pág. {:?}): {} traços vetoriais curtos e zero texto extraível. Exporte com texto pesquisável, importe o DXF/DWG ou utilize OCR.",
                self.outlined_pages, self.short_paths
            ));
        }
        if !self.scanned_pages.is_empty() {
            return Some(format!(
                "Página(s) escaneada(s)/imagem {:?} detectada(s). Para extrair todos os tags, utilize o modo OCR ou importe o desenho vetorial.",
                self.scanned_pages
            ));
        }
        None
    }

    /// Mensagem diagnóstica em inglês quando parte ou todo o texto do PDF está traçado/escaneado.
    pub fn warning_en(&self) -> Option<String> {
        if !self.hybrid_outlined_pages.is_empty() {
            return Some(format!(
                "Hybrid CAD PDF detected (page {:?}): {} text words + {} short vector strokes (outlined CAD SHX font without searchable text). Only TrueType labels could be extracted directly — to capture 100% of instruments, export the PDF with searchable text (PDFSHX=1 or TrueType), import the source DXF/DWG, or run OCR.",
                self.hybrid_outlined_pages,
                self.text_words + self.annotation_words,
                self.short_paths
            ));
        }
        if !self.outlined_pages.is_empty() {
            return Some(format!(
                "Outlined vector text PDF detected (page {:?}): {} short vector paths and zero extractable text. Export with searchable text, import DXF/DWG, or use OCR.",
                self.outlined_pages, self.short_paths
            ));
        }
        if !self.scanned_pages.is_empty() {
            return Some(format!(
                "Scanned/image page(s) {:?} detected. Use OCR mode or import the vector drawing to extract all tags.",
                self.scanned_pages
            ));
        }
        None
    }
}

/// Motivo pelo qual uma página PDF requer OCR (total ou parcial).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OcrReason {
    /// Página classificada como escaneada ou mista/imagem pelo classificador nativo `pdf_oxide`.
    ScannedOrImagePage,
    /// Página sem texto extraído, porém com milhares de caminhos vetoriais curtos (texto traçado).
    OutlinedVectorText { short_paths: usize },
    /// Página híbrida: poucos textos TrueType (ex.: títulos de equipamentos) acompanhados de
    /// milhares de caminhos vetoriais curtos (instrumentos em fonte CAD SHX convertida em curvas).
    HybridOutlinedVectorText {
        word_count: usize,
        short_paths: usize,
    },
}

/// Palavra normalizada em coordenadas topo-esquerda (`pt`, eixo Y para baixo).
#[derive(Debug, Clone)]
pub struct Word {
    pub text: String,
    pub b: [f64; 4],
}

impl Word {
    fn w(&self) -> f64 {
        (self.b[2] - self.b[0]).max(0.0)
    }

    fn h(&self) -> f64 {
        (self.b[3] - self.b[1]).max(0.0)
    }

    fn cx(&self) -> f64 {
        (self.b[0] + self.b[2]) * 0.5
    }

    fn cy(&self) -> f64 {
        (self.b[1] + self.b[3]) * 0.5
    }

    fn is_vertical(&self) -> bool {
        self.h() > self.w() * 1.45 && self.text.chars().count() >= 2
    }
}

/// Dados extraídos de uma única página PDF antes da associação espacial de tags.
#[derive(Debug, Clone)]
pub struct ExtractedPage {
    pub width: f64,
    pub height: f64,
    pub words: Vec<Word>,
    pub annotation_words: usize,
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

/// Determina se uma página possui texto traçado em contornos vetoriais (total ou híbrido).
pub fn detect_outlined_text(word_count: usize, short_paths: usize) -> Option<OcrReason> {
    if word_count == 0 && short_paths >= OUTLINED_TEXT_PATH_THRESHOLD {
        Some(OcrReason::OutlinedVectorText { short_paths })
    } else if word_count > 0
        && short_paths >= HYBRID_OUTLINED_PATH_THRESHOLD
        && short_paths >= word_count.saturating_mul(HYBRID_SHORT_PATHS_PER_WORD)
    {
        Some(OcrReason::HybridOutlinedVectorText {
            word_count,
            short_paths,
        })
    } else {
        None
    }
}

fn strip_wrapper_punct(s: &str) -> &str {
    s.trim().trim_matches(|c: char| {
        matches!(
            c,
            '(' | ')' | '[' | ']' | '{' | '}' | ',' | '.' | ';' | ':' | '"' | '\''
        )
    })
}

fn canonical(s: &str) -> Option<String> {
    pid_isa::parse_tag(s).ok().map(|t| t.full_code())
}

fn all_same_char(s: &str) -> bool {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    chars.all(|c| c == first)
}

/// Verifica se um token de letras simples (`2..=5` maiúsculas) é um prefixo válido de bolha ISA-5.1
/// ou código industrial de instrumentação/válvula.
pub fn is_valid_single_prefix(part: &str) -> bool {
    if !(2..=5).contains(&part.len()) || !part.bytes().all(|b| b.is_ascii_uppercase()) {
        return false;
    }
    if NON_INSTRUMENT_ABBREVS.contains(&part) {
        return false;
    }
    if part.len() >= 3 && all_same_char(part) {
        return false;
    }
    if KNOWN_INDUSTRIAL_PREFIXES.contains(&part) {
        return true;
    }
    let Ok(probe) = pid_isa::parse_tag(&format!("{part}-101")) else {
        return false;
    };
    pid_isa::check_tag(&probe).warnings.is_empty()
}

/// Verifica se um token (simples como `PSV`/`XS`/`ZSO` ou composto como `LG/LIT`) é prefixo de bolha.
pub fn is_valid_bubble_prefix(token: &str) -> bool {
    let cleaned = strip_wrapper_punct(token);
    if cleaned.is_empty() {
        return false;
    }
    let parts: Vec<&str> = cleaned.split('/').collect();
    if parts.is_empty() || parts.len() > 3 {
        return false;
    }
    parts.into_iter().all(is_valid_single_prefix)
}

/// Verifica se o sufixo é um identificador numérico padrão de malha/área (3+ dígitos iniciais,
/// ex.: `3326-41`, `2482-01A`, `2410C-15`, `2514-049B`, `2420C-01P`, `2430C`).
fn numeric(s: &str) -> bool {
    let s = strip_wrapper_punct(s);
    s.len() <= 32
        && s.bytes().take_while(|b| b.is_ascii_digit()).count() >= 3
        && canonical(&format!("PIT-{s}")).is_some()
}

/// Verifica se o sufixo é um identificador numérico curto de bolha (2+ dígitos iniciais,
/// ex.: `01`, `12`, `01A`, `15-01`). Usado apenas quando alinhado diretamente abaixo de um prefixo.
fn numeric_bubble(s: &str) -> bool {
    let s = strip_wrapper_punct(s);
    s.len() <= 32
        && s.bytes().take_while(|b| b.is_ascii_digit()).count() >= 2
        && canonical(&format!("PIT-{s}")).is_some()
}

/// Verifica se o token parece ser a parte de sequência de uma bolha em 3 linhas
/// (ex.: `PSV` / `2482` / `01A` ou `PIT` / `3326` / `-41`).
fn is_third_line_sequence(s: &str) -> bool {
    let s = strip_wrapper_punct(s).trim_start_matches('-');
    !s.is_empty()
        && s.len() <= 8
        && s.bytes().next().is_some_and(|b| b.is_ascii_digit())
        && s.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// Verifica se um token parece ser um prefixo de código de linha de tubulação (`3326-002`, `01-IA-410`).
fn looks_like_line_number(s: &str) -> bool {
    let cleaned = strip_wrapper_punct(s);
    let mut parts = cleaned.split('-');
    let Some(first) = parts.next() else {
        return false;
    };
    let Some(second) = parts.next() else {
        return false;
    };
    !first.is_empty()
        && first.bytes().all(|b| b.is_ascii_digit())
        && !second.is_empty()
        && second.bytes().all(|b| b.is_ascii_digit())
}

fn whole_word_tag(raw: &str) -> Option<(String, bool)> {
    let cleaned = strip_wrapper_punct(raw);
    if cleaned.is_empty() {
        return None;
    }
    let normalized = pid_isa::normalize_tag_text(cleaned);
    if !normalized.contains('-') {
        return None;
    }
    // Tag composta em palavra única (`LG/LIT-3326-17`)
    if let Some((prefix, suffix)) = normalized.split_once('-') {
        if prefix.contains('/') && is_valid_bubble_prefix(prefix) && numeric(suffix) {
            return Some((format!("{prefix}-{suffix}"), true));
        }
    }
    let parsed = pid_isa::parse_tag(cleaned).ok()?;
    let letters = parsed.function_letters();
    if NON_INSTRUMENT_ABBREVS.contains(&letters.as_str()) {
        return None;
    }
    Some((parsed.full_code(), false))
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

/// Decodifica strings PDF (`/Contents`) com suporte a UTF-16BE (`\xFE\xFF`), UTF-16LE (`\xFF\xFE`)
/// e UTF-8 / PDFDocEncoding — essencial para comentários `AutoCAD SHX Text`.
fn decode_pdf_string_bytes(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xFE, 0xFF]) && bytes.len() >= 4 {
        let units: Vec<u16> = bytes[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&c| u16::from_be_bytes(c))
            .collect();
        return char::decode_utf16(units)
            .map(|r| r.unwrap_or('\u{FFFD}'))
            .collect::<String>();
    }
    if bytes.starts_with(&[0xFF, 0xFE]) && bytes.len() >= 4 {
        let units: Vec<u16> = bytes[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&c| u16::from_le_bytes(c))
            .collect();
        return char::decode_utf16(units)
            .map(|r| r.unwrap_or('\u{FFFD}'))
            .collect::<String>();
    }
    String::from_utf8_lossy(bytes).replace('\0', "")
}

/// Mapeia um retângulo `[x0, y0, x1, y1]` em espaço PDF Y-up (já subtraído da origem do MediaBox)
/// para coordenadas de tela topo-esquerda (Y-down), respeitando `/Rotate` da página.
fn pdf_rect_to_top_left(
    rect: [f64; 4],
    media_origin: (f64, f64),
    raw_size: (f64, f64),
    rotation: i32,
) -> ([f64; 4], (f64, f64)) {
    let (raw_w, raw_h) = raw_size;
    let rx0 = rect[0].min(rect[2]) - media_origin.0;
    let rx1 = rect[0].max(rect[2]) - media_origin.0;
    let ry0 = rect[1].min(rect[3]) - media_origin.1;
    let ry1 = rect[1].max(rect[3]) - media_origin.1;

    let map_pt = |x: f64, y: f64| -> (f64, f64) {
        match rotation {
            90 => (y, raw_w - x),
            180 => (raw_w - x, raw_h - y),
            270 => (raw_h - y, x),
            _ => (x, y),
        }
    };

    let (disp_w, disp_h) = if rotation == 90 || rotation == 270 {
        (raw_h, raw_w)
    } else {
        (raw_w, raw_h)
    };

    let corners = [
        map_pt(rx0, ry0),
        map_pt(rx0, ry1),
        map_pt(rx1, ry0),
        map_pt(rx1, ry1),
    ];
    let min_x = corners
        .iter()
        .map(|p| p.0)
        .fold(f64::INFINITY, f64::min)
        .clamp(0.0, disp_w);
    let max_x = corners
        .iter()
        .map(|p| p.0)
        .fold(f64::NEG_INFINITY, f64::max)
        .clamp(min_x, disp_w);
    let min_y_up = corners.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    let max_y_up = corners
        .iter()
        .map(|p| p.1)
        .fold(f64::NEG_INFINITY, f64::max);

    let y_top = (disp_h - max_y_up).clamp(0.0, disp_h);
    let y_bot = (disp_h - min_y_up).clamp(y_top, disp_h);
    ([min_x, y_top, max_x, y_bot], (disp_w, disp_h))
}

/// Extrai palavras a partir das anotações PDF da página (ex.: comentários `AutoCAD SHX Text`
/// gerados por `PDFSHX=1`, `FreeText`, `Text`, etc.), preservando posição e múltiplas linhas.
fn annotations_to_words(
    annots: &[pdf_oxide::annotations::Annotation],
    media_origin: (f64, f64),
    raw_size: (f64, f64),
    rotation: i32,
) -> Vec<Word> {
    let mut words = Vec::new();
    for annot in annots {
        let Some(rect) = annot.rect else {
            continue;
        };
        if !rect.iter().all(|v| v.is_finite()) {
            continue;
        }
        let raw_text = annot
            .raw_dict
            .as_ref()
            .and_then(|d| d.get("Contents"))
            .and_then(|obj| match obj {
                Object::String(bytes) => Some(decode_pdf_string_bytes(bytes)),
                _ => None,
            })
            .or_else(|| annot.contents.clone());
        let Some(text) = raw_text else {
            continue;
        };
        let trimmed = text.trim();
        if trimmed.is_empty()
            || trimmed.starts_with("http://")
            || trimmed.starts_with("https://")
            || trimmed.starts_with("mailto:")
        {
            continue;
        }

        let ([x0, y0, x1, y1], (disp_w, disp_h)) =
            pdf_rect_to_top_left(rect, media_origin, raw_size, rotation);
        let lines: Vec<&str> = trimmed
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect();
        if lines.is_empty() {
            continue;
        }

        let box_h = (y1 - y0).max(lines.len() as f64 * 6.0);
        let line_h = (box_h / lines.len() as f64).max(4.0);
        let box_w = x1 - x0;

        for (li, line) in lines.iter().enumerate() {
            let ly0 = (y0 + li as f64 * line_h).min(disp_h);
            let ly1 = (ly0 + line_h).min(disp_h);
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.is_empty() {
                continue;
            }
            let total_chars = line.chars().count().max(1) as f64;
            let eff_w = if box_w > 1.0 {
                box_w
            } else {
                (total_chars * line_h * 0.55).min((disp_w - x0).max(4.0))
            };
            if parts.len() == 1 {
                words.push(Word {
                    text: parts[0].to_string(),
                    b: [x0, ly0, (x0 + eff_w).min(disp_w), ly1],
                });
                continue;
            }
            let mut cursor_chars = 0usize;
            for token in parts {
                let token_chars = token.chars().count();
                let start_frac = cursor_chars as f64 / total_chars;
                let end_frac = ((cursor_chars + token_chars) as f64 / total_chars).min(1.0);
                let tx0 = (x0 + eff_w * start_frac).min(disp_w);
                let tx1 = (x0 + eff_w * end_frac).max(tx0 + 1.0).min(disp_w);
                words.push(Word {
                    text: token.to_string(),
                    b: [tx0, ly0, tx1, ly1],
                });
                cursor_chars += token_chars + 1;
            }
        }
    }
    words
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

/// Mescla fragmentos horizontais contíguos na mesma linha base (muito comum em PDFs CAD que
/// emitem `"P"`, `"I"`, `"C"`, `"-"`, `"2430C"` ou `"2482"`, `"-"`, `"01A"` como spans separados).
fn merge_fragmented_words(words: Vec<Word>) -> Vec<Word> {
    if words.len() <= 1 {
        return words;
    }

    // Separa palavras verticais (rotacionadas 90°/270°) para não corromper sua geometria.
    let mut horizontal: Vec<Word> = Vec::with_capacity(words.len());
    let mut vertical: Vec<Word> = Vec::new();
    for w in words {
        if w.is_vertical() {
            vertical.push(w);
        } else {
            horizontal.push(w);
        }
    }

    horizontal.sort_by(|a, b| {
        a.cy()
            .partial_cmp(&b.cy())
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| {
                a.b[0]
                    .partial_cmp(&b.b[0])
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
    });

    // Agrupa em linhas base aproximadas por `cy` e ordena cada linha por `x0`.
    let mut rows: Vec<Vec<Word>> = Vec::new();
    for w in horizontal {
        let same_row = rows.last().is_some_and(|last_row| {
            let ref_w = &last_row[0];
            let min_h = ref_w.h().min(w.h()).max(1.0);
            (w.cy() - ref_w.cy()).abs() <= 0.35 * min_h
        });
        if same_row {
            if let Some(last_row) = rows.last_mut() {
                last_row.push(w);
            }
        } else {
            rows.push(vec![w]);
        }
    }

    let mut merged: Vec<Word> = Vec::with_capacity(rows.len() * 2 + vertical.len());
    for mut row in rows {
        row.sort_by(|a, b| {
            a.b[0]
                .partial_cmp(&b.b[0])
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        for w in row {
            if let Some(prev) = merged.last_mut() {
                let min_h = prev.h().min(w.h()).max(1.0);
                let max_h = prev.h().max(w.h()).max(1.0);
                let same_line = (prev.cy() - w.cy()).abs() <= 0.35 * min_h
                    && max_h <= min_h * 1.55
                    && prev.text.len() + w.text.len() <= 64;
                let gap = w.b[0] - prev.b[2];
                let joiner_punct = prev.text.ends_with('-')
                    || w.text.starts_with('-')
                    || prev.text.ends_with('/')
                    || w.text.starts_with('/');
                let max_gap = if joiner_punct {
                    0.45 * min_h
                } else {
                    0.22 * min_h
                };
                if same_line && gap >= -0.35 * min_h && gap <= max_gap {
                    prev.text.push_str(&w.text);
                    prev.b = [
                        prev.b[0].min(w.b[0]),
                        prev.b[1].min(w.b[1]),
                        prev.b[2].max(w.b[2]),
                        prev.b[3].max(w.b[3]),
                    ];
                    continue;
                }
            }
            merged.push(w);
        }
    }

    merged.extend(vertical);
    merged
}

/// Remove anotações duplicadas caso o PDF contenha o mesmo texto em spans e em `/Annots`.
fn append_unique_annotation_words(span_words: &mut Vec<Word>, annot_words: Vec<Word>) -> usize {
    let mut added = 0usize;
    for aw in annot_words {
        let dup = span_words.iter().any(|sw| {
            sw.text == aw.text
                && (sw.cx() - aw.cx()).abs() <= 3.0
                && (sw.cy() - aw.cy()).abs() <= 3.0
        });
        if !dup {
            span_words.push(aw);
            added += 1;
        }
    }
    added
}

/// Processa páginas já extraídas (texto + anotações SHX + estatísticas vetoriais) e monta o
/// `Project` juntamente com o diagnóstico detalhado da extração.
pub fn extract_project_from_pages_with_diagnostics(
    name: &str,
    pages: Vec<ExtractedPage>,
) -> Result<(Project, PdfDiagnostics), String> {
    if pages.is_empty() || pages.len() > MAX_PAGES {
        return Err(format!(
            "PDF: expected 1–{MAX_PAGES} pages / esperado 1–{MAX_PAGES} páginas"
        ));
    }
    let mut p = Project {
        name: name.into(),
        instruments: vec![],
    };
    let mut diag = PdfDiagnostics {
        page_count: pages.len(),
        ..Default::default()
    };
    let mut seen = HashMap::new();
    let mut total_words = 0usize;

    for (page_no, page) in pages.into_iter().enumerate() {
        let page_idx_1 = page_no + 1;
        let size = [page.width, page.height];
        if !size[0].is_finite() || !size[1].is_finite() || size[0] <= 0.0 || size[1] <= 0.0 {
            return Err("PDF: invalid page size / tamanho de página inválido".into());
        }
        diag.total_paths += page.total_paths;
        diag.short_paths += page.short_paths;
        diag.annotation_words += page.annotation_words;
        diag.text_words += page.words.len().saturating_sub(page.annotation_words);

        match page.ocr_reason {
            Some(OcrReason::OutlinedVectorText { .. }) => {
                diag.outlined_pages.push(page_idx_1);
            }
            Some(OcrReason::HybridOutlinedVectorText { .. }) => {
                diag.hybrid_outlined_pages.push(page_idx_1);
            }
            Some(OcrReason::ScannedOrImagePage) => {
                diag.scanned_pages.push(page_idx_1);
            }
            None => {}
        }

        total_words += page.words.len();
        if total_words > MAX_WORDS_PER_DOC {
            return Err(format!("PDF: maximum {MAX_WORDS_PER_DOC} words exceeded"));
        }

        let words = merge_fragmented_words(page.words);
        let mut used_words: HashSet<usize> = HashSet::new();

        // Passo 1: Tags completas em palavra única (incluindo pontuação externa e compostas com `/`).
        for (i, w) in words.iter().enumerate() {
            if let Some((tag, compound)) = whole_word_tag(&w.text) {
                emit(
                    &mut p,
                    &mut seen,
                    tag,
                    PdfSource {
                        page: page_idx_1,
                        bbox: w.b,
                        page_size: size,
                        coordinates: "pt; origin=top-left; y=down; pdf_oxide native".into(),
                        raw_text: w.text.clone(),
                        method: if compound {
                            "whole_word_compound"
                        } else {
                            "whole_word"
                        }
                        .into(),
                    },
                )?;
                used_words.insert(i);
            }
        }

        // Passo 2: Tags horizontais separadas por espaço na mesma linha (ex.: `PSV 2482-01A`, `LG/LIT 3326-17`).
        for (i, w) in words.iter().enumerate() {
            if used_words.contains(&i) || w.is_vertical() || !is_valid_bubble_prefix(&w.text) {
                continue;
            }
            let h = w.h();
            if h <= 0.0 {
                continue;
            }
            // Rejeita se precedido imediatamente na mesma linha por código de linha (`3326-002 VC1`).
            let preceded_by_line = words.iter().enumerate().any(|(k, prev)| {
                k != i
                    && !prev.is_vertical()
                    && (prev.cy() - w.cy()).abs() <= 0.45 * h
                    && w.b[0] - prev.b[2] >= -0.2 * h
                    && w.b[0] - prev.b[2] <= 2.0 * h
                    && looks_like_line_number(&prev.text)
            });
            if preceded_by_line {
                continue;
            }

            let best_right = words
                .iter()
                .enumerate()
                .filter(|&(j, n)| {
                    j != i
                        && !used_words.contains(&j)
                        && !n.is_vertical()
                        && numeric(&n.text)
                        && (n.cy() - w.cy()).abs() <= 0.45 * h
                        && n.b[0] - w.b[2] > 0.0
                        && n.b[0] - w.b[2] <= 2.0 * h
                        && n.h() >= 0.55 * h
                        && n.h() <= 1.75 * h
                })
                .min_by(|(_, a), (_, b)| {
                    (a.b[0] - w.b[2])
                        .partial_cmp(&(b.b[0] - w.b[2]))
                        .unwrap_or(std::cmp::Ordering::Equal)
                });

            if let Some((j, n)) = best_right {
                // Confere que não há outra palavra intermediária entre `w` e `n`.
                let has_between = words.iter().enumerate().any(|(k, mid)| {
                    k != i
                        && k != j
                        && !mid.is_vertical()
                        && (mid.cy() - w.cy()).abs() <= 0.45 * h
                        && mid.b[0] >= w.b[2] - 0.1 * h
                        && mid.b[2] <= n.b[0] + 0.1 * h
                });
                if has_between {
                    continue;
                }
                let prefix = strip_wrapper_punct(&w.text);
                let num = strip_wrapper_punct(&n.text);
                let compound = prefix.contains('/');
                let joined = format!("{prefix}-{num}");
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
                        page: page_idx_1,
                        bbox: [
                            w.b[0].min(n.b[0]),
                            w.b[1].min(n.b[1]),
                            w.b[2].max(n.b[2]),
                            w.b[3].max(n.b[3]),
                        ],
                        page_size: size,
                        coordinates: "pt; origin=top-left; y=down; pdf_oxide native".into(),
                        raw_text: format!("{prefix} {num}"),
                        method: if compound {
                            "horizontal_compound_unresolved"
                        } else {
                            "horizontal_pair"
                        }
                        .into(),
                    },
                )?;
                used_words.insert(i);
                used_words.insert(j);
            }
        }

        // Passo 3: Associação espacial de bolhas divididas (vertical 2 ou 3 linhas + rotacionada 90°/270°).
        let numbers: Vec<usize> = words
            .iter()
            .enumerate()
            .filter(|&(idx, w)| !used_words.contains(&idx) && numeric_bubble(&w.text))
            .map(|(idx, _)| idx)
            .collect();
        if numbers.len() > 10_000 {
            return Err("PDF: too many numeric IDs on one page".into());
        }

        type BubbleProposal = (usize, f64, bool);
        let mut proposals: HashMap<usize, Vec<BubbleProposal>> = HashMap::new();
        for (i, w) in words.iter().enumerate() {
            if used_words.contains(&i) || !is_valid_bubble_prefix(&w.text) {
                continue;
            }
            let rotated = w.is_vertical();
            let scale = if rotated { w.w() } else { w.h() };
            if scale <= 0.0 {
                continue;
            }

            let mut candidates: Vec<(usize, f64)> = Vec::new();
            for &j in &numbers {
                if j == i {
                    continue;
                }
                let n = &words[j];
                if n.is_vertical() != rotated {
                    continue;
                }
                let is_long_num = numeric(&n.text);
                if rotated {
                    let dx = (n.cx() - w.cx()).abs();
                    let dy = (n.cy() - w.cy()).abs();
                    let max_dy = (1.6 * scale).max((w.h() + n.h()) * 0.55);
                    if dx >= 0.45 * scale
                        && dx <= 3.4 * scale
                        && dy <= max_dy
                        && n.w() >= 0.45 * scale
                        && n.w() <= 2.2 * scale
                    {
                        let dist = ((dy * 1.2).powi(2) + dx.powi(2)).sqrt();
                        candidates.push((j, dist));
                    }
                } else {
                    let dy = n.cy() - w.cy();
                    let dx = (n.cx() - w.cx()).abs();
                    let max_dy = if is_long_num {
                        3.4 * scale
                    } else {
                        2.4 * scale
                    };
                    let max_dx = if is_long_num {
                        (1.6 * scale).max((w.w() + n.w()) * 0.55)
                    } else {
                        1.2 * scale
                    };
                    if dy >= 0.45 * scale
                        && dy <= max_dy
                        && dx <= max_dx
                        && n.h() >= 0.45 * scale
                        && n.h() <= 2.2 * scale
                    {
                        let dist = ((dx * 1.2).powi(2) + dy.powi(2)).sqrt();
                        candidates.push((j, dist));
                    }
                }
            }

            candidates.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));

            // Rejeita se houver empate genuinamente ambíguo entre dois números candidatos.
            if candidates.len() >= 2 && candidates[1].1 <= candidates[0].1 * 1.35 {
                continue;
            }
            if let Some(&(best_j, dist)) = candidates.first() {
                proposals
                    .entry(best_j)
                    .or_default()
                    .push((i, dist, rotated));
            }
        }

        let mut pairs: Vec<(usize, Vec<BubbleProposal>)> = proposals.into_iter().collect();
        pairs.sort_by_key(|(j, _)| *j);
        for (j, mut prefixes) in pairs {
            prefixes.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
            // Rejeita se dois prefixos disputarem o mesmo número com distância equivalente.
            if prefixes.len() >= 2 && prefixes[1].1 <= prefixes[0].1 * 1.35 {
                continue;
            }
            let (pref_i, _, rotated) = prefixes[0];
            let w = &words[pref_i];
            let n = &words[j];
            let prefix = strip_wrapper_punct(&w.text);
            let mut suffix = strip_wrapper_punct(&n.text).to_string();
            let mut merged_bbox = [
                w.b[0].min(n.b[0]),
                w.b[1].min(n.b[1]),
                w.b[2].max(n.b[2]),
                w.b[3].max(n.b[3]),
            ];
            let mut raw_text = format!("{prefix}\n{suffix}");

            // Suporte a bolhas empilhadas em 3 linhas (`PSV` / `2482` / `01A`), quando a linha 2
            // ainda não contém hífen e existe uma 3ª linha de sequência diretamente abaixo dela.
            if !rotated && !suffix.contains('-') {
                let nh = n.h().max(1.0);
                let third = words
                    .iter()
                    .enumerate()
                    .filter(|&(k, t)| {
                        k != pref_i
                            && k != j
                            && !used_words.contains(&k)
                            && !t.is_vertical()
                            && is_third_line_sequence(&t.text)
                            && !is_valid_bubble_prefix(&t.text)
                            && {
                                let dy = t.cy() - n.cy();
                                let dx = (t.cx() - n.cx()).abs();
                                dy >= 0.45 * nh
                                    && dy <= 1.8 * nh
                                    && dx <= (1.0 * nh).max(n.w() * 0.6)
                                    && t.h() >= 0.55 * nh
                                    && t.h() <= 1.6 * nh
                            }
                    })
                    .min_by(|(_, a), (_, b)| {
                        let da = (a.cy() - n.cy()).hypot(a.cx() - n.cx());
                        let db = (b.cy() - n.cy()).hypot(b.cx() - n.cx());
                        da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
                    });
                if let Some((k, t)) = third {
                    let seq = strip_wrapper_punct(&t.text).trim_start_matches('-');
                    let candidate_suffix = format!("{suffix}-{seq}");
                    if canonical(&format!("PIT-{candidate_suffix}")).is_some() {
                        suffix = candidate_suffix;
                        merged_bbox = [
                            merged_bbox[0].min(t.b[0]),
                            merged_bbox[1].min(t.b[1]),
                            merged_bbox[2].max(t.b[2]),
                            merged_bbox[3].max(t.b[3]),
                        ];
                        raw_text.push('\n');
                        raw_text.push_str(strip_wrapper_punct(&t.text));
                        used_words.insert(k);
                    }
                }
            }

            let compound = prefix.contains('/');
            let joined = format!("{prefix}-{suffix}");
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
                    page: page_idx_1,
                    bbox: merged_bbox,
                    page_size: size,
                    coordinates: "pt; origin=top-left; y=down; pdf_oxide native".into(),
                    raw_text,
                    method: if compound {
                        "spatial_compound_unresolved"
                    } else if rotated {
                        "spatial_rotated_candidate"
                    } else {
                        "spatial_candidate"
                    }
                    .into(),
                },
            )?;
            used_words.insert(pref_i);
            used_words.insert(j);
        }
    }

    if p.instruments.is_empty() {
        if let Some(&pg) = diag.outlined_pages.first() {
            return Err(format!(
                "PDF requires OCR: page {pg} has {} short vector paths ({} total) and no extractable text (traced/outlined text) / PDF exige OCR: página {pg} possui {} caminhos vetoriais curtos ({} no total) e zero texto extraído (texto traçado)",
                diag.short_paths, diag.total_paths, diag.short_paths, diag.total_paths
            ));
        }
        if !diag.scanned_pages.is_empty() {
            return Err(format!(
                "PDF requires OCR: scanned/image page(s) {:?} detected / PDF exige OCR: página(s) escaneada(s) {:?} detectada(s)",
                diag.scanned_pages, diag.scanned_pages
            ));
        }
        if diag.total_paths > 0 {
            return Err(format!(
                "PDF: no supported text tags extracted ({} vector paths, {} short) / nenhuma tag textual suportada extraída ({} caminhos vetoriais, {} curtos)",
                diag.total_paths, diag.short_paths, diag.total_paths, diag.short_paths
            ));
        }
        return Err(
            "PDF: no supported text tags extracted / nenhuma tag textual suportada extraída".into(),
        );
    }

    Ok((p, diag))
}

/// Processa páginas já extraídas (texto + estatísticas vetoriais) e monta o `Project`.
#[allow(dead_code)]
pub fn extract_project_from_pages(
    name: &str,
    pages: Vec<ExtractedPage>,
) -> Result<Project, String> {
    extract_project_from_pages_with_diagnostics(name, pages).map(|(p, _)| p)
}

/// Extrai páginas de um `PdfDocument` nativo do `pdf_oxide` (spans de texto + anotações CAD SHX).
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
        let mx0 = f64::from(x0.min(x1));
        let my0 = f64::from(y0.min(y1));
        let raw_w = f64::from((x1 - x0).abs()).max(1.0);
        let raw_h = f64::from((y1 - y0).abs()).max(1.0);
        let rotation = doc.get_page_rotation(idx).unwrap_or(0).rem_euclid(360);
        let (width, height) = if rotation == 90 || rotation == 270 {
            (raw_h, raw_w)
        } else {
            (raw_w, raw_h)
        };

        let spans = doc
            .extract_spans(idx)
            .map_err(|e| format!("PDF: span extraction failed on page {}: {e}", idx + 1))?;
        let mut words = spans_to_words(&spans, height);

        // Extrai também anotações PDF (comentários `AutoCAD SHX Text` de PDFs gerados com PDFSHX=1).
        let annots = doc.get_annotations(idx).unwrap_or_default();
        let annot_words = annotations_to_words(&annots, (mx0, my0), (raw_w, raw_h), rotation);
        let annotation_words = append_unique_annotation_words(&mut words, annot_words);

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
            annotation_words,
            total_paths,
            short_paths,
            ocr_reason,
        });
    }

    Ok(pages)
}

/// Importa um PDF diretamente a partir de bytes em memória usando `pdf_oxide` (Rust puro),
/// retornando também o diagnóstico da extração.
pub fn import_bytes_with_diagnostics(
    name: &str,
    bytes: Vec<u8>,
) -> Result<(Project, PdfDiagnostics), String> {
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
    extract_project_from_pages_with_diagnostics(name, pages)
}

/// Importa um PDF diretamente a partir de bytes em memória usando `pdf_oxide` (Rust puro).
#[allow(dead_code)]
pub fn import_bytes(name: &str, bytes: Vec<u8>) -> Result<Project, String> {
    import_bytes_with_diagnostics(name, bytes).map(|(p, _)| p)
}

/// Importa um arquivo PDF do disco de forma nativa (sem Poppler), retornando projeto + diagnóstico.
pub fn import_with_diagnostics(path: &Path) -> Result<(Project, PdfDiagnostics), String> {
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
    import_bytes_with_diagnostics(&name, bytes)
}

/// Importa um arquivo PDF do disco de forma nativa (sem Poppler).
pub fn import(path: &Path) -> Result<Project, String> {
    import_with_diagnostics(path).map(|(p, _)| p)
}

/// Abre o diálogo nativo e executa a extração PDF em thread de background via `tokio::task::spawn_blocking`.
#[allow(dead_code)]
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

    fn word_box(text: &str, x0: f64, y0: f64, x1: f64, y1: f64) -> Word {
        Word {
            text: text.into(),
            b: [x0, y0, x1, y1],
        }
    }

    fn page(words: Vec<Word>) -> ExtractedPage {
        ExtractedPage {
            width: 800.0,
            height: 600.0,
            words,
            annotation_words: 0,
            total_paths: 0,
            short_paths: 0,
            ocr_reason: None,
        }
    }

    /// Constrói um PDF 1.4 vetorial mínimo em memória contendo texto, linhas e anotações opcionais.
    fn minimal_vector_pdf_with_annots(stream: &str, annot_objs: &[String]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"%PDF-1.4\n");
        let mut offsets = Vec::new();

        let annots_entry = if annot_objs.is_empty() {
            String::new()
        } else {
            let refs: Vec<String> = (0..annot_objs.len())
                .map(|i| format!("{} 0 R", 6 + i))
                .collect();
            format!(" /Annots [{}]", refs.join(" "))
        };

        let mut objs = vec![
            "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n".to_string(),
            "2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n".to_string(),
            format!(
                "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400]{annots_entry} /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>\nendobj\n"
            ),
            "4 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n".to_string(),
            format!(
                "5 0 obj\n<< /Length {} >>\nstream\n{}\nendstream\nendobj\n",
                stream.len(),
                stream
            ),
        ];

        for (idx, body) in annot_objs.iter().enumerate() {
            objs.push(format!("{} 0 obj\n{}\nendobj\n", 6 + idx, body));
        }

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

    fn minimal_vector_pdf(stream: &str) -> Vec<u8> {
        minimal_vector_pdf_with_annots(stream, &[])
    }

    #[test]
    fn native_pdf_oxide_extracts_whole_and_split_tags_and_paths() {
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
    fn autocad_shx_annotations_including_utf16be_are_extracted() {
        // Simula PDF AutoCAD com texto TrueType (`ZZZ-2420C`) + comentários SHX em `/Annots`
        // (UTF-8 multiline e UTF-16BE `<FEFF...>`, como no AutoCAD `PDFSHX=1`).
        let stream = "BT /F1 12 Tf 40 360 Td (ZZZ-2420C) Tj ET";
        let annots = vec![
            // Comentário AutoCAD SHX de duas linhas: "PSV\n2482-01A"
            "<< /Type /Annot /Subtype /Text /Subj (AutoCAD SHX Text) /Contents (PSV\\n2482-01A) /Rect [100 280 140 300] >>".to_string(),
            // Comentário AutoCAD SHX em UTF-16BE: "XS" e "2410C-15"
            "<< /Type /Annot /Subtype /Text /Subj (AutoCAD SHX Text) /Contents <FEFF00580053> /Rect [180 288 196 296] >>".to_string(),
            "<< /Type /Annot /Subtype /Text /Subj (AutoCAD SHX Text) /Contents <FEFF00320034003100300043002D00310035> /Rect [172 276 208 284] >>".to_string(),
            // Referência textual em comentário SHX: "TO PERFORMANCE CONTROLLER PIC-2430C"
            "<< /Type /Annot /Subtype /Text /Subj (AutoCAD SHX Text) /Contents (TO PERFORMANCE CONTROLLER PIC-2430C) /Rect [40 200 220 210] >>".to_string(),
        ];
        let bytes = minimal_vector_pdf_with_annots(stream, &annots);
        let (project, diag) =
            import_bytes_with_diagnostics("modec-shx.pdf", bytes).expect("extracao SHX");
        let tags: Vec<&str> = project.instruments.iter().map(|i| i.tag.as_str()).collect();
        assert!(diag.annotation_words >= 4);
        for expected in ["ZZZ-2420C", "PSV-2482-01A", "XS-2410C-15", "PIC-2430C"] {
            assert!(tags.contains(&expected), "faltou {expected} em {tags:?}");
        }
    }

    #[test]
    fn extracts_full_isa51_modec_style_bubbles_and_rejects_piping_noise() {
        let p = extract_project_from_pages(
            "modec.pdf",
            vec![page(vec![
                // Linha densa de bolhas de painel UCP (como na imagem MODEC)
                word_box("XS", 50.0, 400.0, 62.0, 406.0),
                word_box("2410C-15", 42.0, 412.0, 74.0, 418.0),
                word_box("XS", 90.0, 400.0, 102.0, 406.0),
                word_box("2410C-16", 82.0, 412.0, 114.0, 418.0),
                word_box("ZSO", 140.0, 400.0, 156.0, 406.0),
                word_box("2514-049B", 132.0, 412.0, 168.0, 418.0),
                word_box("ZSC", 190.0, 400.0, 206.0, 406.0),
                word_box("2514-049B", 182.0, 412.0, 218.0, 418.0),
                word_box("UZ", 50.0, 460.0, 62.0, 466.0),
                word_box("2410C-01", 42.0, 472.0, 74.0, 478.0),
                word_box("UZ", 95.0, 460.0, 107.0, 466.0),
                word_box("2420C-01P", 87.0, 472.0, 121.0, 478.0),
                word_box("XA", 145.0, 460.0, 157.0, 466.0),
                word_box("2410C-02", 137.0, 472.0, 169.0, 478.0),
                word_box("XI", 195.0, 460.0, 207.0, 466.0),
                word_box("2410C-06", 187.0, 472.0, 219.0, 478.0),
                word_box("HS", 245.0, 460.0, 257.0, 466.0),
                word_box("2410C-07", 237.0, 472.0, 269.0, 478.0),
                word_box("SI", 240.0, 200.0, 252.0, 206.0),
                word_box("2482-01", 234.0, 212.0, 260.0, 218.0),
                word_box("SC", 240.0, 240.0, 252.0, 246.0),
                word_box("2482-02", 234.0, 252.0, 260.0, 258.0),
                // Tag entre parênteses em texto corrido
                word_box("(PIC-2430C),", 40.0, 180.0, 92.0, 186.0),
                // Tag horizontal separada por espaço
                word_box("PDIT", 320.0, 180.0, 340.0, 186.0),
                word_box("2482-09", 344.0, 180.0, 376.0, 186.0),
                // Ruídos de P&ID que DEVEM ser ignorados: Tie-in Point (TP), normas e specs
                word_box("TP", 420.0, 100.0, 432.0, 106.0),
                word_box("52482-01", 412.0, 112.0, 444.0, 118.0),
                word_box("API-617", 480.0, 100.0, 512.0, 106.0),
                word_box("NOTE-12", 530.0, 100.0, 564.0, 106.0),
                word_box("3326-002", 420.0, 150.0, 456.0, 156.0),
                word_box("VC1", 460.0, 150.0, 476.0, 156.0),
            ])],
        )
        .expect("deve extrair instrumentos ISA-5.1");

        let tags: Vec<&str> = p.instruments.iter().map(|i| i.tag.as_str()).collect();
        for expected in [
            "XS-2410C-15",
            "XS-2410C-16",
            "ZSO-2514-049B",
            "ZSC-2514-049B",
            "UZ-2410C-01",
            "UZ-2420C-01P",
            "XA-2410C-02",
            "XI-2410C-06",
            "HS-2410C-07",
            "SI-2482-01",
            "SC-2482-02",
            "PIC-2430C",
            "PDIT-2482-09",
        ] {
            assert!(tags.contains(&expected), "faltou {expected} em {tags:?}");
        }
        for forbidden in ["TP-52482-01", "API-617", "NOTE-12", "VC-1"] {
            assert!(
                !tags.contains(&forbidden),
                "falso positivo {forbidden} em {tags:?}"
            );
        }
    }

    #[test]
    fn merges_fragmented_pdf_spans_and_supports_3line_and_rotated_bubbles() {
        let p = extract_project_from_pages(
            "fragmented.pdf",
            vec![page(vec![
                // Spans fragmentados por caractere/hífen: "P"+"I"+"C"+"-"+"2430C"
                word_box("P", 10.0, 20.0, 14.0, 26.0),
                word_box("I", 14.2, 20.0, 16.5, 26.0),
                word_box("C", 16.7, 20.0, 21.0, 26.0),
                word_box("-", 21.2, 20.0, 23.5, 26.0),
                word_box("2430C", 23.7, 20.0, 44.0, 26.0),
                // Bolha de 3 linhas: "PSV" / "2482" / "01A"
                word_box("PSV", 100.0, 20.0, 118.0, 26.0),
                word_box("2482", 98.0, 30.0, 120.0, 36.0),
                word_box("01A", 101.0, 38.0, 117.0, 44.0),
                // Bolha rotacionada 90°: "PIT" e "3326-41" com h > w * 1.45
                word_box("PIT", 200.0, 100.0, 206.0, 120.0),
                word_box("3326-41", 212.0, 96.0, 218.0, 128.0),
            ])],
        )
        .expect("deve extrair spans fragmentados, 3 linhas e rotacionados");

        let tags: Vec<&str> = p.instruments.iter().map(|i| i.tag.as_str()).collect();
        assert!(tags.contains(&"PIC-2430C"), "faltou PIC-2430C em {tags:?}");
        assert!(
            tags.contains(&"PSV-2482-01A"),
            "faltou PSV-2482-01A em {tags:?}"
        );
        assert!(
            tags.contains(&"PIT-3326-41"),
            "faltou PIT-3326-41 em {tags:?}"
        );
    }

    #[test]
    fn hybrid_outlined_shx_pdf_is_detected_and_reported_in_diagnostics() {
        let mut p = page(vec![
            word("ZZZ-2420C", 20.0, 10.0),
            word("CBA-2420C", 80.0, 10.0),
        ]);
        p.total_paths = 32_000;
        p.short_paths = 24_000;
        p.ocr_reason = detect_outlined_text(p.words.len(), p.short_paths);
        assert_eq!(
            p.ocr_reason,
            Some(OcrReason::HybridOutlinedVectorText {
                word_count: 2,
                short_paths: 24_000
            })
        );

        let (proj, diag) = extract_project_from_pages_with_diagnostics("hybrid.pdf", vec![p])
            .expect("híbrido retorna tags TrueType + diagnóstico");
        assert_eq!(proj.instruments.len(), 2);
        assert_eq!(diag.hybrid_outlined_pages, vec![1]);
        assert!(diag.has_ocr_warning());
        assert!(diag.warning_pt().unwrap().contains("SHX"));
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
