//! Pós-processamento de spans OCR para extração de tags ISA-5.1 (incluindo tags rotacionados em 90°/270°).

use pid_isa::{find_tags, parse_tag};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Região de texto reconhecida por OCR em uma imagem ou página rasterizada de P&ID.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OcrTextSpan {
    pub text: String,
    pub confidence: f32,
    /// Bounding box `[x_min, y_min, x_max, y_max]` em pixels (origem topo-esquerda).
    pub bbox: [f64; 4],
    /// Ângulo de orientação da linha de texto classificado pelo `PP-LCNet_x1_0_textline_ori` (ex.: 0, 90, 180, 270).
    pub orientation_deg: Option<f32>,
    pub page: usize,
}

/// Tag candidata ISA extraída de spans OCR com rastreabilidade de rotação e confiança.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OcrTagCandidate {
    pub tag_code: String,
    pub raw_text: String,
    pub confidence: f32,
    pub bbox: [f64; 4],
    pub orientation_deg: Option<f32>,
    /// Indica se o texto foi detectado rotacionado (~90° ou ~270°, típico de linhas verticais).
    pub rotated: bool,
    pub page: usize,
}

/// Retorna `true` se o ângulo de orientação estiver próximo de 90° ou 270° (±20°).
pub fn is_rotated_90_or_270(angle_deg: Option<f32>) -> bool {
    let Some(deg) = angle_deg.filter(|a| a.is_finite()) else {
        return false;
    };
    let norm = deg.rem_euclid(360.0);
    (norm - 90.0).abs() <= 20.0 || (norm - 270.0).abs() <= 20.0
}

fn is_letters_token(s: &str) -> bool {
    let t = s.trim();
    (2..=5).contains(&t.len()) && t.chars().all(|c| c.is_ascii_uppercase())
}

fn is_suffix_token(s: &str) -> bool {
    let t = s.trim();
    !t.is_empty()
        && t.len() <= 16
        && t.chars().any(|c| c.is_ascii_digit())
        && t.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '/')
}

fn merge_bbox(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    [
        a[0].min(b[0]),
        a[1].min(b[1]),
        a[2].max(b[2]),
        a[3].max(b[3]),
    ]
}

fn span_center(b: [f64; 4]) -> (f64, f64) {
    ((b[0] + b[2]) * 0.5, (b[1] + b[3]) * 0.5)
}

fn span_extent(b: [f64; 4]) -> (f64, f64) {
    ((b[2] - b[0]).abs().max(1.0), (b[3] - b[1]).abs().max(1.0))
}

