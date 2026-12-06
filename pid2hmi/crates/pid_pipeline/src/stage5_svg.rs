//! Stage 5 — Honeywell Experion PKS 4K SVG Generator & Overlay Manifest (`stage5_svg.rs`).
//!
//! Renders a deterministic `3840 × 2160` ISA-101 / ASM Consortium static background SVG
//! strictly ordered in 9 `<g id="layer-...">` layers, validated with `quick-xml`, alongside
//! the exact `OverlayManifest` (`*_overlay_map.json`) of all empty PI Vision value/status boxes.

use crate::ir::{ConnectorDirection, EquipmentKind, PipeClass, ValveKind};
use crate::stage3_layout::{LayoutPlan, CANVAS_H, CANVAS_W, HEADER_H};
use quick_xml::events::Event;
use quick_xml::Reader;
use serde::{Deserialize, Serialize};
use std::fmt::Write as _;
use thiserror::Error;

pub const FONT_STACK: &str = "Segoe UI, DejaVu Sans, Arial, Helvetica, sans-serif";

pub const REQUIRED_LAYERS: [&str; 9] = [
    "layer-bg",
    "layer-zones",
    "layer-pipes",
    "layer-signals",
    "layer-equipment",
    "layer-valves",
    "layer-instruments",
    "layer-connectors",
    "layer-header",
];

