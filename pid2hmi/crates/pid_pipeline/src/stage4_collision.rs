//! Stage 4 — Deterministic Bounding-Box Collision Solver (`stage4_collision.rs`).
//!
//! Runs up to 8 deterministic passes classifying `Pinned` vs `Floating` elements, resolving:
//! - Off-page connector title auto-abbreviation & bottom-right sheet badge alignment
//! - PSV label placement to the right (`cx + 28`, `text-anchor="start"`) when content sits to its left
//! - Spec break elevation (`y - 86`) and midpoint centering between adjacent valves
//! - Motor vs lateral MCC/PSD box clearance (`>= motor.max_x + 35 px`)
//! - Line number label & state label (`LO`/`NC`) clearance against ALL actuators, chips, AND dashed `SignalEdge` segments
//! - Instrument `data_box` non-overlap strictly inside their assigned zone bounds

use crate::ir::ValveKind;
use crate::stage3_layout::{
    estimate_text_width, text_rect, LayoutPlan, Rect, MIN_DATA_BOX_GAP, MIN_MOTOR_LATERAL_GAP,
    PSV_CAPTION_DY,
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

/// Abbreviates verbose off-page connector titles deterministically until they fit `max_w`,
/// falling back to clean ellipsis truncation so text never overflows the connector chamfer.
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
        if estimate_text_width(&current, 16.0, true) <= max_w {
            break;
        }
        if current.contains(from) {
            current = current.replace(from, to);
        }
    }
    if estimate_text_width(&current, 16.0, true) > max_w {
        let mut chars: Vec<char> = current.chars().collect();
        while chars.len() > 4 {
            chars.pop();
            let candidate = format!("{}...", chars.iter().collect::<String>().trim_end());
            if estimate_text_width(&candidate, 16.0, true) <= max_w {
                return candidate;
            }
        }
    }
    current
}

/// Collects thin bounding rectangles for every dashed `SignalEdge` segment.
/// Encodes both `from_tag` and `to_tag` so `audit_overlaps` can ignore legitimate attachments
/// while catching signals cutting through foreign valves, chips, tags, or instruments.
fn collect_signal_segment_rects(plan: &LayoutPlan) -> Vec<(String, Rect)> {
    let mut out = Vec::new();
    for (s_idx, sig) in plan.signals.iter().enumerate() {
        for (p_idx, win) in sig.points.windows(2).enumerate() {
            let (x1, y1) = win[0];
            let (x2, y2) = win[1];
            let min_x = x1.min(x2) - 4.0;
            let min_y = y1.min(y2) - 4.0;
            let w = (x1 - x2).abs().max(2.0) + 8.0;
            let h = (y1 - y2).abs().max(2.0) + 8.0;
            out.push((
                format!("signal-seg|{}|{}|{s_idx}|{p_idx}", sig.from_tag, sig.to_tag),
                Rect::new(min_x, min_y, w, h),
            ));
        }
    }
    out
}

use crate::stage3_layout::union_rect;

