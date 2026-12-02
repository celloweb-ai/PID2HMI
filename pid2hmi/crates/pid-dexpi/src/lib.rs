//! Serializador clean-room em Rust para o padrão intermediário DEXPI 2.0.1 XML
//! usando `quick-xml 0.42.0` (MIT), sem reutilização de código AGPL/GPL.

pub mod serializer;

pub use serializer::{export_dexpi_xml, DexpiExporter, DEXPI_SPEC_VERSION};
