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
pub(crate) const NON_INSTRUMENT_ABBREVS: &[&str] = &[
    "TO", "IN", "BY", "IF", "OR", "OF", "ON", "NO", "NC", "UP", "LO", "TP", "LP", "HP", "MP", "RF",
    "BW", "SW", "WN", "SO", "BL", "FL", "SS", "CS", "VC", "DN", "NB", "PN", "CL", "ID", "OD", "JB",
    "TB", "IO", "DC", "HZ", "KW", "MW", "KG", "MM", "CM", "API", "PSI", "BAR", "TYP", "REF", "REV",
    "STD", "SCH", "NPS", "ESD", "PSD", "DCS", "PLC", "SIS", "HMI", "UCP", "MCC", "FGS", "BMS",
    "UPS", "RPM", "BPD", "GPM", "LPH", "MIN", "MAX", "QTY", "REQ", "AUX", "EXT", "INT", "SYS",
    "VNT", "DRN", "STM", "WTR", "AIR", "NIT", "PIG", "GAS", "OIL", "MOD", "DWG", "FIG", "TAB",
    "SEC", "POS", "TAG", "END", "ALL", "ANY", "FOR", "NOT", "AND", "THE", "PER", "VIA", "OUT",
    "SET", "RUN", "OFF", "USE", "SEE", "NEW", "OLD", "NOM", "CAP", "MAT", "CSO", "CSC", "VFD",
    "VSD", "DOL", "LCP", "RTJ", "NPT", "FLG", "PSIG", "BARG", "DEGC", "DEGF", "SCFM", "ACFM",
    "ANSI", "ASME", "ISO", "NOTE", "NOTES", "SPEC", "LINE", "PIPE", "SKID", "PUMP", "TANK", "VENT",
    "FROM", "AREA", "UNIT", "SIZE", "FLOW", "TEMP", "HIGH", "OPEN", "TRIP", "STOP", "LINK", "PART",
    "TYPE", "DATA", "MAIN", "SEAL", "LUBE", "FIRE", "FUEL", "HOLD", "DONE", "AUTO", "HAND",
    "CLASS", "STAGE", "TRAIN", "ALLOY", "WATER", "VALVE", "SPARE", "QUILL", "ICSS", "HPV", "LPD",
    "RS", "PL", "DRAIN", "FLARE", "STEAM", "COND", "NOZZ", "BLIND", "CONN", "VMS", "ASU",
];

/// Prefixos ISA-5.1 válidos quando hifenizados (`AT-101`, `HI-201`, `AS-301`, `AC-401`, `IS-501`)
/// que coincidem com palavras/abreviações comuns em inglês quando isoladas — bloqueados apenas
/// em emparelhamento de bolha dividida ou tokens sem hífen (AUD-C03).
const AMBIGUOUS_SPLIT_ONLY_ABBREVS: &[&str] = &["IS", "AT", "AS", "HI", "AC"];

/// Prefixos de equipamentos de 1 letra amplamente usados em P&IDs (`P-101A/B`, `V-201`, `E-301`).
const SINGLE_LETTER_EQUIP_PREFIXES: &[&str] = &["P", "K", "C", "E", "V", "D", "T", "R", "F", "M"];

