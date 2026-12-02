//! Conversao de caminhos vetoriais em entidades (linhas e circulos).
//!
//! Modulo puro, sem dependencia do PDFium. Regras:
//! - cada `LineTo` vira uma linha; `Close` fecha o subcaminho com mais uma linha;
//! - um subcaminho com 12 pontos de Bezier (4 curvas) e bbox quase quadrada vira circulo;
//! - qualquer outra curva e contada em `skipped_subpaths` (nao e convertida).

use crate::types::PdfEntityKind;

/// Matriz afim 2D no formato PDF: x' = a*x + c*y + e; y' = b*x + d*y + f.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Affine {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub e: f64,
    pub f: f64,
}

impl Affine {
    pub const IDENTITY: Affine = Affine {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        e: 0.0,
        f: 0.0,
    };

    pub fn apply(&self, x: f64, y: f64) -> (f64, f64) {
        (
            self.a * x + self.c * y + self.e,
            self.b * x + self.d * y + self.f,
        )
    }
}

/// Segmento de caminho. `BezierPoint` e um ponto (controle ou destino) de uma curva cubica.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PathSeg {
    MoveTo(f64, f64),
    LineTo(f64, f64),
    BezierPoint(f64, f64),
    Close,
}

#[derive(Debug, Default, PartialEq)]
pub struct PathResult {
    pub entities: Vec<PdfEntityKind>,
    pub skipped_subpaths: usize,
}

/// Razao maxima entre a diferenca das dimensoes e a maior dimensao para aceitar circulo.
const CIRCLE_TOLERANCE: f64 = 0.02;

pub fn path_to_entities(segs: &[PathSeg], matrix: &Affine) -> PathResult {
    let mut result = PathResult::default();
    let mut current: Vec<PathSeg> = Vec::new();

    for seg in segs {
        if let PathSeg::MoveTo(..) = seg {
            flush(&current, matrix, &mut result);
            current.clear();
        }
        current.push(*seg);
    }
    flush(&current, matrix, &mut result);
    result
}

fn line(p: (f64, f64), q: (f64, f64)) -> PdfEntityKind {
    PdfEntityKind::Line {
        x1: p.0,
        y1: p.1,
        x2: q.0,
        y2: q.1,
    }
}

fn flush(sub: &[PathSeg], matrix: &Affine, out: &mut PathResult) {
    let Some((first, rest)) = sub.split_first() else {
        return;
    };
    if rest.is_empty() {
        return;
    }

    let start = match *first {
        PathSeg::MoveTo(x, y) => matrix.apply(x, y),
        _ => {
            out.skipped_subpaths += 1;
            return;
        }
    };

    if sub.iter().any(|s| matches!(s, PathSeg::BezierPoint(..))) {
        match try_circle(sub, matrix) {
            Some(circle) => out.entities.push(circle),
            None => out.skipped_subpaths += 1,
        }
        return;
    }

    let mut prev = start;
    let mut closed = false;
    for seg in rest {
        match *seg {
            PathSeg::LineTo(x, y) => {
                let p = matrix.apply(x, y);
                out.entities.push(line(prev, p));
                prev = p;
            }
            PathSeg::Close => closed = true,
            _ => {}
        }
    }

    let gap = ((prev.0 - start.0).powi(2) + (prev.1 - start.1).powi(2)).sqrt();
    if closed && gap > 1e-9 {
        out.entities.push(line(prev, start));
    }
}

