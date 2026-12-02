//! Canvas gráfico interativo com `iced::widget::canvas::Cache` por camada
//! combinado com renderização SVG via `resvg 0.50.0` (Apache-2.0 OR MIT).

use crate::domain::{Instrument, Project};
use iced::mouse;
use iced::widget::{canvas, image};
use iced::{Color, Point, Rectangle, Renderer, Size, Theme, Vector};
use rstar::{PointDistance, RTree, RTreeObject, AABB};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;

pub const SVG_WIDTH: f32 = 960.0;
pub const SVG_HEIGHT: f32 = 560.0;
const SVG_MARGIN: f32 = 64.0;
const MIN_ZOOM: f32 = 0.25;
const MAX_ZOOM: f32 = 8.0;
const HIT_RADIUS_PX: f32 = 24.0;

/// Eventos emitidos pelo canvas interativo de prévia para o `App`.
#[derive(Debug, Clone)]
pub enum PreviewEvent {
    Pan(Vector),
    ZoomAt {
        factor: f32,
        anchor: Point,
        bounds: Size,
    },
    Select(usize),
}

/// Resultado da rasterização de um SVG via `resvg`.
#[derive(Debug, Clone)]
pub struct RenderedSvg {
    pub width: u32,
    pub height: u32,
    pub handle: image::Handle,
}

/// Posição normalizada de um instrumento no espaço lógico do SVG (`0..SVG_WIDTH`, `0..SVG_HEIGHT`).
#[derive(Debug, Clone)]
pub struct PlacedInstrument {
    pub index: usize,
    pub layer: String,
    pub tag: String,
    pub function: String,
    pub unit: String,
    pub description: String,
    pub alarms: Option<pid_tags::AlarmLimits>,
    pub decision: String,
    pub svg_x: f32,
    pub svg_y: f32,
}

/// Entrada compacta indexada no R*-tree (`rstar 0.14.0`) para hit-testing `O(log N)` no canvas.
#[derive(Debug, Clone, Copy)]
struct HitEntry {
    item_pos: usize,
    svg_x: f32,
    svg_y: f32,
}

impl RTreeObject for HitEntry {
    type Envelope = AABB<[f32; 2]>;

    fn envelope(&self) -> Self::Envelope {
        AABB::from_point([self.svg_x, self.svg_y])
    }
}

impl PointDistance for HitEntry {
    fn distance_2(&self, point: &[f32; 2]) -> f32 {
        let dx = self.svg_x - point[0];
        let dy = self.svg_y - point[1];
        dx * dx + dy * dy
    }
}

/// Layout calculado do projeto no espaço SVG com índice espacial R*-tree.
#[derive(Debug, Clone, Default)]
pub struct PreviewLayout {
    pub items: Vec<PlacedInstrument>,
    pub layers: Vec<String>,
    hit_tree: RTree<HitEntry>,
}

/// Estado persistido em memória da aba `Preview`, com `canvas::Cache` independente por camada.
pub struct PreviewState {
    pub zoom: f32,
    pub pan: Vector,
    pub show_svg_backdrop: bool,
    pub show_vector_layers: bool,
    pub show_grid: bool,
    pub hidden_layers: HashSet<String>,
    pub svg_revision: u64,
    pub svg_source: String,
    pub rendered_svg: Option<RenderedSvg>,
    pub svg_error: Option<String>,
    pub rendering_svg: bool,
    grid_cache: canvas::Cache,
    svg_cache: canvas::Cache,
    layer_caches: HashMap<String, canvas::Cache>,
    overlay_cache: canvas::Cache,
}

impl Default for PreviewState {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            pan: Vector::ZERO,
            show_svg_backdrop: true,
            show_vector_layers: true,
            show_grid: true,
            hidden_layers: HashSet::new(),
            svg_revision: 0,
            svg_source: String::new(),
            rendered_svg: None,
            svg_error: None,
            rendering_svg: false,
            grid_cache: canvas::Cache::default(),
            svg_cache: canvas::Cache::default(),
            layer_caches: HashMap::new(),
            overlay_cache: canvas::Cache::default(),
        }
    }
}

impl PreviewState {
    /// Garante que cada camada conhecida possua seu próprio `canvas::Cache`.
    pub fn sync_layers(&mut self, layers: &[String]) {
        let active: HashSet<&str> = layers.iter().map(String::as_str).collect();
        self.layer_caches
            .retain(|name, _| active.contains(name.as_str()));
        self.hidden_layers
            .retain(|name| active.contains(name.as_str()));
        for layer in layers {
            self.layer_caches.entry(layer.clone()).or_default();
        }
    }

