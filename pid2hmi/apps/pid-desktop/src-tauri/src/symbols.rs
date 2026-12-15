//! Biblioteca embutida de símbolos vetoriais ISA-101 / Honeywell Experion PKS
//! compatíveis com fundos estáticos do AVEVA PI Vision:
//! - **HMI Library** (CC BY 4.0 — atribuição obrigatória na tela Sobre/Créditos)
//!
//! Nenhum símbolo é raspado ou extraído de PDFs oficiais ANSI/ISA-5.1 ou ISA-101.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SymbolSource {
    HmiLibrary,
}

impl SymbolSource {
    pub const fn label(self) -> &'static str {
        match self {
            SymbolSource::HmiLibrary => "HMI Library (CC BY 4.0)",
        }
    }

    pub const fn license(self) -> &'static str {
        match self {
            SymbolSource::HmiLibrary => "CC BY 4.0",
        }
    }

    pub const fn attribution(self) -> &'static str {
        match self {
            SymbolSource::HmiLibrary => {
                "HMI Library — licença Creative Commons Attribution 4.0 International (CC BY 4.0, https://creativecommons.org/licenses/by/4.0/). Símbolos adaptados em paleta neutra ISA-101 / Experion PKS para uso como fundo estático no AVEVA PI Vision."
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

/// Créditos e atribuições obrigatórias exibidos na tela Sobre / Configurações.
pub const THIRD_PARTY_CREDITS: &[(&str, &str, &str)] = &[
    (
        "HMI Library",
        "CC BY 4.0",
        "Atribuição obrigatória: biblioteca de símbolos HMI sob Creative Commons Attribution 4.0 International (https://creativecommons.org/licenses/by/4.0/), adaptada em paleta neutra ISA-101 / Honeywell Experion PKS.",
    ),
    (
        "resvg / tiny-skia",
        "Apache-2.0 OR MIT / BSD-3-Clause",
        "Rasterização 100% Rust de SVGs 4K Experion PKS para PNG Lossless e JPG de alta qualidade (3840×2160 e 3072×1806 AVEVA PI Vision).",
    ),
    (
        "option-ext",
        "MPL-2.0",
        "Dependência transitiva sem modificação (via tauri/dirs-sys) sob Mozilla Public License 2.0 (https://crates.io/crates/option-ext).",
    ),
    (
        "pdf_oxide",
        "MIT OR Apache-2.0",
        "Extração nativa em Rust puro de spans de texto, anotações CAD SHX e caminhos vetoriais de PDF.",
    ),
    (
        "acadrust",
        "MPL-2.0",
        "Dependência sem modificação para leitura de DXF ASCII/Binário e DWG com blocos e atributos.",
    ),
    (
        "quick-xml",
        "MIT",
        "Validação estrita XML, ordem das 9 camadas Experion PKS e limite <= 2 MB dos SVGs gerados para AVEVA PI Vision.",
    ),
    (
        "oar-ocr",
        "Apache-2.0",
        "OCR opcional para P&IDs escaneados (PP-OCRv5 + PP-LCNet_x1_0_textline_ori para tags rotacionados em 90°/270°).",
    ),
    (
        "DejaVu Fonts",
        "Bitstream Vera / Public Domain",
        "Fontes sans-serif embutidas para renderização determinística de tipografia Experion PKS em PNG e JPG.",
    ),
];

pub const SYMBOLS: &[SymbolAsset] = &[
    SymbolAsset {
        id: "hmilib-pv-indicator",
        name_en: "Experion PV Readout Box",
        name_pt: "Caixa PV Experion PKS",
        category: "Indicators",
        source: SymbolSource::HmiLibrary,
        svg: r##"<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="0 0 128 128">
  <rect x="4" y="4" width="120" height="120" rx="10" fill="#C0C0C0" stroke="#8D949B" stroke-width="2"/>
  <rect x="16" y="30" width="96" height="68" rx="4" fill="#E8EAEC" stroke="#6E767E" stroke-width="2"/>
  <rect x="16" y="30" width="96" height="20" rx="3" fill="#555F69"/>
  <text x="64" y="44" text-anchor="middle" font-family="sans-serif" font-size="11" font-weight="bold" fill="#F2F4F6">PI-101</text>
  <rect x="22" y="56" width="56" height="22" rx="2" fill="#F2F4F6" stroke="#9AA2AA" stroke-width="1.5"/>
  <text x="106" y="71" text-anchor="end" font-family="sans-serif" font-size="11" font-weight="bold" fill="#3A424A">barg</text>
</svg>"##,
    },
    SymbolAsset {
        id: "hmilib-level-bargraph",
        name_en: "Level Bargraph Indicator",
        name_pt: "Medidor Bargraph de Nível",
        category: "Indicators",
        source: SymbolSource::HmiLibrary,
        svg: r##"<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="0 0 128 128">
  <rect x="4" y="4" width="120" height="120" rx="10" fill="#C0C0C0" stroke="#8D949B" stroke-width="2"/>
  <rect x="44" y="20" width="40" height="88" rx="4" fill="#F2F4F6" stroke="#555F69" stroke-width="2.5"/>
  <rect x="48" y="54" width="32" height="50" fill="#8F969E"/>
  <line x1="36" y1="36" x2="92" y2="36" stroke="#434B54" stroke-width="2" stroke-dasharray="3 2"/>
  <line x1="36" y1="90" x2="92" y2="90" stroke="#434B54" stroke-width="2" stroke-dasharray="3 2"/>
</svg>"##,
    },
    SymbolAsset {
        id: "hmilib-pneumatic-actuator",
        name_en: "Pneumatic Actuator Valve (XV)",
        name_pt: "Válvula com Atuador Pneumático (XV)",
        category: "Valves",
        source: SymbolSource::HmiLibrary,
        svg: r##"<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="0 0 128 128">
  <rect x="4" y="4" width="120" height="120" rx="10" fill="#C0C0C0" stroke="#8D949B" stroke-width="2"/>
  <rect x="42" y="20" width="44" height="28" rx="3" fill="#D6DADF" stroke="#252B31" stroke-width="2.5"/>
  <text x="64" y="39" text-anchor="middle" font-family="sans-serif" font-size="13" font-weight="bold" fill="#252B31">FC</text>
  <line x1="64" y1="48" x2="64" y2="82" stroke="#252B31" stroke-width="3"/>
  <polygon points="24,64 64,82 24,100" fill="#D6DADF" stroke="#252B31" stroke-width="2.5"/>
  <polygon points="104,64 64,82 104,100" fill="#D6DADF" stroke="#252B31" stroke-width="2.5"/>
</svg>"##,
    },
    SymbolAsset {
        id: "hmilib-pump-status",
        name_en: "Centrifugal Pump (ISA-101 Neutral)",
        name_pt: "Bomba Centrífuga (ISA-101 Neutra)",
        category: "Equipment",
        source: SymbolSource::HmiLibrary,
        svg: r##"<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="0 0 128 128">
  <rect x="4" y="4" width="120" height="120" rx="10" fill="#C0C0C0" stroke="#8D949B" stroke-width="2"/>
  <circle cx="64" cy="64" r="34" fill="#D6DADF" stroke="#252B31" stroke-width="3"/>
  <polygon points="52,46 86,64 52,82" fill="#8F969E" stroke="#252B31" stroke-width="2"/>
  <circle cx="96" cy="30" r="9" fill="#555F69"/>
</svg>"##,
    },
    SymbolAsset {
        id: "hmilib-pid-controller",
        name_en: "DCS / PID Controller Faceplate",
        name_pt: "Controlador DCS / PID",
        category: "Instruments",
        source: SymbolSource::HmiLibrary,
        svg: r##"<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="0 0 128 128">
  <rect x="4" y="4" width="120" height="120" rx="10" fill="#C0C0C0" stroke="#8D949B" stroke-width="2"/>
  <rect x="26" y="26" width="76" height="76" rx="4" fill="#D6DADF" stroke="#252B31" stroke-width="2.5"/>
  <circle cx="64" cy="64" r="28" fill="#F2F4F6" stroke="#252B31" stroke-width="2.5"/>
  <line x1="36" y1="64" x2="92" y2="64" stroke="#252B31" stroke-width="2"/>
  <text x="64" y="57" text-anchor="middle" font-family="sans-serif" font-size="13" font-weight="bold" fill="#1F252B">FIC</text>
  <text x="64" y="80" text-anchor="middle" font-family="sans-serif" font-size="12" fill="#3A424A">201</text>
</svg>"##,
    },
    SymbolAsset {
        id: "hmilib-psd-interlock",
        name_en: "SIS / PSD Interlock Badge (Neutral)",
        name_pt: "Selo de Intertravamento SIS / PSD",
        category: "Safety & Alarms",
        source: SymbolSource::HmiLibrary,
        svg: r##"<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="0 0 128 128">
  <rect x="4" y="4" width="120" height="120" rx="10" fill="#C0C0C0" stroke="#8D949B" stroke-width="2"/>
  <rect x="20" y="36" width="88" height="56" rx="4" fill="#E8EAEC" stroke="#5A4B4B" stroke-width="2.5"/>
  <rect x="20" y="36" width="88" height="22" rx="3" fill="#6A5A5A"/>
  <text x="64" y="51" text-anchor="middle" font-family="sans-serif" font-size="12" font-weight="bold" fill="#F2F4F6">PSD / SIS</text>
  <rect x="28" y="64" width="72" height="20" rx="2" fill="#F2F4F6" stroke="#9AA2AA" stroke-width="1.5"/>
</svg>"##,
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_includes_permissive_hmi_source_and_accurate_credits() {
        assert!(!SYMBOLS.is_empty());
        assert!(SYMBOLS.iter().all(|s| s.source == SymbolSource::HmiLibrary));
        assert!(THIRD_PARTY_CREDITS
            .iter()
            .any(|(name, lic, _)| *name == "HMI Library" && *lic == "CC BY 4.0"));
        assert!(!THIRD_PARTY_CREDITS
            .iter()
            .any(|(name, _, _)| *name == "FUXA Shapes" || *name == "iced"));
    }

    #[test]
    fn every_embedded_symbol_is_valid_svg_markup_without_active_alarm_colors() {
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
            assert!(!sym.svg.contains("#EE3124"));
            assert!(!sym.svg.contains("#FF0000"));
        }
    }
}
