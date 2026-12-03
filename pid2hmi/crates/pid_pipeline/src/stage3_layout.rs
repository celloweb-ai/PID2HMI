//! Stage 3 — 4K ISA-101 Spatial Normalization Engine (`3840 × 2160`).
//!
//! Normalizes any semantic `HmiModel` into a clean control-room layout with left-to-right flow,
//! fixed canonical horizontal Y-lanes, dynamic functional zones, guaranteed element spacing,
//! and 90° Manhattan orthogonal pipe & control-signal routing.

use crate::ir::{
    AttachmentRef, ConnectorDirection, EquipmentKind, EquipmentNode, FlowElementNode, HmiModel,
    InstrumentNode, LaneHint, NavPackageNode, OffPageConnector, PipeClass, ValveKind, ValveNode,
    ZoneHint,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const CANVAS_W: f64 = 3840.0;
pub const CANVAS_H: f64 = 2160.0;

pub const HEADER_H: f64 = 104.0;
pub const OUTER_MARGIN: f64 = 40.0;
pub const ZONE_GUTTER: f64 = 30.0;

// Canonical Y-lanes (Stage 3 specification)
pub const Y_FLARE: f64 = 215.0;
pub const Y_RECYCLE: f64 = 570.0;
pub const Y_MAIN: f64 = 1120.0;
pub const Y_EQUIP: f64 = 1365.0;
pub const Y_DRAIN_1: f64 = 1520.0;
pub const Y_DRAIN_2: f64 = 1790.0;
pub const Y_DRAIN_3: f64 = 1960.0;

// Fixed connector horizontal bounds
pub const X_IN_START: f64 = 40.0;
pub const W_IN_CONN: f64 = 425.0;
pub const X_IN_END: f64 = X_IN_START + W_IN_CONN; // 465.0

pub const X_OUT_START: f64 = 3340.0;
pub const W_OUT_CONN: f64 = 460.0; // ends at 3800.0

// Minimum spacing guarantees
pub const MIN_ACTUATED_VALVE_GAP: f64 = 170.0;
pub const MIN_MANUAL_VALVE_GAP: f64 = 95.0;
pub const DATA_BOX_W: f64 = 220.0;
pub const DATA_BOX_H: f64 = 124.0;
pub const MIN_DATA_BOX_GAP: f64 = 18.0;
pub const MIN_MOTOR_LATERAL_GAP: f64 = 35.0;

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
    pub tap_point: (f64, f64),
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
}

