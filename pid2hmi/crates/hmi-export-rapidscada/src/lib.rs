//! Exportação para Rapid SCADA (Apache-2.0): par `fundo.svg` + `esquema.xml` e formato legado `.mim`.

pub mod mim_exporter;

pub use mim_exporter::{MimExporter, RapidScadaSchemePair};
