//! Stage 5 — Honeywell Experion PKS 4K SVG Generator & Overlay Manifest (`stage5_svg.rs`).
//!
//! Renders a deterministic `3840 × 2160` ISA-101 / ASM Consortium static background SVG
//! strictly ordered in 9 `<g id="layer-...">` layers, validated with `quick-xml`, alongside
//! the exact `OverlayManifest` (`*_overlay_map.json`) of all empty PI Vision value/status boxes.

use crate::design_constants::{
    ASM_SILVER_HEX, CARD_HEADER_ESD_HEX, CARD_HEADER_FGS_HEX, CARD_HEADER_NORMAL_HEX,
    CARD_HEADER_PSD_HEX, PI_VISION_SCALE, PNG_PIVISION_HEIGHT, PNG_PIVISION_WIDTH,
    SAFETY_BADGE_ESD_HEX, SAFETY_BADGE_FGS_HEX, SAFETY_BADGE_PSD_HEX, SIGNAL_STROKE_ESD_HEX,
    SIGNAL_STROKE_FGS_HEX, SIGNAL_STROKE_NORMAL_HEX, SIGNAL_STROKE_PSD_HEX,
};
use crate::ir::{
    AttachmentRef, ConnectorDirection, EquipmentKind, PipeClass, SafetyClassification,
    SignalSafetyKind, StructuredAlarmLimits, TopologyConfidence, TopologyVerification, ValveKind,
};
use crate::stage3_layout::{
    estimate_text_width, LayoutPlan, CANVAS_H, CANVAS_W, HEADER_H, PSV_CAPTION_DY,
};
use quick_xml::events::Event;
use quick_xml::Reader;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fmt::Write as _;
use thiserror::Error;

pub use crate::design_constants::{FONT_STACK, MAX_PI_VISION_SVG_BYTES};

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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alarm_limits: Option<StructuredAlarmLimits>,
    pub is_psd: bool,
    #[serde(default)]
    pub safety: SafetyClassification,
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
    #[serde(default)]
    pub topology_confidence: TopologyConfidence,
    #[serde(default)]
    pub topology_verification: TopologyVerification,
    pub overlays: Vec<OverlayBox>,
}

#[derive(Debug, Clone)]
pub struct SvgRenderOutput {
    pub svg: String,
    pub overlay_manifest: OverlayManifest,
}

/// Validates that an SVG string is strictly well-formed XML, stays within the AVEVA PI Vision
/// 2 MB budget, contains all 9 mandatory layers in strict order, and has no duplicate `id` values.
pub fn validate_svg_xml(svg: &str) -> Result<(), SvgError> {
    if svg.len() > MAX_PI_VISION_SVG_BYTES {
        return Err(SvgError::XmlValidation(format!(
            "SVG size ({} bytes) exceeds AVEVA PI Vision 2 MB limit ({MAX_PI_VISION_SVG_BYTES} bytes)",
            svg.len()
        )));
    }
    let mut reader = Reader::from_str(svg);
    reader.config_mut().trim_text(false);
    let mut buf = Vec::new();
    let mut depth = 0usize;
    let mut seen_ids: HashSet<String> = HashSet::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                depth += 1;
                check_unique_id(&e, &mut seen_ids)?;
            }
            Ok(Event::Empty(e)) => {
                check_unique_id(&e, &mut seen_ids)?;
            }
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
    let mut last_pos = 0usize;
    for layer in REQUIRED_LAYERS {
        let needle = format!("id=\"{layer}\"");
        let Some(pos) = svg.find(&needle) else {
            return Err(SvgError::XmlValidation(format!(
                "Missing mandatory SVG layer: {layer}"
            )));
        };
        if pos < last_pos {
            return Err(SvgError::XmlValidation(format!(
                "Mandatory SVG layer out of order: {layer}"
            )));
        }
        last_pos = pos;
    }
    Ok(())
}

fn check_unique_id(
    elem: &quick_xml::events::BytesStart<'_>,
    seen_ids: &mut HashSet<String>,
) -> Result<(), SvgError> {
    for attr in elem.attributes().flatten() {
        if attr.key.as_ref() == "id" {
            let val = attr.value.as_ref();
            if !val.is_empty() && !seen_ids.insert(val.to_string()) {
                return Err(SvgError::XmlValidation(format!(
                    "Duplicate SVG element id detected: '{val}'"
                )));
            }
        }
    }
    Ok(())
}

fn fit_font_size(text: &str, default_fs: f64, min_fs: f64, max_w: f64, bold: bool) -> f64 {
    if text.is_empty() || max_w <= 0.0 {
        return default_fs;
    }
    let est = estimate_text_width(text, default_fs, bold);
    if est <= max_w {
        default_fs
    } else {
        (default_fs * (max_w / est)).clamp(min_fs, default_fs)
    }
}

fn truncate_to_width(text: &str, font_size: f64, max_w: f64, bold: bool) -> String {
    if estimate_text_width(text, font_size, bold) <= max_w {
        return text.to_string();
    }
    let mut chars: Vec<char> = text.chars().collect();
    while chars.len() > 1 {
        chars.pop();
        let cand = format!("{}...", chars.iter().collect::<String>().trim_end());
        if estimate_text_width(&cand, font_size, bold) <= max_w {
            return cand;
        }
    }
    let first: String = text.chars().take(1).collect();
    format!("{first}…")
}

fn unique_svg_id(base: String, used: &mut HashSet<String>) -> String {
    if used.insert(base.clone()) {
        return base;
    }
    let mut n = 2usize;
    loop {
        let cand = format!("{base}-{n}");
        if used.insert(cand.clone()) {
            return cand;
        }
        n += 1;
    }
}

fn safety_header_fill(safety: &SafetyClassification) -> &'static str {
    match safety.signal_safety_kind() {
        SignalSafetyKind::Esd => CARD_HEADER_ESD_HEX,
        SignalSafetyKind::Psd => CARD_HEADER_PSD_HEX,
        SignalSafetyKind::Fgs => CARD_HEADER_FGS_HEX,
        SignalSafetyKind::Normal => CARD_HEADER_NORMAL_HEX,
    }
}

fn safety_badge_width(label: &str, is_compact: bool) -> f64 {
    let fs = if is_compact { 10.5 } else { 12.5 };
    let min_w = if is_compact { 38.0 } else { 44.0 };
    let pad = if is_compact { 10.0 } else { 14.0 };
    (estimate_text_width(label, fs, true) + pad).max(min_w)
}

#[allow(clippy::too_many_arguments)]
fn write_safety_badge(
    svg: &mut String,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    fs: f64,
    label: &str,
    safety: &SafetyClassification,
) {
    let is_esd = safety.is_confirmed_esd();
    let fill = match safety.signal_safety_kind() {
        SignalSafetyKind::Esd => SAFETY_BADGE_ESD_HEX,
        SignalSafetyKind::Fgs => SAFETY_BADGE_FGS_HEX,
        _ => SAFETY_BADGE_PSD_HEX,
    };
    let stroke_attr = if is_esd {
        r##" stroke="#C6CCD1" stroke-width="1""##
    } else {
        ""
    };
    let text_fs = fit_font_size(label, fs, 8.5, (w - 6.0).max(24.0), true);
    writeln!(
        svg,
        r##"      <rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{h:.1}" rx="2" fill="{fill}"{stroke} data-safety-badge="{lbl}"/>
      <text x="{tx:.1}" y="{ty:.1}" text-anchor="middle" font-family="{font}" font-size="{tfs:.1}" font-weight="700" fill="#F2F4F6">{lbl}</text>"##,
        x = x,
        y = y,
        w = w,
        h = h,
        fill = fill,
        stroke = stroke_attr,
        lbl = esc(label),
        tx = x + w * 0.5,
        ty = y + h * 0.74,
        font = FONT_STACK,
        tfs = text_fs,
    )
    .ok();
}

fn resolve_signal_style(
    sig: &crate::stage3_layout::RoutedSignal,
) -> (&'static str, &'static str, &'static str, &'static str) {
    let kind = if sig.safety_kind != SignalSafetyKind::Normal {
        sig.safety_kind
    } else if sig.is_psd {
        SignalSafetyKind::Psd
    } else {
        SignalSafetyKind::Normal
    };
    match kind {
        SignalSafetyKind::Esd => (SIGNAL_STROKE_ESD_HEX, "3.2", "14,4,4,4", kind.as_str()),
        SignalSafetyKind::Psd => (SIGNAL_STROKE_PSD_HEX, "2.8", "10,5", kind.as_str()),
        SignalSafetyKind::Fgs => (SIGNAL_STROKE_FGS_HEX, "2.8", "6,4", kind.as_str()),
        SignalSafetyKind::Normal => (SIGNAL_STROKE_NORMAL_HEX, "2.5", "10,7", kind.as_str()),
    }
}

