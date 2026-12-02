//! Exportador de widgets SVG dinâmicos para FUXA (MIT, compatível com FUXA >= 1.3.6).
//!
//! Gera widgets SVG autocontidos com bloco de parâmetros `//!export-start` / `//!export-end`
//! (`_pn_` numérico, `_ps_` string, `_pc_` cor) e hooks `putValue` / `postValue`.

pub mod fuxa_exporter;

pub use fuxa_exporter::{FuxaExporter, FUXA_MIN_VERSION};