/// Prefixos industriais amplamente usados em P&IDs (ISA-5.1 + segurança/válvulas/equipamentos).
const KNOWN_INDUSTRIAL_PREFIXES: &[&str] = &[
    // Vazão (Flow)
    "FT", "FIT", "FI", "FIC", "FG", "FE", "FS", "FSH", "FSL", "FSHH", "FSLL", "FA", "FAH", "FAL",
    "FAHH", "FALL", "FR", "FY", "FK", "FQ", "FQI", "FQT", "FQIT", "FQIC", "FDT", "FDIT", "FDI",
    "FDIC", "FDS", "FDSH", "FDSL", "FDA", "FDAH", "FDAL", "FDAHH", "FDALL", "FV", "FCV", "FDCV",
    "FSV", "FO", // Pressão (Pressure)
    "PT", "PIT", "PI", "PIC", "PG", "PE", "PS", "PSH", "PSL", "PSHH", "PSLL", "PA", "PAH", "PAL",
    "PAHH", "PALL", "PR", "PY", "PK", "PDT", "PDIT", "PDI", "PDIC", "PDG", "PDS", "PDSH", "PDSL",
    "PDSHH", "PDSLL", "PDA", "PDAH", "PDAL", "PDAHH", "PDALL", "PDV", "PDRV", "PV", "PCV", "PDCV",
    "PSV", "PVSV", "PVRV", "PRV", "PSE", // Nível (Level)
    "LT", "LIT", "LI", "LIC", "LG", "LE", "LS", "LSH", "LSL", "LSHH", "LSLL", "LA", "LAH", "LAL",
    "LAHH", "LALL", "LR", "LY", "LK", "LDT", "LDIT", "LDI", "LDIC", "LDS", "LDSH", "LDSL", "LDA",
    "LDAH", "LDAL", "LDAHH", "LDALL", "LV", "LCV", "LDCV", "LSV",
    // Temperatura (Temperature)
    "TT", "TIT", "TI", "TIC", "TG", "TE", "TW", "TS", "TSH", "TSL", "TSHH", "TSLL", "TA", "TAH",
    "TAL", "TAHH", "TALL", "TR", "TY", "TK", "TDT", "TDIT", "TDI", "TDIC", "TDS", "TDSH", "TDSL",
    "TDA", "TDAH", "TDAL", "TDAHH", "TDALL", "TV", "TCV", "TDCV", "TSV",
    // Análise / Qualidade / Vibração / Peso / Velocidade / Tempo / Elétrica
    "AT", "AIT", "AI", "AC", "AIC", "AE", "AS", "ASH", "ASHH", "ASL", "ASLL", "AA", "AAH", "AAHH",
    "AAL", "AALL", "AR", "AY", "ASV", "QT", "QIT", "QI", "QIC", "QE", "QS", "QA", "QAH", "QAL",
    "VT", "VIT", "VI", "VE", "VS", "VSH", "VSL", "VSHH", "VSLL", "VA", "VAH", "VAL", "VAHH",
    "VALL", "VR", "VY", "VXI", "VXT", "VXE", "VYI", "VYT", "VYE", "VZI", "VZT", "VZE", "WT", "WIT",
    "WI", "WIC", "WE", "WS", "WA", "ST", "SIT", "SI", "SC", "SIC", "SE", "SS", "SSH", "SSHH",
    "SSL", "SSLL", "SA", "SAH", "SAHH", "SAL", "SALL", "SY", "SV", "KT", "KIT", "KI", "KIC", "KS",
    "KA", "KY", "ET", "EIT", "EI", "ES", "EA", "EV", "IT", "IIT", "II", "IS", "IA", "JT", "JIT",
    "JI", "JS", "JA", "YT", "YIT", "YI", "YS", "YA", "YC", "YV", "BT", "BIT", "BI", "BS", "BA",
    "BE", // Posição, Multivariável, Não-classificado, Comando Manual, UCP/SIS
    "ZT", "ZIT", "ZI", "ZIC", "ZS", "ZSO", "ZSC", "ZSH", "ZSL", "ZSA", "ZA", "ZAH", "ZAL", "ZAHH",
    "ZALL", "ZY", "ZV", "UZ", "UX", "UI", "UA", "UAH", "UAL", "UAHH", "UALL", "UY", "UC", "UIC",
    "US", "USH", "USL", "USHH", "USLL", "UV", "XT", "XIT", "XI", "XC", "XIC", "XS", "XSH", "XSL",
    "XSHH", "XSLL", "XA", "XAH", "XAL", "XAHH", "XALL", "XY", "XV", "XSV", "XCV", "XOV", "XDV",
    "HS", "HSH", "HSL", "HI", "HC", "HIC", "HCV", "HY", "HA", "HV", "HZ",
    // Válvulas de bloqueio / segurança / especialidades industriais / F&G
    "SDV", "BDV", "ESDV", "ESV", "MOV", "AOV", "SOV", "HOV", "POV", "CV", "RV", "RSV", "RO", "SPG",
    "SPS", "SPH", "SPX", "SPD", "SPA", "SPB", "SPC", "SPE", "SPF", "SPI", "SPL", "SPM", "SPN",
    "SPP", "SPR", "SPT", "SPV", "GD", "GDI", "GDIT", "GA", "GAH", "GAHH", "GAL", "GE", "GS", "GSH",
    "GSHH", "FD", "SD", "SDI", "HD", "HDI", "GV",
    // Variáveis definidas pelo usuário amplamente usadas (densidade, condutividade, umidade)
    "DT", "DIT", "DI", "DIC", "DS", "DA", "GT", "GIT", "GI", "MT", "MIT", "MI",
    // Equipamentos de processo (códigos 1-3 letras padrão P&ID: bombas, compressores, vasos, trocadores)
    "P", "K", "C", "E", "V", "D", "T", "R", "F", "M", "PMP", "CMP", "HX", "VES", "KOD", "HEX",
    "SEP", "SCR", "FLR", "FLT", "STR", "PBE", "PBA", "PBB", "PBC", "PBD", "PBG", "PAT", "KBA",
    "KBB", "KBC", "KBE", "CBA", "CBB", "CBC", "CBD", "CBE", "HBG", "HPL", "HBE", "HBC", "HBA",
    "HCA", "MBD", "MBK", "MBS", "MBA", "MBV", "MBF", "MAJ", "MPC", "ZZZ",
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
                "PDF híbrido detectado (pág. {:?}): {} palavras textuais + {} traços vetoriais curtos (fonte CAD SHX convertida em curvas sem camada de texto). Apenas os textos TrueType puderam ser lidos diretamente — para capturar 100% dos instrumentos, use o OCR embutido, exporte o PDF com texto pesquisável (PDFSHX=1 ou TrueType) ou importe o DXF/DWG original.",
                self.hybrid_outlined_pages,
                self.text_words + self.annotation_words,
                self.short_paths
            ));
        }
        if !self.outlined_pages.is_empty() {
            return Some(format!(
                "PDF com texto traçado em curvas (pág. {:?}): {} traços vetoriais curtos e zero texto extraível. Utilize o OCR embutido, exporte com texto pesquisável ou importe o DXF/DWG.",
                self.outlined_pages, self.short_paths
            ));
        }
        if !self.scanned_pages.is_empty() {
            return Some(format!(
                "Página(s) escaneada(s)/imagem {:?} detectada(s). Para extrair todos os tags, utilize o OCR embutido ou importe o desenho vetorial.",
                self.scanned_pages
            ));
        }
        None
    }

    /// Mensagem diagnóstica em inglês quando parte ou todo o texto do PDF está traçado/escaneado.
    pub fn warning_en(&self) -> Option<String> {
        if !self.hybrid_outlined_pages.is_empty() {
            return Some(format!(
                "Hybrid CAD PDF detected (page {:?}): {} text words + {} short vector strokes (outlined CAD SHX font without searchable text). Only TrueType labels could be extracted directly — run built-in OCR, export the PDF with searchable text (PDFSHX=1 or TrueType), or import the source DXF/DWG.",
                self.hybrid_outlined_pages,
                self.text_words + self.annotation_words,
                self.short_paths
            ));
        }
        if !self.outlined_pages.is_empty() {
            return Some(format!(
                "Outlined vector text PDF detected (page {:?}): {} short vector paths and zero extractable text. Run built-in OCR, export with searchable text, or import DXF/DWG.",
                self.outlined_pages, self.short_paths
            ));
        }
        if !self.scanned_pages.is_empty() {
            return Some(format!(
                "Scanned/image page(s) {:?} detected. Run built-in OCR or import the vector drawing to extract all tags.",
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
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Word {
    pub text: String,
    pub b: [f64; 4],
    /// Orientação vertical explícita (90°/270°) quando conhecida pela matriz de texto PDF/OCR.
    #[serde(default)]
    pub rotated: Option<bool>,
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

    /// Determina se a palavra está rotacionada em 90°/270°.
    ///
    /// Quando a matriz PDF (`TextSpan.rotation_degrees` ou `pdf.js` transform) informa a
    /// orientação explícita, ela prevalece. No fallback geométrico, exige ≥ 3 caracteres e
    /// razão altura/largura > 1.85 para NUNCA classificar erroneamente prefixos horizontais
    /// estreitos de 2 letras em fontes CAD condensadas (`PI`, `TI`, `LI`, `FI`, `SI`, `XI`).
    fn is_vertical(&self) -> bool {
        if let Some(rot) = self.rotated {
            return rot;
        }
        let n_chars = self.text.chars().count();
        if n_chars < 3 {
            return false;
        }
        self.h() > self.w() * 1.85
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
            '(' | ')'
                | '['
                | ']'
                | '{'
                | '}'
                | ','
                | '.'
                | ';'
                | ':'
                | '"'
                | '\''
                | '*'
                | '#'
                | '<'
                | '>'
                | '='
                | '|'
                | '~'
                | '•'
                | '·'
        )
    })
}

/// Detecta sufixos estruturais de especificação de tubulação ou redução dimensional que nunca são
/// números de malha ISA-5.1:
/// - Reduções / dimensões (`16X12-300`, `18X12`, `12X08`, `20X16-20`);
/// - Classes de tubulação / isolamento com 3+ segmentos onde um segmento intermediário inicia por
///   letra + dígito (`03-A5DN-2RNX`, `01-A2N-2RBC`, `01-B5DN-2RBX`, `01-A2-2RBC`).
pub(crate) fn is_piping_spec_or_reducer_suffix(suffix: &str) -> bool {
    let segments: Vec<&str> = suffix.split('-').collect();
    // Qualquer segmento com `<dígito>X<dígito>` (ex.: `16X12`, `12X08`, `20X16`)
    for seg in &segments {
        let bytes = seg.as_bytes();
        for i in 1..bytes.len().saturating_sub(1) {
            if bytes[i] == b'X' && bytes[i - 1].is_ascii_digit() && bytes[i + 1].is_ascii_digit() {
                return true;
            }
        }
    }
    // Especificação de linha com 3+ segmentos e classe de tubulação no meio (`03-A5DN-2RNX`, `01-A2-2RBC`)
    if segments.len() >= 3 {
        let mid = segments[1].as_bytes();
        let tail = segments[2].as_bytes();
        let mid_is_pipe_class = mid.len() >= 2
            && mid[0].is_ascii_uppercase()
            && mid[1].is_ascii_digit()
            && mid.len() <= 6;
        let tail_is_insul_or_spec = tail.len() >= 3
            && tail[0].is_ascii_digit()
            && tail[1..].iter().any(|b| b.is_ascii_uppercase());
        if mid_is_pipe_class && tail_is_insul_or_spec {
            return true;
        }
    }
    false
}

/// Códigos curtos de alarme, nota ou especificação frequentemente posicionados ao lado de bolhas
/// em PDFs AutoCAD SHX que nunca devem ser fundidos ao corpo da tag em `merge_fragmented_words`.
fn is_glued_alarm_or_note_token(token: &str) -> bool {
    let upper = strip_wrapper_punct(token).to_ascii_uppercase();
    matches!(
        upper.as_str(),
        "PAL"
            | "PAH"
            | "PALL"
            | "PAHH"
            | "TAL"
            | "TAH"
            | "TALL"
            | "TAHH"
            | "LAL"
            | "LAH"
            | "LALL"
            | "LAHH"
            | "FAL"
            | "FAH"
            | "FALL"
            | "FAHH"
            | "AAL"
            | "AAH"
            | "AALL"
            | "AAHH"
            | "VAL"
            | "VAH"
            | "VALL"
            | "VAHH"
            | "SAL"
            | "SAH"
            | "SALL"
            | "SAHH"
            | "ZAL"
            | "ZAH"
            | "ZALL"
            | "ZAHH"
            | "XAL"
            | "XAH"
            | "XALL"
            | "XAHH"
            | "PDAL"
            | "PDAH"
            | "PDALL"
            | "PDAHH"
            | "PSL"
            | "PSH"
            | "PSLL"
            | "PSHH"
            | "TSL"
            | "TSH"
            | "TSLL"
            | "TSHH"
            | "LSL"
            | "LSH"
            | "LSLL"
            | "LSHH"
            | "FSL"
            | "FSH"
            | "FSLL"
            | "FSHH"
            | "HH"
            | "LL"
            | "PSD"
            | "ESD"
            | "FGS"
            | "F&G"
            | "SIS"
            | "NOTE"
            | "NOTES"
            | "VC1"
            | "VC2"
            | "VC3"
            | "VC4"
            | "BARG"
            | "PSIG"
    )
}

/// Separa sufixos de alarme, nota ou especificação colados sem espaço ao final de uma tag SHX
/// (ex.: `TIC-1103-05TAL` -> `TIC-1103-05` + alarme `L`; `FI-1211-11BFALL` -> `FI-1211-11B` + `LL`;
/// `PSV-1161-07ANOTE` -> `PSV-1161-07A`; `SDV-1103-23VC2` -> `SDV-1103-23`;
/// `HPL-1196B-20BARG16` -> `HPL-1196B`; `HPL-1440D-1025X` -> `HPL-1440D`).
///
/// Política de segurança (SEG-P01): mesmo que o sufixo colado contenha `PSD`, `ESD`, `HH` ou `LL`,
/// esta função NUNCA confirma classificação de segurança PSD/ESD — apenas limpa o identificador,
/// registra eventuais códigos de alarme como `AlarmLimit::Configured` (`"X"`) e retorna sugestão
/// pendente (`Option<SafetyFunction>`) para revisão humana explícita.
pub(crate) fn strip_glued_tag_suffix_with_safety(
    tag: &str,
) -> (
    String,
    Option<pid_tags::AlarmLimits>,
    Option<pid_pipeline::SafetyFunction>,
) {
    let mut clean = tag.trim().to_ascii_uppercase();
    let mut limits = pid_tags::AlarmLimits::default();
    let mut has_alarm = false;
    let mut glued_safety: Option<pid_pipeline::SafetyFunction> = None;

    // 0. Remove sigla de sistema colada na frente de prefixo composto SHX (`VMSTI/VI/KI-12` -> `TI/VI/KI-12`).
    for sys in ["VMS", "DCS", "UCP", "SIS", "PLC"] {
        if let Some(rest) = clean.strip_prefix(sys) {
            if let Some((first_part, _)) = rest.split_once('/') {
                if KNOWN_INDUSTRIAL_PREFIXES.contains(&first_part) {
                    clean = rest.to_string();
                    break;
                }
            }
        }
    }

    // 1. Remove segmento final de pressão/dimensão acoplado por hífen a tag de equipamento
    //    (ex.: `HPL-1196B-20BARG16` -> `HPL-1196B`, `HPL-1440D-1025X` -> `HPL-1440D`).
    if let Some((head, tail)) = clean.rsplit_once('-') {
        if head.contains('-') {
            let tail_is_pressure_rating = tail.contains("BARG") || tail.contains("PSIG");
            let tail_is_dim_x = tail.len() >= 4
                && tail.ends_with('X')
                && tail[..tail.len() - 1].bytes().all(|b| b.is_ascii_digit());
            let head_ends_with_train_letter = head.rsplit_once('-').is_some_and(|(_, seg)| {
                let b = seg.as_bytes();
                b.len() >= 4
                    && b[0].is_ascii_digit()
                    && b[b.len() - 1].is_ascii_uppercase()
                    && b[b.len() - 2].is_ascii_digit()
            });
            let tail_is_rating_number =
                head_ends_with_train_letter && (tail_is_pressure_rating || tail_is_dim_x);
            if tail_is_pressure_rating || tail_is_dim_x || tail_is_rating_number {
                clean = head.to_string();
            }
        }
    }

    // 2. Remove sufixos colados sem espaço no segmento final (ordem do mais longo ao mais curto).
    const GLUED_ALARMS: &[(&str, &str)] = &[
        ("PDALL", "LL"),
        ("PDAHH", "HH"),
        ("PDSLL", "LL"),
        ("PDSHH", "HH"),
        ("PALL", "LL"),
        ("PAHH", "HH"),
        ("PSLL", "LL"),
        ("PSHH", "HH"),
        ("TALL", "LL"),
        ("TAHH", "HH"),
        ("TSLL", "LL"),
        ("TSHH", "HH"),
        ("LALL", "LL"),
        ("LAHH", "HH"),
        ("LSLL", "LL"),
        ("LSHH", "HH"),
        ("FALL", "LL"),
        ("FAHH", "HH"),
        ("FSLL", "LL"),
        ("FSHH", "HH"),
        ("AALL", "LL"),
        ("AAHH", "HH"),
        ("VALL", "LL"),
        ("VAHH", "HH"),
        ("SALL", "LL"),
        ("SAHH", "HH"),
        ("ZALL", "LL"),
        ("ZAHH", "HH"),
        ("XALL", "LL"),
        ("XAHH", "HH"),
        ("GAHH", "HH"),
        ("GSHH", "HH"),
        ("PDAL", "L"),
        ("PDAH", "H"),
        ("PDSL", "L"),
        ("PDSH", "H"),
        ("PAL", "L"),
        ("PAH", "H"),
        ("PSL", "L"),
        ("PSH", "H"),
        ("TAL", "L"),
        ("TAH", "H"),
        ("TSL", "L"),
        ("TSH", "H"),
        ("LAL", "L"),
        ("LAH", "H"),
        ("LSL", "L"),
        ("LSH", "H"),
        ("FAL", "L"),
        ("FAH", "H"),
        ("FSL", "L"),
        ("FSH", "H"),
        ("AAL", "L"),
        ("AAH", "H"),
        ("VAL", "L"),
        ("VAH", "H"),
        ("SAL", "L"),
        ("SAH", "H"),
        ("ZAL", "L"),
        ("ZAH", "H"),
        ("XAL", "L"),
        ("XAH", "H"),
        ("GAL", "L"),
        ("GAH", "H"),
        ("GSH", "H"),
    ];
    const GLUED_NOTES: &[&str] = &[
        "NOTES", "NOTE", "ESD", "PSD", "FGS", "SIS", "VC1", "VC2", "VC3", "VC4",
    ];

    let valid_remaining_tail = |rem: &str| -> bool {
        let bytes = rem.as_bytes();
        let lead_digits = bytes.iter().take_while(|b| b.is_ascii_digit()).count();
        if lead_digits < 2 {
            return false;
        }
        let rest = &bytes[lead_digits..];
        rest.is_empty()
            || (rest.len() == 1 && rest[0].is_ascii_uppercase())
            || (rest.len() == 2 && rest[0].is_ascii_uppercase() && rest[1].is_ascii_digit())
    };

    if let Some((head, initial_tail)) = clean.rsplit_once('-') {
        let mut cur_tail = initial_tail;
        let mut pending_levels: Vec<&'static str> = Vec::new();
        let mut peeled_any = false;
        for _ in 0..4 {
            let mut peeled = false;
            for &note in GLUED_NOTES {
                if let Some(rem) = cur_tail.strip_suffix(note) {
                    if rem.bytes().take_while(|b| b.is_ascii_digit()).count() >= 2 {
                        match note {
                            "ESD" => glued_safety = Some(pid_pipeline::SafetyFunction::Esd),
                            "PSD" | "SIS"
                                if glued_safety != Some(pid_pipeline::SafetyFunction::Esd) =>
                            {
                                glued_safety = Some(pid_pipeline::SafetyFunction::Psd);
                            }
                            "FGS" if glued_safety.is_none() => {
                                glued_safety = Some(pid_pipeline::SafetyFunction::Fgs);
                            }
                            _ => {}
                        }
                        cur_tail = rem;
                        peeled = true;
                        peeled_any = true;
                        break;
                    }
                }
            }
            if peeled {
                continue;
            }
            for &(code, level) in GLUED_ALARMS {
                if let Some(rem) = cur_tail.strip_suffix(code) {
                    if rem.bytes().take_while(|b| b.is_ascii_digit()).count() >= 2 {
                        cur_tail = rem;
                        pending_levels.push(level);
                        peeled = true;
                        peeled_any = true;
                        break;
                    }
                }
            }
            if !peeled {
                break;
            }
        }
        if peeled_any && valid_remaining_tail(cur_tail) {
            clean = format!("{head}-{cur_tail}");
            for level in pending_levels {
                match level {
                    "LL" => limits.ll = Some(pid_tags::AlarmLimit::Configured),
                    "L" => limits.l = Some(pid_tags::AlarmLimit::Configured),
                    "H" => limits.h = Some(pid_tags::AlarmLimit::Configured),
                    "HH" => limits.hh = Some(pid_tags::AlarmLimit::Configured),
                    _ => {}
                }
                has_alarm = true;
            }
        } else {
            glued_safety = None;
        }
    }

    (clean, has_alarm.then_some(limits), glued_safety)
}

/// Normaliza sufixos industriais estendidos que complementam `pid_isa::parse_tag`:
/// - `PI-1211-05`, `FV-1211-11A`, `LS-1150A1-01` (padrão `pid_isa`)
/// - `PI-1211AB`, `XV-1211-01AB` (sufixo com 2 letras)
/// - `PI-1211-05-A`, `PI-1211-05-01` (3º segmento após hífen)
/// - `F-101A/B`, `PSV-101A/B`, `P-101A/B`, `PI-101/102` (trem paralelo com `/`)
fn is_valid_extended_suffix(suffix: &str) -> bool {
    if suffix.is_empty() || suffix.len() > 32 {
        return false;
    }
    if is_piping_spec_or_reducer_suffix(suffix) {
        return false;
    }
    if !suffix.bytes().next().is_some_and(|b| b.is_ascii_digit()) {
        return false;
    }
    // Permite segmentos separados por `-` (até 3 segmentos) e barra de trem paralelo (`/B`, `/06`).
    let segments: Vec<&str> = suffix.split('-').collect();
    if segments.is_empty() || segments.len() > 3 {
        return false;
    }
    for (idx, seg) in segments.iter().enumerate() {
        if seg.is_empty() || seg.len() > 16 {
            return false;
        }
        let slash_parts: Vec<&str> = seg.split('/').collect();
        if slash_parts.len() > 2 || slash_parts.iter().any(|p| p.is_empty()) {
            return false;
        }
        for (sp_idx, sp) in slash_parts.iter().enumerate() {
            if !sp
                .bytes()
                .all(|b| b.is_ascii_digit() || b.is_ascii_uppercase())
            {
                return false;
            }
            // O 1º segmento principal precisa começar por dígito; segmentos subsequentes podem ser
            // numéricos (`05`, `01A`, `01AB`) ou 1-2 letras de trem (`A`, `B`, `AB`) no último bloco.
            if idx == 0 && sp_idx == 0 && !sp.bytes().next().is_some_and(|b| b.is_ascii_digit()) {
                return false;
            }
            if sp_idx == 1 && sp.len() > 4 {
                return false;
            }
        }
    }
    // Evita aceitar sufixo que contenha apenas 1 dígito isolado em formas estendidas.
    let digit_count = suffix.bytes().filter(|b| b.is_ascii_digit()).count();
    digit_count >= 2
}

fn canonical(s: &str) -> Option<String> {
    let upper = s.trim().to_ascii_uppercase();
    if let Ok(t) = pid_isa::parse_tag(&upper) {
        if is_piping_spec_or_reducer_suffix(&t.suffix) {
            return None;
        }
        return Some(t.full_code());
    }
    let normalized = pid_isa::normalize_tag_text(&upper);
    let (prefix, suffix) = normalized.split_once('-')?;
    let valid_prefix = is_valid_single_prefix(prefix)
        || AMBIGUOUS_SPLIT_ONLY_ABBREVS.contains(&prefix)
        || SINGLE_LETTER_EQUIP_PREFIXES.contains(&prefix);
    if !valid_prefix {
        return None;
    }
    if is_valid_extended_suffix(suffix) {
        return Some(format!("{prefix}-{suffix}"));
    }
    None
}

fn all_same_char(s: &str) -> bool {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    chars.all(|c| c == first)
}

/// Verifica se um token de letras simples (`2..=5` maiúsculas) é um prefixo válido de bolha ISA-5.1
/// ou código industrial de instrumentação/válvula (bloqueia palavras inglesas ambíguas sem hífen).
pub fn is_valid_single_prefix(part: &str) -> bool {
    let upper = part.to_ascii_uppercase();
    let part = upper.as_str();
    if !(2..=5).contains(&part.len()) || !part.bytes().all(|b| b.is_ascii_uppercase()) {
        return false;
    }
    if NON_INSTRUMENT_ABBREVS.contains(&part) || AMBIGUOUS_SPLIT_ONLY_ABBREVS.contains(&part) {
        return false;
    }
    if KNOWN_INDUSTRIAL_PREFIXES.contains(&part) {
        return true;
    }
    if part.len() >= 3 && all_same_char(part) {
        return false;
    }
    let Ok(probe) = pid_isa::parse_tag(&format!("{part}-101")) else {
        return false;
    };
    pid_isa::check_tag(&probe).warnings.is_empty()
}

fn is_single_letter_equip_prefix(token: &str) -> bool {
    let cleaned = strip_wrapper_punct(token).to_ascii_uppercase();
    SINGLE_LETTER_EQUIP_PREFIXES.contains(&cleaned.as_str())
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
/// ex.: `3326-41`, `2482-01A`, `2410C-15`, `2514-049B`, `2420C-01P`, `2430C`, `121103A/B`).
fn numeric(s: &str) -> bool {
    let s = strip_wrapper_punct(s);
    s.len() <= 32
        && s.bytes().take_while(|b| b.is_ascii_digit()).count() >= 3
        && canonical(&format!("PIT-{s}")).is_some()
}

/// Verifica se o sufixo é um identificador numérico curto de bolha (2+ dígitos iniciais,
/// ex.: `01`, `12`, `01A`, `15-01`). Usado quando alinhado diretamente com um prefixo.
fn numeric_bubble(s: &str) -> bool {
    let s = strip_wrapper_punct(s);
    s.len() <= 32
        && s.bytes().take_while(|b| b.is_ascii_digit()).count() >= 2
        && canonical(&format!("PIT-{s}")).is_some()
}

/// Verifica se o token parece ser a parte de sequência de uma bolha em 3 linhas
/// (ex.: `PSV` / `2482` / `01A` ou `PIT` / `3326` / `-41`).
/// Exige pelo menos 2 dígitos iniciais para nunca anexar diâmetros isolados (`2`, `4`, `6`)
/// ou ordinais de estágio (`1ST`, `2ND`, `3RD`) sob equipamentos ou itens especiais (`SPS`/`SPD`/`MBF`).
fn is_third_line_sequence(s: &str) -> bool {
    let s = strip_wrapper_punct(s).trim_start_matches('-');
    let lead_digits = s.bytes().take_while(|b| b.is_ascii_digit()).count();
    lead_digits >= 2 && s.len() <= 8 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'/')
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

/// Tenta interpretar uma tag com prefixo numérico de unidade/área (padrão industrial ISA-5.1):
/// ex.: `10-PI-1001-05`, `41-PIT-1001`, `01-FV-101A`, `24-PSV-001`.
///
/// Rejeita explicitamente números de linha de tubulação (`12-PO-A2-120101-6H1`, `08-PO-A2-100125`,
/// `02-DF-B2-100127-6H1`) exigindo que:
/// 1. O bloco de letras pertença a `KNOWN_INDUSTRIAL_PREFIXES` (excluindo fluidos como `PO`, `FL`, `DF`),
/// 2. O segmento seguinte comece obrigatoriamente por dígito (nunca classe de tubulação como `A2`/`B2`).
fn unit_prefixed_tag(normalized_upper: &str) -> Option<String> {
    let (unit, rest) = normalized_upper.split_once('-')?;
    if !(1..=4).contains(&unit.len()) || !unit.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let (letters, suffix) = rest.split_once('-')?;
    if !KNOWN_INDUSTRIAL_PREFIXES.contains(&letters) || NON_INSTRUMENT_ABBREVS.contains(&letters) {
        return None;
    }
    if suffix.bytes().take_while(|b| b.is_ascii_digit()).count() < 2 {
        return None;
    }
    canonical(&format!("{letters}-{suffix}"))?;
    Some(format!("{unit}-{letters}-{suffix}"))
}

pub(crate) fn whole_word_tag(raw: &str) -> Option<(String, bool)> {
    let cleaned = strip_wrapper_punct(raw);
    if cleaned.is_empty() {
        return None;
    }
    // Permite rótulos colados por `:` ou `=` (ex.: `TAG:PI-1211-05`, `REF=PSV-1211-04`).
    if let Some((_, rhs)) = cleaned.rsplit_once([':', '=']) {
        if !rhs.is_empty() {
            if let Some(found) = whole_word_tag(rhs) {
                return Some(found);
            }
        }
    }

    let upper = cleaned.to_ascii_uppercase();
    let normalized = pid_isa::normalize_tag_text(&upper);

    // Tag com prefixo de unidade/área (`10-PI-1211-05`, `41-FV-101A`)
    if normalized.contains('-') {
        if let Some(unit_tag) = unit_prefixed_tag(&normalized) {
            return Some((unit_tag, false));
        }
    }

    // Tag composta em palavra única (`LG/LIT-3326-17`)
    if let Some((prefix, suffix)) = normalized.split_once('-') {
        if prefix.contains('/') && is_valid_bubble_prefix(prefix) && numeric(suffix) {
            return Some((format!("{prefix}-{suffix}"), true));
        }
    }

    // Tag sem hífen (`FT101`, `PI1211`, `PSV2482A`): exige prefixo industrial conhecido + 3+ dígitos
    // iniciais para jamais confundir com bocais/revisões/normas (`N1`, `A2`, `S6`, `DN50`, `VC1`).
    if !normalized.contains('-') {
        let parsed = pid_isa::parse_tag(&upper).ok()?;
        let letters = parsed.function_letters();
        if !KNOWN_INDUSTRIAL_PREFIXES.contains(&letters.as_str())
            || NON_INSTRUMENT_ABBREVS.contains(&letters.as_str())
            || AMBIGUOUS_SPLIT_ONLY_ABBREVS.contains(&letters.as_str())
        {
            return None;
        }
        let leading_digits = parsed
            .suffix
            .bytes()
            .take_while(|b| b.is_ascii_digit())
            .count();
        if leading_digits < 3 || is_piping_spec_or_reducer_suffix(&parsed.suffix) {
            return None;
        }
        return Some((parsed.full_code(), false));
    }

    if let Ok(parsed) = pid_isa::parse_tag(&upper) {
        let letters = parsed.function_letters();
        let leading_digits = parsed
            .suffix
            .bytes()
            .take_while(|b| b.is_ascii_digit())
            .count();
        // Prefixos de 1 letra (`S-6`, `S-1211-01`, `D-2`, `A-1`, `N-1`) só são aceitos quando pertencem
        // explicitamente aos prefixos de equipamentos conhecidos (`P`, `K`, `C`, `E`, `V`, `D`, `T`, `R`, `F`, `M`)
        // e possuem pelo menos 2 dígitos iniciais (`P-01`, `V-100`, `M-1131-01`, nunca referência `D-2`).
        if NON_INSTRUMENT_ABBREVS.contains(&letters.as_str())
            || (letters.len() == 1
                && (!SINGLE_LETTER_EQUIP_PREFIXES.contains(&letters.as_str())
                    || leading_digits < 2))
            || is_piping_spec_or_reducer_suffix(&parsed.suffix)
        {
            return None;
        }
        return Some((parsed.full_code(), false));
    }

    // Fallback para formatos industriais estendidos (`SPS-121103A/B`, `P-101A/B`, `AT-101A/B`, `PI-1211-05-A`).
    let (prefix, suffix) = normalized.split_once('-')?;
    let valid_hyphen_prefix = is_valid_single_prefix(prefix)
        || AMBIGUOUS_SPLIT_ONLY_ABBREVS.contains(&prefix)
        || (SINGLE_LETTER_EQUIP_PREFIXES.contains(&prefix)
            && suffix.bytes().take_while(|b| b.is_ascii_digit()).count() >= 2);
    if NON_INSTRUMENT_ABBREVS.contains(&prefix) || !valid_hyphen_prefix {
        return None;
    }
    if is_valid_extended_suffix(suffix) {
        return Some((format!("{prefix}-{suffix}"), false));
    }
    None
}

fn merge_alarm_limits(
    target: &mut Option<pid_tags::AlarmLimits>,
    incoming: Option<pid_tags::AlarmLimits>,
) -> bool {
    let Some(inc) = incoming else {
        return false;
    };
    if !inc.has_any() {
        return false;
    }
    let dst = target.get_or_insert_with(pid_tags::AlarmLimits::default);
    let mut changed = false;
    for (slot, src) in [
        (&mut dst.ll, inc.ll),
        (&mut dst.l, inc.l),
        (&mut dst.h, inc.h),
        (&mut dst.hh, inc.hh),
    ] {
        if let Some(val) = src {
            let should_apply = slot.is_none()
                || (matches!(slot, Some(pid_tags::AlarmLimit::Configured))
                    && matches!(val, pid_tags::AlarmLimit::Value(_)));
            if should_apply {
                *slot = Some(val);
                changed = true;
            }
        }
    }
    changed
}

fn intrinsic_alarm_limits_for_tag(tag: &str) -> Option<pid_tags::AlarmLimits> {
    let (_, letters, _) = pid_pipeline::extract_isa_parts(tag);
    if letters.len() < 3
        || letters.starts_with("ZS")
        || letters.starts_with("HS")
        || letters.ends_with('V')
    {
        return None;
    }
    let mut lim = pid_tags::AlarmLimits::default();
    if letters.ends_with("AHH") || letters.ends_with("SHH") {
        lim.hh = Some(pid_tags::AlarmLimit::Configured);
    } else if letters.ends_with("ALL") || letters.ends_with("SLL") {
        lim.ll = Some(pid_tags::AlarmLimit::Configured);
    } else if letters.ends_with("AH") || letters.ends_with("SH") {
        lim.h = Some(pid_tags::AlarmLimit::Configured);
    } else if letters.ends_with("AL") || letters.ends_with("SL") {
        lim.l = Some(pid_tags::AlarmLimit::Configured);
    } else {
        return None;
    }
    Some(lim)
}

fn merge_pending_safety(
    target: &mut pid_pipeline::SafetyClassification,
    incoming: pid_pipeline::SafetyClassification,
) -> bool {
    if target.confirmation == pid_pipeline::SafetyConfirmation::Unverified
        && target.functions.is_empty()
        && target.suggested_function.is_none()
        && (incoming.suggested_function.is_some()
            || incoming.confirmation != pid_pipeline::SafetyConfirmation::Unverified)
    {
        *target = incoming;
        true
    } else {
        false
    }
}

fn emit(
    p: &mut Project,
    seen: &mut HashMap<String, usize>,
    tag: String,
    s: PdfSource,
) -> Result<(), String> {
    let (tag, stripped_alarms, glued_safety) = strip_glued_tag_suffix_with_safety(&tag);
    let mut initial_alarms = stripped_alarms;
    merge_alarm_limits(&mut initial_alarms, intrinsic_alarm_limits_for_tag(&tag));
    let (_, letters, _) = pid_pipeline::extract_isa_parts(&tag);
    let initial_safety = if let Some(sf) = glued_safety {
        pid_pipeline::SafetyClassification::suggested(
            sf,
            Some(
                "Sinal de segurança colado à tag no P&ID — requer confirmação humana (SEG-P01)"
                    .into(),
            ),
        )
    } else {
        pid_pipeline::suggest_safety_heuristic(&letters, "", "")
    };

    if let Some(&i) = seen.get(&tag) {
        p.instruments[i].pdf_sources.push(s);
        merge_alarm_limits(&mut p.instruments[i].alarms, initial_alarms);
        merge_pending_safety(&mut p.instruments[i].safety, initial_safety);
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
            alarms: initial_alarms,
            assignment_source: String::new(),
            decision: crate::domain::ReviewDecision::Pending,
            layer: format!("PDF page {} — pt, top-left", s.page),
            handle: String::new(),
            x: Some(s.bbox[0]),
            y: Some(s.bbox[1]),
            pdf_sources: vec![s],
            safety: initial_safety,
            ..Default::default()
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

/// Detecta blocos narrativos de notas de engenharia, carimbo, revisões ou selos de plotagem
/// (`NOTES:`, `HOLDS:`, `GENERAL NOTES`, `*.DWG`, parágrafos longos com ≥ 12 palavras) que
/// jamais correspondem a bolhas de instrumentos ISA-5.1 no fluxo do P&ID.
pub(crate) fn is_narrative_drawing_note_or_stamp(trimmed: &str) -> bool {
    let upper = trimmed.to_ascii_uppercase();
    if upper.starts_with("NOTES:")
        || upper.starts_with("NOTE:")
        || upper.starts_with("GENERAL NOTES")
        || upper.starts_with("HOLDS:")
        || upper.starts_with("HOLD:")
        || upper.starts_with("LEGEND:")
        || upper.starts_with("REVISION DESCRIPTION")
        || upper.contains(".DWG")
        || upper.contains("REFER VENDOR DOCUMENT")
        || upper.contains("REFERENCE DRAWING")
    {
        return true;
    }
    let word_count = trimmed.split_whitespace().count();
    if word_count >= 12 {
        return true;
    }
    trimmed.len() >= 120 && (trimmed.contains(". ") || trimmed.contains("; "))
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
            || is_narrative_drawing_note_or_stamp(trimmed)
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
        let box_w = x1 - x0;

        // AutoCAD SHX frequentemente exporta callouts multi-linha embrulhados sem `\n`
        // (`lines.len() == 1` com `box_h > 28 pt` e múltiplas palavras). Em vez de atribuir
        // `line_h = box_h` (o que gerava faixas verticais gigantes), distribui os tokens em
        // linhas estimadas pela proporção do retângulo da anotação.
        if lines.len() == 1 && box_h > 28.0 && box_w > 24.0 {
            let parts: Vec<&str> = lines[0].split_whitespace().collect();
            if parts.len() >= 2 {
                let total_chars = lines[0].chars().count().max(1) as f64;
                let est_row_h = ((box_w * box_h / total_chars) * 2.1)
                    .sqrt()
                    .clamp(8.0, 18.0);
                let est_rows = (box_h / est_row_h).round().clamp(2.0, 12.0) as usize;
                let row_h = (box_h / est_rows as f64).clamp(6.0, 22.0);
                let chars_per_row = (total_chars / est_rows as f64).max(6.0);
                let mut row_idx = 0usize;
                let mut col_chars = 0usize;
                for token in parts {
                    let tlen = token.chars().count();
                    if col_chars > 0
                        && (col_chars + tlen) as f64 > chars_per_row * 1.15
                        && row_idx + 1 < est_rows
                    {
                        row_idx += 1;
                        col_chars = 0;
                    }
                    let start_frac = (col_chars as f64 / chars_per_row).min(0.95);
                    let end_frac = ((col_chars + tlen) as f64 / chars_per_row).min(1.0);
                    let tx0 = (x0 + box_w * start_frac).min(disp_w);
                    let tx1 = (x0 + box_w * end_frac).max(tx0 + 2.0).min(disp_w);
                    let ty0 = (y0 + row_idx as f64 * row_h).min(disp_h);
                    let ty1 = (ty0 + row_h).min(disp_h);
                    words.push(Word {
                        text: token.to_string(),
                        b: [tx0, ty0, tx1, ty1],
                        rotated: Some(false),
                    });
                    col_chars += tlen + 1;
                }
                continue;
            }
        }

        let line_h = (box_h / lines.len() as f64).max(4.0);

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
                    rotated: None,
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
                    rotated: None,
                });
                cursor_chars += token_chars + 1;
            }
        }
    }
    words
}