/// Generates the 4K Experion PKS SVG and parallel PI Vision `OverlayManifest` from a solved `LayoutPlan`.
pub fn render_experion_4k_svg(plan: &LayoutPlan) -> Result<SvgRenderOutput, SvgError> {
    let mut svg = String::with_capacity(64 * 1024);
    let mut overlays: Vec<OverlayBox> = Vec::new();
    let mut used_ids: HashSet<String> = HashSet::new();
    for reserved in [
        "hdr-grad",
        "metal-v",
        "metal-h",
        "motor-v",
        "nav-btn",
        "panel-btn",
    ]
    .into_iter()
    .chain(REQUIRED_LAYERS.iter().copied())
    {
        used_ids.insert(reserved.to_string());
    }

    let push_overlay = |list: &mut Vec<OverlayBox>,
                        tag: &str,
                        kind: OverlayKind,
                        x: f64,
                        y: f64,
                        w: f64,
                        h: f64,
                        unit: &str,
                        alarms: &[String],
                        alarm_limits: Option<StructuredAlarmLimits>,
                        safety: SafetyClassification| {
        let s = PI_VISION_SCALE;
        let is_psd = safety.is_confirmed_shutdown();
        let resolved_alarms = if alarms.is_empty() {
            alarm_limits
                .as_ref()
                .map(|al| al.to_isa_codes(tag))
                .unwrap_or_default()
        } else {
            alarms.to_vec()
        };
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
            alarms: resolved_alarms,
            alarm_limits,
            is_psd,
            safety,
        });
    };

    writeln!(
        svg,
        r##"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}" preserveAspectRatio="xMidYMid meet" font-family="{font}">"##,
        w = CANVAS_W as u32,
        h = CANVAS_H as u32,
        font = FONT_STACK,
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
    <rect x="0" y="0" width="{w}" height="{h}" fill="{bg}"/>
  </g>"##,
        w = CANVAS_W as u32,
        h = CANVAS_H as u32,
        bg = ASM_SILVER_HEX,
    )
    .ok();

    // 2. layer-zones (#B8BCC0 fill, #8D949B 2px border) + Design Basis panel
    writeln!(svg, r##"  <g id="layer-zones">"##).ok();
    for z in &plan.zones {
        let zid = unique_svg_id(sanitize_id(&z.id), &mut used_ids);
        writeln!(
            svg,
            r##"    <rect id="{id}" x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{h:.1}" rx="4" fill="#B8BCC0" stroke="#8D949B" stroke-width="2"/>
    <rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="34" rx="4" fill="#A9B0B7" stroke="#8D949B" stroke-width="1.5"/>
    <text x="{tx:.1}" y="{ty:.1}" font-family="{font}" font-size="16" font-weight="700" fill="#2F3740" letter-spacing="0.6">{title}</text>"##,
            id = esc(&zid),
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

    // Design Specs Table (omitted when specs_panel is disabled/empty)
    let sp = &plan.specs_panel;
    if !sp.rows.is_empty() && sp.rect.w > 0.0 && sp.rect.h > 0.0 {
        writeln!(
            svg,
            r##"    <rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{h:.1}" rx="3" fill="#D5D9DD" stroke="#8D949B" stroke-width="1.8"/>"##,
            x = sp.rect.x,
            y = sp.rect.y,
            w = sp.rect.w,
            h = sp.rect.h,
        )
        .ok();
        let max_rows = (((sp.rect.h - 12.0) / 24.0).floor() as usize).max(1);
        let visible_rows = sp.rows.len().min(max_rows);
        let row_h = ((sp.rect.h - 12.0) / (visible_rows.max(1) as f64)).clamp(24.0, 56.0);
        let max_key_w = sp.rows[..visible_rows]
            .iter()
            .map(|(k, _)| estimate_text_width(k, 15.0, true))
            .fold(180.0_f64, f64::max);
        let key_col_w = (max_key_w + 26.0).clamp(220.0, 320.0);
        let vx = sp.rect.x + key_col_w;
        let max_val_w = (sp.rect.max_x() - vx - 16.0).max(200.0);

        for (i, (k, v)) in sp.rows.iter().take(visible_rows).enumerate() {
            let ry = sp.rect.y + 6.0 + (i as f64) * row_h;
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
            let k_fs = fit_font_size(k, 15.0, 12.0, key_col_w - 24.0, true);
            let v_fs = fit_font_size(v, 14.5, 11.5, max_val_w, false);
            let v_txt = truncate_to_width(v, v_fs, max_val_w, false);
            writeln!(
                svg,
                r##"    <text x="{kx:.1}" y="{ty:.1}" font-family="{font}" font-size="{k_fs:.1}" font-weight="700" fill="#3A424A">{k}</text>
    <text x="{vx:.1}" y="{ty:.1}" font-family="{font}" font-size="{v_fs:.1}" font-weight="600" fill="#252B31">{v}</text>"##,
                kx = sp.rect.x + 16.0,
                vx = vx,
                ty = ry + row_h * 0.65,
                font = FONT_STACK,
                k_fs = k_fs,
                v_fs = v_fs,
                k = esc(k),
                v = esc(&v_txt),
            )
            .ok();
        }
    }
    writeln!(svg, "  </g>").ok();

    // 3. layer-pipes (Main #2A3036 8.5px, Aux #4E5760 5.5px, Drain #616A73 5px, Utility dashed-dot #4B6175, Sample #53606B + dots & line hops)
    writeln!(svg, r##"  <g id="layer-pipes">"##).ok();
    for pipe in &plan.pipes {
        let (stroke, width, dash) = match pipe.class {
            PipeClass::MainProcess => ("#2A3036", 8.5, ""),
            PipeClass::AuxReliefLube => ("#4E5760", 5.5, ""),
            PipeClass::Drain => ("#616A73", 5.0, ""),
            PipeClass::Utility => ("#4B6175", 4.0, r##" stroke-dasharray="12,5,3,5""##),
            PipeClass::Sample => ("#53606B", 4.0, ""),
        };
        let pid = unique_svg_id(sanitize_id(&pipe.id), &mut used_ids);
        let pts_attr = format_points(&pipe.points);
        writeln!(
            svg,
            r##"    <polyline id="{id}" points="{pts}" fill="none" stroke="{stroke}" stroke-width="{width:.1}"{dash} stroke-linejoin="miter" stroke-linecap="square"/>"##,
            id = esc(&pid),
            pts = pts_attr,
            stroke = stroke,
            width = width,
            dash = dash,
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
    }
    // Non-connecting orthogonal crossing hops (visual bridge over vertical line so lack of connection is unambiguous)
    for &(hx, hy) in &plan.line_hops {
        let inside_zone = plan.zones.iter().any(|z| {
            hx >= z.rect.min_x()
                && hx <= z.rect.max_x()
                && hy >= z.rect.min_y() + 34.0
                && hy <= z.rect.max_y()
        });
        let mask_fill = if inside_zone {
            "#B8BCC0"
        } else {
            ASM_SILVER_HEX
        };
        writeln!(
            svg,
            r##"    <rect x="{mx:.1}" y="{my:.1}" width="18" height="12" fill="{mf}" stroke="none"/>
    <path d="M {x1:.1},{hy:.1} A 9,9 0 0 1 {x2:.1},{hy:.1}" fill="none" stroke="#2A3036" stroke-width="6.5" stroke-linecap="round"/>"##,
            mx = hx - 9.0,
            my = hy - 6.0,
            mf = mask_fill,
            x1 = hx - 9.0,
            x2 = hx + 9.0,
            hy = hy,
        )
        .ok();
    }
    // Real hydraulic T-junction dots ONLY at true branch connections
    for &(jx, jy) in &plan.junction_dots {
        writeln!(
            svg,
            r##"    <circle cx="{jx:.1}" cy="{jy:.1}" r="6.0" fill="#252B31"/>"##,
            jx = jx,
            jy = jy,
        )
        .ok();
    }
    // Render pipe line-number labels last within layer-pipes so no subsequent pipe polyline paints over them
    for pipe in &plan.pipes {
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

    // 4. layer-signals (BPCS normal dashed vs confirmed FGS / PSD / ESD distinct neutral line styles)
    writeln!(svg, r##"  <g id="layer-signals">"##).ok();
    for sig in &plan.signals {
        let pts_attr = format_points(&sig.points);
        let (stroke, sw, dash, safety_attr) = resolve_signal_style(sig);
        writeln!(
            svg,
            r##"    <polyline points="{pts}" fill="none" stroke="{stroke}" stroke-width="{sw}" stroke-dasharray="{dash}" stroke-linejoin="miter" data-signal-safety="{sattr}"/>"##,
            pts = pts_attr,
            stroke = stroke,
            sw = sw,
            dash = dash,
            sattr = safety_attr,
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

    // 5. layer-equipment (2.5D ISA-101 centrifugal pump volute, cone-roof tank, vessels, compressor, HX, duplex strainer + nav panels)
    writeln!(svg, r##"  <g id="layer-equipment">"##).ok();
    for eq in &plan.equipment {
        let r = eq.body_rect;
        let eq_gid = unique_svg_id(format!("eq-{}", sanitize_id(&eq.node.tag)), &mut used_ids);
        match eq.node.kind {
            EquipmentKind::CentrifugalPump => {
                if plan.is_topology_driven || r.w <= 130.0 {
                    // Authentic ISA-101 Centrifugal Pump Volute: circular metallic casing + tangential discharge nozzle + base pedestal
                    let cx = r.cx();
                    let cy = r.cy();
                    let rad = (r.w.min(r.h) * 0.42).clamp(28.0, 44.0);
                    let base_y = r.max_y();
                    writeln!(
                        svg,
                        r##"    <g id="{gid}" data-symbol="centrifugal-pump-volute">
      <polygon points="{p1x:.1},{p1y:.1} {p2x:.1},{p2y:.1} {p3x:.1},{base_y:.1} {p4x:.1},{base_y:.1}" fill="#6E7780" stroke="#252B31" stroke-width="2.6" stroke-linejoin="miter"/>
      <rect x="{dx:.1}" y="{dy:.1}" width="{dw:.1}" height="{dh:.1}" fill="url(#metal-v)" stroke="#252B31" stroke-width="2.8"/>
      <circle cx="{cx:.1}" cy="{cy:.1}" r="{rad:.1}" fill="url(#metal-v)" stroke="#252B31" stroke-width="3.2"/>
      <circle cx="{cx:.1}" cy="{cy:.1}" r="{irad:.1}" fill="none" stroke="#555F69" stroke-width="2.2"/>
      <polygon points="{ax1:.1},{ay1:.1} {ax2:.1},{cy:.1} {ax1:.1},{ay2:.1}" fill="#252B31"/>
      <rect x="{bx:.1}" y="{base_y:.1}" width="{bw:.1}" height="8" fill="#596169" stroke="#252B31" stroke-width="2"/>"##,
                        gid = esc(&eq_gid),
                        p1x = cx - rad * 0.52,
                        p1y = cy + rad * 0.55,
                        p2x = cx + rad * 0.52,
                        p2y = cy + rad * 0.55,
                        p3x = cx + rad * 0.78,
                        p4x = cx - rad * 0.78,
                        base_y = base_y,
                        dx = cx,
                        dy = cy - rad,
                        dw = rad * 1.18,
                        dh = rad * 0.52,
                        cx = cx,
                        cy = cy,
                        rad = rad,
                        irad = rad * 0.42,
                        ax1 = cx - rad * 0.16,
                        ax2 = cx + rad * 0.24,
                        ay1 = cy - rad * 0.18,
                        ay2 = cy + rad * 0.18,
                        bx = cx - rad * 0.88,
                        bw = rad * 1.76,
                    )
                    .ok();
                } else {
                    // Legacy primary API 610 pump layout with top N1/N2 nozzles + horizontal volute casing + coupled motor
                    let n1 = eq.suction_x;
                    let n2 = eq.discharge_x;
                    let n1_lbl = eq.node.nozzles.first().map(|s| s.as_str()).unwrap_or("N1");
                    let n2_lbl = eq.node.nozzles.get(1).map(|s| s.as_str()).unwrap_or("N2");
                    let vcx = r.x + r.w * 0.48;
                    let vcy = r.cy();
                    let vrad = (r.h * 0.46).clamp(36.0, 52.0);
                    writeln!(
                        svg,
                        r##"    <g id="{gid}" data-symbol="centrifugal-pump-volute">
      <rect x="{n1x:.1}" y="{ny:.1}" width="26" height="26" fill="url(#metal-h)" stroke="#252B31" stroke-width="2.5"/>
      <rect x="{n2x:.1}" y="{ny:.1}" width="26" height="26" fill="url(#metal-h)" stroke="#252B31" stroke-width="2.5"/>
      <text x="{n1t:.1}" y="{nly:.1}" text-anchor="end" font-family="{font}" font-size="14" font-weight="700" fill="#252B31">{n1l}</text>
      <text x="{n2t:.1}" y="{nly:.1}" text-anchor="start" font-family="{font}" font-size="14" font-weight="700" fill="#252B31">{n2l}</text>
      <rect x="{x:.1}" y="{sy:.1}" width="{w:.1}" height="24" rx="4" fill="url(#metal-v)" stroke="#252B31" stroke-width="2.6"/>
      <circle cx="{vcx:.1}" cy="{vcy:.1}" r="{vrad:.1}" fill="url(#metal-v)" stroke="#252B31" stroke-width="3.2"/>
      <circle cx="{vcx:.1}" cy="{vcy:.1}" r="{irad:.1}" fill="none" stroke="#596169" stroke-width="2.4"/>
      <polygon points="{ax1:.1},{ay1:.1} {ax2:.1},{vcy:.1} {ax1:.1},{ay2:.1}" fill="#252B31"/>
      <rect x="{bx:.1}" y="{yb:.1}" width="{bw:.1}" height="10" fill="#596169" stroke="#252B31" stroke-width="2"/>"##,
                        gid = esc(&eq_gid),
                        n1x = n1 - 13.0,
                        n2x = n2 - 13.0,
                        ny = r.min_y() - 20.0,
                        n1t = n1 - 18.0,
                        n2t = n2 + 18.0,
                        nly = r.min_y() - 6.0,
                        n1l = esc(n1_lbl),
                        n2l = esc(n2_lbl),
                        font = FONT_STACK,
                        x = r.x + 12.0,
                        sy = vcy - 12.0,
                        w = r.w - 24.0,
                        vcx = vcx,
                        vcy = vcy,
                        vrad = vrad,
                        irad = vrad * 0.44,
                        ax1 = vcx - 9.0,
                        ax2 = vcx + 12.0,
                        ay1 = vcy - 10.0,
                        ay2 = vcy + 10.0,
                        yb = r.max_y(),
                        bx = r.x + 14.0,
                        bw = r.w - 28.0,
                    )
                    .ok();
                }
                render_motor_if_present(&mut svg, r, eq.motor_rect);
                render_equipment_label(
                    &mut svg,
                    r,
                    eq.motor_rect,
                    eq.text_rect,
                    &eq.node.tag,
                    &eq.node.subtitle,
                    eq.node.is_primary,
                );
                writeln!(svg, "    </g>").ok();
            }
            EquipmentKind::Tank => {
                // Atmospheric Cone-Roof Storage Tank (ISA-101 2.5D metallic cylinder + conical roof + base plate)
                let roof_h = (r.h * 0.24).clamp(28.0, 52.0);
                let wall_y = r.y + roof_h;
                let wall_h = (r.h - roof_h).max(50.0);
                writeln!(
                    svg,
                    r##"    <g id="{gid}" data-symbol="cone-roof-tank">
      <polygon points="{x:.1},{wy:.1} {cx:.1},{y:.1} {x2:.1},{wy:.1}" fill="url(#metal-h)" stroke="#252B31" stroke-width="3.0" stroke-linejoin="miter"/>
      <rect x="{x:.1}" y="{wy:.1}" width="{w:.1}" height="{wh:.1}" fill="url(#metal-h)" stroke="#252B31" stroke-width="3.0"/>
      <line x1="{x:.1}" y1="{m1:.1}" x2="{x2:.1}" y2="{m1:.1}" stroke="#6E7780" stroke-width="1.6"/>
      <line x1="{x:.1}" y1="{m2:.1}" x2="{x2:.1}" y2="{m2:.1}" stroke="#6E7780" stroke-width="1.6"/>
      <rect x="{bx:.1}" y="{yb:.1}" width="{bw:.1}" height="9" fill="#596169" stroke="#252B31" stroke-width="2"/>"##,
                    gid = esc(&eq_gid),
                    x = r.x,
                    x2 = r.max_x(),
                    cx = r.cx(),
                    y = r.y,
                    wy = wall_y,
                    w = r.w,
                    wh = wall_h,
                    m1 = wall_y + wall_h * 0.34,
                    m2 = wall_y + wall_h * 0.68,
                    bx = r.x - 8.0,
                    yb = r.max_y(),
                    bw = r.w + 16.0,
                )
                .ok();
                render_equipment_label(
                    &mut svg,
                    r,
                    None,
                    eq.text_rect,
                    &eq.node.tag,
                    &eq.node.subtitle,
                    eq.node.is_primary,
                );
                writeln!(svg, "    </g>").ok();
            }
            EquipmentKind::Compressor => {
                // Dedicated 2.5D centrifugal compressor trapezoidal volute + suction/discharge nozzles
                let n1 = eq.suction_x;
                let n2 = eq.discharge_x;
                let n1_lbl = eq.node.nozzles.first().map(|s| s.as_str()).unwrap_or("SUC");
                let n2_lbl = eq.node.nozzles.get(1).map(|s| s.as_str()).unwrap_or("DIS");
                writeln!(
                    svg,
                    r##"    <g id="{gid}">
      <rect x="{n1x:.1}" y="{ny:.1}" width="26" height="24" fill="url(#metal-h)" stroke="#252B31" stroke-width="2.5"/>
      <rect x="{n2x:.1}" y="{ny:.1}" width="22" height="24" fill="url(#metal-h)" stroke="#252B31" stroke-width="2.5"/>
      <text x="{n1t:.1}" y="{nly:.1}" text-anchor="end" font-family="{font}" font-size="14" font-weight="700" fill="#252B31">{n1l}</text>
      <text x="{n2t:.1}" y="{nly:.1}" text-anchor="start" font-family="{font}" font-size="14" font-weight="700" fill="#252B31">{n2l}</text>
      <polygon points="{x:.1},{y:.1} {xe:.1},{yt2:.1} {xe:.1},{yb2:.1} {x:.1},{yb:.1}" fill="url(#metal-v)" stroke="#252B31" stroke-width="3.2" stroke-linejoin="round"/>
      <line x1="{m1:.1}" y1="{y1:.1}" x2="{m1:.1}" y2="{y2:.1}" stroke="#596169" stroke-width="2.2"/>
      <line x1="{m2:.1}" y1="{y3:.1}" x2="{m2:.1}" y2="{y4:.1}" stroke="#596169" stroke-width="2.2"/>
      <rect x="{bx:.1}" y="{yb:.1}" width="{bw:.1}" height="10" fill="#596169" stroke="#252B31" stroke-width="2"/>"##,
                    gid = esc(&eq_gid),
                    n1x = n1 - 13.0,
                    n2x = n2 - 11.0,
                    ny = r.min_y() - 20.0,
                    n1t = n1 - 18.0,
                    n2t = n2 + 16.0,
                    nly = r.min_y() - 6.0,
                    n1l = esc(n1_lbl),
                    n2l = esc(n2_lbl),
                    font = FONT_STACK,
                    x = r.x,
                    xe = r.max_x(),
                    y = r.y,
                    yb = r.max_y(),
                    yt2 = r.y + r.h * 0.16,
                    yb2 = r.max_y() - r.h * 0.16,
                    m1 = r.x + r.w * 0.35,
                    m2 = r.x + r.w * 0.68,
                    y1 = r.y + r.h * 0.06,
                    y2 = r.max_y() - r.h * 0.06,
                    y3 = r.y + r.h * 0.11,
                    y4 = r.max_y() - r.h * 0.11,
                    bx = r.x + 14.0,
                    bw = r.w - 28.0,
                )
                .ok();
                render_motor_if_present(&mut svg, r, eq.motor_rect);
                render_equipment_label(
                    &mut svg,
                    r,
                    eq.motor_rect,
                    eq.text_rect,
                    &eq.node.tag,
                    &eq.node.subtitle,
                    eq.node.is_primary,
                );
                writeln!(svg, "    </g>").ok();
            }
            EquipmentKind::HeatExchanger => {
                // Dedicated 2.5D shell-and-tube heat exchanger (metallic cylinder + domed bonnets + internal coil)
                let cy = r.cy();
                let x1 = r.x + r.w * 0.18;
                let x2 = r.x + r.w * 0.82;
                let z1 = r.x + r.w * 0.30;
                let z2 = r.x + r.w * 0.45;
                let z3 = r.x + r.w * 0.60;
                let z4 = r.x + r.w * 0.72;
                writeln!(
                    svg,
                    r##"    <g id="{gid}">
      <rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{h:.1}" rx="{rx:.1}" fill="url(#metal-v)" stroke="#252B31" stroke-width="3.2"/>
      <line x1="{x1:.1}" y1="{y:.1}" x2="{x1:.1}" y2="{yb:.1}" stroke="#434B54" stroke-width="2.4"/>
      <line x1="{x2:.1}" y1="{y:.1}" x2="{x2:.1}" y2="{yb:.1}" stroke="#434B54" stroke-width="2.4"/>
      <polyline points="{x1:.1},{cy:.1} {z1:.1},{zt:.1} {z2:.1},{zb:.1} {z3:.1},{zt:.1} {z4:.1},{zb:.1} {x2:.1},{cy:.1}" fill="none" stroke="#2F3740" stroke-width="2.6" stroke-linejoin="round"/>
      <rect x="{n1x:.1}" y="{ny:.1}" width="20" height="18" fill="url(#metal-h)" stroke="#252B31" stroke-width="2.2"/>
      <rect x="{n2x:.1}" y="{ny:.1}" width="20" height="18" fill="url(#metal-h)" stroke="#252B31" stroke-width="2.2"/>"##,
                    gid = esc(&eq_gid),
                    x = r.x,
                    y = r.y,
                    w = r.w,
                    h = r.h,
                    rx = r.h * 0.44,
                    yb = r.max_y(),
                    x1 = x1,
                    x2 = x2,
                    cy = cy,
                    z1 = z1,
                    z2 = z2,
                    z3 = z3,
                    z4 = z4,
                    zt = cy - r.h * 0.24,
                    zb = cy + r.h * 0.24,
                    n1x = eq.suction_x - 10.0,
                    n2x = eq.discharge_x - 10.0,
                    ny = r.min_y() - 16.0,
                )
                .ok();
                render_equipment_label(
                    &mut svg,
                    r,
                    None,
                    eq.text_rect,
                    &eq.node.tag,
                    &eq.node.subtitle,
                    eq.node.is_primary,
                );
                writeln!(svg, "    </g>").ok();
            }
            EquipmentKind::DuplexFilter => {
                // Parallel Duplex Basket Strainer Manifold (Basket A top, Basket B bottom, 3-way transfer valves)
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
                    r##"    <g id="{gid}">
      <rect x="{mx:.1}" y="{my:.1}" width="{mw:.1}" height="18" fill="#B8BCC0"/>
      <polyline points="{lvx:.1},{cy:.1} {lvx:.1},{top_y:.1} {rvx:.1},{top_y:.1} {rvx:.1},{cy:.1}" fill="none" stroke="#2A3036" stroke-width="5"/>
      <polyline points="{lvx:.1},{cy:.1} {lvx:.1},{bot_y:.1} {rvx:.1},{bot_y:.1} {rvx:.1},{cy:.1}" fill="none" stroke="#2A3036" stroke-width="5"/>
      <rect x="{bx:.1}" y="{by_a:.1}" width="{bw:.1}" height="{bh:.1}" rx="6" fill="url(#metal-v)" stroke="#252B31" stroke-width="2.6"/>
      <line x1="{bx1:.1}" y1="{top_y:.1}" x2="{bx2:.1}" y2="{top_y:.1}" stroke="#3A424A" stroke-width="2" stroke-dasharray="5,4"/>
      <text x="{cx:.1}" y="{ta:.1}" text-anchor="middle" font-family="{font}" font-size="14" font-weight="700" fill="#1F252B">A</text>
      <rect x="{bx:.1}" y="{by_b:.1}" width="{bw:.1}" height="{bh:.1}" rx="6" fill="url(#metal-v)" stroke="#252B31" stroke-width="2.6"/>
      <line x1="{bx1:.1}" y1="{bot_y:.1}" x2="{bx2:.1}" y2="{bot_y:.1}" stroke="#3A424A" stroke-width="2" stroke-dasharray="5,4"/>
      <text x="{cx:.1}" y="{tb:.1}" text-anchor="middle" font-family="{font}" font-size="14" font-weight="700" fill="#1F252B">B</text>
      <polygon points="{l1:.1},{c1:.1} {lvx:.1},{cy:.1} {l1:.1},{c2:.1}" fill="#D6DADF" stroke="#252B31" stroke-width="2.2"/>
      <polygon points="{l2:.1},{cy1:.1} {lvx:.1},{cy:.1} {l3:.1},{cy1:.1}" fill="#D6DADF" stroke="#252B31" stroke-width="2.2"/>
      <polygon points="{l2:.1},{cy2:.1} {lvx:.1},{cy:.1} {l3:.1},{cy2:.1}" fill="#D6DADF" stroke="#252B31" stroke-width="2.2"/>
      <circle cx="{lvx:.1}" cy="{cy:.1}" r="5.5" fill="#434E59" stroke="#252B31" stroke-width="1.8"/>
      <polygon points="{r1:.1},{c1:.1} {rvx:.1},{cy:.1} {r1:.1},{c2:.1}" fill="#D6DADF" stroke="#252B31" stroke-width="2.2"/>
      <polygon points="{r2:.1},{cy1:.1} {rvx:.1},{cy:.1} {r3:.1},{cy1:.1}" fill="#D6DADF" stroke="#252B31" stroke-width="2.2"/>
      <polygon points="{r2:.1},{cy2:.1} {rvx:.1},{cy:.1} {r3:.1},{cy2:.1}" fill="#D6DADF" stroke="#252B31" stroke-width="2.2"/>
      <circle cx="{rvx:.1}" cy="{cy:.1}" r="5.5" fill="#434E59" stroke="#252B31" stroke-width="1.8"/>
      <text x="{cx:.1}" y="{ty1:.1}" text-anchor="middle" font-family="{font}" font-size="18" font-weight="700" fill="#1F252B">{tag}</text>
      <text x="{cx:.1}" y="{ty2:.1}" text-anchor="middle" font-family="{font}" font-size="13.5" font-weight="600" fill="#3A424A">{sub}</text>
    </g>"##,
                    gid = esc(&eq_gid),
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
            EquipmentKind::VerticalVessel => {
                // Vertical vessel (e.g. V-102 SEAL OIL RESERVOIR + optional REF doc line)
                writeln!(
                    svg,
                    r##"    <g id="{gid}">
      <rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{h:.1}" rx="{rx:.1}" fill="url(#metal-h)" stroke="#252B31" stroke-width="3"/>
      <line x1="{x:.1}" y1="{y1:.1}" x2="{xe:.1}" y2="{y1:.1}" stroke="#596169" stroke-width="1.8"/>
      <line x1="{x:.1}" y1="{y2:.1}" x2="{xe:.1}" y2="{y2:.1}" stroke="#596169" stroke-width="1.8"/>
      <text x="{cx:.1}" y="{ty1:.1}" text-anchor="middle" font-family="{font}" font-size="20" font-weight="700" fill="#1F252B">{tag}</text>
      <text x="{cx:.1}" y="{ty2:.1}" text-anchor="middle" font-family="{font}" font-size="14" font-weight="600" fill="#3A424A">{sub}</text>"##,
                    gid = esc(&eq_gid),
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
            EquipmentKind::HorizontalVessel => {
                // Dedicated 2.5D metallic horizontal storage/separator drum with elliptical heads,
                // vertical head weld seams, flanged top nozzles, and twin saddle supports.
                let head_rx = (r.h * 0.34).min(42.0);
                let seam_l = r.x + head_rx;
                let seam_r = r.max_x() - head_rx;
                let leg_l = r.x + r.w * 0.24;
                let leg_r = r.max_x() - r.w * 0.24;
                writeln!(
                    svg,
                    r##"    <g id="{gid}">
      <rect x="{n1x:.1}" y="{ny:.1}" width="22" height="18" fill="url(#metal-h)" stroke="#252B31" stroke-width="2.2"/>
      <rect x="{n2x:.1}" y="{ny:.1}" width="22" height="18" fill="url(#metal-h)" stroke="#252B31" stroke-width="2.2"/>
      <polygon points="{ll1:.1},{ly1:.1} {ll2:.1},{ly1:.1} {ll3:.1},{ly2:.1} {ll0:.1},{ly2:.1}" fill="#6F7880" stroke="#252B31" stroke-width="2.2"/>
      <polygon points="{rl1:.1},{ly1:.1} {rl2:.1},{ly1:.1} {rl3:.1},{ly2:.1} {rl0:.1},{ly2:.1}" fill="#6F7880" stroke="#252B31" stroke-width="2.2"/>
      <rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{h:.1}" rx="{rx:.1}" ry="{ry:.1}" fill="url(#metal-v)" stroke="#252B31" stroke-width="3"/>
      <line x1="{sl:.1}" y1="{y:.1}" x2="{sl:.1}" y2="{ye:.1}" stroke="#596169" stroke-width="1.8"/>
      <line x1="{sr:.1}" y1="{y:.1}" x2="{sr:.1}" y2="{ye:.1}" stroke="#596169" stroke-width="1.8"/>"##,
                    gid = esc(&eq_gid),
                    n1x = eq.suction_x - 11.0,
                    n2x = eq.discharge_x - 11.0,
                    ny = r.min_y() - 16.0,
                    ll0 = leg_l - 18.0,
                    ll1 = leg_l - 12.0,
                    ll2 = leg_l + 12.0,
                    ll3 = leg_l + 18.0,
                    rl0 = leg_r - 18.0,
                    rl1 = leg_r - 12.0,
                    rl2 = leg_r + 12.0,
                    rl3 = leg_r + 18.0,
                    ly1 = r.max_y() - 6.0,
                    ly2 = r.max_y() + 10.0,
                    x = r.x,
                    y = r.y,
                    ye = r.max_y(),
                    w = r.w,
                    h = r.h,
                    rx = head_rx,
                    ry = r.h * 0.48,
                    sl = seam_l,
                    sr = seam_r,
                )
                .ok();
                render_equipment_label(
                    &mut svg,
                    r,
                    None,
                    eq.text_rect,
                    &eq.node.tag,
                    &eq.node.subtitle,
                    eq.node.is_primary,
                );
                writeln!(svg, "    </g>").ok();
            }
            EquipmentKind::Generic => {
                // Dedicated 2.5D metallic ISA-101 process unit block with flanged top nozzles
                writeln!(
                    svg,
                    r##"    <g id="{gid}">
      <rect x="{n1x:.1}" y="{ny:.1}" width="22" height="18" fill="url(#metal-h)" stroke="#252B31" stroke-width="2.2"/>
      <rect x="{n2x:.1}" y="{ny:.1}" width="22" height="18" fill="url(#metal-h)" stroke="#252B31" stroke-width="2.2"/>
      <rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{h:.1}" rx="6" fill="url(#metal-v)" stroke="#252B31" stroke-width="3"/>
      <rect x="{ix:.1}" y="{iy:.1}" width="{iw:.1}" height="{ih:.1}" rx="3" fill="none" stroke="#596169" stroke-width="1.8"/>"##,
                    gid = esc(&eq_gid),
                    n1x = eq.suction_x - 11.0,
                    n2x = eq.discharge_x - 11.0,
                    ny = r.min_y() - 16.0,
                    x = r.x,
                    y = r.y,
                    w = r.w,
                    h = r.h,
                    ix = r.x + 12.0,
                    iy = r.y + 12.0,
                    iw = (r.w - 24.0).max(20.0),
                    ih = (r.h - 24.0).max(20.0),
                )
                .ok();
                render_equipment_label(
                    &mut svg,
                    r,
                    None,
                    eq.text_rect,
                    &eq.node.tag,
                    &eq.node.subtitle,
                    eq.node.is_primary,
                );
                writeln!(svg, "    </g>").ok();
            }
        }
    }

    // Navigation, Aux Package & Motor MCC/PSD Faceplates
    for pkg in &plan.nav_packages {
        let r = pkg.rect;
        let nav_gid = unique_svg_id(format!("nav-{}", sanitize_id(&pkg.node.tag)), &mut used_ids);
        let eff_safety = pkg.node.effective_safety();
        let badge_lbl = eff_safety.confirmed_badge_text();
        let badge_w = badge_lbl
            .as_deref()
            .map(|b| safety_badge_width(b, false))
            .unwrap_or(0.0);
        let has_badge = badge_lbl.is_some();
        let hdr_fill = safety_header_fill(&eff_safety);
        let title_max_w = if has_badge {
            (r.w - badge_w - 28.0).max(60.0)
        } else {
            r.w - 24.0
        };
        let title_fs = fit_font_size(&pkg.node.title, 16.0, 12.0, title_max_w, true);
        let safety_status = format!("{:?}", eff_safety.confirmation).to_ascii_lowercase();
        writeln!(
            svg,
            r##"    <g id="{gid}" data-safety-status="{sstat}">
      <rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{h:.1}" rx="4" fill="url(#panel-btn)" stroke="#555F69" stroke-width="2.2"/>
      <rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="32" rx="4" fill="{hdr}"/>
      <text x="{tx:.1}" y="{ty:.1}" font-family="{font}" font-size="{tfs:.1}" font-weight="700" fill="#F2F4F6">{title}</text>"##,
            gid = esc(&nav_gid),
            sstat = esc(&safety_status),
            x = r.x,
            y = r.y,
            w = r.w,
            h = r.h,
            hdr = hdr_fill,
            tx = r.x + 12.0,
            ty = r.y + 22.0,
            tfs = title_fs,
            font = FONT_STACK,
            title = esc(&pkg.node.title),
        )
        .ok();

        if let Some(badge) = badge_lbl.as_deref() {
            write_safety_badge(
                &mut svg,
                r.max_x() - badge_w - 6.0,
                r.y + 6.0,
                badge_w,
                20.0,
                13.0,
                badge,
                &eff_safety,
            );
        }

        let sub_fs = fit_font_size(&pkg.node.subtitle, 14.0, 11.0, r.w - 24.0, true);
        writeln!(
            svg,
            r##"      <text x="{tx:.1}" y="{sy:.1}" font-family="{font}" font-size="{sfs:.1}" font-weight="700" fill="#2F3740">{sub}</text>"##,
            tx = r.x + 12.0,
            sy = r.y + 54.0,
            sfs = sub_fs,
            font = FONT_STACK,
            sub = esc(&pkg.node.subtitle),
        )
        .ok();

        // Reserve horizontal space clear of the bottom-right NAV ▸ button on lower extra lines
        let nav_reserve = if pkg.node.show_nav_button {
            116.0
        } else {
            20.0
        };
        let mut content_y = if pkg.node.status_chips.is_empty() {
            r.y + 76.0
        } else {
            r.y + 66.0
        };
        let extra_limit = if pkg.node.status_chips.is_empty() {
            2
        } else {
            1
        };
        for line in pkg.node.extra_lines.iter().take(extra_limit) {
            let max_lw = (r.w - nav_reserve - 14.0).max(120.0);
            let lfs = fit_font_size(line, 12.5, 10.0, max_lw, false);
            let ltxt = truncate_to_width(line, lfs, max_lw, false);
            writeln!(
                svg,
                r##"      <text x="{tx:.1}" y="{ly:.1}" font-family="{font}" font-size="{lfs:.1}" font-weight="600" fill="#434B54">{txt}</text>"##,
                tx = r.x + 12.0,
                ly = content_y,
                lfs = lfs,
                font = FONT_STACK,
                txt = esc(&ltxt),
            )
            .ok();
            content_y += 18.0;
        }

        // Empty status chips (PI Vision live overlays) stacked cleanly in a 2-column grid below extra_lines
        let chip_h = 26.0;
        let row_step = 44.0;
        let chip_rows = pkg.node.status_chips.len().div_ceil(2).max(1);
        let total_chips_h = chip_h + ((chip_rows.saturating_sub(1)) as f64) * row_step;
        let chip_y0 = if pkg.node.extra_lines.is_empty() {
            r.y + 78.0
        } else {
            (content_y + 10.0).min(r.max_y() - total_chips_h - 8.0)
        };
        let chip_avail_w = if pkg.node.show_nav_button {
            (r.w - 128.0).max(96.0)
        } else {
            r.w - 24.0
        };
        let chip_w = if pkg.node.status_chips.len() == 1 {
            chip_avail_w.min(180.0)
        } else {
            ((chip_avail_w - 10.0) * 0.5).min(112.0)
        };
        for (idx, chip_lbl) in pkg.node.status_chips.iter().enumerate() {
            let col = idx % 2;
            let row = idx / 2;
            let cx = r.x + 12.0 + (col as f64) * (chip_w + 10.0);
            let cy = chip_y0 + (row as f64) * row_step;
            // Keep #F2F4F6 overlay slot strictly empty inside for AVEVA PI Vision live status symbols;
            // render caption cleanly above the empty slot.
            let lbl_fs = fit_font_size(chip_lbl, 10.5, 8.5, chip_w, true);
            let lbl_txt = truncate_to_width(chip_lbl, lbl_fs, chip_w, true);
            let slot_tag = format!("{}:{}", pkg.node.tag, chip_lbl);
            writeln!(
                svg,
                r##"      <text x="{tcx:.1}" y="{ly:.1}" text-anchor="middle" font-family="{font}" font-size="{lfs:.1}" font-weight="700" fill="#434B54">{lbl}</text>
      <rect x="{cx:.1}" y="{cy:.1}" width="{cw:.1}" height="{ch:.1}" rx="2" fill="#F2F4F6" stroke="#9AA2AA" stroke-width="1.5" data-pi-vision-slot="{slot}"/>"##,
                cx = cx,
                cy = cy,
                cw = chip_w,
                ch = chip_h,
                tcx = cx + chip_w * 0.5,
                ly = cy - 4.0,
                lfs = lbl_fs,
                font = FONT_STACK,
                lbl = esc(&lbl_txt),
                slot = esc(&slot_tag),
            )
            .ok();
            push_overlay(
                &mut overlays,
                &slot_tag,
                OverlayKind::PackageStatusChip,
                cx,
                cy,
                chip_w,
                chip_h,
                "",
                &[],
                None,
                eff_safety.clone(),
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
        let v_gid = unique_svg_id(format!("valve-{}", sanitize_id(&v.node.tag)), &mut used_ids);
        let v_safety = v.node.effective_safety();
        let v_safety_status = format!("{:?}", v_safety.confirmation).to_ascii_lowercase();
        writeln!(
            svg,
            r##"    <g id="{gid}" data-safety-status="{sstat}">"##,
            gid = esc(&v_gid),
            sstat = esc(&v_safety_status),
        )
        .ok();

        match &v.node.kind {
            ValveKind::ManualIsolation => {
                let is_closed = v
                    .node
                    .normal_state
                    .as_deref()
                    .map(|s| {
                        let u = s.to_ascii_uppercase();
                        u == "LC" || u == "NC" || u == "N.C."
                    })
                    .unwrap_or(false);
                let fill = if is_closed { "#252B31" } else { "#D6DADF" };
                if v.is_vertical {
                    writeln!(
                        svg,
                        r##"      <polygon points="{x1:.1},{y1:.1} {cx:.1},{cy:.1} {x2:.1},{y1:.1}" fill="{fill}" stroke="#252B31" stroke-width="2.8" stroke-linejoin="miter"/>
      <polygon points="{x1:.1},{y2:.1} {cx:.1},{cy:.1} {x2:.1},{y2:.1}" fill="{fill}" stroke="#252B31" stroke-width="2.8" stroke-linejoin="miter"/>
      <line x1="{cx:.1}" y1="{cy:.1}" x2="{sx:.1}" y2="{cy:.1}" stroke="#252B31" stroke-width="2.8"/>
      <line x1="{sx:.1}" y1="{hy1:.1}" x2="{sx:.1}" y2="{hy2:.1}" stroke="#252B31" stroke-width="3.2"/>"##,
                        x1 = cx - 14.0,
                        x2 = cx + 14.0,
                        y1 = cy - 22.0,
                        y2 = cy + 22.0,
                        cx = cx,
                        cy = cy,
                        sx = cx - 22.0,
                        hy1 = cy - 12.0,
                        hy2 = cy + 12.0,
                        fill = fill,
                    )
                    .ok();
                } else {
                    writeln!(
                        svg,
                        r##"      <polygon points="{x1:.1},{y1:.1} {cx:.1},{cy:.1} {x1:.1},{y2:.1}" fill="{fill}" stroke="#252B31" stroke-width="2.8" stroke-linejoin="miter"/>
      <polygon points="{x2:.1},{y1:.1} {cx:.1},{cy:.1} {x2:.1},{y2:.1}" fill="{fill}" stroke="#252B31" stroke-width="2.8" stroke-linejoin="miter"/>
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
                        fill = fill,
                    )
                    .ok();
                }
            }
            ValveKind::CheckNonReturn => {
                if v.is_vertical {
                    writeln!(svg, r##"      <g transform="rotate(90 {cx:.1} {cy:.1})">"##).ok();
                }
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
                if v.is_vertical {
                    writeln!(svg, "      </g>").ok();
                }
            }
            ValveKind::MotorOperated { fail_mode, size } => {
                let fm_trim = fail_mode.trim();
                let sz_trim = size.trim();
                let meta_lbl = match (!sz_trim.is_empty(), !fm_trim.is_empty()) {
                    (true, true) => format!("{sz_trim} {fm_trim}"),
                    (true, false) => sz_trim.to_string(),
                    (false, true) => fm_trim.to_string(),
                    (false, false) => String::new(),
                };
                // ISA Motor-Operated Valve (MOV): bowtie body + circular 'M' actuator + fail mode once above
                if v.is_vertical {
                    writeln!(svg, r##"      <g transform="rotate(90 {cx:.1} {cy:.1})">"##).ok();
                }
                writeln!(
                    svg,
                    r##"      <polygon points="{x1:.1},{y1:.1} {cx:.1},{cy:.1} {x1:.1},{y2:.1}" fill="#D6DADF" stroke="#252B31" stroke-width="2.8"/>
      <polygon points="{x2:.1},{y1:.1} {cx:.1},{cy:.1} {x2:.1},{y2:.1}" fill="#D6DADF" stroke="#252B31" stroke-width="2.8"/>"##,
                    x1 = cx - 24.0,
                    x2 = cx + 24.0,
                    y1 = cy - 16.0,
                    y2 = cy + 16.0,
                    cx = cx,
                    cy = cy,
                )
                .ok();
                if v.is_vertical {
                    writeln!(svg, "      </g>").ok();
                }
                writeln!(
                    svg,
                    r##"      <line x1="{cx:.1}" y1="{cy:.1}" x2="{cx:.1}" y2="{ay2:.1}" stroke="#252B31" stroke-width="3"/>
      <circle cx="{cx:.1}" cy="{acy:.1}" r="17" fill="#D6DADF" stroke="#252B31" stroke-width="2.8"/>
      <text x="{cx:.1}" y="{ft:.1}" text-anchor="middle" font-family="{font}" font-size="16" font-weight="700" fill="#252B31">M</text>"##,
                    cx = cx,
                    cy = cy,
                    ay2 = cy - 31.0,
                    acy = cy - 48.0,
                    ft = cy - 42.5,
                    font = FONT_STACK,
                )
                .ok();
                if !meta_lbl.is_empty() {
                    writeln!(
                        svg,
                        r##"      <text x="{cx:.1}" y="{my:.1}" text-anchor="middle" font-family="{font}" font-size="12.5" font-weight="700" fill="#434B54">{meta}</text>"##,
                        cx = cx,
                        my = cy - 72.0,
                        font = FONT_STACK,
                        meta = esc(&meta_lbl),
                    )
                    .ok();
                }
                if let Some(chip) = v.chip_rect {
                    writeln!(
                        svg,
                        r##"      <rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{h:.1}" rx="2" fill="#F2F4F6" stroke="#9AA2AA" stroke-width="1.5" data-pi-vision-slot="{slot}"/>"##,
                        x = chip.x,
                        y = chip.y,
                        w = chip.w,
                        h = chip.h,
                        slot = esc(&v.node.tag),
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
                        None,
                        v_safety.clone(),
                    );
                }
            }
            ValveKind::SolenoidTwoWay { fail_mode, size } => {
                let fm_trim = fail_mode.trim();
                let sz_trim = size.trim();
                let meta_lbl = match (!sz_trim.is_empty(), !fm_trim.is_empty()) {
                    (true, true) => format!("{sz_trim} {fm_trim}"),
                    (true, false) => sz_trim.to_string(),
                    (false, true) => fm_trim.to_string(),
                    (false, false) => String::new(),
                };
                // ISA 2-Way Solenoid Valve: bowtie body + rectangular 'S' solenoid actuator
                if v.is_vertical {
                    writeln!(svg, r##"      <g transform="rotate(90 {cx:.1} {cy:.1})">"##).ok();
                }
                writeln!(
                    svg,
                    r##"      <polygon points="{x1:.1},{y1:.1} {cx:.1},{cy:.1} {x1:.1},{y2:.1}" fill="#D6DADF" stroke="#252B31" stroke-width="2.8"/>
      <polygon points="{x2:.1},{y1:.1} {cx:.1},{cy:.1} {x2:.1},{y2:.1}" fill="#D6DADF" stroke="#252B31" stroke-width="2.8"/>"##,
                    x1 = cx - 24.0,
                    x2 = cx + 24.0,
                    y1 = cy - 16.0,
                    y2 = cy + 16.0,
                    cx = cx,
                    cy = cy,
                )
                .ok();
                if v.is_vertical {
                    writeln!(svg, "      </g>").ok();
                }
                writeln!(
                    svg,
                    r##"      <line x1="{cx:.1}" y1="{cy:.1}" x2="{cx:.1}" y2="{ay2:.1}" stroke="#252B31" stroke-width="3"/>
      <rect x="{ax:.1}" y="{ay:.1}" width="44" height="32" rx="2" fill="#D6DADF" stroke="#252B31" stroke-width="2.8"/>
      <text x="{cx:.1}" y="{ft:.1}" text-anchor="middle" font-family="{font}" font-size="16" font-weight="700" fill="#252B31">S</text>"##,
                    cx = cx,
                    cy = cy,
                    ax = cx - 22.0,
                    ay = cy - 66.0,
                    ay2 = cy - 34.0,
                    ft = cy - 44.0,
                    font = FONT_STACK,
                )
                .ok();
                if !meta_lbl.is_empty() {
                    writeln!(
                        svg,
                        r##"      <text x="{cx:.1}" y="{my:.1}" text-anchor="middle" font-family="{font}" font-size="12.5" font-weight="600" fill="#434B54">{meta}</text>"##,
                        cx = cx,
                        my = cy - 74.0,
                        font = FONT_STACK,
                        meta = esc(&meta_lbl),
                    )
                    .ok();
                }
                if let Some(chip) = v.chip_rect {
                    writeln!(
                        svg,
                        r##"      <rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{h:.1}" rx="2" fill="#F2F4F6" stroke="#9AA2AA" stroke-width="1.5" data-pi-vision-slot="{slot}"/>"##,
                        x = chip.x,
                        y = chip.y,
                        w = chip.w,
                        h = chip.h,
                        slot = esc(&v.node.tag),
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
                        None,
                        v_safety.clone(),
                    );
                }
            }
            ValveKind::ShutdownActuated {
                fail_mode,
                size,
                solenoid_tag,
            } => {
                let fm_trim = fail_mode.trim();
                let sz_trim = size.trim();
                let sol_trim = solenoid_tag.as_deref().map(str::trim).unwrap_or("");
                let (box_txt, meta_lbl) = if fm_trim.chars().count() <= 3 {
                    let meta = match (!sz_trim.is_empty(), !sol_trim.is_empty()) {
                        (true, true) => format!("{sz_trim} {fm_trim} | {sol_trim}"),
                        (true, false) => format!("{sz_trim} {fm_trim}"),
                        (false, true) => sol_trim.to_string(),
                        (false, false) => String::new(),
                    };
                    (fm_trim.to_string(), meta)
                } else {
                    let meta = match (!sz_trim.is_empty(), !sol_trim.is_empty()) {
                        (true, true) => format!("{sz_trim} {fm_trim} | {sol_trim}"),
                        (true, false) => format!("{sz_trim} {fm_trim}"),
                        (false, true) => format!("{fm_trim} | {sol_trim}"),
                        (false, false) => fm_trim.to_string(),
                    };
                    (String::new(), meta)
                };
                if v.is_vertical {
                    writeln!(svg, r##"      <g transform="rotate(90 {cx:.1} {cy:.1})">"##).ok();
                }
                writeln!(
                    svg,
                    r##"      <polygon points="{x1:.1},{y1:.1} {cx:.1},{cy:.1} {x1:.1},{y2:.1}" fill="#D6DADF" stroke="#252B31" stroke-width="2.8"/>
      <polygon points="{x2:.1},{y1:.1} {cx:.1},{cy:.1} {x2:.1},{y2:.1}" fill="#D6DADF" stroke="#252B31" stroke-width="2.8"/>"##,
                    x1 = cx - 24.0,
                    x2 = cx + 24.0,
                    y1 = cy - 16.0,
                    y2 = cy + 16.0,
                    cx = cx,
                    cy = cy,
                )
                .ok();
                if v.is_vertical {
                    writeln!(svg, "      </g>").ok();
                }
                writeln!(
                    svg,
                    r##"      <line x1="{cx:.1}" y1="{cy:.1}" x2="{cx:.1}" y2="{ay2:.1}" stroke="#252B31" stroke-width="3"/>
      <rect x="{ax:.1}" y="{ay:.1}" width="44" height="32" rx="2" fill="#D6DADF" stroke="#252B31" stroke-width="2.8"/>"##,
                    cx = cx,
                    cy = cy,
                    ax = cx - 22.0,
                    ay = cy - 66.0,
                    ay2 = cy - 34.0,
                )
                .ok();
                if !box_txt.is_empty() {
                    let b_fs = if box_txt.chars().count() >= 3 {
                        14.0
                    } else {
                        16.0
                    };
                    writeln!(
                        svg,
                        r##"      <text x="{cx:.1}" y="{ft:.1}" text-anchor="middle" font-family="{font}" font-size="{bfs:.1}" font-weight="700" fill="#252B31">{fm}</text>"##,
                        cx = cx,
                        ft = cy - 44.5,
                        bfs = b_fs,
                        font = FONT_STACK,
                        fm = esc(&box_txt),
                    )
                    .ok();
                }
                if !meta_lbl.is_empty() {
                    writeln!(
                        svg,
                        r##"      <text x="{cx:.1}" y="{my:.1}" text-anchor="middle" font-family="{font}" font-size="12.5" font-weight="600" fill="#434B54">{meta}</text>"##,
                        cx = cx,
                        my = cy - 74.0,
                        font = FONT_STACK,
                        meta = esc(&meta_lbl),
                    )
                    .ok();
                }

                if let Some(chip) = v.chip_rect {
                    // Empty PI Vision Valve Status box (no baked text inside #F2F4F6 box)
                    writeln!(
                        svg,
                        r##"      <rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{h:.1}" rx="2" fill="#F2F4F6" stroke="#9AA2AA" stroke-width="1.5" data-pi-vision-slot="{slot}"/>"##,
                        x = chip.x,
                        y = chip.y,
                        w = chip.w,
                        h = chip.h,
                        slot = esc(&v.node.tag),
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
                        None,
                        v_safety.clone(),
                    );
                }
            }
            ValveKind::ControlModulating { fail_mode, size } => {
                let fm_trim = fail_mode.trim();
                let sz_trim = size.trim();
                let (dome_txt, meta_lbl) = if fm_trim.chars().count() <= 3 {
                    let meta = match (sz_trim.is_empty(), fm_trim.is_empty()) {
                        (true, _) => String::new(),
                        (false, true) => sz_trim.to_string(),
                        (false, false) => format!("{sz_trim} {fm_trim}"),
                    };
                    (fm_trim.to_string(), meta)
                } else {
                    let meta = if sz_trim.is_empty() {
                        fm_trim.to_string()
                    } else {
                        format!("{sz_trim} {fm_trim}")
                    };
                    (String::new(), meta)
                };
                if v.is_vertical {
                    writeln!(svg, r##"      <g transform="rotate(90 {cx:.1} {cy:.1})">"##).ok();
                }
                writeln!(
                    svg,
                    r##"      <polygon points="{x1:.1},{y1:.1} {cx:.1},{cy:.1} {x1:.1},{y2:.1}" fill="#D6DADF" stroke="#252B31" stroke-width="2.8"/>
      <polygon points="{x2:.1},{y1:.1} {cx:.1},{cy:.1} {x2:.1},{y2:.1}" fill="#D6DADF" stroke="#252B31" stroke-width="2.8"/>"##,
                    x1 = cx - 24.0,
                    x2 = cx + 24.0,
                    y1 = cy - 16.0,
                    y2 = cy + 16.0,
                    cx = cx,
                    cy = cy,
                )
                .ok();
                if v.is_vertical {
                    writeln!(svg, "      </g>").ok();
                }
                writeln!(
                    svg,
                    r##"      <line x1="{cx:.1}" y1="{cy:.1}" x2="{cx:.1}" y2="{dy:.1}" stroke="#252B31" stroke-width="3"/>
      <path d="M {dx1:.1},{dy:.1} A 24,24 0 0 1 {dx2:.1},{dy:.1} Z" fill="#D6DADF" stroke="#252B31" stroke-width="2.8"/>"##,
                    cx = cx,
                    cy = cy,
                    dx1 = cx - 24.0,
                    dx2 = cx + 24.0,
                    dy = cy - 36.0,
                )
                .ok();
                if !dome_txt.is_empty() {
                    writeln!(
                        svg,
                        r##"      <text x="{cx:.1}" y="{ft:.1}" text-anchor="middle" font-family="{font}" font-size="14" font-weight="700" fill="#252B31">{fm}</text>"##,
                        cx = cx,
                        ft = cy - 44.0,
                        font = FONT_STACK,
                        fm = esc(&dome_txt),
                    )
                    .ok();
                }
                if !meta_lbl.is_empty() {
                    writeln!(
                        svg,
                        r##"      <text x="{cx:.1}" y="{my:.1}" text-anchor="middle" font-family="{font}" font-size="12.5" font-weight="600" fill="#434B54">{meta}</text>"##,
                        cx = cx,
                        my = cy - 68.0,
                        font = FONT_STACK,
                        meta = esc(&meta_lbl),
                    )
                    .ok();
                }

                if let Some(chip) = v.chip_rect {
                    // Empty PI Vision Valve Position numeric box + external '%' unit right of box
                    let box_w = (chip.w - 18.0).max(48.0);
                    writeln!(
                        svg,
                        r##"      <rect x="{x:.1}" y="{y:.1}" width="{bw:.1}" height="{h:.1}" rx="2" fill="#F2F4F6" stroke="#9AA2AA" stroke-width="1.5" data-pi-vision-slot="{slot}"/>
      <text x="{ux:.1}" y="{uy:.1}" font-family="{font}" font-size="13" font-weight="700" fill="#3A424A">%</text>"##,
                        x = chip.x,
                        y = chip.y,
                        bw = box_w,
                        h = chip.h,
                        slot = esc(&v.node.tag),
                        ux = chip.x + box_w + 4.0,
                        uy = chip.y + 18.0,
                        font = FONT_STACK,
                    )
                    .ok();
                    push_overlay(
                        &mut overlays,
                        &v.node.tag,
                        OverlayKind::ValvePositionChip,
                        chip.x,
                        chip.y,
                        box_w,
                        chip.h,
                        "%",
                        &[],
                        None,
                        v_safety.clone(),
                    );
                }
            }
            ValveKind::PressureSafetyAngle { .. } => {
                writeln!(
                    svg,
                    r##"      <polygon points="{cx:.1},{cy:.1} {bx1:.1},{by2:.1} {bx2:.1},{by2:.1}" fill="#D6DADF" stroke="#252B31" stroke-width="2.8"/>
      <polygon points="{cx:.1},{cy:.1} {ox:.1},{oy1:.1} {ox:.1},{oy2:.1}" fill="#D6DADF" stroke="#252B31" stroke-width="2.8"/>
      <polyline points="{cx:.1},{cy:.1} {cx:.1},{s1:.1} {sl:.1},{s2:.1} {sr:.1},{s3:.1} {sl:.1},{s4:.1} {sr:.1},{s5:.1} {cx:.1},{s6:.1}" fill="none" stroke="#252B31" stroke-width="2.5"/>
      <line x1="{sl:.1}" y1="{s6:.1}" x2="{sr:.1}" y2="{s6:.1}" stroke="#252B31" stroke-width="3"/>"##,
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
                )
                .ok();
                if let Some(sp_line) = v.node.kind.psv_display_caption() {
                    writeln!(
                        svg,
                        r##"      <text x="{lx:.1}" y="{sy:.1}" text-anchor="{la}" font-family="{font}" font-size="14" font-weight="600" fill="#3A424A">{sp}</text>"##,
                        lx = v.label_x,
                        sy = v.label_y + PSV_CAPTION_DY,
                        la = esc(&v.label_anchor),
                        font = FONT_STACK,
                        sp = esc(&sp_line),
                    )
                    .ok();
                }
            }
            ValveKind::SolenoidThreeWay { fail_mode, size } => {
                let fm_trim = fail_mode.trim();
                let sz_trim = size.trim();
                let meta_lbl = match (!sz_trim.is_empty(), !fm_trim.is_empty()) {
                    (true, true) => format!("{sz_trim} {fm_trim}"),
                    (true, false) => sz_trim.to_string(),
                    (false, true) => fm_trim.to_string(),
                    (false, false) => String::new(),
                };
                // 3-way valve body (left/right horizontal cones + bottom 3rd port cone) + solenoid actuator 'S'
                if v.is_vertical {
                    writeln!(svg, r##"      <g transform="rotate(90 {cx:.1} {cy:.1})">"##).ok();
                }
                writeln!(
                    svg,
                    r##"      <polygon points="{x1:.1},{y1:.1} {cx:.1},{cy:.1} {x1:.1},{y2:.1}" fill="#D6DADF" stroke="#252B31" stroke-width="2.8"/>
      <polygon points="{x2:.1},{y1:.1} {cx:.1},{cy:.1} {x2:.1},{y2:.1}" fill="#D6DADF" stroke="#252B31" stroke-width="2.8"/>
      <polygon points="{bx1:.1},{by2:.1} {cx:.1},{cy:.1} {bx2:.1},{by2:.1}" fill="#B8C0C8" stroke="#252B31" stroke-width="2.5"/>"##,
                    x1 = cx - 24.0,
                    x2 = cx + 24.0,
                    y1 = cy - 16.0,
                    y2 = cy + 16.0,
                    bx1 = cx - 13.0,
                    bx2 = cx + 13.0,
                    by2 = cy + 20.0,
                    cx = cx,
                    cy = cy,
                )
                .ok();
                if v.is_vertical {
                    writeln!(svg, "      </g>").ok();
                }
                writeln!(
                    svg,
                    r##"      <line x1="{cx:.1}" y1="{cy:.1}" x2="{cx:.1}" y2="{ay2:.1}" stroke="#252B31" stroke-width="3"/>
      <rect x="{ax:.1}" y="{ay:.1}" width="44" height="32" rx="2" fill="#D6DADF" stroke="#252B31" stroke-width="2.8"/>
      <text x="{cx:.1}" y="{ft:.1}" text-anchor="middle" font-family="{font}" font-size="16" font-weight="700" fill="#252B31">S</text>"##,
                    cx = cx,
                    cy = cy,
                    ax = cx - 22.0,
                    ay = cy - 66.0,
                    ay2 = cy - 34.0,
                    ft = cy - 44.0,
                    font = FONT_STACK,
                )
                .ok();
                if !meta_lbl.is_empty() {
                    writeln!(
                        svg,
                        r##"      <text x="{cx:.1}" y="{my:.1}" text-anchor="middle" font-family="{font}" font-size="12.5" font-weight="600" fill="#434B54">{meta}</text>"##,
                        cx = cx,
                        my = cy - 74.0,
                        font = FONT_STACK,
                        meta = esc(&meta_lbl),
                    )
                    .ok();
                }
                if let Some(chip) = v.chip_rect {
                    writeln!(
                        svg,
                        r##"      <rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{h:.1}" rx="2" fill="#F2F4F6" stroke="#9AA2AA" stroke-width="1.5" data-pi-vision-slot="{slot}"/>"##,
                        x = chip.x,
                        y = chip.y,
                        w = chip.w,
                        h = chip.h,
                        slot = esc(&v.node.tag),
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
                        None,
                        v_safety.clone(),
                    );
                }
            }
            ValveKind::RuptureDisc { .. } => {
                // ISA Rupture Disc symbol: twin flange plates with arched diaphragm chevron inside housing
                writeln!(
                    svg,
                    r##"      <rect x="{rx:.1}" y="{ry:.1}" width="32" height="36" fill="#D6DADF" stroke="#252B31" stroke-width="2.6"/>
      <line x1="{rx:.1}" y1="{f1:.1}" x2="{rx2:.1}" y2="{f1:.1}" stroke="#252B31" stroke-width="2.6"/>
      <line x1="{rx:.1}" y1="{f2:.1}" x2="{rx2:.1}" y2="{f2:.1}" stroke="#252B31" stroke-width="2.6"/>
      <polyline points="{d1:.1},{cy:.1} {cx:.1},{dt:.1} {d2:.1},{cy:.1}" fill="none" stroke="#252B31" stroke-width="2.6"/>"##,
                    rx = cx - 16.0,
                    rx2 = cx + 16.0,
                    ry = cy - 18.0,
                    f1 = cy - 12.0,
                    f2 = cy + 12.0,
                    d1 = cx - 14.0,
                    d2 = cx + 14.0,
                    cx = cx,
                    cy = cy,
                    dt = cy - 9.0,
                )
                .ok();
                if let Some(bp) = v.node.kind.rupture_disc_display_caption() {
                    writeln!(
                        svg,
                        r##"      <text x="{cx:.1}" y="{my:.1}" text-anchor="middle" font-family="{font}" font-size="12.5" font-weight="600" fill="#434B54">{bp}</text>"##,
                        cx = cx,
                        my = cy - 26.0,
                        font = FONT_STACK,
                        bp = esc(&bp),
                    )
                    .ok();
                }
            }
        }

        // Confirmed ESD/PSD/FGS badge on safety valves (NEVER rendered for unconfirmed suggestions)
        if let (Some(badge), Some(br)) = (v_safety.confirmed_badge_text(), v.safety_badge_rect) {
            write_safety_badge(&mut svg, br.x, br.y, br.w, br.h, 11.5, &badge, &v_safety);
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

        // Normal state label (NC / LO / LC)
        if let Some((sx, sy, _)) = &v.state_label_pos {
            if let Some(st) = &v.node.normal_state {
                let st_anchor = if v.is_vertical {
                    if *sx >= v.cx {
                        "start"
                    } else {
                        "end"
                    }
                } else {
                    "middle"
                };
                writeln!(
                    svg,
                    r##"      <text x="{sx:.1}" y="{sy:.1}" text-anchor="{sa}" font-family="{font}" font-size="15" font-weight="700" fill="#434B54">{st}</text>"##,
                    sx = sx,
                    sy = sy,
                    sa = st_anchor,
                    font = FONT_STACK,
                    st = esc(st),
                )
                .ok();
            }
        }

        // Spec break dashed bar centered at sb.x + elevated spec text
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

    // Flow Elements & Inline Analyzers (Orifice Plate, ISA Venturi Tube, Conductivity Cell)
    for fe in &plan.flow_elements {
        let fe_gid = unique_svg_id(format!("fe-{}", sanitize_id(&fe.node.tag)), &mut used_ids);
        let el_up = fe.node.element_type.to_ascii_uppercase();
        if el_up.contains("CONDUCTIVITY") {
            // ISA Inline Conductivity Cell: metallic sample chamber + dual parallel electrodes
            writeln!(
                svg,
                r##"    <g id="{gid}" data-element-type="conductivity-cell">
      <rect x="{bx:.1}" y="{by:.1}" width="72" height="28" rx="3" fill="#D6DADF" stroke="#252B31" stroke-width="2.6"/>
      <line x1="{e1x:.1}" y1="{ey1:.1}" x2="{e1x:.1}" y2="{ey2:.1}" stroke="#252B31" stroke-width="2.6"/>
      <line x1="{e2x:.1}" y1="{ey1:.1}" x2="{e2x:.1}" y2="{ey2:.1}" stroke="#252B31" stroke-width="2.6"/>
      <line x1="{e1x:.1}" y1="{ey1:.1}" x2="{e2x:.1}" y2="{ey1:.1}" stroke="#434B54" stroke-width="1.8" stroke-dasharray="3,2"/>
      <text x="{cx:.1}" y="{ty:.1}" text-anchor="middle" font-family="{font}" font-size="16" font-weight="700" fill="#1F252B">{tag}</text>
    </g>"##,
                gid = esc(&fe_gid),
                bx = fe.cx - 36.0,
                by = fe.cy - 14.0,
                e1x = fe.cx - 12.0,
                e2x = fe.cx + 12.0,
                ey1 = fe.cy - 9.0,
                ey2 = fe.cy + 9.0,
                cx = fe.cx,
                ty = fe.cy + 36.0,
                font = FONT_STACK,
                tag = esc(&fe.node.tag),
            )
            .ok();
        } else if el_up.contains("VENTURI") {
            // ISA Venturi Tube: converging-throat-diverging curved profile around process pipe
            writeln!(
                svg,
                r##"    <g id="{gid}" data-element-type="venturi">
      <rect x="{bx:.1}" y="{by:.1}" width="52" height="28" fill="#C0C0C0" stroke="none"/>
      <path d="M {x0:.1},{yt:.1} Q {cx:.1},{yt_in:.1} {x1:.1},{yt:.1}" fill="none" stroke="#252B31" stroke-width="3"/>
      <path d="M {x0:.1},{yb:.1} Q {cx:.1},{yb_in:.1} {x1:.1},{yb:.1}" fill="none" stroke="#252B31" stroke-width="3"/>
      <line x1="{x0:.1}" y1="{yt:.1}" x2="{x0:.1}" y2="{yb:.1}" stroke="#252B31" stroke-width="2.4"/>
      <line x1="{x1:.1}" y1="{yt:.1}" x2="{x1:.1}" y2="{yb:.1}" stroke="#252B31" stroke-width="2.4"/>
      <text x="{cx:.1}" y="{ty:.1}" text-anchor="middle" font-family="{font}" font-size="18" font-weight="700" fill="#1F252B">{tag}</text>
    </g>"##,
                gid = esc(&fe_gid),
                bx = fe.cx - 26.0,
                by = fe.cy - 14.0,
                x0 = fe.cx - 26.0,
                x1 = fe.cx + 26.0,
                yt = fe.cy - 15.0,
                yb = fe.cy + 15.0,
                yt_in = fe.cy - 3.0,
                yb_in = fe.cy + 3.0,
                cx = fe.cx,
                ty = fe.cy + 40.0,
                font = FONT_STACK,
                tag = esc(&fe.node.tag),
            )
            .ok();
        } else {
            writeln!(
                svg,
                r##"    <g id="{gid}" data-element-type="orifice">
      <line x1="{x1:.1}" y1="{y1:.1}" x2="{x1:.1}" y2="{y2:.1}" stroke="#252B31" stroke-width="3"/>
      <line x1="{x2:.1}" y1="{y1:.1}" x2="{x2:.1}" y2="{y2:.1}" stroke="#252B31" stroke-width="3"/>
      <circle cx="{cx:.1}" cy="{cy:.1}" r="14" fill="#D6DADF" stroke="#252B31" stroke-width="2.5"/>
      <text x="{cx:.1}" y="{ty:.1}" text-anchor="middle" font-family="{font}" font-size="18" font-weight="700" fill="#1F252B">{tag}</text>
    </g>"##,
                gid = esc(&fe_gid),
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
    }
    writeln!(svg, "  </g>").ok();

    // 7. layer-instruments (Experion data_box with ALWAYS EMPTY #F2F4F6 PV box + circular Local Gauges like PG/TG/LG)
    writeln!(svg, r##"  <g id="layer-instruments">"##).ok();
    for inst in &plan.instruments {
        let inst_gid = unique_svg_id(
            format!("inst-{}", sanitize_id(&inst.node.tag)),
            &mut used_ids,
        );
        let eff_safety = inst.node.effective_safety();
        let attach_attr = if inst.node.attached_to == AttachmentRef::Unassigned {
            r#" data-attachment="unassigned""#
        } else {
            ""
        };
        if inst.node.is_local_gauge {
            // ISA Local Field Gauge (e.g. PG-104, TG-102, LG-101)
            // Stage 3 sets rect.y = gy - 42.0 so tag at gy - 26.0 is strictly inside rect!
            let gx = inst.rect.cx();
            let gy = inst.rect.min_y() + 42.0;
            let (_, isa_letters, _) = crate::ir::extract_isa_parts(&inst.node.tag);
            let gauge_code = if isa_letters.is_empty() {
                "PG"
            } else {
                isa_letters.as_str()
            };
            writeln!(
                svg,
                r##"    <g id="{gid}"{attach_attr}>"##,
                gid = esc(&inst_gid),
                attach_attr = attach_attr,
            )
            .ok();
            // Only draw a process impulse stem if a real hydraulic tap exists (never for Unassigned gauges!)
            if let Some(&(_, tap_y)) = inst.tap_points.first() {
                writeln!(
                    svg,
                    r##"      <line x1="{gx:.1}" y1="{gyb:.1}" x2="{gx:.1}" y2="{ty:.1}" stroke="#252B31" stroke-width="2.6"/>"##,
                    gx = gx,
                    gyb = gy + 20.0,
                    ty = tap_y,
                )
                .ok();
            }
            writeln!(
                svg,
                r##"      <circle cx="{gx:.1}" cy="{gy:.1}" r="20" fill="#E8EAEC" stroke="#252B31" stroke-width="2.6"/>
      <text x="{gx:.1}" y="{gty:.1}" text-anchor="middle" font-family="{font}" font-size="14" font-weight="700" fill="#1F252B">{gcode}</text>
      <text x="{gx:.1}" y="{ly:.1}" text-anchor="middle" font-family="{font}" font-size="14" font-weight="700" fill="#252B31">{tag}</text>
    </g>"##,
                gx = gx,
                gy = gy,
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
        let is_compact = r.h < 115.0 || r.w < 200.0;
        let tag_bar_h = if is_compact {
            (r.h * 0.26).clamp(21.0, 28.0)
        } else {
            30.0
        };
        let footer_h = if is_compact {
            (r.h * 0.23).clamp(18.0, 24.0)
        } else {
            28.0
        };
        let val_pad = if is_compact { 5.0 } else { 10.0 };
        let badge_lbl = eff_safety.confirmed_badge_text();
        let has_badge = badge_lbl.is_some();
        let tag_bar_fill = safety_header_fill(&eff_safety);
        let val_x = r.x + if is_compact { 8.0 } else { 10.0 };
        let val_y = r.y + tag_bar_h + val_pad;
        let unit_col_w = if is_compact {
            (r.w * 0.34).clamp(48.0, 68.0)
        } else {
            78.0
        };
        let val_w = (r.w - unit_col_w).max(58.0);
        let val_h = if is_compact {
            (r.h - tag_bar_h - footer_h - val_pad * 2.0).max(24.0)
        } else {
            44.0
        };
        let has_structured_alarms = inst
            .node
            .alarm_limits
            .as_ref()
            .is_some_and(StructuredAlarmLimits::has_any);
        let has_any_alarms = has_structured_alarms || !inst.node.alarms.is_empty();
        let tx_owned =
            format_card_transmitter_label(&inst.node.tag, inst.node.transmitter_tag.as_deref());
        let tx_raw = tx_owned.as_str();

        // Auto-fit and safely truncate tag so long area-prefixed tags never collide with confirmed safety badge
        let badge_w = badge_lbl
            .as_deref()
            .map(|b| safety_badge_width(b, is_compact))
            .unwrap_or(0.0);
        let tag_avail_w = if has_badge {
            (r.w - badge_w - 20.0).max(40.0)
        } else {
            (r.w - 16.0).max(40.0)
        };
        let tag_fs = fit_font_size(
            &inst.node.tag,
            if is_compact { 14.5 } else { 17.0 },
            9.5,
            tag_avail_w,
            true,
        );
        let tag_txt = truncate_to_width(&inst.node.tag, tag_fs, tag_avail_w, true);

        // Auto-fit and safely truncate unit string to stay cleanly to the right of the #F2F4F6 PV box
        let unit_avail_w = (r.max_x() - (val_x + val_w) - 12.0).max(34.0);
        let unit_fs = fit_font_size(
            &inst.node.unit,
            if is_compact { 13.5 } else { 16.5 },
            9.0,
            unit_avail_w,
            false,
        );
        let unit_txt = truncate_to_width(&inst.node.unit, unit_fs, unit_avail_w, false);

        // Auto-fit bottom bar (alarms left + transmitter code right) with guaranteed separation
        let tx_max_w = if !has_any_alarms {
            r.w - 18.0
        } else {
            (r.w * 0.34).max(46.0)
        };
        let tx_fs = fit_font_size(
            tx_raw,
            if is_compact { 11.5 } else { 13.5 },
            8.5,
            tx_max_w,
            true,
        );
        let tx_txt = truncate_to_width(tx_raw, tx_fs, tx_max_w, true);
        let tx_w = if tx_txt.is_empty() {
            0.0
        } else {
            estimate_text_width(&tx_txt, tx_fs, true) + 8.0
        };
        let alarms_avail_w = (r.w - 18.0 - tx_w).max(42.0);
        // Prefer full ISA-prefixed alarm setpoints (`PALL:1.5/PAL:3/PAH:12/PAHH:15`); automatically
        // fall back to compact level setpoints (`LL:1.5/L:3/H:12/HH:15`) if wider than footer width
        // so all numeric LL/L/H/HH limits remain readable without clipping.
        let alarms_str = if let Some(ref limits) = inst.node.alarm_limits {
            if limits.has_any() {
                let full = limits.format_display_line(&inst.node.tag);
                if estimate_text_width(&full, 8.5, false) <= alarms_avail_w {
                    full
                } else {
                    limits.format_compact_line()
                }
            } else {
                inst.node.alarms.join("/")
            }
        } else {
            inst.node.alarms.join("/")
        };
        let alarms_fs = fit_font_size(
            &alarms_str,
            if is_compact { 11.5 } else { 13.5 },
            8.0,
            alarms_avail_w,
            false,
        );
        let alarms_txt = truncate_to_width(&alarms_str, alarms_fs, alarms_avail_w, false);

        let alarm_limits_attr = inst
            .node
            .alarm_limits
            .as_ref()
            .filter(|l| l.has_any())
            .map(|l| format!(r#" data-alarm-limits="{}""#, esc(&l.format_data_attr())))
            .unwrap_or_default();
        let safety_status = format!("{:?}", eff_safety.confirmation).to_ascii_lowercase();
        let tag_baseline_y = if is_compact {
            r.y + tag_bar_h * 0.72
        } else {
            r.y + 21.0
        };
        writeln!(
            svg,
            r##"    <g id="{gid}" data-safety-status="{sstat}"{attach_attr}{alarm_attr}>
      <rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{h:.1}" rx="3" fill="#E8EAEC" stroke="#6E767E" stroke-width="2"/>
      <rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{th:.1}" rx="3" fill="{bar}"/>
      <text x="{tx:.1}" y="{ty:.1}" font-family="{font}" font-size="{tfs:.1}" font-weight="700" fill="#F2F4F6">{tag}</text>"##,
            gid = esc(&inst_gid),
            sstat = esc(&safety_status),
            attach_attr = attach_attr,
            alarm_attr = alarm_limits_attr,
            tag = esc(&tag_txt),
            x = r.x,
            y = r.y,
            w = r.w,
            h = r.h,
            th = tag_bar_h,
            bar = tag_bar_fill,
            tx = r.x + 8.0,
            ty = tag_baseline_y,
            tfs = tag_fs,
            font = FONT_STACK,
        )
        .ok();

        if let Some(badge) = badge_lbl.as_deref() {
            let badge_h = if is_compact {
                (tag_bar_h - 6.0).max(15.0)
            } else {
                20.0
            };
            let badge_y = r.y + (tag_bar_h - badge_h) * 0.5;
            let badge_fs = if is_compact { 10.5 } else { 12.5 };
            write_safety_badge(
                &mut svg,
                r.max_x() - badge_w - 5.0,
                badge_y,
                badge_w,
                badge_h,
                badge_fs,
                badge,
                &eff_safety,
            );
        }

        // PI Vision Live Value Placeholder — ALWAYS EMPTY (#F2F4F6, #9AA2AA 1.5px border)
        let unit_baseline_y = if is_compact {
            val_y + val_h * 0.66
        } else {
            val_y + 28.0
        };
        let footer_line_y = r.max_y() - footer_h;
        let footer_text_y = if is_compact {
            r.max_y() - footer_h * 0.28
        } else {
            r.max_y() - 10.0
        };
        writeln!(
            svg,
            r##"      <rect x="{vx:.1}" y="{vy:.1}" width="{vw:.1}" height="{vh:.1}" rx="2" fill="#F2F4F6" stroke="#9AA2AA" stroke-width="1.5" data-pi-vision-slot="{slot}"/>
      <text x="{ux:.1}" y="{uy:.1}" text-anchor="end" font-family="{font}" font-size="{ufs:.1}" font-weight="600" fill="#3A424A">{unit}</text>
      <line x1="{lx1:.1}" y1="{ly:.1}" x2="{lx2:.1}" y2="{ly:.1}" stroke="#C6CCD1" stroke-width="1"/>
      <text x="{ax:.1}" y="{ay:.1}" font-family="{font}" font-size="{afs:.1}" font-weight="600" fill="#434B54">{alarms}</text>
      <text x="{rx:.1}" y="{ay:.1}" text-anchor="end" font-family="{font}" font-size="{txfs:.1}" font-weight="700" fill="#434B54">{tx}</text>
    </g>"##,
            vx = val_x,
            vy = val_y,
            vw = val_w,
            vh = val_h,
            slot = esc(&inst.node.tag),
            ux = r.max_x() - if is_compact { 8.0 } else { 10.0 },
            uy = unit_baseline_y,
            ufs = unit_fs,
            afs = alarms_fs,
            txfs = tx_fs,
            font = FONT_STACK,
            unit = esc(&unit_txt),
            lx1 = r.x + 8.0,
            lx2 = r.max_x() - 8.0,
            ly = footer_line_y,
            ax = r.x + 9.0,
            rx = r.max_x() - 9.0,
            ay = footer_text_y,
            alarms = esc(&alarms_txt),
            tx = esc(&tx_txt),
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
            inst.node.alarm_limits.clone(),
            eff_safety,
        );
    }
    writeln!(svg, "  </g>").ok();

    // 8. layer-connectors (Chamfered Experion nav-btn off-page connectors with dynamic bottom-right sheet badge)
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
            PipeClass::Utility => "#4B6175",
            PipeClass::Sample => "#53606B",
        };
        let raw_conn_id = format!(
            "conn-{}-{}",
            sanitize_id(&conn.node.sheet_ref),
            sanitize_id(&conn.node.line_number)
        );
        let conn_gid = unique_svg_id(raw_conn_id, &mut used_ids);
        let has_sheet = !conn.node.sheet_ref.trim().is_empty() && b.w > 1.0;
        let has_line = !conn.node.line_number.trim().is_empty();
        let title_y = if has_line { r.y + 30.0 } else { r.cy() + 6.0 };
        let title_max_w = (r.w - 42.0).max(110.0);
        let title_fs = fit_font_size(&conn.display_title, 16.0, 11.5, title_max_w, true);
        let title_txt = truncate_to_width(&conn.display_title, title_fs, title_max_w, true);
        writeln!(
            svg,
            r##"    <g id="{gid}">
      <polygon points="{poly}" fill="url(#nav-btn)" stroke="#555F69" stroke-width="2.2"/>
      <rect x="{x:.1}" y="{y:.1}" width="8" height="{h:.1}" fill="{accent}"/>
      <text x="{tx:.1}" y="{ty1:.1}" font-family="{font}" font-size="{tfs:.1}" font-weight="700" fill="#1F252B">{title}</text>"##,
            gid = esc(&conn_gid),
            poly = poly,
            x = r.x,
            y = r.y,
            h = r.h,
            accent = accent,
            tx = r.x + 20.0,
            ty1 = title_y,
            tfs = title_fs,
            font = FONT_STACK,
            title = esc(&title_txt),
        )
        .ok();
        if has_line {
            let line_max_w = if has_sheet {
                (b.min_x() - (r.x + 20.0) - 10.0).max(96.0)
            } else {
                r.w - 46.0
            };
            let line_fs = fit_font_size(&conn.node.line_number, 14.0, 10.0, line_max_w, true);
            let line_txt = truncate_to_width(&conn.node.line_number, line_fs, line_max_w, true);
            writeln!(
                svg,
                r##"      <text x="{tx:.1}" y="{ty2:.1}" font-family="{font}" font-size="{lfs:.1}" font-weight="600" fill="#3A424A">{line}</text>"##,
                tx = r.x + 20.0,
                ty2 = r.y + 56.0,
                lfs = line_fs,
                font = FONT_STACK,
                line = esc(&line_txt),
            )
            .ok();
        }
        if has_sheet {
            let sh_txt = format!("SH {}", conn.node.sheet_ref.trim());
            let sh_fs = fit_font_size(&sh_txt, 14.0, 10.5, b.w - 8.0, true);
            writeln!(
                svg,
                r##"      <rect x="{bx:.1}" y="{by:.1}" width="{bw:.1}" height="{bh:.1}" rx="3" fill="#434E59"/>
      <text x="{btx:.1}" y="{bty:.1}" text-anchor="middle" font-family="{font}" font-size="{sfs:.1}" font-weight="700" fill="#F2F4F6">{sh}</text>"##,
                bx = b.x,
                by = b.y,
                bw = b.w,
                bh = b.h,
                btx = b.cx(),
                bty = b.y + 18.0,
                sfs = sh_fs,
                font = FONT_STACK,
                sh = esc(&sh_txt),
            )
            .ok();
        }
        writeln!(svg, "    </g>").ok();
    }
    writeln!(svg, "  </g>").ok();

    // 9. layer-header (DCS Header Bar y: 0..104, gradient #434E59 -> #2F3740, bottom line #22282E 3px)
    let m = &plan.model.metadata;
    let subtitle_parts: Vec<&str> = [m.project_name.trim(), m.equipment_rating.trim()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect();
    let header_subtitle = subtitle_parts.join(" · ");
    let right_sub = if m.revision.trim().is_empty() {
        "ISA-101 / EXPERION PKS 4K · AVEVA PI VISION STATIC BG".to_string()
    } else {
        format!(
            "REV {} · ISA-101 / EXPERION PKS 4K · PI VISION STATIC BG",
            m.revision.trim()
        )
    };
    let clean_hdr_title = crate::ir::clean_pid_display_title(&m.title);
    let display_hdr_title = if clean_hdr_title.is_empty() {
        m.title.as_str()
    } else {
        clean_hdr_title.as_str()
    };
    let mod_fs = fit_font_size(&m.module_code, 15.0, 11.0, 192.0, true);
    let ptag_fs = fit_font_size(&m.primary_tag, 18.0, 12.0, 192.0, true);
    let title_fs = fit_font_size(display_hdr_title, 38.0, 22.0, 2200.0, true);
    let ptag_y = if m.module_code.trim().is_empty() {
        58.0
    } else {
        72.0
    };

    writeln!(
        svg,
        r##"  <g id="layer-header">
    <rect x="0" y="0" width="{w}" height="{hh:.0}" fill="url(#hdr-grad)"/>
    <line x1="0" y1="{hh:.0}" x2="{w}" y2="{hh:.0}" stroke="#22282E" stroke-width="3"/>
    <rect x="40" y="20" width="210" height="64" rx="4" fill="#252B31" stroke="#6E767E" stroke-width="1.5"/>
    <text x="145" y="47" text-anchor="middle" font-family="{font}" font-size="{mfs:.1}" font-weight="700" fill="#B8BCC0">{module}</text>
    <text x="145" y="{py:.1}" text-anchor="middle" font-family="{font}" font-size="{pfs:.1}" font-weight="700" fill="#F2F4F6">{ptag}</text>
    <text x="1920" y="54" text-anchor="middle" font-family="{font}" font-size="{tfs:.1}" font-weight="700" fill="#F2F4F6" letter-spacing="1.2">{title}</text>
    <text x="1920" y="84" text-anchor="middle" font-family="{font}" font-size="16" font-weight="600" fill="#C6CCD1">{hsub}</text>
    <text x="3800" y="46" text-anchor="end" font-family="{font}" font-size="18" font-weight="700" fill="#F2F4F6">{doc}</text>
    <text x="3800" y="76" text-anchor="end" font-family="{font}" font-size="15" font-weight="600" fill="#C6CCD1">{rsub}</text>
  </g>
</svg>"##,
        w = CANVAS_W as u32,
        hh = HEADER_H,
        font = FONT_STACK,
        mfs = mod_fs,
        pfs = ptag_fs,
        py = ptag_y,
        tfs = title_fs,
        module = esc(&m.module_code),
        ptag = esc(&m.primary_tag),
        title = esc(display_hdr_title),
        hsub = esc(&header_subtitle),
        doc = esc(&m.doc_number),
        rsub = esc(&right_sub),
    )
    .ok();

    validate_svg_xml(&svg)?;

    let clean_manifest_title = crate::ir::clean_pid_display_title(&m.title);
    let overlay_manifest = OverlayManifest {
        doc_number: m.doc_number.clone(),
        revision: m.revision.clone(),
        title: if clean_manifest_title.is_empty() {
            m.title.clone()
        } else {
            clean_manifest_title
        },
        primary_tag: m.primary_tag.clone(),
        canvas_width: CANVAS_W as u32,
        canvas_height: CANVAS_H as u32,
        pi_vision_width: PNG_PIVISION_WIDTH,
        pi_vision_height: PNG_PIVISION_HEIGHT,
        pi_vision_scale: PI_VISION_SCALE,
        topology_confidence: plan.model.topology_confidence,
        topology_verification: plan.model.topology_verification.clone(),
        overlays,
    };

    Ok(SvgRenderOutput {
        svg,
        overlay_manifest,
    })
}

fn render_motor_if_present(
    svg: &mut String,
    r: crate::stage3_layout::Rect,
    motor_rect: Option<crate::stage3_layout::Rect>,
) {
    if let Some(mr) = motor_rect {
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
}

fn render_equipment_label(
    svg: &mut String,
    r: crate::stage3_layout::Rect,
    motor_rect: Option<crate::stage3_layout::Rect>,
    text_rect: crate::stage3_layout::Rect,
    tag: &str,
    subtitle: &str,
    is_primary: bool,
) {
    let label_cx = motor_rect
        .map(|m| (r.min_x() + m.max_x()) * 0.5)
        .unwrap_or_else(|| r.cx());
    let max_tag_w = if is_primary { 360.0 } else { 220.0 };
    let max_sub_w = if is_primary { 420.0 } else { 240.0 };
    let tag_fs = fit_font_size(
        tag,
        if is_primary { 28.0 } else { 20.0 },
        13.0,
        max_tag_w,
        true,
    );
    let tag_txt = truncate_to_width(tag, tag_fs, max_tag_w, true);
    let sub_fs = fit_font_size(
        subtitle,
        if is_primary { 15.0 } else { 14.0 },
        10.5,
        max_sub_w,
        false,
    );
    let sub_txt = truncate_to_width(subtitle, sub_fs, max_sub_w, false);
    let ty1 = text_rect.min_y() + if is_primary { 26.0 } else { 20.0 };
    let ty2 = text_rect.min_y() + if is_primary { 50.0 } else { 39.0 };
    writeln!(
        svg,
        r##"      <text x="{lcx:.1}" y="{ty1:.1}" text-anchor="middle" font-family="{font}" font-size="{tfs:.1}" font-weight="700" fill="#1F252B">{tag}</text>
      <text x="{lcx:.1}" y="{ty2:.1}" text-anchor="middle" font-family="{font}" font-size="{sfs:.1}" font-weight="600" fill="#3A424A">{sub}</text>"##,
        lcx = label_cx,
        ty1 = ty1,
        ty2 = ty2,
        tfs = tag_fs,
        sfs = sub_fs,
        font = FONT_STACK,
        tag = esc(&tag_txt),
        sub = esc(&sub_txt),
    )
    .ok();
}

/// Formats the optional transmitter/function label shown in the card footer without ever
/// duplicating the instrument's own tag or loop identifier (e.g., `TI-1161-05` inside
/// `TI-1161-05`, or `PI-1161-15` inside `PIT-1161-15`).
fn format_card_transmitter_label(tag: &str, transmitter_tag: Option<&str>) -> String {
    let Some(raw) = transmitter_tag.map(str::trim).filter(|s| !s.is_empty()) else {
        return String::new();
    };
    let tag_norm = crate::ir::normalize_tag_canonical(tag);
    let tx_norm = crate::ir::normalize_tag_canonical(raw);
    if tx_norm.is_empty() || tx_norm == tag_norm {
        return String::new();
    }
    let (_, tag_letters, tag_suffix) = crate::ir::extract_isa_parts(&tag_norm);
    let (_, tx_letters, tx_suffix) = crate::ir::extract_isa_parts(&tx_norm);
    if !tx_suffix.is_empty() && !tag_suffix.is_empty() && tx_suffix == tag_suffix {
        if tx_letters.is_empty()
            || tx_letters == tag_letters
            || tag_letters == format!("{tx_letters}T")
        {
            return String::new();
        }
        if tx_letters.len() <= 5 {
            return tx_letters;
        }
    }
    if tx_suffix.is_empty() && tx_letters == tag_letters {
        return String::new();
    }
    raw.to_string()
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
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c if c.is_control() && !matches!(c, '\t' | '\n' | '\r') => {}
            c => out.push(c),
        }
    }
    out
}