/// Runs deterministic collision resolution on `plan` and returns a structured `LayoutAudit`.
pub fn resolve_collisions(plan: &mut LayoutPlan) -> LayoutAudit {
    let mut resolved_count = 0usize;
    let mut iterations = 0usize;

    // 1. Off-page connectors: dynamic bottom-right sheet badge (clear of chamfer tip) + title abbreviation/truncation
    for conn in &mut plan.connectors {
        let sheet_trimmed = conn.node.sheet_ref.trim();
        let badge_w = if sheet_trimmed.is_empty() {
            0.0
        } else {
            let sheet_txt = format!("SH {sheet_trimmed}");
            (estimate_text_width(&sheet_txt, 14.0, true) + 18.0).clamp(76.0, 148.0)
        };
        let badge_h = 26.0;
        conn.badge_rect = Rect::new(
            conn.rect.max_x() - badge_w - 22.0,
            conn.rect.max_y() - badge_h - 8.0,
            badge_w,
            badge_h,
        );
        let max_title_w = (conn.rect.w - 48.0).max(120.0);
        let abbr = abbreviate_connector_title(&conn.display_title, max_title_w);
        if abbr != conn.display_title {
            conn.display_title = abbr;
            resolved_count += 1;
        }
    }

    // 2. Equipment vs Lateral Boxes (e.g. Motor vs MCC/PSD >= motor.max_x + 35 px)
    let motor_max_x = plan
        .equipment
        .iter()
        .filter_map(|e| e.motor_rect.map(|m| m.max_x()))
        .fold(0.0_f64, f64::max);
    if motor_max_x > 0.0 {
        let max_canvas_x =
            crate::design_constants::CANVAS_W - crate::design_constants::OUTER_MARGIN;
        for pkg in &mut plan.nav_packages {
            if pkg.node.is_motor_panel {
                let min_allowed_x = (motor_max_x + MIN_MOTOR_LATERAL_GAP)
                    .min((max_canvas_x - pkg.rect.w).max(crate::design_constants::OUTER_MARGIN));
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
                v.label_x = v.cx + 32.0;
                v.label_anchor = "start".to_string();
                let tag_r = text_rect(v.label_x, v.label_y, &v.node.tag, 20.0, true, "start");
                v.label_rect = if let Some(sp_line) = v.node.kind.psv_display_caption() {
                    let sp_r = text_rect(
                        v.label_x,
                        v.label_y + PSV_CAPTION_DY,
                        &sp_line,
                        14.0,
                        false,
                        "start",
                    );
                    union_rect(tag_r, sp_r)
                } else {
                    tag_r
                };
                resolved_count += 1;
            }
        }
    }

    // 4. Iterative deterministic resolution (up to 8 passes)
    for iter in 1..=MAX_COLLISION_ITERATIONS {
        iterations = iter;
        let mut changed_in_pass = false;

        let pinned = collect_pinned_rects(plan);

        // 4a. Separate instrument data_boxes from each other & from pinned rects (staying within zone bounds)
        for i in 0..plan.instruments.len() {
            let is_gauge_i = plan.instruments[i].node.is_local_gauge;
            let (zmin, zmax) = plan.instruments[i].zone_bounds;
            let cur_center = (plan.instruments[i].rect.cx(), plan.instruments[i].rect.cy());
            let (zy_min, zy_max) = plan
                .zones
                .iter()
                .find(|z| {
                    cur_center.0 >= z.rect.min_x()
                        && cur_center.0 <= z.rect.max_x()
                        && cur_center.1 >= z.rect.min_y()
                        && cur_center.1 <= z.rect.max_y()
                })
                .map(|z| (z.rect.min_y() + 52.0, z.rect.max_y() - 12.0))
                .unwrap_or((172.0, 2040.0));
            for j in 0..i {
                let is_gauge_j = plan.instruments[j].node.is_local_gauge;
                let a = plan.instruments[i].rect;
                let b = plan.instruments[j].rect;
                if is_gauge_i && is_gauge_j {
                    if a.expanded(4.0).intersects(&b) {
                        let try_left = b.min_x() - a.w - 14.0;
                        let try_right = b.max_x() + 14.0;
                        if try_left >= zmin {
                            plan.instruments[i].rect.x = try_left;
                            let new_cx = plan.instruments[i].rect.cx();
                            if let Some(tp) = plan.instruments[i].tap_points.first_mut() {
                                tp.0 = new_cx;
                            }
                            changed_in_pass = true;
                            resolved_count += 1;
                        } else if try_right + a.w <= zmax {
                            plan.instruments[i].rect.x = try_right;
                            let new_cx = plan.instruments[i].rect.cx();
                            if let Some(tp) = plan.instruments[i].tap_points.first_mut() {
                                tp.0 = new_cx;
                            }
                            changed_in_pass = true;
                            resolved_count += 1;
                        }
                    }
                    continue;
                }
                if is_gauge_i || is_gauge_j {
                    continue;
                }
                let min_gap = if a.w < crate::stage3_layout::DATA_BOX_W - 4.0
                    || b.w < crate::stage3_layout::DATA_BOX_W - 4.0
                {
                    10.0
                } else {
                    MIN_DATA_BOX_GAP
                };
                if a.expanded(min_gap * 0.5).intersects(&b) {
                    let next_x = b.max_x() + min_gap;
                    if next_x + a.w <= zmax {
                        plan.instruments[i].rect.x = next_x;
                    } else {
                        plan.instruments[i].rect.x = zmin;
                        // On flat single-train layouts, avoid pushing an instrument onto Y_MAIN (1120)
                        let next_y = b.max_y() + min_gap;
                        plan.instruments[i].rect.y = if !plan.is_topology_driven
                            && (next_y..next_y + a.h).contains(&crate::design_constants::Y_MAIN)
                        {
                            1225.0_f64.min(zy_max - a.h).max(zy_min)
                        } else {
                            next_y.clamp(zy_min, (zy_max - a.h).max(zy_min))
                        };
                    }
                    changed_in_pass = true;
                    resolved_count += 1;
                }
            }
            if is_gauge_i {
                continue;
            }
            for (_, p_rect) in &pinned {
                if plan.instruments[i].rect.intersects(p_rect) {
                    let cur = plan.instruments[i].rect;
                    let try_up = p_rect.min_y() - cur.h - 16.0;
                    let try_right = p_rect.max_x() + 18.0;
                    let try_down = p_rect.max_y() + 16.0;
                    let try_left = p_rect.min_x() - cur.w - 18.0;
                    let mut moved = false;
                    if try_up >= zy_min {
                        plan.instruments[i].rect.y = try_up;
                        moved = true;
                    } else if try_right + cur.w <= zmax {
                        plan.instruments[i].rect.x = try_right;
                        moved = true;
                    } else if try_down + cur.h <= zy_max {
                        plan.instruments[i].rect.y = try_down;
                        moved = true;
                    } else if try_left >= zmin {
                        plan.instruments[i].rect.x = try_left;
                        moved = true;
                    }
                    if moved {
                        changed_in_pass = true;
                        resolved_count += 1;
                    }
                }
            }
        }

        // Re-anchor dashed signal endpoints ONLY if their attached box actually moved off the endpoint
        reanchor_moved_signals(plan);

        // 4a-gauges. Ensure local gauges do not sit on top of another transmitter's vertical impulse line
        let sig_rects_for_gauges = collect_signal_segment_rects(plan);
        for inst in &mut plan.instruments {
            if !inst.node.is_local_gauge {
                continue;
            }
            let inst_id = format!("inst:{}", inst.node.tag);
            let (zmin, zmax) = inst.zone_bounds;
            for (sid, srect) in &sig_rects_for_gauges {
                if same_owned_entity(sid, &inst_id) {
                    continue;
                }
                if inst.rect.expanded(4.0).intersects(srect) {
                    let try_left = srect.min_x() - inst.rect.w - 14.0;
                    let try_right = srect.max_x() + 14.0;
                    if try_left >= zmin {
                        inst.rect.x = try_left;
                        let new_cx = inst.rect.cx();
                        if let Some(tp) = inst.tap_points.first_mut() {
                            tp.0 = new_cx;
                        }
                        changed_in_pass = true;
                        resolved_count += 1;
                    } else if try_right + inst.rect.w <= zmax {
                        inst.rect.x = try_right;
                        let new_cx = inst.rect.cx();
                        if let Some(tp) = inst.tap_points.first_mut() {
                            tp.0 = new_cx;
                        }
                        changed_in_pass = true;
                        resolved_count += 1;
                    }
                }
            }
        }

        // Rebuild full occupied list including pinned items, instruments, valve tags, AND dashed signal traces
        let mut occupied: Vec<(String, Rect)> = collect_pinned_rects(plan);
        occupied.extend(collect_signal_segment_rects(plan));
        for inst in &plan.instruments {
            occupied.push((format!("inst:{}", inst.node.tag), inst.rect));
        }
        for v in &plan.valves {
            occupied.push((format!("valve-tag:{}", v.node.tag), v.label_rect));
            if let Some((_, _, sr)) = &v.state_label_pos {
                occupied.push((format!("valve-state:{}", v.node.tag), *sr));
            }
        }

        // 4a-valves. Separate colliding valve tags (orientation-aware: vertical valves switch anchor cleanly!)
        let pipe_seg_rects: Vec<Rect> = plan
            .pipes
            .iter()
            .flat_map(|p| {
                p.points.windows(2).map(|w| {
                    let (x1, y1) = (w[0].0, w[0].1);
                    let (x2, y2) = (w[1].0, w[1].1);
                    Rect::new(
                        x1.min(x2) - 3.0,
                        y1.min(y2) - 3.0,
                        (x1 - x2).abs().max(2.0) + 6.0,
                        (y1 - y2).abs().max(2.0) + 6.0,
                    )
                })
            })
            .collect();
        for v in &mut plan.valves {
            if matches!(v.node.kind, ValveKind::PressureSafetyAngle { .. }) {
                continue;
            }
            let tag_id = format!("valve-tag:{}", v.node.tag);
            let hits_own_body = v.label_rect.intersection_area(&v.body_rect) > 4.0;
            let hits_own_chip = v
                .chip_rect
                .map(|c| v.label_rect.intersection_area(&c) > 4.0)
                .unwrap_or(false);
            let hits_pipe = v.is_vertical
                && pipe_seg_rects
                    .iter()
                    .any(|pr| v.label_rect.intersection_area(pr) > 4.0);
            let collides = hits_own_body
                || hits_own_chip
                || hits_pipe
                || occupied.iter().any(|(id, r)| {
                    id != &tag_id && !same_owned_entity(id, &tag_id) && v.label_rect.intersects(r)
                });
            if collides {
                if v.is_vertical {
                    // Vertical valve: left side MUST use "end" anchor, right side MUST use "start" anchor!
                    let oriented_cands: [(f64, f64, &str); 6] = [
                        (v.cx - 28.0, v.cy + 6.0, "end"),
                        (v.cx + 28.0, v.cy + 6.0, "start"),
                        (v.cx - 30.0, v.cy - 14.0, "end"),
                        (v.cx + 30.0, v.cy - 14.0, "start"),
                        (v.cx - 30.0, v.cy + 24.0, "end"),
                        (v.cx + 30.0, v.cy + 24.0, "start"),
                    ];
                    let own_body = v.body_rect.expanded(3.0);
                    let mut chosen = None;
                    for (cx_c, cy_c, anch) in oriented_cands {
                        let r = text_rect(cx_c, cy_c, &v.node.tag, 20.0, true, anch);
                        if r.intersects(&own_body) {
                            continue;
                        }
                        if pipe_seg_rects
                            .iter()
                            .any(|pr| r.intersection_area(pr) > 4.0)
                        {
                            continue;
                        }
                        let occ_hit = occupied.iter().any(|(id, or)| {
                            id != &tag_id && !same_owned_entity(id, &tag_id) && r.intersects(or)
                        });
                        if !occ_hit {
                            chosen = Some((cx_c, cy_c, anch, r));
                            break;
                        }
                    }
                    if let Some((nx, ny, anch, nr)) = chosen {
                        v.label_x = nx;
                        v.label_y = ny;
                        v.label_anchor = anch.to_string();
                        v.label_rect = nr;
                        if let Some(entry) = occupied.iter_mut().find(|(id, _)| id == &tag_id) {
                            entry.1 = nr;
                        }
                        changed_in_pass = true;
                        resolved_count += 1;
                    }
                } else {
                    let cands = if v.chip_rect.is_some() {
                        vec![
                            (v.cx, v.cy + 40.0),
                            (v.cx + 34.0, v.cy + 40.0),
                            (v.cx - 34.0, v.cy + 40.0),
                            (v.cx, v.cy + 66.0),
                            (v.cx + 36.0, v.cy + 66.0),
                            (v.cx - 36.0, v.cy + 66.0),
                            (v.cx, v.cy + 94.0),
                            (v.cx + 42.0, v.cy + 94.0),
                            (v.cx - 42.0, v.cy + 94.0),
                            (v.cx, v.cy + 118.0),
                            (v.cx, v.cy - 88.0),
                            (v.cx + 42.0, v.cy - 88.0),
                            (v.cx - 42.0, v.cy - 88.0),
                            (v.cx, v.cy - 112.0),
                            (v.cx + 68.0, v.cy + 40.0),
                            (v.cx - 68.0, v.cy + 40.0),
                        ]
                    } else {
                        vec![
                            (v.cx, v.cy + 40.0),
                            (v.cx, v.cy + 64.0),
                            (v.cx, v.cy - 44.0),
                            (v.cx + 32.0, v.cy + 40.0),
                            (v.cx - 32.0, v.cy + 40.0),
                            (v.cx + 32.0, v.cy + 64.0),
                            (v.cx - 32.0, v.cy + 64.0),
                            (v.cx, v.cy + 88.0),
                            (v.cx, v.cy - 68.0),
                            (v.cx + 64.0, v.cy + 40.0),
                            (v.cx - 64.0, v.cy + 40.0),
                        ]
                    };
                    let mut chosen = None;
                    for &(cx_c, cy_c) in &cands {
                        let r = text_rect(cx_c, cy_c, &v.node.tag, 20.0, true, &v.label_anchor);
                        if r.intersection_area(&v.body_rect) > 4.0 {
                            continue;
                        }
                        if v.chip_rect
                            .map(|c| r.intersection_area(&c) > 4.0)
                            .unwrap_or(false)
                        {
                            continue;
                        }
                        let occ_hit = occupied.iter().any(|(id, or)| {
                            id != &tag_id && !same_owned_entity(id, &tag_id) && r.intersects(or)
                        });
                        if !occ_hit {
                            chosen = Some((cx_c, cy_c, r));
                            break;
                        }
                    }
                    if let Some((nx, ny, nr)) = chosen {
                        v.label_x = nx;
                        v.label_y = ny;
                        v.label_rect = nr;
                        if let Some(entry) = occupied.iter_mut().find(|(id, _)| id == &tag_id) {
                            entry.1 = nr;
                        }
                        changed_in_pass = true;
                        resolved_count += 1;
                    }
                }
            }
        }

        // 4b. Valve state labels (`LO`/`NC`): ensure no collision with dashed signal lines or nearby labels
        for v in &mut plan.valves {
            let state_id = format!("valve-state:{}", v.node.tag);
            if let Some((sx, sy, sr)) = &mut v.state_label_pos {
                let collides = occupied.iter().any(|(id, r)| {
                    id != &state_id && !same_owned_entity(id, &state_id) && sr.intersects(r)
                });
                if collides {
                    let st = v.node.normal_state.as_deref().unwrap_or("");
                    let picked = if v.is_vertical {
                        let v_cands: [(f64, f64, &str); 4] = [
                            (v.cx - 28.0, v.cy + 5.0, "end"),
                            (v.cx + 28.0, v.cy + 5.0, "start"),
                            (v.cx - 28.0, v.cy - 18.0, "end"),
                            (v.cx + 28.0, v.cy - 18.0, "start"),
                        ];
                        v_cands.into_iter().find_map(|(cx_c, cy_c, anch)| {
                            pick_zero_overlap_candidate(
                                st,
                                15.0,
                                true,
                                anch,
                                &[(cx_c, cy_c)],
                                &occupied,
                                &state_id,
                            )
                        })
                    } else {
                        let cands = [
                            (v.cx, v.cy - 42.0),
                            (v.cx + 28.0, v.cy - 28.0),
                            (v.cx - 28.0, v.cy - 28.0),
                            (v.cx, v.cy + 58.0),
                        ];
                        pick_zero_overlap_candidate(
                            st, 15.0, true, "middle", &cands, &occupied, &state_id,
                        )
                    };
                    if let Some((nx, ny, nr)) = picked {
                        *sx = nx;
                        *sy = ny;
                        *sr = nr;
                        // Keep occupied table in sync so later labels see the new state-label rect
                        if let Some(entry) = occupied.iter_mut().find(|(id, _)| id == &state_id) {
                            entry.1 = nr;
                        }
                        changed_in_pass = true;
                        resolved_count += 1;
                    }
                }
            }
        }

        // 4c. Spec break labels: elevate & shift to free midpoint between adjacent valves if colliding
        let valve_xs: Vec<(f64, f64)> = plan.valves.iter().map(|v| (v.cx, v.cy)).collect();
        for (idx, v) in plan.valves.iter_mut().enumerate() {
            if let Some(sb) = &mut v.spec_break_label {
                let collides = occupied.iter().any(|(id, r)| {
                    id != &sb.id && !same_owned_entity(id, &sb.id) && sb.rect.intersects(r)
                });
                if collides {
                    let mut cands = sb.candidates.clone();
                    if idx + 1 < valve_xs.len() && (valve_xs[idx + 1].1 - v.cy).abs() < 10.0 {
                        cands.insert(0, ((valve_xs[idx + 1].0 + v.cx) * 0.5, v.cy - 98.0));
                    }
                    if idx > 0 && (valve_xs[idx - 1].1 - v.cy).abs() < 10.0 {
                        cands.insert(0, ((valve_xs[idx - 1].0 + v.cx) * 0.5, v.cy - 98.0));
                    }
                    cands.push((v.cx, v.cy - 114.0));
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

        // 4d. Pipe line-number labels: pick first zero-overlap candidate across actuators, chips, instruments, valves, AND signals
        for pipe in &mut plan.pipes {
            if let Some(lbl) = &mut pipe.label {
                let collides = occupied
                    .iter()
                    .any(|(id, r)| id != &lbl.id && lbl.rect.intersects(r));
                if collides {
                    let mut cands = lbl.candidates.clone();
                    for dx in [90.0, -90.0, 165.0, -165.0, 240.0, -240.0, 320.0, -320.0] {
                        cands.push((lbl.x + dx, lbl.y));
                        cands.push((lbl.x + dx, lbl.y - 26.0));
                        cands.push((lbl.x + dx, lbl.y + 82.0));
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

    reanchor_moved_signals(plan);
    resolved_count += reroute_colliding_signals(plan);
    let residual_overlaps = audit_overlaps(plan);
    LayoutAudit {
        iterations,
        resolved_count,
        residual_overlaps,
    }
}

fn point_on_rect_border(pt: (f64, f64), r: Rect, tol: f64) -> bool {
    let in_x = pt.0 >= r.min_x() - tol && pt.0 <= r.max_x() + tol;
    let in_y = pt.1 >= r.min_y() - tol && pt.1 <= r.max_y() + tol;
    if !in_x || !in_y {
        return false;
    }
    (pt.0 - r.min_x()).abs() <= tol
        || (pt.0 - r.max_x()).abs() <= tol
        || (pt.1 - r.min_y()).abs() <= tol
        || (pt.1 - r.max_y()).abs() <= tol
}

fn base_signal_tag(tag: &str) -> &str {
    tag.strip_suffix("-UP")
        .or_else(|| tag.strip_suffix("-DN"))
        .unwrap_or(tag)
}

/// Keeps dashed signal start/end anchors attached ONLY when an instrument or nav panel was actually
/// shifted away from its original anchor point in Stage 4 — preserving intentional lateral offsets
/// (e.g., `FIC-103 -> FV-103`) and maintaining strict 90° Manhattan orthogonality.
fn reanchor_moved_signals(plan: &mut LayoutPlan) {
    let inst_rects: std::collections::HashMap<String, Rect> = plan
        .instruments
        .iter()
        .map(|i| (i.node.tag.clone(), i.rect))
        .collect();
    let nav_rects: std::collections::HashMap<String, Rect> = plan
        .nav_packages
        .iter()
        .map(|p| (p.node.tag.clone(), p.rect))
        .collect();

    for sig in &mut plan.signals {
        if sig.points.len() < 2 {
            continue;
        }

        // Start point attached to an instrument (including dual-tap -UP / -DN)
        let from_base = base_signal_tag(&sig.from_tag);
        if let Some(&src) = inst_rects.get(from_base) {
            let old_start = sig.points[0];
            if !point_on_rect_border(old_start, src, 2.0) {
                let last = *sig.points.last().unwrap_or(&old_start);
                let anchor_y = if last.1 < src.min_y() {
                    src.min_y()
                } else {
                    src.max_y()
                };
                let anchor_x = if sig.from_tag.ends_with("-UP") {
                    src.min_x() + 38.0
                } else if sig.from_tag.ends_with("-DN") {
                    src.max_x() - 38.0
                } else {
                    old_start.0.clamp(src.min_x() + 18.0, src.max_x() - 18.0)
                };
                let new_start = (anchor_x, anchor_y);
                if sig.points.len() == 2 {
                    let end = sig.points[1];
                    if (new_start.0 - end.0).abs() > 1.0 && (new_start.1 - end.1).abs() > 1.0 {
                        let mid_y = (new_start.1 + end.1) * 0.5;
                        sig.points = vec![new_start, (new_start.0, mid_y), (end.0, mid_y), end];
                    } else {
                        sig.points[0] = new_start;
                    }
                } else {
                    sig.points[0] = new_start;
                    if (sig.points[1].0 - old_start.0).abs() < 1.0 {
                        sig.points[1].0 = new_start.0;
                    } else if (sig.points[1].1 - old_start.1).abs() < 1.0 {
                        sig.points[1].1 = new_start.1;
                    } else {
                        // Insert orthogonal elbow so segment 0->1 never becomes diagonal
                        let elbow = (new_start.0, sig.points[1].1);
                        sig.points.insert(1, elbow);
                    }
                }
            }
        }

        // End point attached to a nav package or an instrument (e.g. VMS UCP -> VAHH/TAHH)
        let target_rect = nav_rects
            .get(&sig.to_tag)
            .or_else(|| inst_rects.get(&sig.to_tag))
            .copied();
        if let Some(dst) = target_rect {
            let last_idx = sig.points.len() - 1;
            let old_end = sig.points[last_idx];
            if !point_on_rect_border(old_end, dst, 2.0) {
                let first = sig.points[0];
                let new_end = if first.1 > dst.max_y() {
                    (dst.cx(), dst.max_y())
                } else if first.1 < dst.min_y() {
                    (dst.cx(), dst.min_y())
                } else if first.0 <= dst.min_x() {
                    (dst.min_x(), dst.cy())
                } else {
                    (dst.max_x(), dst.cy())
                };
                if last_idx == 1 {
                    if (first.0 - new_end.0).abs() > 1.0 && (first.1 - new_end.1).abs() > 1.0 {
                        let mid_y = (first.1 + new_end.1) * 0.5;
                        sig.points = vec![first, (first.0, mid_y), (new_end.0, mid_y), new_end];
                    } else {
                        sig.points[1] = new_end;
                    }
                } else {
                    sig.points[last_idx] = new_end;
                    if (sig.points[last_idx - 1].0 - old_end.0).abs() < 1.0 {
                        sig.points[last_idx - 1].0 = new_end.0;
                    } else if (sig.points[last_idx - 1].1 - old_end.1).abs() < 1.0 {
                        sig.points[last_idx - 1].1 = new_end.1;
                    } else {
                        // Insert orthogonal elbow so segment (last-1)->last never becomes diagonal
                        let elbow = (sig.points[last_idx - 1].0, new_end.1);
                        sig.points.insert(last_idx, elbow);
                    }
                }
            }
        }
    }
}

/// Simplifies a polyline into clean orthogonal Manhattan points by removing duplicate
/// and collinear intermediate vertices.
fn simplify_manhattan(raw: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut dedup: Vec<(f64, f64)> = Vec::with_capacity(raw.len());
    for &(x, y) in raw {
        if let Some(&(lx, ly)) = dedup.last() {
            if (x - lx).abs() < 0.5 && (y - ly).abs() < 0.5 {
                continue;
            }
        }
        dedup.push((x, y));
    }
    if dedup.len() <= 2 {
        return dedup;
    }
    let mut out = vec![dedup[0]];
    for i in 1..(dedup.len() - 1) {
        let Some(&prev) = out.last() else {
            continue;
        };
        let cur = dedup[i];
        let next = dedup[i + 1];
        let same_x = (prev.0 - cur.0).abs() < 0.5 && (cur.0 - next.0).abs() < 0.5;
        let same_y = (prev.1 - cur.1).abs() < 0.5 && (cur.1 - next.1).abs() < 0.5;
        if !same_x && !same_y {
            out.push(cur);
        }
    }
    if let Some(&last) = dedup.last() {
        out.push(last);
    }
    out
}

/// Computes total collision area (px²) between a candidate signal route and all foreign
/// obstacles, matching the exact `audit_overlaps` geometry rules (`expanded(-4.0)` for
/// `inst:`, `valve-body:`, `valve-chip:`, and `equip:` + `same_owned_entity`).
fn signal_route_collision_area(
    sig_tag_id: &str,
    points: &[(f64, f64)],
    obstacles: &[(String, Rect)],
) -> f64 {
    let mut total = 0.0_f64;
    for win in points.windows(2) {
        let (x1, y1) = win[0];
        let (x2, y2) = win[1];
        let seg_rect = Rect::new(
            x1.min(x2) - 4.0,
            y1.min(y2) - 4.0,
            (x1 - x2).abs().max(2.0) + 8.0,
            (y1 - y2).abs().max(2.0) + 8.0,
        );
        for (obs_id, obs_rect) in obstacles {
            if same_owned_entity(obs_id, sig_tag_id) {
                continue;
            }
            let area = obs_rect.intersection_area(&seg_rect);
            if area > 1.0 {
                total += area;
            }
        }
    }
    total
}

/// Reroutes any `plan.signals` polyline whose segments collide (`> 1.0 px²`) with foreign
/// instrument faceplates, valve bodies/tags/chips, equipment bodies, or floating labels,
/// testing orthogonal Manhattan Z-routes and U-routes through inter-row Y corridors and
/// inter-column X corridors until collision area drops to `<= 1.0 px²`.
fn reroute_colliding_signals(plan: &mut LayoutPlan) -> usize {
    if plan.signals.is_empty() {
        return 0;
    }

    // Collect blocking obstacles matching `audit_overlaps` rules (+ equipment bodies).
    let mut obstacles: Vec<(String, Rect)> = Vec::new();
    for inst in &plan.instruments {
        obstacles.push((format!("inst:{}", inst.node.tag), inst.rect.expanded(-4.0)));
    }
    for v in &plan.valves {
        obstacles.push((format!("valve-tag:{}", v.node.tag), v.label_rect));
        obstacles.push((
            format!("valve-body:{}", v.node.tag),
            v.body_rect.expanded(-4.0),
        ));
        if let Some(chip) = v.chip_rect {
            obstacles.push((format!("valve-chip:{}", v.node.tag), chip.expanded(-4.0)));
        }
        if let Some((_, _, sr)) = &v.state_label_pos {
            obstacles.push((format!("valve-state:{}", v.node.tag), *sr));
        }
        if let Some(sb) = &v.spec_break_label {
            obstacles.push((sb.id.clone(), sb.rect));
        }
        if let Some(badge) = v.safety_badge_rect {
            obstacles.push((format!("valve-badge:{}", v.node.tag), badge));
        }
    }
    for eq in &plan.equipment {
        obstacles.push((
            format!("equip:{}", eq.node.tag),
            eq.body_rect.expanded(-4.0),
        ));
        if let Some(m) = eq.motor_rect {
            obstacles.push((format!("motor:{}", eq.node.tag), m.expanded(-2.0)));
        }
    }
    for pkg in &plan.nav_packages {
        obstacles.push((format!("nav:{}", pkg.node.tag), pkg.rect.expanded(-4.0)));
    }
    for fe in &plan.flow_elements {
        obstacles.push((format!("fe:{}", fe.node.tag), fe.rect.expanded(-2.0)));
    }
    for (idx, conn) in plan.connectors.iter().enumerate() {
        obstacles.push((format!("conn:{idx}"), conn.rect.expanded(-2.0)));
    }
    for pipe in &plan.pipes {
        if let Some(lbl) = &pipe.label {
            obstacles.push((lbl.id.clone(), lbl.rect));
        }
    }

    // Candidate horizontal Y corridors: 18 px above/below instrument rows + zone gutters.
    let mut raw_y: Vec<f64> = vec![780.0, 998.0, 1025.0, 1195.0, 1208.0];
    for inst in &plan.instruments {
        raw_y.push(inst.rect.min_y() - 18.0);
        raw_y.push(inst.rect.max_y() + 18.0);
        raw_y.push(inst.rect.min_y() - 10.0);
        raw_y.push(inst.rect.max_y() + 10.0);
    }
    for z in &plan.zones {
        raw_y.push(z.rect.min_y() + 40.0);
        raw_y.push(z.rect.max_y() - 14.0);
    }
    raw_y.retain(|y| y.is_finite() && (126.0..=2120.0).contains(y));
    raw_y.sort_by(|a, b| a.total_cmp(b));
    let mut y_corridors: Vec<f64> = Vec::new();
    for y in raw_y {
        if y_corridors
            .last()
            .is_none_or(|&prev| (y - prev).abs() >= 4.0)
        {
            y_corridors.push(y);
        }
    }

    // Candidate vertical X corridors: gaps between adjacent instrument columns + zone margins.
    let mut raw_x: Vec<f64> = Vec::new();
    let mut inst_xs: Vec<(f64, f64)> = plan
        .instruments
        .iter()
        .map(|i| (i.rect.min_x(), i.rect.max_x()))
        .collect();
    inst_xs.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (min_x, max_x) in &inst_xs {
        raw_x.push(min_x - 10.0);
        raw_x.push(max_x + 10.0);
    }
    for win in inst_xs.windows(2) {
        let gap = win[1].0 - win[0].1;
        if gap >= 4.0 {
            raw_x.push((win[0].1 + win[1].0) * 0.5);
        }
    }
    for z in &plan.zones {
        raw_x.push(z.rect.min_x() + 14.0);
        raw_x.push(z.rect.max_x() - 14.0);
    }
    raw_x.retain(|x| x.is_finite() && (48.0..=3792.0).contains(x));
    raw_x.sort_by(|a, b| a.total_cmp(b));
    let mut x_corridors: Vec<f64> = Vec::new();
    for x in raw_x {
        if x_corridors
            .last()
            .is_none_or(|&prev| (x - prev).abs() >= 6.0)
        {
            x_corridors.push(x);
        }
    }

    let mut rerouted = 0usize;
    for (s_idx, sig) in plan.signals.iter_mut().enumerate() {
        if sig.points.len() < 2 {
            continue;
        }
        let sig_id = format!("signal-seg|{}|{}|{s_idx}|0", sig.from_tag, sig.to_tag);
        let orig_area = signal_route_collision_area(&sig_id, &sig.points, &obstacles);
        if orig_area <= 1.0 {
            continue;
        }

        let start = sig.points[0];
        let Some(&end) = sig.points.last() else {
            continue;
        };
        let mid_y = (start.1 + end.1) * 0.5;
        let mid_x = (start.0 + end.0) * 0.5;

        let mut best_area = orig_area;
        let mut best_pts: Option<Vec<(f64, f64)>> = None;

        let mut consider = |raw_pts: &[(f64, f64)]| -> bool {
            let pts = simplify_manhattan(raw_pts);
            if pts.len() < 2 {
                return false;
            }
            let area = signal_route_collision_area(&sig_id, &pts, &obstacles);
            if area + 0.01 < best_area {
                best_area = area;
                best_pts = Some(pts);
            }
            best_area <= 1.0
        };

        // Order corridors by proximity to the signal midpoint for shortest clean detours first.
        let mut sorted_y = y_corridors.clone();
        sorted_y.sort_by(|a, b| (a - mid_y).abs().total_cmp(&(b - mid_y).abs()));
        let mut sorted_x = x_corridors.clone();
        sorted_x.sort_by(|a, b| (a - mid_x).abs().total_cmp(&(b - mid_x).abs()));

        // 1. Horizontal Z-routes through Y corridors
        let mut solved = false;
        for &yc in &sorted_y {
            if consider(&[start, (start.0, yc), (end.0, yc), end]) {
                solved = true;
                break;
            }
        }

        // 2. Vertical Z-routes through X corridors
        if !solved {
            for &xc in &sorted_x {
                if consider(&[start, (xc, start.1), (xc, end.1), end]) {
                    solved = true;
                    break;
                }
            }
        }

        // 3. Single-jog U-routes combining one X corridor and one Y corridor
        if !solved {
            'u_search: for &xc in sorted_x.iter().take(28) {
                for &yc in sorted_y.iter().take(24) {
                    if consider(&[start, (start.0, yc), (xc, yc), (xc, end.1), end])
                        || consider(&[start, (xc, start.1), (xc, yc), (end.0, yc), end])
                    {
                        solved = true;
                        break 'u_search;
                    }
                }
            }
        }

        // 4. Two-corridor dogleg (exit start horizontally via nearby y_exit -> column xc -> target yc -> end)
        if !solved {
            let exit_ys: Vec<f64> = [
                start.1 - 14.0,
                start.1 + 14.0,
                start.1 - 22.0,
                start.1 + 22.0,
            ]
            .into_iter()
            .filter(|y| (126.0..=2120.0).contains(y))
            .collect();
            'dogleg: for &y_exit in &exit_ys {
                for &xc in sorted_x.iter().take(24) {
                    for &yc in sorted_y.iter().take(18) {
                        if consider(&[
                            start,
                            (start.0, y_exit),
                            (xc, y_exit),
                            (xc, yc),
                            (end.0, yc),
                            end,
                        ]) {
                            break 'dogleg;
                        }
                    }
                }
            }
        }

        if let Some(pts) = best_pts {
            sig.points = pts;
            rerouted += 1;
        }
    }
    rerouted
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
        if !(60.0..=3780.0).contains(&cx) || !(130.0..=2110.0).contains(&cy) {
            continue;
        }
        let cand_rect = text_rect(cx, cy, text, font_size, bold, anchor);
        let overlap_area: f64 = occupied
            .iter()
            .filter(|(id, _)| id != self_id && !same_owned_entity(id, self_id))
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
    for (idx, conn) in plan.connectors.iter().enumerate() {
        let key = if conn.node.line_number.trim().is_empty() {
            format!("conn:{idx}")
        } else {
            format!("conn:{}:{idx}", conn.node.line_number)
        };
        out.push((key, conn.rect));
    }
    if plan.specs_panel.rect.w > 0.0 && plan.specs_panel.rect.h > 0.0 {
        out.push(("specs-panel".to_string(), plan.specs_panel.rect));
    }
    out
}

/// Checks all placed bounding boxes AND dashed signals vs floating labels, valve bodies/chips/tags,
/// and non-owner instrument boxes for any residual visual overlap.
pub fn audit_overlaps(plan: &LayoutPlan) -> Vec<OverlapWarning> {
    let mut items = collect_pinned_rects(plan);
    let mut signal_checked: Vec<(String, Rect)> = Vec::new();

    for inst in &plan.instruments {
        let id = format!("inst:{}", inst.node.tag);
        items.push((id.clone(), inst.rect));
        signal_checked.push((id, inst.rect));
    }
    for v in &plan.valves {
        let tag_id = format!("valve-tag:{}", v.node.tag);
        items.push((tag_id.clone(), v.label_rect));
        signal_checked.push((tag_id, v.label_rect));
        signal_checked.push((format!("valve-body:{}", v.node.tag), v.body_rect));
        if let Some(chip) = v.chip_rect {
            signal_checked.push((format!("valve-chip:{}", v.node.tag), chip));
        }
        if let Some((_, _, sr)) = &v.state_label_pos {
            let id = format!("valve-state:{}", v.node.tag);
            items.push((id.clone(), *sr));
            signal_checked.push((id, *sr));
        }
        if let Some(sb) = &v.spec_break_label {
            items.push((sb.id.clone(), sb.rect));
            signal_checked.push((sb.id.clone(), sb.rect));
        }
    }
    for pipe in &plan.pipes {
        if let Some(lbl) = &pipe.label {
            items.push((lbl.id.clone(), lbl.rect));
            signal_checked.push((lbl.id.clone(), lbl.rect));
        }
    }

    let mut warnings = Vec::new();
    for i in 0..items.len() {
        for j in (i + 1)..items.len() {
            let (ref a_id, a_rect) = items[i];
            let (ref b_id, b_rect) = items[j];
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

    let signal_rects = collect_signal_segment_rects(plan);
    for (target_id, target_rect) in &signal_checked {
        for (sig_id, sig_rect) in &signal_rects {
            if same_owned_entity(target_id, sig_id) {
                continue;
            }
            // Allow an instrument's own start/end impulse line to touch its border by shrinking target slightly for non-label boxes
            let check_rect = if target_id.starts_with("inst:")
                || target_id.starts_with("valve-body:")
                || target_id.starts_with("valve-chip:")
            {
                target_rect.expanded(-4.0)
            } else {
                *target_rect
            };
            let area = check_rect.intersection_area(sig_rect);
            if area > 1.0 {
                warnings.push(OverlapWarning {
                    a_id: target_id.clone(),
                    b_id: sig_id.clone(),
                    area_px2: (area * 10.0).round() / 10.0,
                });
            }
        }
    }
    warnings
}

fn same_owned_entity(a: &str, b: &str) -> bool {
    fn owners_of(s: &str) -> Vec<&str> {
        if let Some(rest) = s.strip_prefix("signal-seg|") {
            let mut parts = rest.split('|');
            let mut out = Vec::new();
            if let Some(from) = parts.next().filter(|t| !t.is_empty()) {
                out.push(base_signal_tag(from));
            }
            if let Some(to) = parts.next().filter(|t| !t.is_empty()) {
                out.push(base_signal_tag(to));
            }
            return out;
        }
        if let Some((_kind, tag)) = s.split_once(':') {
            if !tag.is_empty() {
                return vec![base_signal_tag(tag)];
            }
        }
        Vec::new()
    }
    let oa = owners_of(a);
    let ob = owners_of(b);
    oa.iter().any(|ta| ob.contains(ta))
}