/// Converte spans de texto extraídos pelo `pdf_oxide` (coordenadas PDF Y-up) em palavras
/// com bounding boxes normalizadas para origem topo-esquerda (Y-down), aplicando deslocamento
/// do MediaBox, `/Rotate` da página, orientação real (`rotation_degrees`) e quebras de linha.
fn spans_to_words(
    spans: &[pdf_oxide::layout::TextSpan],
    media_origin: (f64, f64),
    raw_size: (f64, f64),
    rotation: i32,
) -> Vec<Word> {
    let mut words = Vec::new();
    for span in spans {
        let trimmed = span.text.trim();
        if trimmed.is_empty() {
            continue;
        }
        let raw_x0 = f64::from(span.bbox.x);
        let raw_w = f64::from(span.bbox.width).max(0.0);
        let raw_h = f64::from(span.bbox.height).max(0.0);
        let raw_y = f64::from(span.bbox.y);
        if !raw_x0.is_finite() || !raw_w.is_finite() || !raw_h.is_finite() || !raw_y.is_finite() {
            continue;
        }
        let ([x0, y_top, x1_mapped, y_bot], (disp_w, disp_h)) = pdf_rect_to_top_left(
            [raw_x0, raw_y, raw_x0 + raw_w, raw_y + raw_h],
            media_origin,
            raw_size,
            rotation,
        );
        let w = (x1_mapped - x0).max(0.0);
        let rot_norm = (span.rotation_degrees - rotation as f32).rem_euclid(360.0);
        let is_rot = (rot_norm.rem_euclid(180.0) - 90.0).abs() <= 20.0;
        let going_up = (rot_norm - 90.0).abs() <= 20.0;
        let effective_h = (y_bot - y_top).max(f64::from(span.font_size).max(1.0));
        let y_bot_adj = if y_bot > y_top {
            y_bot
        } else {
            (y_top + effective_h).min(disp_h)
        };

        let lines: Vec<&str> = trimmed
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect();
        if lines.is_empty() {
            continue;
        }

        let line_h = ((y_bot_adj - y_top) / lines.len() as f64).max(1.0);
        for (li, line) in lines.iter().enumerate() {
            let ly0 = (y_top + li as f64 * line_h).min(disp_h);
            let ly1 = (ly0 + line_h).min(disp_h);
            let total_chars = line.chars().count().max(1) as f64;
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() <= 1 {
                let x1 = if w > 0.0 {
                    (x0 + w).min(disp_w)
                } else {
                    (x0 + total_chars * line_h * 0.5).min(disp_w)
                };
                words.push(Word {
                    text: line.to_string(),
                    b: [x0, ly0, x1.max(x0), ly1],
                    rotated: Some(is_rot),
                });
                continue;
            }

            // Subdivide spans multi-palavra proporcionalmente à posição de caractere
            // (ao longo de Y quando vertical, ou ao longo de X quando horizontal).
            let span_w = if w > 0.0 {
                w
            } else {
                total_chars * line_h * 0.5
            };
            let span_h = (ly1 - ly0).max(1.0);
            let mut cursor_chars = 0usize;
            for token in parts {
                let token_chars = token.chars().count();
                let start_frac = cursor_chars as f64 / total_chars;
                let end_frac = ((cursor_chars + token_chars) as f64 / total_chars).min(1.0);
                if is_rot {
                    let x1 = (x0 + span_w).max(x0 + 1.0).min(disp_w);
                    let (ty0, ty1) = if going_up {
                        let b1 = ly1 - span_h * start_frac;
                        let b0 = (ly1 - span_h * end_frac).clamp(ly0, (b1 - 1.0).max(ly0));
                        (b0, b1.max(b0 + 1.0))
                    } else {
                        let b0 = ly0 + span_h * start_frac;
                        let b1 = (ly0 + span_h * end_frac).max(b0 + 1.0).min(ly1);
                        (b0, b1.max(b0 + 1.0))
                    };
                    words.push(Word {
                        text: token.to_string(),
                        b: [x0, ty0, x1, ty1],
                        rotated: Some(true),
                    });
                } else {
                    let tx0 = (x0 + span_w * start_frac).min(disp_w);
                    let tx1 = (x0 + span_w * end_frac).max(tx0 + 1.0).min(disp_w);
                    words.push(Word {
                        text: token.to_string(),
                        b: [tx0, ly0, tx1, ly1],
                        rotated: Some(false),
                    });
                }
                cursor_chars += token_chars + 1;
            }
        }
    }
    words
}

/// Mescla fragmentos contíguos na mesma linha base (muito comum em PDFs CAD que emitem
/// `"P"`, `"I"`, `"C"`, `"-"`, `"2430C"` ou `"2482"`, `"-"`, `"01A"` como spans separados),
/// tanto em texto horizontal quanto em fragmentos verticais rotacionados 90°/270°.
fn merge_fragmented_words(words: Vec<Word>) -> Vec<Word> {
    if words.len() <= 1 {
        return words;
    }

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
            (w.cy() - ref_w.cy()).abs() <= 0.42 * min_h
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
                let same_line = (prev.cy() - w.cy()).abs() <= 0.42 * min_h
                    && max_h <= min_h * 1.65
                    && prev.text.len() + w.text.len() <= 64;
                let gap = w.b[0] - prev.b[2];
                let joiner_punct = prev.text.ends_with('-')
                    || w.text.starts_with('-')
                    || prev.text.ends_with('/')
                    || w.text.starts_with('/');
                let short_frag = prev.text.chars().count() <= 2 || w.text.chars().count() <= 2;
                let max_gap = if joiner_punct {
                    0.55 * min_h
                } else if short_frag {
                    0.36 * min_h
                } else {
                    0.24 * min_h
                };
                // Nunca funde dois identificadores numéricos completos lado a lado em bolhas DCS
                // adjacentes (`1211-05` + `1211-15`), nem duas tags completas, nem dois prefixos
                // distintos cuja junção não seja um prefixo válido (`PI` + `TI` ≠ `PITI`).
                let prev_is_system_abbrev = prev.text.len() >= 3
                    && NON_INSTRUMENT_ABBREVS.contains(
                        &strip_wrapper_punct(&prev.text)
                            .to_ascii_uppercase()
                            .as_str(),
                    );
                let distinct_complete_tokens = !joiner_punct
                    && (is_glued_alarm_or_note_token(&w.text)
                        || prev_is_system_abbrev
                        || (prev.text.contains('-') && w.text.contains('-'))
                        || (numeric(&prev.text) && numeric(&w.text))
                        || (whole_word_tag(&prev.text).is_some()
                            && (whole_word_tag(&w.text).is_some()
                                || (gap >= 2.0
                                    && matches!(
                                        w.text.trim().to_ascii_uppercase().as_str(),
                                        "H" | "L"
                                    ))))
                        || (prev.text.len() >= 2
                            && w.text.len() >= 2
                            && is_valid_single_prefix(&prev.text)
                            && is_valid_single_prefix(&w.text)
                            && !is_valid_single_prefix(&format!("{}{}", prev.text, w.text))));
                if same_line && !distinct_complete_tokens && gap >= -0.35 * min_h && gap <= max_gap
                {
                    prev.text.push_str(&w.text);
                    prev.b = [
                        prev.b[0].min(w.b[0]),
                        prev.b[1].min(w.b[1]),
                        prev.b[2].max(w.b[2]),
                        prev.b[3].max(w.b[3]),
                    ];
                    if prev.rotated == Some(false) || w.rotated == Some(false) {
                        prev.rotated = Some(false);
                    }
                    continue;
                }
            }
            merged.push(w);
        }
    }

    // Mescla fragmentos verticais contíguos na mesma coluna (texto rotacionado 90°/270°).
    if vertical.len() > 1 {
        vertical.sort_by(|a, b| {
            a.cx()
                .partial_cmp(&b.cx())
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| {
                    b.b[3]
                        .partial_cmp(&a.b[3])
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
        });
        let mut v_merged: Vec<Word> = Vec::with_capacity(vertical.len());
        for w in vertical {
            if let Some(prev) = v_merged.last_mut() {
                let min_w = prev.w().min(w.w()).max(1.0);
                let max_w = prev.w().max(w.w()).max(1.0);
                let same_col = (prev.cx() - w.cx()).abs() <= 0.42 * min_w
                    && max_w <= min_w * 1.65
                    && prev.text.len() + w.text.len() <= 64;
                // Leitura típica de baixo para cima (90° CCW): `prev.b[1] - w.b[3]` pequeno.
                let gap = prev.b[1] - w.b[3];
                let joiner = prev.text.ends_with('-')
                    || w.text.starts_with('-')
                    || prev.text.ends_with('/')
                    || w.text.starts_with('/');
                let max_gap = if joiner { 0.55 * min_w } else { 0.35 * min_w };
                if same_col && gap >= -0.35 * min_w && gap <= max_gap {
                    prev.text.push_str(&w.text);
                    prev.b = [
                        prev.b[0].min(w.b[0]),
                        prev.b[1].min(w.b[1]),
                        prev.b[2].max(w.b[2]),
                        prev.b[3].max(w.b[3]),
                    ];
                    prev.rotated = Some(true);
                    continue;
                }
            }
            v_merged.push(w);
        }
        merged.extend(v_merged);
    } else {
        merged.extend(vertical);
    }

    merged
}

/// Remove anotações ou palavras externas duplicadas na mesma posição.
pub fn append_unique_annotation_words(span_words: &mut Vec<Word>, annot_words: Vec<Word>) -> usize {
    let mut added = 0usize;
    for aw in annot_words {
        let dup = span_words.iter().any(|sw| {
            sw.text.eq_ignore_ascii_case(&aw.text)
                && (sw.cx() - aw.cx()).abs() <= 4.0
                && (sw.cy() - aw.cy()).abs() <= 4.0
        });
        if !dup {
            span_words.push(aw);
            added += 1;
        }
    }
    added
}