    /// Invalida os caches de todas as camadas, grade, imagem SVG e seleção.
    pub fn clear_all_caches(&mut self) {
        self.grid_cache.clear();
        self.svg_cache.clear();
        self.overlay_cache.clear();
        for cache in self.layer_caches.values_mut() {
            cache.clear();
        }
    }

    /// Invalida apenas o cache da camada de seleção/overlay.
    pub fn clear_overlay(&mut self) {
        self.overlay_cache.clear();
    }

    /// Invalida apenas o cache da imagem SVG rasterizada.
    pub fn clear_svg_cache(&mut self) {
        self.svg_cache.clear();
    }

    /// Alterna a visibilidade de uma camada sem reconstruir o cache das demais.
    pub fn toggle_layer(&mut self, layer: &str) {
        if !self.hidden_layers.remove(layer) {
            self.hidden_layers.insert(layer.to_string());
        }
        if let Some(cache) = self.layer_caches.get_mut(layer) {
            cache.clear();
        }
        self.svg_cache.clear();
        self.overlay_cache.clear();
    }

    pub fn is_layer_visible(&self, layer: &str) -> bool {
        !self.hidden_layers.contains(layer)
    }

    pub fn apply_pan(&mut self, delta: Vector) {
        self.pan.x += delta.x;
        self.pan.y += delta.y;
        self.clear_all_caches();
    }

    pub fn apply_zoom_centered(&mut self, factor: f32) {
        let next = clamp_zoom(self.zoom * factor);
        if (next - self.zoom).abs() > f32::EPSILON {
            self.zoom = next;
            self.clear_all_caches();
        }
    }

    pub fn apply_zoom_at(&mut self, factor: f32, anchor: Point, bounds: Size) {
        let next = clamp_zoom(self.zoom * factor);
        if (next - self.zoom).abs() <= f32::EPSILON {
            return;
        }
        let ratio = next / self.zoom;
        let center = Point::new(bounds.width * 0.5, bounds.height * 0.5);
        let offset = Vector::new(anchor.x - center.x, anchor.y - center.y);
        self.pan.x = offset.x - (offset.x - self.pan.x) * ratio;
        self.pan.y = offset.y - (offset.y - self.pan.y) * ratio;
        self.zoom = next;
        self.clear_all_caches();
    }

    pub fn reset_view(&mut self) {
        self.zoom = 1.0;
        self.pan = Vector::ZERO;
        self.clear_all_caches();
    }

    pub fn next_revision(&mut self) -> u64 {
        self.svg_revision = self.svg_revision.saturating_add(1);
        self.svg_revision
    }
}

/// Restringe o fator de zoom para faixa segura de inspeção.
pub fn clamp_zoom(z: f32) -> f32 {
    if !z.is_finite() {
        1.0
    } else {
        z.clamp(MIN_ZOOM, MAX_ZOOM)
    }
}