fn try_circle(sub: &[PathSeg], matrix: &Affine) -> Option<PdfEntityKind> {
    let mut points: Vec<(f64, f64)> = Vec::new();
    let mut beziers = 0usize;

    for seg in sub {
        match *seg {
            PathSeg::MoveTo(x, y) => points.push(matrix.apply(x, y)),
            PathSeg::BezierPoint(x, y) => {
                beziers += 1;
                points.push(matrix.apply(x, y));
            }
            PathSeg::LineTo(..) => return None,
            PathSeg::Close => {}
        }
    }

    if beziers != 12 {
        return None;
    }

    let min_x = points.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
    let max_x = points.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max);
    let min_y = points.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    let max_y = points.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);

    let w = max_x - min_x;
    let h = max_y - min_y;
    let larger = w.max(h);
    if larger <= 0.0 || (w - h).abs() / larger > CIRCLE_TOLERANCE {
        return None;
    }

    Some(PdfEntityKind::Circle {
        cx: (min_x + max_x) / 2.0,
        cy: (min_y + max_y) / 2.0,
        r: (w + h) / 4.0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(res: &PathResult) -> Vec<(f64, f64, f64, f64)> {
        res.entities
            .iter()
            .filter_map(|e| match e {
                PdfEntityKind::Line { x1, y1, x2, y2 } => Some((*x1, *y1, *x2, *y2)),
                _ => None,
            })
            .collect()
    }

    fn circle_segs(cx: f64, cy: f64, r: f64) -> Vec<PathSeg> {
        let k = 0.552_284_749_8 * r;
        vec![
            PathSeg::MoveTo(cx + r, cy),
            PathSeg::BezierPoint(cx + r, cy + k),
            PathSeg::BezierPoint(cx + k, cy + r),
            PathSeg::BezierPoint(cx, cy + r),
            PathSeg::BezierPoint(cx - k, cy + r),
            PathSeg::BezierPoint(cx - r, cy + k),
            PathSeg::BezierPoint(cx - r, cy),
            PathSeg::BezierPoint(cx - r, cy - k),
            PathSeg::BezierPoint(cx - k, cy - r),
            PathSeg::BezierPoint(cx, cy - r),
            PathSeg::BezierPoint(cx + k, cy - r),
            PathSeg::BezierPoint(cx + r, cy - k),
            PathSeg::BezierPoint(cx + r, cy),
            PathSeg::Close,
        ]
    }

    #[test]
    fn linha_simples() {
        let segs = [PathSeg::MoveTo(0.0, 0.0), PathSeg::LineTo(10.0, 0.0)];
        let res = path_to_entities(&segs, &Affine::IDENTITY);
        assert_eq!(lines(&res), vec![(0.0, 0.0, 10.0, 0.0)]);
        assert_eq!(res.skipped_subpaths, 0);
    }

    #[test]
    fn retangulo_fechado_gera_quatro_linhas() {
        let segs = [
            PathSeg::MoveTo(0.0, 0.0),
            PathSeg::LineTo(10.0, 0.0),
            PathSeg::LineTo(10.0, 5.0),
            PathSeg::LineTo(0.0, 5.0),
            PathSeg::Close,
        ];
        let res = path_to_entities(&segs, &Affine::IDENTITY);
        let l = lines(&res);
        assert_eq!(l.len(), 4);
        assert_eq!(l[3], (0.0, 5.0, 0.0, 0.0));
    }

    #[test]
    fn polilinha_aberta_nao_fecha() {
        let segs = [
            PathSeg::MoveTo(0.0, 0.0),
            PathSeg::LineTo(1.0, 0.0),
            PathSeg::LineTo(1.0, 1.0),
        ];
        let res = path_to_entities(&segs, &Affine::IDENTITY);
        assert_eq!(lines(&res).len(), 2);
    }

    #[test]
    fn dois_subcaminhos_sao_separados() {
        let segs = [
            PathSeg::MoveTo(0.0, 0.0),
            PathSeg::LineTo(1.0, 0.0),
            PathSeg::MoveTo(5.0, 5.0),
            PathSeg::LineTo(6.0, 5.0),
        ];
        let res = path_to_entities(&segs, &Affine::IDENTITY);
        let l = lines(&res);
        assert_eq!(l.len(), 2);
        assert_eq!(l[1], (5.0, 5.0, 6.0, 5.0));
    }

    #[test]
    fn translacao_da_matriz_e_aplicada() {
        let m = Affine {
            e: 100.0,
            f: 50.0,
            ..Affine::IDENTITY
        };
        let segs = [PathSeg::MoveTo(0.0, 0.0), PathSeg::LineTo(10.0, 0.0)];
        let res = path_to_entities(&segs, &m);
        assert_eq!(lines(&res), vec![(100.0, 50.0, 110.0, 50.0)]);
    }

    #[test]
    fn quatro_curvas_formam_circulo() {
        let res = path_to_entities(&circle_segs(1.0, 2.0, 5.0), &Affine::IDENTITY);
        match res.entities.as_slice() {
            [PdfEntityKind::Circle { cx, cy, r }] => {
                assert!((cx - 1.0).abs() < 1e-6);
                assert!((cy - 2.0).abs() < 1e-6);
                assert!((r - 5.0).abs() < 1e-6);
            }
            other => panic!("esperado um circulo: {other:?}"),
        }
    }

    #[test]
    fn escala_uniforme_dobra_o_raio() {
        let m = Affine {
            a: 2.0,
            d: 2.0,
            ..Affine::IDENTITY
        };
        let res = path_to_entities(&circle_segs(0.0, 0.0, 5.0), &m);
        match res.entities.as_slice() {
            [PdfEntityKind::Circle { r, .. }] => assert!((r - 10.0).abs() < 1e-6),
            other => panic!("esperado um circulo: {other:?}"),
        }
    }

    #[test]
    fn elipse_nao_vira_circulo() {
        let m = Affine {
            a: 2.0,
            ..Affine::IDENTITY
        };
        let res = path_to_entities(&circle_segs(0.0, 0.0, 5.0), &m);
        assert!(res.entities.is_empty());
        assert_eq!(res.skipped_subpaths, 1);
    }

    #[test]
    fn move_to_isolado_e_ignorado() {
        let res = path_to_entities(&[PathSeg::MoveTo(1.0, 1.0)], &Affine::IDENTITY);
        assert!(res.entities.is_empty());
        assert_eq!(res.skipped_subpaths, 0);
    }
}
