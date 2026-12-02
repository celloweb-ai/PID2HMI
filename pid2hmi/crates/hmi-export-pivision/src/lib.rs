//! Exportação para AVEVA PI Vision alinhada à realidade técnica da plataforma:
//!
//! 1. **Modo fundo estático (≤ 2 MB) + lista de tags**: o PI Vision importa SVGs comuns
//!    apenas como imagem estática de fundo (limite rígido de 2 MB), sem vínculo dinâmico por
//!    `data-tag`. O pacote entrega `background.svg` (≤ 2 MB) + `tags.csv` + `tags.json`.
//! 2. **Modo Custom Symbol (HTML + AngularJS)**: para telas dinâmicas com atualização de
//!    dados em tempo real no PI Vision, gera o pacote de extensibilidade (`sym-<nome>.js`,
//!    `sym-<nome>-template.html`, `sym-<nome>-config.html`, `README.txt`).

pub mod pivision_exporter;

pub use pivision_exporter::{
    PiVisionCustomSymbolPackage, PiVisionExporter, PiVisionStaticBundle, PI_VISION_MAX_SVG_BYTES,
};
