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

/// Calcula a Interseção sobre União (IoU) entre duas bounding boxes `[x_min, y_min, x_max, y_max]`.
pub fn bbox_iou(a: [f64; 4], b: [f64; 4]) -> f64 {
    let x1 = a[0].max(b[0]);
    let y1 = a[1].max(b[1]);
    let x2 = a[2].min(b[2]);
    let y2 = a[3].min(b[3]);
    let inter_w = (x2 - x1).max(0.0);
    let inter_h = (y2 - y1).max(0.0);
    let inter = inter_w * inter_h;
    if inter <= 0.0 {
        return 0.0;
    }
    let area_a = (a[2] - a[0]).max(0.0) * (a[3] - a[1]).max(0.0);
    let area_b = (b[2] - b[0]).max(0.0) * (b[3] - b[1]).max(0.0);
    let union = area_a + area_b - inter;
    if union <= 0.0 {
        0.0
    } else {
        inter / union
    }
}

fn normalized_span_key(text: &str) -> String {
    text.trim()
        .to_ascii_uppercase()
        .replace([' ', '_', '–', '—'], "-")
}

/// Weighted Box Fusion (WBF) para fusão de spans OCR provenientes de tiles sobrepostos
/// (padrão PID2Graph / SynthPID com sobreposição >= 50% em folhas A0/4500×7000 px).
///
/// Agrupa detecções da mesma página com texto compatível e `IoU >= iou_threshold`,
/// calculando a caixa fundida pela média ponderada pela confiança de cada detecção
/// sem descartar vizinhos distintos.
pub fn fuse_overlapping_tile_spans_wbf(
    spans: &[OcrTextSpan],
    iou_threshold: f64,
) -> Vec<OcrTextSpan> {
    let threshold = if iou_threshold.is_finite() {
        iou_threshold.clamp(0.05, 0.99)
    } else {
        0.5
    };

    let mut ordered: Vec<&OcrTextSpan> = spans
        .iter()
        .filter(|s| {
            s.confidence.is_finite()
                && s.confidence > 0.0
                && s.bbox.iter().all(|v| v.is_finite())
                && !s.text.trim().is_empty()
        })
        .collect();
    ordered.sort_by(|a, b| {
        b.confidence
            .partial_cmp(&a.confidence)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.page.cmp(&b.page))
            .then_with(|| a.text.cmp(&b.text))
    });

    struct Cluster<'a> {
        members: Vec<&'a OcrTextSpan>,
        fused_bbox: [f64; 4],
        text_key: String,
        page: usize,
    }

    let mut clusters: Vec<Cluster<'_>> = Vec::new();
    for span in ordered {
        let key = normalized_span_key(&span.text);
        let mut best_idx: Option<usize> = None;
        let mut best_iou = 0.0;
        for (idx, cluster) in clusters.iter().enumerate() {
            if cluster.page != span.page || cluster.text_key != key {
                continue;
            }
            let iou = bbox_iou(cluster.fused_bbox, span.bbox);
            if iou >= threshold && iou > best_iou {
                best_iou = iou;
                best_idx = Some(idx);
            }
        }
        if let Some(idx) = best_idx {
            let cluster = &mut clusters[idx];
            cluster.members.push(span);
            let mut sum_w = 0.0_f64;
            let mut acc = [0.0_f64; 4];
            for m in &cluster.members {
                let w = (m.confidence as f64).max(1e-4);
                sum_w += w;
                for (i, acc_i) in acc.iter_mut().enumerate() {
                    *acc_i += m.bbox[i] * w;
                }
            }
            cluster.fused_bbox = [
                acc[0] / sum_w,
                acc[1] / sum_w,
                acc[2] / sum_w,
                acc[3] / sum_w,
            ];
        } else {
            clusters.push(Cluster {
                members: vec![span],
                fused_bbox: span.bbox,
                text_key: key,
                page: span.page,
            });
        }
    }

    clusters
        .into_iter()
        .map(|cluster| {
            let lead = cluster.members[0];
            let avg_conf: f32 = cluster.members.iter().map(|m| m.confidence).sum::<f32>()
                / (cluster.members.len() as f32);
            // Mantém confiança conservadora limitada a 1.0, combinando o melhor tile com a média do cluster.
            let fused_conf = (lead.confidence * 0.7 + avg_conf * 0.3).clamp(0.0, 1.0);
            OcrTextSpan {
                text: lead.text.clone(),
                confidence: fused_conf,
                bbox: cluster.fused_bbox,
                orientation_deg: lead.orientation_deg,
                page: cluster.page,
            }
        })
        .collect()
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

    #[test]
    fn wbf_fuses_overlapping_tile_detections_and_preserves_distinct_neighbors() {
        let spans = vec![
            // Mesmo tag detectado em 2 tiles com >=50% de sobreposição
            OcrTextSpan {
                text: "PT-101".into(),
                confidence: 0.90,
                bbox: [100.0, 200.0, 180.0, 224.0],
                orientation_deg: Some(0.0),
                page: 1,
            },
            OcrTextSpan {
                text: "PT-101".into(),
                confidence: 0.80,
                bbox: [104.0, 202.0, 184.0, 226.0],
                orientation_deg: Some(0.0),
                page: 1,
            },
            // Vizinho distinto em região separada: deve ser preservado
            OcrTextSpan {
                text: "FT-102".into(),
                confidence: 0.92,
                bbox: [300.0, 200.0, 380.0, 224.0],
                orientation_deg: Some(90.0),
                page: 1,
            },
        ];

        assert!(bbox_iou(spans[0].bbox, spans[1].bbox) >= 0.5);
        let fused = fuse_overlapping_tile_spans_wbf(&spans, 0.5);
        assert_eq!(fused.len(), 2);

        let pt = fused
            .iter()
            .find(|s| s.text == "PT-101")
            .expect("PT-101 fused");
        // Coordenada x_min deve ficar entre 100 e 104, mais próxima de 100 (maior confiança 0.90)
        assert!(pt.bbox[0] > 101.0 && pt.bbox[0] < 102.5);
        assert!(pt.confidence > 0.85 && pt.confidence <= 1.0);
        assert!(fused.iter().any(|s| s.text == "FT-102"));
    }
}