/// Extrai tags ISA candidatas a partir de spans OCR:
/// 1. Extração direta de tags completas em qualquer orientação (0°, 90°, 180°, 270°).
/// 2. Associação espacial de bolhas divididas em duas linhas (`PIT` + `3326-41`), tanto
///    na vertical (0°/180°) quanto na horizontal quando a bolha está rotacionada (90°/270°).
/// 3. Deduplicação por `tag_code` normalizado mantendo o candidato de maior confiança.
pub fn extract_pid_tags_from_spans(
    spans: &[OcrTextSpan],
    min_confidence: f32,
) -> Vec<OcrTagCandidate> {
    let threshold = if min_confidence.is_finite() {
        min_confidence.clamp(0.0, 1.0)
    } else {
        0.5
    };

    let valid_spans: Vec<&OcrTextSpan> = spans
        .iter()
        .filter(|s| {
            s.confidence.is_finite()
                && s.confidence >= threshold
                && s.bbox.iter().all(|v| v.is_finite())
        })
        .collect();

    let mut best_by_tag: HashMap<String, OcrTagCandidate> = HashMap::new();
    let mut record = |cand: OcrTagCandidate| {
        let replace = best_by_tag
            .get(&cand.tag_code)
            .map(|prev| cand.confidence > prev.confidence)
            .unwrap_or(true);
        if replace {
            best_by_tag.insert(cand.tag_code.clone(), cand);
        }
    };

    // Passo 1: tags completas em um único span OCR
    for span in &valid_spans {
        let rotated = is_rotated_90_or_270(span.orientation_deg);
        for found in find_tags(&span.text) {
            record(OcrTagCandidate {
                tag_code: found.tag.full_code(),
                raw_text: span.text.trim().to_string(),
                confidence: span.confidence,
                bbox: span.bbox,
                orientation_deg: span.orientation_deg,
                rotated,
                page: span.page,
            });
        }
    }

    // Passo 2: bolhas divididas (letras + sufixo numérico próximos na mesma página e orientação compatível)
    let letters: Vec<&OcrTextSpan> = valid_spans
        .iter()
        .copied()
        .filter(|s| is_letters_token(&s.text))
        .collect();
    let suffixes: Vec<&OcrTextSpan> = valid_spans
        .iter()
        .copied()
        .filter(|s| is_suffix_token(&s.text))
        .collect();

    for l in &letters {
        let l_rot = is_rotated_90_or_270(l.orientation_deg);
        let (lx, ly) = span_center(l.bbox);
        let (lw, lh) = span_extent(l.bbox);
        let scale = if l_rot { lw } else { lh };

        let mut matches: Vec<&OcrTextSpan> = Vec::new();
        for n in &suffixes {
            if n.page != l.page || is_rotated_90_or_270(n.orientation_deg) != l_rot {
                continue;
            }
            let (nx, ny) = span_center(n.bbox);
            let close = if l_rot {
                // Texto rotacionado em 90°/270°: linhas empilhadas ao longo do eixo X
                (ny - ly).abs() <= lh.max(scale * 1.5)
                    && (nx - lx).abs() > 0.2 * scale
                    && (nx - lx).abs() <= 3.0 * scale
            } else {
                // Texto horizontal: letras acima do número ao longo do eixo Y
                (nx - lx).abs() <= lw.max(scale * 1.5)
                    && (ny - ly) > 0.0
                    && (ny - ly) <= 3.0 * scale
            };
            if close {
                matches.push(n);
            }
        }

        if let [n] = matches.as_slice() {
            let n = *n;
            let combined = format!("{}-{}", l.text.trim(), n.text.trim());
            if let Ok(tag) = parse_tag(&combined) {
                record(OcrTagCandidate {
                    tag_code: tag.full_code(),
                    raw_text: format!("{} / {}", l.text.trim(), n.text.trim()),
                    confidence: l.confidence.min(n.confidence),
                    bbox: merge_bbox(l.bbox, n.bbox),
                    orientation_deg: l.orientation_deg.or(n.orientation_deg),
                    rotated: l_rot,
                    page: l.page,
                });
            }
        }
    }

    let mut out: Vec<OcrTagCandidate> = best_by_tag.into_values().collect();
    out.sort_by(|a, b| a.tag_code.cmp(&b.tag_code));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_horizontal_and_rotated_90_270_tags_with_confidence_filter() {
        let spans = vec![
            OcrTextSpan {
                text: "FT-101".into(),
                confidence: 0.94,
                bbox: [10.0, 20.0, 80.0, 40.0],
                orientation_deg: Some(0.0),
                page: 1,
            },
            OcrTextSpan {
                text: "PT-202".into(),
                confidence: 0.88,
                bbox: [200.0, 50.0, 220.0, 120.0],
                orientation_deg: Some(90.0),
                page: 1,
            },
            OcrTextSpan {
                text: "LT-303".into(),
                confidence: 0.85,
                bbox: [300.0, 50.0, 320.0, 120.0],
                orientation_deg: Some(270.0),
                page: 1,
            },
            // Baixa confiança: deve ser filtrado
            OcrTextSpan {
                text: "TT-999".into(),
                confidence: 0.25,
                bbox: [400.0, 50.0, 460.0, 70.0],
                orientation_deg: Some(0.0),
                page: 1,
            },
            // Bolha dividida rotacionada em 90° (empilhada ao longo de X)
            OcrTextSpan {
                text: "PIT".into(),
                confidence: 0.91,
                bbox: [500.0, 100.0, 518.0, 150.0],
                orientation_deg: Some(90.0),
                page: 1,
            },
            OcrTextSpan {
                text: "3326-41".into(),
                confidence: 0.87,
                bbox: [524.0, 96.0, 542.0, 156.0],
                orientation_deg: Some(90.0),
                page: 1,
            },
        ];

        let tags = extract_pid_tags_from_spans(&spans, 0.5);
        assert_eq!(tags.len(), 4);

        let ft = tags
            .iter()
            .find(|t| t.tag_code == "FT-101")
            .expect("FT-101");
        assert!(!ft.rotated);

        let pt = tags
            .iter()
            .find(|t| t.tag_code == "PT-202")
            .expect("PT-202");
        assert!(pt.rotated);
        assert_eq!(pt.orientation_deg, Some(90.0));

        let lt = tags
            .iter()
            .find(|t| t.tag_code == "LT-303")
            .expect("LT-303");
        assert!(lt.rotated);
        assert_eq!(lt.orientation_deg, Some(270.0));

        let pit = tags
            .iter()
            .find(|t| t.tag_code == "PIT-3326-41")
            .expect("PIT-3326-41");
        assert!(pit.rotated);
        assert!((pit.confidence - 0.87).abs() < 1e-4);
    }
}