/// Tenta localizar uma linha de sequência logo abaixo de um token (ex.: `PI-1211` / `05` ou
/// `PSV` / `2482` / `01A`), retornando `(indice, texto_sequencia, bbox)`.
fn find_below_sequence_line(
    words: &[Word],
    used_words: &HashSet<usize>,
    anchor_idx: usize,
    anchor: &Word,
    extra_exclude: Option<usize>,
) -> Option<(usize, String, [f64; 4])> {
    let nh = anchor.h().max(1.0);
    let best = words
        .iter()
        .enumerate()
        .filter(|&(k, t)| {
            k != anchor_idx
                && Some(k) != extra_exclude
                && !used_words.contains(&k)
                && !t.is_vertical()
                && is_third_line_sequence(&t.text)
                && !is_valid_bubble_prefix(&t.text)
                && {
                    let dy = t.cy() - anchor.cy();
                    let dx = (t.cx() - anchor.cx()).abs();
                    dy >= 0.35 * nh
                        && dy <= 2.1 * nh
                        && dx <= (1.2 * nh).max(anchor.w() * 0.65)
                        && t.h() >= 0.50 * nh
                        && t.h() <= 1.75 * nh
                }
        })
        .min_by(|(_, a), (_, b)| {
            let da = (a.cy() - anchor.cy()).hypot((a.cx() - anchor.cx()) * 1.6);
            let db = (b.cy() - anchor.cy()).hypot((b.cx() - anchor.cx()) * 1.6);
            da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
        });
    best.map(|(k, t)| {
        (
            k,
            strip_wrapper_punct(&t.text)
                .trim_start_matches('-')
                .to_ascii_uppercase(),
            t.b,
        )
    })
}

