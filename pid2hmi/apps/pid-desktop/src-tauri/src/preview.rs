//! Cálculo de layout normalizado ISA-101 para a prévia interativa HMI no WebView Tauri.

use crate::domain::Project;
use serde::Serialize;
use std::collections::BTreeSet;

pub const VIEWPORT_W: f64 = 1200.0;
pub const VIEWPORT_H: f64 = 720.0;
const MARGIN: f64 = 72.0;

#[derive(Debug, Clone, Serialize)]
pub struct PreviewItem {
    pub index: usize,
    pub tag: String,
    pub function: String,
    pub unit: String,
    pub description: String,
    pub alarms_summary: String,
    pub assignment_source: String,
    pub decision: String,
    pub layer: String,
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct PreviewData {
    pub width: f64,
    pub height: f64,
    pub layers: Vec<String>,
    pub items: Vec<PreviewItem>,
}

/// Constrói posições normalizadas em espaço SVG (`1200x720`) preservando a geometria
/// relativa do P&ID quando há coordenadas X/Y ou organizando em grade limpa caso contrário.
pub fn build_preview_data(project: &Project) -> PreviewData {
    if project.instruments.is_empty() {
        return PreviewData {
            width: VIEWPORT_W,
            height: VIEWPORT_H,
            layers: Vec::new(),
            items: Vec::new(),
        };
    }

    let mut layers = BTreeSet::new();
    let mut xs = Vec::new();
    let mut ys = Vec::new();
    for inst in &project.instruments {
        layers.insert(if inst.layer.is_empty() {
            "DEFAULT".to_string()
        } else {
            inst.layer.clone()
        });
        if let (Some(x), Some(y)) = (inst.x, inst.y) {
            if x.is_finite() && y.is_finite() {
                xs.push(x);
                ys.push(y);
            }
        }
    }

    let min_x = xs.iter().copied().fold(f64::INFINITY, f64::min);
    let max_x = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let min_y = ys.iter().copied().fold(f64::INFINITY, f64::min);
    let max_y = ys.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let span_x = (max_x - min_x).abs();
    let span_y = (max_y - min_y).abs();
    let has_coords = !xs.is_empty() && (span_x > 1e-3 || span_y > 1e-3);

    let cols = ((project.instruments.len() as f64).sqrt().ceil() as usize).max(1);
    let rows = project.instruments.len().div_ceil(cols).max(1);
    let usable_w = VIEWPORT_W - 2.0 * MARGIN;
    let usable_h = VIEWPORT_H - 2.0 * MARGIN;

    let mut items = Vec::with_capacity(project.instruments.len());
    for (index, inst) in project.instruments.iter().enumerate() {
        let (x, y) = if has_coords {
            if let (Some(rx), Some(ry)) = (inst.x, inst.y) {
                let nx = if span_x > 1e-3 {
                    MARGIN + ((rx - min_x) / span_x) * usable_w
                } else {
                    VIEWPORT_W * 0.5
                };
                let ny = if span_y > 1e-3 {
                    MARGIN + ((ry - min_y) / span_y) * usable_h
                } else {
                    VIEWPORT_H * 0.5
                };
                (nx, ny)
            } else {
                grid_pos(index, cols, rows, usable_w, usable_h)
            }
        } else {
            grid_pos(index, cols, rows, usable_w, usable_h)
        };

        let layer = if inst.layer.is_empty() {
            "DEFAULT".to_string()
        } else {
            inst.layer.clone()
        };
        let alarms_summary = inst
            .alarms
            .as_ref()
            .filter(|a| a.has_any())
            .map(pid_tags::AlarmLimits::summary)
            .unwrap_or_default();

        items.push(PreviewItem {
            index,
            tag: inst.tag.clone(),
            function: inst.function.clone(),
            unit: inst.unit.clone(),
            description: inst.description.clone(),
            alarms_summary,
            assignment_source: inst.assignment_source.clone(),
            decision: inst.decision.clone(),
            layer,
            x,
            y,
        });
    }

    PreviewData {
        width: VIEWPORT_W,
        height: VIEWPORT_H,
        layers: layers.into_iter().collect(),
        items,
    }
}

fn grid_pos(index: usize, cols: usize, rows: usize, usable_w: f64, usable_h: f64) -> (f64, f64) {
    let c = index % cols;
    let r = index / cols;
    let x = if cols == 1 {
        VIEWPORT_W * 0.5
    } else {
        MARGIN + (c as f64 / (cols - 1) as f64) * usable_w
    };
    let y = if rows == 1 {
        VIEWPORT_H * 0.5
    } else {
        MARGIN + (r as f64 / (rows - 1) as f64) * usable_h
    };
    (x, y)
}
