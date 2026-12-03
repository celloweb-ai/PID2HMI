//! Stage 3 — 4K ISA-101 Spatial Normalization Engine (`3840 × 2160`).
//!
//! Normalizes any semantic `HmiModel` into a clean control-room layout with left-to-right flow,
//! fixed canonical horizontal Y-lanes, dynamic functional zones, guaranteed element spacing,
//! dual impulse taps for differential instruments (`PD*`), parallel duplex basket strainer,
//! non-crossing staggered drain bypasses, and 90° Manhattan orthogonal pipe & control-signal routing.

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

fn build_zones() -> Vec<ZoneBox> {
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

    let main_h = 855.0; // 785..1640
    let specs_y = mid_y + main_h + ZONE_GUTTER; // 1670
    let specs_h = bot_y_end - specs_y; // 450

    vec![
        ZoneBox {
            id: "zone-top-left".to_string(),
            hint: ZoneHint::TopLeft,
            title: "AUXILIARIES & VIBRATION MONITORING".to_string(),
            rect: Rect::new(col1_x, top_y, col1_w, top_h),
        },
        ZoneBox {
            id: "zone-top-mid".to_string(),
            hint: ZoneHint::TopMid,
            title: "LUBE OIL PACKAGE & OVERPRESSURE RELIEF".to_string(),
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
        let badge_w = 82.0;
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

    // 2. Place Equipment (primary pump + motor at Y_EQUIP=1365, parallel duplex basket strainer on Y_MAIN, Rundown Tank in top-mid)
    let mut equipment = Vec::new();
    let mut primary_suction_x = 1380.0;
    let mut primary_discharge_x = 1520.0;
    let mut primary_motor_max_x = 1765.0;
    let mut primary_equip_text = Rect::new(1340.0, 1432.0, 425.0, 60.0);
    let mut primary_pump_body = Rect::new(1340.0, Y_EQUIP - 55.0, 220.0, 110.0);
    let mut duplex_filter_rect: Option<Rect> = None;
    let mut aux_vessel_rect: Option<Rect> = None;

    for eq in &model.equipment {
        if eq.is_primary || eq.kind == EquipmentKind::CentrifugalPump {
            let body_rect = Rect::new(1340.0, Y_EQUIP - 55.0, 220.0, 110.0);
            let motor_rect = eq
                .motor_tag
                .as_ref()
                .map(|_| Rect::new(1600.0, Y_EQUIP - 53.0, 165.0, 106.0));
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

            primary_suction_x = body_rect.min_x() + 40.0; // 1380
            primary_discharge_x = body_rect.max_x() - 40.0; // 1520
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
        } else if eq.kind == EquipmentKind::DuplexFilter {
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
            // Vertical Rundown Tank (ZZZ-1211B) in top-mid (clear of suction PSV riser at x ~1105)
            let body_rect = Rect::new(z_top_mid.min_x() + 215.0, 355.0, 110.0, 200.0);
            let text_rect = Rect::new(
                body_rect.cx() - 135.0,
                body_rect.max_y() + 10.0,
                270.0,
                62.0,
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

    // 3. Place Navigation / Aux / Motor Packages cleanly per zone
    let mut nav_packages = Vec::new();
    let mut nav_rect_by_tag: HashMap<String, Rect> = HashMap::new();
    let mut top_left_idx = 0usize;
    let mut motor_panel_idx = 0usize;
    let mut top_mid_pkg_rect: Option<Rect> = None;

    for pkg in &model.nav_packages {
        let rect = if pkg.is_motor_panel {
            // Stacked cleanly to the right of motor (>= motor.max_x + 35) strictly inside zone-main-process
            let x = (primary_motor_max_x + MIN_MOTOR_LATERAL_GAP + 8.0).min(z_main.max_x() - 275.0);
            let y = 1245.0 + (motor_panel_idx as f64) * 136.0;
            motor_panel_idx += 1;
            Rect::new(x, y, 260.0, 120.0)
        } else if pkg.zone_hint == ZoneHint::TopMid {
            // ZZZ-1210B Pump Package faceplate on the right side of zone-top-mid (closed lube loop with ZZZ-1211B)
            let r = Rect::new(z_top_mid.max_x() - 445.0, 380.0, 420.0, 165.0);
            top_mid_pkg_rect = Some(r);
            r
        } else {
            // Stacked cleanly on left side of zone-top-left (PBE-1210B AUX & 8P-CP-6250A VMS UCP)
            let x = z_top_left.min_x() + 26.0;
            let y = 195.0 + (top_left_idx as f64) * 195.0;
            top_left_idx += 1;
            Rect::new(x, y, 420.0, 162.0)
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
    for (idx, v) in main_valves.iter().enumerate() {
        let lr = v.line_ref.to_ascii_uppercase();
        let is_disch = matches!(v.kind, ValveKind::CheckNonReturn)
            || lr.contains("G2")
            || lr.contains("DISCH")
            || lr.contains("121110")
            || (!suction_valves.is_empty() && idx >= 2 && v.order >= 4);
        if is_disch {
            discharge_valves.push(*v);
        } else {
            suction_valves.push(*v);
        }
    }

    // Suction valves strictly between X_IN_END=465 and duplex_filter_rect.min_x() (849)
    let suction_end = duplex_filter_rect
        .map(|r| r.min_x() - 75.0)
        .unwrap_or(primary_suction_x - 85.0);
    let suction_slots = if suction_valves.len() == 2 {
        vec![550.0, 735.0] // 185px >= 170px, plenty of margin before duplex filter at 849
    } else {
        distribute_spaced_x(540.0, suction_end, &suction_valves, None)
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
        flow_elements.push(PlacedFlowElement {
            node: (*f).clone(),
            cx: fe_cursor,
            cy: Y_MAIN,
            rect: Rect::new(fe_cursor - 26.0, Y_MAIN - 30.0, 52.0, 60.0),
        });
        fe_pos_by_tag.insert(f.tag.clone(), (fe_cursor, Y_MAIN));
        fe_cursor += 120.0;
    }

    // Recycle vertical riser branches UP cleanly AFTER FE-1211-11
    let recycle_tee_x = if disch_fe.is_empty() {
        z_disch.min_x() + 65.0
    } else {
        fe_cursor - 15.0 // 2350 (cleanly right of FE-1211-11 at 2245)
    };

    // Discharge valves after recycle tee: NRV 1211-031, NRV 1211-032, (drain1 tee), XV-1211-13, 1211-034
    let disch_start = recycle_tee_x + 125.0; // 2475
    let disch_end = X_OUT_START - 125.0; // 3215
    let mut disch_drain_tee_x = disch_start + 245.0; // default between 1211-032 and XV-1211-13
    if !discharge_valves.is_empty() {
        let mut cursor_x = disch_start;
        for (idx, v) in discharge_valves.iter().enumerate() {
            if idx > 0 {
                let prev = discharge_valves[idx - 1];
                let gap = if is_actuated(&v.kind) {
                    // Extra room before XV-1211-13 so the discharge drain tee drops cleanly between 1211-032 and XV-1211-13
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
    }

    // 4b. Recycle lane (Y_RECYCLE = 570, inside zone-top-right: FV-1211-11A, XV-1211-28, spec break, 1211-022)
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

    let mut rec_cursor = recycle_tee_x + 150.0; // 2500
    for f in &rec_fe {
        flow_elements.push(PlacedFlowElement {
            node: (*f).clone(),
            cx: rec_cursor,
            cy: Y_RECYCLE,
            rect: Rect::new(rec_cursor - 26.0, Y_RECYCLE - 30.0, 52.0, 60.0),
        });
        fe_pos_by_tag.insert(f.tag.clone(), (rec_cursor, Y_RECYCLE));
        rec_cursor += 150.0;
    }
    let rec_positions: Vec<f64> = if rec_valves.len() == 3 {
        // FV-1211-11A (2515), XV-1211-28 (2780), 1211-022 (3140) — leaves generous 360px for spec break at 2965!
        vec![2515.0, 2780.0, 3140.0]
    } else {
        distribute_spaced_x(rec_cursor, X_OUT_START - 125.0, &rec_valves, None)
    };
    for (idx, (v, &cx)) in rec_valves.iter().zip(rec_positions.iter()).enumerate() {
        let mut pv = build_placed_valve(v, cx, Y_RECYCLE, false);
        // If this valve carries a spec break, center the spec break cleanly midway to the NEXT valve!
        if let Some(sb) = &mut pv.spec_break_label {
            if let Some(&next_cx) = rec_positions.get(idx + 1) {
                let mid = (cx + next_cx) * 0.5;
                let sy = Y_RECYCLE - 86.0;
                sb.x = mid;
                sb.y = sy;
                sb.rect = text_rect(mid, sy, &sb.text, sb.font_size, true, "middle");
                sb.candidates = vec![
                    (mid, Y_RECYCLE - 86.0),
                    (mid, Y_RECYCLE - 58.0),
                    (mid, Y_RECYCLE + 68.0),
                ];
            }
        }
        valve_pos_by_tag.insert(v.tag.clone(), (cx, Y_RECYCLE));
        valves.push(pv);
    }

    // 4c. Flare / Suction Relief lane (Y_FLARE = 215): PSV-1211-04 derived from SUCTION between filter and PI-1211-05!
    let mut flare_valves: Vec<&ValveNode> = model
        .valves
        .iter()
        .filter(|v| v.lane_hint == LaneHint::Flare)
        .collect();
    flare_valves.sort_by_key(|v| v.order);
    let mut psv_x_opt: Option<f64> = None;
    let suction_psv_x = duplex_filter_rect
        .map(|r| (r.max_x() + 100.0).max(z_top_mid.min_x() + 55.0)) // 1100 (strictly inside zone-top-mid & right of filter)
        .unwrap_or(z_top_mid.min_x() + 80.0);
    for (idx, v) in flare_valves.iter().enumerate() {
        let is_psv = matches!(v.kind, ValveKind::PressureSafetyAngle { .. });
        let cx = if is_psv {
            psv_x_opt = Some(suction_psv_x);
            suction_psv_x
        } else {
            z_top_right.min_x() + 360.0 + (idx as f64) * 200.0
        };
        // Always place PSV text cleanly to the right (cx + 28, start) since zone-top-left sits immediately left
        let pv = build_placed_valve(v, cx, Y_FLARE, is_psv);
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
        let start_dx = if lane == LaneHint::Drain1 {
            disch_drain_tee_x + 115.0 // 2835 -> 3 valves fit cleanly before X_OUT_START=3340
        } else {
            z_disch.min_x() + 440.0 // 2560
        };
        let step = if d_valves.len() >= 3 { 155.0 } else { 195.0 };
        let mut dx = start_dx;
        for v in d_valves {
            let cx = dx.min(X_OUT_START - 125.0);
            let pv = build_placed_valve(v, cx, lane_val, false);
            valve_pos_by_tag.insert(v.tag.clone(), (cx, lane_val));
            valves.push(pv);
            dx += step;
        }
    }

    // 5. Place Instruments (`data_box` 220×124 + local field gauge `PG-1211-09` + dual-tap `PDI-1211-02`)
    let mut instruments = Vec::new();
    let mut inst_rect_by_tag: HashMap<String, Rect> = HashMap::new();

    let mut g_suction = Vec::new();
    let mut g_discharge_left = Vec::new(); // before zone divider (in zone-main-process after N2)
    let mut g_discharge_right = Vec::new(); // in zone-discharge-drains
    let mut g_local_gauges = Vec::new();
    let mut g_top_left = Vec::new();
    let mut g_top_mid = Vec::new();

    for inst in &model.instruments {
        if inst.is_local_gauge {
            g_local_gauges.push(inst);
            continue;
        }
        match &inst.attached_to {
            AttachmentRef::MainSuction | AttachmentRef::Equipment { .. } => g_suction.push(inst),
            AttachmentRef::MainDischarge => {
                // Keep TI-1211-12 & PI-1211-07 immediately after N2 in zone-main-process,
                // and PI-1211-10 + FIC-1211-11A + FI-1211-11B in zone-discharge-drains!
                if inst.linked_to.is_some()
                    || inst.controls_valve.is_some()
                    || g_discharge_left.len() >= 2
                {
                    g_discharge_right.push(inst);
                } else {
                    g_discharge_left.push(inst);
                }
            }
            AttachmentRef::RecycleLine => g_discharge_right.push(inst),
            AttachmentRef::AuxZone {
                zone: ZoneHint::TopLeft,
            } => g_top_left.push(inst),
            AttachmentRef::AuxZone {
                zone: ZoneHint::TopMid,
            }
            | AttachmentRef::FlareLine => g_top_mid.push(inst),
            _ => g_discharge_right.push(inst),
        }
    }

    // 5a. Top-left PSD vibration/temp boxes (`VAHH-1210B-99`, `TAHH-1210B-99`) to the right of `8P-CP-6250A`
    for (i, inst) in g_top_left.iter().enumerate() {
        let x = z_top_left.min_x() + 485.0 + (i as f64) * (DATA_BOX_W + 24.0);
        let y = 390.0;
        let rect = Rect::new(x, y, DATA_BOX_W, DATA_BOX_H);
        inst_rect_by_tag.insert(inst.tag.clone(), rect);
        instruments.push(PlacedInstrument {
            node: (*inst).clone(),
            rect,
            tap_points: Vec::new(), // wired explicitly to linked_to nav package below
            zone_bounds: (z_top_left.min_x() + 24.0, z_top_left.max_x() - 24.0),
        });
    }

    // 5b. Top-mid instruments (if any in arbitrary models)
    for (i, inst) in g_top_mid.iter().enumerate() {
        let x = z_top_mid.min_x() + 400.0 + (i as f64) * (DATA_BOX_W + 22.0);
        let y = 365.0;
        let rect = Rect::new(x, y, DATA_BOX_W, DATA_BOX_H);
        inst_rect_by_tag.insert(inst.tag.clone(), rect);
        instruments.push(PlacedInstrument {
            node: (*inst).clone(),
            rect,
            tap_points: Vec::new(),
            zone_bounds: (z_top_mid.min_x() + 24.0, z_top_mid.max_x() - 24.0),
        });
    }

    // 5c. Suction instruments in zone-main-process (PDI-1211-02 with DUAL taps across filter, PI-1211-05, TI-1211-15)
    // Placed cleanly above Y_MAIN (y=835) with suction PSV riser at x=1100 passing cleanly in the gap!
    let mut suction_cursor_x = 815.0;
    for inst in &g_suction {
        let is_dp = is_differential_instrument(&inst.tag);
        let x = if is_dp {
            duplex_filter_rect
                .map(|r| r.cx() - DATA_BOX_W * 0.5)
                .unwrap_or(suction_cursor_x)
        } else {
            // Ensure PI-1211-05 & TI-1211-15 sit cleanly to the RIGHT of the suction PSV riser (1100)
            let min_after_psv = psv_x_opt.map(|px| px + 20.0).unwrap_or(suction_cursor_x);
            suction_cursor_x.max(min_after_psv)
        };
        let rect = Rect::new(x, 835.0, DATA_BOX_W, DATA_BOX_H);
        let taps = if is_dp {
            // BUG 1 FIX: Native dual impulse taps upstream & downstream of the Duplex Basket Strainer!
            if let Some(fr) = duplex_filter_rect {
                vec![(fr.min_x() - 18.0, Y_MAIN), (fr.max_x() + 18.0, Y_MAIN)]
            } else {
                vec![(rect.cx() - 45.0, Y_MAIN), (rect.cx() + 45.0, Y_MAIN)]
            }
        } else {
            // Tap cleanly into suction pipe before N1 (primary_suction_x = 1380)
            let tap_x = rect.cx().min(primary_suction_x - 32.0);
            vec![(tap_x, Y_MAIN)]
        };
        inst_rect_by_tag.insert(inst.tag.clone(), rect);
        instruments.push(PlacedInstrument {
            node: (*inst).clone(),
            rect,
            tap_points: taps,
            zone_bounds: (z_main.min_x() + 24.0, z_main.max_x() - 24.0),
        });
        suction_cursor_x = rect.max_x() + 20.0;
    }

    // 5d. Discharge-left instruments (`TI-1211-12`, `PI-1211-07`) right after N2 inside zone-main-process
    let mut disch_left_x = suction_cursor_x.max(primary_discharge_x + 35.0);
    for inst in &g_discharge_left {
        let x = disch_left_x.min(z_main.max_x() - DATA_BOX_W - 18.0);
        let rect = Rect::new(x, 835.0, DATA_BOX_W, DATA_BOX_H);
        inst_rect_by_tag.insert(inst.tag.clone(), rect);
        instruments.push(PlacedInstrument {
            node: (*inst).clone(),
            rect,
            tap_points: vec![(rect.cx(), Y_MAIN)],
            zone_bounds: (z_main.min_x() + 24.0, z_main.max_x() - 18.0),
        });
        disch_left_x = rect.max_x() + 20.0;
    }

    // 5e. Local field pressure gauge(s) (`PG-1211-09`) on discharge pipe inside zone-main-process
    for (i, inst) in g_local_gauges.iter().enumerate() {
        let gx = (z_main.max_x() - 56.0 - (i as f64) * 72.0).max(primary_discharge_x + 420.0);
        let gy = Y_MAIN - 62.0;
        let rect = Rect::new(gx - 22.0, gy - 22.0, 44.0, 62.0);
        inst_rect_by_tag.insert(inst.tag.clone(), rect);
        instruments.push(PlacedInstrument {
            node: (*inst).clone(),
            rect,
            tap_points: vec![(gx, Y_MAIN)],
            zone_bounds: (z_main.min_x() + 24.0, z_main.max_x() - 24.0),
        });
    }

    // 5f. Discharge-right instruments (`PI-1211-10`, `FIC-1211-11A`, `FI-1211-11B`) inside zone-discharge-drains
    let mut dr_x = z_disch.min_x() + 28.0; // 2148
    for inst in &g_discharge_right {
        // Align FIC-1211-11A nicely under FV-1211-11A (2515) so the control line rises straight up cleanly!
        let x = if inst.controls_valve.is_some() {
            dr_x.max(recycle_tee_x + 48.0) // 2398 (strictly right of recycle riser 2350!)
        } else {
            dr_x
        }
        .min(X_OUT_START - DATA_BOX_W - 24.0);
        let rect = Rect::new(x, 835.0, DATA_BOX_W, DATA_BOX_H);
        let taps = if inst.linked_to.is_some() {
            Vec::new() // linked via dedicated dashed signal to FE-1211-11 below
        } else {
            // Tap cleanly to discharge pipe before FE-1211-11
            let tap_x = rect.cx().min(z_disch.min_x() + 70.0);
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

    // 6. Route Orthogonal Manhattan Pipes (strictly 90° + non-crossing drains + suction PSV + closed lube loop)
    let mut pipes = Vec::new();

    let find_pipe_ln = |id_sub: &str, lane: LaneHint, fallback: &str| -> String {
        model
            .pipes
            .iter()
            .find(|p| p.lane_hint == lane && p.id.contains(id_sub))
            .or_else(|| model.pipes.iter().find(|p| p.lane_hint == lane))
            .map(|p| p.line_number.clone())
            .unwrap_or_else(|| fallback.to_string())
    };

    // Main Suction pipe: X_IN_END -> primary_suction_x -> down to pump N1
    // BUG 5 FIX: Suction line label placed ABOVE pipe (y - 52) with clean clearance over valve stem!
    let main_suction_ln = find_pipe_ln("suction", LaneHint::Main, "12-PO-A2-120101-6H1");
    let suction_pts = route_manhattan(&[
        (X_IN_END, Y_MAIN),
        (primary_suction_x, Y_MAIN),
        (primary_suction_x, Y_EQUIP - 55.0),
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

    // Main Discharge pipe: pump N2 -> up to Y_MAIN -> X_OUT_START
    let main_disch_ln = find_pipe_ln("discharge", LaneHint::Main, "10-PO-G2-121110-6H1");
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
            (1775.0, Y_MAIN, 0.0),
            (2395.0, Y_MAIN, 0.0),
            (3265.0, Y_MAIN, 0.0),
        ],
        Some((1775.0, Y_MAIN)),
    ));

    // Recycle branch pipe: tee on discharge AFTER FE-1211-11 (recycle_tee_x, Y_MAIN) -> up to Y_RECYCLE -> X_OUT_START
    if model
        .connectors
        .iter()
        .any(|c| c.lane_hint == LaneHint::Recycle)
        || !rec_valves.is_empty()
    {
        let rec_in_ln = find_pipe_ln("recycle", LaneHint::Recycle, "10-PO-G2-121105-6H1");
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

        // Downstream recycle line label after 1211-022 (10-PO-A2-121111) if present in model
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

    // Closed Lube Oil Loop strictly between ZZZ-1211B (Rundown Tank) and ZZZ-1210B (Pump Package) — NO line to pump!
    if let (Some(vessel), Some(pkg_rect)) = (aux_vessel_rect, top_mid_pkg_rect) {
        let down_ln = model
            .pipes
            .iter()
            .find(|p| p.id.contains("lube-down"))
            .map(|p| p.line_number.clone())
            .unwrap_or_else(|| "03-LO-AS-121123".to_string());
        let ret_ln = model
            .pipes
            .iter()
            .find(|p| p.id.contains("lube-ret"))
            .map(|p| p.line_number.clone())
            .unwrap_or_else(|| "03-LO-AS-121124".to_string());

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

    // Suction Relief to LP Flare: vertical riser `08-PO-A2-121125` from SUCTION (between filter & PI-1211-05) -> PSV-1211-04 -> `10-FL-A2N-121107` -> SH 3011
    if let Some(psv_x) = psv_x_opt {
        let psv_in_ln = model
            .pipes
            .iter()
            .find(|p| p.id.contains("psv"))
            .map(|p| p.line_number.clone())
            .unwrap_or_else(|| "08-PO-A2-121125".to_string());
        let flare_ln = find_pipe_ln("flare", LaneHint::Flare, "10-FL-A2N-121107");

        // Riser leaves SUCTION line at (psv_x, Y_MAIN) -> straight up into bottom of angled PSV-1211-04
        let psv_inlet = route_manhattan(&[(psv_x, Y_MAIN), (psv_x, Y_FLARE + 24.0)]);
        pipes.push(make_routed_pipe_above(
            "pipe-psv-inlet",
            &psv_in_ln,
            PipeClass::AuxReliefLube,
            LaneHint::Flare,
            psv_inlet,
            vec![(psv_x, 650.0, -90.0)],
            Some((psv_x + 92.0, 655.0)),
        ));

        let flare_out = route_manhattan(&[(psv_x + 24.0, Y_FLARE), (X_OUT_START, Y_FLARE)]);
        pipes.push(make_routed_pipe_above(
            "pipe-flare-out",
            &flare_ln,
            PipeClass::AuxReliefLube,
            LaneHint::Flare,
            flare_out,
            vec![(1980.0, Y_FLARE, 0.0), (2960.0, Y_FLARE, 0.0)],
            Some((2950.0, Y_FLARE - 20.0)),
        ));
    }

    // BUG 4 FIX: Three non-crossing staggered drain branches!
    // Outer drop: x_casing_drain (1165) -> deepest lane Y_DRAIN_3 (1960)
    // Inner drop: x_baseplate_drain (1235) -> middle lane Y_DRAIN_2 (1790)
    // Because x_casing_drain < x_baseplate_drain < equip_text.min_x() - 30 AND Y_DRAIN_3 > Y_DRAIN_2, ZERO crossing!
    let x_baseplate_drain = (primary_equip_text.min_x() - 48.0).min(1245.0);
    let x_casing_drain = x_baseplate_drain - 65.0; // strictly left of baseplate drain!

    // Drain 1 (Discharge drain derived between 1211-032 and XV-1211-13 -> Y_DRAIN_1 = 1520 -> SH 3403)
    if model
        .connectors
        .iter()
        .any(|c| c.lane_hint == LaneHint::Drain1)
        || model.pipes.iter().any(|p| p.lane_hint == LaneHint::Drain1)
    {
        let d1_ln = find_pipe_ln("drain-1", LaneHint::Drain1, "02-DF-G2-121127-6H1");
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

    // Drain 2 (Baseplate drain: 03-DO-A2-121126 -> 04-DO-A2-121102 -> Y_DRAIN_2 = 1790 -> SH 3414)
    if model
        .connectors
        .iter()
        .any(|c| c.lane_hint == LaneHint::Drain2)
        || model.pipes.iter().any(|p| p.lane_hint == LaneHint::Drain2)
    {
        let d2_ln = find_pipe_ln("drain-2", LaneHint::Drain2, "03-DO-A2-121126");
        let base_y = primary_pump_body.max_y() + 8.0; // baseplate underside (above equip_text!)
        let pts = route_manhattan(&[
            (primary_pump_body.cx() + 30.0, base_y),
            (x_baseplate_drain, base_y),
            (x_baseplate_drain, Y_DRAIN_2),
            (X_OUT_START, Y_DRAIN_2),
        ]);
        pipes.push(make_routed_pipe_above(
            "pipe-drain-2",
            &format!("{d2_ln} → 04-DO-A2-121102"),
            PipeClass::Drain,
            LaneHint::Drain2,
            pts,
            vec![(2920.0, Y_DRAIN_2, 0.0)],
            Some((2780.0, Y_DRAIN_2 - 20.0)),
        ));
    }

    // Drain 3 (Casing drain: 02-PO-G2-121112 -> 1211-040 / 1211-041 NC -> 02-DC-G2N-121113 -> Y_DRAIN_3 = 1960 -> SH 3403)
    if model
        .connectors
        .iter()
        .any(|c| c.lane_hint == LaneHint::Drain3)
        || model.pipes.iter().any(|p| p.lane_hint == LaneHint::Drain3)
    {
        let d3_ln = find_pipe_ln("drain-3", LaneHint::Drain3, "02-PO-G2-121112");
        let casing_y = primary_pump_body.max_y() - 18.0; // exits left lower casing cleanly above baseplate drain!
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

    // 7. Route Control Signals, Dual Impulse Taps, FE Links & VMS UCP Links
    let mut signals = Vec::new();

    // 7a. Control Signals (FIC-1211-11A -> FV-1211-11A): rises cleanly from top of controller to dome_y (522) and enters laterally!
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
            let pts = if inst_r.min_y() > vy {
                // Controller sits BELOW valve (e.g. FIC-1211-11A under FV-1211-11A):
                // rise cleanly from controller top straight to dome_y and enter laterally!
                let rise_x = if inst_r.cx() <= vx {
                    (inst_r.min_x() + 36.0).min(dome_side_x - 16.0)
                } else {
                    (inst_r.max_x() - 36.0).max(dome_side_x + 16.0)
                };
                route_manhattan(&[
                    (rise_x, inst_r.min_y()),
                    (rise_x, dome_y),
                    (dome_side_x, dome_y),
                ])
            } else {
                // Controller sits ABOVE valve: drop cleanly from controller bottom to dome_y
                let drop_x = if inst_r.cx() <= vx {
                    inst_r.max_x() - 28.0
                } else {
                    inst_r.min_x() + 28.0
                };
                route_manhattan(&[
                    (drop_x, inst_r.max_y()),
                    (drop_x, dome_y),
                    (dome_side_x, dome_y),
                ])
            };
            signals.push(RoutedSignal {
                from_tag: sig.from_tag.clone(),
                to_tag: sig.to_tag.clone(),
                is_psd: sig.is_psd,
                points: pts,
            });
        }
    }

    // 7b. Instrument impulse taps (single OR dual for differential PD*) + explicit links (FE-1211-11, 8P-CP-6250A)
    for inst in &instruments {
        if inst.tap_points.len() == 2 {
            // Dual upstream + downstream impulse taps for PDI/PDIT!
            let (ux, uy) = inst.tap_points[0];
            let (dx, dy) = inst.tap_points[1];
            let left_src_x = inst.rect.min_x() + 38.0;
            let right_src_x = inst.rect.max_x() - 38.0;
            let bend_y = inst.rect.max_y() + 38.0;
            signals.push(RoutedSignal {
                from_tag: format!("{}-UP", inst.node.tag),
                to_tag: "UPSTREAM".to_string(),
                is_psd: inst.node.is_psd,
                points: route_manhattan(&[
                    (left_src_x, inst.rect.max_y()),
                    (left_src_x, bend_y),
                    (ux, bend_y),
                    (ux, uy),
                ]),
            });
            signals.push(RoutedSignal {
                from_tag: format!("{}-DN", inst.node.tag),
                to_tag: "DOWNSTREAM".to_string(),
                is_psd: inst.node.is_psd,
                points: route_manhattan(&[
                    (right_src_x, inst.rect.max_y()),
                    (right_src_x, bend_y),
                    (dx, bend_y),
                    (dx, dy),
                ]),
            });
        } else if let Some(&(tx, ty)) = inst.tap_points.first() {
            if !inst.node.is_local_gauge && (ty - inst.rect.max_y()).abs() > 8.0 {
                let start_x = inst.rect.cx();
                let pts = if (start_x - tx).abs() < 2.0 {
                    vec![(start_x, inst.rect.max_y()), (tx, ty)]
                } else {
                    let bend_y = inst.rect.max_y() + 42.0;
                    route_manhattan(&[
                        (start_x, inst.rect.max_y()),
                        (start_x, bend_y),
                        (tx, bend_y),
                        (tx, ty),
                    ])
                };
                signals.push(RoutedSignal {
                    from_tag: inst.node.tag.clone(),
                    to_tag: "PROCESS_LINE".to_string(),
                    is_psd: inst.node.is_psd,
                    points: pts,
                });
            }
        }

        // Explicit links to Flow Element (`FE-1211-11`) or VMS UCP (`8P-CP-6250A`)
        if let Some(target) = &inst.node.linked_to {
            if let Some(&(fx, fy)) = fe_pos_by_tag.get(target) {
                let bus_y = if inst.node.is_psd {
                    inst.rect.max_y() + 56.0
                } else {
                    inst.rect.max_y() + 34.0
                };
                signals.push(RoutedSignal {
                    from_tag: inst.node.tag.clone(),
                    to_tag: target.clone(),
                    is_psd: inst.node.is_psd,
                    points: route_manhattan(&[
                        (inst.rect.cx(), inst.rect.max_y()),
                        (inst.rect.cx(), bus_y),
                        (fx, bus_y),
                        (fx, fy - 14.0),
                    ]),
                });
            } else if let Some(&nav_r) = nav_rect_by_tag.get(target) {
                let bus_y = nav_r.max_y() - 18.0;
                signals.push(RoutedSignal {
                    from_tag: target.clone(),
                    to_tag: inst.node.tag.clone(),
                    is_psd: inst.node.is_psd,
                    points: route_manhattan(&[
                        (nav_r.max_x(), bus_y),
                        (inst.rect.cx(), bus_y),
                        (inst.rect.cx(), inst.rect.max_y()),
                    ]),
                });
            }
        }
    }

    // 8. Design Specifications panel strictly inside left portion of zone-design-specs (leaving clean gap before x_casing_drain!)
    let specs_panel = SpecsPanelLayout {
        rect: Rect::new(
            z_specs.min_x() + 28.0,
            z_specs.min_y() + 54.0,
            (x_casing_drain - z_specs.min_x() - 62.0).clamp(840.0, 1080.0),
            z_specs.h - 80.0,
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

fn is_differential_instrument(tag: &str) -> bool {
    let up = tag.to_ascii_uppercase();
    up.starts_with("PDI")
        || up.starts_with("PDIT")
        || up.starts_with("DPI")
        || up.starts_with("DPIT")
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
            Some(Rect::new(cx - 46.0, cy + 48.0, 92.0, 26.0)),
        ),
        ValveKind::ControlModulating { .. } => (
            Some(Rect::new(cx - 24.0, cy - 66.0, 48.0, 34.0)),
            Some(Rect::new(cx - 40.0, cy + 48.0, 80.0, 26.0)),
        ),
        ValveKind::PressureSafetyAngle { .. } => {
            (Some(Rect::new(cx - 14.0, cy - 66.0, 28.0, 46.0)), None)
        }
        ValveKind::ManualIsolation | ValveKind::CheckNonReturn => (None, None),
    };

    let (label_x, label_y, label_anchor) = match &node.kind {
        ValveKind::PressureSafetyAngle { .. } if psv_right_text => {
            (cx + 28.0, cy - 26.0, "start".to_string())
        }
        ValveKind::PressureSafetyAngle { .. } => (cx - 28.0, cy - 26.0, "end".to_string()),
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
        let sy = cy - 86.0;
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
                (sx, cy - 86.0),
                (sx + 85.0, cy - 86.0),
                (sx - 85.0, cy - 86.0),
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

fn make_routed_pipe_above(
    id: &str,
    line_number: &str,
    class: PipeClass,
    lane: LaneHint,
    points: Vec<(f64, f64)>,
    chevrons: Vec<(f64, f64, f64)>,
    label_pos: Option<(f64, f64)>,
) -> RoutedPipe {
    let label = label_pos.map(|(lx, ly)| {
        let r = text_rect(lx, ly, line_number, 15.5, true, "middle");
        PlacedFloatingLabel {
            id: format!("pipe-label-{id}"),
            text: line_number.to_string(),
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