/// Normaliza as coordenadas dos instrumentos do projeto para o espaço do SVG.
pub fn build_layout(project: &Project) -> PreviewLayout {
    if project.instruments.is_empty() {
        return PreviewLayout::default();
    }

    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    let mut any_coords = false;
    let mut is_pdf_top_left = false;

    for inst in &project.instruments {
        if !inst.pdf_sources.is_empty() {
            is_pdf_top_left = true;
        }
        if let (Some(x), Some(y)) = (inst.x, inst.y) {
            if x.is_finite() && y.is_finite() {
                any_coords = true;
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
    }

    let usable_w = (SVG_WIDTH - 2.0 * SVG_MARGIN) as f64;
    let usable_h = (SVG_HEIGHT - 2.0 * SVG_MARGIN) as f64;
    let span_x = if any_coords { max_x - min_x } else { 0.0 };
    let span_y = if any_coords { max_y - min_y } else { 0.0 };

    let mut layer_set = BTreeSet::new();
    let mut items = Vec::with_capacity(project.instruments.len());

    let cols = ((project.instruments.len() as f64).sqrt().ceil() as usize).max(1);
    let rows = project.instruments.len().div_ceil(cols).max(1);

    for (index, inst) in project.instruments.iter().enumerate() {
        let layer = normalized_layer(inst);
        layer_set.insert(layer.clone());

        let (svg_x, svg_y) = match (inst.x, inst.y) {
            (Some(x), Some(y)) if any_coords && x.is_finite() && y.is_finite() => {
                let nx = if span_x > 1e-6 {
                    (x - min_x) / span_x
                } else {
                    0.5
                };
                let ny_raw = if span_y > 1e-6 {
                    (y - min_y) / span_y
                } else {
                    0.5
                };
                // DXF usa eixo Y para cima; PDF usa topo-esquerda (Y para baixo).
                let ny = if is_pdf_top_left {
                    ny_raw
                } else {
                    1.0 - ny_raw
                };
                (
                    (SVG_MARGIN as f64 + nx * usable_w) as f32,
                    (SVG_MARGIN as f64 + ny * usable_h) as f32,
                )
            }
            _ => {
                let col = index % cols;
                let row = index / cols;
                let nx = if cols > 1 {
                    col as f64 / (cols - 1) as f64
                } else {
                    0.5
                };
                let ny = if rows > 1 {
                    row as f64 / (rows - 1) as f64
                } else {
                    0.5
                };
                (
                    (SVG_MARGIN as f64 + nx * usable_w) as f32,
                    (SVG_MARGIN as f64 + ny * usable_h) as f32,
                )
            }
        };

        items.push(PlacedInstrument {
            index,
            layer,
            tag: inst.tag.clone(),
            function: inst.function.clone(),
            unit: inst.unit.clone(),
            description: inst.description.clone(),
            alarms: inst.alarms.clone(),
            decision: inst.decision.clone(),
            svg_x,
            svg_y,
        });
    }

    let hit_entries: Vec<HitEntry> = items
        .iter()
        .enumerate()
        .filter(|(_, item)| item.svg_x.is_finite() && item.svg_y.is_finite())
        .map(|(item_pos, item)| HitEntry {
            item_pos,
            svg_x: item.svg_x,
            svg_y: item.svg_y,
        })
        .collect();

    PreviewLayout {
        items,
        layers: layer_set.into_iter().collect(),
        hit_tree: RTree::bulk_load(hit_entries),
    }
}

fn normalized_layer(inst: &Instrument) -> String {
    let trimmed = inst.layer.trim();
    if trimmed.is_empty() {
        "DEFAULT".to_string()
    } else {
        trimmed.to_string()
    }
}

/// Gera o SVG agrupado por camada para renderização exata em `resvg`.
pub fn build_preview_svg(
    layout: &PreviewLayout,
    hidden_layers: &HashSet<String>,
    dark: bool,
) -> String {
    let bg = if dark { "#1B2026" } else { "#F5F7F9" };
    let border = if dark { "#3B444E" } else { "#CBD4DC" };
    let text_main = if dark { "#E5EBF1" } else { "#222B33" };
    let text_sub = if dark { "#A8B5C2" } else { "#55626E" };

    let mut svg = String::with_capacity(2048);
    svg.push_str(&format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\">",
        SVG_WIDTH as u32, SVG_HEIGHT as u32, SVG_WIDTH as u32, SVG_HEIGHT as u32
    ));
    svg.push_str(&format!(
        "<rect x=\"0\" y=\"0\" width=\"{}\" height=\"{}\" fill=\"{bg}\" stroke=\"{border}\" stroke-width=\"1.5\" />",
        SVG_WIDTH as u32, SVG_HEIGHT as u32
    ));

    for layer in &layout.layers {
        if hidden_layers.contains(layer) {
            continue;
        }
        let escaped_layer = escape_xml(layer);
        svg.push_str(&format!("<g data-layer=\"{escaped_layer}\">"));

        for item in layout.items.iter().filter(|i| &i.layer == layer) {
            let (fill, stroke, dash, badge) = match item.decision.as_str() {
                "accepted" => (
                    if dark { "#2B333C" } else { "#E6EBEF" },
                    if dark { "#9AA8B5" } else { "#4D5A66" },
                    "",
                    "OK",
                ),
                "rejected" => (
                    if dark { "#3B2628" } else { "#FBE9EA" },
                    "#C94A4A",
                    " stroke-dasharray=\"5 3\"",
                    "X",
                ),
                _ => (
                    if dark { "#3A3121" } else { "#FFF6E5" },
                    "#D48806",
                    " stroke-dasharray=\"4 2\"",
                    "?",
                ),
            };
            let tag = escape_xml(&item.tag);
            let func = escape_xml(&item.function);
            let unit = escape_xml(&item.unit);
            let decision = escape_xml(&item.decision);

            svg.push_str(&format!(
                "<g data-tag=\"{tag}\" data-function=\"{func}\" data-unit=\"{unit}\" data-decision=\"{decision}\">"
            ));
            svg.push_str(&format!(
                "<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"22\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"2\"{dash} />",
                item.svg_x, item.svg_y
            ));
            // Linha horizontal ISA-5.1 indicativa de instrumento montado/acessível
            svg.push_str(&format!(
                "<line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"{stroke}\" stroke-width=\"1\" opacity=\"0.65\" />",
                item.svg_x - 20.0,
                item.svg_y,
                item.svg_x + 20.0,
                item.svg_y
            ));
            svg.push_str(&format!(
                "<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\" font-family=\"sans-serif\" font-size=\"11\" font-weight=\"bold\" fill=\"{text_main}\">{tag}</text>",
                item.svg_x,
                item.svg_y - 28.0
            ));
            svg.push_str(&format!(
                "<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\" font-family=\"sans-serif\" font-size=\"9\" fill=\"{stroke}\">{badge}</text>",
                item.svg_x,
                item.svg_y - 4.0
            ));
            if !item.function.is_empty() || !item.unit.is_empty() {
                let sub = if item.unit.is_empty() {
                    func.clone()
                } else if item.function.is_empty() {
                    format!("[{unit}]")
                } else {
                    format!("{func} [{unit}]")
                };
                svg.push_str(&format!(
                    "<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\" font-family=\"sans-serif\" font-size=\"10\" fill=\"{text_sub}\">{sub}</text>",
                    item.svg_x,
                    item.svg_y + 36.0
                ));
            }
            let alarm_summary = item
                .alarms
                .as_ref()
                .filter(|a| a.has_any())
                .map(pid_tags::AlarmLimits::summary)
                .unwrap_or_default();
            if let Some(alarms) = item.alarms.as_ref().filter(|a| a.has_any()) {
                let levels = alarms.configured_levels();
                let pill_w = 20.0_f32;
                let total_w = levels.len() as f32 * (pill_w + 2.0) - 2.0;
                let start_x = item.svg_x - total_w * 0.5;
                let pill_y = item.svg_y + 42.0;
                for (bi, lvl) in levels.iter().enumerate() {
                    let bx = start_x + bi as f32 * (pill_w + 2.0);
                    let pill_fill = if *lvl == "LL" || *lvl == "HH" {
                        "#D9383A"
                    } else {
                        "#D9822B"
                    };
                    svg.push_str(&format!(
                        "<rect x=\"{bx:.1}\" y=\"{pill_y:.1}\" width=\"{pill_w:.1}\" height=\"12\" rx=\"2\" fill=\"{pill_fill}\" />"
                    ));
                    svg.push_str(&format!(
                        "<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\" font-family=\"sans-serif\" font-size=\"7.5\" font-weight=\"bold\" fill=\"#FFFFFF\">{lvl}</text>",
                        bx + pill_w * 0.5,
                        pill_y + 9.0
                    ));
                }
            }
            let desc_title = if item.description.is_empty() {
                String::new()
            } else {
                format!(" | Desc: {}", escape_xml(&item.description))
            };
            let alarm_title = if alarm_summary.is_empty() {
                String::new()
            } else {
                format!(" | Alarms: {}", escape_xml(&alarm_summary))
            };
            svg.push_str(&format!(
                "<title>Tag: {tag} | Layer: {escaped_layer} | Decision: {decision}{desc_title}{alarm_title}</title></g>"
            ));
        }

        svg.push_str("</g>");
    }

    svg.push_str("</svg>");
    svg
}

fn escape_xml(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Rasteriza um SVG em memória usando `resvg 0.50.0` (sem bloquear a UI quando chamado em tarefa assíncrona).
pub fn rasterize_svg(svg: &str, max_dim: u32) -> Result<RenderedSvg, String> {
    let mut opt = resvg::usvg::Options::default();
    opt.fontdb_mut().load_system_fonts();

    let tree =
        resvg::usvg::Tree::from_str(svg, &opt).map_err(|e| format!("SVG parse error: {e}"))?;
    let size = tree.size();
    let src_w = size.width().max(1.0);
    let src_h = size.height().max(1.0);
    let cap = max_dim.max(64) as f32;
    let scale = (cap / src_w.max(src_h)).clamp(0.25, 2.0);
    let target_w = ((src_w * scale).round() as u32).max(1);
    let target_h = ((src_h * scale).round() as u32).max(1);

    let mut pixmap = resvg::tiny_skia::Pixmap::new(target_w, target_h)
        .ok_or_else(|| "Unable to allocate RGBA pixmap for SVG preview".to_string())?;
    let transform =
        resvg::tiny_skia::Transform::from_scale(target_w as f32 / src_w, target_h as f32 / src_h);
    resvg::render(&tree, transform, &mut pixmap.as_mut());

    let rgba = unpremultiply_rgba(pixmap.data());
    let handle = image::Handle::from_rgba(target_w, target_h, rgba);
    Ok(RenderedSvg {
        width: target_w,
        height: target_h,
        handle,
    })
}

/// Executa a rasterização `resvg` em thread de background via `tokio::task::spawn_blocking`.
pub async fn rasterize_svg_async(
    revision: u64,
    svg: String,
    max_dim: u32,
) -> (u64, Result<RenderedSvg, String>) {
    let result = tokio::task::spawn_blocking(move || rasterize_svg(&svg, max_dim))
        .await
        .map_err(|e| format!("SVG render task failed: {e}"))
        .and_then(|r| r);
    (revision, result)
}

/// Converte pixels RGBA pré-multiplicados (`tiny-skia`) em RGBA reto esperado por `iced::image::Handle`.
fn unpremultiply_rgba(premul: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(premul.len());
    for &[pr, pg, pb, a] in premul.as_chunks::<4>().0 {
        if a == 0 {
            out.extend_from_slice(&[0, 0, 0, 0]);
        } else if a == 255 {
            out.extend_from_slice(&[pr, pg, pb, a]);
        } else {
            let a_u16 = u16::from(a);
            let r = ((u16::from(pr) * 255 + a_u16 / 2) / a_u16).min(255) as u8;
            let g = ((u16::from(pg) * 255 + a_u16 / 2) / a_u16).min(255) as u8;
            let b = ((u16::from(pb) * 255 + a_u16 / 2) / a_u16).min(255) as u8;
            out.extend_from_slice(&[r, g, b, a]);
        }
    }
    out
}

/// Calcula o retângulo em coordenadas de tela onde o documento SVG (`SVG_WIDTH x SVG_HEIGHT`) é projetado.
pub fn document_rect(bounds: Size, zoom: f32, pan: Vector) -> Rectangle {
    let fit_scale = ((bounds.width - 24.0).max(64.0) / SVG_WIDTH)
        .min((bounds.height - 24.0).max(64.0) / SVG_HEIGHT)
        .max(0.1);
    let total_scale = fit_scale * zoom;
    let w = SVG_WIDTH * total_scale;
    let h = SVG_HEIGHT * total_scale;
    let x = (bounds.width - w) * 0.5 + pan.x;
    let y = (bounds.height - h) * 0.5 + pan.y;
    Rectangle {
        x,
        y,
        width: w,
        height: h,
    }
}

/// Converte um ponto do espaço SVG para coordenadas locais do widget `Canvas`.
pub fn svg_to_canvas(svg_x: f32, svg_y: f32, doc_rect: Rectangle) -> Point {
    let sx = doc_rect.width / SVG_WIDTH;
    let sy = doc_rect.height / SVG_HEIGHT;
    Point::new(doc_rect.x + svg_x * sx, doc_rect.y + svg_y * sy)
}

/// Encontra o índice do instrumento visível mais próximo de `cursor` dentro do raio de clique
/// usando o índice espacial R*-tree (`O(log N)` em vez de varredura linear).
pub fn pick_instrument(
    layout: &PreviewLayout,
    hidden_layers: &HashSet<String>,
    doc_rect: Rectangle,
    cursor: Point,
) -> Option<usize> {
    if doc_rect.width <= f32::EPSILON
        || doc_rect.height <= f32::EPSILON
        || !cursor.x.is_finite()
        || !cursor.y.is_finite()
    {
        return None;
    }

    let sx = doc_rect.width / SVG_WIDTH;
    let sy = doc_rect.height / SVG_HEIGHT;
    let cursor_svg_x = (cursor.x - doc_rect.x) / sx;
    let cursor_svg_y = (cursor.y - doc_rect.y) / sy;
    if !cursor_svg_x.is_finite() || !cursor_svg_y.is_finite() {
        return None;
    }

    let r_svg = HIT_RADIUS_PX / sx.min(sy).max(1e-3);
    let mut best: Option<(usize, f32)> = None;
    let limit_sq = HIT_RADIUS_PX * HIT_RADIUS_PX;

    for entry in layout
        .hit_tree
        .locate_within_distance([cursor_svg_x, cursor_svg_y], r_svg * r_svg)
    {
        let Some(item) = layout.items.get(entry.item_pos) else {
            continue;
        };
        if hidden_layers.contains(&item.layer) {
            continue;
        }
        let pos = svg_to_canvas(item.svg_x, item.svg_y, doc_rect);
        let dx = pos.x - cursor.x;
        let dy = pos.y - cursor.y;
        let dist_sq = dx * dx + dy * dy;
        if dist_sq <= limit_sq && best.map(|(_, b)| dist_sq < b).unwrap_or(true) {
            best = Some((item.index, dist_sq));
        }
    }
    best.map(|(idx, _)| idx)
}

/// Programa `iced::widget::canvas::Program` que combina a imagem `resvg` com camadas cacheadas.
pub struct PreviewCanvas<'a> {
    pub state: &'a PreviewState,
    pub layout: Arc<PreviewLayout>,
    pub selected: Option<usize>,
    pub dark: bool,
}

#[derive(Default)]
pub struct InteractionState {
    dragging_from: Option<Point>,
    dragged: bool,
}

impl canvas::Program<PreviewEvent> for PreviewCanvas<'_> {
    type State = InteractionState;

    fn update(
        &self,
        interaction: &mut Self::State,
        event: &canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<PreviewEvent>> {
        match event {
            canvas::Event::Mouse(mouse_event) => match mouse_event {
                mouse::Event::ButtonPressed(mouse::Button::Left | mouse::Button::Middle) => {
                    let pos = cursor.position_in(bounds)?;
                    interaction.dragging_from = Some(pos);
                    interaction.dragged = false;
                    Some(canvas::Action::capture())
                }
                mouse::Event::CursorMoved { .. } => {
                    let prev = interaction.dragging_from?;
                    let current = cursor.position_in(bounds)?;
                    let delta = Vector::new(current.x - prev.x, current.y - prev.y);
                    if delta.x.abs() + delta.y.abs() > 1.0 {
                        interaction.dragging_from = Some(current);
                        interaction.dragged = true;
                        return Some(
                            canvas::Action::publish(PreviewEvent::Pan(delta)).and_capture(),
                        );
                    }
                    None
                }
                mouse::Event::ButtonReleased(mouse::Button::Left | mouse::Button::Middle) => {
                    let was_dragging = interaction.dragging_from.take().is_some();
                    if !was_dragging {
                        return None;
                    }
                    let moved = interaction.dragged;
                    interaction.dragged = false;
                    if !moved {
                        if let Some(pos) = cursor.position_in(bounds) {
                            let doc_rect =
                                document_rect(bounds.size(), self.state.zoom, self.state.pan);
                            if let Some(index) = pick_instrument(
                                &self.layout,
                                &self.state.hidden_layers,
                                doc_rect,
                                pos,
                            ) {
                                return Some(
                                    canvas::Action::publish(PreviewEvent::Select(index))
                                        .and_capture(),
                                );
                            }
                        }
                    }
                    Some(canvas::Action::capture())
                }
                mouse::Event::WheelScrolled { delta } => {
                    let anchor = cursor.position_in(bounds)?;
                    let scroll_y = match delta {
                        mouse::ScrollDelta::Lines { y, .. } => *y,
                        mouse::ScrollDelta::Pixels { y, .. } => *y / 60.0,
                    };
                    if scroll_y.abs() <= f32::EPSILON {
                        return None;
                    }
                    let factor = if scroll_y > 0.0 { 1.15 } else { 1.0 / 1.15 };
                    Some(
                        canvas::Action::publish(PreviewEvent::ZoomAt {
                            factor,
                            anchor,
                            bounds: bounds.size(),
                        })
                        .and_capture(),
                    )
                }
                _ => None,
            },
            _ => None,
        }
    }

    fn draw(
        &self,
        _interaction: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let doc_rect = document_rect(bounds.size(), self.state.zoom, self.state.pan);
        let mut geometries = Vec::with_capacity(self.layout.layers.len() + 3);

        // 1. Camada de grade de fundo (cache independente)
        if self.state.show_grid {
            let grid_geom = self
                .state
                .grid_cache
                .draw(renderer, bounds.size(), |frame| {
                    let bg = if self.dark {
                        Color::from_rgb8(0x14, 0x18, 0x1D)
                    } else {
                        Color::from_rgb8(0xEB, 0xEF, 0xF3)
                    };
                    frame.fill_rectangle(Point::ORIGIN, bounds.size(), bg);

                    let step = (32.0 * self.state.zoom).clamp(16.0, 96.0);
                    let grid_color = if self.dark {
                        Color::from_rgba8(0xFF, 0xFF, 0xFF, 0.05)
                    } else {
                        Color::from_rgba8(0x00, 0x00, 0x00, 0.06)
                    };
                    let stroke = canvas::Stroke::default()
                        .with_color(grid_color)
                        .with_width(1.0);

                    let mut x = doc_rect.x.rem_euclid(step);
                    while x < bounds.width {
                        let line =
                            canvas::Path::line(Point::new(x, 0.0), Point::new(x, bounds.height));
                        frame.stroke(&line, stroke);
                        x += step;
                    }
                    let mut y = doc_rect.y.rem_euclid(step);
                    while y < bounds.height {
                        let line =
                            canvas::Path::line(Point::new(0.0, y), Point::new(bounds.width, y));
                        frame.stroke(&line, stroke);
                        y += step;
                    }
                });
            geometries.push(grid_geom);
        }

        // 2. Camada rasterizada do SVG exportado via `resvg` (fidelidade exata ao SVG)
        if self.state.show_svg_backdrop {
            if let Some(rendered) = &self.state.rendered_svg {
                let handle = rendered.handle.clone();
                let svg_geom = self.state.svg_cache.draw(renderer, bounds.size(), |frame| {
                    frame.draw_image(doc_rect, canvas::Image::new(handle));
                });
                geometries.push(svg_geom);
            }
        }

        // 3. Camadas vetoriais independentes com `canvas::Cache` por camada
        if self.state.show_vector_layers {
            let scale = (doc_rect.width / SVG_WIDTH).max(0.2);
            let radius = (22.0 * scale).clamp(8.0, 42.0);
            for layer in &self.layout.layers {
                if !self.state.is_layer_visible(layer) {
                    continue;
                }
                let Some(cache) = self.state.layer_caches.get(layer) else {
                    continue;
                };
                let layer_geom = cache.draw(renderer, bounds.size(), |frame| {
                    for item in self.layout.items.iter().filter(|i| &i.layer == layer) {
                        let center = svg_to_canvas(item.svg_x, item.svg_y, doc_rect);
                        let (fill_color, stroke_color) = decision_colors(&item.decision, self.dark);
                        let circle = canvas::Path::circle(center, radius);
                        if !self.state.show_svg_backdrop {
                            frame.fill(&circle, fill_color);
                        }
                        frame.stroke(
                            &circle,
                            canvas::Stroke::default()
                                .with_color(stroke_color)
                                .with_width(if self.state.show_svg_backdrop {
                                    1.5
                                } else {
                                    2.0
                                }),
                        );
                        if !self.state.show_svg_backdrop {
                            frame.fill_text(canvas::Text {
                                content: item.tag.clone(),
                                position: Point::new(center.x - radius, center.y - radius - 14.0),
                                color: if self.dark {
                                    Color::from_rgb8(0xE5, 0xEB, 0xF1)
                                } else {
                                    Color::from_rgb8(0x22, 0x2B, 0x33)
                                },
                                size: iced::Pixels(12.0),
                                ..canvas::Text::default()
                            });
                        }
                    }
                });
                geometries.push(layer_geom);
            }
        }

        // 4. Camada de destaque do instrumento selecionado
        if let Some(selected_idx) = self.selected {
            if let Some(item) = self.layout.items.iter().find(|i| i.index == selected_idx) {
                if self.state.is_layer_visible(&item.layer) {
                    let scale = (doc_rect.width / SVG_WIDTH).max(0.2);
                    let radius = (28.0 * scale).clamp(12.0, 52.0);
                    let overlay_geom =
                        self.state
                            .overlay_cache
                            .draw(renderer, bounds.size(), |frame| {
                                let center = svg_to_canvas(item.svg_x, item.svg_y, doc_rect);
                                let ring = canvas::Path::circle(center, radius);
                                frame.stroke(
                                    &ring,
                                    canvas::Stroke::default()
                                        .with_color(Color::from_rgb8(0x2A, 0x7D, 0xE1))
                                        .with_width(3.0),
                                );
                                frame.fill_text(canvas::Text {
                                    content: format!(
                                        "{} · {} ({})",
                                        item.tag, item.layer, item.decision
                                    ),
                                    position: Point::new(12.0, 10.0),
                                    color: Color::from_rgb8(0x2A, 0x7D, 0xE1),
                                    size: iced::Pixels(13.0),
                                    ..canvas::Text::default()
                                });
                            });
                    geometries.push(overlay_geom);
                }
            }
        }

        geometries
    }

    fn mouse_interaction(
        &self,
        interaction: &Self::State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if interaction.dragging_from.is_some() {
            return mouse::Interaction::Grabbing;
        }
        if let Some(pos) = cursor.position_in(bounds) {
            let doc_rect = document_rect(bounds.size(), self.state.zoom, self.state.pan);
            if pick_instrument(&self.layout, &self.state.hidden_layers, doc_rect, pos).is_some() {
                return mouse::Interaction::Pointer;
            }
            return mouse::Interaction::Grab;
        }
        mouse::Interaction::default()
    }
}

fn decision_colors(decision: &str, dark: bool) -> (Color, Color) {
    match decision {
        "accepted" => (
            if dark {
                Color::from_rgb8(0x2B, 0x33, 0x3C)
            } else {
                Color::from_rgb8(0xE6, 0xEB, 0xEF)
            },
            if dark {
                Color::from_rgb8(0x9A, 0xA8, 0xB5)
            } else {
                Color::from_rgb8(0x4D, 0x5A, 0x66)
            },
        ),
        "rejected" => (
            if dark {
                Color::from_rgb8(0x3B, 0x26, 0x28)
            } else {
                Color::from_rgb8(0xFB, 0xE9, 0xEA)
            },
            Color::from_rgb8(0xC9, 0x4A, 0x4A),
        ),
        _ => (
            if dark {
                Color::from_rgb8(0x3A, 0x31, 0x21)
            } else {
                Color::from_rgb8(0xFF, 0xF6, 0xE5)
            },
            Color::from_rgb8(0xD4, 0x88, 0x06),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_project() -> Project {
        Project {
            name: "fpso".into(),
            instruments: vec![
                Instrument {
                    tag: "FT-101".into(),
                    function: "FI-101".into(),
                    unit: "m3/h".into(),
                    description: "Vazão principal".into(),
                    alarms: Some(pid_tags::AlarmLimits {
                        ll: Some(pid_tags::AlarmLimit::Value(10.0)),
                        l: Some(pid_tags::AlarmLimit::Value(20.0)),
                        h: Some(pid_tags::AlarmLimit::Value(80.0)),
                        hh: Some(pid_tags::AlarmLimit::Value(95.0)),
                    }),
                    assignment_source: String::new(),
                    decision: "accepted".into(),
                    layer: "PROCESS".into(),
                    handle: "10".into(),
                    x: Some(100.0),
                    y: Some(200.0),
                    pdf_sources: Vec::new(),
                },
                Instrument {
                    tag: "PT-201".into(),
                    function: String::new(),
                    unit: String::new(),
                    description: String::new(),
                    alarms: None,
                    assignment_source: String::new(),
                    decision: "pending".into(),
                    layer: "INSTRUMENTS".into(),
                    handle: "11".into(),
                    x: Some(300.0),
                    y: Some(400.0),
                    pdf_sources: Vec::new(),
                },
            ],
        }
    }

    #[test]
    fn svg_respects_hidden_layers_and_escapes_xml() {
        let mut project = sample_project();
        project.instruments[0].layer = "A&B<1>".into();
        let layout = build_layout(&project);
        assert_eq!(layout.layers.len(), 2);

        let mut hidden = HashSet::new();
        hidden.insert("INSTRUMENTS".to_string());
        let svg = build_preview_svg(&layout, &hidden, false);

        assert!(svg.contains("data-layer=\"A&amp;B&lt;1&gt;\""));
        assert!(svg.contains("data-tag=\"FT-101\""));
        assert!(!svg.contains("data-tag=\"PT-201\""));
    }

    #[test]
    fn resvg_rasterizes_generated_svg_to_non_empty_rgba() {
        let layout = build_layout(&sample_project());
        let svg = build_preview_svg(&layout, &HashSet::new(), true);
        let rendered = rasterize_svg(&svg, 480).expect("resvg deve rasterizar o SVG");

        assert!(rendered.width > 0);
        assert!(rendered.height > 0);
        assert!(rendered.width <= 480);
        assert!(rendered.height <= 480);
    }

    #[test]
    fn hit_testing_picks_visible_instrument_and_ignores_hidden_layer() {
        let layout = build_layout(&sample_project());
        let doc_rect = document_rect(Size::new(960.0, 560.0), 1.0, Vector::ZERO);
        let p0 = svg_to_canvas(layout.items[0].svg_x, layout.items[0].svg_y, doc_rect);

        assert_eq!(
            pick_instrument(&layout, &HashSet::new(), doc_rect, p0),
            Some(0)
        );

        let mut hidden = HashSet::new();
        hidden.insert("PROCESS".to_string());
        assert_eq!(pick_instrument(&layout, &hidden, doc_rect, p0), None);
    }

    #[test]
    fn zoom_is_clamped_and_handles_non_finite() {
        assert_eq!(clamp_zoom(0.01), MIN_ZOOM);
        assert_eq!(clamp_zoom(99.0), MAX_ZOOM);
        assert_eq!(clamp_zoom(f32::NAN), 1.0);
    }

    #[test]
    fn rstar_hit_testing_handles_zoom_pan_and_dense_projects() {
        let mut instruments = Vec::with_capacity(400);
        for row in 0..20 {
            for col in 0..20 {
                instruments.push(Instrument {
                    tag: format!("FT-{row:02}{col:02}"),
                    function: "FI".into(),
                    unit: "m3/h".into(),
                    description: String::new(),
                    alarms: None,
                    assignment_source: String::new(),
                    decision: "accepted".into(),
                    layer: if row % 2 == 0 { "EVEN" } else { "ODD" }.into(),
                    handle: format!("{row}_{col}"),
                    x: Some(col as f64 * 50.0),
                    y: Some(row as f64 * 50.0),
                    pdf_sources: Vec::new(),
                });
            }
        }
        let project = Project {
            name: "dense".into(),
            instruments,
        };
        let layout = build_layout(&project);
        assert_eq!(layout.hit_tree.size(), 400);

        let doc_rect = document_rect(Size::new(1280.0, 720.0), 2.5, Vector::new(45.0, -30.0));
        let target_idx = 20 * 10 + 7;
        let target = &layout.items[target_idx];
        let pt = svg_to_canvas(target.svg_x, target.svg_y, doc_rect);

        assert_eq!(
            pick_instrument(
                &layout,
                &HashSet::new(),
                doc_rect,
                Point::new(pt.x + 3.0, pt.y - 2.0)
            ),
            Some(target_idx)
        );
    }
}
