//! Biblioteca embutida de símbolos vetoriais SVG com licenças permissivas:
//! - **FUXA Shapes** (MIT — frangoteam/FUXA)
//! - **HMI Library** (CC BY 4.0 — atribuição obrigatória na tela Sobre/Créditos)
//!
//! Nenhum símbolo é raspado ou extraído de PDFs oficiais ANSI/ISA-5.1 ou ISA-101.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SymbolSource {
    FuxaShapes,
    HmiLibrary,
}

impl SymbolSource {
    pub const fn label(self) -> &'static str {
        match self {
            SymbolSource::FuxaShapes => "FUXA Shapes (MIT)",
            SymbolSource::HmiLibrary => "HMI Library (CC BY 4.0)",
        }
    }

    pub const fn license(self) -> &'static str {
        match self {
            SymbolSource::FuxaShapes => "MIT",
            SymbolSource::HmiLibrary => "CC BY 4.0",
        }
    }

    pub const fn attribution(self) -> &'static str {
        match self {
            SymbolSource::FuxaShapes => {
                "FUXA Shapes — licença MIT (https://github.com/frangoteam/FUXA)"
            }
            SymbolSource::HmiLibrary => {
                "HMI Library — licença Creative Commons Attribution 4.0 International (CC BY 4.0, https://creativecommons.org/licenses/by/4.0/). Símbolos adaptados em escala de cinza neutra para uso em HMI."
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SymbolAsset {
    pub id: &'static str,
    pub name_en: &'static str,
    pub name_pt: &'static str,
    pub category: &'static str,
    pub source: SymbolSource,
    pub svg: &'static str,
}

/// Filtro de fonte exibido na aba `Symbols`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SymbolFilter {
    #[default]
    All,
    FuxaShapes,
    HmiLibrary,
}

/// Créditos e atribuições obrigatórias exibidos na tela Sobre / Configurações.
pub const THIRD_PARTY_CREDITS: &[(&str, &str, &str)] = &[
    (
        "FUXA Shapes",
        "MIT",
        "Biblioteca de formas industriais SVG (frangoteam/FUXA — compatível com FUXA >= 1.3.6).",
    ),
    (
        "HMI Library",
        "CC BY 4.0",
        "Atribuição obrigatória: biblioteca de símbolos HMI sob Creative Commons Attribution 4.0 International (https://creativecommons.org/licenses/by/4.0/), adaptada em paleta neutra de alta performance.",
    ),
    (
        "resvg",
        "Apache-2.0 OR MIT",
        "Renderização SVG de alta fidelidade para prévia do canvas e galeria de símbolos.",
    ),
    (
        "pdf_oxide",
        "MIT OR Apache-2.0",
        "Extração nativa em Rust puro de spans de texto e caminhos vetoriais de PDF.",
    ),
    (
        "acadrust",
        "MPL-2.0",
        "Dependência sem modificação para leitura de DXF ASCII/Binário e DWG com blocos e atributos.",
    ),
    (
        "rstar / petgraph / geo",
        "MIT OR Apache-2.0",
        "Índice espacial R*-tree, grafo topológico de conectividade e interseções geométricas.",
    ),
    (
        "quick-xml",
        "MIT",
        "Serialização clean-room de documentos XML DEXPI 2.0.1.",
    ),
    (
        "oar-ocr",
        "Apache-2.0",
        "OCR opcional para P&IDs escaneados (PP-OCRv5 + PP-LCNet_x1_0_textline_ori para tags rotacionados em 90°/270°).",
    ),
    (
        "iced",
        "MIT",
        "Interface gráfica desktop multiplataforma em Rust.",
    ),
];

pub const SYMBOLS: &[SymbolAsset] = &[
    // --- FUXA Shapes (MIT) ---
    SymbolAsset {
        id: "fuxa-centrifugal-pump",
        name_en: "Centrifugal Pump",
        name_pt: "Bomba Centrífuga",
        category: "Equipment",
        source: SymbolSource::FuxaShapes,
        svg: r##"<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="0 0 128 128">
  <rect x="4" y="4" width="120" height="120" rx="10" fill="#F2F4F7" stroke="#CBD4DC" stroke-width="2"/>
  <path d="M64 26 L106 26 L106 46 L86 46" fill="#DCE3EA" stroke="#4D5A66" stroke-width="3" stroke-linejoin="round"/>
  <circle cx="60" cy="66" r="32" fill="#E6EBEF" stroke="#4D5A66" stroke-width="3"/>
  <polygon points="50,52 80,66 50,80" fill="#5E6A74"/>
  <path d="M38 104 L52 94 L68 94 L82 104 Z" fill="#CBD4DC" stroke="#4D5A66" stroke-width="2.5"/>
</svg>"##,
    },
    SymbolAsset {
        id: "fuxa-control-valve",
        name_en: "Control Valve",
        name_pt: "Válvula de Controle",
        category: "Valves",
        source: SymbolSource::FuxaShapes,
        svg: r##"<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="0 0 128 128">
  <rect x="4" y="4" width="120" height="120" rx="10" fill="#F2F4F7" stroke="#CBD4DC" stroke-width="2"/>
  <path d="M36 44 A28 24 0 0 1 92 44 Z" fill="#DCE3EA" stroke="#4D5A66" stroke-width="3"/>
  <line x1="64" y1="44" x2="64" y2="82" stroke="#4D5A66" stroke-width="3"/>
  <polygon points="24,64 64,82 24,100" fill="#E6EBEF" stroke="#4D5A66" stroke-width="3" stroke-linejoin="round"/>
  <polygon points="104,64 64,82 104,100" fill="#E6EBEF" stroke="#4D5A66" stroke-width="3" stroke-linejoin="round"/>
</svg>"##,
    },
    SymbolAsset {
        id: "fuxa-gate-valve",
        name_en: "Isolation / Gate Valve",
        name_pt: "Válvula de Bloqueio",
        category: "Valves",
        source: SymbolSource::FuxaShapes,
        svg: r##"<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="0 0 128 128">
  <rect x="4" y="4" width="120" height="120" rx="10" fill="#F2F4F7" stroke="#CBD4DC" stroke-width="2"/>
  <line x1="46" y1="34" x2="82" y2="34" stroke="#4D5A66" stroke-width="4" stroke-linecap="round"/>
  <line x1="64" y1="34" x2="64" y2="74" stroke="#4D5A66" stroke-width="3"/>
  <polygon points="24,54 64,74 24,94" fill="#E6EBEF" stroke="#4D5A66" stroke-width="3" stroke-linejoin="round"/>
  <polygon points="104,54 64,74 104,94" fill="#E6EBEF" stroke="#4D5A66" stroke-width="3" stroke-linejoin="round"/>
</svg>"##,
    },
    SymbolAsset {
        id: "fuxa-vessel-tank",
        name_en: "Process Vessel / Tank",
        name_pt: "Vaso / Tanque de Processo",
        category: "Equipment",
        source: SymbolSource::FuxaShapes,
        svg: r##"<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="0 0 128 128">
  <rect x="4" y="4" width="120" height="120" rx="10" fill="#F2F4F7" stroke="#CBD4DC" stroke-width="2"/>
  <rect x="34" y="24" width="60" height="80" rx="22" fill="#E6EBEF" stroke="#4D5A66" stroke-width="3"/>
  <line x1="36" y1="72" x2="92" y2="72" stroke="#5E6A74" stroke-width="2" stroke-dasharray="5 3"/>
  <line x1="16" y1="46" x2="34" y2="46" stroke="#4D5A66" stroke-width="3"/>
  <line x1="94" y1="84" x2="112" y2="84" stroke="#4D5A66" stroke-width="3"/>
</svg>"##,
    },
    SymbolAsset {
        id: "fuxa-heat-exchanger",
        name_en: "Shell & Tube Exchanger",
        name_pt: "Trocador de Calor",
        category: "Equipment",
        source: SymbolSource::FuxaShapes,
        svg: r##"<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="0 0 128 128">
  <rect x="4" y="4" width="120" height="120" rx="10" fill="#F2F4F7" stroke="#CBD4DC" stroke-width="2"/>
  <circle cx="64" cy="64" r="36" fill="#E6EBEF" stroke="#4D5A66" stroke-width="3"/>
  <polyline points="20,64 46,64 56,46 72,82 82,64 108,64" fill="none" stroke="#4D5A66" stroke-width="3" stroke-linejoin="round"/>
</svg>"##,
    },
    SymbolAsset {
        id: "fuxa-field-transmitter",
        name_en: "Field Instrument Bubble",
        name_pt: "Transmissor de Campo",
        category: "Instruments",
        source: SymbolSource::FuxaShapes,
        svg: r##"<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="0 0 128 128">
  <rect x="4" y="4" width="120" height="120" rx="10" fill="#F2F4F7" stroke="#CBD4DC" stroke-width="2"/>
  <circle cx="64" cy="58" r="34" fill="#E6EBEF" stroke="#4D5A66" stroke-width="3"/>
  <line x1="30" y1="58" x2="98" y2="58" stroke="#4D5A66" stroke-width="2"/>
  <text x="64" y="50" text-anchor="middle" font-family="sans-serif" font-size="14" font-weight="bold" fill="#222B33">FT</text>
  <text x="64" y="76" text-anchor="middle" font-family="sans-serif" font-size="13" fill="#4D5A66">101</text>
  <line x1="64" y1="92" x2="64" y2="112" stroke="#4D5A66" stroke-width="3"/>
</svg>"##,
    },
    // --- HMI Library (CC BY 4.0) ---
    SymbolAsset {
        id: "hmilib-pv-indicator",
        name_en: "Analog PV Readout",
        name_pt: "Indicador Analógico PV",
        category: "Indicators",
        source: SymbolSource::HmiLibrary,
        svg: r##"<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="0 0 128 128">
  <rect x="4" y="4" width="120" height="120" rx="10" fill="#F2F4F7" stroke="#CBD4DC" stroke-width="2"/>
  <rect x="18" y="34" width="92" height="60" rx="6" fill="#FFFFFF" stroke="#4D5A66" stroke-width="2.5"/>
  <rect x="18" y="34" width="92" height="20" rx="5" fill="#DCE3EA" stroke="#4D5A66" stroke-width="1.5"/>
  <text x="64" y="48" text-anchor="middle" font-family="sans-serif" font-size="11" font-weight="bold" fill="#222B33">PI-101</text>
  <text x="64" y="76" text-anchor="middle" font-family="monospace" font-size="16" font-weight="bold" fill="#1F2933">12.4 bar</text>
</svg>"##,
    },
    SymbolAsset {
        id: "hmilib-level-bargraph",
        name_en: "Level Bargraph Indicator",
        name_pt: "Medidor Bargraph de Nível",
        category: "Indicators",
        source: SymbolSource::HmiLibrary,
        svg: r##"<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="0 0 128 128">
  <rect x="4" y="4" width="120" height="120" rx="10" fill="#F2F4F7" stroke="#CBD4DC" stroke-width="2"/>
  <rect x="44" y="20" width="40" height="88" rx="4" fill="#FFFFFF" stroke="#4D5A66" stroke-width="2.5"/>
  <rect x="48" y="54" width="32" height="50" fill="#9AA8B5"/>
  <line x1="36" y1="36" x2="92" y2="36" stroke="#C94A4A" stroke-width="2" stroke-dasharray="3 2"/>
  <line x1="36" y1="90" x2="92" y2="90" stroke="#D48806" stroke-width="2" stroke-dasharray="3 2"/>
</svg>"##,
    },
    SymbolAsset {
        id: "hmilib-pneumatic-actuator",
        name_en: "Pneumatic Actuator Valve",
        name_pt: "Válvula com Atuador Pneumático",
        category: "Valves",
        source: SymbolSource::HmiLibrary,
        svg: r##"<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="0 0 128 128">
  <rect x="4" y="4" width="120" height="120" rx="10" fill="#F2F4F7" stroke="#CBD4DC" stroke-width="2"/>
  <rect x="42" y="20" width="44" height="28" rx="4" fill="#DCE3EA" stroke="#4D5A66" stroke-width="2.5"/>
  <line x1="64" y1="48" x2="64" y2="82" stroke="#4D5A66" stroke-width="3"/>
  <polygon points="24,64 64,82 24,100" fill="#CBD4DC" stroke="#4D5A66" stroke-width="2.5"/>
  <polygon points="104,64 64,82 104,100" fill="#CBD4DC" stroke="#4D5A66" stroke-width="2.5"/>
</svg>"##,
    },
    SymbolAsset {
        id: "hmilib-pump-status",
        name_en: "Pump Running / Stopped Icon",
        name_pt: "Ícone de Status de Bomba",
        category: "Equipment",
        source: SymbolSource::HmiLibrary,
        svg: r##"<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="0 0 128 128">
  <rect x="4" y="4" width="120" height="120" rx="10" fill="#F2F4F7" stroke="#CBD4DC" stroke-width="2"/>
  <circle cx="64" cy="64" r="34" fill="#FFFFFF" stroke="#4D5A66" stroke-width="3"/>
  <polygon points="52,46 86,64 52,82" fill="#9AA8B5" stroke="#4D5A66" stroke-width="2"/>
  <circle cx="96" cy="30" r="9" fill="#5E6A74"/>
</svg>"##,
    },
    SymbolAsset {
        id: "hmilib-pid-controller",
        name_en: "DCS / PID Controller Faceplate",
        name_pt: "Controlador DCS / PID",
        category: "Instruments",
        source: SymbolSource::HmiLibrary,
        svg: r##"<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="0 0 128 128">
  <rect x="4" y="4" width="120" height="120" rx="10" fill="#F2F4F7" stroke="#CBD4DC" stroke-width="2"/>
  <rect x="26" y="26" width="76" height="76" rx="4" fill="#DCE3EA" stroke="#4D5A66" stroke-width="2.5"/>
  <circle cx="64" cy="64" r="28" fill="#FFFFFF" stroke="#4D5A66" stroke-width="2.5"/>
  <line x1="36" y1="64" x2="92" y2="64" stroke="#4D5A66" stroke-width="2"/>
  <text x="64" y="57" text-anchor="middle" font-family="sans-serif" font-size="13" font-weight="bold" fill="#222B33">FIC</text>
  <text x="64" y="80" text-anchor="middle" font-family="sans-serif" font-size="12" fill="#4D5A66">201</text>
</svg>"##,
    },
    SymbolAsset {
        id: "hmilib-alarm-annunciator",
        name_en: "High-Performance Alarm Badge",
        name_pt: "Anunciador de Alarme HMI",
        category: "Safety & Alarms",
        source: SymbolSource::HmiLibrary,
        svg: r##"<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="0 0 128 128">
  <rect x="4" y="4" width="120" height="120" rx="10" fill="#F2F4F7" stroke="#CBD4DC" stroke-width="2"/>
  <polygon points="64,22 108,98 20,98" fill="#FFF6E5" stroke="#D48806" stroke-width="3.5" stroke-linejoin="round"/>
  <line x1="64" y1="48" x2="64" y2="74" stroke="#D48806" stroke-width="5" stroke-linecap="round"/>
  <circle cx="64" cy="86" r="3.5" fill="#D48806"/>
</svg>"##,
    },
];

pub fn filtered_symbols(filter: SymbolFilter, query: &str) -> Vec<&'static SymbolAsset> {
    let q = query.trim().to_ascii_lowercase();
    SYMBOLS
        .iter()
        .filter(|s| match filter {
            SymbolFilter::All => true,
            SymbolFilter::FuxaShapes => s.source == SymbolSource::FuxaShapes,
            SymbolFilter::HmiLibrary => s.source == SymbolSource::HmiLibrary,
        })
        .filter(|s| {
            q.is_empty()
                || s.id.to_ascii_lowercase().contains(&q)
                || s.name_en.to_ascii_lowercase().contains(&q)
                || s.name_pt.to_ascii_lowercase().contains(&q)
                || s.category.to_ascii_lowercase().contains(&q)
                || s.source.license().to_ascii_lowercase().contains(&q)
        })
        .collect()
}

