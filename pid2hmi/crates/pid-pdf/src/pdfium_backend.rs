//! Backend PDFium (feature `pdfium`).
//!
//! A compatibilidade das APIs ainda precisa de validacao pelo CI.
//! A extracao em tempo de execucao exige uma biblioteca PDFium compativel.
//! Objetos `XObjectForm` (blocos achatados) NAO sao percorridos.
//!
//! ## Integridade da biblioteca dinâmica externa (`pdfium`)
//! Por padrão, o carregamento dinâmico de `pdfium.dll` / `libpdfium.so` não realiza
//! verificação de assinatura digital Authenticode/ELF da DLL externa. Para endurecer o
//! carregamento em ambientes controlados, defina `PID2HMI_PDFIUM_SHA256=<hex_64_chars>`:
//! quando presente, o hash SHA-256 do arquivo local (`./pdfium.dll` / `./libpdfium.so`)
//! é verificado antes do `dlopen`/`LoadLibrary`, e o fallback para biblioteca do sistema
//! é desativado caso o hash não corresponda.

use pdfium_render::prelude::{
    PdfPageObject, PdfPageObjectCommon, PdfPageObjectsCommon, PdfPathSegmentType, PdfPathSegments,
    Pdfium,
};
use std::path::Path;

use crate::classify::classify_page;
use crate::error::{PdfError, Result};
use crate::path::{path_to_entities, Affine, PathSeg};
use crate::types::{Origin, PageStats, PdfDocument, PdfEntity, PdfEntityKind, PdfPage, SourceRef};

/// Computes lowercase hex SHA-256 (FIPS 180-4) without external crate dependencies.
fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = Vec::with_capacity((data.len() + 9).div_ceil(64) * 64);
    msg.extend_from_slice(data);
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for (i, word) in chunk.as_chunks::<4>().0.iter().enumerate() {
            w[i] = u32::from_be_bytes(*word);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        let next = [a, b, c, d, e, f, g, hh];
        for (slot, delta) in h.iter_mut().zip(next) {
            *slot = slot.wrapping_add(delta);
        }
    }

    let mut out = String::with_capacity(64);
    for word in h {
        use std::fmt::Write;
        let _ = write!(&mut out, "{word:08x}");
    }
    out
}

fn verify_library_sha256(lib_path: &Path, expected_hex: &str) -> Result<()> {
    let expected = expected_hex.trim().to_ascii_lowercase();
    if expected.len() != 64 || !expected.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(PdfError::PdfiumUnavailable(
            "PID2HMI_PDFIUM_SHA256 inválido: esperado hash SHA-256 hexadecimal de 64 caracteres."
                .to_string(),
        ));
    }
    let bytes = std::fs::read(lib_path).map_err(|e| {
        PdfError::PdfiumUnavailable(format!(
            "falha ao ler biblioteca PDFium '{}' para verificação SHA-256: {e}",
            lib_path.display()
        ))
    })?;
    let actual = sha256_hex(&bytes);
    if actual != expected {
        return Err(PdfError::PdfiumUnavailable(format!(
            "SHA-256 da biblioteca PDFium '{}' diverge do esperado em PID2HMI_PDFIUM_SHA256",
            lib_path.display()
        )));
    }
    Ok(())
}

fn bind() -> Result<Pdfium> {
    let local_lib = Pdfium::pdfium_platform_library_name_at_path("./");
    if let Ok(expected_sha) = std::env::var("PID2HMI_PDFIUM_SHA256") {
        if !expected_sha.trim().is_empty() {
            verify_library_sha256(Path::new(&local_lib), &expected_sha)?;
            let bindings = Pdfium::bind_to_library(&local_lib)
                .map_err(|e| PdfError::PdfiumUnavailable(e.to_string()))?;
            return Ok(Pdfium::new(bindings));
        }
    }
    let bindings = Pdfium::bind_to_library(&local_lib)
        .or_else(|_| Pdfium::bind_to_system_library())
        .map_err(|e| PdfError::PdfiumUnavailable(e.to_string()))?;
    Ok(Pdfium::new(bindings))
}

fn vector_source(page: usize) -> SourceRef {
    SourceRef {
        page,
        origin: Origin::PdfVector,
        bbox: None,
        confidence: 1.0,
    }
}

pub fn extract_with_pdfium(bytes: &[u8]) -> Result<PdfDocument> {
    let pdfium = bind()?;
    let document = pdfium
        .load_pdf_from_byte_slice(bytes, None)
        .map_err(|e| PdfError::InvalidPdf(e.to_string()))?;

    let mut pages = Vec::new();

    for (index, page) in document.pages().iter().enumerate() {
        let width_pt = page.width().value as f64;
        let height_pt = page.height().value as f64;
        let page_area = (width_pt * height_pt).max(1.0);

        let mut stats = PageStats {
            path_objects: 0,
            text_objects: 0,
            image_objects: 0,
            image_area_ratio: 0.0,
        };
        let mut image_area = 0.0_f64;
        let mut entities: Vec<PdfEntity> = Vec::new();

        for object in page.objects().iter() {
            match &object {
                PdfPageObject::Path(path) => {
                    stats.path_objects += 1;

                    let matrix = path
                        .matrix()
                        .map(|m| Affine {
                            a: m.a() as f64,
                            b: m.b() as f64,
                            c: m.c() as f64,
                            d: m.d() as f64,
                            e: m.e() as f64,
                            f: m.f() as f64,
                        })
                        .unwrap_or(Affine::IDENTITY);

                    let mut segs: Vec<PathSeg> = Vec::new();
                    for seg in path.segments().iter() {
                        let (px, py) = seg.point();
                        let (x, y) = (px.value as f64, py.value as f64);
                        match seg.segment_type() {
                            PdfPathSegmentType::MoveTo => segs.push(PathSeg::MoveTo(x, y)),
                            PdfPathSegmentType::LineTo => segs.push(PathSeg::LineTo(x, y)),
                            PdfPathSegmentType::BezierTo => segs.push(PathSeg::BezierPoint(x, y)),
                            _ => {}
                        }
                        if seg.is_close() {
                            segs.push(PathSeg::Close);
                        }
                    }

                    for kind in path_to_entities(&segs, &matrix).entities {
                        entities.push(PdfEntity {
                            kind,
                            source: vector_source(index),
                        });
                    }
                }
                PdfPageObject::Text(text) => {
                    stats.text_objects += 1;
                    let content = text.text();
                    if content.trim().is_empty() {
                        continue;
                    }
                    let (x, y) = text.get_translation();
                    entities.push(PdfEntity {
                        kind: PdfEntityKind::Text {
                            x: x.value as f64,
                            y: y.value as f64,
                            content,
                        },
                        source: vector_source(index),
                    });
                }
                PdfPageObject::Image(image) => {
                    stats.image_objects += 1;
                    if let (Ok(w), Ok(h)) = (
                        PdfPageObjectCommon::width(image),
                        PdfPageObjectCommon::height(image),
                    ) {
                        image_area += (w.value as f64) * (h.value as f64);
                    }
                }
                _ => {}
            }
        }

        stats.image_area_ratio = (image_area / page_area).min(1.0);
        let kind = classify_page(&stats);

        pages.push(PdfPage {
            index,
            width_pt,
            height_pt,
            kind,
            entities,
        });
    }

    Ok(PdfDocument { pages })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_matches_fips_180_4_vector() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }
}
