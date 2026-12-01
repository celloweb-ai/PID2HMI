//! Classificacao de paginas em vetorial, raster, mista ou vazia.
//!
//! Os limiares sao provisorios e precisam de calibracao com PDFs reais.

use crate::types::{PageKind, PageStats};

/// Minimo de caminhos para considerar a pagina vetorial.
pub const MIN_VECTOR_PATHS: usize = 50;
/// Cobertura minima de imagem para considerar a pagina dominada por imagem.
pub const RASTER_IMAGE_AREA_RATIO: f64 = 0.8;

pub fn classify_page(stats: &PageStats) -> PageKind {
    if stats.path_objects == 0 && stats.text_objects == 0 && stats.image_objects == 0 {
        return PageKind::Empty;
    }

    let image_dominant =
        stats.image_objects > 0 && stats.image_area_ratio >= RASTER_IMAGE_AREA_RATIO;
    let has_vector = stats.path_objects >= MIN_VECTOR_PATHS;

    match (has_vector, image_dominant) {
        (true, true) => PageKind::Mixed,
        (true, false) => PageKind::Vector,
        (false, true) => PageKind::Raster,
        (false, false) => {
            if stats.text_objects > 0 || stats.path_objects > 0 {
                PageKind::Vector
            } else {
                PageKind::Raster
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stats(paths: usize, texts: usize, images: usize, ratio: f64) -> PageStats {
        PageStats {
            path_objects: paths,
            text_objects: texts,
            image_objects: images,
            image_area_ratio: ratio,
        }
    }

    #[test]
    fn pagina_sem_objetos_e_vazia() {
        assert_eq!(classify_page(&stats(0, 0, 0, 0.0)), PageKind::Empty);
    }

    #[test]
    fn muitos_caminhos_sem_imagem_e_vetorial() {
        assert_eq!(classify_page(&stats(500, 40, 0, 0.0)), PageKind::Vector);
    }

    #[test]
    fn imagem_cobrindo_a_pagina_e_raster() {
        assert_eq!(classify_page(&stats(0, 0, 1, 0.98)), PageKind::Raster);
    }

    #[test]
    fn caminhos_e_imagem_dominante_e_mista() {
        assert_eq!(classify_page(&stats(200, 10, 1, 0.9)), PageKind::Mixed);
    }

    #[test]
    fn pouco_conteudo_com_texto_e_vetorial() {
        assert_eq!(classify_page(&stats(3, 5, 0, 0.0)), PageKind::Vector);
    }
}
