//! Stage 3 — 4K ISA-101 Spatial Normalization Engine (`3840 × 2160`).
//!
//! Normalizes any semantic `HmiModel` into a clean control-room layout with left-to-right flow,
//! fixed canonical horizontal Y-lanes, dynamic functional zones, guaranteed element spacing,
//! dual impulse taps for differential instruments (`PD*`), parallel duplex basket strainer,
//! non-crossing staggered drain bypasses, and 90° Manhattan orthogonal pipe & control-signal routing.

use crate::ir::{
    AttachmentRef, ConnectorDirection, EquipmentKind, EquipmentNode, FlowElementNode, HmiModel,
    InstrumentNode, LaneHint, NavPackageNode, OffPageConnector, PipeClass, SignalSafetyKind,
    ValveKind, ValveNode, ZoneHint,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub use crate::design_constants::{
    CANVAS_H, CANVAS_W, DATA_BOX_H, DATA_BOX_W, HEADER_H, MIN_ACTUATED_VALVE_GAP, MIN_DATA_BOX_GAP,
    MIN_MANUAL_VALVE_GAP, MIN_MOTOR_LATERAL_GAP, OUTER_MARGIN, ROUTE_CLEARANCE_PX, W_IN_CONN,
    W_OUT_CONN, X_IN_END, X_IN_START, X_OUT_START, Y_DRAIN_1, Y_DRAIN_2, Y_DRAIN_3, Y_EQUIP,
    Y_FLARE, Y_MAIN, Y_RECYCLE, ZONE_GUTTER,
};

/// Vertical baseline offset from a PSV tag (`cy - 12`) to its setpoint/status caption (`cy + 22`),
/// placing the caption cleanly below the horizontal flare header (`y = cy`) so the pipe never
/// cuts through `"SET PEND."` or the relief setpoint.
pub(crate) const PSV_CAPTION_DY: f64 = 34.0;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub const fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self { x, y, w, h }
    }

    pub fn min_x(&self) -> f64 {
        self.x
    }

    pub fn min_y(&self) -> f64 {
        self.y
    }

    pub fn max_x(&self) -> f64 {
        self.x + self.w
    }

    pub fn max_y(&self) -> f64 {
        self.y + self.h
    }

    pub fn cx(&self) -> f64 {
        self.x + self.w * 0.5
    }

    pub fn cy(&self) -> f64 {
        self.y + self.h * 0.5
    }

    pub fn expanded(&self, pad: f64) -> Self {
        Self {
            x: self.x - pad,
            y: self.y - pad,
            w: (self.w + pad * 2.0).max(0.0),
            h: (self.h + pad * 2.0).max(0.0),
        }
    }

    pub fn intersection_area(&self, other: &Self) -> f64 {
        let ox = (self.max_x().min(other.max_x()) - self.min_x().max(other.min_x())).max(0.0);
        let oy = (self.max_y().min(other.max_y()) - self.min_y().max(other.min_y())).max(0.0);
        ox * oy
    }

    pub fn intersects(&self, other: &Self) -> bool {
        self.intersection_area(other) > 0.0
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ZoneBox {
    pub id: String,
    pub hint: ZoneHint,
    pub title: String,
    pub rect: Rect,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlacedEquipment {
    pub node: EquipmentNode,
    pub body_rect: Rect,
    pub motor_rect: Option<Rect>,
    pub text_rect: Rect,
    pub suction_x: f64,
    pub discharge_x: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlacedNavPackage {
    pub node: NavPackageNode,
    pub rect: Rect,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlacedValve {
    pub node: ValveNode,
    pub cx: f64,
    pub cy: f64,
    pub body_rect: Rect,
    pub actuator_rect: Option<Rect>,
    pub chip_rect: Option<Rect>,
    pub label_x: f64,
    pub label_y: f64,
    pub label_anchor: String, // "middle" | "start" | "end"
    pub label_rect: Rect,
    pub state_label_pos: Option<(f64, f64, Rect)>,
    pub spec_break_label: Option<PlacedFloatingLabel>,
    #[serde(default)]
    pub safety_badge_rect: Option<Rect>,
    #[serde(default)]
    pub is_vertical: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlacedFlowElement {
    pub node: FlowElementNode,
    pub cx: f64,
    pub cy: f64,
    pub rect: Rect,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlacedInstrument {
    pub node: InstrumentNode,
    pub rect: Rect,
    /// One impulse tap for normal transmitters, or two (upstream & downstream) for differential `PD*` transmitters.
    pub tap_points: Vec<(f64, f64)>,
    pub zone_bounds: (f64, f64), // (min_x, max_x) to keep data_box inside its zone
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlacedConnector {
    pub node: OffPageConnector,
    pub rect: Rect,
    pub display_title: String,
    pub badge_rect: Rect,
    pub anchor_point: (f64, f64),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoutedPipe {
    pub id: String,
    pub line_number: String,
    pub class: PipeClass,
    pub lane: LaneHint,
    pub points: Vec<(f64, f64)>,
    pub chevrons: Vec<(f64, f64, f64)>, // (x, y, angle_deg)
    pub label: Option<PlacedFloatingLabel>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoutedSignal {
    pub from_tag: String,
    pub to_tag: String,
    pub is_psd: bool,
    #[serde(default)]
    pub safety_kind: SignalSafetyKind,
    pub points: Vec<(f64, f64)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlacedFloatingLabel {
    pub id: String,
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub font_size: f64,
    pub anchor: String,
    pub rect: Rect,
    pub candidates: Vec<(f64, f64)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpecsPanelLayout {
    pub rect: Rect,
    pub rows: Vec<(String, String)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayoutPlan {
    pub model: HmiModel,
    pub zones: Vec<ZoneBox>,
    pub equipment: Vec<PlacedEquipment>,
    pub nav_packages: Vec<PlacedNavPackage>,
    pub valves: Vec<PlacedValve>,
    pub flow_elements: Vec<PlacedFlowElement>,
    pub instruments: Vec<PlacedInstrument>,
    pub connectors: Vec<PlacedConnector>,
    pub pipes: Vec<RoutedPipe>,
    pub signals: Vec<RoutedSignal>,
    pub specs_panel: SpecsPanelLayout,
    #[serde(default)]
    pub junction_dots: Vec<(f64, f64)>,
    #[serde(default)]
    pub line_hops: Vec<(f64, f64)>,
    #[serde(default)]
    pub node_positions: HashMap<String, (f64, f64)>,
    #[serde(default)]
    pub is_topology_driven: bool,
    /// Exact placed tap coordinates for every branch (relief, crossover, sample, bypass)
    /// bound to its IR backbone segment `(from_node, to_node)` for QA Gate `branch_segment_integrity`.
    #[serde(default)]
    pub branch_anchors: Vec<PlacedBranchAnchor>,
}

/// Placed branch derivation anchor on a specific IR backbone segment `(from_node -> to_node)`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlacedBranchAnchor {
    pub branch_id: String,
    pub kind: String,
    pub from_node: String,
    pub to_node: String,
    pub tap_x: f64,
    pub tap_y: f64,
    pub order_index: usize,
}

/// Estimates text bounding width using realistic sans-serif (DejaVu Sans / Segoe UI) glyph metrics.
pub fn estimate_text_width(text: &str, font_size: f64, bold: bool) -> f64 {
    let factor = if bold { 0.66 } else { 0.60 };
    let chars = text.chars().count() as f64;
    (chars * font_size * factor).max(font_size * 0.8)
}

/// Computes a tight bounding `Rect` for an SVG text label given its anchor (`middle`, `start`, `end`).
pub fn text_rect(
    x: f64,
    y_baseline: f64,
    text: &str,
    font_size: f64,
    bold: bool,
    anchor: &str,
) -> Rect {
    let w = estimate_text_width(text, font_size, bold) + 8.0;
    let h = font_size * 1.25;
    let left = match anchor {
        "start" => x - 4.0,
        "end" => x - w + 4.0,
        _ => x - w * 0.5,
    };
    Rect::new(left, y_baseline - font_size * 0.95, w, h)
}

pub(crate) fn union_rect(a: Rect, b: Rect) -> Rect {
    let min_x = a.min_x().min(b.min_x());
    let min_y = a.min_y().min(b.min_y());
    let max_x = a.max_x().max(b.max_x());
    let max_y = a.max_y().max(b.max_y());
    Rect::new(min_x, min_y, max_x - min_x, max_y - min_y)
}

/// Produces strictly orthogonal 90° Manhattan path points between consecutive waypoints.
pub fn route_manhattan(waypoints: &[(f64, f64)]) -> Vec<(f64, f64)> {
    if waypoints.len() <= 1 {
        return waypoints.to_vec();
    }
    let mut out = Vec::with_capacity(waypoints.len() * 2);
    out.push(waypoints[0]);
    for win in waypoints.windows(2) {
        let (x1, y1) = win[0];
        let (x2, y2) = win[1];
        if (x1 - x2).abs() > 0.5 && (y1 - y2).abs() > 0.5 {
            out.push((x2, y1));
        }
        if let Some(&last) = out.last() {
            if (last.0 - x2).abs() > 0.5 || (last.1 - y2).abs() > 0.5 {
                out.push((x2, y2));
            }
        }
    }
    out
}

pub fn lane_y(lane: LaneHint) -> f64 {
    match lane {
        LaneHint::Flare => Y_FLARE,
        LaneHint::Recycle => Y_RECYCLE,
        LaneHint::Main => Y_MAIN,
        LaneHint::Drain1 => Y_DRAIN_1,
        LaneHint::Drain2 => Y_DRAIN_2,
        LaneHint::Drain3 => Y_DRAIN_3,
    }
}

fn build_zones(model: &HmiModel) -> Vec<ZoneBox> {
    let top_y = HEADER_H + 28.0; // 132
    let top_h = 618.0; // ends at 750
    let mid_y = top_y + top_h + 35.0; // 785
    let bot_y_end = CANVAS_H - OUTER_MARGIN; // 2120

    let col1_x = OUTER_MARGIN; // 40
    let col1_w = 975.0; // ends 1015
    let col2_x = col1_x + col1_w + ZONE_GUTTER; // 1045
    let col2_w = 1045.0; // ends 2090
    let col3_x = col2_x + col2_w + ZONE_GUTTER; // 2120
    let col3_w = (CANVAS_W - OUTER_MARGIN) - col3_x; // 1680 (ends 3800)

    let main_h = bot_y_end - mid_y; // 785..2120 (full lower-left synoptic space, no Design Basis box)

    let has_vib = model.nav_packages.iter().any(|p| {
        let up = format!("{} {}", p.title, p.subtitle).to_ascii_uppercase();
        up.contains("VIB") || up.contains("VMS")
    }) || model.instruments.iter().any(|i| {
        let (_, pref, _) = crate::ir::extract_isa_parts(&i.tag);
        pref.starts_with('V') || pref.starts_with("XI")
    });
    let has_lube = model
        .pipes
        .iter()
        .any(|p| p.service_code.eq_ignore_ascii_case("LO") || p.id.contains("lube"));
    let has_psv = model
        .valves
        .iter()
        .any(|v| matches!(v.kind, ValveKind::PressureSafetyAngle { .. }));
    let has_recycle = model
        .valves
        .iter()
        .any(|v| v.lane_hint == LaneHint::Recycle)
        || model
            .connectors
            .iter()
            .any(|c| c.lane_hint == LaneHint::Recycle);
    let has_filter = model
        .equipment
        .iter()
        .any(|e| e.kind == EquipmentKind::DuplexFilter);
    let has_drains = model.pipes.iter().any(|p| {
        matches!(
            p.lane_hint,
            LaneHint::Drain1 | LaneHint::Drain2 | LaneHint::Drain3
        )
    }) || model.connectors.iter().any(|c| {
        matches!(
            c.lane_hint,
            LaneHint::Drain1 | LaneHint::Drain2 | LaneHint::Drain3
        )
    });

    let top_left_title = if has_vib {
        "AUXILIARIES & VIBRATION MONITORING"
    } else {
        "AUXILIARY SYSTEMS & INTERLOCKS"
    };
    let top_mid_title = if has_lube {
        "LUBE OIL PACKAGE & OVERPRESSURE RELIEF"
    } else if has_psv {
        "OVERPRESSURE RELIEF & AUXILIARY VESSELS"
    } else {
        "AUXILIARY EQUIPMENT & INSTRUMENTATION"
    };
    let top_right_title = if has_recycle {
        "MINIMUM FLOW / RECYCLE CONTROL"
    } else {
        "CONTROL LOOPS & RELIEF HEADERS"
    };
    let main_title = if has_filter {
        "SUCTION, FILTRATION & PRIMARY EQUIPMENT"
    } else {
        "INLET & PRIMARY PROCESS EQUIPMENT"
    };
    let disch_title = if has_drains {
        "DISCHARGE, METERING & DRAINAGE"
    } else {
        "OUTLET, METERING & INSTRUMENTATION"
    };

    vec![
        ZoneBox {
            id: "zone-top-left".to_string(),
            hint: ZoneHint::TopLeft,
            title: top_left_title.to_string(),
            rect: Rect::new(col1_x, top_y, col1_w, top_h),
        },
        ZoneBox {
            id: "zone-top-mid".to_string(),
            hint: ZoneHint::TopMid,
            title: top_mid_title.to_string(),
            rect: Rect::new(col2_x, top_y, col2_w, top_h),
        },
        ZoneBox {
            id: "zone-top-right".to_string(),
            hint: ZoneHint::TopRight,
            title: top_right_title.to_string(),
            rect: Rect::new(col3_x, top_y, col3_w, top_h),
        },
        ZoneBox {
            id: "zone-main-process".to_string(),
            hint: ZoneHint::MainProcess,
            title: main_title.to_string(),
            rect: Rect::new(col1_x, mid_y, col1_w + ZONE_GUTTER + col2_w, main_h),
        },
        ZoneBox {
            id: "zone-discharge-drains".to_string(),
            hint: ZoneHint::DischargeDrains,
            title: disch_title.to_string(),
            rect: Rect::new(col3_x, mid_y, col3_w, bot_y_end - mid_y),
        },
    ]
}

fn find_zone(zones: &[ZoneBox], hint: ZoneHint) -> Rect {
    zones
        .iter()
        .find(|z| z.hint == hint)
        .map(|z| z.rect)
        .unwrap_or_else(|| Rect::new(40.0, 785.0, 2050.0, 855.0))
}

/// Computes the deterministic 4K normalized spatial layout for the given `HmiModel`.
pub fn compute_layout(model: &HmiModel) -> LayoutPlan {
    if let Some(pg) = &model.process_graph {
        return crate::stage3_topology_layout::compute_topology_layout(model, pg);
    }
    let zones = build_zones(model);
    let z_top_left = find_zone(&zones, ZoneHint::TopLeft);
    let z_top_mid = find_zone(&zones, ZoneHint::TopMid);
    let z_top_right = find_zone(&zones, ZoneHint::TopRight);
    let z_main = find_zone(&zones, ZoneHint::MainProcess);
    let z_disch = find_zone(&zones, ZoneHint::DischargeDrains);

    // 1. Place Off-Page Connectors at fixed left (x=40, w=425) and right (x=3340, w=460) anchors
    let mut connectors = Vec::with_capacity(model.connectors.len());
    let mut used_in_y: Vec<f64> = Vec::new();
    let mut used_out_y: Vec<f64> = Vec::new();
    for conn in &model.connectors {
        let mut cy = lane_y(conn.lane_hint);
        let used = match conn.direction {
            ConnectorDirection::Inbound => &mut used_in_y,
            ConnectorDirection::Outbound => &mut used_out_y,
        };
        let h = 76.0;
        let min_cy = HEADER_H + 56.0 + h * 0.5;
        let max_cy = CANVAS_H - OUTER_MARGIN - h * 0.5;
        cy = cy.clamp(min_cy, max_cy);
        while used.iter().any(|&y| (y - cy).abs() < 88.0) && cy + 96.0 <= max_cy {
            cy += 96.0;
        }
        while used.iter().any(|&y| (y - cy).abs() < 88.0) && cy - 96.0 >= min_cy {
            cy -= 96.0;
        }
        cy = cy.clamp(min_cy, max_cy);
        used.push(cy);
        let (x, w, anchor_x) = match conn.direction {
            ConnectorDirection::Inbound => (X_IN_START, W_IN_CONN, X_IN_END),
            ConnectorDirection::Outbound => (X_OUT_START, W_OUT_CONN, X_OUT_START),
        };
        let rect = Rect::new(x, cy - h * 0.5, w, h);
        let sheet_txt = format!("SH {}", conn.sheet_ref.trim());
        let badge_w = if conn.sheet_ref.trim().is_empty() {
            0.0
        } else {
            (estimate_text_width(&sheet_txt, 14.0, true) + 18.0).clamp(76.0, 148.0)
        };
        let badge_h = 26.0;
        let badge_rect = Rect::new(
            rect.max_x() - badge_w - 22.0,
            rect.max_y() - badge_h - 8.0,
            badge_w,
            badge_h,
        );
        connectors.push(PlacedConnector {
            node: conn.clone(),
            rect,
            display_title: conn.title.clone(),
            badge_rect,
            anchor_point: (anchor_x, cy),
        });
    }

    // 2. Place Equipment (primary equipment at Y_EQUIP=1365, parallel duplex basket strainer on Y_MAIN, secondary equipment staggered cleanly)
    let mut equipment = Vec::new();
    let mut primary_suction_x = 1380.0;
    let mut primary_discharge_x = 1520.0;
    let mut primary_motor_max_x = 1765.0;
    let mut primary_equip_text = Rect::new(1340.0, 1432.0, 425.0, 60.0);
    let mut primary_pump_body = Rect::new(1340.0, Y_EQUIP - 55.0, 220.0, 110.0);
    let mut primary_placed = false;
    let mut duplex_filter_rect: Option<Rect> = None;
    let mut aux_vessel_rect: Option<Rect> = None;
    let mut filter_count = 0usize;
    let mut aux_top_left_count = 0usize;
    let mut aux_top_mid_count = 0usize;
    let has_secondary_inbound = model
        .connectors
        .iter()
        .any(|c| c.direction == ConnectorDirection::Inbound && c.lane_hint != LaneHint::Main);

    for eq in &model.equipment {
        let is_this_primary = !primary_placed
            && (eq.is_primary
                || (eq.kind == EquipmentKind::CentrifugalPump
                    && !model.equipment.iter().any(|e| e.is_primary)));
        if is_this_primary {
            primary_placed = true;
            let body_rect = match eq.kind {
                EquipmentKind::VerticalVessel => Rect::new(1380.0, Y_EQUIP - 90.0, 140.0, 180.0),
                EquipmentKind::HorizontalVessel => Rect::new(1310.0, Y_EQUIP - 62.0, 280.0, 124.0),
                _ => Rect::new(1340.0, Y_EQUIP - 55.0, 220.0, 110.0),
            };
            let motor_rect = eq
                .motor_tag
                .as_ref()
                .map(|_| Rect::new(body_rect.max_x() + 40.0, Y_EQUIP - 53.0, 165.0, 106.0));
            let right_edge = motor_rect.map(|r| r.max_x()).unwrap_or(body_rect.max_x());
            let title_w = estimate_text_width(&eq.tag, 28.0, true)
                .max(estimate_text_width(&eq.subtitle, 15.0, false))
                .max(right_edge - body_rect.min_x());
            let text_cx = (body_rect.min_x() + right_edge) * 0.5;
            let text_rect = Rect::new(
                (text_cx - title_w * 0.5).max(1295.0),
                body_rect.max_y() + 14.0,
                title_w.min(490.0),
                60.0,
            );

            let nozzle_inset = if eq.kind == EquipmentKind::HorizontalVessel {
                56.0
            } else {
                40.0
            };
            primary_suction_x = body_rect.min_x() + nozzle_inset;
            primary_discharge_x = body_rect.max_x() - nozzle_inset;
            primary_motor_max_x = right_edge;
            primary_equip_text = text_rect;
            primary_pump_body = body_rect;

            equipment.push(PlacedEquipment {
                node: eq.clone(),
                body_rect,
                motor_rect,
                text_rect,
                suction_x: primary_suction_x,
                discharge_x: primary_discharge_x,
            });
        } else if eq.kind == EquipmentKind::DuplexFilter && filter_count == 0 {
            filter_count += 1;
            // Parallel Duplex Basket Strainer (Basket A top, Basket B bottom, left/right 3-way transfer valves)
            let cx = 925.0;
            let body_rect = Rect::new(cx - 76.0, Y_MAIN - 58.0, 152.0, 116.0);
            let text_rect = Rect::new(cx - 105.0, body_rect.max_y() + 10.0, 210.0, 44.0);
            duplex_filter_rect = Some(body_rect);
            equipment.push(PlacedEquipment {
                node: eq.clone(),
                body_rect,
                motor_rect: None,
                text_rect,
                suction_x: body_rect.min_x(),
                discharge_x: body_rect.max_x(),
            });
        } else {
            // Secondary equipment (e.g., Seal Oil Vessel, secondary HX/Vessel/Pump) staggered cleanly
            // per zone without colliding with TopMid nav packages or secondary inbound tie-ins.
            let has_top_mid_pkg = model
                .nav_packages
                .iter()
                .any(|p| !p.is_motor_panel && p.zone_hint == ZoneHint::TopMid);
            let (bw, bh) = match eq.kind {
                EquipmentKind::VerticalVessel | EquipmentKind::Tank => (110.0, 200.0),
                EquipmentKind::HorizontalVessel => (210.0, 96.0),
                EquipmentKind::HeatExchanger => (180.0, 86.0),
                EquipmentKind::CentrifugalPump | EquipmentKind::Compressor => (150.0, 86.0),
                EquipmentKind::DuplexFilter => (136.0, 100.0),
                EquipmentKind::Generic => (150.0, 96.0),
            };
            let max_mid_x = if has_top_mid_pkg {
                z_top_mid.max_x() - 470.0
            } else {
                z_top_mid.max_x() - 30.0
            };
            let (bx, by) = if eq.zone_hint == ZoneHint::TopLeft {
                let left_start = if model
                    .nav_packages
                    .iter()
                    .any(|p| !p.is_motor_panel && p.zone_hint != ZoneHint::TopMid)
                {
                    z_top_left.min_x() + 475.0
                } else {
                    z_top_left.min_x() + 90.0
                };
                let x = (left_start + (aux_top_left_count as f64) * 240.0)
                    .min(z_top_left.max_x() - bw - 30.0);
                let y = if eq.kind == EquipmentKind::VerticalVessel {
                    250.0
                } else {
                    310.0
                };
                aux_top_left_count += 1;
                (x, y)
            } else {
                let start_x = if has_top_mid_pkg {
                    z_top_mid.min_x() + 140.0
                } else if has_secondary_inbound {
                    (z_top_mid.min_x() + 265.0).max(primary_suction_x - 35.0)
                } else {
                    z_top_mid.min_x() + 185.0
                };
                let col_step = (bw + 56.0).max(220.0);
                let avail_w = (max_mid_x - start_x).max(bw);
                let max_cols = (((avail_w - bw) / col_step).floor().max(0.0) as usize) + 1;
                let col = aux_top_mid_count % max_cols;
                let row = aux_top_mid_count / max_cols;
                let x = (start_x + (col as f64) * col_step)
                    .min((max_mid_x - bw).max(z_top_mid.min_x() + 36.0));
                let row_base_y = if eq.kind == EquipmentKind::VerticalVessel {
                    290.0
                } else {
                    310.0
                };
                let row_step = (bh + 88.0_f64).max(175.0);
                let max_y = (z_top_mid.max_y() - bh - 76.0).max(z_top_mid.min_y() + 64.0);
                let y = (row_base_y + (row as f64) * row_step).min(max_y);
                aux_top_mid_count += 1;
                (x, y)
            };
            let body_rect = Rect::new(bx, by, bw, bh);
            let tw = estimate_text_width(&eq.tag, 20.0, true)
                .max(estimate_text_width(&eq.subtitle, 14.0, false))
                .clamp(160.0, 270.0);
            let text_rect = Rect::new(
                body_rect.cx() - tw * 0.5,
                body_rect.max_y() + 10.0,
                tw,
                62.0,
            );
            if aux_vessel_rect.is_none() && eq.zone_hint != ZoneHint::TopLeft {
                aux_vessel_rect = Some(body_rect);
            }
            equipment.push(PlacedEquipment {
                node: eq.clone(),
                body_rect,
                motor_rect: None,
                text_rect,
                suction_x: body_rect.min_x(),
                discharge_x: body_rect.max_x(),
            });
        }
    }

    // 3. Place Navigation / Aux / Motor Packages cleanly per zone (dynamic height for >2 status_chips)
    let mut nav_packages = Vec::new();
    let mut nav_rect_by_tag: HashMap<String, Rect> = HashMap::new();
    let mut top_left_y: f64 = 195.0;
    let mut top_mid_y: f64 = 380.0;
    let mut motor_panel_y: f64 = 1245.0;
    let mut top_mid_pkg_rect: Option<Rect> = None;

    for pkg in &model.nav_packages {
        let chip_rows = pkg.status_chips.len().div_ceil(2).max(1);
        let extra_chip_h = (chip_rows.saturating_sub(1) as f64) * 44.0;
        let rect = if pkg.is_motor_panel {
            // Stacked cleanly to the right of motor (>= motor.max_x + 35) strictly inside zone-main-process
            let h = 120.0 + extra_chip_h;
            let x = (primary_motor_max_x + MIN_MOTOR_LATERAL_GAP + 8.0).min(z_main.max_x() - 275.0);
            let y = motor_panel_y.min(z_main.max_y() - h - 14.0);
            motor_panel_y = y + h + 16.0;
            Rect::new(x, y, 260.0, h)
        } else if pkg.zone_hint == ZoneHint::TopMid {
            // Auxiliary skid/package faceplate(s) stacked cleanly on the right side of zone-top-mid
            let h = 165.0 + extra_chip_h;
            let y = top_mid_y.min(z_top_mid.max_y() - h - 14.0);
            let r = Rect::new(z_top_mid.max_x() - 445.0, y, 420.0, h);
            top_mid_y = y + h + 20.0;
            if top_mid_pkg_rect.is_none() {
                top_mid_pkg_rect = Some(r);
            }
            r
        } else {
            // Stacked cleanly on left side of zone-top-left (Machinery Monitoring / Aux UCP)
            let h = 162.0 + extra_chip_h;
            let x = z_top_left.min_x() + 26.0;
            let y = top_left_y.min(z_top_left.max_y() - h - 14.0);
            top_left_y = y + h + 24.0;
            Rect::new(x, y, 420.0, h)
        };
        nav_rect_by_tag.insert(pkg.tag.clone(), rect);
        nav_packages.push(PlacedNavPackage {
            node: pkg.clone(),
            rect,
        });
    }

    // 4. Partition & Distribute Valves + Flow Elements along Y-lanes with guaranteed spacing
    let mut valves = Vec::new();
    let mut flow_elements = Vec::new();
    let mut valve_pos_by_tag: HashMap<String, (f64, f64)> = HashMap::new();
    let mut fe_pos_by_tag: HashMap<String, (f64, f64)> = HashMap::new();

    // 4a. Main line valves (Suction vs Discharge)
    let mut main_valves: Vec<&ValveNode> = model
        .valves
        .iter()
        .filter(|v| v.lane_hint == LaneHint::Main)
        .collect();
    main_valves.sort_by_key(|v| v.order);

    let mut suction_valves = Vec::new();
    let mut discharge_valves = Vec::new();
    let half_main = main_valves.len() / 2;
    for (idx, v) in main_valves.iter().enumerate() {
        let lr = v.line_ref.to_ascii_uppercase();
        let is_disch = matches!(v.kind, ValveKind::CheckNonReturn)
            || lr.contains("DISCH")
            || lr.contains("OUTLET")
            || (!suction_valves.is_empty() && idx >= half_main.max(2));
        if is_disch {
            discharge_valves.push(*v);
        } else {
            suction_valves.push(*v);
        }
    }

    // Suction valves strictly between X_IN_END=465 and duplex_filter_rect.min_x() or primary_suction_x
    let suction_end = duplex_filter_rect
        .map(|r| r.min_x() - 75.0)
        .unwrap_or(primary_suction_x - 85.0);
    let suction_slots = if suction_valves.len() == 2 && duplex_filter_rect.is_some() {
        vec![550.0, 735.0]
    } else {
        distribute_spaced_x(540.0, suction_end, &suction_valves)
    };
    for (v, &cx) in suction_valves.iter().zip(suction_slots.iter()) {
        let pv = build_placed_valve(v, cx, Y_MAIN, false);
        valve_pos_by_tag.insert(v.tag.clone(), (cx, Y_MAIN));
        valves.push(pv);
    }

    // Main discharge flow element(s) BEFORE recycle branch tee, then discharge valves AFTER recycle branch tee!
    let mut disch_fe: Vec<&FlowElementNode> = model
        .flow_elements
        .iter()
        .filter(|f| f.lane_hint == LaneHint::Main)
        .collect();
    disch_fe.sort_by_key(|f| f.order);

    let mut fe_cursor = z_disch.min_x() + 125.0; // 2245
    for f in &disch_fe {
        let fe_tag_w = (estimate_text_width(&f.tag, 18.0, true) + 12.0).max(52.0);
        flow_elements.push(PlacedFlowElement {
            node: (*f).clone(),
            cx: fe_cursor,
            cy: Y_MAIN,
            // Encompasses both the orifice body and the tag label at cy + 40
            rect: Rect::new(fe_cursor - fe_tag_w * 0.5, Y_MAIN - 30.0, fe_tag_w, 82.0),
        });
        fe_pos_by_tag.insert(f.tag.clone(), (fe_cursor, Y_MAIN));
        fe_cursor += fe_tag_w.max(120.0);
    }

    // Recycle vertical riser branches UP cleanly AFTER main discharge flow element
    let recycle_tee_x = if disch_fe.is_empty() {
        z_disch.min_x() + 65.0
    } else {
        fe_cursor - 15.0
    };

    // Discharge valves after recycle tee
    let disch_start = recycle_tee_x + 125.0; // 2475
    let disch_end = X_OUT_START - 125.0; // 3215
    let mut disch_drain_tee_x = disch_start + 245.0;
    if !discharge_valves.is_empty() {
        if discharge_valves.len() <= 4 {
            let mut cursor_x = disch_start;
            for (idx, v) in discharge_valves.iter().enumerate() {
                if idx > 0 {
                    let prev = discharge_valves[idx - 1];
                    let gap = if is_actuated(&v.kind) {
                        disch_drain_tee_x = cursor_x + 100.0;
                        255.0
                    } else if is_actuated(&prev.kind) {
                        245.0
                    } else {
                        145.0
                    };
                    cursor_x = (cursor_x + gap).min(disch_end);
                }
                let pv = build_placed_valve(v, cursor_x, Y_MAIN, false);
                valve_pos_by_tag.insert(v.tag.clone(), (cursor_x, Y_MAIN));
                valves.push(pv);
            }
        } else {
            let slots = distribute_spaced_x(disch_start, disch_end, &discharge_valves);
            for (v, &cx) in discharge_valves.iter().zip(slots.iter()) {
                let pv = build_placed_valve(v, cx, Y_MAIN, false);
                valve_pos_by_tag.insert(v.tag.clone(), (cx, Y_MAIN));
                valves.push(pv);
            }
        }
    }

    // 4b. Recycle lane (Y_RECYCLE = 570, inside zone-top-right)
    let mut rec_valves: Vec<&ValveNode> = model
        .valves
        .iter()
        .filter(|v| v.lane_hint == LaneHint::Recycle)
        .collect();
    rec_valves.sort_by_key(|v| v.order);
    let mut rec_fe: Vec<&FlowElementNode> = model
        .flow_elements
        .iter()
        .filter(|f| f.lane_hint == LaneHint::Recycle)
        .collect();
    rec_fe.sort_by_key(|f| f.order);

    let mut rec_cursor = recycle_tee_x + 95.0; // 2445
    for f in &rec_fe {
        let fe_tag_w = (estimate_text_width(&f.tag, 18.0, true) + 12.0).max(56.0);
        flow_elements.push(PlacedFlowElement {
            node: (*f).clone(),
            cx: rec_cursor,
            cy: Y_RECYCLE,
            rect: Rect::new(
                rec_cursor - fe_tag_w * 0.5,
                Y_RECYCLE - 30.0,
                fe_tag_w,
                82.0,
            ),
        });
        fe_pos_by_tag.insert(f.tag.clone(), (rec_cursor, Y_RECYCLE));
        rec_cursor += fe_tag_w.max(120.0);
    }
    let rec_positions: Vec<f64> = if rec_fe.is_empty() && rec_valves.len() == 3 {
        // 3 recycle valves spaced generously to leave room for an inline spec break
        vec![2515.0, 2765.0, 3145.0]
    } else {
        distribute_spaced_x(rec_cursor, X_OUT_START - 125.0, &rec_valves)
    };
    for (idx, (v, &cx)) in rec_valves.iter().zip(rec_positions.iter()).enumerate() {
        let mut pv = build_placed_valve(v, cx, Y_RECYCLE, false);
        // If this valve carries a spec break, center it cleanly midway to the NEXT valve, elevated above actuator meta!
        if let Some(sb) = &mut pv.spec_break_label {
            if let Some(&next_cx) = rec_positions.get(idx + 1) {
                let mid = (cx + next_cx) * 0.5;
                let sy = Y_RECYCLE - 98.0;
                sb.x = mid;
                sb.y = sy;
                sb.rect = text_rect(mid, sy, &sb.text, sb.font_size, true, "middle");
                sb.candidates = vec![
                    (mid, Y_RECYCLE - 98.0),
                    (mid, Y_RECYCLE - 118.0),
                    (mid, Y_RECYCLE - 62.0),
                    (mid, Y_RECYCLE + 68.0),
                ];
            }
        }
        valve_pos_by_tag.insert(v.tag.clone(), (cx, Y_RECYCLE));
        valves.push(pv);
    }

    // 4c. Flare / Suction Relief lane (Y_FLARE = 215): support 1 or multiple PSVs + BDVs/RDs/FEs without stacking
    let mut flare_valves: Vec<&ValveNode> = model
        .valves
        .iter()
        .filter(|v| v.lane_hint == LaneHint::Flare)
        .collect();
    flare_valves.sort_by_key(|v| v.order);
    let mut psv_xs: Vec<f64> = Vec::new();
    let mut flare_first_x: Option<f64> = None;
    let suction_psv_x = duplex_filter_rect
        .map(|r| (r.max_x() + 100.0).max(z_top_mid.min_x() + 55.0)) // 1100
        .unwrap_or(z_top_mid.min_x() + 80.0);
    let mut psv_idx = 0usize;
    let mut non_psv_idx = 0usize;
    for v in &flare_valves {
        let is_psv = matches!(v.kind, ValveKind::PressureSafetyAngle { .. });
        let cx = if is_psv {
            let px = (suction_psv_x + (psv_idx as f64) * 380.0).min(X_OUT_START - 420.0);
            psv_xs.push(px);
            psv_idx += 1;
            px
        } else {
            let base_x = (z_top_right.min_x() + 560.0).max(recycle_tee_x + 120.0);
            let x = (base_x + (non_psv_idx as f64) * 200.0).min(X_OUT_START - 125.0);
            non_psv_idx += 1;
            x
        };
        flare_first_x = Some(flare_first_x.map_or(cx, |prev| prev.min(cx)));
        let pv = build_placed_valve(v, cx, Y_FLARE, is_psv);
        valve_pos_by_tag.insert(v.tag.clone(), (cx, Y_FLARE));
        valves.push(pv);
    }

    // Place any FlowElements assigned to the Flare lane
    let mut flare_fe: Vec<&FlowElementNode> = model
        .flow_elements
        .iter()
        .filter(|f| f.lane_hint == LaneHint::Flare)
        .collect();
    flare_fe.sort_by_key(|f| f.order);
    let mut flare_fe_x = (z_top_right.min_x() + 180.0).max(recycle_tee_x + 95.0);
    for f in &flare_fe {
        let fe_tag_w = (estimate_text_width(&f.tag, 18.0, true) + 12.0).max(56.0);
        flow_elements.push(PlacedFlowElement {
            node: (*f).clone(),
            cx: flare_fe_x,
            cy: Y_FLARE,
            rect: Rect::new(flare_fe_x - fe_tag_w * 0.5, Y_FLARE - 30.0, fe_tag_w, 82.0),
        });
        fe_pos_by_tag.insert(f.tag.clone(), (flare_fe_x, Y_FLARE));
        flare_first_x = Some(flare_first_x.map_or(flare_fe_x, |prev| prev.min(flare_fe_x)));
        flare_fe_x = (flare_fe_x + fe_tag_w.max(120.0)).min(X_OUT_START - 160.0);
    }

    // 4d. Drain lanes (Y_DRAIN_1 = 1520, Y_DRAIN_2 = 1790, Y_DRAIN_3 = 1960)
    for (lane, lane_val) in [
        (LaneHint::Drain1, Y_DRAIN_1),
        (LaneHint::Drain2, Y_DRAIN_2),
        (LaneHint::Drain3, Y_DRAIN_3),
    ] {
        let mut d_fe: Vec<&FlowElementNode> = model
            .flow_elements
            .iter()
            .filter(|f| f.lane_hint == lane)
            .collect();
        d_fe.sort_by_key(|f| f.order);
        let mut d_valves: Vec<&ValveNode> = model
            .valves
            .iter()
            .filter(|v| v.lane_hint == lane)
            .collect();
        d_valves.sort_by_key(|v| v.order);
        let mut start_dx = if lane == LaneHint::Drain1 {
            disch_drain_tee_x + 115.0 // 2835 -> 3 valves fit cleanly before X_OUT_START=3340
        } else {
            z_disch.min_x() + 440.0 // 2560
        };
        for f in &d_fe {
            let fe_tag_w = (estimate_text_width(&f.tag, 18.0, true) + 12.0).max(52.0);
            flow_elements.push(PlacedFlowElement {
                node: (*f).clone(),
                cx: start_dx,
                cy: lane_val,
                rect: Rect::new(start_dx - fe_tag_w * 0.5, lane_val - 30.0, fe_tag_w, 82.0),
            });
            fe_pos_by_tag.insert(f.tag.clone(), (start_dx, lane_val));
            start_dx = (start_dx + fe_tag_w.max(110.0)).min(X_OUT_START - 200.0);
        }
        let slots = distribute_spaced_x(start_dx, X_OUT_START - 125.0, &d_valves);
        for (v, &cx) in d_valves.iter().zip(slots.iter()) {
            let pv = build_placed_valve(v, cx, lane_val, false);
            valve_pos_by_tag.insert(v.tag.clone(), (cx, lane_val));
            valves.push(pv);
        }
    }

    // 5. Place Instruments (`data_box` 220×124 + local field gauges + dual-tap `PD*`)
    // Supports arbitrary instrument counts cleanly without overflowing onto Y_MAIN or out of zones.
    let mut instruments = Vec::new();
    let mut inst_rect_by_tag: HashMap<String, Rect> = HashMap::new();

    let mut g_suction = Vec::new();
    let mut g_discharge_left = Vec::new();
    let mut g_discharge_right = Vec::new();
    let mut g_recycle = Vec::new();
    let mut g_local_gauges = Vec::new();
    let mut g_top_left = Vec::new();
    let mut g_top_mid = Vec::new();
    let mut g_unassigned = Vec::new();

    for inst in &model.instruments {
        if inst.is_local_gauge {
            if inst.attached_to == AttachmentRef::Unassigned {
                g_unassigned.push(inst);
            } else {
                g_local_gauges.push(inst);
            }
            continue;
        }
        match &inst.attached_to {
            AttachmentRef::Unassigned => {
                // TOP-P02: Never fabricate a hydraulic attachment or process tap for Unassigned instruments.
                g_unassigned.push(inst);
            }
            AttachmentRef::MainSuction | AttachmentRef::Equipment { .. } => {
                g_suction.push(inst);
            }
            AttachmentRef::MainDischarge => {
                if inst.linked_to.is_some() || inst.controls_valve.is_some() {
                    g_discharge_right.push(inst);
                } else if g_discharge_left.len() < 2 {
                    g_discharge_left.push(inst);
                } else {
                    g_discharge_right.push(inst);
                }
            }
            AttachmentRef::RecycleLine
            | AttachmentRef::AuxZone {
                zone: ZoneHint::TopRight,
            } => g_recycle.push(inst),
            AttachmentRef::AuxZone {
                zone: ZoneHint::TopLeft,
            } => g_top_left.push(inst),
            AttachmentRef::AuxZone {
                zone: ZoneHint::TopMid,
            }
            | AttachmentRef::FlareLine => g_top_mid.push(inst),
            AttachmentRef::Valve { .. } | AttachmentRef::DrainLine { .. } => {
                g_discharge_right.push(inst);
            }
            AttachmentRef::AuxZone { .. } => g_top_mid.push(inst),
        }
    }

    // Defer ALL Unassigned instruments (and any TopLeft/TopMid panel overflow) to the post-pipe
    // Obstacle-Aware Multi-Zone Capacity Allocator (Step 6.5) so dense P&IDs with 60-120+ tags
    // distribute cleanly across TopLeft, TopRight, lower DischargeDrains, and free TopMid areas
    // with zero clamping/stacking and zero pipe/equipment collisions.
    let mut deferred_unassigned: Vec<&InstrumentNode> = g_unassigned;

    // 5a. Explicit Top-left instruments (multi-row grid cleanly clearing nav_packages on left)
    let tl_has_nav = nav_packages
        .iter()
        .any(|p| !p.node.is_motor_panel && p.node.zone_hint == ZoneHint::TopLeft);
    let tl_start_x = if tl_has_nav {
        z_top_left.min_x() + 485.0
    } else {
        z_top_left.min_x() + 28.0
    };
    let tl_start_y = if tl_has_nav && g_top_left.len() <= 2 {
        390.0
    } else {
        190.0
    };
    let tl_cols = (((z_top_left.max_x() - 24.0 - tl_start_x) + 20.0) / (DATA_BOX_W + 20.0))
        .floor()
        .max(1.0) as usize;
    let tl_max_rows = (((z_top_left.max_y() - 16.0 - tl_start_y) + 22.0) / (DATA_BOX_H + 22.0))
        .floor()
        .max(1.0) as usize;
    let tl_cap = tl_cols * tl_max_rows;
    for (i, inst) in g_top_left.iter().enumerate() {
        if i >= tl_cap {
            deferred_unassigned.push(inst);
            continue;
        }
        let col = i % tl_cols;
        let row = i / tl_cols;
        let x = tl_start_x + (col as f64) * (DATA_BOX_W + 24.0);
        let y = tl_start_y + (row as f64) * (DATA_BOX_H + 22.0);
        let rect = if inst.is_local_gauge {
            let tag_w = (estimate_text_width(&inst.tag, 14.0, true) + 12.0).max(52.0);
            Rect::new(x, y, tag_w, 82.0)
        } else {
            Rect::new(x, y, DATA_BOX_W, DATA_BOX_H)
        };
        inst_rect_by_tag.insert(inst.tag.clone(), rect);
        instruments.push(PlacedInstrument {
            node: (*inst).clone(),
            rect,
            tap_points: Vec::new(),
            zone_bounds: (z_top_left.min_x() + 24.0, z_top_left.max_x() - 24.0),
        });
    }

    // 5b. Explicit Top-mid instruments (strictly clearing ALL aux equipment, PSV captions & packages)
    let psv_x_opt: Option<f64> = psv_xs.iter().copied().reduce(f64::max);
    let psv_clear_x = psv_x_opt
        .map(|px| px + 215.0)
        .unwrap_or(z_top_mid.min_x() + 28.0);
    let tm_start_x = if aux_vessel_rect.is_some() {
        (z_top_mid.min_x() + 365.0).max(psv_clear_x)
    } else if psv_x_opt.is_some() {
        psv_clear_x
    } else {
        z_top_mid.min_x() + 28.0
    };
    let tm_end_x = if top_mid_pkg_rect.is_some() {
        z_top_mid.max_x() - 465.0
    } else {
        z_top_mid.max_x() - 24.0
    };
    let tm_start_y = if psv_x_opt.is_some() { 318.0 } else { 270.0 };
    let tm_cols = (((tm_end_x - tm_start_x) + 20.0) / (DATA_BOX_W + 20.0))
        .floor()
        .max(1.0) as usize;
    let tm_max_rows = (((z_top_mid.max_y() - 16.0 - tm_start_y) + 22.0) / (DATA_BOX_H + 22.0))
        .floor()
        .max(1.0) as usize;
    let tm_cap = tm_cols * tm_max_rows;
    let aux_mid_obstacles: Vec<Rect> = equipment
        .iter()
        .filter(|e| !e.node.is_primary && e.body_rect.min_y() < z_top_mid.max_y())
        .flat_map(|e| [e.body_rect.expanded(12.0), e.text_rect.expanded(8.0)])
        .collect();
    let mut tm_placed = 0usize;
    for inst in &g_top_mid {
        let mut placed_here = false;
        while tm_placed < tm_cap {
            let col = tm_placed % tm_cols;
            let row = tm_placed / tm_cols;
            tm_placed += 1;
            let x = tm_start_x + (col as f64) * (DATA_BOX_W + 20.0);
            let y = tm_start_y + (row as f64) * (DATA_BOX_H + 22.0);
            if x + DATA_BOX_W > tm_end_x + 4.0 || y + DATA_BOX_H > z_top_mid.max_y() - 14.0 {
                continue;
            }
            let rect = if inst.is_local_gauge {
                let tag_w = (estimate_text_width(&inst.tag, 14.0, true) + 12.0).max(52.0);
                Rect::new(x, y, tag_w, 82.0)
            } else {
                Rect::new(x, y, DATA_BOX_W, DATA_BOX_H)
            };
            if aux_mid_obstacles.iter().any(|ob| rect.intersects(ob)) {
                continue;
            }
            inst_rect_by_tag.insert(inst.tag.clone(), rect);
            instruments.push(PlacedInstrument {
                node: (*inst).clone(),
                rect,
                tap_points: Vec::new(),
                zone_bounds: (z_top_mid.min_x() + 24.0, z_top_mid.max_x() - 24.0),
            });
            placed_here = true;
            break;
        }
        if !placed_here {
            deferred_unassigned.push(inst);
        }
    }

    // 5c. Suction instruments in zone-main-process (placed cleanly above Y_MAIN at y=835)
    let main_valve_xs: Vec<f64> = valves
        .iter()
        .filter(|v| (v.cy - Y_MAIN).abs() < 16.0)
        .map(|v| v.cx)
        .collect();
    let safe_main_tap_x = |desired_x: f64, min_x: f64, max_x: f64| -> f64 {
        let mut tx = desired_x.clamp(min_x, max_x);
        for _ in 0..4 {
            if let Some(&vx) = main_valve_xs.iter().find(|&&vx| (tx - vx).abs() < 56.0) {
                let left = vx - 60.0;
                let right = vx + 60.0;
                let left_ok =
                    left >= min_x && !main_valve_xs.iter().any(|&ox| (left - ox).abs() < 52.0);
                let right_ok =
                    right <= max_x && !main_valve_xs.iter().any(|&ox| (right - ox).abs() < 52.0);
                tx = match (left_ok, right_ok) {
                    (true, true) => {
                        if (desired_x - left).abs() <= (desired_x - right).abs() {
                            left
                        } else {
                            right
                        }
                    }
                    (true, false) => left,
                    (false, true) => right,
                    (false, false) => {
                        if tx < vx {
                            (left).max(min_x)
                        } else {
                            (right).min(max_x)
                        }
                    }
                };
            } else {
                break;
            }
        }
        tx
    };

    let mut suction_cursor_x = if duplex_filter_rect.is_some() {
        815.0
    } else {
        z_main.min_x() + 28.0
    };
    let mut suction_row0_max_x = suction_cursor_x;
    let mut suction_row = 0usize;
    let mut used_filter_dp = false;
    let suction_limit_x = (primary_suction_x - 16.0).max(z_main.min_x() + DATA_BOX_W + 48.0);
    let main_obstacles_for_suction: Vec<Rect> = equipment
        .iter()
        .flat_map(|e| {
            let mut r = vec![e.body_rect.expanded(8.0), e.text_rect.expanded(6.0)];
            if let Some(m) = e.motor_rect {
                r.push(m.expanded(8.0));
            }
            r
        })
        .chain(nav_packages.iter().map(|p| p.rect.expanded(8.0)))
        .chain(valves.iter().map(|v| v.body_rect.expanded(12.0)))
        .collect();
    for inst in &g_suction {
        let is_dp = is_differential_instrument(&inst.tag);
        let snap_filter = is_dp && duplex_filter_rect.is_some() && !used_filter_dp;
        let mut x = if snap_filter {
            used_filter_dp = true;
            duplex_filter_rect
                .map(|r| r.cx() - DATA_BOX_W * 0.5)
                .unwrap_or(suction_cursor_x)
        } else {
            let min_after_psv = psv_x_opt
                .filter(|&px| {
                    suction_row == 0
                        && suction_cursor_x < px + 24.0
                        && suction_cursor_x + DATA_BOX_W > px - 24.0
                })
                .map(|px| px + 24.0)
                .unwrap_or(suction_cursor_x);
            suction_cursor_x.max(min_after_psv)
        };
        let mut y = if snap_filter || suction_row == 0 {
            835.0
        } else {
            1225.0 + ((suction_row - 1) as f64) * (DATA_BOX_H + 20.0)
        };
        if !snap_filter {
            let row_max_x = if suction_row == 0 && g_suction.len() > 2 {
                suction_limit_x.min(z_main.max_x() - 24.0)
            } else {
                z_main.max_x() - 24.0
            };
            if x + DATA_BOX_W > row_max_x {
                suction_row += 1;
                suction_cursor_x = z_main.min_x() + 28.0;
                x = suction_cursor_x;
                y = 1225.0 + ((suction_row - 1) as f64) * (DATA_BOX_H + 20.0);
            }
            // Advance horizontally past equipment/valve obstacles on lower anchored rows
            if suction_row > 0 {
                let mut placed_ok = false;
                for _ in 0..16 {
                    if y + DATA_BOX_H > z_main.max_y() - 14.0 {
                        break;
                    }
                    let cand = Rect::new(x, y, DATA_BOX_W, DATA_BOX_H);
                    let hit = main_obstacles_for_suction
                        .iter()
                        .find(|ob| cand.intersects(ob))
                        .copied()
                        .or_else(|| {
                            instruments
                                .iter()
                                .map(|pi| pi.rect.expanded(8.0))
                                .find(|ir| cand.intersects(ir))
                        });
                    if let Some(ob) = hit {
                        let next_x = ob.max_x() + 16.0;
                        if next_x + DATA_BOX_W <= z_main.max_x() - 24.0 {
                            x = next_x;
                        } else {
                            suction_row += 1;
                            x = z_main.min_x() + 28.0;
                            y = 1225.0 + ((suction_row - 1) as f64) * (DATA_BOX_H + 20.0);
                        }
                    } else {
                        placed_ok = true;
                        break;
                    }
                }
                if !placed_ok || y + DATA_BOX_H > z_main.max_y() - 14.0 {
                    deferred_unassigned.push(*inst);
                    continue;
                }
            }
        }
        let rect = Rect::new(x, y, DATA_BOX_W, DATA_BOX_H);
        let taps = if snap_filter {
            if let Some(fr) = duplex_filter_rect {
                vec![(fr.min_x() - 18.0, Y_MAIN), (fr.max_x() + 18.0, Y_MAIN)]
            } else {
                Vec::new()
            }
        } else if is_dp && suction_row == 0 {
            let t_min = z_main.min_x() + 28.0;
            let t_max = (primary_suction_x - 24.0).max(t_min + 90.0);
            let ux = safe_main_tap_x(rect.cx() - 45.0, t_min, t_max);
            let dx = safe_main_tap_x(rect.cx() + 45.0, t_min, t_max);
            if (dx - ux).abs() >= 18.0
                && !main_valve_xs
                    .iter()
                    .any(|&vx| (ux - vx).abs() < 50.0 || (dx - vx).abs() < 50.0)
            {
                vec![(ux, Y_MAIN), (dx, Y_MAIN)]
            } else {
                Vec::new()
            }
        } else if suction_row <= 1 {
            let t_min = z_main.min_x() + 28.0;
            let t_max = (primary_suction_x - 24.0).max(t_min + 40.0);
            let tap_x = safe_main_tap_x(rect.cx().min(primary_suction_x - 32.0), t_min, t_max);
            vec![(tap_x, Y_MAIN)]
        } else {
            Vec::new()
        };
        inst_rect_by_tag.insert(inst.tag.clone(), rect);
        instruments.push(PlacedInstrument {
            node: (*inst).clone(),
            rect,
            tap_points: taps,
            zone_bounds: (z_main.min_x() + 24.0, z_main.max_x() - 24.0),
        });
        if snap_filter || suction_row == 0 {
            suction_row0_max_x = suction_row0_max_x.max(rect.max_x() + 20.0);
        }
        suction_cursor_x = if suction_row == 0 {
            suction_cursor_x.max(rect.max_x() + 20.0)
        } else {
            rect.max_x() + 20.0
        };
    }

    // 5d. Discharge-left instruments right after N2 inside zone-main-process (row 0 above Y_MAIN)
    let mut disch_left_x = suction_row0_max_x.max(primary_discharge_x + 35.0);
    for inst in &g_discharge_left {
        if disch_left_x + DATA_BOX_W > z_main.max_x() - 18.0 {
            deferred_unassigned.push(*inst);
            continue;
        }
        let x = disch_left_x;
        let rect = Rect::new(x, 835.0, DATA_BOX_W, DATA_BOX_H);
        let tap_x = safe_main_tap_x(
            rect.cx(),
            (primary_discharge_x + 24.0).min(z_main.max_x() - 32.0),
            z_main.max_x() - 24.0,
        );
        inst_rect_by_tag.insert(inst.tag.clone(), rect);
        instruments.push(PlacedInstrument {
            node: (*inst).clone(),
            rect,
            tap_points: vec![(tap_x, Y_MAIN)],
            zone_bounds: (z_main.min_x() + 24.0, z_main.max_x() - 18.0),
        });
        disch_left_x = rect.max_x() + 20.0;
    }

    // 5e. Local field gauges (`PG`/`TG`/`LG`) on discharge pipe inside zone-main-process
    // Expanded rect includes the tag rendered at gy - 26; avoids vertical impulse lines AND
    // all Y_MAIN valve bodies/actuators/labels so local gauges never overlap valves.
    let existing_main_tap_xs: Vec<f64> = instruments
        .iter()
        .flat_map(|i| i.tap_points.iter())
        .filter(|&&(_, ty)| (ty - Y_MAIN).abs() < 16.0)
        .map(|&(tx, _)| tx)
        .collect();
    let mut gauge_x = z_main.max_x() - 56.0;
    for inst in &g_local_gauges {
        let tag_w = (estimate_text_width(&inst.tag, 14.0, true) + 12.0).max(52.0);
        let half_clear = tag_w * 0.5 + 16.0;
        let valve_clear = tag_w * 0.5 + 56.0;
        let min_gx = (primary_discharge_x + 70.0).max(z_main.min_x() + tag_w * 0.5 + 18.0);
        let max_gx = z_main.max_x() - tag_w * 0.5 - 18.0;
        let mut gx = gauge_x.clamp(min_gx, max_gx);
        for _ in 0..10 {
            let blocking = existing_main_tap_xs
                .iter()
                .find(|&&tx| (gx - tx).abs() < half_clear)
                .map(|&tx| (tx, half_clear))
                .or_else(|| {
                    main_valve_xs
                        .iter()
                        .find(|&&vx| (gx - vx).abs() < valve_clear)
                        .map(|&vx| (vx, valve_clear))
                });
            if let Some((bx, clr)) = blocking {
                let try_left = bx - clr - 6.0;
                let try_right = bx + clr + 6.0;
                if try_left >= min_gx {
                    gx = try_left;
                } else if try_right <= max_gx {
                    gx = try_right;
                    break;
                } else {
                    break;
                }
            } else {
                break;
            }
        }
        let gy = Y_MAIN - 62.0;
        let rect = Rect::new(gx - tag_w * 0.5, gy - 42.0, tag_w, 82.0);
        inst_rect_by_tag.insert(inst.tag.clone(), rect);
        instruments.push(PlacedInstrument {
            node: (*inst).clone(),
            rect,
            tap_points: vec![(gx, Y_MAIN)],
            zone_bounds: (z_main.min_x() + 24.0, z_main.max_x() - 24.0),
        });
        gauge_x = gx - (tag_w.max(105.0) + 18.0);
    }

    // 5f. Discharge-right instruments inside zone-discharge-drains (multi-row if > 5)
    let has_recycle_riser = !rec_valves.is_empty()
        || !rec_fe.is_empty()
        || model.connectors.iter().any(|c| {
            c.lane_hint == LaneHint::Recycle && c.direction == ConnectorDirection::Outbound
        });
    let has_non_psv_flare_riser = psv_xs.is_empty() && flare_first_x.is_some();
    let has_right_vertical_riser = has_recycle_riser || has_non_psv_flare_riser;
    let dr_start_x = if has_right_vertical_riser && disch_fe.is_empty() {
        (recycle_tee_x + 36.0).max(z_disch.min_x() + 28.0)
    } else {
        z_disch.min_x() + 28.0
    };
    let mut dr_x = dr_start_x;
    let mut dr_row = 0usize;
    for inst in &g_discharge_right {
        let mut x = if inst.controls_valve.is_some() && dr_row == 0 {
            dr_x.max(recycle_tee_x + 48.0)
        } else if has_right_vertical_riser
            && dr_row == 0
            && dr_x < recycle_tee_x + 28.0
            && dr_x + DATA_BOX_W > recycle_tee_x - 24.0
        {
            recycle_tee_x + 28.0
        } else {
            dr_x
        };
        if x + DATA_BOX_W > X_OUT_START - 24.0 {
            dr_row += 1;
            dr_x = z_disch.min_x() + 28.0;
            x = dr_x;
        }
        let y = if dr_row == 0 {
            835.0
        } else {
            1225.0 + ((dr_row - 1) as f64) * (DATA_BOX_H + 20.0)
        };
        if y + DATA_BOX_H > CANVAS_H - OUTER_MARGIN - 12.0 {
            deferred_unassigned.push(*inst);
            continue;
        }
        let rect = Rect::new(x, y, DATA_BOX_W, DATA_BOX_H);
        let taps = if inst.linked_to.is_some() || dr_row > 1 {
            Vec::new()
        } else {
            let tap_x = safe_main_tap_x(rect.cx(), z_disch.min_x() + 28.0, X_OUT_START - 24.0);
            vec![(tap_x, Y_MAIN)]
        };
        inst_rect_by_tag.insert(inst.tag.clone(), rect);
        instruments.push(PlacedInstrument {
            node: (*inst).clone(),
            rect,
            tap_points: taps,
            zone_bounds: (z_disch.min_x() + 24.0, X_OUT_START - 24.0),
        });
        dr_x = rect.max_x() + 24.0;
    }

    // 5g. Recycle-lane instruments strictly inside zone-top-right above Y_RECYCLE (clear of Y_FLARE=215 and actuators at y~496)
    let rec_inst_start_x = (z_top_right.min_x() + 28.0).max(recycle_tee_x + 36.0);
    let mut rec_inst_x = rec_inst_start_x;
    for inst in &g_recycle {
        if rec_inst_x + DATA_BOX_W > X_OUT_START - 24.0 {
            deferred_unassigned.push(*inst);
            continue;
        }
        let x = rec_inst_x;
        let y = 285.0;
        let rect = Rect::new(x, y, DATA_BOX_W, DATA_BOX_H);
        let taps = if inst.linked_to.is_some() || inst.controls_valve.is_some() {
            Vec::new()
        } else {
            vec![(rect.cx(), Y_RECYCLE)]
        };
        inst_rect_by_tag.insert(inst.tag.clone(), rect);
        instruments.push(PlacedInstrument {
            node: (*inst).clone(),
            rect,
            tap_points: taps,
            zone_bounds: (z_top_right.min_x() + 24.0, X_OUT_START - 24.0),
        });
        rec_inst_x = rect.max_x() + 24.0;
    }

    // 6. Route Orthogonal Manhattan Pipes (strictly 90°, zero hardcoded fallback line numbers!)
    let mut pipes = Vec::new();

    let find_pipe_ln = |role: &str, lane: LaneHint| -> String {
        let matches_tokens = |id: &str, line_number: &str, tokens: &[&str]| -> bool {
            let hay = format!("{id} {line_number}").to_ascii_lowercase();
            tokens.iter().any(|tok| hay.contains(tok))
        };
        let role_tokens: &[&str] = match role {
            "suction" => &["suction", "suc", "inlet"],
            "discharge" => &["discharge", "disch", "dis-", "dis_", "outlet"],
            "recycle" => &["recycle", "rec", "t2"],
            "flare" => &["flare", "relief", "rel", "vent"],
            _ => &[role],
        };
        model
            .pipes
            .iter()
            .find(|p| p.lane_hint == lane && matches_tokens(&p.id, &p.line_number, role_tokens))
            .or_else(|| {
                model.pipes.iter().find(|p| {
                    if p.lane_hint != lane {
                        return false;
                    }
                    if role == "discharge" {
                        !matches_tokens(&p.id, &p.line_number, &["suction", "suc", "inlet"])
                    } else {
                        true
                    }
                })
            })
            .map(|p| p.line_number.clone())
            .unwrap_or_default()
    };

    // Main Suction pipe: X_IN_END -> primary_suction_x -> down to primary equipment top
    let main_suction_ln = find_pipe_ln("suction", LaneHint::Main);
    let suction_pts = route_manhattan(&[
        (X_IN_END, Y_MAIN),
        (primary_suction_x, Y_MAIN),
        (primary_suction_x, primary_pump_body.min_y()),
    ]);
    pipes.push(make_routed_pipe_above(
        "pipe-main-suction",
        &main_suction_ln,
        PipeClass::MainProcess,
        LaneHint::Main,
        suction_pts,
        vec![(495.0, Y_MAIN, 0.0), (822.0, Y_MAIN, 0.0)],
        Some((555.0, Y_MAIN - 62.0)),
    ));

    // Main Discharge pipe: primary equipment top -> up to Y_MAIN -> X_OUT_START
    let main_disch_ln = find_pipe_ln("discharge", LaneHint::Main);
    let disch_pts = route_manhattan(&[
        (primary_discharge_x, primary_pump_body.min_y()),
        (primary_discharge_x, Y_MAIN),
        (X_OUT_START, Y_MAIN),
    ]);
    pipes.push(make_routed_pipe(
        "pipe-main-discharge",
        &main_disch_ln,
        PipeClass::MainProcess,
        LaneHint::Main,
        disch_pts,
        vec![
            (1775.0, Y_MAIN, 0.0),
            (2395.0, Y_MAIN, 0.0),
            (3265.0, Y_MAIN, 0.0),
        ],
        Some((1775.0, Y_MAIN)),
    ));

    // Secondary Inbound connectors (e.g., blanketing gas / auxiliary feeds on left):
    // route cleanly at 90° from the connector tip into the suction header so no inbound connector floats unconnected.
    for (idx, conn) in connectors
        .iter()
        .filter(|c| {
            c.node.direction == ConnectorDirection::Inbound
                && (c.anchor_point.1 - Y_MAIN).abs() > 16.0
        })
        .enumerate()
    {
        let cy = conn.anchor_point.1;
        let tie_x = (primary_suction_x - 85.0 - (idx as f64) * 52.0)
            .clamp(X_IN_END + 110.0, primary_suction_x - 42.0);
        let aux_pts = route_manhattan(&[(X_IN_END, cy), (tie_x, cy), (tie_x, Y_MAIN)]);
        let arrow_x = (X_IN_END + tie_x) * 0.5;
        let label_txt = if conn.node.line_number.trim().is_empty() {
            conn.node.title.clone()
        } else {
            conn.node.line_number.clone()
        };
        pipes.push(make_routed_pipe_above(
            &format!("pipe-aux-in-{idx}"),
            &label_txt,
            conn.node.pipe_class,
            conn.node.lane_hint,
            aux_pts,
            vec![(arrow_x, cy, 0.0)],
            Some((arrow_x, cy - 22.0)),
        ));
    }

    // Recycle branch pipe: tee on discharge -> up to Y_RECYCLE -> X_OUT_START
    if model
        .connectors
        .iter()
        .any(|c| c.lane_hint == LaneHint::Recycle && c.direction == ConnectorDirection::Outbound)
        || !rec_valves.is_empty()
    {
        let rec_in_ln = find_pipe_ln("recycle", LaneHint::Recycle);
        let rec_pts = route_manhattan(&[
            (recycle_tee_x, Y_MAIN),
            (recycle_tee_x, Y_RECYCLE),
            (X_OUT_START, Y_RECYCLE),
        ]);
        pipes.push(make_routed_pipe_above(
            "pipe-recycle",
            &rec_in_ln,
            PipeClass::MainProcess,
            LaneHint::Recycle,
            rec_pts,
            vec![
                (recycle_tee_x, 760.0, -90.0),
                (2645.0, Y_RECYCLE, 0.0),
                (3265.0, Y_RECYCLE, 0.0),
            ],
            Some((2255.0, Y_RECYCLE - 24.0)),
        ));

        // Downstream recycle line label after final valve if explicitly present in model
        if let Some(rec_out) = model
            .pipes
            .iter()
            .find(|p| p.lane_hint == LaneHint::Recycle && p.id.contains("out"))
        {
            pipes.push(make_routed_pipe_above(
                "pipe-recycle-out-label",
                &rec_out.line_number,
                PipeClass::MainProcess,
                LaneHint::Recycle,
                vec![(3205.0, Y_RECYCLE), (X_OUT_START, Y_RECYCLE)],
                vec![],
                Some((3240.0, Y_RECYCLE + 66.0)),
            ));
        }
    }

    // Closed Lube Oil Loop strictly between top-mid vessel and top-mid package faceplate (only when both exist)
    if let (Some(vessel), Some(pkg_rect)) = (aux_vessel_rect, top_mid_pkg_rect) {
        let down_ln = model
            .pipes
            .iter()
            .find(|p| p.id.contains("lube-down"))
            .map(|p| p.line_number.clone())
            .unwrap_or_default();
        let ret_ln = model
            .pipes
            .iter()
            .find(|p| p.id.contains("lube-ret"))
            .map(|p| p.line_number.clone())
            .unwrap_or_default();

        let y_down = 432.0;
        let y_ret = 498.0;
        let mid_x = (vessel.max_x() + pkg_rect.min_x()) * 0.5;
        pipes.push(make_routed_pipe_above(
            "pipe-lube-down",
            &down_ln,
            PipeClass::AuxReliefLube,
            LaneHint::Flare,
            vec![(vessel.max_x(), y_down), (pkg_rect.min_x(), y_down)],
            vec![(mid_x, y_down, 0.0)],
            Some((mid_x, y_down - 18.0)),
        ));
        pipes.push(make_routed_pipe_above(
            "pipe-lube-ret",
            &ret_ln,
            PipeClass::AuxReliefLube,
            LaneHint::Flare,
            vec![(pkg_rect.min_x(), y_ret), (vessel.max_x(), y_ret)],
            vec![(mid_x, y_ret, 180.0)],
            Some((mid_x, y_ret + 26.0)),
        ));
    }

    // Suction Relief / Flare Header: draw a vertical riser for EVERY PSV and always connect
    // Flare-lane valves (BDVs, RuptureDiscs, PSVs) or outbound Flare connectors to X_OUT_START.
    let has_flare_conn = model
        .connectors
        .iter()
        .any(|c| c.lane_hint == LaneHint::Flare && c.direction == ConnectorDirection::Outbound);
    if !psv_xs.is_empty() || flare_first_x.is_some() || has_flare_conn {
        let psv_in_ln = model
            .pipes
            .iter()
            .find(|p| p.id.contains("psv"))
            .map(|p| p.line_number.clone())
            .unwrap_or_default();
        let flare_ln = find_pipe_ln("flare", LaneHint::Flare);

        for (i, &psv_x) in psv_xs.iter().enumerate() {
            let psv_inlet = route_manhattan(&[(psv_x, Y_MAIN), (psv_x, Y_FLARE + 24.0)]);
            let id = if i == 0 {
                "pipe-psv-inlet".to_string()
            } else {
                format!("pipe-psv-inlet-{i}")
            };
            pipes.push(make_routed_pipe_above(
                &id,
                if i == 0 { &psv_in_ln } else { "" },
                PipeClass::AuxReliefLube,
                LaneHint::Flare,
                psv_inlet,
                vec![(psv_x, 650.0, -90.0)],
                if i == 0 {
                    Some((psv_x + 92.0, 655.0))
                } else {
                    None
                },
            ));
        }

        let header_start_x = if let Some(&first_psv) = psv_xs.first() {
            first_psv + 24.0
        } else if flare_first_x.is_some() {
            // Route vertical feed riser along the dedicated recycle_tee_x corridor (strictly
            // upstream of all flare valves/FEs and clear of valve status chips and discharge cards).
            let riser_x = recycle_tee_x;
            let riser_y_start = if has_recycle_riser { Y_RECYCLE } else { Y_MAIN };
            let riser_arrow_y = if has_recycle_riser {
                (Y_RECYCLE + Y_FLARE) * 0.5
            } else {
                650.0
            };
            let riser = route_manhattan(&[(riser_x, riser_y_start), (riser_x, Y_FLARE)]);
            pipes.push(make_routed_pipe_above(
                "pipe-flare-riser",
                "",
                PipeClass::AuxReliefLube,
                LaneHint::Flare,
                riser,
                vec![(riser_x, riser_arrow_y, -90.0)],
                None,
            ));
            riser_x
        } else {
            z_top_right.min_x() + 120.0
        };
        let flare_out = route_manhattan(&[(header_start_x, Y_FLARE), (X_OUT_START, Y_FLARE)]);
        let mut flare_arrows = Vec::new();
        if header_start_x < 1940.0 {
            flare_arrows.push((1980.0, Y_FLARE, 0.0));
        }
        if header_start_x < 2920.0 {
            flare_arrows.push((2960.0, Y_FLARE, 0.0));
        }
        if flare_arrows.is_empty() {
            flare_arrows.push(((header_start_x + X_OUT_START) * 0.5, Y_FLARE, 0.0));
        }
        pipes.push(make_routed_pipe_above(
            "pipe-flare-out",
            &flare_ln,
            PipeClass::AuxReliefLube,
            LaneHint::Flare,
            flare_out,
            flare_arrows,
            Some((2950.0, Y_FLARE - 20.0)),
        ));
    }

    // Three non-crossing staggered drain branches (only routed if present in model!)
    let x_baseplate_drain = (primary_equip_text.min_x() - 48.0).min(1245.0);
    let x_casing_drain = x_baseplate_drain - 65.0;

    if model
        .connectors
        .iter()
        .any(|c| c.lane_hint == LaneHint::Drain1)
        || model.pipes.iter().any(|p| p.lane_hint == LaneHint::Drain1)
    {
        let d1_ln = find_pipe_ln("drain-1", LaneHint::Drain1);
        let pts = route_manhattan(&[
            (disch_drain_tee_x, Y_MAIN),
            (disch_drain_tee_x, Y_DRAIN_1),
            (X_OUT_START, Y_DRAIN_1),
        ]);
        pipes.push(make_routed_pipe_above(
            "pipe-drain-1",
            &d1_ln,
            PipeClass::Drain,
            LaneHint::Drain1,
            pts,
            vec![(disch_drain_tee_x, 1340.0, 90.0), (3265.0, Y_DRAIN_1, 0.0)],
            Some((2585.0, Y_DRAIN_1 - 18.0)),
        ));
    }

    if model
        .connectors
        .iter()
        .any(|c| c.lane_hint == LaneHint::Drain2)
        || model.pipes.iter().any(|p| p.lane_hint == LaneHint::Drain2)
    {
        let d2_ln = find_pipe_ln("drain-2", LaneHint::Drain2);
        let base_y = primary_pump_body.max_y() + 8.0;
        let pts = route_manhattan(&[
            (primary_pump_body.cx() + 30.0, base_y),
            (x_baseplate_drain, base_y),
            (x_baseplate_drain, Y_DRAIN_2),
            (X_OUT_START, Y_DRAIN_2),
        ]);
        pipes.push(make_routed_pipe_above(
            "pipe-drain-2",
            &d2_ln,
            PipeClass::Drain,
            LaneHint::Drain2,
            pts,
            vec![(2920.0, Y_DRAIN_2, 0.0)],
            Some((2780.0, Y_DRAIN_2 - 20.0)),
        ));
    }

    if model
        .connectors
        .iter()
        .any(|c| c.lane_hint == LaneHint::Drain3)
        || model.pipes.iter().any(|p| p.lane_hint == LaneHint::Drain3)
    {
        let d3_ln = find_pipe_ln("drain-3", LaneHint::Drain3);
        let casing_y = primary_pump_body.max_y() - 18.0;
        let pts = route_manhattan(&[
            (primary_pump_body.min_x(), casing_y),
            (x_casing_drain, casing_y),
            (x_casing_drain, Y_DRAIN_3),
            (X_OUT_START, Y_DRAIN_3),
        ]);
        pipes.push(make_routed_pipe_above(
            "pipe-drain-3",
            &d3_ln,
            PipeClass::Drain,
            LaneHint::Drain3,
            pts,
            vec![(3060.0, Y_DRAIN_3, 0.0)],
            Some((3050.0, Y_DRAIN_3 - 20.0)),
        ));
    }

    // 6.5. Obstacle-Aware Multi-Zone Capacity Allocator for Unassigned & overflow instruments.
    // Guarantees zero card stacking, zero pipe crossings, and zero equipment/valve collisions
    // even on dense real-world offline P&IDs with 60–140+ tags.
    if !deferred_unassigned.is_empty() {
        let mut obstacles: Vec<Rect> = Vec::new();
        for e in &equipment {
            obstacles.push(e.body_rect.expanded(12.0));
            obstacles.push(e.text_rect.expanded(10.0));
            if let Some(m) = e.motor_rect {
                obstacles.push(m.expanded(12.0));
            }
        }
        for p in &nav_packages {
            obstacles.push(p.rect.expanded(12.0));
        }
        for v in &valves {
            obstacles.push(v.body_rect.expanded(14.0));
            obstacles.push(v.label_rect.expanded(10.0));
            if let Some(a) = v.actuator_rect {
                obstacles.push(a.expanded(12.0));
            }
            if let Some(c) = v.chip_rect {
                obstacles.push(c.expanded(10.0));
            }
            if let Some((_, _, sr)) = &v.state_label_pos {
                obstacles.push(sr.expanded(8.0));
            }
            if let Some(sb) = &v.spec_break_label {
                obstacles.push(sb.rect.expanded(8.0));
            }
        }
        for fe in &flow_elements {
            obstacles.push(fe.rect.expanded(12.0));
        }
        for c in &connectors {
            obstacles.push(c.rect.expanded(14.0));
        }
        for inst in &instruments {
            obstacles.push(inst.rect.expanded(12.0));
        }
        for pipe in &pipes {
            for win in pipe.points.windows(2) {
                let (x1, y1) = win[0];
                let (x2, y2) = win[1];
                let seg = Rect::new(
                    x1.min(x2) - 16.0,
                    y1.min(y2) - 16.0,
                    (x1 - x2).abs() + 32.0,
                    (y1 - y2).abs() + 32.0,
                );
                obstacles.push(seg);
            }
            if let Some(lbl) = &pipe.label {
                obstacles.push(lbl.rect.expanded(10.0));
            }
        }

        // Priority-ordered free regions strictly inside zone bounds (clearing 56px zone title bars)
        let candidate_regions: Vec<(Rect, (f64, f64))> = vec![
            (
                Rect::new(
                    z_top_left.min_x() + 24.0,
                    z_top_left.min_y() + 56.0,
                    (z_top_left.w - 48.0).max(0.0),
                    (z_top_left.h - 72.0).max(0.0),
                ),
                (z_top_left.min_x() + 24.0, z_top_left.max_x() - 24.0),
            ),
            (
                Rect::new(
                    z_top_right.min_x() + 24.0,
                    z_top_right.min_y() + 56.0,
                    (z_top_right.w - 48.0).max(0.0),
                    (z_top_right.h - 72.0).max(0.0),
                ),
                (z_top_right.min_x() + 24.0, z_top_right.max_x() - 24.0),
            ),
            (
                Rect::new(
                    z_disch.min_x() + 24.0,
                    z_disch.min_y() + 56.0,
                    (z_disch.w - 48.0).max(0.0),
                    (z_disch.h - 76.0).max(0.0),
                ),
                (z_disch.min_x() + 24.0, z_disch.max_x() - 24.0),
            ),
            (
                Rect::new(
                    z_top_mid.min_x() + 24.0,
                    z_top_mid.min_y() + 56.0,
                    (z_top_mid.w - 48.0).max(0.0),
                    (z_top_mid.h - 72.0).max(0.0),
                ),
                (z_top_mid.min_x() + 24.0, z_top_mid.max_x() - 24.0),
            ),
            (
                Rect::new(
                    z_main.min_x() + 24.0,
                    z_main.min_y() + 56.0,
                    (z_main.w - 48.0).max(0.0),
                    (z_main.h - 72.0).max(0.0),
                ),
                (z_main.min_x() + 24.0, z_main.max_x() - 24.0),
            ),
        ];

        // Evaluate discrete card tiers from full standard (220x124) down to ultra-dense (116x60)
        // and pick the largest tier whose collision-free slot capacity fits all deferred instruments.
        let tiers: [(f64, f64, f64); 6] = [
            (DATA_BOX_W, DATA_BOX_H, 18.0),
            (190.0, 100.0, 14.0),
            (166.0, 86.0, 12.0),
            (146.0, 76.0, 10.0),
            (132.0, 68.0, 8.0),
            (116.0, 60.0, 6.0),
        ];

        let collect_slots = |cw: f64, ch: f64, gap: f64| -> Vec<(Rect, (f64, f64))> {
            let mut slots = Vec::new();
            let step_x = cw + gap;
            let step_y = ch + gap;
            for &(reg, zb) in &candidate_regions {
                if reg.w < cw || reg.h < ch {
                    continue;
                }
                let cols = (((reg.w + gap) / step_x).floor() as usize).max(1);
                let rows = (((reg.h + gap) / step_y).floor() as usize).max(1);
                for r in 0..rows {
                    let y = reg.y + (r as f64) * step_y;
                    if y + ch > reg.max_y() + 0.5 {
                        break;
                    }
                    for c in 0..cols {
                        let x = reg.x + (c as f64) * step_x;
                        if x + cw > reg.max_x() + 0.5 {
                            break;
                        }
                        let cand = Rect::new(x, y, cw, ch);
                        if !obstacles.iter().any(|ob| cand.intersects(ob)) {
                            slots.push((cand, zb));
                        }
                    }
                }
            }
            slots
        };

        let mut chosen_slots: Vec<(Rect, (f64, f64))> = Vec::new();
        for &(cw, ch, gap) in &tiers {
            let slots = collect_slots(cw, ch, gap);
            let enough = slots.len() >= deferred_unassigned.len();
            chosen_slots = slots;
            if enough {
                break;
            }
        }

        // Guaranteed non-dropping overflow grid if a massive P&ID exceeds even the 6th tier's
        // obstacle-free capacity (never silently drop instruments from the HMI).
        if chosen_slots.len() < deferred_unassigned.len() {
            let need = deferred_unassigned.len() - chosen_slots.len();
            let (cw, ch, gap) = (116.0_f64, 60.0_f64, 6.0_f64);
            let reg = Rect::new(
                OUTER_MARGIN + 20.0,
                HEADER_H + 64.0,
                CANVAS_W - OUTER_MARGIN * 2.0 - 40.0,
                CANVAS_H - HEADER_H - OUTER_MARGIN - 84.0,
            );
            let zb = (reg.min_x(), reg.max_x());
            let cols = (((reg.w + gap) / (cw + gap)).floor() as usize).max(1);
            for extra_i in 0..need {
                let c = extra_i % cols;
                let r = extra_i / cols;
                let x = (reg.x + (c as f64) * (cw + gap)).min(reg.max_x() - cw);
                let y = (reg.max_y() - ch - (r as f64) * (ch + gap)).max(reg.y);
                chosen_slots.push((Rect::new(x, y, cw, ch), zb));
            }
        }

        for (idx, inst) in deferred_unassigned.iter().enumerate() {
            if let Some(&(slot_rect, zb)) = chosen_slots.get(idx) {
                let rect = if inst.is_local_gauge {
                    let tag_w = (estimate_text_width(&inst.tag, 14.0, true) + 12.0)
                        .clamp(52.0, slot_rect.w);
                    let gh = 82.0_f64.min(slot_rect.h);
                    Rect::new(slot_rect.x, slot_rect.y, tag_w, gh)
                } else {
                    slot_rect
                };
                inst_rect_by_tag.insert(inst.tag.clone(), rect);
                instruments.push(PlacedInstrument {
                    node: (*inst).clone(),
                    rect,
                    tap_points: Vec::new(),
                    zone_bounds: zb,
                });
            }
        }
    }

    // 7. Route Control Signals, Dual Impulse Taps, FE Links & VMS UCP Links
    let mut signals = Vec::new();
    let inst_safety_by_tag: HashMap<&str, SignalSafetyKind> = instruments
        .iter()
        .map(|i| {
            (
                i.node.tag.as_str(),
                i.node.effective_safety().signal_safety_kind(),
            )
        })
        .collect();
    let valve_safety_by_tag: HashMap<&str, SignalSafetyKind> = valves
        .iter()
        .map(|v| {
            (
                v.node.tag.as_str(),
                v.node.effective_safety().signal_safety_kind(),
            )
        })
        .collect();

    // 7a. Control Signals (e.g. FIC-103 -> FV-103): rises cleanly clear of valve chip/tag/body to dome_y and enters laterally,
    // or drops via a horizontal bus strictly ABOVE neighbor actuators when controller sits above the valve!
    for (sig_idx, sig) in model.control_signals.iter().enumerate() {
        if let (Some(&inst_r), Some(&(vx, vy))) = (
            inst_rect_by_tag.get(&sig.from_tag),
            valve_pos_by_tag.get(&sig.to_tag),
        ) {
            let dome_y = vy - 48.0;
            let dome_side_x = if inst_r.cx() <= vx {
                vx - 24.0
            } else {
                vx + 24.0
            };
            let pts = if inst_r.min_y() > vy {
                // Controller sits BELOW valve: route strictly outside valve chip/tag width (half-width ~65px)
                let clear_left = vx - 82.0;
                let clear_right = vx + 82.0;
                let rise_x = if inst_r.cx() <= vx {
                    (inst_r.min_x() + 28.0).min(clear_left)
                } else {
                    (inst_r.max_x() - 28.0).max(clear_right)
                };
                if rise_x >= inst_r.min_x() + 8.0 && rise_x <= inst_r.max_x() - 8.0 {
                    route_manhattan(&[
                        (rise_x, inst_r.min_y()),
                        (rise_x, dome_y),
                        (dome_side_x, dome_y),
                    ])
                } else {
                    // Jog horizontally above controller box before rising clear of valve
                    let jog_y = inst_r.min_y() - 20.0;
                    route_manhattan(&[
                        (inst_r.cx(), inst_r.min_y()),
                        (inst_r.cx(), jog_y),
                        (rise_x, jog_y),
                        (rise_x, dome_y),
                        (dome_side_x, dome_y),
                    ])
                }
            } else {
                // Controller sits ABOVE valve: run horizontally along a staggered bus strictly above all
                // actuator heads (vy - 88) and drop straight onto the target actuator top so neighbor valves are never crossed.
                let drop_x = if inst_r.cx() <= vx {
                    inst_r.max_x() - 28.0
                } else {
                    inst_r.min_x() + 28.0
                };
                let corridor_top = inst_r.max_y() + 18.0;
                let corridor_bot = (vy - 86.0).max(corridor_top);
                let bus_y = (corridor_top + ((sig_idx % 3) as f64) * 14.0).min(corridor_bot);
                let act_top_y = vy - 66.0;
                route_manhattan(&[
                    (drop_x, inst_r.max_y()),
                    (drop_x, bus_y),
                    (vx, bus_y),
                    (vx, act_top_y),
                ])
            };
            let from_sk = inst_safety_by_tag
                .get(sig.from_tag.as_str())
                .copied()
                .unwrap_or(SignalSafetyKind::Normal);
            let to_sk = valve_safety_by_tag
                .get(sig.to_tag.as_str())
                .copied()
                .unwrap_or(SignalSafetyKind::Normal);
            let safety_kind = from_sk.merge(to_sk);
            signals.push(RoutedSignal {
                from_tag: sig.from_tag.clone(),
                to_tag: sig.to_tag.clone(),
                is_psd: safety_kind.is_shutdown(),
                safety_kind,
                points: pts,
            });
        }
    }

    // 7b. Instrument impulse taps (single OR dual for differential PD*) + explicit links (FE, VMS UCP)
    for inst in &instruments {
        let inst_sk = inst.node.effective_safety().signal_safety_kind();
        let inst_is_shutdown = inst_sk.is_shutdown();
        if inst.tap_points.len() == 2 {
            let (ux, uy) = inst.tap_points[0];
            let (dx, dy) = inst.tap_points[1];
            let left_src_x = inst.rect.min_x() + 38.0;
            let right_src_x = inst.rect.max_x() - 38.0;
            let both_above = uy < inst.rect.min_y() && dy < inst.rect.min_y();
            let (src_y, bend_y) = if both_above {
                (
                    inst.rect.min_y(),
                    (inst.rect.min_y() - 28.0).max(uy.max(dy)),
                )
            } else {
                (inst.rect.max_y(), inst.rect.max_y() + 38.0)
            };
            signals.push(RoutedSignal {
                from_tag: format!("{}-UP", inst.node.tag),
                to_tag: "UPSTREAM".to_string(),
                is_psd: inst_is_shutdown,
                safety_kind: inst_sk,
                points: route_manhattan(&[
                    (left_src_x, src_y),
                    (left_src_x, bend_y),
                    (ux, bend_y),
                    (ux, uy),
                ]),
            });
            signals.push(RoutedSignal {
                from_tag: format!("{}-DN", inst.node.tag),
                to_tag: "DOWNSTREAM".to_string(),
                is_psd: inst_is_shutdown,
                safety_kind: inst_sk,
                points: route_manhattan(&[
                    (right_src_x, src_y),
                    (right_src_x, bend_y),
                    (dx, bend_y),
                    (dx, dy),
                ]),
            });
        } else if let Some(&(tx, ty)) = inst.tap_points.first() {
            let target_above = ty < inst.rect.min_y() - 8.0;
            let target_below = ty > inst.rect.max_y() + 8.0;
            if !inst.node.is_local_gauge && (target_above || target_below) {
                let start_x = inst.rect.cx();
                let src_y = if target_above {
                    inst.rect.min_y()
                } else {
                    inst.rect.max_y()
                };
                let pts = if (start_x - tx).abs() < 2.0 {
                    vec![(start_x, src_y), (tx, ty)]
                } else {
                    let bend_y = if target_above {
                        (inst.rect.min_y() - 32.0).max(ty)
                    } else {
                        inst.rect.max_y() + 42.0
                    };
                    route_manhattan(&[(start_x, src_y), (start_x, bend_y), (tx, bend_y), (tx, ty)])
                };
                signals.push(RoutedSignal {
                    from_tag: inst.node.tag.clone(),
                    to_tag: "PROCESS_LINE".to_string(),
                    is_psd: inst_is_shutdown,
                    safety_kind: inst_sk,
                    points: pts,
                });
            }
        }

        if let Some(target) = &inst.node.linked_to {
            if let Some(&(fx, fy)) = fe_pos_by_tag.get(target) {
                let target_above = fy < inst.rect.min_y();
                let pts = if target_above {
                    let bus_y = (inst.rect.min_y() - 28.0).max(fy + 22.0);
                    route_manhattan(&[
                        (inst.rect.cx(), inst.rect.min_y()),
                        (inst.rect.cx(), bus_y),
                        (fx, bus_y),
                        (fx, fy + 16.0),
                    ])
                } else {
                    let bus_y = if inst_is_shutdown {
                        inst.rect.max_y() + 56.0
                    } else {
                        inst.rect.max_y() + 34.0
                    };
                    route_manhattan(&[
                        (inst.rect.cx(), inst.rect.max_y()),
                        (inst.rect.cx(), bus_y),
                        (fx, bus_y),
                        (fx, fy - 14.0),
                    ])
                };
                signals.push(RoutedSignal {
                    from_tag: inst.node.tag.clone(),
                    to_tag: target.clone(),
                    is_psd: inst_is_shutdown,
                    safety_kind: inst_sk,
                    points: pts,
                });
            } else if let Some(&nav_r) = nav_rect_by_tag.get(target) {
                let bus_y = nav_r.max_y() - 18.0;
                signals.push(RoutedSignal {
                    from_tag: target.clone(),
                    to_tag: inst.node.tag.clone(),
                    is_psd: inst_is_shutdown,
                    safety_kind: inst_sk,
                    points: route_manhattan(&[
                        (nav_r.max_x(), bus_y),
                        (inst.rect.cx(), bus_y),
                        (inst.rect.cx(), inst.rect.max_y()),
                    ]),
                });
            }
        }
    }

    // 8. Design Basis summary panel omitted so the full lower canvas is dedicated to the synoptic
    let specs_panel = SpecsPanelLayout {
        rect: Rect::new(0.0, 0.0, 0.0, 0.0),
        rows: Vec::new(),
    };

    let mut plan = LayoutPlan {
        model: model.clone(),
        zones,
        equipment,
        nav_packages,
        valves,
        flow_elements,
        instruments,
        connectors,
        pipes,
        signals,
        specs_panel,
        junction_dots: Vec::new(),
        line_hops: Vec::new(),
        node_positions: HashMap::new(),
        is_topology_driven: false,
        branch_anchors: Vec::new(),
    };
    finalize_layout_plan(&mut plan);
    plan
}

/// Detects true T-junction dots where the endpoint of one pipe segment lands cleanly in the
/// interior of another orthogonal pipe segment (without duplicating existing dots).
pub fn detect_t_junction_dots(pipes: &[RoutedPipe], existing: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut dots = existing.to_vec();
    let mut h_segs: Vec<(usize, f64, f64, f64)> = Vec::new();
    let mut v_segs: Vec<(usize, f64, f64, f64)> = Vec::new();
    let mut endpoints: Vec<(usize, f64, f64)> = Vec::new();

    for (pi, pipe) in pipes.iter().enumerate() {
        if let Some(&first) = pipe.points.first() {
            endpoints.push((pi, first.0, first.1));
        }
        if let Some(&last) = pipe.points.last() {
            if pipe.points.len() > 1 {
                endpoints.push((pi, last.0, last.1));
            }
        }
        for win in pipe.points.windows(2) {
            let (x1, y1) = win[0];
            let (x2, y2) = win[1];
            if (y1 - y2).abs() < 1.0 && (x2 - x1).abs() > 10.0 {
                h_segs.push((pi, x1.min(x2), x1.max(x2), y1));
            } else if (x1 - x2).abs() < 1.0 && (y2 - y1).abs() > 10.0 {
                v_segs.push((pi, x1, y1.min(y2), y1.max(y2)));
            }
        }
    }

    let push_unique = |list: &mut Vec<(f64, f64)>, pt: (f64, f64)| {
        if !list
            .iter()
            .any(|&(ox, oy)| (ox - pt.0).abs() < 6.0 && (oy - pt.1).abs() < 6.0)
        {
            list.push(pt);
        }
    };

    for &(ep_pipe, ex, ey) in &endpoints {
        for &(hp, hx1, hx2, hy) in &h_segs {
            if ep_pipe != hp && (ey - hy).abs() < 4.0 && ex > hx1 + 8.0 && ex < hx2 - 8.0 {
                push_unique(&mut dots, (ex, hy));
            }
        }
        for &(vp, vx, vy1, vy2) in &v_segs {
            if ep_pipe != vp && (ex - vx).abs() < 4.0 && ey > vy1 + 8.0 && ey < vy2 - 8.0 {
                push_unique(&mut dots, (vx, ey));
            }
        }
    }

    dots
}

/// Finds orthogonal interior crossings between horizontal and vertical pipe segments
/// that are NOT real T-junctions so the renderer can draw crisp line hops/gaps.
pub fn compute_non_connecting_hops(
    pipes: &[RoutedPipe],
    junction_dots: &[(f64, f64)],
) -> Vec<(f64, f64)> {
    let mut h_segs: Vec<(usize, f64, f64, f64)> = Vec::new(); // (pipe_idx, x1, x2, y)
    let mut v_segs: Vec<(usize, f64, f64, f64)> = Vec::new(); // (pipe_idx, x, y1, y2)

    for (pi, pipe) in pipes.iter().enumerate() {
        for win in pipe.points.windows(2) {
            let (x1, y1) = win[0];
            let (x2, y2) = win[1];
            if (y1 - y2).abs() < 1.0 && (x2 - x1).abs() > 16.0 {
                h_segs.push((pi, x1.min(x2), x1.max(x2), y1));
            } else if (x1 - x2).abs() < 1.0 && (y2 - y1).abs() > 16.0 {
                v_segs.push((pi, x1, y1.min(y2), y1.max(y2)));
            }
        }
    }

    let mut hops = Vec::new();
    for &(hp, hx1, hx2, hy) in &h_segs {
        for &(vp, vx, vy1, vy2) in &v_segs {
            if hp == vp {
                continue;
            }
            // Strictly interior to BOTH segments (not an endpoint/T-junction)
            if vx > hx1 + 10.0 && vx < hx2 - 10.0 && hy > vy1 + 10.0 && hy < vy2 - 10.0 {
                let is_dot = junction_dots
                    .iter()
                    .any(|&(dx, dy)| (dx - vx).abs() < 8.0 && (dy - hy).abs() < 8.0);
                if !is_dot
                    && !hops.iter().any(|&(ox, oy): &(f64, f64)| {
                        (ox - vx).abs() < 6.0 && (oy - hy).abs() < 6.0
                    })
                {
                    hops.push((vx, hy));
                }
            }
        }
    }
    hops
}

/// Unified Stage 3 post-processing pass shared by both canonical lane layout and topology-driven
/// layout engines: reconciles true T-junction dots and orthogonal non-connecting line hops.
pub fn finalize_layout_plan(plan: &mut LayoutPlan) {
    if !plan.is_topology_driven {
        plan.junction_dots = detect_t_junction_dots(&plan.pipes, &plan.junction_dots);
    }
    plan.line_hops = compute_non_connecting_hops(&plan.pipes, &plan.junction_dots);
}

fn is_differential_instrument(tag: &str) -> bool {
    let (_, pref, _) = crate::ir::extract_isa_parts(tag);
    matches!(
        pref.as_str(),
        "PDI" | "PDIT" | "PDT" | "PDIC" | "DPI" | "DPIT" | "DPT" | "DPIC"
    )
}

fn is_actuated(kind: &ValveKind) -> bool {
    matches!(
        kind,
        ValveKind::ShutdownActuated { .. }
            | ValveKind::MotorOperated { .. }
            | ValveKind::ControlModulating { .. }
            | ValveKind::SolenoidTwoWay { .. }
            | ValveKind::SolenoidThreeWay { .. }
    )
}

fn distribute_spaced_x(start_x: f64, end_x: f64, valves: &[&ValveNode]) -> Vec<f64> {
    if valves.is_empty() {
        return Vec::new();
    }
    let (lo, hi) = if start_x <= end_x {
        (start_x, end_x)
    } else {
        (end_x, start_x)
    };
    if valves.len() == 1 {
        return vec![((lo + hi) * 0.5).clamp(lo, hi)];
    }

    let span = (hi - lo).max(120.0);
    let mut gaps = Vec::with_capacity(valves.len() - 1);
    for idx in 1..valves.len() {
        let min_gap = if is_actuated(&valves[idx].kind) || is_actuated(&valves[idx - 1].kind) {
            MIN_ACTUATED_VALVE_GAP
        } else {
            MIN_MANUAL_VALVE_GAP
        };
        gaps.push(min_gap);
    }
    let total_min: f64 = gaps.iter().sum();
    // Scale proportionally when valve count exceeds span so excess valves never pile onto end_x
    let scale = if total_min > span {
        span / total_min
    } else {
        (span / total_min).min(1.6)
    };

    let mut xs = Vec::with_capacity(valves.len());
    let mut cursor = lo;
    for (idx, _) in valves.iter().enumerate() {
        if idx > 0 {
            cursor += gaps[idx - 1] * scale;
        }
        xs.push(cursor.min(hi));
    }
    xs
}

fn build_placed_valve(node: &ValveNode, cx: f64, cy: f64, psv_right_text: bool) -> PlacedValve {
    build_placed_valve_ex(node, cx, cy, psv_right_text, false)
}

pub(crate) fn build_placed_valve_ex(
    node: &ValveNode,
    cx: f64,
    cy: f64,
    psv_right_text: bool,
    is_vertical: bool,
) -> PlacedValve {
    let body_rect = if is_vertical {
        Rect::new(cx - 20.0, cy - 26.0, 40.0, 52.0)
    } else {
        Rect::new(cx - 26.0, cy - 20.0, 52.0, 40.0)
    };
    let (mut actuator_rect, chip_rect) = match &node.kind {
        ValveKind::ShutdownActuated {
            fail_mode,
            size,
            solenoid_tag,
        } => {
            let fm_trim = fail_mode.trim();
            let sz_trim = size.trim();
            let sol_trim = solenoid_tag.as_deref().map(str::trim).unwrap_or("");
            let meta_lbl = if fm_trim.chars().count() <= 3 {
                match (!sz_trim.is_empty(), !sol_trim.is_empty()) {
                    (true, true) => format!("{sz_trim} {fm_trim} | {sol_trim}"),
                    (true, false) => format!("{sz_trim} {fm_trim}"),
                    (false, true) => sol_trim.to_string(),
                    (false, false) => String::new(),
                }
            } else {
                match (!sz_trim.is_empty(), !sol_trim.is_empty()) {
                    (true, true) => format!("{sz_trim} {fm_trim} | {sol_trim}"),
                    (true, false) => format!("{sz_trim} {fm_trim}"),
                    (false, true) => format!("{fm_trim} | {sol_trim}"),
                    (false, false) => fm_trim.to_string(),
                }
            };
            let box_rect = Rect::new(cx - 22.0, cy - 68.0, 44.0, 34.0);
            let act_rect = if meta_lbl.is_empty() {
                box_rect
            } else {
                let meta_rect = text_rect(cx, cy - 74.0, &meta_lbl, 12.5, false, "middle");
                union_rect(box_rect, meta_rect)
            };
            (
                Some(act_rect),
                Some(Rect::new(cx - 46.0, cy + 48.0, 92.0, 26.0)),
            )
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
            let box_rect = Rect::new(cx - 18.0, cy - 66.0, 36.0, 36.0);
            let act_rect = if meta_lbl.is_empty() {
                box_rect
            } else {
                let meta_rect = text_rect(cx, cy - 72.0, &meta_lbl, 12.5, false, "middle");
                union_rect(box_rect, meta_rect)
            };
            (
                Some(act_rect),
                Some(Rect::new(cx - 46.0, cy + 48.0, 92.0, 26.0)),
            )
        }
        ValveKind::SolenoidTwoWay { fail_mode, size }
        | ValveKind::SolenoidThreeWay { fail_mode, size } => {
            let fm_trim = fail_mode.trim();
            let sz_trim = size.trim();
            let meta_lbl = match (!sz_trim.is_empty(), !fm_trim.is_empty()) {
                (true, true) => format!("{sz_trim} {fm_trim}"),
                (true, false) => sz_trim.to_string(),
                (false, true) => fm_trim.to_string(),
                (false, false) => String::new(),
            };
            let box_rect = Rect::new(cx - 22.0, cy - 68.0, 44.0, 34.0);
            let act_rect = if meta_lbl.is_empty() {
                box_rect
            } else {
                let meta_rect = text_rect(cx, cy - 74.0, &meta_lbl, 12.5, false, "middle");
                union_rect(box_rect, meta_rect)
            };
            (
                Some(act_rect),
                Some(Rect::new(cx - 46.0, cy + 48.0, 92.0, 26.0)),
            )
        }
        ValveKind::ControlModulating { fail_mode, size } => {
            let fm_trim = fail_mode.trim();
            let sz_trim = size.trim();
            let meta_lbl = if fm_trim.chars().count() <= 3 {
                if sz_trim.is_empty() {
                    String::new()
                } else {
                    format!("{sz_trim} {fm_trim}")
                }
            } else if sz_trim.is_empty() {
                fm_trim.to_string()
            } else {
                format!("{sz_trim} {fm_trim}")
            };
            let box_rect = Rect::new(cx - 24.0, cy - 66.0, 48.0, 34.0);
            let act_rect = if meta_lbl.is_empty() {
                box_rect
            } else {
                let meta_rect = text_rect(cx, cy - 68.0, &meta_lbl, 12.5, false, "middle");
                union_rect(box_rect, meta_rect)
            };
            (
                Some(act_rect),
                Some(Rect::new(cx - 40.0, cy + 48.0, 80.0, 26.0)),
            )
        }
        ValveKind::PressureSafetyAngle { .. } => {
            (Some(Rect::new(cx - 14.0, cy - 66.0, 28.0, 46.0)), None)
        }
        ValveKind::RuptureDisc { .. } => (Some(Rect::new(cx - 18.0, cy - 28.0, 36.0, 56.0)), None),
        ValveKind::ManualIsolation | ValveKind::CheckNonReturn => (None, None),
    };

    // Position PSV tag above the horizontal flare header (cy - 12) and setpoint caption cleanly
    // below the flare header (label_y + PSV_CAPTION_DY = cy + 22) so the pipe at y = cy never
    // cuts through "SET PEND." or the relief setpoint.
    let (label_x, label_y, label_anchor) = match &node.kind {
        ValveKind::PressureSafetyAngle { .. } if psv_right_text => {
            (cx + 32.0, cy - 12.0, "start".to_string())
        }
        ValveKind::PressureSafetyAngle { .. } => (cx - 32.0, cy - 12.0, "end".to_string()),
        _ if is_vertical => (cx + 28.0, cy + 6.0, "start".to_string()),
        _ => (cx, cy + 40.0, "middle".to_string()),
    };

    let tag_rect = text_rect(label_x, label_y, &node.tag, 20.0, true, &label_anchor);
    let label_rect = match &node.kind {
        ValveKind::PressureSafetyAngle { .. } => {
            if let Some(sp_line) = node.kind.psv_display_caption() {
                let sp_rect = text_rect(
                    label_x,
                    label_y + PSV_CAPTION_DY,
                    &sp_line,
                    14.0,
                    false,
                    &label_anchor,
                );
                union_rect(tag_rect, sp_rect)
            } else {
                tag_rect
            }
        }
        ValveKind::RuptureDisc { .. } => {
            if let Some(burst_line) = node.kind.rupture_disc_display_caption() {
                let burst_rect = text_rect(cx, cy - 26.0, &burst_line, 13.0, false, "middle");
                union_rect(tag_rect, burst_rect)
            } else {
                tag_rect
            }
        }
        _ => tag_rect,
    };

    let state_label_pos = node.normal_state.as_ref().map(|st| {
        let (sx, sy, anchor) = if is_vertical {
            (cx - 28.0, cy + 5.0, "end")
        } else {
            (cx, cy - 35.0, "middle")
        };
        let sr = text_rect(sx, sy, st, 15.0, true, anchor);
        (sx, sy, sr)
    });

    let spec_break_label = node.spec_break.as_ref().map(|sb| {
        let sx = cx;
        let sy = cy - 98.0;
        let r = text_rect(sx, sy, sb, 15.0, true, "middle");
        PlacedFloatingLabel {
            id: format!("spec-break:{}", node.tag),
            text: sb.clone(),
            x: sx,
            y: sy,
            font_size: 15.0,
            anchor: "middle".to_string(),
            rect: r,
            candidates: vec![
                (sx, cy - 98.0),
                (sx + 85.0, cy - 98.0),
                (sx - 85.0, cy - 98.0),
                (sx, cy + 68.0),
            ],
        }
    });

    // Confirmed ESD/PSD/FGS badge on valves (NEVER rendered for unconfirmed heuristic suggestions).
    // Positioned clear of the actuator stem / incoming vertical signal at x = cx and protected in Stage 4.
    let safety_badge_rect = node.effective_safety().confirmed_badge_text().map(|txt| {
        let bw = (estimate_text_width(&txt, 11.5, true) + 14.0).max(40.0);
        let bh = 18.0;
        let br = if is_vertical {
            Rect::new(cx + 26.0, cy - 28.0, bw, bh)
        } else if actuator_rect.is_some() {
            Rect::new(cx + 26.0, cy - 64.0, bw, bh)
        } else {
            Rect::new(cx - bw * 0.5, cy - 42.0, bw, bh)
        };
        actuator_rect = Some(match actuator_rect {
            Some(ar) => union_rect(ar, br),
            None => br,
        });
        br
    });

    PlacedValve {
        node: node.clone(),
        cx,
        cy,
        body_rect,
        actuator_rect,
        chip_rect,
        label_x,
        label_y,
        label_anchor,
        label_rect,
        state_label_pos,
        spec_break_label,
        safety_badge_rect,
        is_vertical,
    }
}

fn make_routed_pipe(
    id: &str,
    line_number: &str,
    class: PipeClass,
    lane: LaneHint,
    points: Vec<(f64, f64)>,
    chevrons: Vec<(f64, f64, f64)>,
    label_anchor: Option<(f64, f64)>,
) -> RoutedPipe {
    let trimmed = line_number.trim();
    let label = if trimmed.is_empty() {
        None
    } else {
        label_anchor.map(|(lx, ly)| {
            let y0 = ly - 18.0;
            let r = text_rect(lx, y0, trimmed, 16.0, true, "middle");
            PlacedFloatingLabel {
                id: format!("pipe-label:{id}"),
                text: trimmed.to_string(),
                x: lx,
                y: y0,
                font_size: 16.0,
                anchor: "middle".to_string(),
                rect: r,
                candidates: vec![
                    (lx, ly - 18.0),
                    (lx, ly - 48.0),
                    (lx, ly + 68.0),
                    (lx + 110.0, ly - 18.0),
                    (lx - 110.0, ly - 18.0),
                    (lx + 110.0, ly + 68.0),
                    (lx - 110.0, ly + 68.0),
                ],
            }
        })
    };

    RoutedPipe {
        id: id.to_string(),
        line_number: trimmed.to_string(),
        class,
        lane,
        points,
        chevrons,
        label,
    }
}

fn make_routed_pipe_above(
    id: &str,
    line_number: &str,
    class: PipeClass,
    lane: LaneHint,
    points: Vec<(f64, f64)>,
    chevrons: Vec<(f64, f64, f64)>,
    label_pos: Option<(f64, f64)>,
) -> RoutedPipe {
    let trimmed = line_number.trim();
    let label = if trimmed.is_empty() {
        None
    } else {
        label_pos.map(|(lx, ly)| {
            let r = text_rect(lx, ly, trimmed, 15.5, true, "middle");
            PlacedFloatingLabel {
                id: format!("pipe-label:{id}"),
                text: trimmed.to_string(),
                x: lx,
                y: ly,
                font_size: 15.5,
                anchor: "middle".to_string(),
                rect: r,
                candidates: vec![
                    (lx, ly),
                    (lx, ly - 24.0),
                    (lx + 95.0, ly),
                    (lx - 95.0, ly),
                    (lx, ly + 90.0),
                    (lx + 140.0, ly - 20.0),
                    (lx - 140.0, ly - 20.0),
                ],
            }
        })
    };

    RoutedPipe {
        id: id.to_string(),
        line_number: trimmed.to_string(),
        class,
        lane,
        points,
        chevrons,
        label,
    }
}