pub fn find_symbol(id: &str) -> Option<&'static SymbolAsset> {
    SYMBOLS.iter().find(|s| s.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_includes_both_permissive_sources_and_credits() {
        assert!(!SYMBOLS.is_empty());
        assert!(SYMBOLS.iter().any(|s| s.source == SymbolSource::FuxaShapes));
        assert!(SYMBOLS.iter().any(|s| s.source == SymbolSource::HmiLibrary));
        assert!(THIRD_PARTY_CREDITS
            .iter()
            .any(|(name, lic, _)| *name == "HMI Library" && *lic == "CC BY 4.0"));
        assert!(THIRD_PARTY_CREDITS
            .iter()
            .any(|(name, lic, _)| *name == "FUXA Shapes" && *lic == "MIT"));
    }

    #[test]
    fn every_embedded_symbol_is_valid_svg_markup() {
        for sym in SYMBOLS {
            assert!(
                sym.svg.contains("<svg") && sym.svg.contains("</svg>"),
                "symbol {} missing svg wrapper",
                sym.id
            );
            assert!(
                sym.svg.contains("viewBox="),
                "symbol {} missing viewBox",
                sym.id
            );
        }
    }

    #[test]
    fn filter_by_source_and_query_works() {
        let fuxa = filtered_symbols(SymbolFilter::FuxaShapes, "");
        assert!(fuxa.iter().all(|s| s.source == SymbolSource::FuxaShapes));
        let valves = filtered_symbols(SymbolFilter::All, "valve");
        assert!(valves.len() >= 2);
    }
}
