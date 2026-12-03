//! Stage 4 — Deterministic Bounding-Box Collision Solver (`stage4_collision.rs`).
//!
//! Runs up to 8 deterministic passes classifying `Pinned` vs `Floating` elements, resolving:
//! - Off-page connector title auto-abbreviation & bottom-right sheet badge alignment
//! - PSV label placement to the right (`cx + 28`, `text-anchor="start"`) when content sits to its left
//! - Spec break elevation (`y - 78`) and midpoint centering between adjacent valves
//! - Motor vs lateral MCC/PSD box clearance (`>= motor.max_x + 35 px`)
//! - Line number label candidate search with zero intersection against actuators & chips
//! - Instrument `data_box` non-overlap strictly inside their assigned zone bounds

use crate::ir::ValveKind;
use crate::stage3_layout::{
    estimate_text_width, text_rect, LayoutPlan, Rect, MIN_DATA_BOX_GAP, MIN_MOTOR_LATERAL_GAP,
};
use serde::{Deserialize, Serialize};

pub const MAX_COLLISION_ITERATIONS: usize = 8;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OverlapWarning {
    pub a_id: String,
    pub b_id: String,
    pub area_px2: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayoutAudit {
    pub iterations: usize,
    pub resolved_count: usize,
    pub residual_overlaps: Vec<OverlapWarning>,
}

/// Abbreviates verbose off-page connector titles deterministically until they fit `max_w`.
pub fn abbreviate_connector_title(title: &str, max_w: f64) -> String {
    let mut current = title.trim().to_string();
    let replacements = [
        ("DISTRIBUTION", "DIST."),
        ("CIRCULATION", "CIRC."),
        ("COLLECTION", "COLL."),
        ("HAZARDOUS", "HAZ."),
        ("HEADER", "HDR"),
        ("DISCHARGE", "DISCH."),
        ("SUCTION", "SUCT."),
        ("MINIMUM", "MIN."),
        ("RECYCLE", "RECYC."),
        ("FLOWLINE", "FLWLN"),
    ];
    for (from, to) in replacements {
        if estimate_text_width(&current, 16.5, true) <= max_w {
            break;
        }
        if current.contains(from) {
            current = current.replace(from, to);
        }
    }
    current
}

/// Runs deterministic collision resolution on `plan` and returns a structured `LayoutAudit`.
pub fn resolve_collisions(plan: &mut LayoutPlan) -> LayoutAudit {
    let mut resolved_count = 0usize;
    let mut iterations = 0usize;

    // 1. Off-page connectors: bottom-right sheet badge + title auto-abbreviation
    for conn in &mut plan.connectors {
        let max_title_w = conn.rect.w - 46.0;
        let abbr = abbreviate_connector_title(&conn.display_title, max_title_w);
        if abbr != conn.display_title {
            conn.display_title = abbr;
            resolved_count += 1;
        }
        let badge_w = 78.0;
        let badge_h = 26.0;
        conn.badge_rect = Rect::new(
            conn.rect.max_x() - badge_w - 14.0,
            conn.rect.max_y() - badge_h - 8.0,
            badge_w,
            badge_h,
        );
    }

    // 2. Equipment vs Lateral Boxes (e.g. Motor vs MCC/PSD >= motor.max_x + 35 px)
    let motor_max_x = plan
        .equipment
        .iter()
        .filter_map(|e| e.motor_rect.map(|m| m.max_x()))
        .fold(0.0_f64, f64::max);
    if motor_max_x > 0.0 {
        for pkg in &mut plan.nav_packages {
            if pkg.node.is_motor_panel {
                let min_allowed_x = motor_max_x + MIN_MOTOR_LATERAL_GAP;
                if pkg.rect.min_x() < min_allowed_x {
                    pkg.rect.x = min_allowed_x;
                    resolved_count += 1;
                }
            }
        }
    }

    // 3. PSV text placement: if any equipment/instrument/nav sits to the left of PSV, force right side (`cx + 28`, `start`)
    let left_obstacles: Vec<Rect> = plan
        .equipment
        .iter()
        .map(|e| e.body_rect)
        .chain(plan.instruments.iter().map(|i| i.rect))
        .chain(plan.nav_packages.iter().map(|p| p.rect))
        .collect();
    for v in &mut plan.valves {
        if matches!(v.node.kind, ValveKind::PressureSafetyAngle { .. }) {
            let has_left = left_obstacles
                .iter()
                .any(|r| r.max_x() < v.cx && (r.cy() - v.cy).abs() < 420.0);
            if has_left && v.label_anchor != "start" {
                v.label_x = v.cx + 28.0;
                v.label_anchor = "start".to_string();
                v.label_rect = text_rect(v.label_x, v.label_y, &v.node.tag, 20.0, true, "start");
                resolved_count += 1;
            }
        }
    }

    // 4. Iterative deterministic resolution (up to 8 passes)
    for iter in 1..=MAX_COLLISION_ITERATIONS {
        iterations = iter;
        let mut changed_in_pass = false;

        // Collect all pinned obstacle rects
        let pinned = collect_pinned_rects(plan);

        // 4a. Separate instrument data_boxes from each other & from pinned rects (staying within zone_bounds)
        for i in 0..plan.instruments.len() {
            let (zmin, zmax) = plan.instruments[i].zone_bounds;
            for j in 0..i {
                let a = plan.instruments[i].rect;
                let b = plan.instruments[j].rect;
                if a.expanded(MIN_DATA_BOX_GAP * 0.5).intersects(&b) {
                    let next_x = b.max_x() + MIN_DATA_BOX_GAP;
                    if next_x + a.w <= zmax {
                        plan.instruments[i].rect.x = next_x;
                    } else {
                        plan.instruments[i].rect.x = zmin;
                        plan.instruments[i].rect.y = b.max_y() + MIN_DATA_BOX_GAP;
                    }
                    plan.instruments[i].tap_point.0 = plan.instruments[i].rect.cx();
                    changed_in_pass = true;
                    resolved_count += 1;
                }
            }
            for (_, p_rect) in &pinned {
                if plan.instruments[i].rect.intersects(p_rect) {
                    let try_up = p_rect.min_y() - plan.instruments[i].rect.h - 16.0;
                    if try_up > 136.0 {
                        plan.instruments[i].rect.y = try_up;
                    } else {
                        let try_right = p_rect.max_x() + 18.0;
                        if try_right + plan.instruments[i].rect.w <= zmax {
                            plan.instruments[i].rect.x = try_right;
                        }
                    }
                    plan.instruments[i].tap_point.0 = plan.instruments[i].rect.cx();
                    changed_in_pass = true;
                    resolved_count += 1;
                }
            }
        }

        // Rebuild full occupied list including settled instruments and valve tags
        let mut occupied: Vec<(String, Rect)> = collect_pinned_rects(plan);
        for inst in &plan.instruments {
            occupied.push((format!("inst:{}", inst.node.tag), inst.rect));
        }
        for v in &plan.valves {
            occupied.push((format!("valve-tag:{}", v.node.tag), v.label_rect));
            if let Some((_, _, sr)) = &v.state_label_pos {
                occupied.push((format!("valve-state:{}", v.node.tag), *sr));
            }
        }

        // 4b. Spec break labels: elevate to y - 78 & shift to free midpoint between adjacent valves if colliding
        let valve_xs: Vec<(f64, f64)> = plan.valves.iter().map(|v| (v.cx, v.cy)).collect();
        for (idx, v) in plan.valves.iter_mut().enumerate() {
            if let Some(sb) = &mut v.spec_break_label {
                let collides = occupied
                    .iter()
                    .any(|(id, r)| id != &sb.id && sb.rect.intersects(r));
                if collides {
                    // Build midpoint candidates with adjacent valves on same lane
                    let mut cands = sb.candidates.clone();
                    if idx > 0 && (valve_xs[idx - 1].1 - v.cy).abs() < 10.0 {
                        cands.insert(0, ((valve_xs[idx - 1].0 + v.cx) * 0.5, v.cy - 78.0));
                    }
                    if idx + 1 < valve_xs.len() && (valve_xs[idx + 1].1 - v.cy).abs() < 10.0 {
                        cands.insert(0, ((valve_xs[idx + 1].0 + v.cx) * 0.5, v.cy - 78.0));
                    }
                    cands.push((v.cx, v.cy - 98.0));
                    if let Some((nx, ny, nr)) = pick_zero_overlap_candidate(
                        &sb.text,
                        sb.font_size,
                        true,
                        &sb.anchor,
                        &cands,
                        &occupied,
                        &sb.id,
                    ) {
                        sb.x = nx;
                        sb.y = ny;
                        sb.rect = nr;
                        changed_in_pass = true;
                        resolved_count += 1;
                    }
                }
                occupied.push((sb.id.clone(), sb.rect));
            }
        }

        // 4c. Pipe line-number labels: pick first zero-overlap candidate across actuators, chips, instruments, valves
        for pipe in &mut plan.pipes {
            if let Some(lbl) = &mut pipe.label {
                let collides = occupied
                    .iter()
                    .any(|(id, r)| id != &lbl.id && lbl.rect.intersects(r));
                if collides {
                    let mut cands = lbl.candidates.clone();
                    // Add fallback offsets along the horizontal segment
                    for dx in [180.0, -180.0, 260.0, -260.0, 340.0, -340.0] {
                        cands.push((lbl.x + dx, lbl.y));
                        cands.push((lbl.x + dx, lbl.y - 30.0));
                        cands.push((lbl.x + dx, lbl.y + 84.0));
                    }
                    if let Some((nx, ny, nr)) = pick_zero_overlap_candidate(
                        &lbl.text,
                        lbl.font_size,
                        true,
                        &lbl.anchor,
                        &cands,
                        &occupied,
                        &lbl.id,
                    ) {
                        lbl.x = nx;
                        lbl.y = ny;
                        lbl.rect = nr;
                        changed_in_pass = true;
                        resolved_count += 1;
                    }
                }
                occupied.push((lbl.id.clone(), lbl.rect));
            }
        }

        if !changed_in_pass {
            break;
        }
    }

    let residual_overlaps = audit_overlaps(plan);
    LayoutAudit {
        iterations,
        resolved_count,
        residual_overlaps,
    }
}

fn pick_zero_overlap_candidate(
    text: &str,
    font_size: f64,
    bold: bool,
    anchor: &str,
    candidates: &[(f64, f64)],
    occupied: &[(String, Rect)],
    self_id: &str,
) -> Option<(f64, f64, Rect)> {
    for &(cx, cy) in candidates {
        if cx < 60.0 || cx > 3780.0 || cy < 130.0 || cy > 2110.0 {
            continue;
        }
        let cand_rect = text_rect(cx, cy, text, font_size, bold, anchor);
        let overlap_area: f64 = occupied
            .iter()
            .filter(|(id, _)| id != self_id)
            .map(|(_, r)| cand_rect.intersection_area(r))
            .sum();
        if overlap_area <= 0.01 {
            return Some((cx, cy, cand_rect));
        }
    }
    None
}

fn collect_pinned_rects(plan: &LayoutPlan) -> Vec<(String, Rect)> {
    let mut out = Vec::new();
    for eq in &plan.equipment {
        out.push((format!("equip:{}", eq.node.tag), eq.body_rect));
        if let Some(m) = eq.motor_rect {
            out.push((format!("motor:{}", eq.node.tag), m));
        }
        out.push((format!("equip-text:{}", eq.node.tag), eq.text_rect));
    }
    for pkg in &plan.nav_packages {
        out.push((format!("nav:{}", pkg.node.tag), pkg.rect));
    }
    for v in &plan.valves {
        out.push((format!("valve-body:{}", v.node.tag), v.body_rect));
        if let Some(act) = v.actuator_rect {
            out.push((format!("valve-act:{}", v.node.tag), act));
        }
        if let Some(chip) = v.chip_rect {
            out.push((format!("valve-chip:{}", v.node.tag), chip));
        }
    }
    for fe in &plan.flow_elements {
        out.push((format!("fe:{}", fe.node.tag), fe.rect));
    }
    for conn in &plan.connectors {
        out.push((format!("conn:{}", conn.node.line_number), conn.rect));
    }
    out.push(("specs-panel".to_string(), plan.specs_panel.rect));
    out
}

/// Checks all placed bounding boxes for any non-zero visual overlap.
pub fn audit_overlaps(plan: &LayoutPlan) -> Vec<OverlapWarning> {
    let mut items = collect_pinned_rects(plan);
    for inst in &plan.instruments {
        items.push((format!("inst:{}", inst.node.tag), inst.rect));
    }
    for v in &plan.valves {
        items.push((format!("valve-tag:{}", v.node.tag), v.label_rect));
        if let Some((_, _, sr)) = &v.state_label_pos {
            items.push((format!("valve-state:{}", v.node.tag), *sr));
        }
        if let Some(sb) = &v.spec_break_label {
            items.push((sb.id.clone(), sb.rect));
        }
    }
    for pipe in &plan.pipes {
        if let Some(lbl) = &pipe.label {
            items.push((lbl.id.clone(), lbl.rect));
        }
    }

    let mut warnings = Vec::new();
    for i in 0..items.len() {
        for j in (i + 1)..items.len() {
            let (ref a_id, a_rect) = items[i];
            let (ref b_id, b_rect) = items[j];
            // Ignore intentional parent-child proximity (e.g. a valve's own actuator & body)
            if same_owned_entity(a_id, b_id) {
                continue;
            }
            let area = a_rect.intersection_area(&b_rect);
            if area > 1.0 {
                warnings.push(OverlapWarning {
                    a_id: a_id.clone(),
                    b_id: b_id.clone(),
                    area_px2: (area * 10.0).round() / 10.0,
                });
            }
        }
    }
    warnings
}

fn same_owned_entity(a: &str, b: &str) -> bool {
    fn tag_of(s: &str) -> Option<&str> {
        s.split_once(':').map(|(_, t)| t)
    }
    match (tag_of(a), tag_of(b)) {
        (Some(ta), Some(tb)) => ta == tb,
        _ => false,
    }
}