/// Estimates text bounding width using realistic sans-serif glyph metrics.
pub fn estimate_text_width(text: &str, font_size: f64, bold: bool) -> f64 {
    let factor = if bold { 0.62 } else { 0.56 };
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

/// Produces strictly orthogonal 90° Manhattan path points between two endpoints via optional waypoints.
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
            // Break diagonal cleanly into horizontal then vertical 90° bend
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

fn build_zones() -> Vec<ZoneBox> {
    let top_y = HEADER_H + 28.0; // 132
    let top_h = 618.0; // ends at 750
    let mid_y = top_y + top_h + 35.0; // 785
    let bot_y_end = CANVAS_H - OUTER_MARGIN; // 2120

    let col1_x = OUTER_MARGIN; // 40
    let col1_w = 1000.0; // ends 1040
    let col2_x = col1_x + col1_w + ZONE_GUTTER; // 1070
    let col2_w = 1020.0; // ends 2090
    let col3_x = col2_x + col2_w + ZONE_GUTTER; // 2120
    let col3_w = (CANVAS_W - OUTER_MARGIN) - col3_x; // 1680 (ends 3800)

    let main_h = 855.0; // 785..1640
    let specs_y = mid_y + main_h + ZONE_GUTTER; // 1670
    let specs_h = bot_y_end - specs_y; // 450

    vec![
        ZoneBox {
            id: "zone-top-left".to_string(),
            hint: ZoneHint::TopLeft,
            title: "AUXILIARIES & CONDITION MONITORING".to_string(),
            rect: Rect::new(col1_x, top_y, col1_w, top_h),
        },
        ZoneBox {
            id: "zone-top-mid".to_string(),
            hint: ZoneHint::TopMid,
            title: "SEAL OIL / LUBE & OVERPRESSURE RELIEF".to_string(),
            rect: Rect::new(col2_x, top_y, col2_w, top_h),
        },
        ZoneBox {
            id: "zone-top-right".to_string(),
            hint: ZoneHint::TopRight,
            title: "MINIMUM FLOW / RECYCLE CONTROL".to_string(),
            rect: Rect::new(col3_x, top_y, col3_w, top_h),
        },
        ZoneBox {
            id: "zone-main-process".to_string(),
            hint: ZoneHint::MainProcess,
            title: "SUCTION, FILTRATION & PRIMARY EQUIPMENT".to_string(),
            rect: Rect::new(col1_x, mid_y, col1_w + ZONE_GUTTER + col2_w, main_h),
        },
        ZoneBox {
            id: "zone-discharge-drains".to_string(),
            hint: ZoneHint::DischargeDrains,
            title: "DISCHARGE, METERING & DRAINAGE".to_string(),
            rect: Rect::new(col3_x, mid_y, col3_w, bot_y_end - mid_y),
        },
        ZoneBox {
            id: "zone-design-specs".to_string(),
            hint: ZoneHint::BottomLeft,
            title: "DESIGN BASIS & INTERLOCK SUMMARY".to_string(),
            rect: Rect::new(col1_x, specs_y, col1_w + ZONE_GUTTER + col2_w, specs_h),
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
    let zones = build_zones();
    let z_top_left = find_zone(&zones, ZoneHint::TopLeft);
    let z_top_mid = find_zone(&zones, ZoneHint::TopMid);
    let z_top_right = find_zone(&zones, ZoneHint::TopRight);
    let z_main = find_zone(&zones, ZoneHint::MainProcess);
    let z_disch = find_zone(&zones, ZoneHint::DischargeDrains);
    let z_specs = find_zone(&zones, ZoneHint::BottomLeft);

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
        while used.iter().any(|&y| (y - cy).abs() < 88.0) {
            cy += 96.0;
        }
        used.push(cy);
        let h = 76.0;
        let (x, w, anchor_x) = match conn.direction {
            ConnectorDirection::Inbound => (X_IN_START, W_IN_CONN, X_IN_END),
            ConnectorDirection::Outbound => (X_OUT_START, W_OUT_CONN, X_OUT_START),
        };
        let rect = Rect::new(x, cy - h * 0.5, w, h);
        // Sheet badge placed in bottom-right quadrant (Stage 4 rule)
        let badge_w = 78.0;
        let badge_h = 26.0;
        let badge_rect = Rect::new(
            rect.max_x() - badge_w - 14.0,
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

    // 2. Place Equipment (primary pump + motor at Y_EQUIP=1365, duplex filter on Y_MAIN, aux vessel in top-mid)
    let mut equipment = Vec::new();
    let mut primary_suction_x = 1280.0;
    let mut primary_discharge_x = 1420.0;
    let mut primary_motor_max_x = 1695.0;
    let mut primary_equip_text = Rect::new(1235.0, 1432.0, 465.0, 62.0);
    let mut primary_equip_bottom = (1350.0, 1420.0);
    let mut duplex_filter_x: Option<f64> = None;
    let mut aux_vessel_rect: Option<Rect> = None;

    for eq in &model.equipment {
        if eq.is_primary || eq.kind == EquipmentKind::CentrifugalPump {
            let body_rect = Rect::new(1240.0, Y_EQUIP - 55.0, 220.0, 110.0);
            let motor_rect = eq
                .motor_tag
                .as_ref()
                .map(|_| Rect::new(1505.0, Y_EQUIP - 53.0, 190.0, 106.0));
            let right_edge = motor_rect.map(|r| r.max_x()).unwrap_or(body_rect.max_x());
            let title_w = estimate_text_width(&eq.tag, 28.0, true)
                .max(estimate_text_width(&eq.subtitle, 15.0, false))
                .max(right_edge - body_rect.min_x());
            let text_rect = Rect::new(body_rect.min_x(), body_rect.max_y() + 14.0, title_w, 60.0);

            primary_suction_x = body_rect.min_x() + 40.0; // 1280
            primary_discharge_x = body_rect.max_x() - 40.0; // 1420
            primary_motor_max_x = right_edge;
            primary_equip_text = text_rect;
            primary_equip_bottom = (body_rect.cx(), body_rect.max_y());

            equipment.push(PlacedEquipment {
                node: eq.clone(),
                body_rect,
                motor_rect,
                text_rect,
                suction_x: primary_suction_x,
                discharge_x: primary_discharge_x,
            });
        } else if eq.kind == EquipmentKind::DuplexFilter {
            let cx = 965.0;
            let body_rect = Rect::new(cx - 55.0, Y_MAIN - 46.0, 110.0, 92.0);
            let text_rect = Rect::new(cx - 85.0, body_rect.max_y() + 10.0, 170.0, 44.0);
            duplex_filter_x = Some(cx);
            equipment.push(PlacedEquipment {
                node: eq.clone(),
                body_rect,
                motor_rect: None,
                text_rect,
                suction_x: body_rect.min_x(),
                discharge_x: body_rect.max_x(),
            });
        } else {
            // Vertical vessel / aux package in top_mid
            let body_rect = Rect::new(z_top_mid.min_x() + 95.0, 345.0, 112.0, 210.0);
            let text_rect = Rect::new(
                body_rect.min_x() - 35.0,
                body_rect.max_y() + 12.0,
                220.0,
                44.0,
            );
            aux_vessel_rect = Some(body_rect);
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

    // 3. Place Navigation / Aux Packages (VMS in top-left, MCC/PSD strictly >= motor.max_x + 35)
    let mut nav_packages = Vec::new();
    let mut top_left_nav_end_x = z_top_left.min_x() + 30.0;
    for pkg in &model.nav_packages {
        let rect = if pkg.is_motor_panel {
            let x =
                (primary_motor_max_x + MIN_MOTOR_LATERAL_GAP + 20.0).min(z_main.max_x() - 310.0);
            Rect::new(x, Y_EQUIP - 66.0, 290.0, 148.0)
        } else {
            let x = z_top_left.min_x() + 30.0;
            top_left_nav_end_x = x + 360.0 + 30.0;
            Rect::new(x, 340.0, 360.0, 152.0)
        };
        nav_packages.push(PlacedNavPackage {
            node: pkg.clone(),
            rect,
        });
    }

    // 4. Partition & Distribute Valves + Flow Elements along Y-lanes with guaranteed spacing
    let mut valves = Vec::new();
    let mut flow_elements = Vec::new();
    let mut valve_pos_by_tag: HashMap<String, (f64, f64)> = HashMap::new();

    // 4a. Main Suction (between X_IN_END=465 and primary_suction_x=1280) vs Main Discharge (between z_disch.min_x+80 and X_OUT_START-60)
    let mut main_valves: Vec<&ValveNode> = model
        .valves
        .iter()
        .filter(|v| v.lane_hint == LaneHint::Main)
        .collect();
    main_valves.sort_by_key(|v| v.order);

    let mut suction_valves = Vec::new();
    let mut discharge_valves = Vec::new();
    for (idx, v) in main_valves.iter().enumerate() {
        let is_disch = matches!(v.kind, ValveKind::CheckNonReturn)
            || v.line_ref.to_ascii_uppercase().contains("DISCH")
            || v.line_ref.to_ascii_uppercase().contains("F38")
            || (!suction_valves.is_empty() && idx >= main_valves.len() / 2);
        if is_disch {
            discharge_valves.push(*v);
        } else {
            suction_valves.push(*v);
        }
    }

    // Place suction valves avoiding duplex filter at x=965 if present
    let suction_slots: Vec<f64> = if let Some(fx) = duplex_filter_x {
        if suction_valves.len() <= 3 {
            vec![570.0, 760.0, fx + 175.0]
        } else {
            distribute_spaced_x(
                535.0,
                primary_suction_x - 75.0,
                &suction_valves,
                Some((fx - 85.0, fx + 85.0)),
            )
        }
    } else {
        distribute_spaced_x(545.0, primary_suction_x - 85.0, &suction_valves, None)
    };
    for (v, &cx) in suction_valves.iter().zip(suction_slots.iter()) {
        let pv = build_placed_valve(v, cx, Y_MAIN, false);
        valve_pos_by_tag.insert(v.tag.clone(), (cx, Y_MAIN));
        valves.push(pv);
    }

    // Main discharge valves + flow elements in zone-discharge-drains (x: 2240..3250)
    let mut disch_fe: Vec<&FlowElementNode> = model
        .flow_elements
        .iter()
        .filter(|f| f.lane_hint == LaneHint::Main)
        .collect();
    disch_fe.sort_by_key(|f| f.order);

    let disch_start = z_disch.min_x() + 170.0; // 2290 (leaves room for recycle riser at 2170)
    let disch_end = X_OUT_START - 120.0; // 3220
    let total_disch_items = discharge_valves.len() + disch_fe.len();
    if total_disch_items > 0 {
        let step = ((disch_end - disch_start) / (total_disch_items.max(1) as f64))
            .max(MIN_ACTUATED_VALVE_GAP);
        // Interleave valves and FE by order
        #[derive(Clone, Copy)]
        enum DischItem<'a> {
            V(&'a ValveNode),
            F(&'a FlowElementNode),
        }
        let mut combined: Vec<(u32, DischItem<'_>)> = Vec::new();
        for v in &discharge_valves {
            combined.push((v.order * 2, DischItem::V(v)));
        }
        for f in &disch_fe {
            combined.push((f.order * 2 + 1, DischItem::F(f)));
        }
        combined.sort_by_key(|(ord, _)| *ord);

        let mut cursor_x = disch_start;
        for (_, item) in combined {
            let cx = cursor_x.min(disch_end);
            match item {
                DischItem::V(v) => {
                    let pv = build_placed_valve(v, cx, Y_MAIN, false);
                    valve_pos_by_tag.insert(v.tag.clone(), (cx, Y_MAIN));
                    valves.push(pv);
                    cursor_x += if is_actuated(&v.kind) {
                        step.max(MIN_ACTUATED_VALVE_GAP)
                    } else {
                        step.max(MIN_MANUAL_VALVE_GAP + 55.0)
                    };
                }
                DischItem::F(f) => {
                    flow_elements.push(PlacedFlowElement {
                        node: f.clone(),
                        cx,
                        cy: Y_MAIN,
                        rect: Rect::new(cx - 26.0, Y_MAIN - 30.0, 52.0, 60.0),
                    });
                    cursor_x += step.max(145.0);
                }
            }
        }
    }

    // 4b. Recycle lane (Y_RECYCLE = 570, x: 2260..3240 inside zone-top-right)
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

    let mut rec_cursor = z_top_right.min_x() + 145.0; // 2265
    for f in &rec_fe {
        flow_elements.push(PlacedFlowElement {
            node: (*f).clone(),
            cx: rec_cursor,
            cy: Y_RECYCLE,
            rect: Rect::new(rec_cursor - 26.0, Y_RECYCLE - 30.0, 52.0, 60.0),
        });
        rec_cursor += 155.0;
    }
    let rec_avail = (X_OUT_START - 120.0 - rec_cursor).max(200.0);
    let rec_step = if rec_valves.len() > 1 {
        (rec_avail / ((rec_valves.len() - 1) as f64)).max(MIN_ACTUATED_VALVE_GAP + 20.0)
    } else {
        220.0
    };
    for v in &rec_valves {
        let cx = rec_cursor.min(X_OUT_START - 120.0);
        let pv = build_placed_valve(v, cx, Y_RECYCLE, false);
        valve_pos_by_tag.insert(v.tag.clone(), (cx, Y_RECYCLE));
        valves.push(pv);
        rec_cursor += if is_actuated(&v.kind) {
            rec_step.max(MIN_ACTUATED_VALVE_GAP + 30.0)
        } else {
            rec_step.max(150.0)
        };
    }

    // 4c. Flare / PSV lane (Y_FLARE = 215)
    let mut flare_valves: Vec<&ValveNode> = model
        .valves
        .iter()
        .filter(|v| v.lane_hint == LaneHint::Flare)
        .collect();
    flare_valves.sort_by_key(|v| v.order);
    let mut psv_x_opt: Option<f64> = None;
    for (idx, v) in flare_valves.iter().enumerate() {
        let is_psv = matches!(v.kind, ValveKind::PressureSafetyAngle { .. });
        let cx = if is_psv {
            let x = z_top_mid.max_x() - 220.0; // 1870 (to the right of ZZZ/instruments in top-mid)
            psv_x_opt = Some(x);
            x
        } else {
            z_top_right.min_x() + 340.0 + (idx as f64) * 200.0
        };
        // Check if there is equipment/zone content to the left of PSV -> Stage 4 rule puts text to the right
        let has_left_content =
            is_psv && (aux_vessel_rect.is_some() || z_top_left.rect_right_before(cx));
        let pv = build_placed_valve(v, cx, Y_FLARE, has_left_content);
        valve_pos_by_tag.insert(v.tag.clone(), (cx, Y_FLARE));
        valves.push(pv);
    }

    // 4d. Drain lanes (Y_DRAIN_1 = 1520, Y_DRAIN_2 = 1790, Y_DRAIN_3 = 1960)
    for (lane, lane_val) in [
        (LaneHint::Drain1, Y_DRAIN_1),
        (LaneHint::Drain2, Y_DRAIN_2),
        (LaneHint::Drain3, Y_DRAIN_3),
    ] {
        let mut d_valves: Vec<&ValveNode> = model
            .valves
            .iter()
            .filter(|v| v.lane_hint == lane)
            .collect();
        d_valves.sort_by_key(|v| v.order);
        let mut dx = z_disch.min_x() + 480.0;
        for v in d_valves {
            let pv = build_placed_valve(v, dx, lane_val, false);
            valve_pos_by_tag.insert(v.tag.clone(), (dx, lane_val));
            valves.push(pv);
            dx += 190.0;
        }
    }

    // 5. Place Instruments (`data_box` 210×124, gap >= 18px, never crossing vertical zone dividers!)
    let mut instruments = Vec::new();
    let mut inst_rect_by_tag: HashMap<String, Rect> = HashMap::new();

    // Group instruments by attachment bucket
    let mut g_suction = Vec::new();
    let mut g_discharge = Vec::new();
    let mut g_recycle = Vec::new();
    let mut g_top_left = Vec::new();
    let mut g_top_mid = Vec::new();

    for inst in &model.instruments {
        match &inst.attached_to {
            AttachmentRef::MainSuction | AttachmentRef::Equipment { .. } => g_suction.push(inst),
            AttachmentRef::MainDischarge => g_discharge.push(inst),
            AttachmentRef::RecycleLine => g_recycle.push(inst),
            AttachmentRef::AuxZone {
                zone: ZoneHint::TopLeft,
            } => g_top_left.push(inst),
            AttachmentRef::AuxZone {
                zone: ZoneHint::TopMid,
            }
            | AttachmentRef::FlareLine => g_top_mid.push(inst),
            _ => g_discharge.push(inst),
        }
    }

    // Helper to lay out a horizontal row of instrument data boxes strictly inside [min_x, max_x]
    let mut place_group = |group: &[&InstrumentNode],
                           start_x: f64,
                           min_x: f64,
                           max_x: f64,
                           row_y: f64,
                           tap_y: f64| {
        if group.is_empty() {
            return;
        }
        let avail_w = (max_x - start_x).max(DATA_BOX_W);
        let per_row = ((avail_w + MIN_DATA_BOX_GAP) / (DATA_BOX_W + MIN_DATA_BOX_GAP))
            .floor()
            .max(1.0) as usize;
        for (i, inst) in group.iter().enumerate() {
            let row = i / per_row;
            let col = i % per_row;
            let x = (start_x + (col as f64) * (DATA_BOX_W + 26.0))
                .clamp(min_x, (max_x - DATA_BOX_W).max(min_x));
            let y = row_y + (row as f64) * (DATA_BOX_H + 18.0);
            let rect = Rect::new(x, y, DATA_BOX_W, DATA_BOX_H);
            inst_rect_by_tag.insert(inst.tag.clone(), rect);
            instruments.push(PlacedInstrument {
                node: (*inst).clone(),
                rect,
                tap_point: (rect.cx(), tap_y),
                zone_bounds: (min_x, max_x),
            });
        }
    };

    // Top-left instruments (to the right of VMS panel, strictly inside zone-top-left)
    place_group(
        &g_top_left,
        top_left_nav_end_x.max(z_top_left.min_x() + 420.0),
        z_top_left.min_x() + 24.0,
        z_top_left.max_x() - 24.0,
        352.0,
        352.0,
    );

    // Top-mid instruments (to the right of ZZZ vessel, strictly left of PSV at ~1870)
    let top_mid_start = aux_vessel_rect
        .map(|r| r.max_x() + 65.0)
        .unwrap_or(z_top_mid.min_x() + 40.0);
    let top_mid_limit = psv_x_opt
        .map(|px| px - 70.0)
        .unwrap_or(z_top_mid.max_x() - 24.0);
    place_group(
        &g_top_mid,
        top_mid_start,
        z_top_mid.min_x() + 24.0,
        top_mid_limit,
        365.0,
        425.0,
    );

    // Recycle instruments (above Y_RECYCLE=570 inside zone-top-right, leaving headroom below Y_FLARE=215)
    place_group(
        &g_recycle,
        z_top_right.min_x() + 70.0,
        z_top_right.min_x() + 24.0,
        X_OUT_START - 40.0,
        305.0,
        Y_RECYCLE,
    );

    // Suction instruments (above Y_MAIN=1120 inside zone-main-process, leaving space above actuators)
    place_group(
        &g_suction,
        X_IN_END + 60.0,
        z_main.min_x() + 24.0,
        z_main.max_x() - 24.0,
        835.0,
        Y_MAIN,
    );

    // Discharge instruments (above Y_MAIN=1120 inside zone-discharge-drains, never crossing left divider 2120)
    place_group(
        &g_discharge,
        z_disch.min_x() + 105.0,
        z_disch.min_x() + 24.0,
        X_OUT_START - 40.0,
        835.0,
        Y_MAIN,
    );

    // 6. Route Orthogonal Manhattan Pipes (strictly 90° + drain bypass around primary equipment text)
    let mut pipes = Vec::new();
    let recycle_tee_x = z_disch.min_x() + 55.0; // 2175

    // Main Suction pipe: X_IN_END -> primary_suction_x -> down to pump N1
    let main_suction_ln = model
        .pipes
        .iter()
        .find(|p| p.lane_hint == LaneHint::Main && p.id.contains("suction"))
        .or_else(|| model.pipes.iter().find(|p| p.lane_hint == LaneHint::Main))
        .map(|p| p.line_number.clone())
        .unwrap_or_else(|| "12\"-PO-121101-A15".to_string());
    let suction_pts = route_manhattan(&[
        (X_IN_END, Y_MAIN),
        (primary_suction_x, Y_MAIN),
        (primary_suction_x, Y_EQUIP - 55.0),
    ]);
    pipes.push(make_routed_pipe(
        "pipe-main-suction",
        &main_suction_ln,
        PipeClass::MainProcess,
        LaneHint::Main,
        suction_pts,
        vec![(505.0, Y_MAIN, 0.0), (860.0, Y_MAIN, 0.0)],
        Some((665.0, Y_MAIN)),
    ));

    // Main Discharge pipe: pump N2 -> up to Y_MAIN -> X_OUT_START
    let main_disch_ln = model
        .pipes
        .iter()
        .find(|p| {
            p.lane_hint == LaneHint::Main && (p.id.contains("discharge") || p.id.contains("out"))
        })
        .map(|p| p.line_number.clone())
        .unwrap_or_else(|| "10\"-PO-121105-F38".to_string());
    let disch_pts = route_manhattan(&[
        (primary_discharge_x, Y_EQUIP - 55.0),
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
            (1780.0, Y_MAIN, 0.0),
            (2225.0, Y_MAIN, 0.0),
            (3260.0, Y_MAIN, 0.0),
        ],
        Some((1780.0, Y_MAIN)),
    ));

    // Recycle branch pipe: tee on discharge (recycle_tee_x, Y_MAIN) -> up to Y_RECYCLE -> X_OUT_START
    if model
        .connectors
        .iter()
        .any(|c| c.lane_hint == LaneHint::Recycle)
        || !rec_valves.is_empty()
    {
        let rec_ln = model
            .pipes
            .iter()
            .find(|p| p.lane_hint == LaneHint::Recycle)
            .map(|p| p.line_number.clone())
            .unwrap_or_else(|| "4\"-PO-121110-F38".to_string());
        let rec_pts = route_manhattan(&[
            (recycle_tee_x, Y_MAIN),
            (recycle_tee_x, Y_RECYCLE),
            (X_OUT_START, Y_RECYCLE),
        ]);
        pipes.push(make_routed_pipe(
            "pipe-recycle",
            &rec_ln,
            PipeClass::MainProcess,
            LaneHint::Recycle,
            rec_pts,
            vec![(2175.0, 820.0, -90.0), (3255.0, Y_RECYCLE, 0.0)],
            Some((2530.0, Y_RECYCLE)),
        ));
    }

    // Seal/Lube supply inbound -> ZZZ vessel (if present)
    if let Some(vessel) = aux_vessel_rect {
        let supply_pts = route_manhattan(&[
            (X_IN_END, Y_FLARE),
            (vessel.cx(), Y_FLARE),
            (vessel.cx(), vessel.min_y()),
        ]);
        pipes.push(make_routed_pipe(
            "pipe-aux-lube-supply",
            "1.5\"-LO-121140-A15",
            PipeClass::AuxReliefLube,
            LaneHint::Flare,
            supply_pts,
            vec![(760.0, Y_FLARE, 0.0)],
            Some((760.0, Y_FLARE)),
        ));
        // Seal oil tie from bottom of ZZZ down toward pump area (routed cleanly without touching boxes)
        let seal_tie = route_manhattan(&[
            (vessel.cx(), vessel.max_y()),
            (vessel.cx(), 670.0),
            (primary_suction_x + 45.0, 670.0),
            (primary_suction_x + 45.0, Y_EQUIP - 55.0),
        ]);
        pipes.push(make_routed_pipe(
            "pipe-seal-flush",
            "1\"-LO-121141-A15",
            PipeClass::AuxReliefLube,
            LaneHint::Flare,
            seal_tie,
            vec![(1275.0, 670.0, 0.0)],
            None,
        ));
    }

    // Flare relief line: discharge riser tap -> PSV -> X_OUT_START at Y_FLARE
    if let Some(psv_x) = psv_x_opt {
        let flare_ln = model
            .pipes
            .iter()
            .find(|p| p.lane_hint == LaneHint::Flare)
            .map(|p| p.line_number.clone())
            .unwrap_or_else(|| "3\"-FL-121120-A15".to_string());
        // Vertical riser up into bottom of angled PSV from main discharge
        let psv_inlet = route_manhattan(&[(psv_x, Y_MAIN), (psv_x, Y_FLARE + 24.0)]);
        pipes.push(make_routed_pipe(
            "pipe-psv-inlet",
            &flare_ln,
            PipeClass::AuxReliefLube,
            LaneHint::Flare,
            psv_inlet,
            vec![(psv_x, 660.0, -90.0)],
            None,
        ));
        let flare_out = route_manhattan(&[(psv_x + 24.0, Y_FLARE), (X_OUT_START, Y_FLARE)]);
        pipes.push(make_routed_pipe(
            "pipe-flare-out",
            &flare_ln,
            PipeClass::AuxReliefLube,
            LaneHint::Flare,
            flare_out,
            vec![(2920.0, Y_FLARE, 0.0)],
            Some((2860.0, Y_FLARE)),
        ));
    }

    // Drain lines — strictly bypassing primary_equip_text (left of min_x - 30 and below max_y + 25)
    let bypass_x_outer = (primary_equip_text.min_x() - 45.0).min(1185.0);
    let bypass_x_inner = bypass_x_outer - 38.0; // 1147
    let bypass_y_below = (primary_equip_text.max_y() + 28.0).max(Y_DRAIN_1);

    let drain_specs = [
        (
            LaneHint::Drain1,
            Y_DRAIN_1,
            "2\"-DC-121131-A15",
            "pipe-drain-1",
        ),
        (
            LaneHint::Drain2,
            Y_DRAIN_2,
            "2\"-DO-121132-A15",
            "pipe-drain-2",
        ),
        (
            LaneHint::Drain3,
            Y_DRAIN_3,
            "1.5\"-DF-121133-A15",
            "pipe-drain-3",
        ),
    ];
    for (idx, (lane, dy, default_ln, pid)) in drain_specs.iter().enumerate() {
        let has_lane = model.connectors.iter().any(|c| c.lane_hint == *lane)
            || model.pipes.iter().any(|p| p.lane_hint == *lane);
        if !has_lane {
            continue;
        }
        let ln = model
            .pipes
            .iter()
            .find(|p| p.lane_hint == *lane)
            .map(|p| p.line_number.clone())
            .unwrap_or_else(|| (*default_ln).to_string());
        let pts = match idx {
            0 => {
                // Closed Drain: drops from discharge line just inside zone-discharge-drains down to Y_DRAIN_1
                route_manhattan(&[
                    (z_disch.min_x() + 120.0, Y_MAIN),
                    (z_disch.min_x() + 120.0, *dy),
                    (X_OUT_START, *dy),
                ])
            }
            1 => {
                // Open Hazardous Drain: from Duplex Filter (or suction) bypassing left of equip_text to Y_DRAIN_2
                let src_x = duplex_filter_x.unwrap_or(bypass_x_outer);
                route_manhattan(&[
                    (src_x, Y_MAIN + 46.0),
                    (src_x, bypass_y_below + 55.0),
                    (bypass_x_outer, bypass_y_below + 55.0),
                    (bypass_x_outer, *dy),
                    (X_OUT_START, *dy),
                ])
            }
            _ => {
                // Casing Drain: from primary equipment bottom -> left around equip_text.min_x - 30 -> down below equip_text.max_y + 25 -> Y_DRAIN_3
                route_manhattan(&[
                    (primary_equip_bottom.0, primary_equip_bottom.1),
                    (primary_equip_bottom.0, primary_equip_bottom.1 + 10.0),
                    (bypass_x_inner, primary_equip_bottom.1 + 10.0),
                    (bypass_x_inner, *dy),
                    (X_OUT_START, *dy),
                ])
            }
        };
        pipes.push(make_routed_pipe(
            pid,
            &ln,
            PipeClass::Drain,
            *lane,
            pts,
            vec![(2980.0, *dy, 0.0)],
            Some((2950.0, *dy)),
        ));
    }

    // 7. Route Control Signals (FIC -> FV): drop cleanly from controller bottom to y = valve_cy - 48
    // and enter laterally into actuator dome without crossing neighboring instrument boxes or valve tags
    let mut signals = Vec::new();
    for sig in &model.control_signals {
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
            let drop_x = if inst_r.cx() <= vx {
                inst_r.max_x() - 28.0
            } else {
                inst_r.min_x() + 28.0
            };
            let pts = route_manhattan(&[
                (drop_x, inst_r.max_y()),
                (drop_x, dome_y),
                (dome_side_x, dome_y),
            ]);
            signals.push(RoutedSignal {
                from_tag: sig.from_tag.clone(),
                to_tag: sig.to_tag.clone(),
                is_psd: sig.is_psd,
                points: pts,
            });
        }
    }

    // Also route impulse/tap signals for each instrument to its attached process line
    for inst in &instruments {
        if (inst.tap_point.1 - inst.rect.max_y()).abs() > 8.0
            && inst.tap_point.1 > inst.rect.max_y()
        {
            signals.push(RoutedSignal {
                from_tag: inst.node.tag.clone(),
                to_tag: "PROCESS_LINE".to_string(),
                is_psd: inst.node.is_psd,
                points: vec![(inst.rect.cx(), inst.rect.max_y()), inst.tap_point],
            });
        }
    }

    // 8. Design Specifications panel strictly inside left portion of zone-design-specs (leaving drain bypass corridor clear)
    let specs_panel = SpecsPanelLayout {
        rect: Rect::new(
            z_specs.min_x() + 28.0,
            z_specs.min_y() + 54.0,
            (bypass_x_inner - z_specs.min_x() - 78.0).clamp(720.0, 1020.0),
            z_specs.h - 82.0,
        ),
        rows: model.design_specs.clone(),
    };

    LayoutPlan {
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
    }
}

trait ZoneHelper {
    fn rect_right_before(&self, x: f64) -> bool;
}
impl ZoneHelper for Rect {
    fn rect_right_before(&self, x: f64) -> bool {
        self.max_x() < x
    }
}

fn is_actuated(kind: &ValveKind) -> bool {
    matches!(
        kind,
        ValveKind::ShutdownActuated { .. } | ValveKind::ControlModulating { .. }
    )
}

fn distribute_spaced_x(
    start_x: f64,
    end_x: f64,
    valves: &[&ValveNode],
    avoid_band: Option<(f64, f64)>,
) -> Vec<f64> {
    if valves.is_empty() {
        return Vec::new();
    }
    let mut xs = Vec::with_capacity(valves.len());
    let span = (end_x - start_x).max(120.0);
    let step = if valves.len() > 1 {
        span / ((valves.len() - 1) as f64)
    } else {
        0.0
    };
    let mut cursor = start_x;
    for (idx, v) in valves.iter().enumerate() {
        if idx > 0 {
            let min_gap = if is_actuated(&v.kind) || is_actuated(&valves[idx - 1].kind) {
                MIN_ACTUATED_VALVE_GAP
            } else {
                MIN_MANUAL_VALVE_GAP
            };
            cursor = (cursor + step.max(min_gap)).min(end_x);
        }
        if let Some((a0, a1)) = avoid_band {
            if cursor >= a0 && cursor <= a1 {
                cursor = (a1 + 45.0).min(end_x);
            }
        }
        xs.push(cursor);
    }
    xs
}

fn build_placed_valve(node: &ValveNode, cx: f64, cy: f64, psv_right_text: bool) -> PlacedValve {
    let body_rect = Rect::new(cx - 26.0, cy - 20.0, 52.0, 40.0);
    let (actuator_rect, chip_rect) = match &node.kind {
        ValveKind::ShutdownActuated { .. } => (
            Some(Rect::new(cx - 22.0, cy - 68.0, 44.0, 34.0)),
            Some(Rect::new(cx - 46.0, cy + 46.0, 92.0, 26.0)),
        ),
        ValveKind::ControlModulating { .. } => (
            Some(Rect::new(cx - 24.0, cy - 66.0, 48.0, 34.0)),
            Some(Rect::new(cx - 40.0, cy + 46.0, 80.0, 26.0)),
        ),
        ValveKind::PressureSafetyAngle { .. } => {
            (Some(Rect::new(cx - 14.0, cy - 66.0, 28.0, 46.0)), None)
        }
        ValveKind::ManualIsolation | ValveKind::CheckNonReturn => (None, None),
    };

    let (label_x, label_y, label_anchor) = match &node.kind {
        ValveKind::PressureSafetyAngle { .. } if psv_right_text => {
            (cx + 28.0, cy - 34.0, "start".to_string())
        }
        ValveKind::PressureSafetyAngle { .. } => (cx - 28.0, cy - 34.0, "end".to_string()),
        _ => (cx, cy + 38.0, "middle".to_string()),
    };

    let label_rect = text_rect(label_x, label_y, &node.tag, 20.0, true, &label_anchor);

    let state_label_pos = node.normal_state.as_ref().map(|st| {
        let sx = cx;
        let sy = cy - 35.0;
        let sr = text_rect(sx, sy, st, 15.0, true, "middle");
        (sx, sy, sr)
    });

    let spec_break_label = node.spec_break.as_ref().map(|sb| {
        let sx = cx;
        let sy = cy - 78.0;
        let r = text_rect(sx, sy, sb, 15.0, true, "middle");
        PlacedFloatingLabel {
            id: format!("spec-break-{}", node.tag),
            text: sb.clone(),
            x: sx,
            y: sy,
            font_size: 15.0,
            anchor: "middle".to_string(),
            rect: r,
            candidates: vec![
                (sx, cy - 78.0),
                (sx + 65.0, cy - 78.0),
                (sx - 65.0, cy - 78.0),
                (sx, cy + 68.0),
            ],
        }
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
    let label = label_anchor.map(|(lx, ly)| {
        let y0 = ly - 18.0;
        let r = text_rect(lx, y0, line_number, 16.0, true, "middle");
        PlacedFloatingLabel {
            id: format!("pipe-label-{id}"),
            text: line_number.to_string(),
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
    });

    RoutedPipe {
        id: id.to_string(),
        line_number: line_number.to_string(),
        class,
        lane,
        points,
        chevrons,
        label,
    }
}