/// Retorna `true` se o nome do projeto ainda parece um nome de arquivo (ex.: `4103-...-001.pdf`),
/// um código de documento puro ou o placeholder padrão, permitindo substituí-lo automaticamente
/// pelo título real extraído do selo (title block) do P&ID.
pub fn is_filename_like_project_name(name: &str) -> bool {
    let t = name.trim();
    if t.is_empty() {
        return true;
    }
    let low = t.to_ascii_lowercase();
    if low == "document.pdf" || low == "process hmi screen" || low == "untitled" {
        return true;
    }
    for ext in [
        ".pdf", ".dxf", ".dwg", ".png", ".jpg", ".jpeg", ".tif", ".tiff", ".bmp", ".webp",
    ] {
        if low.ends_with(ext) {
            return true;
        }
    }
    // Pure document number / code without spaces (e.g. "4103-MI20-90DP-1211-001")
    !t.contains(' ')
        && t.contains('-')
        && t.chars().any(|c| c.is_ascii_digit())
        && t.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

#[derive(Debug, Clone)]
struct TitleSegment {
    text: String,
    x0: f64,
    x1: f64,
    y_mid: f64,
    height: f64,
}

fn is_titleblock_anchor_label(text: &str) -> bool {
    let clean: String = text
        .trim()
        .trim_end_matches(':')
        .to_uppercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    matches!(
        clean.as_str(),
        "TITLE"
            | "DRAWING TITLE"
            | "DWG TITLE"
            | "DOCUMENT TITLE"
            | "DOC TITLE"
            | "TITULO"
            | "TÍTULO"
            | "TITULO DO DESENHO"
            | "TÍTULO DO DESENHO"
    )
}

fn is_titleblock_noise(text: &str) -> bool {
    let up = text.trim().to_uppercase();
    if up.len() < 3 {
        return true;
    }
    // Common titleblock field headers, approvals, notes, and watermarks
    let exact_noise = [
        "TITLE",
        "DRAWING TITLE",
        "DWG TITLE",
        "DOCUMENT TITLE",
        "DOC TITLE",
        "TITULO",
        "TÍTULO",
        "DRAWING NO",
        "DRAWING NO.",
        "DWG NO",
        "DWG NO.",
        "DOC NO",
        "DOC NO.",
        "DOCUMENT NO",
        "DOCUMENT NO.",
        "DOCUMENT NUMBER",
        "REV",
        "REV.",
        "REVISION",
        "SCALE",
        "DATE",
        "SHEET",
        "SIZE",
        "CLIENT",
        "PROJECT",
        "CONTRACTOR",
        "ORIGINATOR",
        "DISCIPLINE",
        "DRAWN",
        "DRAWN BY",
        "CHECKED",
        "CHECKED BY",
        "APPROVED",
        "APPROVED BY",
        "DESIGNED",
        "STATUS",
        "AREA",
        "UNIT",
        "MODULE",
        "NOTES",
        "GENERAL NOTES",
        "LEGEND",
        "NONE",
        "N/A",
        "NTS",
        "N.T.S.",
        "A0",
        "A1",
        "A2",
        "A3",
        "A4",
    ];
    if exact_noise.contains(&up.trim_end_matches(':')) {
        return true;
    }
    let contains_noise = [
        "UNCONTROLLED",
        "FOR INFORMATION ONLY",
        "ISSUED FOR",
        "NOT FOR CONSTRUCTION",
        "CONFIDENTIAL",
        "PROPRIETARY",
        "COPYRIGHT",
        "ALL RIGHTS RESERVED",
        "DO NOT SCALE",
        "SHEET ",
        "SH ",
        "REV.",
        "REV ",
        "DWG NO",
        "DOC NO",
        "DRAWING NO",
        "DOCUMENT NO",
        "SCALE:",
        "DATE:",
        "DRAWN BY",
        "CHECKED BY",
        "APPROVED BY",
    ];
    if contains_noise.iter().any(|p| up.contains(p)) {
        return true;
    }
    // Pure document number / revision / date / code with mostly digits & hyphens
    let alpha_count = up.chars().filter(|c| c.is_alphabetic()).count();
    let digit_count = up.chars().filter(|c| c.is_ascii_digit()).count();
    if alpha_count < 4 {
        return true;
    }
    if !up.contains(' ') && digit_count >= 3 && up.contains('-') {
        return true;
    }
    digit_count > alpha_count * 2
}

fn is_generic_pid_subtitle(text: &str) -> bool {
    let clean: String = text
        .trim()
        .to_uppercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    matches!(
        clean.as_str(),
        "P&ID"
            | "P & ID"
            | "PID"
            | "P&I DIAGRAM"
            | "PIPING & INSTRUMENTATION DIAGRAM"
            | "PIPING AND INSTRUMENTATION DIAGRAM"
            | "PIPING & INSTRUMENT DIAGRAM"
            | "PIPING AND INSTRUMENT DIAGRAM"
            | "DIAGRAMA DE TUBULAÇÃO E INSTRUMENTAÇÃO"
            | "DIAGRAMA DE TUBULACAO E INSTRUMENTACAO"
    )
}

fn is_prefixed_titleblock_anchor(text: &str) -> bool {
    let up = text
        .trim()
        .to_uppercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    const PREFIXED_LABELS: &[&str] = &[
        "TITLE:",
        "DRAWING TITLE:",
        "DWG TITLE:",
        "DOCUMENT TITLE:",
        "DOC TITLE:",
        "TITULO:",
        "TÍTULO:",
        "TITULO DO DESENHO:",
        "TÍTULO DO DESENHO:",
        "TITLE -",
        "DRAWING TITLE -",
        "DOCUMENT TITLE -",
        "TITLE PIPING",
        "TITLE P&ID",
        "TITLE DIAGRAMA",
    ];
    PREFIXED_LABELS.iter().any(|p| up.starts_with(p))
}

fn normalize_extracted_title(raw: &str) -> Option<String> {
    let collapsed = raw
        .replace(['|', '_'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let cleaned = pid_pipeline::clean_pid_display_title(&collapsed);
    let trimmed = cleaned
        .trim_matches(|c: char| c == ':' || c == '-' || c == '/' || c == '.' || c.is_whitespace())
        .trim();
    if trimmed.len() < 6 || is_filename_like_project_name(trimmed) || is_titleblock_noise(trimmed) {
        return None;
    }
    let alpha_words = trimmed
        .split_whitespace()
        .filter(|w| w.chars().filter(|c| c.is_alphabetic()).count() >= 2)
        .count();
    if alpha_words < 2 && trimmed.chars().filter(|c| c.is_alphabetic()).count() < 8 {
        return None;
    }
    // Truncate cleanly on word boundary if overly verbose (> 96 chars)
    if trimmed.len() <= 96 {
        return Some(trimmed.to_string());
    }
    let mut out = String::new();
    for word in trimmed.split_whitespace() {
        if !out.is_empty() && out.len() + 1 + word.len() > 96 {
            break;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    if out.len() >= 6 {
        Some(out)
    } else {
        None
    }
}

fn engineering_title_score(text: &str) -> i32 {
    const KEYWORDS: &[&str] = &[
        "SYSTEM",
        "PUMP",
        "COMPRESSOR",
        "SEPARATOR",
        "VESSEL",
        "DRUM",
        "COOLER",
        "HEATER",
        "EXCHANGER",
        "HEADER",
        "GAS",
        "WATER",
        "OIL",
        "FUEL",
        "FLARE",
        "DRAIN",
        "METERING",
        "TREATMENT",
        "INJECTION",
        "EXPORT",
        "PROCESS",
        "UTILITY",
        "AIR",
        "NITROGEN",
        "STEAM",
        "SKID",
        "PACKAGE",
        "MANIFOLD",
        "FILTER",
        "SCRUBBER",
        "TANK",
        "UNIT",
        "TRAIN",
        "RECOVERY",
        "DISCHARGE",
        "SUCTION",
        "CIRCULATION",
        "COOLING",
        "HEATING",
        "CHEMICAL",
        "PRODUCTION",
        "CLOSED",
        "OPEN",
        "RELIEF",
        "VENT",
        "BLOWDOWN",
        "SEAL",
        "LUBE",
        "DISTRIBUTION",
        "COLLECTION",
        "INLET",
        "OUTLET",
        "SEAWATER",
        "PRODUCED",
        "CRUDE",
        "CONDENSATE",
        "FIREWATER",
        "POTABLE",
        "GLYCOL",
        "AMINE",
        "SISTEMA",
        "BOMBA",
        "VASO",
        "TROCADOR",
        "COMPRE",
        "FILTRO",
        "TANQUE",
        "TRATAMENTO",
    ];
    let up = text.to_ascii_uppercase();
    let mut score = 0i32;
    for kw in KEYWORDS {
        if up.contains(kw) {
            score += 4;
        }
    }
    let word_count = up
        .split_whitespace()
        .filter(|w| w.chars().filter(|c| c.is_alphabetic()).count() >= 3)
        .count() as i32;
    score += word_count.clamp(0, 8) * 2;
    score
}

/// Extrai o título do selo (title block — canto inferior direito) da 1ª página de um P&ID.
///
/// Usa duas estratégias determinísticas:
/// 1. Âncora explícita `"TITLE"` / `"DRAWING TITLE"` / `"TÍTULO"` no selo, coletando as
///    1–3 linhas descritivas imediatamente abaixo (ou ao lado direito) na mesma coluna;
/// 2. Fallback espacial no bloco do selo (`x >= 58%`, `y >= 78%`), pontuando o bloco de
///    linhas descritivas com termos de engenharia e maior destaque tipográfico, ignorando
///    números de documento, datas, revisões, escalas e marcas d'água.
pub fn extract_titleblock_title(pages: &[ExtractedPage]) -> Option<String> {
    let page = pages.first()?;
    let pw = page.width;
    let ph = page.height;
    if !pw.is_finite() || !ph.is_finite() || pw <= 10.0 || ph <= 10.0 {
        return None;
    }

    // Collect non-rotated words inside the lower-right titleblock region
    let mut tb_words: Vec<&Word> = page
        .words
        .iter()
        .filter(|w| {
            if w.is_vertical() || w.text.trim().is_empty() {
                return false;
            }
            let cx = (w.b[0] + w.b[2]) * 0.5;
            let cy = (w.b[1] + w.b[3]) * 0.5;
            cx >= pw * 0.52 && cy >= ph * 0.74 && cy <= ph * 0.995
        })
        .collect();
    if tb_words.is_empty() {
        return None;
    }

    tb_words.sort_by(|a, b| {
        let ay = (a.b[1] + a.b[3]) * 0.5;
        let by = (b.b[1] + b.b[3]) * 0.5;
        ay.total_cmp(&by).then_with(|| a.b[0].total_cmp(&b.b[0]))
    });

    // Group words into horizontal lines, then split into column segments on large horizontal gaps
    let mut lines: Vec<Vec<&Word>> = Vec::new();
    for w in tb_words {
        let wy = (w.b[1] + w.b[3]) * 0.5;
        let wh = (w.b[3] - w.b[1]).abs().max(4.0);
        let tol = (wh * 0.65).clamp(3.0, 14.0);
        if let Some(last_line) = lines.last_mut() {
            let ly = last_line
                .iter()
                .map(|lw| (lw.b[1] + lw.b[3]) * 0.5)
                .sum::<f64>()
                / (last_line.len() as f64);
            if (wy - ly).abs() <= tol {
                last_line.push(w);
                continue;
            }
        }
        lines.push(vec![w]);
    }

    let mut segments: Vec<TitleSegment> = Vec::new();
    for mut line in lines {
        line.sort_by(|a, b| a.b[0].total_cmp(&b.b[0]));
        let mut cur_words: Vec<&Word> = Vec::new();
        let flush = |ws: &mut Vec<&Word>, out: &mut Vec<TitleSegment>| {
            if ws.is_empty() {
                return;
            }
            let x0 = ws.iter().map(|w| w.b[0]).fold(f64::INFINITY, f64::min);
            let x1 = ws.iter().map(|w| w.b[2]).fold(f64::NEG_INFINITY, f64::max);
            let y_mid = ws.iter().map(|w| (w.b[1] + w.b[3]) * 0.5).sum::<f64>() / (ws.len() as f64);
            let height = ws
                .iter()
                .map(|w| (w.b[3] - w.b[1]).abs().max(4.0))
                .fold(0.0_f64, f64::max);
            let text = ws
                .iter()
                .map(|w| w.text.trim())
                .filter(|t| !t.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
            if !text.is_empty() {
                out.push(TitleSegment {
                    text,
                    x0,
                    x1,
                    y_mid,
                    height,
                });
            }
            ws.clear();
        };

        for w in line {
            if let Some(prev) = cur_words.last() {
                let prev_chars = prev.text.trim().chars().count().max(1) as f64;
                let char_w = ((prev.b[2] - prev.b[0]).abs() / prev_chars).clamp(3.0, 14.0);
                let gap = w.b[0] - prev.b[2];
                let split_gap = (char_w * 3.8).max(pw * 0.035);
                if gap > split_gap {
                    flush(&mut cur_words, &mut segments);
                }
            }
            cur_words.push(w);
        }
        flush(&mut cur_words, &mut segments);
    }

    // Strategy A: Explicit "TITLE" / "DRAWING TITLE" / "TÍTULO" anchor label inside titleblock
    // (either standalone label or inline-prefixed like "TITLE: PIPING AND INSTRUMENTATION DIAGRAM ...")
    for anchor in &segments {
        let exact_anchor = is_titleblock_anchor_label(&anchor.text);
        let prefixed_anchor = !exact_anchor && is_prefixed_titleblock_anchor(&anchor.text);
        if !exact_anchor && !prefixed_anchor {
            continue;
        }
        // If anchor segment itself carries inline text after "TITLE:", strip boilerplate and use it if descriptive
        if prefixed_anchor {
            if let Some(norm) = normalize_extracted_title(&anchor.text) {
                return Some(norm);
            }
        }
        // First check same-line right-hand value (e.g., "TITLE: FUEL GAS SYSTEM")
        if let Some(inline) = segments.iter().find(|s| {
            (s.y_mid - anchor.y_mid).abs() <= anchor.height.max(8.0) * 0.8
                && s.x0 > anchor.x1 - 2.0
                && s.x0 <= anchor.x1 + pw * 0.08
                && !is_titleblock_noise(&s.text)
        }) {
            if let Some(norm) = normalize_extracted_title(&inline.text) {
                return Some(norm);
            }
        }

        // Collect 1..=3 descriptive lines directly below the anchor in the same titleblock box
        let mut below: Vec<&TitleSegment> = segments
            .iter()
            .filter(|s| {
                s.y_mid > anchor.y_mid + 2.0
                    && s.y_mid <= anchor.y_mid + ph * 0.13
                    && s.x1 >= anchor.x0 - pw * 0.06
                    && s.x0 <= anchor.x1 + pw * 0.18
                    && !is_titleblock_noise(&s.text)
            })
            .collect();
        below.sort_by(|a, b| a.y_mid.total_cmp(&b.y_mid));

        // Skip generic "PIPING AND INSTRUMENTATION DIAGRAM" line when specific lines follow
        let specific: Vec<&TitleSegment> = below
            .iter()
            .copied()
            .filter(|s| !is_generic_pid_subtitle(&s.text))
            .take(3)
            .collect();
        let chosen = if !specific.is_empty() {
            specific
        } else {
            below.into_iter().take(2).collect()
        };
        if !chosen.is_empty() {
            let joined = chosen
                .iter()
                .map(|s| s.text.as_str())
                .collect::<Vec<_>>()
                .join(" - ");
            if let Some(norm) = normalize_extracted_title(&joined) {
                return Some(norm);
            }
        }
    }

    // Strategy B: Spatial fallback inside the titleblock (group stacked title lines by column)
    let mut candidates: Vec<&TitleSegment> = segments
        .iter()
        .filter(|s| {
            let cx = (s.x0 + s.x1) * 0.5;
            cx >= pw * 0.58
                && s.y_mid >= ph * 0.78
                && s.y_mid <= ph * 0.965
                && !is_titleblock_noise(&s.text)
                && !is_generic_pid_subtitle(&s.text)
        })
        .collect();
    if candidates.is_empty() {
        return None;
    }
    candidates.sort_by(|a, b| a.y_mid.total_cmp(&b.y_mid));

    let mut groups: Vec<Vec<&TitleSegment>> = Vec::new();
    for seg in candidates {
        let mut attached = false;
        for grp in &mut groups {
            if grp.len() >= 3 {
                continue;
            }
            let Some(&last) = grp.last() else {
                continue;
            };
            let v_gap = seg.y_mid - last.y_mid;
            let max_v_gap = (last.height.max(seg.height) * 2.6).clamp(14.0, ph * 0.045);
            let h_overlap = seg.x0 <= last.x1 + pw * 0.04 && seg.x1 >= last.x0 - pw * 0.04;
            if v_gap > 1.0 && v_gap <= max_v_gap && h_overlap {
                grp.push(seg);
                attached = true;
                break;
            }
        }
        if !attached {
            groups.push(vec![seg]);
        }
    }

    let mut best: Option<(i32, String)> = None;
    for grp in groups {
        let joined = grp
            .iter()
            .map(|s| s.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        let Some(norm) = normalize_extracted_title(&joined) else {
            continue;
        };
        let avg_h = grp.iter().map(|s| s.height).sum::<f64>() / (grp.len() as f64);
        let avg_y = grp.iter().map(|s| s.y_mid).sum::<f64>() / (grp.len() as f64);
        let mut score = engineering_title_score(&norm);
        score += (avg_h.clamp(4.0, 22.0) * 0.8) as i32;
        if avg_y >= ph * 0.83 && avg_y <= ph * 0.945 {
            score += 6;
        }
        if grp.len() >= 2 {
            score += 4;
        }
        if best.as_ref().is_none_or(|(bs, _)| score > *bs) {
            best = Some((score, norm));
        }
    }

    best.filter(|(score, _)| *score >= 10).map(|(_, t)| t)
}

/// Processa páginas já extraídas (texto + anotações SHX + estatísticas vetoriais) e monta o
/// `Project` juntamente com o diagnóstico detalhado da extração.
pub fn extract_project_from_pages_with_diagnostics(
    name: &str,
    pages: Vec<ExtractedPage>,
) -> Result<(Project, PdfDiagnostics), String> {
    let default_catalog = crate::domain::Catalog::default();
    extract_project_from_pages_labeled_with_catalog(
        name,
        pages,
        "pt; origin=top-left; y=down; pdf_oxide native",
        &default_catalog,
    )
}

/// Variante com etiqueta customizada de origem de coordenadas (ex.: `pdfjs`, `windows-ocr`).
#[cfg(test)]
pub fn extract_project_from_pages_labeled(
    name: &str,
    pages: Vec<ExtractedPage>,
    coordinates_label: &str,
) -> Result<(Project, PdfDiagnostics), String> {
    let default_catalog = crate::domain::Catalog::default();
    extract_project_from_pages_labeled_with_catalog(
        name,
        pages,
        coordinates_label,
        &default_catalog,
    )
}

/// Variante com etiqueta customizada e catálogo de unidades ativo (AUD-M04).
pub fn extract_project_from_pages_labeled_with_catalog(
    name: &str,
    pages: Vec<ExtractedPage>,
    coordinates_label: &str,
    catalog: &crate::domain::Catalog,
) -> Result<(Project, PdfDiagnostics), String> {
    if pages.is_empty() || pages.len() > MAX_PAGES {
        return Err(format!(
            "PDF: expected 1–{MAX_PAGES} pages / esperado 1–{MAX_PAGES} páginas"
        ));
    }
    let resolved_name = if is_filename_like_project_name(name) {
        extract_titleblock_title(&pages).unwrap_or_else(|| name.to_string())
    } else {
        name.to_string()
    };
    let mut p = Project {
        name: resolved_name,
        instruments: vec![],
        review_initialized: false,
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

        // Passo 1: Tags completas em palavra única (incluindo pontuação externa, unit-prefix,
        // sem hífen, estendidas com `/` e continuação de sequência na linha imediatamente abaixo).
        for (i, w) in words.iter().enumerate() {
            if used_words.contains(&i) {
                continue;
            }
            if let Some((mut tag, compound)) = whole_word_tag(&w.text) {
                let mut bbox = w.b;
                let mut raw_text = w.text.clone();
                // Se a tag tem apenas um hífen (`PI-1211`) e logo abaixo existe uma sequência (`05`/`01A`),
                // anexa para não truncar bolhas de 2 linhas no estilo `PI-1211` / `05`.
                if !compound && !w.is_vertical() && tag.matches('-').count() == 1 {
                    if let Some((k, seq, tb)) =
                        find_below_sequence_line(&words, &used_words, i, w, None)
                    {
                        let extended = format!("{tag}-{seq}");
                        if canonical(&extended).is_some() {
                            tag = extended;
                            bbox = [
                                bbox[0].min(tb[0]),
                                bbox[1].min(tb[1]),
                                bbox[2].max(tb[2]),
                                bbox[3].max(tb[3]),
                            ];
                            raw_text.push('\n');
                            raw_text.push_str(&seq);
                            used_words.insert(k);
                        }
                    }
                }
                emit(
                    &mut p,
                    &mut seen,
                    tag,
                    PdfSource {
                        page: page_idx_1,
                        bbox,
                        page_size: size,
                        coordinates: coordinates_label.into(),
                        raw_text,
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

        // Passo 2: Tags horizontais separadas por espaço na mesma linha (`PSV 2482-01A`, `LG/LIT 3326-17`, `PI 05`).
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
                    && w.b[0] - prev.b[2] >= -0.25 * h
                    && w.b[0] - prev.b[2] <= 2.0 * h
                    && looks_like_line_number(&prev.text)
            });
            if preceded_by_line {
                continue;
            }

            let prefix_clean = strip_wrapper_punct(&w.text).to_ascii_uppercase();
            let known_prefix = KNOWN_INDUSTRIAL_PREFIXES.contains(&prefix_clean.as_str());

            let best_right = words
                .iter()
                .enumerate()
                .filter(|&(j, n)| {
                    if j == i || used_words.contains(&j) || n.is_vertical() {
                        return false;
                    }
                    let gap = n.b[0] - w.b[2];
                    let valid_num = numeric(&n.text)
                        || (known_prefix && gap <= 1.35 * h && numeric_bubble(&n.text));
                    valid_num
                        && (n.cy() - w.cy()).abs() <= 0.48 * h
                        && gap >= -0.25 * h
                        && gap <= 2.2 * h
                        && n.h() >= 0.50 * h
                        && n.h() <= 1.85 * h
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
                let prefix = strip_wrapper_punct(&w.text).to_ascii_uppercase();
                let num = strip_wrapper_punct(&n.text).to_ascii_uppercase();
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
                        coordinates: coordinates_label.into(),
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

        // Passo 3: Associação espacial global gulosa (matching bipartido de distância mínima)
        // para bolhas divididas (verticais 2 ou 3 linhas + rotacionadas 90°/270°).
        //
        // Diferente do filtro antigo `1.35` que descartava bolhas vizinhas em painéis DCS densos
        // (ex.: `PI/1211-05` ao lado de `TI/1211-15`), o matching bipartido só rejeita empates
        // genuinamente sobrepostos quando o rival NÃO possui outro parceiro mais próximo.
        let numbers: Vec<usize> = words
            .iter()
            .enumerate()
            .filter(|&(idx, w)| !used_words.contains(&idx) && numeric_bubble(&w.text))
            .map(|(idx, _)| idx)
            .collect();
        if numbers.len() > 10_000 {
            return Err("PDF: too many numeric IDs on one page".into());
        }

        let mut edges: Vec<(usize, usize, f64, bool)> = Vec::new();
        for (i, w) in words.iter().enumerate() {
            if used_words.contains(&i) {
                continue;
            }
            let is_equip_single = is_single_letter_equip_prefix(&w.text);
            if !is_valid_bubble_prefix(&w.text) && !is_equip_single {
                continue;
            }
            let rotated = w.is_vertical();
            let scale = if rotated { w.w() } else { w.h() };
            if scale <= 0.0 {
                continue;
            }

            for &j in &numbers {
                if j == i {
                    continue;
                }
                let n = &words[j];
                if n.is_vertical() != rotated {
                    continue;
                }
                let is_long_num = numeric(&n.text);
                // Prefixos de equipamento de 1 letra (`P`, `V`, `E`, `K`) exigem número de 3+ dígitos
                // (`101`, `101A`, `201A/B`) para não casarem com dígitos curtos de tabela/notas.
                if is_equip_single && !is_long_num {
                    continue;
                }
                if rotated {
                    let dx = (n.cx() - w.cx()).abs();
                    let dy = (n.cy() - w.cy()).abs();
                    let max_dy = (1.8 * scale).max((w.h() + n.h()) * 0.65);
                    if dx >= 0.25 * scale
                        && dx <= 4.0 * scale
                        && dy <= max_dy
                        && n.w() >= 0.40 * scale
                        && n.w() <= 2.5 * scale
                    {
                        let dist = ((dy * 2.0).powi(2) + dx.powi(2)).sqrt();
                        edges.push((i, j, dist, true));
                    }
                } else {
                    let dy = n.cy() - w.cy();
                    let dx = (n.cx() - w.cx()).abs();
                    let max_dy = if is_long_num {
                        4.2 * scale
                    } else {
                        3.0 * scale
                    };
                    let max_dx = if is_long_num {
                        (1.8 * scale).max((w.w() + n.w()) * 0.65)
                    } else {
                        (1.4 * scale).max((w.w() + n.w()) * 0.55)
                    };
                    if dy >= 0.25 * scale
                        && dy <= max_dy
                        && dx <= max_dx
                        && n.h() >= 0.40 * scale
                        && n.h() <= 2.5 * scale
                    {
                        // Penaliza deslocamento horizontal (`dx * 2.0`) para priorizar sempre
                        // o número alinhado diretamente abaixo do prefixo dentro da mesma bolha.
                        let dist = ((dx * 2.0).powi(2) + dy.powi(2)).sqrt();
                        edges.push((i, j, dist, false));
                    }
                }
            }
        }

        // Pré-calcula melhor distância de cada prefixo e cada número para distinguir bolhas
        // vizinhas válidas de sobreposições genuinamente ambíguas no mesmo ponto.
        let mut by_prefix: HashMap<usize, Vec<(usize, f64)>> = HashMap::new();
        let mut by_number: HashMap<usize, Vec<(usize, f64)>> = HashMap::new();
        for &(i, j, dist, _) in &edges {
            by_prefix.entry(i).or_default().push((j, dist));
            by_number.entry(j).or_default().push((i, dist));
        }
        for list in by_prefix.values_mut() {
            list.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
        }
        for list in by_number.values_mut() {
            list.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
        }

        let mut ambiguous_prefixes: HashSet<usize> = HashSet::new();
        let mut ambiguous_numbers: HashSet<usize> = HashSet::new();
        for (&i, cands) in &by_prefix {
            if cands.len() >= 2 && cands[1].1 <= cands[0].1 * 1.15 {
                // Só é ambíguo se o rival `cands[1].0` NÃO tiver outro prefixo estritamente mais próximo.
                let rival_num = cands[1].0;
                let rival_has_own_owner = by_number
                    .get(&rival_num)
                    .and_then(|owners| owners.first())
                    .is_some_and(|&(best_p, best_d)| best_p != i && best_d < cands[1].1 * 0.92);
                if !rival_has_own_owner {
                    ambiguous_prefixes.insert(i);
                }
            }
        }
        for (&j, owners) in &by_number {
            if owners.len() >= 2 && owners[1].1 <= owners[0].1 * 1.15 {
                let rival_pref = owners[1].0;
                let rival_has_own_num = by_prefix
                    .get(&rival_pref)
                    .and_then(|cands| cands.first())
                    .is_some_and(|&(best_n, best_d)| best_n != j && best_d < owners[1].1 * 0.92);
                if !rival_has_own_num {
                    ambiguous_numbers.insert(j);
                }
            }
        }

        edges.sort_by(|a, b| {
            a.2.partial_cmp(&b.2)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.0.cmp(&b.0))
                .then_with(|| a.1.cmp(&b.1))
        });

        let mut matched_pairs: Vec<(usize, usize, bool)> = Vec::new();
        let mut matched_pref: HashSet<usize> = HashSet::new();
        let mut matched_num: HashSet<usize> = HashSet::new();
        for (i, j, _dist, rotated) in edges {
            if ambiguous_prefixes.contains(&i)
                || ambiguous_numbers.contains(&j)
                || matched_pref.contains(&i)
                || matched_num.contains(&j)
            {
                continue;
            }
            matched_pref.insert(i);
            matched_num.insert(j);
            matched_pairs.push((i, j, rotated));
        }

        for (pref_i, j, rotated) in matched_pairs {
            if used_words.contains(&pref_i) || used_words.contains(&j) {
                continue;
            }
            let w = &words[pref_i];
            let n = &words[j];
            let prefix = strip_wrapper_punct(&w.text).to_ascii_uppercase();
            let mut suffix = strip_wrapper_punct(&n.text).to_ascii_uppercase();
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
                if let Some((k, seq, tb)) =
                    find_below_sequence_line(&words, &used_words, j, n, Some(pref_i))
                {
                    if !matched_num.contains(&k) {
                        let candidate_suffix = format!("{suffix}-{seq}");
                        if canonical(&format!("PIT-{candidate_suffix}")).is_some() {
                            suffix = candidate_suffix;
                            merged_bbox = [
                                merged_bbox[0].min(tb[0]),
                                merged_bbox[1].min(tb[1]),
                                merged_bbox[2].max(tb[2]),
                                merged_bbox[3].max(tb[3]),
                            ];
                            raw_text.push('\n');
                            raw_text.push_str(&seq);
                            used_words.insert(k);
                        }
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
                    coordinates: coordinates_label.into(),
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

        // Passo final da página: associa unidades de engenharia explícitas, indicadores de alarme
        // (L, LL, H, HH, PAH, PAHH, PAL, PALL, etc.) e chamadas de segurança (PSD, ESD, F&G)
        // escritos próximos às bolhas no P&ID.
        attach_nearby_pdf_units(&mut p, page_idx_1, size, &words, &used_words, catalog);
        attach_nearby_pdf_alarms_and_safety(&mut p, page_idx_1, size, &words, &used_words);
    }
    propagate_same_loop_alarms(&mut p, None);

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

/// Reconhece uma unidade de engenharia explícita (canônica ou alias do catálogo padrão) em um
/// token ou par de tokens do P&ID, rejeitando letras isoladas ambíguas (`A`, `V`, `K`, `m`, `s`, `h`)
/// quando não vierem acompanhadas de valor numérico.
fn match_explicit_pdf_unit(
    token: &str,
    preceded_by_number: bool,
    catalog: &crate::domain::Catalog,
) -> Option<String> {
    let trimmed = token
        .trim()
        .trim_matches(|c: char| matches!(c, '(' | ')' | '[' | ']' | ',' | ';' | ':' | '.'));
    if trimmed.is_empty() {
        return None;
    }
    // Check direct unit token first, then split attached numeric prefix (e.g., "15barg", "80°C", "100%")
    let (candidate, has_num) = if let Some(u) = catalog.normalize(trimmed) {
        (u, preceded_by_number)
    } else {
        let idx = trimmed
            .find(|c: char| !c.is_ascii_digit() && c != '.' && c != ',' && c != '-' && c != '+')?;
        if idx == 0 {
            return None;
        }
        let num_part = &trimmed[..idx];
        if !num_part.chars().any(|c| c.is_ascii_digit()) {
            return None;
        }
        let unit_part = trimmed[idx..].trim();
        (catalog.normalize(unit_part)?, true)
    };
    if candidate.is_empty() {
        return None;
    }
    // Single-letter units (A, V, K, m, s, h) are too ambiguous on P&IDs unless next to a number
    let ambiguous_short = matches!(candidate.as_str(), "A" | "V" | "K" | "m" | "s" | "hrs");
    if ambiguous_short && !has_num {
        return None;
    }
    Some(candidate)
}

/// Reaproveita os extratores espaciais de unidades, alarmes e dicas PSD/ESD para entidades CAD (DXF/DWG)
/// projetadas em um espaço Y-down (`page_size`), sem persistir `pdf_sources` artificiais (`AUD-H09`).
pub(crate) fn enrich_cad_project_from_spatial_words(
    project: &mut Project,
    page_size: [f64; 2],
    words: &[Word],
    used_words: &HashSet<usize>,
    catalog: &crate::domain::Catalog,
    inst_coords_norm: &[(usize, [f64; 4])],
) {
    for &(idx, bbox) in inst_coords_norm {
        if let Some(inst) = project.instruments.get_mut(idx) {
            if inst.pdf_sources.is_empty() {
                inst.pdf_sources.push(PdfSource {
                    page: 1,
                    page_size,
                    bbox,
                    method: "cad-spatial-temp".to_string(),
                    raw_text: inst.tag.clone(),
                    coordinates: "cad-norm".to_string(),
                });
            }
        }
    }
    attach_nearby_pdf_units(project, 1, page_size, words, used_words, catalog);
    attach_nearby_pdf_alarms_and_safety(project, 1, page_size, words, used_words);
    // Seed intrinsic alarms from dedicated alarm/switch CAD tags (PAHH/PALL/PSHH/etc.)
    // and propagate across same-loop transmitters/indicators (V157-M09).
    for inst in &mut project.instruments {
        if inst.decision == crate::domain::ReviewDecision::Rejected {
            continue;
        }
        let codes = pid_pipeline::infer_tag_alarm_codes(&inst.tag);
        if !codes.is_empty() {
            let mut al = pid_tags::AlarmLimits::default();
            for code in codes {
                match code.as_str() {
                    "LL" => al.ll = Some(pid_tags::AlarmLimit::Configured),
                    "L" => al.l = Some(pid_tags::AlarmLimit::Configured),
                    "H" => al.h = Some(pid_tags::AlarmLimit::Configured),
                    "HH" => al.hh = Some(pid_tags::AlarmLimit::Configured),
                    _ => {}
                }
            }
            merge_alarm_limits(&mut inst.alarms, Some(al));
        }
    }
    propagate_same_loop_alarms(project, None);
    for inst in &mut project.instruments {
        inst.pdf_sources.retain(|s| s.method != "cad-spatial-temp");
    }
}

fn attach_nearby_pdf_units(
    project: &mut Project,
    page_idx_1: usize,
    page_size: [f64; 2],
    words: &[Word],
    used_words: &HashSet<usize>,
    catalog: &crate::domain::Catalog,
) {
    let scale = (page_size[0].max(page_size[1]) / 1000.0).clamp(1.0, 5.0);
    let mut unit_tokens: Vec<(String, f64, f64)> = Vec::new();

    let mut skip_next = false;
    for (idx, w) in words.iter().enumerate() {
        if skip_next {
            skip_next = false;
            continue;
        }
        if used_words.contains(&idx) || w.is_vertical() {
            continue;
        }
        let text = w.text.trim();
        if text.is_empty() {
            continue;
        }
        let cx = (w.b[0] + w.b[2]) * 0.5;
        let cy = (w.b[1] + w.b[3]) * 0.5;
        let prev_is_num = idx > 0 && {
            let pw = &words[idx - 1];
            let same_line = (((pw.b[1] + pw.b[3]) * 0.5) - cy).abs() <= 8.0 * scale;
            let close_x = w.b[0] >= pw.b[2] - 2.0 * scale && w.b[0] - pw.b[2] <= 18.0 * scale;
            same_line
                && close_x
                && pw
                    .text
                    .trim()
                    .chars()
                    .all(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '-' | '+'))
                && pw.text.trim().chars().any(|c| c.is_ascii_digit())
        };

        // Check two-word compound units first (e.g., "bar g", "deg C", "mm/s rms", "mm/s pk")
        let mut matched_pair = false;
        if idx + 1 < words.len()
            && !used_words.contains(&(idx + 1))
            && !words[idx + 1].is_vertical()
        {
            let nw = &words[idx + 1];
            let same_line = (((nw.b[1] + nw.b[3]) * 0.5) - cy).abs() <= 8.0 * scale;
            let close_x = nw.b[0] >= w.b[2] - 2.0 * scale && nw.b[0] - w.b[2] <= 16.0 * scale;
            if same_line && close_x {
                let pair = format!("{text} {}", nw.text.trim());
                if let Some(unit) = match_explicit_pdf_unit(&pair, prev_is_num, catalog) {
                    let pcx = (w.b[0] + nw.b[2]) * 0.5;
                    unit_tokens.push((unit, pcx, cy));
                    matched_pair = true;
                    skip_next = true;
                }
            }
        }
        if !matched_pair {
            if let Some(unit) = match_explicit_pdf_unit(text, prev_is_num, catalog) {
                unit_tokens.push((unit, cx, cy));
            }
        }
    }

    if unit_tokens.is_empty() {
        return;
    }

    for inst in &mut project.instruments {
        if !inst.unit.is_empty() {
            continue;
        }
        // Skip valves/actuators and obvious discrete switches when attaching nearby text units
        let tag_up = inst.tag.to_ascii_uppercase();
        let pref = tag_up
            .split('-')
            .find(|seg| seg.chars().all(|c| c.is_ascii_alphabetic()))
            .unwrap_or("");
        if pref.ends_with('V') || matches!(pref, "ZSO" | "ZSC" | "HS" | "XS" | "XA") {
            continue;
        }
        let Some(src) = inst.pdf_sources.iter().find(|s| s.page == page_idx_1) else {
            continue;
        };
        let icx = (src.bbox[0] + src.bbox[2]) * 0.5;
        let icy = (src.bbox[1] + src.bbox[3]) * 0.5;

        let mut best: Option<(f64, &str)> = None;
        for (unit, ux, uy) in &unit_tokens {
            let dx = ux - icx;
            let dy = uy - icy;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist <= 72.0 * scale && dx.abs() <= 68.0 * scale && dy.abs() <= 48.0 * scale {
                // Slight preference for units placed directly to the right or below the tag bubble
                let bias = if dx >= -10.0 * scale && dy >= -10.0 * scale {
                    0.85
                } else {
                    1.0
                };
                let score = dist * bias;
                if best.is_none_or(|(bd, _)| score < bd) {
                    best = Some((score, unit.as_str()));
                }
            }
        }
        if let Some((_, unit)) = best {
            inst.unit = unit.to_string();
            if inst.assignment_source.is_empty() {
                inst.assignment_source = "pdf_drawing".to_string();
            }
        }
    }
}

#[derive(Debug, Clone)]
struct NearbyAlarmCallout {
    limits: pid_tags::AlarmLimits,
    var_filter: Option<char>,
    cx: f64,
    cy: f64,
    max_dx: f64,
    max_dy: f64,
}

fn parse_optional_setpoint_number(raw: &str) -> Option<f64> {
    let trimmed = raw
        .trim()
        .trim_matches(|c: char| matches!(c, '(' | ')' | '[' | ']' | ',' | ';' | ':' | '='));
    if trimmed.is_empty() || !trimmed.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    let norm = if trimmed.contains(',') && !trimmed.contains('.') {
        trimmed.replace(',', ".")
    } else {
        trimmed.to_string()
    };
    norm.parse::<f64>().ok().filter(|v| v.is_finite())
}

fn parse_single_alarm_code(code: &str) -> Option<(&'static str, Option<char>, bool)> {
    let up = code.trim().to_ascii_uppercase();
    match up.as_str() {
        "LL" => return Some(("LL", None, true)),
        "HH" => return Some(("HH", None, true)),
        "L" => return Some(("L", None, false)),
        "H" => return Some(("H", None, false)),
        "ALL" | "SLL" => return Some(("LL", None, true)),
        "AHH" | "SHH" => return Some(("HH", None, true)),
        "AL" | "SL" => return Some(("L", None, true)),
        "AH" | "SH" => return Some(("H", None, true)),
        _ => {}
    }
    if up.len() < 3 || up.starts_with("ZS") || up.starts_with("HS") || up.ends_with('V') {
        return None;
    }
    let var_char = up.chars().next().filter(|c| c.is_ascii_alphabetic());
    if up.ends_with("AHH") || up.ends_with("SHH") {
        Some(("HH", var_char, true))
    } else if up.ends_with("ALL") || up.ends_with("SLL") {
        Some(("LL", var_char, true))
    } else if up.ends_with("AH") || up.ends_with("SH") {
        Some(("H", var_char, true))
    } else if up.ends_with("AL") || up.ends_with("SL") {
        Some(("L", var_char, true))
    } else {
        None
    }
}

fn parse_pdf_alarm_callout_token(
    raw: &str,
    trailing_num: Option<f64>,
) -> Option<(pid_tags::AlarmLimits, Option<char>, bool, bool)> {
    let cleaned = raw
        .trim()
        .trim_matches(|c: char| matches!(c, '(' | ')' | '[' | ']' | ',' | ';'));
    if cleaned.is_empty() {
        return None;
    }
    let (code_part, inline_val) = if let Some((lhs, rhs)) = cleaned.split_once(['=', ':']) {
        (lhs.trim(), parse_optional_setpoint_number(rhs))
    } else {
        (cleaned, None)
    };
    let parts: Vec<&str> = code_part
        .split(['/', '+'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    if parts.is_empty() || parts.len() > 4 {
        return None;
    }

    let mut limits = pid_tags::AlarmLimits::default();
    let mut var_filter: Option<char> = None;
    let mut all_explicit = true;
    for p in &parts {
        let (lvl, vf, is_explicit) = parse_single_alarm_code(p)?;
        if let Some(c) = vf {
            if var_filter.is_some_and(|prev| prev != c) {
                return None;
            }
            var_filter = Some(c);
        }
        if !is_explicit && parts.len() == 1 {
            all_explicit = false;
        }
        let lim_val = if parts.len() == 1 {
            inline_val
                .or(trailing_num)
                .map(pid_tags::AlarmLimit::Value)
                .unwrap_or(pid_tags::AlarmLimit::Configured)
        } else {
            pid_tags::AlarmLimit::Configured
        };
        match lvl {
            "LL" => limits.ll = Some(lim_val),
            "L" => limits.l = Some(lim_val),
            "H" => limits.h = Some(lim_val),
            "HH" => limits.hh = Some(lim_val),
            _ => {}
        }
    }
    let consumed_trailing = parts.len() == 1 && inline_val.is_none() && trailing_num.is_some();
    Some((limits, var_filter, all_explicit, consumed_trailing))
}

fn parse_pdf_safety_callout_token(raw: &str) -> Option<pid_pipeline::SafetyFunction> {
    let up = raw
        .trim()
        .trim_matches(|c: char| matches!(c, '(' | ')' | '[' | ']' | ',' | ';' | ':' | '.'))
        .to_ascii_uppercase();
    match up.as_str() {
        "ESD" | "ESD-1" | "ESD-2" | "ESD-01" | "ESD-02" | "ESD1" | "ESD2" | "ESD-0" => {
            Some(pid_pipeline::SafetyFunction::Esd)
        }
        "PSD" | "PSD-1" | "PSD-2" | "PSD-01" | "PSD-02" | "PSD1" | "PSD2" | "SIS" => {
            Some(pid_pipeline::SafetyFunction::Psd)
        }
        "FGS" | "F&G" => Some(pid_pipeline::SafetyFunction::Fgs),
        _ => None,
    }
}

fn attach_nearby_pdf_alarms_and_safety(
    project: &mut Project,
    page_idx_1: usize,
    page_size: [f64; 2],
    words: &[Word],
    used_words: &HashSet<usize>,
) {
    let pw = page_size[0];
    let ph = page_size[1];
    let scale = (pw.max(ph) / 1000.0).clamp(1.0, 5.0);
    let mut alarm_callouts: Vec<NearbyAlarmCallout> = Vec::new();
    let mut safety_callouts: Vec<(pid_pipeline::SafetyFunction, f64, f64)> = Vec::new();

    let mut skip_next = false;
    for (idx, w) in words.iter().enumerate() {
        if skip_next {
            skip_next = false;
            continue;
        }
        if used_words.contains(&idx) || w.is_vertical() {
            continue;
        }
        let text = w.text.trim();
        if text.is_empty() {
            continue;
        }
        let cx = (w.b[0] + w.b[2]) * 0.5;
        let cy = (w.b[1] + w.b[3]) * 0.5;

        // Ignore drawing border grid markers and right-hand titleblock/general-notes legend area
        if pw > 300.0 && ph > 300.0 {
            let border = 36.0 * scale;
            let near_border =
                cx <= border || cx >= pw - border || cy <= border || cy >= ph - border;
            let in_titleblock = cx >= pw * 0.52 && cy >= ph * 0.74;
            let in_notes_column = pw >= 1000.0 && cx >= pw * 0.82 && cy < ph * 0.74;
            if near_border || in_titleblock || in_notes_column {
                continue;
            }
        }

        if let Some(sf) = parse_pdf_safety_callout_token(text) {
            safety_callouts.push((sf, cx, cy));
            continue;
        }

        let next_num = if idx + 1 < words.len()
            && !used_words.contains(&(idx + 1))
            && !words[idx + 1].is_vertical()
        {
            let nw = &words[idx + 1];
            let same_line = (((nw.b[1] + nw.b[3]) * 0.5) - cy).abs() <= 8.0 * scale;
            let close_x = nw.b[0] >= w.b[2] - 2.0 * scale && nw.b[0] - w.b[2] <= 18.0 * scale;
            if same_line && close_x {
                parse_optional_setpoint_number(&nw.text)
            } else {
                None
            }
        } else {
            None
        };

        if let Some((limits, var_filter, is_explicit, consumed_next)) =
            parse_pdf_alarm_callout_token(text, next_num)
        {
            if consumed_next {
                skip_next = true;
            }
            let (max_dx, max_dy) = if is_explicit {
                (76.0 * scale, 50.0 * scale)
            } else {
                // Single-letter H / L callouts only bind within tight edge distance of an instrument bubble
                (34.0 * scale, 24.0 * scale)
            };
            alarm_callouts.push(NearbyAlarmCallout {
                limits,
                var_filter,
                cx,
                cy,
                max_dx,
                max_dy,
            });
        }
    }

    // 1. Bind each alarm callout to its nearest compatible analog/switch instrument on the page
    for callout in alarm_callouts {
        let mut best_idx: Option<(f64, usize)> = None;
        for (i_idx, inst) in project.instruments.iter().enumerate() {
            let (_, letters, _) = pid_pipeline::extract_isa_parts(&inst.tag);
            if letters.is_empty()
                || letters.len() == 1
                || letters.ends_with('V')
                || matches!(
                    letters.as_str(),
                    "FE" | "FO" | "RO" | "ZSO" | "ZSC" | "HS" | "TW" | "TE"
                )
            {
                continue;
            }
            if let Some(req_var) = callout.var_filter {
                if !letters.starts_with(req_var) {
                    continue;
                }
            }
            let Some(src) = inst.pdf_sources.iter().find(|s| s.page == page_idx_1) else {
                continue;
            };
            let edge_dx = (callout.cx - src.bbox[2])
                .max(src.bbox[0] - callout.cx)
                .max(0.0);
            let edge_dy = (callout.cy - src.bbox[3])
                .max(src.bbox[1] - callout.cy)
                .max(0.0);
            if edge_dx <= callout.max_dx && edge_dy <= callout.max_dy {
                let icx = (src.bbox[0] + src.bbox[2]) * 0.5;
                let icy = (src.bbox[1] + src.bbox[3]) * 0.5;
                let center_dist = ((callout.cx - icx).powi(2) + (callout.cy - icy).powi(2)).sqrt();
                let score = edge_dx.hypot(edge_dy) + center_dist * 0.05;
                if best_idx.is_none_or(|(bd, _)| score < bd) {
                    best_idx = Some((score, i_idx));
                }
            }
        }
        if let Some((_, win_idx)) = best_idx {
            merge_alarm_limits(
                &mut project.instruments[win_idx].alarms,
                Some(callout.limits),
            );
        }
    }

    // 2. Bind each PSD / ESD / F&G callout as a non-confirming pending suggestion (SEG-P01)
    for (sf, sx, sy) in safety_callouts {
        let mut best_idx: Option<(f64, usize)> = None;
        for (i_idx, inst) in project.instruments.iter().enumerate() {
            let (_, letters, _) = pid_pipeline::extract_isa_parts(&inst.tag);
            if letters.len() <= 1 || matches!(letters.as_str(), "FE" | "FO" | "RO" | "PG" | "TG") {
                continue;
            }
            let Some(src) = inst.pdf_sources.iter().find(|s| s.page == page_idx_1) else {
                continue;
            };
            let edge_dx = (sx - src.bbox[2]).max(src.bbox[0] - sx).max(0.0);
            let edge_dy = (sy - src.bbox[3]).max(src.bbox[1] - sy).max(0.0);
            if edge_dx <= 90.0 * scale && edge_dy <= 60.0 * scale {
                let icx = (src.bbox[0] + src.bbox[2]) * 0.5;
                let icy = (src.bbox[1] + src.bbox[3]) * 0.5;
                let center_dist = ((sx - icx).powi(2) + (sy - icy).powi(2)).sqrt();
                let score = edge_dx.hypot(edge_dy) + center_dist * 0.05;
                if best_idx.is_none_or(|(bd, _)| score < bd) {
                    best_idx = Some((score, i_idx));
                }
            }
        }
        if let Some((_, win_idx)) = best_idx {
            let suggested = pid_pipeline::SafetyClassification::suggested(
                sf,
                Some(
                    "Sinal de segurança detectado próximo ao tag no desenho P&ID — requer confirmação humana (SEG-P01)"
                        .into(),
                ),
            );
            merge_pending_safety(&mut project.instruments[win_idx].safety, suggested);
        }
    }
}

/// Propaga níveis de alarme (`LL`, `L`, `H`, `HH`) de tags dedicados de alarme/chave (`PAHH-1161-15`,
/// `PAL-1161-15`, `PSHH-1161-15`, etc.) para o transmissor/indicador/controlador irmão da mesma malha
/// (`PIT-1161-15`, `PI-1161-15`, `PIC-1161-15`), preservando `SEG-P01` (nunca altera `safety`).
/// Quando `eligible_indices` é `Some`, só propaga para índices recém-adicionados/alterados (AUD-H06).
fn propagate_same_loop_alarms(
    project: &mut Project,
    eligible_indices: Option<&HashSet<usize>>,
) -> bool {
    let mut by_loop: HashMap<(Option<String>, char, String), pid_tags::AlarmLimits> =
        HashMap::new();
    for inst in &project.instruments {
        if inst.decision == crate::domain::ReviewDecision::Rejected {
            continue;
        }
        let Some(ref al) = inst.alarms else {
            continue;
        };
        if !al.has_any() {
            continue;
        }
        let (area, letters, suffix) = pid_pipeline::extract_isa_parts(&inst.tag);
        if suffix.is_empty()
            || letters.len() < 3
            || letters.starts_with("ZS")
            || letters.starts_with("HS")
            || letters.ends_with('V')
        {
            continue;
        }
        let is_alarm_or_switch = letters.ends_with("AHH")
            || letters.ends_with("ALL")
            || letters.ends_with("AH")
            || letters.ends_with("AL")
            || letters.ends_with("SHH")
            || letters.ends_with("SLL")
            || letters.ends_with("SH")
            || letters.ends_with("SL");
        if !is_alarm_or_switch {
            continue;
        }
        let Some(var_c) = letters.chars().next() else {
            continue;
        };
        let entry = by_loop.entry((area, var_c, suffix)).or_default();
        let mut opt = Some(entry.clone());
        merge_alarm_limits(&mut opt, Some(al.clone()));
        if let Some(merged) = opt {
            *entry = merged;
        }
    }
    if by_loop.is_empty() {
        return false;
    }
    let touched_loops: HashSet<(Option<String>, char, String)> = eligible_indices
        .map(|set| {
            set.iter()
                .filter_map(|&idx| project.instruments.get(idx))
                .filter_map(|inst| {
                    let (area, letters, suffix) = pid_pipeline::extract_isa_parts(&inst.tag);
                    let var_c = letters.chars().next()?;
                    (!suffix.is_empty()).then_some((area, var_c, suffix))
                })
                .collect()
        })
        .unwrap_or_default();
    let mut mutated = false;
    for (idx, inst) in project.instruments.iter_mut().enumerate() {
        if inst.decision == crate::domain::ReviewDecision::Rejected {
            continue;
        }
        let (area, letters, suffix) = pid_pipeline::extract_isa_parts(&inst.tag);
        if suffix.is_empty() || letters.len() < 2 || letters.ends_with('V') {
            continue;
        }
        let is_primary_loop_tag = letters.ends_with('I')
            || letters.ends_with("IT")
            || letters.ends_with('T')
            || letters.ends_with("IC")
            || letters.ends_with('C');
        if !is_primary_loop_tag {
            continue;
        }
        let Some(var_c) = letters.chars().next() else {
            continue;
        };
        let loop_key = (area, var_c, suffix);
        if let Some(set) = eligible_indices {
            let in_touched_loop = touched_loops.contains(&loop_key)
                && !inst.assignment_source.eq_ignore_ascii_case("manual");
            if !set.contains(&idx) && !in_touched_loop {
                continue;
            }
        }
        if let Some(loop_alarms) = by_loop.get(&loop_key) {
            if merge_alarm_limits(&mut inst.alarms, Some(loop_alarms.clone())) {
                mutated = true;
            }
        }
    }
    mutated
}

/// Mescla instrumentos recém-extraídos (ex.: via camada `pdf.js` ou OCR nativo em tiles) no
/// `Project` ativo sem duplicar tags ou ocorrências espaciais já existentes.
/// Retorna `(added_tags, mutated)` para que `apply_augmented_project` invalide caches e salve
/// mesmo quando apenas unidades/alarmes/segurança/coordenadas de tags existentes mudam (AUD-H02/H06).
pub fn merge_extracted_into_project(target: &mut Project, incoming: Project) -> (usize, bool) {
    let mut mutated = false;
    if is_filename_like_project_name(&target.name)
        && !incoming.name.trim().is_empty()
        && !is_filename_like_project_name(&incoming.name)
    {
        target.name = incoming.name;
        mutated = true;
    }
    let mut index_by_key: HashMap<String, usize> = target
        .instruments
        .iter()
        .enumerate()
        .map(|(idx, inst)| (pid_pipeline::normalize_tag_canonical(&inst.tag), idx))
        .collect();
    let mut added_tags = 0usize;
    let mut touched_indices: HashSet<usize> = HashSet::new();

    for inst in incoming.instruments {
        let key = pid_pipeline::normalize_tag_canonical(&inst.tag);
        if let Some(&existing_idx) = index_by_key.get(&key) {
            let existing = &mut target.instruments[existing_idx];
            if existing.decision == crate::domain::ReviewDecision::Rejected {
                continue;
            }
            if existing.unit.is_empty() && !inst.unit.is_empty() {
                existing.unit = inst.unit;
                if existing.assignment_source.is_empty() {
                    existing.assignment_source = inst.assignment_source.clone();
                }
                mutated = true;
                touched_indices.insert(existing_idx);
            }
            if existing.description.is_empty() && !inst.description.is_empty() {
                existing.description = inst.description;
                mutated = true;
                touched_indices.insert(existing_idx);
            }
            if existing.function.is_empty() && !inst.function.is_empty() {
                existing.function = inst.function;
                mutated = true;
                touched_indices.insert(existing_idx);
            }
            if existing.x.is_none() && inst.x.is_some() {
                existing.x = inst.x;
                mutated = true;
            }
            if existing.y.is_none() && inst.y.is_some() {
                existing.y = inst.y;
                mutated = true;
            }
            if merge_alarm_limits(&mut existing.alarms, inst.alarms) {
                mutated = true;
                touched_indices.insert(existing_idx);
            }
            if merge_pending_safety(&mut existing.safety, inst.safety) {
                mutated = true;
                touched_indices.insert(existing_idx);
            }
            for src in inst.pdf_sources {
                let dup_loc = existing.pdf_sources.iter().any(|s| {
                    s.page == src.page
                        && ((s.bbox[0] + s.bbox[2]) * 0.5 - (src.bbox[0] + src.bbox[2]) * 0.5).abs()
                            <= 12.0
                        && ((s.bbox[1] + s.bbox[3]) * 0.5 - (src.bbox[1] + src.bbox[3]) * 0.5).abs()
                            <= 12.0
                });
                if !dup_loc {
                    existing.pdf_sources.push(src);
                    mutated = true;
                }
            }
        } else {
            if target.instruments.len() >= MAX_CANDIDATES {
                continue;
            }
            let new_idx = target.instruments.len();
            index_by_key.insert(key, new_idx);
            target.instruments.push(inst);
            added_tags += 1;
            mutated = true;
            touched_indices.insert(new_idx);
        }
    }
    if !touched_indices.is_empty() && propagate_same_loop_alarms(target, Some(&touched_indices)) {
        mutated = true;
    }
    (added_tags, mutated)
}

/// Processa páginas já extraídas (texto + estatísticas vetoriais) e monta o `Project`.
#[cfg(test)]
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
        let mut words = spans_to_words(&spans, (mx0, my0), (raw_w, raw_h), rotation);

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
    let default_catalog = crate::domain::Catalog::default();
    import_bytes_with_diagnostics_and_catalog(name, bytes, &default_catalog)
}

/// Variante que aceita o catálogo ativo de unidades do usuário (AUD-M04) e evita leitura duplicada do PDF (AUD-M06).
pub fn import_bytes_with_diagnostics_and_catalog(
    name: &str,
    bytes: Vec<u8>,
    catalog: &crate::domain::Catalog,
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
    extract_project_from_pages_labeled_with_catalog(
        name,
        pages,
        "pt; origin=top-left; y=down; pdf_oxide native",
        catalog,
    )
}

/// Importa um PDF diretamente a partir de bytes em memória usando `pdf_oxide` (Rust puro).
#[cfg(test)]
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
#[cfg(test)]
pub fn import(path: &Path) -> Result<Project, String> {
    import_with_diagnostics(path).map(|(p, _)| p)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(text: &str, x: f64, y: f64) -> Word {
        Word {
            text: text.into(),
            b: [x, y, x + 12.0, y + 6.0],
            rotated: None,
        }
    }

    fn word_box(text: &str, x0: f64, y0: f64, x1: f64, y1: f64) -> Word {
        Word {
            text: text.into(),
            b: [x0, y0, x1, y1],
            rotated: None,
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
        // Simula PDF AutoCAD com texto TrueType (`VES-2420C`) + comentários SHX em `/Annots`
        // (UTF-8 multiline e UTF-16BE `<FEFF...>`, como no AutoCAD `PDFSHX=1`).
        let stream = "BT /F1 12 Tf 40 360 Td (VES-2420C) Tj ET";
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
            import_bytes_with_diagnostics("process-shx.pdf", bytes).expect("extracao SHX");
        let tags: Vec<&str> = project.instruments.iter().map(|i| i.tag.as_str()).collect();
        assert!(diag.annotation_words >= 4);
        for expected in ["VES-2420C", "PSV-2482-01A", "XS-2410C-15", "PIC-2430C"] {
            assert!(tags.contains(&expected), "faltou {expected} em {tags:?}");
        }
    }

    #[test]
    fn extracts_full_isa51_ucp_bubbles_and_rejects_piping_noise() {
        let p = extract_project_from_pages(
            "process.pdf",
            vec![page(vec![
                // Linha densa de bolhas de painel UCP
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
            word("VES-2420C", 20.0, 10.0),
            word("PMP-2420C", 80.0, 10.0),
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

    #[test]
    fn narrow_two_letter_cad_prefixes_are_not_misclassified_as_vertical() {
        // Em fontes CAD condensadas (Simplex, ISOCP, Arial Narrow), prefixos horizontais de
        // 2 letras como `PI`, `TI`, `LI`, `FI` têm h > w * 1.5. Antes da correção, `is_vertical()`
        // os descartava silenciosamente por divergirem do número horizontal abaixo.
        let p = extract_project_from_pages(
            "narrow_cad.pdf",
            vec![page(vec![
                // `PI` com w=5.0, h=9.0 (h/w = 1.80) acima de `1211-05`
                word_box("PI", 100.0, 100.0, 105.0, 109.0),
                word_box("1211-05", 88.0, 114.0, 118.0, 123.0),
                // `LI` com w=4.5, h=9.0 (h/w = 2.00) acima de `1211-02`
                word_box("LI", 180.0, 100.0, 184.5, 109.0),
                word_box("1211-02", 168.0, 114.0, 198.0, 123.0),
                // `TI` com w=4.8, h=9.0 acima de `1211-15`
                word_box("TI", 260.0, 100.0, 264.8, 109.0),
                word_box("1211-15", 248.0, 114.0, 278.0, 123.0),
                // `FI` com w=5.0, h=9.0 acima de `1211-11B`
                word_box("FI", 340.0, 100.0, 345.0, 109.0),
                word_box("1211-11B", 326.0, 114.0, 360.0, 123.0),
            ])],
        )
        .expect("prefixos estreitos de 2 letras devem ser associados");
        let tags: Vec<&str> = p.instruments.iter().map(|i| i.tag.as_str()).collect();
        for expected in ["PI-1211-05", "LI-1211-02", "TI-1211-15", "FI-1211-11B"] {
            assert!(tags.contains(&expected), "faltou {expected} em {tags:?}");
        }
    }

    #[test]
    fn dense_touching_dcs_bubbles_are_matched_by_bipartite_solver() {
        // Bolhas DCS lado a lado se tocando (padrão ISA-5.1): o antigo filtro 1.35 descartava
        // ambos os pares quando os centros ficavam próximos.
        let p = extract_project_from_pages(
            "dense_dcs.pdf",
            vec![page(vec![
                word_box("PI", 100.0, 200.0, 110.0, 208.0),
                word_box("1211-05", 94.0, 212.0, 116.0, 220.0),
                word_box("TI", 122.0, 200.0, 132.0, 208.0),
                word_box("1211-15", 116.0, 212.0, 138.0, 220.0),
                word_box("FIC", 146.0, 200.0, 160.0, 208.0),
                word_box("1211-11A", 140.0, 212.0, 166.0, 220.0),
                word_box("FI", 172.0, 200.0, 182.0, 208.0),
                word_box("1211-11B", 168.0, 212.0, 192.0, 220.0),
            ])],
        )
        .expect("bolhas DCS densas devem ser pareadas");
        let tags: Vec<&str> = p.instruments.iter().map(|i| i.tag.as_str()).collect();
        for expected in ["PI-1211-05", "TI-1211-15", "FIC-1211-11A", "FI-1211-11B"] {
            assert!(tags.contains(&expected), "faltou {expected} em {tags:?}");
        }
    }

    #[test]
    fn supports_unit_prefixed_hyphenless_extended_and_rejects_pipe_lines() {
        let p = extract_project_from_pages(
            "industrial_formats.pdf",
            vec![page(vec![
                // Tags reais em vários padrões industriais
                word_box("10-PI-1211-05", 10.0, 20.0, 70.0, 28.0),
                word_box("41-FV-101A", 90.0, 20.0, 145.0, 28.0),
                word_box("FT101", 160.0, 20.0, 192.0, 28.0),
                word_box("PI1211", 210.0, 20.0, 245.0, 28.0),
                word_box("SPS-121103A/B", 260.0, 20.0, 330.0, 28.0),
                word_box("PSV-1211-04A/B", 350.0, 20.0, 420.0, 28.0),
                word_box("TAG:TI-1211-12", 440.0, 20.0, 510.0, 28.0),
                word_box("pi-1211-07", 530.0, 20.0, 585.0, 28.0),
                // Bolha 2 linhas onde linha 1 já contém 1 hífen: `PI-1211` / `09`
                word_box("PI-1211", 10.0, 80.0, 45.0, 88.0),
                word_box("09", 20.0, 92.0, 34.0, 100.0),
                // Ruídos de tubulação, bocais e normas que NÃO podem virar tag
                word_box("12-PO-A2-120101-6H1", 10.0, 140.0, 110.0, 148.0),
                word_box("08-PO-A2-121125", 130.0, 140.0, 210.0, 148.0),
                word_box("02-DF-G2-121127-6H1", 230.0, 140.0, 330.0, 148.0),
                word_box("N1", 350.0, 140.0, 362.0, 148.0),
                word_box("DN150", 380.0, 140.0, 410.0, 148.0),
                word_box("PN25", 430.0, 140.0, 455.0, 148.0),
            ])],
        )
        .expect("formatos industriais reais devem ser extraídos");
        let tags: Vec<&str> = p.instruments.iter().map(|i| i.tag.as_str()).collect();
        for expected in [
            "10-PI-1211-05",
            "41-FV-101A",
            "FT-101",
            "PI-1211",
            "SPS-121103A/B",
            "PSV-1211-04A/B",
            "TI-1211-12",
            "PI-1211-07",
            "PI-1211-09",
        ] {
            assert!(tags.contains(&expected), "faltou {expected} em {tags:?}");
        }
        for forbidden in [
            "12-PO-A2-120101-6H1",
            "08-PO-A2-121125",
            "02-DF-G2-121127-6H1",
            "N-1",
            "DN-150",
            "PN-25",
        ] {
            assert!(
                !tags.contains(&forbidden),
                "falso positivo {forbidden} em {tags:?}"
            );
        }
    }

    #[test]
    fn merge_extracted_into_project_adds_new_tags_and_deduplicates_locations() {
        let mut base = extract_project_from_pages(
            "base.pdf",
            vec![page(vec![word_box("PI-1211-05", 10.0, 20.0, 50.0, 28.0)])],
        )
        .unwrap();
        let incoming = extract_project_from_pages(
            "base.pdf",
            vec![page(vec![
                // Mesma tag na mesma posição (deve deduplicar)
                word_box("PI-1211-05", 11.0, 21.0, 51.0, 29.0),
                // Mesma tag em outra posição (deve acrescentar ocorrência)
                word_box("PI-1211-05", 300.0, 200.0, 340.0, 208.0),
                // Nova tag descoberta por PDF.js ou OCR
                word_box("PSV-1211-04", 100.0, 50.0, 150.0, 58.0),
            ])],
        )
        .unwrap();

        let (added, mutated) = merge_extracted_into_project(&mut base, incoming);
        assert_eq!(added, 1);
        assert!(mutated);
        assert_eq!(base.instruments.len(), 2);
        let pi = base
            .instruments
            .iter()
            .find(|i| i.tag == "PI-1211-05")
            .unwrap();
        assert_eq!(pi.pdf_sources.len(), 2);
    }

    fn shx_annot(contents: &str, rect: [f64; 4]) -> pdf_oxide::annotations::Annotation {
        pdf_oxide::annotations::Annotation {
            annotation_type: "Annot".into(),
            subtype: Some("Square".into()),
            subtype_enum: pdf_oxide::annotation_types::AnnotationSubtype::Square,
            contents: Some(contents.into()),
            rect: Some(rect),
            author: Some("AutoCAD SHX Text".into()),
            creation_date: None,
            modification_date: None,
            subject: None,
            destination: None,
            action: None,
            quad_points: None,
            color: None,
            opacity: None,
            flags: pdf_oxide::annotation_types::AnnotationFlags::default(),
            border: None,
            interior_color: None,
            field_type: None,
            field_name: None,
            field_value: None,
            default_value: None,
            field_flags: None,
            options: None,
            appearance_state: None,
            raw_dict: None,
        }
    }

    #[test]
    fn shx_narrative_notes_and_wrapped_callouts_do_not_emit_false_tags_or_tall_bboxes() {
        // 1. Narrative notes, holds, plot stamps, and multi-sentence prose must be filtered out
        assert!(is_narrative_drawing_note_or_stamp(
            "NOTES: 1. FOR PUMP P-101A REFER VENDOR DOCUMENT 100-VD-001 AND CHECK PI-999."
        ));
        assert!(is_narrative_drawing_note_or_stamp(
            "HOLDS: 1. CONFIRM PSV-102 SETPOINT AFTER HYDRAULIC STUDY."
        ));
        assert!(is_narrative_drawing_note_or_stamp(
            "C:\\PROJECTS\\DRAWINGS\\UNIT-100-PID-001.DWG"
        ));
        // Real short instrument tags and callouts must NOT be filtered out
        assert!(!is_narrative_drawing_note_or_stamp("PI-101A"));
        assert!(!is_narrative_drawing_note_or_stamp("PSV 2401-01"));
        assert!(!is_narrative_drawing_note_or_stamp("PT-101A TI-101B"));

        // 2. Tall SHX NOTES block with embedded tag-like strings produces zero words
        let annots = vec![
            shx_annot(
                "NOTES: 1. FOR LINE 4\"-PG-1001 SEE VENDOR PACKAGE FOR PI-9999 AND PSV-9999.",
                [20.0, 20.0, 384.0, 142.0],
            ),
            // Wrapped SHX callout (lines.len() == 1, box_h = 44 pt) without newlines
            shx_annot("PT-101A TI-101B", [200.0, 300.0, 270.0, 344.0]),
        ];
        let words = annotations_to_words(&annots, (0.0, 0.0), (1190.0, 842.0), 0);
        assert!(
            words.iter().all(|w| !w.text.contains("9999")),
            "narrative NOTES block must not emit false tags: {words:?}"
        );
        assert!(
            words.iter().any(|w| w.text == "PT-101A") && words.iter().any(|w| w.text == "TI-101B"),
            "wrapped callout tokens must still be extracted: {words:?}"
        );
        for w in &words {
            assert!(
                w.h() <= 22.0 + 1e-6,
                "wrapped callout word '{}' must not produce a giant vertical highlight box (h={:.2})",
                w.text,
                w.h()
            );
        }
    }

    #[test]
    fn strips_glued_alarms_notes_and_rejects_piping_materials_specs_and_single_letter_noise() {
        let p = extract_project_from_pages(
            "synthetic_shx_cleanup.pdf",
            vec![page(vec![
                // Valid tags with glued SHX alarm/note/rating suffixes
                word_box("TIC-2010-05TAL", 10.0, 20.0, 90.0, 28.0),
                word_box("FI-2010-11BFALL", 110.0, 20.0, 195.0, 28.0),
                word_box("PAHH-2010-05PALPSD", 210.0, 20.0, 310.0, 28.0),
                word_box("PSV-2010-07ANOTE", 330.0, 20.0, 420.0, 28.0),
                word_box("SDV-2010-23VC2", 440.0, 20.0, 520.0, 28.0),
                word_box("HPL-2090B-20BARG16", 10.0, 50.0, 120.0, 58.0),
                word_box("HPL-2090D-1025X", 140.0, 50.0, 230.0, 58.0),
                word_box("MBK-2050", 250.0, 50.0, 305.0, 58.0),
                word_box("HBG-2020A", 325.0, 50.0, 385.0, 58.0),
                // Adjacent SHX alarm token next to clean tag must NOT merge
                word_box("PI-2010-10", 10.0, 80.0, 62.0, 88.0),
                word_box("PAL", 63.0, 80.0, 80.0, 88.0),
                // Piping materials, reducers, piping specs, and single-letter non-equipment markers
                word_box("ALLOY-625", 10.0, 120.0, 65.0, 128.0),
                word_box("WATER-2032-25", 80.0, 120.0, 155.0, 128.0),
                word_box("VALVE-06R08", 170.0, 120.0, 235.0, 128.0),
                word_box("SPARE-03N15", 250.0, 120.0, 315.0, 128.0),
                word_box("QUILL-201004", 330.0, 120.0, 405.0, 128.0),
                word_box("RS-16X12-300", 10.0, 150.0, 80.0, 158.0),
                word_box("HPV-01-A2N-2RBC", 95.0, 150.0, 190.0, 158.0),
                word_box("LPD-01-A2U-2RBC", 205.0, 150.0, 300.0, 158.0),
                word_box("PIT-03-A5DN-2RNX", 315.0, 150.0, 415.0, 158.0),
                word_box("S-6", 430.0, 150.0, 448.0, 158.0),
                word_box("S-2010-01", 460.0, 150.0, 515.0, 158.0),
            ])],
        )
        .expect("synthetic SHX cleanup must succeed");

        let tags: Vec<&str> = p.instruments.iter().map(|i| i.tag.as_str()).collect();
        for expected in [
            "TIC-2010-05",
            "FI-2010-11B",
            "PAHH-2010-05",
            "PSV-2010-07A",
            "SDV-2010-23",
            "HPL-2090B",
            "HPL-2090D",
            "MBK-2050",
            "HBG-2020A",
            "PI-2010-10",
        ] {
            assert!(
                tags.contains(&expected),
                "missing cleaned tag {expected} in {tags:?}"
            );
        }
        // Stripped alarm codes are preserved structurally without confirming PSD (SEG-P01)
        let fi = p
            .instruments
            .iter()
            .find(|i| i.tag == "FI-2010-11B")
            .unwrap();
        assert_eq!(
            fi.alarms.as_ref().and_then(|a| a.ll.clone()),
            Some(pid_tags::AlarmLimit::Configured)
        );
        let tic = p
            .instruments
            .iter()
            .find(|i| i.tag == "TIC-2010-05")
            .unwrap();
        assert_eq!(
            tic.alarms.as_ref().and_then(|a| a.l.clone()),
            Some(pid_tags::AlarmLimit::Configured)
        );
        let pahh = p
            .instruments
            .iter()
            .find(|i| i.tag == "PAHH-2010-05")
            .unwrap();
        assert!(
            !pahh.safety.is_confirmed_shutdown(),
            "SEG-P01: glued PSD suffix must NEVER auto-confirm shutdown classification"
        );

        for forbidden in [
            "ALLOY-625",
            "WATER-2032-25",
            "VALVE-06R08",
            "SPARE-03N15",
            "QUILL-201004",
            "RS-16X12-300",
            "HPV-01-A2N-2RBC",
            "LPD-01-A2U-2RBC",
            "PIT-03-A5DN-2RNX",
            "S-6",
            "S-2010-01",
            "TIC-2010-05TAL",
            "FI-2010-11BFALL",
            "PI-2010-10PAL",
            "PSV-2010-07ANOTE",
            "SDV-2010-23VC2",
        ] {
            assert!(
                !tags.contains(&forbidden),
                "forbidden noise/glued tag {forbidden} leaked into {tags:?}"
            );
        }
    }

    #[test]
    fn rejects_single_digit_detail_refs_pipe_sizes_stage_ordinals_and_cleans_vms_compound() {
        let p = extract_project_from_pages(
            "synthetic_lote2_cleanup.pdf",
            vec![page(vec![
                // Detail/grid marker D-2 must be rejected, while real 1-letter equipment D-201 stays
                word_box("D-2", 10.0, 20.0, 28.0, 28.0),
                word_box("D-201", 40.0, 20.0, 72.0, 28.0),
                // Utility air supply unit ASU must be rejected
                word_box("ASU", 100.0, 20.0, 120.0, 28.0),
                word_box("2232-002", 95.0, 32.0, 138.0, 40.0),
                // 3-line specialty with 1-digit pipe nominal size below must NOT append -6 or -2
                word_box("SPS", 180.0, 20.0, 200.0, 28.0),
                word_box("223003", 174.0, 32.0, 208.0, 40.0),
                word_box("6", 188.0, 44.0, 195.0, 52.0),
                // Equipment with ordinal stage line `1ST` below must NOT append -1ST
                word_box("MBF-2211B", 240.0, 20.0, 300.0, 28.0),
                word_box("1ST", 260.0, 32.0, 280.0, 40.0),
                // VMS glued onto compound TI/VI/KI bubble cleans to TI/VI/KI-12
                word_box("VMSTI/VI/KI", 340.0, 20.0, 410.0, 28.0),
                word_box("12", 365.0, 32.0, 382.0, 40.0),
                // 3-letter rotating/mechanical equipment prefixes
                word_box("MAJ-2490C", 10.0, 80.0, 72.0, 88.0),
                word_box("PAT-2545B", 90.0, 80.0, 152.0, 88.0),
                word_box("CBA-2210B", 170.0, 80.0, 232.0, 88.0),
                word_box("MPC-2210A", 250.0, 80.0, 312.0, 88.0),
            ])],
        )
        .expect("synthetic Lote 2 cleanup must succeed");

        let tags: Vec<&str> = p.instruments.iter().map(|i| i.tag.as_str()).collect();
        for expected in [
            "D-201",
            "SPS-223003",
            "MBF-2211B",
            "TI/VI/KI-12",
            "MAJ-2490C",
            "PAT-2545B",
            "CBA-2210B",
            "MPC-2210A",
        ] {
            assert!(
                tags.contains(&expected),
                "missing expected cleaned tag {expected} in {tags:?}"
            );
        }
        for forbidden in [
            "D-2",
            "ASU-2232-002",
            "SPS-223003-6",
            "MBF-2211B-1ST",
            "VMSTI/VI/KI-12",
        ] {
            assert!(
                !tags.contains(&forbidden),
                "forbidden artifact {forbidden} leaked into {tags:?}"
            );
        }
    }

    #[test]
    fn extracts_titleblock_title_and_replaces_filename_project_name() {
        let page = ExtractedPage {
            width: 2384.0,
            height: 1684.0,
            words: vec![
                // Process tag in drawing body
                word_box("PIT-1211", 400.0, 500.0, 460.0, 512.0),
                // Titleblock in lower-right corner (x >= 52%, y >= 74%)
                word_box("DRAWING", 1720.0, 1410.0, 1775.0, 1418.0),
                word_box("TITLE", 1782.0, 1410.0, 1815.0, 1418.0),
                word_box("PRODUCED", 1720.0, 1435.0, 1810.0, 1448.0),
                word_box("WATER", 1818.0, 1435.0, 1878.0, 1448.0),
                word_box("TREATMENT", 1886.0, 1435.0, 1985.0, 1448.0),
                word_box("SYSTEM", 1993.0, 1435.0, 2060.0, 1448.0),
                word_box("FILTRATION", 1720.0, 1458.0, 1820.0, 1471.0),
                word_box("PACKAGE", 1828.0, 1458.0, 1905.0, 1471.0),
                word_box("DWG", 1720.0, 1590.0, 1752.0, 1598.0),
                word_box("NO:", 1758.0, 1590.0, 1780.0, 1598.0),
                word_box("4103-MI20-90DP-1211-001", 1790.0, 1590.0, 1980.0, 1600.0),
            ],
            annotation_words: 0,
            total_paths: 0,
            short_paths: 0,
            ocr_reason: None,
        };

        let p = extract_project_from_pages("4103-MI20-90DP-1211-001.pdf", vec![page])
            .expect("titleblock extraction should succeed");
        assert_eq!(
            p.name,
            "PRODUCED WATER TREATMENT SYSTEM - FILTRATION PACKAGE"
        );
    }

    #[test]
    fn extracts_titleblock_title_without_explicit_label() {
        let page = ExtractedPage {
            width: 2384.0,
            height: 1684.0,
            words: vec![
                word_box("PT-101", 300.0, 420.0, 345.0, 430.0),
                word_box("FUEL", 1760.0, 1460.0, 1810.0, 1475.0),
                word_box("GAS", 1818.0, 1460.0, 1858.0, 1475.0),
                word_box("SCRUBBER", 1866.0, 1460.0, 1965.0, 1475.0),
                word_box("AND", 1973.0, 1460.0, 2005.0, 1475.0),
                word_box("HEATER", 2013.0, 1460.0, 2085.0, 1475.0),
                word_box("REV", 2200.0, 1560.0, 2225.0, 1570.0),
                word_box("0A", 2232.0, 1560.0, 2250.0, 1570.0),
            ],
            annotation_words: 0,
            total_paths: 0,
            short_paths: 0,
            ocr_reason: None,
        };

        let title = extract_titleblock_title(&[page]).expect("spatial titleblock title expected");
        assert_eq!(title, "FUEL GAS SCRUBBER AND HEATER");
    }

    #[test]
    fn extracts_explicit_engineering_unit_next_to_pdf_tag() {
        let page = ExtractedPage {
            width: 1200.0,
            height: 800.0,
            words: vec![
                word_box("PIT-1211-01", 200.0, 300.0, 260.0, 310.0),
                word_box("15", 268.0, 300.0, 280.0, 310.0),
                word_box("barg", 283.0, 300.0, 305.0, 310.0),
                word_box("VIT-1211-02", 500.0, 300.0, 560.0, 310.0),
                word_box("mm/s", 505.0, 318.0, 530.0, 326.0),
                word_box("rms", 533.0, 318.0, 552.0, 326.0),
            ],
            annotation_words: 0,
            total_paths: 0,
            short_paths: 0,
            ocr_reason: None,
        };

        let p = extract_project_from_pages("units-test.pdf", vec![page])
            .expect("unit extraction should succeed");
        let pit = p
            .instruments
            .iter()
            .find(|i| i.tag == "PIT-1211-01")
            .unwrap();
        let vit = p
            .instruments
            .iter()
            .find(|i| i.tag == "VIT-1211-02")
            .unwrap();
        assert_eq!(pit.unit, "barg");
        assert_eq!(pit.assignment_source, "pdf_drawing");
        assert_eq!(vit.unit, "mm/s rms");
    }

    #[test]
    fn extracts_titleblock_stripping_inline_title_label_and_pid_boilerplate() {
        let page = ExtractedPage {
            width: 2384.0,
            height: 1684.0,
            words: vec![
                word_box("TI-1161-05", 400.0, 500.0, 460.0, 512.0),
                word_box("TITLE:", 1720.0, 1435.0, 1762.0, 1448.0),
                word_box("PIPING", 1768.0, 1435.0, 1815.0, 1448.0),
                word_box("AND", 1821.0, 1435.0, 1850.0, 1448.0),
                word_box("INSTRUMENTATION", 1856.0, 1435.0, 1985.0, 1448.0),
                word_box("DIAGRAM", 1991.0, 1435.0, 2055.0, 1448.0),
                word_box("10", 2061.0, 1435.0, 2078.0, 1448.0),
                word_box("AI", 2084.0, 1435.0, 2100.0, 1448.0),
                word_box("LI", 2106.0, 1435.0, 2120.0, 1448.0),
                word_box("LING", 2126.0, 1435.0, 2162.0, 1448.0),
            ],
            annotation_words: 0,
            total_paths: 0,
            short_paths: 0,
            ocr_reason: None,
        };

        let title = extract_titleblock_title(&[page]).expect("cleaned titleblock title expected");
        assert_eq!(title, "10 AI LI LING");
    }

    #[test]
    fn extracts_titleblock_skipping_generic_pid_subtitle_line_below_title_anchor() {
        let page = ExtractedPage {
            width: 2384.0,
            height: 1684.0,
            words: vec![
                word_box("PIT-1161-15", 400.0, 500.0, 460.0, 512.0),
                word_box("TITLE:", 1720.0, 1410.0, 1762.0, 1418.0),
                word_box("PIPING", 1768.0, 1410.0, 1815.0, 1418.0),
                word_box("AND", 1821.0, 1410.0, 1850.0, 1418.0),
                word_box("INSTRUMENTATION", 1856.0, 1410.0, 1985.0, 1418.0),
                word_box("DIAGRAM", 1991.0, 1410.0, 2055.0, 1418.0),
                word_box("FUEL", 1720.0, 1440.0, 1765.0, 1453.0),
                word_box("GAS", 1772.0, 1440.0, 1805.0, 1453.0),
                word_box("SCRUBBER", 1812.0, 1440.0, 1900.0, 1453.0),
            ],
            annotation_words: 0,
            total_paths: 0,
            short_paths: 0,
            ocr_reason: None,
        };

        let title = extract_titleblock_title(&[page]).expect("specific subtitle expected");
        assert_eq!(title, "FUEL GAS SCRUBBER");
    }

    #[test]
    fn extracts_nearby_l_ll_h_hh_alarms_and_pending_psd_esd_hints_without_auto_confirming() {
        let page = ExtractedPage {
            width: 2384.0,
            height: 1684.0,
            words: vec![
                //PIT-1161-15 with nearby PAL/PALL, PAH, and PAHH=18.5 + nearby PSD callout
                word_box("PIT-1161-15", 300.0, 400.0, 368.0, 412.0),
                word_box("PAL/PALL", 374.0, 392.0, 425.0, 402.0),
                word_box("PAH", 374.0, 406.0, 398.0, 416.0),
                word_box("PAHH=18.5", 374.0, 420.0, 434.0, 430.0),
                word_box("PSD", 310.0, 372.0, 335.0, 382.0),
                // TIT-1161-10 with bare H and LL right next to bubble + ESD callout
                word_box("TIT-1161-10", 700.0, 400.0, 768.0, 412.0),
                word_box("H", 772.0, 400.0, 780.0, 410.0),
                word_box("LL", 772.0, 414.0, 786.0, 424.0),
                word_box("ESD", 710.0, 372.0, 736.0, 382.0),
                // Same-loop dedicated switch LSHH-1161-20 propagating HH to LIT-1161-20
                word_box("LIT-1161-20", 1050.0, 400.0, 1118.0, 412.0),
                word_box("LSHH-1161-20", 1050.0, 455.0, 1126.0, 467.0),
                // Shutdown valves get SuggestedPending PSD/ESD
                word_box("SDV-1161-15", 480.0, 500.0, 548.0, 512.0),
                word_box("ESDV-1161-10", 860.0, 500.0, 936.0, 512.0),
            ],
            annotation_words: 0,
            total_paths: 0,
            short_paths: 0,
            ocr_reason: None,
        };

        let p = extract_project_from_pages("alarms-safety.pdf", vec![page])
            .expect("alarm and safety extraction must succeed");

        let pit = p
            .instruments
            .iter()
            .find(|i| i.tag == "PIT-1161-15")
            .expect("PIT-1161-15");
        let pit_al = pit.alarms.as_ref().expect("PIT-1161-15 alarms populated");
        assert_eq!(pit_al.ll, Some(pid_tags::AlarmLimit::Configured));
        assert_eq!(pit_al.l, Some(pid_tags::AlarmLimit::Configured));
        assert_eq!(pit_al.h, Some(pid_tags::AlarmLimit::Configured));
        assert_eq!(pit_al.hh, Some(pid_tags::AlarmLimit::Value(18.5)));
        assert_eq!(
            pit.safety.confirmation,
            pid_pipeline::SafetyConfirmation::SuggestedPending
        );
        assert_eq!(
            pit.safety.suggested_function,
            Some(pid_pipeline::SafetyFunction::Psd)
        );
        assert!(
            !pit.safety.is_confirmed_shutdown(),
            "SEG-P01: nearby PSD text must remain SuggestedPending until human confirmation"
        );

        let tit = p
            .instruments
            .iter()
            .find(|i| i.tag == "TIT-1161-10")
            .expect("TIT-1161-10");
        let tit_al = tit.alarms.as_ref().expect("TIT-1161-10 alarms populated");
        assert_eq!(tit_al.h, Some(pid_tags::AlarmLimit::Configured));
        assert_eq!(tit_al.ll, Some(pid_tags::AlarmLimit::Configured));
        assert_eq!(
            tit.safety.suggested_function,
            Some(pid_pipeline::SafetyFunction::Esd)
        );
        assert!(!tit.safety.is_confirmed_shutdown());

        let lit = p
            .instruments
            .iter()
            .find(|i| i.tag == "LIT-1161-20")
            .expect("LIT-1161-20");
        assert_eq!(
            lit.alarms.as_ref().and_then(|a| a.hh.clone()),
            Some(pid_tags::AlarmLimit::Configured),
            "same-loop LSHH-1161-20 must propagate HH alarm level to LIT-1161-20"
        );

        let sdv = p
            .instruments
            .iter()
            .find(|i| i.tag == "SDV-1161-15")
            .expect("SDV-1161-15");
        assert_eq!(
            sdv.safety.suggested_function,
            Some(pid_pipeline::SafetyFunction::Psd)
        );
        let esdv = p
            .instruments
            .iter()
            .find(|i| i.tag == "ESDV-1161-10")
            .expect("ESDV-1161-10");
        assert_eq!(
            esdv.safety.suggested_function,
            Some(pid_pipeline::SafetyFunction::Esd)
        );
    }
}