#[derive(Debug, Error)]
pub enum SvgError {
    #[error("Generated SVG failed strict XML validation: {0}")]
    XmlValidation(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OverlayKind {
    InstrumentValue,
    ValveStatusChip,
    ValvePositionChip,
    PackageStatusChip,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OverlayBox {
    pub tag: String,
    pub kind: OverlayKind,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub pi_vision_x: f64,
    pub pi_vision_y: f64,
    pub pi_vision_width: f64,
    pub pi_vision_height: f64,
    pub unit: String,
    pub alarms: Vec<String>,
    pub is_psd: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OverlayManifest {
    pub doc_number: String,
    pub revision: String,
    pub title: String,
    pub primary_tag: String,
    pub canvas_width: u32,
    pub canvas_height: u32,
    pub pi_vision_width: u32,
    pub pi_vision_height: u32,
    pub pi_vision_scale: f64,
    pub overlays: Vec<OverlayBox>,
}

#[derive(Debug, Clone)]
pub struct SvgRenderOutput {
    pub svg: String,
    pub overlay_manifest: OverlayManifest,
}

/// Validates that an SVG string is strictly well-formed XML and contains all 9 mandatory layers.
pub fn validate_svg_xml(svg: &str) -> Result<(), SvgError> {
    let mut reader = Reader::from_str(svg);
    reader.config_mut().trim_text(false);
    let mut buf = Vec::new();
    let mut depth = 0usize;
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(_)) => depth += 1,
            Ok(Event::End(_)) => {
                if depth == 0 {
                    return Err(SvgError::XmlValidation("Unexpected closing XML tag".into()));
                }
                depth -= 1;
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(err) => return Err(SvgError::XmlValidation(err.to_string())),
        }
        buf.clear();
    }
    if depth != 0 {
        return Err(SvgError::XmlValidation(format!(
            "Unclosed XML tags remaining: depth={depth}"
        )));
    }
    for layer in REQUIRED_LAYERS {
        let needle = format!("id=\"{layer}\"");
        if !svg.contains(&needle) {
            return Err(SvgError::XmlValidation(format!(
                "Missing mandatory SVG layer: {layer}"
            )));
        }
    }
    Ok(())
}

/// Generates the 4K Experion PKS SVG and parallel PI Vision `OverlayManifest` from a solved `LayoutPlan`.
pub fn render_experion_4k_svg(plan: &LayoutPlan) -> Result<SvgRenderOutput, SvgError> {
    let mut svg = String::with_capacity(64 * 1024);
    let mut overlays: Vec<OverlayBox> = Vec::new();

    let push_overlay = |list: &mut Vec<OverlayBox>,
                        tag: &str,
                        kind: OverlayKind,
                        x: f64,
                        y: f64,
                        w: f64,
                        h: f64,
                        unit: &str,
                        alarms: &[String],
                        is_psd: bool| {
        let s = 3072.0 / 3840.0; // 0.8 exact uniform scale
        list.push(OverlayBox {
            tag: tag.to_string(),
            kind,
            x: round1(x),
            y: round1(y),
            width: round1(w),
            height: round1(h),
            pi_vision_x: round1(x * s),
            pi_vision_y: round1(y * s),
            pi_vision_width: round1(w * s),
            pi_vision_height: round1(h * s),
            unit: unit.to_string(),
            alarms: alarms.to_vec(),
            is_psd,
        });
    };

    writeln!(
        svg,
        r##"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}" preserveAspectRatio="xMidYMid meet">"##,
        w = CANVAS_W as u32,
        h = CANVAS_H as u32
    )
    .ok();

    // Shared 2.5D Metallic & Experion PKS UI gradients (<defs>)
    writeln!(
        svg,
        r##"  <defs>
    <linearGradient id="hdr-grad" x1="0%" y1="0%" x2="0%" y2="100%">
      <stop offset="0%" stop-color="#434E59"/>
      <stop offset="100%" stop-color="#2F3740"/>
    </linearGradient>
    <linearGradient id="metal-v" x1="0%" y1="0%" x2="0%" y2="100%">
      <stop offset="0%" stop-color="#8A9198"/>
      <stop offset="22%" stop-color="#E4E7EA"/>
      <stop offset="50%" stop-color="#C6CCD1"/>
      <stop offset="78%" stop-color="#8F969E"/>
      <stop offset="100%" stop-color="#6C737A"/>
    </linearGradient>
    <linearGradient id="metal-h" x1="0%" y1="0%" x2="100%" y2="0%">
      <stop offset="0%" stop-color="#8A9198"/>
      <stop offset="22%" stop-color="#E4E7EA"/>
      <stop offset="50%" stop-color="#C6CCD1"/>
      <stop offset="78%" stop-color="#8F969E"/>
      <stop offset="100%" stop-color="#6C737A"/>
    </linearGradient>
    <linearGradient id="motor-v" x1="0%" y1="0%" x2="0%" y2="100%">
      <stop offset="0%" stop-color="#5E666E"/>
      <stop offset="24%" stop-color="#A6AEB6"/>
      <stop offset="55%" stop-color="#838B94"/>
      <stop offset="82%" stop-color="#596169"/>
      <stop offset="100%" stop-color="#424950"/>
    </linearGradient>
    <linearGradient id="nav-btn" x1="0%" y1="0%" x2="0%" y2="100%">
      <stop offset="0%" stop-color="#ECEEF0"/>
      <stop offset="52%" stop-color="#D7DCE0"/>
      <stop offset="100%" stop-color="#BCC3CA"/>
    </linearGradient>
    <linearGradient id="panel-btn" x1="0%" y1="0%" x2="0%" y2="100%">
      <stop offset="0%" stop-color="#E4E7EA"/>
      <stop offset="100%" stop-color="#C8CFD6"/>
    </linearGradient>
  </defs>"##
    )
    .ok();

    // 1. layer-bg (#C0C0C0 ASM Silver Canvas)
    writeln!(
        svg,
        r##"  <g id="layer-bg">
    <rect x="0" y="0" width="{w}" height="{h}" fill="#C0C0C0"/>
  </g>"##,
        w = CANVAS_W as u32,
        h = CANVAS_H as u32
    )
    .ok();

    // 2. layer-zones (#B8BCC0 fill, #8D949B 2px border) + Design Basis panel
    writeln!(svg, r##"  <g id="layer-zones">"##).ok();
    for z in &plan.zones {
        writeln!(
            svg,
            r##"    <rect id="{id}" x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{h:.1}" rx="4" fill="#B8BCC0" stroke="#8D949B" stroke-width="2"/>
    <rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="34" rx="4" fill="#A9B0B7" stroke="#8D949B" stroke-width="1.5"/>
    <text x="{tx:.1}" y="{ty:.1}" font-family="{font}" font-size="16" font-weight="700" fill="#2F3740" letter-spacing="0.6">{title}</text>"##,
            id = esc(&z.id),
            x = z.rect.x,
            y = z.rect.y,
            w = z.rect.w,
            h = z.rect.h,
            tx = z.rect.x + 16.0,
            ty = z.rect.y + 23.0,
            font = FONT_STACK,
            title = esc(&z.title),
        )
        .ok();
    }

    // Design Specs Table inside zone-design-specs
    let sp = &plan.specs_panel;
    if !sp.rows.is_empty() {
        writeln!(
            svg,
            r##"    <rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{h:.1}" rx="3" fill="#D5D9DD" stroke="#8D949B" stroke-width="1.8"/>"##,
            x = sp.rect.x,
            y = sp.rect.y,
            w = sp.rect.w,
            h = sp.rect.h,
        )
        .ok();
        let row_h = ((sp.rect.h - 24.0) / (sp.rows.len().max(1) as f64)).clamp(32.0, 56.0);
        for (i, (k, v)) in sp.rows.iter().enumerate() {
            let ry = sp.rect.y + 12.0 + (i as f64) * row_h;
            if i % 2 == 1 {
                writeln!(
                    svg,
                    r##"    <rect x="{x:.1}" y="{ry:.1}" width="{w:.1}" height="{rh:.1}" fill="#CBD0D5"/>"##,
                    x = sp.rect.x + 2.0,
                    ry = ry,
                    w = sp.rect.w - 4.0,
                    rh = row_h,
                )
                .ok();
            }
            writeln!(
                svg,
                r##"    <text x="{kx:.1}" y="{ty:.1}" font-family="{font}" font-size="15" font-weight="700" fill="#3A424A">{k}</text>
    <text x="{vx:.1}" y="{ty:.1}" font-family="{font}" font-size="14.5" font-weight="600" fill="#252B31">{v}</text>"##,
                kx = sp.rect.x + 16.0,
                vx = sp.rect.x + 255.0,
                ty = ry + row_h * 0.65,
                font = FONT_STACK,
                k = esc(k),
                v = esc(v),
            )
            .ok();
        }
    }
    writeln!(svg, "  </g>").ok();

    // 3. layer-pipes (Main #2A3036 8.5px, Aux #4E5760 5.5px, Drain #616A73 5px + inline chevrons + line labels)
    writeln!(svg, r##"  <g id="layer-pipes">"##).ok();
    for pipe in &plan.pipes {
        let (stroke, width) = match pipe.class {
            PipeClass::MainProcess => ("#2A3036", 8.5),
            PipeClass::AuxReliefLube => ("#4E5760", 5.5),
            PipeClass::Drain => ("#616A73", 5.0),
        };
        let pts_attr = format_points(&pipe.points);
        writeln!(
            svg,
            r##"    <polyline id="{id}" points="{pts}" fill="none" stroke="{stroke}" stroke-width="{width:.1}" stroke-linejoin="miter" stroke-linecap="square"/>"##,
            id = esc(&pipe.id),
            pts = pts_attr,
            stroke = stroke,
            width = width,
        )
        .ok();

        for &(cx, cy, ang) in &pipe.chevrons {
            writeln!(
                svg,
                r##"    <polygon points="-11,-8 11,0 -11,8 -5,0" fill="{stroke}" transform="translate({cx:.1},{cy:.1}) rotate({ang:.1})"/>"##,
                stroke = stroke,
                cx = cx,
                cy = cy,
                ang = ang,
            )
            .ok();
        }

        if let Some(lbl) = &pipe.label {
            writeln!(
                svg,
                r##"    <text x="{x:.1}" y="{y:.1}" text-anchor="{anchor}" font-family="{font}" font-size="{fs:.1}" font-weight="700" fill="#2A3036">{txt}</text>"##,
                x = lbl.x,
                y = lbl.y,
                anchor = esc(&lbl.anchor),
                font = FONT_STACK,
                fs = lbl.font_size,
                txt = esc(&lbl.text),
            )
            .ok();
        }
    }
    writeln!(svg, "  </g>").ok();

    // 4. layer-signals (#4A525A 2.5px dashed "10,7")
    writeln!(svg, r##"  <g id="layer-signals">"##).ok();
    for sig in &plan.signals {
        let pts_attr = format_points(&sig.points);
        let stroke = if sig.is_psd { "#5A4B4B" } else { "#4A525A" };
        writeln!(
            svg,
            r##"    <polyline points="{pts}" fill="none" stroke="{stroke}" stroke-width="2.5" stroke-dasharray="10,7" stroke-linejoin="miter"/>"##,
            pts = pts_attr,
            stroke = stroke,
        )
        .ok();
        if let Some(&(ex, ey)) = sig.points.last() {
            writeln!(
                svg,
                r##"    <circle cx="{ex:.1}" cy="{ey:.1}" r="4.5" fill="{stroke}"/>"##,
                ex = ex,
                ey = ey,
                stroke = stroke,
            )
            .ok();
        }
    }
    writeln!(svg, "  </g>").ok();

    // 5. layer-equipment (2.5D API 610 pump + motor M, PARALLEL duplex basket strainer A/B, Rundown Tank ZZZ-1211B, nav panels)
    writeln!(svg, r##"  <g id="layer-equipment">"##).ok();
    for eq in &plan.equipment {
        let r = eq.body_rect;
        match eq.node.kind {
            EquipmentKind::CentrifugalPump | EquipmentKind::Compressor => {
                let n1 = eq.suction_x;
                let n2 = eq.discharge_x;
                let n1_lbl = eq.node.nozzles.first().map(|s| s.as_str()).unwrap_or("N1");
                let n2_lbl = eq.node.nozzles.get(1).map(|s| s.as_str()).unwrap_or("N2");
                writeln!(
                    svg,
                    r##"    <g id="eq-{tag}">
      <rect x="{n1x:.1}" y="{ny:.1}" width="26" height="24" fill="url(#metal-h)" stroke="#252B31" stroke-width="2.5"/>
      <rect x="{n2x:.1}" y="{ny:.1}" width="26" height="24" fill="url(#metal-h)" stroke="#252B31" stroke-width="2.5"/>
      <text x="{n1t:.1}" y="{nly:.1}" text-anchor="end" font-family="{font}" font-size="14" font-weight="700" fill="#252B31">{n1l}</text>
      <text x="{n2t:.1}" y="{nly:.1}" text-anchor="start" font-family="{font}" font-size="14" font-weight="700" fill="#252B31">{n2l}</text>
      <rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{h:.1}" rx="12" fill="url(#metal-v)" stroke="#252B31" stroke-width="3.2"/>
      <line x1="{r1:.1}" y1="{y:.1}" x2="{r1:.1}" y2="{yb:.1}" stroke="#596169" stroke-width="2.2"/>
      <line x1="{r2:.1}" y1="{y:.1}" x2="{r2:.1}" y2="{yb:.1}" stroke="#596169" stroke-width="2.2"/>
      <line x1="{r3:.1}" y1="{y:.1}" x2="{r3:.1}" y2="{yb:.1}" stroke="#596169" stroke-width="2.2"/>
      <line x1="{r4:.1}" y1="{y:.1}" x2="{r4:.1}" y2="{yb:.1}" stroke="#596169" stroke-width="2.2"/>
      <rect x="{bx:.1}" y="{yb:.1}" width="{bw:.1}" height="10" fill="#596169" stroke="#252B31" stroke-width="2"/>"##,
                    tag = esc(&sanitize_id(&eq.node.tag)),
                    n1x = n1 - 13.0,
                    n2x = n2 - 13.0,
                    ny = r.min_y() - 20.0,
                    n1t = n1 - 18.0,
                    n2t = n2 + 18.0,
                    nly = r.min_y() - 6.0,
                    n1l = esc(n1_lbl),
                    n2l = esc(n2_lbl),
                    font = FONT_STACK,
                    x = r.x,
                    y = r.y,
                    w = r.w,
                    h = r.h,
                    yb = r.max_y(),
                    r1 = r.x + r.w * 0.22,
                    r2 = r.x + r.w * 0.42,
                    r3 = r.x + r.w * 0.62,
                    r4 = r.x + r.w * 0.80,
                    bx = r.x + 14.0,
                    bw = r.w - 28.0,
                )
                .ok();

                if let Some(mr) = eq.motor_rect {
                    let shaft_y = mr.cy() - 9.0;
                    let shaft_w = (mr.min_x() - r.max_x()).max(16.0);
                    writeln!(
                        svg,
                        r##"      <rect x="{sx:.1}" y="{sy:.1}" width="{sw:.1}" height="18" fill="url(#metal-v)" stroke="#252B31" stroke-width="2.2"/>
      <rect x="{cx:.1}" y="{cy:.1}" width="14" height="32" fill="#4E5760" stroke="#252B31" stroke-width="2"/>
      <rect x="{mx:.1}" y="{my:.1}" width="{mw:.1}" height="{mh:.1}" rx="10" fill="url(#motor-v)" stroke="#252B31" stroke-width="3.2"/>
      <rect x="{tx:.1}" y="{ty:.1}" width="44" height="22" rx="3" fill="#6C737A" stroke="#252B31" stroke-width="2.2"/>
      <line x1="{fx1:.1}" y1="{f1:.1}" x2="{fx2:.1}" y2="{f1:.1}" stroke="#3A424A" stroke-width="2"/>
      <line x1="{fx1:.1}" y1="{f2:.1}" x2="{fx2:.1}" y2="{f2:.1}" stroke="#3A424A" stroke-width="2"/>
      <line x1="{fx1:.1}" y1="{f3:.1}" x2="{fx2:.1}" y2="{f3:.1}" stroke="#3A424A" stroke-width="2"/>
      <line x1="{fx1:.1}" y1="{f4:.1}" x2="{fx2:.1}" y2="{f4:.1}" stroke="#3A424A" stroke-width="2"/>
      <circle cx="{mcx:.1}" cy="{mcy:.1}" r="26" fill="#D6DADF" stroke="#252B31" stroke-width="2.8"/>
      <text x="{mcx:.1}" y="{mty:.1}" text-anchor="middle" font-family="{font}" font-size="28" font-weight="700" fill="#252B31">M</text>"##,
                        sx = r.max_x(),
                        sy = shaft_y,
                        sw = shaft_w,
                        cx = r.max_x() + shaft_w * 0.5 - 7.0,
                        cy = mr.cy() - 16.0,
                        mx = mr.x,
                        my = mr.y,
                        mw = mr.w,
                        mh = mr.h,
                        tx = mr.cx() - 22.0,
                        ty = mr.min_y() - 20.0,
                        fx1 = mr.x + 14.0,
                        fx2 = mr.max_x() - 14.0,
                        f1 = mr.y + 18.0,
                        f2 = mr.y + 34.0,
                        f3 = mr.max_y() - 34.0,
                        f4 = mr.max_y() - 18.0,
                        mcx = mr.cx(),
                        mcy = mr.cy(),
                        mty = mr.cy() + 10.0,
                        font = FONT_STACK,
                    )
                    .ok();
                }

                let label_cx = eq
                    .motor_rect
                    .map(|m| (r.min_x() + m.max_x()) * 0.5)
                    .unwrap_or_else(|| r.cx());
                writeln!(
                    svg,
                    r##"      <text x="{lcx:.1}" y="{ty1:.1}" text-anchor="middle" font-family="{font}" font-size="28" font-weight="700" fill="#1F252B">{tag}</text>
      <text x="{lcx:.1}" y="{ty2:.1}" text-anchor="middle" font-family="{font}" font-size="15" font-weight="600" fill="#3A424A">{sub}</text>
    </g>"##,
                    lcx = label_cx,
                    ty1 = eq.text_rect.min_y() + 26.0,
                    ty2 = eq.text_rect.min_y() + 50.0,
                    font = FONT_STACK,
                    tag = esc(&eq.node.tag),
                    sub = esc(&eq.node.subtitle),
                )
                .ok();
            }
            EquipmentKind::DuplexFilter => {
                // BUG 2 FIX: True Parallel Duplex Basket Strainer Manifold!
                // Left 3-way transfer valve + Horizontal Basket A (top) + Horizontal Basket B (bottom) + Right 3-way transfer valve
                let lv_x = r.min_x() + 14.0;
                let rv_x = r.max_x() - 14.0;
                let cy = r.cy();
                let top_y = r.min_y() + 20.0;
                let bot_y = r.max_y() - 20.0;
                let bx = r.min_x() + 34.0;
                let bw = r.w - 68.0;
                let bh = 32.0;

                writeln!(
                    svg,
                    r##"    <g id="eq-{id}">
      <!-- Mask main straight pipe across parallel manifold -->
      <rect x="{mx:.1}" y="{my:.1}" width="{mw:.1}" height="18" fill="#B8BCC0"/>
      <!-- Parallel manifold header legs (Basket A top, Basket B bottom) -->
      <polyline points="{lvx:.1},{cy:.1} {lvx:.1},{top_y:.1} {rvx:.1},{top_y:.1} {rvx:.1},{cy:.1}" fill="none" stroke="#2A3036" stroke-width="5"/>
      <polyline points="{lvx:.1},{cy:.1} {lvx:.1},{bot_y:.1} {rvx:.1},{bot_y:.1} {rvx:.1},{cy:.1}" fill="none" stroke="#2A3036" stroke-width="5"/>
      <!-- Basket A (top) with internal perforated strainer mesh -->
      <rect x="{bx:.1}" y="{by_a:.1}" width="{bw:.1}" height="{bh:.1}" rx="6" fill="url(#metal-v)" stroke="#252B31" stroke-width="2.6"/>
      <line x1="{bx1:.1}" y1="{top_y:.1}" x2="{bx2:.1}" y2="{top_y:.1}" stroke="#3A424A" stroke-width="2" stroke-dasharray="5,4"/>
      <text x="{cx:.1}" y="{ta:.1}" text-anchor="middle" font-family="{font}" font-size="14" font-weight="700" fill="#1F252B">A</text>
      <!-- Basket B (bottom) with internal perforated strainer mesh -->
      <rect x="{bx:.1}" y="{by_b:.1}" width="{bw:.1}" height="{bh:.1}" rx="6" fill="url(#metal-v)" stroke="#252B31" stroke-width="2.6"/>
      <line x1="{bx1:.1}" y1="{bot_y:.1}" x2="{bx2:.1}" y2="{bot_y:.1}" stroke="#3A424A" stroke-width="2" stroke-dasharray="5,4"/>
      <text x="{cx:.1}" y="{tb:.1}" text-anchor="middle" font-family="{font}" font-size="14" font-weight="700" fill="#1F252B">B</text>
      <!-- Left 3-way transfer valve -->
      <polygon points="{l1:.1},{c1:.1} {lvx:.1},{cy:.1} {l1:.1},{c2:.1}" fill="#D6DADF" stroke="#252B31" stroke-width="2.2"/>
      <polygon points="{l2:.1},{cy1:.1} {lvx:.1},{cy:.1} {l3:.1},{cy1:.1}" fill="#D6DADF" stroke="#252B31" stroke-width="2.2"/>
      <polygon points="{l2:.1},{cy2:.1} {lvx:.1},{cy:.1} {l3:.1},{cy2:.1}" fill="#D6DADF" stroke="#252B31" stroke-width="2.2"/>
      <circle cx="{lvx:.1}" cy="{cy:.1}" r="5.5" fill="#434E59" stroke="#252B31" stroke-width="1.8"/>
      <!-- Right 3-way transfer valve -->
      <polygon points="{r1:.1},{c1:.1} {rvx:.1},{cy:.1} {r1:.1},{c2:.1}" fill="#D6DADF" stroke="#252B31" stroke-width="2.2"/>
      <polygon points="{r2:.1},{cy1:.1} {rvx:.1},{cy:.1} {r3:.1},{cy1:.1}" fill="#D6DADF" stroke="#252B31" stroke-width="2.2"/>
      <polygon points="{r2:.1},{cy2:.1} {rvx:.1},{cy:.1} {r3:.1},{cy2:.1}" fill="#D6DADF" stroke="#252B31" stroke-width="2.2"/>
      <circle cx="{rvx:.1}" cy="{cy:.1}" r="5.5" fill="#434E59" stroke="#252B31" stroke-width="1.8"/>
      <text x="{cx:.1}" y="{ty1:.1}" text-anchor="middle" font-family="{font}" font-size="18" font-weight="700" fill="#1F252B">{tag}</text>
      <text x="{cx:.1}" y="{ty2:.1}" text-anchor="middle" font-family="{font}" font-size="13.5" font-weight="600" fill="#3A424A">{sub}</text>
    </g>"##,
                    id = esc(&sanitize_id(&eq.node.tag)),
                    mx = lv_x,
                    my = cy - 9.0,
                    mw = rv_x - lv_x,
                    lvx = lv_x,
                    rvx = rv_x,
                    cy = cy,
                    top_y = top_y,
                    bot_y = bot_y,
                    bx = bx,
                    by_a = top_y - bh * 0.5,
                    by_b = bot_y - bh * 0.5,
                    bw = bw,
                    bh = bh,
                    bx1 = bx + 10.0,
                    bx2 = bx + bw - 10.0,
                    cx = r.cx(),
                    ta = top_y + 5.0,
                    tb = bot_y + 5.0,
                    l1 = lv_x - 13.0,
                    l2 = lv_x - 8.0,
                    l3 = lv_x + 8.0,
                    r1 = rv_x + 13.0,
                    r2 = rv_x - 8.0,
                    r3 = rv_x + 8.0,
                    c1 = cy - 9.0,
                    c2 = cy + 9.0,
                    cy1 = cy - 14.0,
                    cy2 = cy + 14.0,
                    ty1 = eq.text_rect.min_y() + 18.0,
                    ty2 = eq.text_rect.min_y() + 36.0,
                    font = FONT_STACK,
                    tag = esc(&eq.node.tag),
                    sub = esc(&eq.node.subtitle),
                )
                .ok();
            }
            _ => {
                // Vertical vessel (e.g. ZZZ-1211B RUNDOWN TANK + optional REF doc line)
                writeln!(
                    svg,
                    r##"    <g id="eq-{id}">
      <rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{h:.1}" rx="{rx:.1}" fill="url(#metal-h)" stroke="#252B31" stroke-width="3"/>
      <line x1="{x:.1}" y1="{y1:.1}" x2="{xe:.1}" y2="{y1:.1}" stroke="#596169" stroke-width="1.8"/>
      <line x1="{x:.1}" y1="{y2:.1}" x2="{xe:.1}" y2="{y2:.1}" stroke="#596169" stroke-width="1.8"/>
      <text x="{cx:.1}" y="{ty1:.1}" text-anchor="middle" font-family="{font}" font-size="20" font-weight="700" fill="#1F252B">{tag}</text>
      <text x="{cx:.1}" y="{ty2:.1}" text-anchor="middle" font-family="{font}" font-size="14" font-weight="600" fill="#3A424A">{sub}</text>"##,
                    id = esc(&sanitize_id(&eq.node.tag)),
                    x = r.x,
                    xe = r.max_x(),
                    y = r.y,
                    w = r.w,
                    h = r.h,
                    rx = r.w * 0.42,
                    y1 = r.y + 38.0,
                    y2 = r.max_y() - 38.0,
                    cx = r.cx(),
                    ty1 = eq.text_rect.min_y() + 20.0,
                    ty2 = eq.text_rect.min_y() + 39.0,
                    font = FONT_STACK,
                    tag = esc(&eq.node.tag),
                    sub = esc(&eq.node.subtitle),
                )
                .ok();
                if let Some(ref_doc) = &eq.node.ref_doc {
                    writeln!(
                        svg,
                        r##"      <text x="{cx:.1}" y="{ty3:.1}" text-anchor="middle" font-family="{font}" font-size="13" font-weight="600" fill="#434B54">{rd}</text>"##,
                        cx = r.cx(),
                        ty3 = eq.text_rect.min_y() + 56.0,
                        font = FONT_STACK,
                        rd = esc(ref_doc),
                    )
                    .ok();
                }
                writeln!(svg, "    </g>").ok();
            }
        }
    }

    // Navigation, Aux Package & Motor MCC/PSD Faceplates
    for pkg in &plan.nav_packages {
        let r = pkg.rect;
        let hdr_fill = if pkg.node.is_psd {
            "#6A5A5A"
        } else {
            "#555F69"
        };
        writeln!(
            svg,
            r##"    <g id="nav-{id}">
      <rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{h:.1}" rx="4" fill="url(#panel-btn)" stroke="#555F69" stroke-width="2.2"/>
      <rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="32" rx="4" fill="{hdr}"/>
      <text x="{tx:.1}" y="{ty:.1}" font-family="{font}" font-size="16" font-weight="700" fill="#F2F4F6">{title}</text>"##,
            id = esc(&sanitize_id(&pkg.node.tag)),
            x = r.x,
            y = r.y,
            w = r.w,
            h = r.h,
            hdr = hdr_fill,
            tx = r.x + 12.0,
            ty = r.y + 22.0,
            font = FONT_STACK,
            title = esc(&pkg.node.title),
        )
        .ok();

        if pkg.node.is_psd {
            writeln!(
                svg,
                r##"      <rect x="{bx:.1}" y="{by:.1}" width="44" height="20" rx="2" fill="#463C3C"/>
      <text x="{btx:.1}" y="{bty:.1}" text-anchor="middle" font-family="{font}" font-size="13" font-weight="700" fill="#F2F4F6">PSD</text>"##,
                bx = r.max_x() - 50.0,
                by = r.y + 6.0,
                btx = r.max_x() - 28.0,
                bty = r.y + 20.5,
                font = FONT_STACK,
            )
            .ok();
        }

        writeln!(
            svg,
            r##"      <text x="{tx:.1}" y="{sy:.1}" font-family="{font}" font-size="14" font-weight="700" fill="#2F3740">{sub}</text>"##,
            tx = r.x + 12.0,
            sy = r.y + 54.0,
            font = FONT_STACK,
            sub = esc(&pkg.node.subtitle),
        )
        .ok();

        for (li, line) in pkg.node.extra_lines.iter().take(2).enumerate() {
            writeln!(
                svg,
                r##"      <text x="{tx:.1}" y="{ly:.1}" font-family="{font}" font-size="13" font-weight="600" fill="#434B54">{txt}</text>"##,
                tx = r.x + 12.0,
                ly = r.y + 76.0 + (li as f64) * 20.0,
                font = FONT_STACK,
                txt = esc(line),
            )
            .ok();
        }

        // Empty status chips (PI Vision live overlays)
        let chip_w = if pkg.node.status_chips.len() == 1 {
            (r.w - 24.0).min(180.0)
        } else {
            112.0
        };
        for (idx, chip_lbl) in pkg.node.status_chips.iter().take(2).enumerate() {
            let cx = r.x + 12.0 + (idx as f64) * (chip_w + 10.0);
            let cy = r.y + 72.0;
            writeln!(
                svg,
                r##"      <rect x="{cx:.1}" y="{cy:.1}" width="{cw:.1}" height="32" rx="2" fill="#F2F4F6" stroke="#9AA2AA" stroke-width="1.5"/>
      <text x="{tcx:.1}" y="{tcy:.1}" text-anchor="middle" font-family="{font}" font-size="13" font-weight="600" fill="#6E767E">{lbl}</text>"##,
                cx = cx,
                cy = cy,
                cw = chip_w,
                tcx = cx + chip_w * 0.5,
                tcy = cy + 21.0,
                font = FONT_STACK,
                lbl = esc(chip_lbl),
            )
            .ok();
            push_overlay(
                &mut overlays,
                &format!("{}:{}", pkg.node.tag, chip_lbl),
                OverlayKind::PackageStatusChip,
                cx,
                cy,
                chip_w,
                32.0,
                "",
                &[],
                pkg.node.is_psd,
            );
        }

        // Chamfered NAV ▸ button only when enabled on the package
        if pkg.node.show_nav_button {
            let nav_w = 96.0;
            let nav_h = 28.0;
            let nx = r.max_x() - nav_w - 12.0;
            let ny = r.max_y() - nav_h - 10.0;
            let nav_txt = pkg
                .node
                .target_sheet
                .as_deref()
                .map(|s| format!("NAV {s} ▸"))
                .unwrap_or_else(|| "NAV ▸".to_string());
            writeln!(
                svg,
                r##"      <rect x="{nx:.1}" y="{ny:.1}" width="{nw:.1}" height="{nh:.1}" rx="3" fill="url(#nav-btn)" stroke="#555F69" stroke-width="1.5"/>
      <text x="{ntx:.1}" y="{nty:.1}" text-anchor="middle" font-family="{font}" font-size="14" font-weight="700" fill="#252B31">{nt}</text>"##,
                nx = nx,
                ny = ny,
                nw = nav_w,
                nh = nav_h,
                ntx = nx + nav_w * 0.5,
                nty = ny + 19.0,
                font = FONT_STACK,
                nt = esc(&nav_txt),
            )
            .ok();
        }
        writeln!(svg, "    </g>").ok();
    }
    writeln!(svg, "  </g>").ok();

    // 6. layer-valves + Flow Elements
    writeln!(svg, r##"  <g id="layer-valves">"##).ok();
    for v in &plan.valves {
        let cx = v.cx;
        let cy = v.cy;
        writeln!(
            svg,
            r##"    <g id="valve-{tag}">"##,
            tag = esc(&sanitize_id(&v.node.tag))
        )
        .ok();

        match &v.node.kind {
            ValveKind::ManualIsolation => {
                writeln!(
                    svg,
                    r##"      <polygon points="{x1:.1},{y1:.1} {cx:.1},{cy:.1} {x1:.1},{y2:.1}" fill="#D6DADF" stroke="#252B31" stroke-width="2.8" stroke-linejoin="miter"/>
      <polygon points="{x2:.1},{y1:.1} {cx:.1},{cy:.1} {x2:.1},{y2:.1}" fill="#D6DADF" stroke="#252B31" stroke-width="2.8" stroke-linejoin="miter"/>
      <line x1="{cx:.1}" y1="{cy:.1}" x2="{cx:.1}" y2="{sy:.1}" stroke="#252B31" stroke-width="2.8"/>
      <line x1="{hx1:.1}" y1="{sy:.1}" x2="{hx2:.1}" y2="{sy:.1}" stroke="#252B31" stroke-width="3.2"/>"##,
                    x1 = cx - 22.0,
                    x2 = cx + 22.0,
                    y1 = cy - 15.0,
                    y2 = cy + 15.0,
                    cx = cx,
                    cy = cy,
                    sy = cy - 26.0,
                    hx1 = cx - 14.0,
                    hx2 = cx + 14.0,
                )
                .ok();
            }
            ValveKind::CheckNonReturn => {
                writeln!(
                    svg,
                    r##"      <polygon points="{x1:.1},{y1:.1} {x2:.1},{cy:.1} {x1:.1},{y2:.1}" fill="#D6DADF" stroke="#252B31" stroke-width="2.8" stroke-linejoin="miter"/>
      <line x1="{x2:.1}" y1="{y1:.1}" x2="{x2:.1}" y2="{y2:.1}" stroke="#252B31" stroke-width="3.4"/>
      <circle cx="{x2:.1}" cy="{y1:.1}" r="3.5" fill="#252B31"/>"##,
                    x1 = cx - 22.0,
                    x2 = cx + 20.0,
                    y1 = cy - 16.0,
                    y2 = cy + 16.0,
                    cy = cy,
                )
                .ok();
            }
            ValveKind::ShutdownActuated {
                fail_mode,
                size,
                solenoid_tag,
            } => {
                let meta_lbl = match solenoid_tag {
                    Some(sol) if !sol.is_empty() => format!("{size} {fail_mode} | {sol}"),
                    _ => format!("{size} {fail_mode}"),
                };
                writeln!(
                    svg,
                    r##"      <polygon points="{x1:.1},{y1:.1} {cx:.1},{cy:.1} {x1:.1},{y2:.1}" fill="#D6DADF" stroke="#252B31" stroke-width="2.8"/>
      <polygon points="{x2:.1},{y1:.1} {cx:.1},{cy:.1} {x2:.1},{y2:.1}" fill="#D6DADF" stroke="#252B31" stroke-width="2.8"/>
      <line x1="{cx:.1}" y1="{cy:.1}" x2="{cx:.1}" y2="{ay2:.1}" stroke="#252B31" stroke-width="3"/>
      <rect x="{ax:.1}" y="{ay:.1}" width="44" height="32" rx="2" fill="#D6DADF" stroke="#252B31" stroke-width="2.8"/>
      <text x="{cx:.1}" y="{ft:.1}" text-anchor="middle" font-family="{font}" font-size="16" font-weight="700" fill="#252B31">{fm}</text>
      <text x="{cx:.1}" y="{my:.1}" text-anchor="middle" font-family="{font}" font-size="12.5" font-weight="600" fill="#434B54">{meta}</text>"##,
                    x1 = cx - 24.0,
                    x2 = cx + 24.0,
                    y1 = cy - 16.0,
                    y2 = cy + 16.0,
                    cx = cx,
                    cy = cy,
                    ax = cx - 22.0,
                    ay = cy - 66.0,
                    ay2 = cy - 34.0,
                    ft = cy - 44.0,
                    my = cy - 74.0,
                    font = FONT_STACK,
                    fm = esc(fail_mode),
                    meta = esc(&meta_lbl),
                )
                .ok();

                if let Some(chip) = v.chip_rect {
                    writeln!(
                        svg,
                        r##"      <rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{h:.1}" rx="2" fill="#F2F4F6" stroke="#9AA2AA" stroke-width="1.5"/>
      <text x="{tcx:.1}" y="{tcy:.1}" text-anchor="middle" font-family="{font}" font-size="12" font-weight="600" fill="#6E767E">OPEN / CLS</text>"##,
                        x = chip.x,
                        y = chip.y,
                        w = chip.w,
                        h = chip.h,
                        tcx = chip.cx(),
                        tcy = chip.y + 17.5,
                        font = FONT_STACK,
                    )
                    .ok();
                    push_overlay(
                        &mut overlays,
                        &v.node.tag,
                        OverlayKind::ValveStatusChip,
                        chip.x,
                        chip.y,
                        chip.w,
                        chip.h,
                        "",
                        &[],
                        true,
                    );
                }
            }
            ValveKind::ControlModulating { fail_mode, size } => {
                writeln!(
                    svg,
                    r##"      <polygon points="{x1:.1},{y1:.1} {cx:.1},{cy:.1} {x1:.1},{y2:.1}" fill="#D6DADF" stroke="#252B31" stroke-width="2.8"/>
      <polygon points="{x2:.1},{y1:.1} {cx:.1},{cy:.1} {x2:.1},{y2:.1}" fill="#D6DADF" stroke="#252B31" stroke-width="2.8"/>
      <line x1="{cx:.1}" y1="{cy:.1}" x2="{cx:.1}" y2="{dy:.1}" stroke="#252B31" stroke-width="3"/>
      <path d="M {dx1:.1},{dy:.1} A 24,24 0 0 1 {dx2:.1},{dy:.1} Z" fill="#D6DADF" stroke="#252B31" stroke-width="2.8"/>
      <text x="{cx:.1}" y="{ft:.1}" text-anchor="middle" font-family="{font}" font-size="14" font-weight="700" fill="#252B31">{fm}</text>
      <text x="{cx:.1}" y="{my:.1}" text-anchor="middle" font-family="{font}" font-size="12.5" font-weight="600" fill="#434B54">{sz} {fm}</text>"##,
                    x1 = cx - 24.0,
                    x2 = cx + 24.0,
                    y1 = cy - 16.0,
                    y2 = cy + 16.0,
                    cx = cx,
                    cy = cy,
                    dx1 = cx - 24.0,
                    dx2 = cx + 24.0,
                    dy = cy - 36.0,
                    ft = cy - 44.0,
                    my = cy - 68.0,
                    font = FONT_STACK,
                    fm = esc(fail_mode),
                    sz = esc(size),
                )
                .ok();

                if let Some(chip) = v.chip_rect {
                    writeln!(
                        svg,
                        r##"      <rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{h:.1}" rx="2" fill="#F2F4F6" stroke="#9AA2AA" stroke-width="1.5"/>
      <text x="{tcx:.1}" y="{tcy:.1}" text-anchor="middle" font-family="{font}" font-size="12" font-weight="600" fill="#6E767E">% OP</text>"##,
                        x = chip.x,
                        y = chip.y,
                        w = chip.w,
                        h = chip.h,
                        tcx = chip.cx(),
                        tcy = chip.y + 17.5,
                        font = FONT_STACK,
                    )
                    .ok();
                    push_overlay(
                        &mut overlays,
                        &v.node.tag,
                        OverlayKind::ValvePositionChip,
                        chip.x,
                        chip.y,
                        chip.w,
                        chip.h,
                        "%",
                        &[],
                        false,
                    );
                }
            }
            ValveKind::PressureSafetyAngle { setpoint, note } => {
                let sp_line = match note {
                    Some(n) if !n.is_empty() => format!("SET {setpoint} | {n}"),
                    _ => format!("SET {setpoint}"),
                };
                writeln!(
                    svg,
                    r##"      <polygon points="{cx:.1},{cy:.1} {bx1:.1},{by2:.1} {bx2:.1},{by2:.1}" fill="#D6DADF" stroke="#252B31" stroke-width="2.8"/>
      <polygon points="{cx:.1},{cy:.1} {ox:.1},{oy1:.1} {ox:.1},{oy2:.1}" fill="#D6DADF" stroke="#252B31" stroke-width="2.8"/>
      <polyline points="{cx:.1},{cy:.1} {cx:.1},{s1:.1} {sl:.1},{s2:.1} {sr:.1},{s3:.1} {sl:.1},{s4:.1} {sr:.1},{s5:.1} {cx:.1},{s6:.1}" fill="none" stroke="#252B31" stroke-width="2.5"/>
      <line x1="{sl:.1}" y1="{s6:.1}" x2="{sr:.1}" y2="{s6:.1}" stroke="#252B31" stroke-width="3"/>
      <text x="{lx:.1}" y="{sy:.1}" text-anchor="{la}" font-family="{font}" font-size="14" font-weight="600" fill="#3A424A">{sp}</text>"##,
                    cx = cx,
                    cy = cy,
                    bx1 = cx - 14.0,
                    bx2 = cx + 14.0,
                    by2 = cy + 24.0,
                    ox = cx + 24.0,
                    oy1 = cy - 14.0,
                    oy2 = cy + 14.0,
                    s1 = cy - 10.0,
                    s2 = cy - 16.0,
                    s3 = cy - 22.0,
                    s4 = cy - 28.0,
                    s5 = cy - 34.0,
                    s6 = cy - 42.0,
                    sl = cx - 9.0,
                    sr = cx + 9.0,
                    lx = v.label_x,
                    sy = v.label_y + 18.0,
                    la = esc(&v.label_anchor),
                    font = FONT_STACK,
                    sp = esc(&sp_line),
                )
                .ok();
            }
        }

        // Valve Tag (20px Bold)
        writeln!(
            svg,
            r##"      <text x="{lx:.1}" y="{ly:.1}" text-anchor="{la}" font-family="{font}" font-size="20" font-weight="700" fill="#1F252B">{tag}</text>"##,
            lx = v.label_x,
            ly = v.label_y,
            la = esc(&v.label_anchor),
            font = FONT_STACK,
            tag = esc(&v.node.tag),
        )
        .ok();

        // Normal state label (NC / LO)
        if let Some((sx, sy, _)) = &v.state_label_pos {
            if let Some(st) = &v.node.normal_state {
                writeln!(
                    svg,
                    r##"      <text x="{sx:.1}" y="{sy:.1}" text-anchor="middle" font-family="{font}" font-size="15" font-weight="700" fill="#434B54">{st}</text>"##,
                    sx = sx,
                    sy = sy,
                    font = FONT_STACK,
                    st = esc(st),
                )
                .ok();
            }
        }

        // Spec break dashed bar centered at sb.x + elevated spec text (e.g. "380 barg (G2) | 16 barg (A2)")
        if let Some(sb) = &v.spec_break_label {
            let bar_top = (sb.y + 14.0).min(cy - 18.0);
            writeln!(
                svg,
                r##"      <line x1="{bx:.1}" y1="{y1:.1}" x2="{bx:.1}" y2="{y2:.1}" stroke="#434B54" stroke-width="2.4" stroke-dasharray="5,4"/>
      <text x="{sx:.1}" y="{sy:.1}" text-anchor="{sa}" font-family="{font}" font-size="14.5" font-weight="700" fill="#2F3740">{txt}</text>"##,
                bx = sb.x,
                y1 = bar_top,
                y2 = cy + 28.0,
                sx = sb.x,
                sy = sb.y,
                sa = esc(&sb.anchor),
                font = FONT_STACK,
                txt = esc(&sb.text),
            )
            .ok();
        }
        writeln!(svg, "    </g>").ok();
    }

    // Flow Elements (e.g. FE-1211-11 on main discharge line before recycle tee)
    for fe in &plan.flow_elements {
        writeln!(
            svg,
            r##"    <g id="fe-{id}">
      <line x1="{x1:.1}" y1="{y1:.1}" x2="{x1:.1}" y2="{y2:.1}" stroke="#252B31" stroke-width="3"/>
      <line x1="{x2:.1}" y1="{y1:.1}" x2="{x2:.1}" y2="{y2:.1}" stroke="#252B31" stroke-width="3"/>
      <circle cx="{cx:.1}" cy="{cy:.1}" r="14" fill="#D6DADF" stroke="#252B31" stroke-width="2.5"/>
      <text x="{cx:.1}" y="{ty:.1}" text-anchor="middle" font-family="{font}" font-size="18" font-weight="700" fill="#1F252B">{tag}</text>
    </g>"##,
            id = esc(&sanitize_id(&fe.node.tag)),
            x1 = fe.cx - 8.0,
            x2 = fe.cx + 8.0,
            y1 = fe.cy - 22.0,
            y2 = fe.cy + 22.0,
            cx = fe.cx,
            cy = fe.cy,
            ty = fe.cy + 40.0,
            font = FONT_STACK,
            tag = esc(&fe.node.tag),
        )
        .ok();
    }
    writeln!(svg, "  </g>").ok();

    // 7. layer-instruments (Experion data_box with ALWAYS EMPTY #F2F4F6 PV box + circular Local Gauges like PG/TG/LG)
    writeln!(svg, r##"  <g id="layer-instruments">"##).ok();
    for inst in &plan.instruments {
        if inst.node.is_local_gauge {
            // ISA Local Field Gauge (e.g. PG-1211-09, TG-1211-02, LG-1211-01)
            let gx = inst.rect.cx();
            let gy = inst.rect.min_y() + 22.0;
            let tap_y = inst.tap_points.first().map(|p| p.1).unwrap_or(gy + 62.0);
            let gauge_code = inst
                .node
                .tag
                .split('-')
                .find(|seg| seg.chars().all(|c| c.is_ascii_alphabetic()) && !seg.is_empty())
                .unwrap_or("PG");
            writeln!(
                svg,
                r##"    <g id="inst-{id}">
      <line x1="{gx:.1}" y1="{gyb:.1}" x2="{gx:.1}" y2="{ty:.1}" stroke="#252B31" stroke-width="2.6"/>
      <circle cx="{gx:.1}" cy="{gy:.1}" r="20" fill="#E8EAEC" stroke="#252B31" stroke-width="2.6"/>
      <text x="{gx:.1}" y="{gty:.1}" text-anchor="middle" font-family="{font}" font-size="14" font-weight="700" fill="#1F252B">{gcode}</text>
      <text x="{gx:.1}" y="{ly:.1}" text-anchor="middle" font-family="{font}" font-size="14" font-weight="700" fill="#252B31">{tag}</text>
    </g>"##,
                id = esc(&sanitize_id(&inst.node.tag)),
                gx = gx,
                gy = gy,
                gyb = gy + 20.0,
                ty = tap_y,
                gty = gy + 5.0,
                ly = gy - 26.0,
                font = FONT_STACK,
                gcode = esc(gauge_code),
                tag = esc(&inst.node.tag),
            )
            .ok();
            continue;
        }

        let r = inst.rect;
        let tag_bar_h = 30.0;
        let tag_bar_fill = if inst.node.is_psd {
            "#6A5A5A"
        } else {
            "#555F69"
        };
        let val_x = r.x + 10.0;
        let val_y = r.y + tag_bar_h + 10.0;
        let val_w = r.w - 78.0;
        let val_h = 44.0;
        let alarms_str = inst.node.alarms.join("/");
        let tx_str = inst.node.transmitter_tag.as_deref().unwrap_or("");

        writeln!(
            svg,
            r##"    <g id="inst-{id}">
      <rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{h:.1}" rx="3" fill="#E8EAEC" stroke="#6E767E" stroke-width="2"/>
      <rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{th:.1}" rx="3" fill="{bar}"/>
      <text x="{tx:.1}" y="{ty:.1}" font-family="{font}" font-size="17" font-weight="700" fill="#F2F4F6">{tag}</text>"##,
            id = esc(&sanitize_id(&inst.node.tag)),
            tag = esc(&inst.node.tag),
            x = r.x,
            y = r.y,
            w = r.w,
            h = r.h,
            th = tag_bar_h,
            bar = tag_bar_fill,
            tx = r.x + 9.0,
            ty = r.y + 21.0,
            font = FONT_STACK,
        )
        .ok();

        if inst.node.is_psd {
            writeln!(
                svg,
                r##"      <rect x="{bx:.1}" y="{by:.1}" width="44" height="20" rx="2" fill="#463C3C"/>
      <text x="{btx:.1}" y="{bty:.1}" text-anchor="middle" font-family="{font}" font-size="12.5" font-weight="700" fill="#F2F4F6">PSD</text>"##,
                bx = r.max_x() - 49.0,
                by = r.y + 5.0,
                btx = r.max_x() - 27.0,
                bty = r.y + 19.5,
                font = FONT_STACK,
            )
            .ok();
        }

        // PI Vision Live Value Placeholder — ALWAYS EMPTY (#F2F4F6, #9AA2AA 1.5px border)
        writeln!(
            svg,
            r##"      <rect x="{vx:.1}" y="{vy:.1}" width="{vw:.1}" height="{vh:.1}" rx="2" fill="#F2F4F6" stroke="#9AA2AA" stroke-width="1.5"/>
      <text x="{ux:.1}" y="{uy:.1}" text-anchor="end" font-family="{font}" font-size="16.5" font-weight="600" fill="#3A424A">{unit}</text>
      <line x1="{lx1:.1}" y1="{ly:.1}" x2="{lx2:.1}" y2="{ly:.1}" stroke="#C6CCD1" stroke-width="1"/>
      <text x="{ax:.1}" y="{ay:.1}" font-family="{font}" font-size="13.5" font-weight="600" fill="#434B54">{alarms}</text>
      <text x="{rx:.1}" y="{ay:.1}" text-anchor="end" font-family="{font}" font-size="13.5" font-weight="700" fill="#434B54">{tx}</text>
    </g>"##,
            vx = val_x,
            vy = val_y,
            vw = val_w,
            vh = val_h,
            ux = r.max_x() - 10.0,
            uy = val_y + 28.0,
            font = FONT_STACK,
            unit = esc(&inst.node.unit),
            lx1 = r.x + 8.0,
            lx2 = r.max_x() - 8.0,
            ly = r.max_y() - 28.0,
            ax = r.x + 10.0,
            rx = r.max_x() - 10.0,
            ay = r.max_y() - 10.0,
            alarms = esc(&alarms_str),
            tx = esc(tx_str),
        )
        .ok();

        push_overlay(
            &mut overlays,
            &inst.node.tag,
            OverlayKind::InstrumentValue,
            val_x,
            val_y,
            val_w,
            val_h,
            &inst.node.unit,
            &inst.node.alarms,
            inst.node.is_psd,
        );
    }
    writeln!(svg, "  </g>").ok();

    // 8. layer-connectors (Chamfered Experion nav-btn off-page connectors with bottom-right sheet badge)
    writeln!(svg, r##"  <g id="layer-connectors">"##).ok();
    for conn in &plan.connectors {
        let r = conn.rect;
        let b = conn.badge_rect;
        let tip = 18.0;
        let poly = match conn.node.direction {
            ConnectorDirection::Inbound | ConnectorDirection::Outbound => format!(
                "{:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1}",
                r.x,
                r.y,
                r.max_x() - tip,
                r.y,
                r.max_x(),
                r.cy(),
                r.max_x() - tip,
                r.max_y(),
                r.x,
                r.max_y()
            ),
        };
        let accent = match conn.node.pipe_class {
            PipeClass::MainProcess => "#2A3036",
            PipeClass::AuxReliefLube => "#4E5760",
            PipeClass::Drain => "#616A73",
        };
        writeln!(
            svg,
            r##"    <g id="conn-{sheet_id}-{ln}">
      <polygon points="{poly}" fill="url(#nav-btn)" stroke="#555F69" stroke-width="2.2"/>
      <rect x="{x:.1}" y="{y:.1}" width="8" height="{h:.1}" fill="{accent}"/>
      <text x="{tx:.1}" y="{ty1:.1}" font-family="{font}" font-size="16" font-weight="700" fill="#1F252B">{title}</text>
      <text x="{tx:.1}" y="{ty2:.1}" font-family="{font}" font-size="15" font-weight="600" fill="#3A424A">{line}</text>
      <rect x="{bx:.1}" y="{by:.1}" width="{bw:.1}" height="{bh:.1}" rx="3" fill="#434E59"/>
      <text x="{btx:.1}" y="{bty:.1}" text-anchor="middle" font-family="{font}" font-size="14" font-weight="700" fill="#F2F4F6">SH {sheet}</text>
    </g>"##,
            sheet_id = esc(&sanitize_id(&conn.node.sheet_ref)),
            sheet = esc(&conn.node.sheet_ref),
            ln = esc(&sanitize_id(&conn.node.line_number)),
            poly = poly,
            x = r.x,
            y = r.y,
            h = r.h,
            accent = accent,
            tx = r.x + 20.0,
            ty1 = r.y + 30.0,
            ty2 = r.y + 58.0,
            font = FONT_STACK,
            title = esc(&conn.display_title),
            line = esc(&conn.node.line_number),
            bx = b.x,
            by = b.y,
            bw = b.w,
            bh = b.h,
            btx = b.cx(),
            bty = b.y + 18.0,
        )
        .ok();
    }
    writeln!(svg, "  </g>").ok();

    // 9. layer-header (DCS Header Bar y: 0..104, gradient #434E59 -> #2F3740, bottom line #22282E 3px)
    let m = &plan.model.metadata;
    writeln!(
        svg,
        r##"  <g id="layer-header">
    <rect x="0" y="0" width="{w}" height="{hh:.0}" fill="url(#hdr-grad)"/>
    <line x1="0" y1="{hh:.0}" x2="{w}" y2="{hh:.0}" stroke="#22282E" stroke-width="3"/>
    <rect x="40" y="20" width="210" height="64" rx="4" fill="#252B31" stroke="#6E767E" stroke-width="1.5"/>
    <text x="145" y="47" text-anchor="middle" font-family="{font}" font-size="15" font-weight="700" fill="#B8BCC0">{module}</text>
    <text x="145" y="72" text-anchor="middle" font-family="{font}" font-size="18" font-weight="700" fill="#F2F4F6">{ptag}</text>
    <text x="1920" y="54" text-anchor="middle" font-family="{font}" font-size="38" font-weight="700" fill="#F2F4F6" letter-spacing="1.2">{title}</text>
    <text x="1920" y="84" text-anchor="middle" font-family="{font}" font-size="16" font-weight="600" fill="#C6CCD1">{proj} · {rating}</text>
    <text x="3800" y="46" text-anchor="end" font-family="{font}" font-size="18" font-weight="700" fill="#F2F4F6">{doc}</text>
    <text x="3800" y="76" text-anchor="end" font-family="{font}" font-size="15" font-weight="600" fill="#C6CCD1">REV {rev} · ISA-101 / EXPERION PKS 4K · PI VISION STATIC BG</text>
  </g>
</svg>"##,
        w = CANVAS_W as u32,
        hh = HEADER_H,
        font = FONT_STACK,
        module = esc(&m.module_code),
        ptag = esc(&m.primary_tag),
        title = esc(&m.title),
        proj = esc(&m.project_name),
        rating = esc(&m.equipment_rating),
        doc = esc(&m.doc_number),
        rev = esc(&m.revision),
    )
    .ok();

    validate_svg_xml(&svg)?;

    let overlay_manifest = OverlayManifest {
        doc_number: m.doc_number.clone(),
        revision: m.revision.clone(),
        title: m.title.clone(),
        primary_tag: m.primary_tag.clone(),
        canvas_width: CANVAS_W as u32,
        canvas_height: CANVAS_H as u32,
        pi_vision_width: 3072,
        pi_vision_height: 1806,
        pi_vision_scale: 3072.0 / 3840.0,
        overlays,
    };

    Ok(SvgRenderOutput {
        svg,
        overlay_manifest,
    })
}

fn format_points(points: &[(f64, f64)]) -> String {
    let mut out = String::new();
    for (idx, (x, y)) in points.iter().enumerate() {
        if idx > 0 {
            out.push(' ');
        }
        let _ = write!(out, "{x:.1},{y:.1}");
    }
    out
}

fn sanitize_id(raw: &str) -> String {
    raw.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
