//! Topology-Driven 4K Layout Engine (`stage3_topology_layout.rs`).
//!
//! Derives zones, swimlanes, equipment positions, vertical crossovers (`LO`/`LC`), parallel bypass
//! loops (`K → HX → K || AOV`), relief risers anchored at the real hydraulic source, `1→N` outlet
//! manifolds, isolated utility headers (`IA`), instrument faceplate strips, T-junction dots, and
//! non-connecting line hops strictly from [`ProcessGraph`].

pub use crate::design_constants::ROUTE_CLEARANCE_PX;
use crate::design_constants::{
    FEED_COL_COMMON_W, FEED_COL_GAP, FEED_COL_UTILITY_W, PROCESS_TOP_NO_RELIEF_OFFSET,
    RELIEF_BAND_H, RELIEF_BAND_TOP_OFFSET, RELIEF_LINE_OFFSET, RELIEF_TO_PROCESS_GAP,
};
use crate::ir::{
    AttachmentRef, ConnectorDirection, EquipmentKind, EquipmentNode, FlowElementNode, HmiModel,
    InstrumentNode, LaneHint, OffPageConnector, PipeClass, SignalSafetyKind, ValveKind, ValveNode,
    ZoneHint,
};
use crate::process_graph::{EdgeDomain, GraphNode, NodeSubtype, ProcessGraph, TopologyKind};
use crate::stage3_layout::{
    build_placed_valve_ex, estimate_text_width, finalize_layout_plan, route_manhattan, text_rect,
    LayoutPlan, PlacedBranchAnchor, PlacedConnector, PlacedEquipment,
    PlacedFloatingLabel as FloatingLabel, PlacedFlowElement, PlacedInstrument, PlacedValve, Rect,
    RoutedPipe as PlacedPipe, RoutedSignal, SpecsPanelLayout, ZoneBox, CANVAS_H, CANVAS_W,
    DATA_BOX_H, DATA_BOX_W, HEADER_H, OUTER_MARGIN,
};
use std::collections::{HashMap, HashSet};

fn allocate_unique_sheet_ref(preferred: &str, used: &mut HashSet<String>) -> String {
    let base = preferred.trim().to_ascii_uppercase();
    let base = if base.is_empty() {
        "SH".to_string()
    } else {
        base
    };
    if used.insert(base.clone()) {
        return base;
    }
    let mut seq = 2usize;
    loop {
        let candidate = format!("{base}-{seq}");
        if used.insert(candidate.clone()) {
            return candidate;
        }
        seq += 1;
    }
}

/// Computes a full 4K (`3840 × 2160`) ISA-101 / Experion PKS layout directly from `graph`,
/// without using any fixed single-pump/recycle template.
pub fn compute_topology_layout(model: &HmiModel, graph: &ProcessGraph) -> LayoutPlan {
    let analysis = graph.analyze_topology();
    let nodes_by_id = graph.node_map();
    let mut used_sheet_refs: HashSet<String> = HashSet::new();
    let mut branch_anchors: Vec<PlacedBranchAnchor> = Vec::new();

    let has_relief = !analysis.relief_branches.is_empty() || !analysis.relief_headers.is_empty();
    let has_common_source = !analysis.common_sources.is_empty();
    let has_utility = !analysis.utilities.is_empty();

    // Vertical band allocation (full lower canvas reserved for process synoptic, no Design Basis box)
    let relief_top = HEADER_H + RELIEF_BAND_TOP_OFFSET; // 126
    let relief_h = RELIEF_BAND_H; // 126..244
    let y_relief = relief_top + RELIEF_LINE_OFFSET; // 198
    let proc_top = if has_relief {
        relief_top + relief_h + RELIEF_TO_PROCESS_GAP // 258
    } else {
        HEADER_H + PROCESS_TOP_NO_RELIEF_OFFSET // 128
    };
    let proc_bot = CANVAS_H - OUTER_MARGIN;

    // Horizontal column allocation (34px vertical utility gutter guarantees >= 16px clearance on both sides!)
    let feed_col_w = if has_common_source {
        FEED_COL_COMMON_W
    } else if has_utility {
        FEED_COL_UTILITY_W
    } else {
        0.0
    };
    let feed_col_gap = FEED_COL_GAP;
    let train_zone_x = if feed_col_w > 0.0 {
        OUTER_MARGIN + feed_col_w + feed_col_gap
    } else {
        OUTER_MARGIN
    };
    let train_zone_max_x = CANVAS_W - OUTER_MARGIN; // 3800
    let train_zone_w = train_zone_max_x - train_zone_x;

    // 1. Dynamic Zones derived strictly from actual graph structure
    let mut zones: Vec<ZoneBox> = Vec::new();
    if has_relief {
        zones.push(ZoneBox {
            id: "zone-relief-header".to_string(),
            hint: ZoneHint::TopMid,
            title: "OVERPRESSURE RELIEF & SAFETY HEADER".to_string(),
            rect: Rect::new(
                OUTER_MARGIN,
                relief_top,
                CANVAS_W - 2.0 * OUTER_MARGIN,
                relief_h,
            ),
        });
    }
    if feed_col_w > 0.0 {
        let feed_title = if has_common_source && has_utility {
            "FEED STORAGE & UTILITIES"
        } else if has_common_source {
            "COMMON FEED & STORAGE"
        } else {
            "INSTRUMENT UTILITIES"
        };
        zones.push(ZoneBox {
            id: "zone-feed-storage".to_string(),
            hint: ZoneHint::TopLeft,
            title: feed_title.to_string(),
            rect: Rect::new(OUTER_MARGIN, proc_top, feed_col_w, proc_bot - proc_top),
        });
    }

    let train_count = analysis.trains.len().max(1);
    // 36px inter-train gutter guarantees >= 18px clearance for horizontal utility corridors between trains!
    let train_gutter = if train_count > 1 { 36.0 } else { 0.0 };
    let total_train_h = (proc_bot - proc_top) - train_gutter * ((train_count - 1) as f64);
    let each_train_h = total_train_h / (train_count as f64);

    let mut train_zone_rects: Vec<Rect> = Vec::new();
    let mut train_y_lines: Vec<f64> = Vec::new();
    for (t_idx, train) in analysis.trains.iter().enumerate() {
        let zy = proc_top + (t_idx as f64) * (each_train_h + train_gutter);
        let zr = Rect::new(train_zone_x, zy, train_zone_w, each_train_h);
        // Place process spine slightly below center on Train 0 (instruments/bypass above)
        // and slightly above center on Train 1+ (bypass/instruments below) for mirrored symmetry!
        let spine_y = if train_count >= 2 {
            if t_idx == 0 {
                zy + each_train_h * 0.62
            } else {
                zy + each_train_h * 0.36
            }
        } else if analysis.kind == TopologyKind::SingleTrainWithRecycle {
            zy + each_train_h * 0.64
        } else {
            zy + each_train_h * 0.52
        };
        train_zone_rects.push(zr);
        train_y_lines.push(spine_y);
        zones.push(ZoneBox {
            id: format!("zone-train-{}", t_idx + 1),
            hint: if t_idx == 0 {
                ZoneHint::MainProcess
            } else {
                ZoneHint::DischargeDrains
            },
            title: train.title.clone(),
            rect: zr,
        });
    }

    let specs_panel = SpecsPanelLayout {
        rect: Rect::new(0.0, 0.0, 0.0, 0.0),
        rows: Vec::new(),
    };

    // Output collections
    let mut equipment: Vec<PlacedEquipment> = Vec::new();
    let mut valves: Vec<PlacedValve> = Vec::new();
    let mut flow_elements: Vec<PlacedFlowElement> = Vec::new();
    let mut instruments: Vec<PlacedInstrument> = Vec::new();
    let mut connectors: Vec<PlacedConnector> = Vec::new();
    let mut pipes: Vec<PlacedPipe> = Vec::new();
    let mut signals: Vec<RoutedSignal> = Vec::new();

    // Exact node center & port anchor registry used both for Manhattan routing and QA Gate validation
    let mut node_pos: HashMap<String, (f64, f64)> = HashMap::new();
    let mut node_in_port: HashMap<String, (f64, f64)> = HashMap::new();
    let mut node_out_port: HashMap<String, (f64, f64)> = HashMap::new();
    let mut node_relief_port: HashMap<String, (f64, f64)> = HashMap::new();
    let mut node_rect_map: HashMap<String, Rect> = HashMap::new();
    let mut placed_node_ids: HashSet<String> = HashSet::new();

    // 2. Place Common Upstream Sources (e.g. Feed Tank feeding parallel trains) and any upstream inlets feeding them
    for (idx, src_id) in analysis.common_sources.iter().enumerate() {
        let Some(node) = nodes_by_id.get(src_id.as_str()) else {
            continue;
        };
        let cx = OUTER_MARGIN + feed_col_w * 0.52;
        // Center vertically between the actual trains fed by this source (rather than assuming all trains)
        let fed_ys: Vec<f64> = graph
            .edges
            .iter()
            .filter(|e| e.domain == EdgeDomain::ProcessPipe && e.from_node == *src_id)
            .filter_map(|e| {
                analysis
                    .trains
                    .iter()
                    .position(|t| t.backbone_nodes.iter().any(|nid| nid == &e.to_node))
                    .and_then(|ti| train_y_lines.get(ti).copied())
            })
            .collect();
        let has_inlet = analysis
            .common_source_inlets
            .iter()
            .any(|(_, tgt)| tgt == src_id);
        let base_cy = if !fed_ys.is_empty() {
            let min_y = fed_ys.iter().copied().fold(f64::INFINITY, f64::min);
            let max_y = fed_ys.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            (min_y + max_y) * 0.5
        } else if train_y_lines.len() >= 2 {
            (train_y_lines[0] + train_y_lines[train_y_lines.len() - 1]) * 0.5
        } else {
            train_y_lines.first().copied().unwrap_or(950.0)
        };
        let min_cy = if has_inlet {
            proc_top + 280.0
        } else {
            proc_top + 160.0
        };
        let cy = (base_cy + (idx as f64) * 240.0).max(min_cy);
        let (bw, bh) = match node.subtype {
            NodeSubtype::Tank => (180.0, 210.0),
            NodeSubtype::VerticalVessel => (130.0, 200.0),
            NodeSubtype::HorizontalVessel => (220.0, 110.0),
            _ => (150.0, 110.0),
        };
        let body_rect = Rect::new(cx - bw * 0.5, cy - bh * 0.5, bw, bh);
        let tw = estimate_text_width(&node.tag, 22.0, true)
            .max(estimate_text_width(&node.label, 14.0, false))
            .clamp(160.0, 260.0);
        let text_rect = Rect::new(cx - tw * 0.5, body_rect.max_y() + 10.0, tw, 46.0);
        let eq_kind = subtype_to_equipment_kind(node.subtype);
        let motor_rect = node
            .motor_tag
            .as_ref()
            .filter(|m| !m.trim().is_empty())
            .map(|_| Rect::new(body_rect.max_x() + 18.0, cy - 32.0, 96.0, 64.0));
        equipment.push(PlacedEquipment {
            node: EquipmentNode {
                tag: node.tag.clone(),
                label: node.label.clone(),
                subtitle: if node.label != node.tag {
                    node.label.clone()
                } else {
                    String::new()
                },
                ref_doc: None,
                kind: eq_kind,
                is_primary: false,
                motor_tag: node.motor_tag.clone(),
                motor_power: None,
                nozzles: Vec::new(),
                zone_hint: ZoneHint::TopLeft,
            },
            body_rect,
            motor_rect,
            text_rect,
            suction_x: body_rect.min_x(),
            discharge_x: body_rect.max_x(),
        });
        node_pos.insert(node.id.clone(), (cx, cy));
        node_in_port.insert(
            node.id.clone(),
            if has_inlet {
                (cx, body_rect.min_y())
            } else {
                (body_rect.min_x(), cy)
            },
        );
        node_out_port.insert(node.id.clone(), (body_rect.max_x(), cy));
        node_relief_port.insert(node.id.clone(), (cx, body_rect.min_y()));
        node_rect_map.insert(node.id.clone(), body_rect);
        placed_node_ids.insert(node.id.clone());
    }

    // 2b. Place Common Source Upstream Inlets (e.g. MAIN WATER SUPPLY feeding TANK 01 from top of feed column)
    for (i_idx, (inlet_id, target_src_id)) in analysis.common_source_inlets.iter().enumerate() {
        let Some(n) = nodes_by_id.get(inlet_id.as_str()) else {
            continue;
        };
        let uw = (feed_col_w - 36.0).clamp(240.0, 320.0);
        let iy = proc_top + 78.0 + (i_idx as f64) * 86.0;
        let rect = Rect::new(OUTER_MARGIN + 18.0, iy - 32.0, uw, 64.0);
        let sheet_ref =
            allocate_unique_sheet_ref(&format!("IN-{}", i_idx + 1), &mut used_sheet_refs);
        connectors.push(PlacedConnector {
            node: OffPageConnector {
                direction: ConnectorDirection::Inbound,
                title: n.tag.clone(),
                line_number: n.label.clone(),
                sheet_ref,
                pipe_class: PipeClass::MainProcess,
                lane_hint: LaneHint::Main,
            },
            rect,
            anchor_point: (rect.cx(), rect.max_y()),
            display_title: n.tag.clone(),
            badge_rect: Rect::new(rect.max_x() - 88.0, rect.max_y() - 30.0, 66.0, 22.0),
        });
        let drop_x = node_in_port
            .get(target_src_id)
            .map(|p| p.0)
            .unwrap_or(rect.cx());
        node_pos.insert(n.id.clone(), (drop_x, rect.max_y()));
        node_out_port.insert(n.id.clone(), (drop_x, rect.max_y()));
        node_rect_map.insert(n.id.clone(), rect);
        placed_node_ids.insert(n.id.clone());
    }

    // 3. Place Relief Header Connector(s) at top-right if present
    let relief_out_w = 340.0;
    let relief_out_x = CANVAS_W - OUTER_MARGIN - relief_out_w - 14.0;
    for (idx, rh_id) in analysis.relief_headers.iter().enumerate() {
        let Some(node) = nodes_by_id.get(rh_id.as_str()) else {
            continue;
        };
        let cy = y_relief + (idx as f64) * 60.0;
        let rect = Rect::new(relief_out_x, cy - 34.0, relief_out_w, 68.0);
        let preferred_rel = if analysis.relief_headers.len() > 1 {
            format!("REL-{}", idx + 1)
        } else {
            "RELIEF".to_string()
        };
        let sheet_ref = allocate_unique_sheet_ref(&preferred_rel, &mut used_sheet_refs);
        connectors.push(PlacedConnector {
            node: OffPageConnector {
                direction: ConnectorDirection::Outbound,
                title: node.tag.clone(),
                line_number: node.label.clone(),
                sheet_ref,
                pipe_class: PipeClass::AuxReliefLube,
                lane_hint: LaneHint::Flare,
            },
            rect,
            anchor_point: (rect.min_x(), cy),
            display_title: node.tag.clone(),
            badge_rect: Rect::new(rect.max_x() - 104.0, rect.max_y() - 32.0, 82.0, 24.0),
        });
        node_pos.insert(node.id.clone(), (rect.min_x(), cy));
        node_in_port.insert(node.id.clone(), (rect.min_x(), cy));
        node_rect_map.insert(node.id.clone(), rect);
        placed_node_ids.insert(node.id.clone());
    }

    // 4. Determine global horizontal regions inside train swimlanes:
    //    [train_x_start .. manifold_split_x] = backbone (aligned across parallel trains!)
    //    [manifold_split_x .. outlet_conn_x] = 1→N outlet manifold branches (if any)
    //    [outlet_conn_x .. train_zone_max_x] = outbound off-page connectors
    let has_any_outlets_in_manifold = analysis
        .trains
        .iter()
        .any(|t| !t.outlet_branches.is_empty());
    let has_any_outlet_connectors = graph
        .nodes
        .iter()
        .any(|n| n.subtype == NodeSubtype::ProcessOutlet);
    let has_any_inlet_connectors = graph
        .nodes
        .iter()
        .any(|n| n.subtype == NodeSubtype::ProcessInlet);

    let out_conn_w = 270.0;
    let out_conn_x = if has_any_outlet_connectors {
        train_zone_max_x - out_conn_w - 14.0
    } else {
        train_zone_max_x - 40.0
    };
    let in_conn_w = 270.0;
    let backbone_start_x = if has_any_inlet_connectors && !has_common_source {
        train_zone_x + in_conn_w + 165.0
    } else {
        train_zone_x + 115.0
    };

    // Reserve horizontal width for outlet manifold branches (based on max non-outlet nodes per branch)
    let max_manifold_nodes = analysis
        .trains
        .iter()
        .flat_map(|t| t.outlet_branches.iter())
        .map(|b| {
            b.nodes
                .iter()
                .filter(|id| {
                    nodes_by_id
                        .get(id.as_str())
                        .map(|n| n.subtype != NodeSubtype::ProcessOutlet)
                        .unwrap_or(false)
                })
                .count()
        })
        .max()
        .unwrap_or(0);
    let manifold_span = if has_any_outlets_in_manifold {
        (110.0 + (max_manifold_nodes as f64) * 165.0).clamp(260.0, 520.0)
    } else {
        0.0
    };
    let backbone_end_x = if has_any_outlets_in_manifold {
        out_conn_x - manifold_span - 55.0
    } else {
        out_conn_x - 85.0
    };

    // 5. Place each train's backbone nodes in STRICT topological order left-to-right!
    // Pre-compute normalized column slots across all trains so corresponding stages
    // (e.g. Suction MOV, Pump, Check, Discharge MOV, Flow Meter, AOV, 3-Way SOV) align cleanly.
    let mut node_train_idx: HashMap<String, usize> = HashMap::new();

    for (t_idx, train) in analysis.trains.iter().enumerate() {
        let spine_y = train_y_lines[t_idx];
        // Filter out ProcessInlet / ProcessOutlet from interior spacing so connectors stay pinned at zone edges
        let mut inlet_nodes = Vec::new();
        let mut outlet_nodes = Vec::new();
        let mut interior_nodes = Vec::new();
        for id in &train.backbone_nodes {
            node_train_idx.insert(id.clone(), t_idx);
            let Some(n) = nodes_by_id.get(id.as_str()) else {
                continue;
            };
            if n.subtype == NodeSubtype::ProcessInlet {
                inlet_nodes.push(id.clone());
            } else if n.subtype == NodeSubtype::ProcessOutlet {
                outlet_nodes.push(id.clone());
            } else {
                interior_nodes.push(id.clone());
            }
        }

        // Place inbound connectors on left edge of train zone
        for (i_idx, in_id) in inlet_nodes.iter().enumerate() {
            let Some(n) = nodes_by_id.get(in_id.as_str()) else {
                continue;
            };
            let cy = spine_y + (i_idx as f64) * 90.0;
            let rect = Rect::new(train_zone_x + 14.0, cy - 34.0, in_conn_w, 68.0);
            let preferred_in = if train_count > 1 {
                format!("IN-T{}", t_idx + 1)
            } else {
                format!("IN-{}", i_idx + 1)
            };
            let sheet_ref = allocate_unique_sheet_ref(&preferred_in, &mut used_sheet_refs);
            connectors.push(PlacedConnector {
                node: OffPageConnector {
                    direction: ConnectorDirection::Inbound,
                    title: n.tag.clone(),
                    line_number: n.label.clone(),
                    sheet_ref,
                    pipe_class: PipeClass::MainProcess,
                    lane_hint: LaneHint::Main,
                },
                rect,
                anchor_point: (rect.max_x(), cy),
                display_title: n.tag.clone(),
                badge_rect: Rect::new(rect.max_x() - 92.0, rect.max_y() - 32.0, 70.0, 24.0),
            });
            node_pos.insert(n.id.clone(), (rect.max_x(), cy));
            node_out_port.insert(n.id.clone(), (rect.max_x(), cy));
            node_rect_map.insert(n.id.clone(), rect);
            placed_node_ids.insert(n.id.clone());
        }

        // Compute weighted X positions along [train_backbone_start_x .. backbone_end_x]
        // Automatically expand any backbone segment `(prev_id -> id)` carrying multiple branch taps
        // (PSV relief risers, crossovers, bypass splits) so NO branch ever drifts across a neighbor!
        let bypass_splits: HashSet<&str> = train
            .bypass_loops
            .iter()
            .map(|b| b.split_from.as_str())
            .collect();
        let crossover_anchors: HashSet<&str> = analysis
            .crossovers
            .iter()
            .flat_map(|c| [c.anchor_a.as_str(), c.anchor_b.as_str()])
            .collect();
        let relief_anchors: HashSet<&str> = analysis
            .relief_branches
            .iter()
            .filter_map(|rb| rb.anchor_edge.as_ref().map(|(u, _)| u.as_str()))
            .collect();

        let count = interior_nodes.len();
        let mut weights: Vec<f64> = Vec::with_capacity(count);
        for (i, id) in interior_nodes.iter().enumerate() {
            if i == 0 {
                weights.push(0.0);
                continue;
            }
            let prev_id = &interior_nodes[i - 1];
            let prev_sub = nodes_by_id.get(prev_id.as_str()).map(|n| n.subtype);
            let cur_sub = nodes_by_id.get(id.as_str()).map(|n| n.subtype);
            let mut w = 1.0;
            if prev_sub.map(|s| s.is_equipment()).unwrap_or(false)
                || cur_sub.map(|s| s.is_equipment()).unwrap_or(false)
            {
                w += 0.45;
            }
            if cur_sub == Some(NodeSubtype::Aov) && !train.bypass_loops.is_empty() {
                w += 0.75;
            }
            if prev_sub == Some(NodeSubtype::Aov) && !train.bypass_loops.is_empty() {
                w += 0.75;
            }
            if bypass_splits.contains(prev_id.as_str()) {
                w += 0.25;
            }
            let has_xover = crossover_anchors.contains(prev_id.as_str());
            let has_rel = relief_anchors.contains(prev_id.as_str());
            if has_xover {
                w += 0.55;
            }
            if has_rel {
                // Expand segment significantly when a relief tap (especially alongside a crossover) anchors here!
                w += if has_xover { 1.15 } else { 0.65 };
            }
            weights.push(w);
        }
        let total_w: f64 = weights.iter().sum::<f64>().max(1.0);
        let train_backbone_start_x = if !inlet_nodes.is_empty() {
            (train_zone_x + in_conn_w + 110.0).max(backbone_start_x)
        } else {
            backbone_start_x
        };
        let span_x = (backbone_end_x - train_backbone_start_x).max(300.0);
        let mut acc_w = 0.0;

        for (slot_idx, id) in interior_nodes.iter().enumerate() {
            acc_w += weights[slot_idx];
            let cx = if count <= 1 {
                (train_backbone_start_x + backbone_end_x) * 0.5
            } else {
                train_backbone_start_x + (acc_w / total_w) * span_x
            };
            let Some(n) = nodes_by_id.get(id.as_str()) else {
                continue;
            };
            place_inline_node(
                n,
                cx,
                spine_y,
                false,
                &mut equipment,
                &mut valves,
                &mut flow_elements,
                &mut node_pos,
                &mut node_in_port,
                &mut node_out_port,
                &mut node_relief_port,
                &mut node_rect_map,
            );
            placed_node_ids.insert(n.id.clone());
        }

        // Place direct backbone outbound connectors (when not fanning out via manifold)
        for (o_idx, out_id) in outlet_nodes.iter().enumerate() {
            let Some(n) = nodes_by_id.get(out_id.as_str()) else {
                continue;
            };
            let cy = spine_y + (o_idx as f64) * 90.0;
            let rect = Rect::new(out_conn_x, cy - 34.0, out_conn_w, 68.0);
            let preferred_out = if train_count > 1 {
                format!("OUT-{}", t_idx + 1)
            } else if outlet_nodes.len() > 1 {
                format!("OUT-{}", o_idx + 1)
            } else {
                "OUT-1".to_string()
            };
            let sheet_ref = allocate_unique_sheet_ref(&preferred_out, &mut used_sheet_refs);
            connectors.push(PlacedConnector {
                node: OffPageConnector {
                    direction: ConnectorDirection::Outbound,
                    title: n.tag.clone(),
                    line_number: n.label.clone(),
                    sheet_ref,
                    pipe_class: PipeClass::MainProcess,
                    lane_hint: LaneHint::Main,
                },
                rect,
                anchor_point: (rect.min_x(), cy),
                display_title: n.tag.clone(),
                badge_rect: Rect::new(rect.max_x() - 98.0, rect.max_y() - 32.0, 76.0, 24.0),
            });
            node_pos.insert(n.id.clone(), (rect.min_x(), cy));
            node_in_port.insert(n.id.clone(), (rect.min_x(), cy));
            node_rect_map.insert(n.id.clone(), rect);
            placed_node_ids.insert(n.id.clone());
        }
    }

    // 6. Place Parallel Bypass Loops (`K → HX → K` parallel to `AOV`, or manual valve bypass around a control valve station)
    let mut bypass_span_by_node: HashMap<String, (f64, f64, f64)> = HashMap::new(); // bypass_node_id -> (xs, xr, y_bypass)
    let mut vertical_bypass_valves: HashSet<String> = HashSet::new();
    for (t_idx, train) in analysis.trains.iter().enumerate() {
        let spine_y = train_y_lines[t_idx];
        let zr = train_zone_rects[t_idx];
        // Train 0 3-node HX bypass arches ABOVE spine; Train 1+ HX bypass dips BELOW spine (matches symmetric dual-train P&IDs!)
        let arch_up = t_idx == 0;
        let y_bypass_hx = if arch_up {
            (spine_y - 210.0).max(zr.min_y() + 185.0)
        } else {
            (spine_y + 210.0).min(zr.max_y() - 210.0)
        };
        // Compact valve-only bypasses (e.g. NC manual bypass around a control valve station) sit cleanly BELOW
        // the valve position chip (`spine_y + 93`) and clear of any bottom instrument faceplate strip (`zr.max_y() - DATA_BOX_H - 18`)!
        let y_bypass_compact = if train_count >= 2 && t_idx > 0 {
            let max_clear_y = zr.max_y() - DATA_BOX_H - 64.0;
            (spine_y + 124.0).min(max_clear_y).max(spine_y + 104.0)
        } else {
            (spine_y + 126.0).min(zr.max_y() - 56.0)
        };

        for bl in &train.bypass_loops {
            let split_x = node_out_port
                .get(&bl.split_from)
                .map(|p| p.0 + 38.0)
                .or_else(|| node_pos.get(&bl.split_from).map(|p| p.0 + 75.0))
                .unwrap_or(backbone_start_x + 400.0);
            let rejoin_x = node_in_port
                .get(&bl.rejoin_to)
                .map(|p| p.0 - 38.0)
                .or_else(|| node_pos.get(&bl.rejoin_to).map(|p| p.0 - 75.0))
                .unwrap_or(split_x + 280.0);
            let (xs, xr) = if rejoin_x - split_x >= 180.0 {
                (split_x, rejoin_x)
            } else {
                let mid = (split_x + rejoin_x) * 0.5;
                (mid - 115.0, mid + 115.0)
            };

            // Identify if classic 3-node bypass `[ValveIn, Equipment(HX), ValveOut]`:
            // place ValveIn & ValveOut vertically on the two risers and Equipment horizontally at the top/bottom center!
            let is_three_node_hx = bl.nodes.len() == 3
                && nodes_by_id
                    .get(bl.nodes[0].as_str())
                    .map(|n| n.subtype.is_valve())
                    .unwrap_or(false)
                && nodes_by_id
                    .get(bl.nodes[1].as_str())
                    .map(|n| n.subtype.is_equipment())
                    .unwrap_or(false)
                && nodes_by_id
                    .get(bl.nodes[2].as_str())
                    .map(|n| n.subtype.is_valve())
                    .unwrap_or(false);

            let y_bypass = if is_three_node_hx {
                y_bypass_hx
            } else {
                y_bypass_compact
            };
            for nid in &bl.nodes {
                bypass_span_by_node.insert(nid.clone(), (xs, xr, y_bypass));
            }

            if is_three_node_hx {
                let mid_y = (spine_y + y_bypass) * 0.5;
                let mid_x = (xs + xr) * 0.5;
                if let Some(v_in) = nodes_by_id.get(bl.nodes[0].as_str()) {
                    vertical_bypass_valves.insert(v_in.id.clone());
                    place_inline_node(
                        v_in,
                        xs,
                        mid_y,
                        true,
                        &mut equipment,
                        &mut valves,
                        &mut flow_elements,
                        &mut node_pos,
                        &mut node_in_port,
                        &mut node_out_port,
                        &mut node_relief_port,
                        &mut node_rect_map,
                    );
                    placed_node_ids.insert(v_in.id.clone());
                }
                if let Some(eq_n) = nodes_by_id.get(bl.nodes[1].as_str()) {
                    place_compact_equipment(
                        eq_n,
                        mid_x,
                        y_bypass,
                        144.0,
                        66.0,
                        &mut equipment,
                        &mut node_pos,
                        &mut node_in_port,
                        &mut node_out_port,
                        &mut node_relief_port,
                        &mut node_rect_map,
                    );
                    placed_node_ids.insert(eq_n.id.clone());
                }
                if let Some(v_out) = nodes_by_id.get(bl.nodes[2].as_str()) {
                    vertical_bypass_valves.insert(v_out.id.clone());
                    place_inline_node(
                        v_out,
                        xr,
                        mid_y,
                        true,
                        &mut equipment,
                        &mut valves,
                        &mut flow_elements,
                        &mut node_pos,
                        &mut node_in_port,
                        &mut node_out_port,
                        &mut node_relief_port,
                        &mut node_rect_map,
                    );
                    placed_node_ids.insert(v_out.id.clone());
                }
            } else {
                // Generic N-node bypass placed evenly along y_bypass (spanning cleanly from xs to xr)
                let bn = bl.nodes.len().max(1);
                for (bi, nid) in bl.nodes.iter().enumerate() {
                    let Some(n) = nodes_by_id.get(nid.as_str()) else {
                        continue;
                    };
                    let frac = (bi as f64 + 1.0) / (bn as f64 + 1.0);
                    let cx = xs + frac * (xr - xs);
                    place_inline_node(
                        n,
                        cx,
                        y_bypass,
                        false,
                        &mut equipment,
                        &mut valves,
                        &mut flow_elements,
                        &mut node_pos,
                        &mut node_in_port,
                        &mut node_out_port,
                        &mut node_relief_port,
                        &mut node_rect_map,
                    );
                    placed_node_ids.insert(n.id.clone());
                }
            }
        }
    }

    // 7. Place 1→N Outlet Manifolds FIRST so downstream sample returns know exact manifold header X!
    let mut manifold_header_x_by_train: HashMap<usize, f64> = HashMap::new();
    for (t_idx, train) in analysis.trains.iter().enumerate() {
        if train.outlet_branches.is_empty() {
            continue;
        }
        let spine_y = train_y_lines[t_idx];
        let zr = train_zone_rects[t_idx];
        let nb = train.outlet_branches.len();
        let branch_gap = if nb >= 3 {
            let max_fit = ((zr.h - 260.0).max(60.0)) / ((nb - 1) as f64);
            max_fit.clamp(60.0, 240.0)
        } else {
            190.0
        };
        let half_span = branch_gap * ((nb - 1) as f64) * 0.5;
        let center_y = safe_clamp(
            spine_y,
            zr.min_y() + 140.0 + half_span,
            zr.max_y() - 120.0 - half_span,
        );
        // Leave clean space downstream of last backbone valve for any downstream sample return tap
        let last_out_x = train
            .backbone_nodes
            .last()
            .and_then(|id| node_out_port.get(id).map(|p| p.0))
            .unwrap_or(backbone_end_x);
        let split_x = (last_out_x + 68.0)
            .max(backbone_end_x + 48.0)
            .min(out_conn_x - manifold_span + 24.0);
        manifold_header_x_by_train.insert(t_idx, split_x);

        for (b_idx, branch) in train.outlet_branches.iter().enumerate() {
            let by = center_y - half_span + (b_idx as f64) * branch_gap;
            let non_outlets: Vec<&String> = branch
                .nodes
                .iter()
                .filter(|id| {
                    nodes_by_id
                        .get(id.as_str())
                        .map(|n| n.subtype != NodeSubtype::ProcessOutlet)
                        .unwrap_or(false)
                })
                .collect();
            let bn = non_outlets.len();
            let start_bx = split_x + 88.0;
            let end_bx = out_conn_x - 85.0;
            for (bi, nid) in non_outlets.iter().enumerate() {
                let Some(n) = nodes_by_id.get(nid.as_str()) else {
                    continue;
                };
                let cx = if bn <= 1 {
                    (start_bx + end_bx) * 0.5
                } else {
                    start_bx + (bi as f64) * ((end_bx - start_bx) / ((bn - 1) as f64))
                };
                place_inline_node(
                    n,
                    cx,
                    by,
                    false,
                    &mut equipment,
                    &mut valves,
                    &mut flow_elements,
                    &mut node_pos,
                    &mut node_in_port,
                    &mut node_out_port,
                    &mut node_relief_port,
                    &mut node_rect_map,
                );
                placed_node_ids.insert(n.id.clone());
            }
            for nid in &branch.nodes {
                if let Some(n) = nodes_by_id.get(nid.as_str()) {
                    if n.subtype == NodeSubtype::ProcessOutlet {
                        let rect = Rect::new(out_conn_x, by - 32.0, out_conn_w, 64.0);
                        let preferred_ref = if train_count > 1 {
                            let letter = (b'A' + (b_idx as u8).min(25)) as char;
                            format!("OUT-{}{}", t_idx + 1, letter)
                        } else {
                            format!("OUT-{}", b_idx + 1)
                        };
                        let sheet_ref =
                            allocate_unique_sheet_ref(&preferred_ref, &mut used_sheet_refs);
                        connectors.push(PlacedConnector {
                            node: OffPageConnector {
                                direction: ConnectorDirection::Outbound,
                                title: n.tag.clone(),
                                line_number: n.label.clone(),
                                sheet_ref,
                                pipe_class: PipeClass::MainProcess,
                                lane_hint: LaneHint::Main,
                            },
                            rect,
                            anchor_point: (rect.min_x(), by),
                            display_title: n.tag.clone(),
                            badge_rect: Rect::new(
                                rect.max_x() - 106.0,
                                rect.max_y() - 30.0,
                                84.0,
                                22.0,
                            ),
                        });
                        node_pos.insert(n.id.clone(), (rect.min_x(), by));
                        node_in_port.insert(n.id.clone(), (rect.min_x(), by));
                        node_rect_map.insert(n.id.clone(), rect);
                        placed_node_ids.insert(n.id.clone());
                    }
                }
            }
        }
    }

    // 8. Place Sample / Analyzer Loops (`Solenoid3Way → ConductivityCell → downstream return`)
    // Preserves strict segment anchoring (e.g. returning DOWNSTREAM of a check valve when specified in IR).
    let mut sample_return_tap_by_node: HashMap<String, (f64, f64)> = HashMap::new();
    for (t_idx, train) in analysis.trains.iter().enumerate() {
        let spine_y = train_y_lines[t_idx];
        let y_sample = if t_idx == 0 {
            spine_y + 126.0
        } else {
            spine_y - 126.0
        };
        for sb in &train.sample_branches {
            let sx = node_pos.get(&sb.source_node).map(|p| p.0).unwrap_or(2400.0);
            let return_tap_x = if let Some(rj) = &sb.rejoin_node {
                if sb.rejoin_downstream {
                    let out_x = node_out_port
                        .get(rj)
                        .map(|p| p.0)
                        .or_else(|| node_pos.get(rj).map(|p| p.0 + 24.0))
                        .unwrap_or(sx + 210.0);
                    // Clamp strictly between rejoin_node's outlet and the downstream manifold split / next node!
                    let upper_x = sb
                        .return_anchor_edge
                        .as_ref()
                        .and_then(|(_, v)| node_in_port.get(v).map(|p| p.0 - 14.0))
                        .or_else(|| manifold_header_x_by_train.get(&t_idx).map(|&mx| mx - 18.0))
                        .unwrap_or(out_x + 44.0);
                    let tap_x =
                        ((out_x + upper_x) * 0.5).clamp(out_x + 14.0, upper_x.max(out_x + 14.0));
                    if let Some((u, v)) = &sb.return_anchor_edge {
                        branch_anchors.push(PlacedBranchAnchor {
                            branch_id: format!("sample-ret:{}:{rj}", sb.source_node),
                            kind: "sample_return".to_string(),
                            from_node: u.clone(),
                            to_node: v.clone(),
                            tap_x,
                            tap_y: spine_y,
                            order_index: 0,
                        });
                    }
                    tap_x
                } else {
                    node_in_port
                        .get(rj)
                        .map(|p| p.0 - 16.0)
                        .or_else(|| node_pos.get(rj).map(|p| p.0))
                        .unwrap_or(sx + 190.0)
                }
            } else {
                sx + 210.0
            };
            if let Some(last_cell) = sb.nodes.last() {
                sample_return_tap_by_node.insert(last_cell.clone(), (return_tap_x, spine_y));
            }
            let sn = sb.nodes.len().max(1);
            for (si, nid) in sb.nodes.iter().enumerate() {
                let Some(n) = nodes_by_id.get(nid.as_str()) else {
                    continue;
                };
                let cx =
                    sx + ((si as f64 + 1.0) / (sn as f64 + 1.0)) * (return_tap_x - sx).max(150.0);
                place_inline_node(
                    n,
                    cx,
                    y_sample,
                    false,
                    &mut equipment,
                    &mut valves,
                    &mut flow_elements,
                    &mut node_pos,
                    &mut node_in_port,
                    &mut node_out_port,
                    &mut node_relief_port,
                    &mut node_rect_map,
                );
                placed_node_ids.insert(n.id.clone());
            }
        }
    }

    // 9. Place Recycle Branches (for SingleTrainWithRecycle — topology-driven, not fixed template!)
    for rb in &analysis.recycle_branches {
        let split_x = node_pos
            .get(&rb.split_from)
            .map(|p| p.0 + 70.0)
            .unwrap_or(2200.0);
        let zr = train_zone_rects[0];
        let y_rec = (zr.min_y() + 260.0).min(train_y_lines[0] - 250.0);
        let non_outlets: Vec<&String> = rb
            .nodes
            .iter()
            .filter(|id| {
                nodes_by_id
                    .get(id.as_str())
                    .map(|n| n.subtype != NodeSubtype::ProcessOutlet)
                    .unwrap_or(false)
            })
            .collect();
        let rec_end_x = out_conn_x - 85.0;
        let rn = non_outlets.len();
        for (ri, nid) in non_outlets.iter().enumerate() {
            let Some(n) = nodes_by_id.get(nid.as_str()) else {
                continue;
            };
            let cx = if rn <= 1 {
                (split_x + rec_end_x) * 0.5
            } else {
                split_x + 90.0 + (ri as f64) * ((rec_end_x - split_x - 160.0) / ((rn - 1) as f64))
            };
            place_inline_node(
                n,
                cx,
                y_rec,
                false,
                &mut equipment,
                &mut valves,
                &mut flow_elements,
                &mut node_pos,
                &mut node_in_port,
                &mut node_out_port,
                &mut node_relief_port,
                &mut node_rect_map,
            );
            placed_node_ids.insert(n.id.clone());
        }
        // Place recycle outlet connector if present
        for nid in &rb.nodes {
            if let Some(n) = nodes_by_id.get(nid.as_str()) {
                if n.subtype == NodeSubtype::ProcessOutlet {
                    let rect = Rect::new(out_conn_x, y_rec - 34.0, out_conn_w, 68.0);
                    let sheet_ref = allocate_unique_sheet_ref("RECYC", &mut used_sheet_refs);
                    connectors.push(PlacedConnector {
                        node: OffPageConnector {
                            direction: ConnectorDirection::Outbound,
                            title: n.tag.clone(),
                            line_number: n.label.clone(),
                            sheet_ref,
                            pipe_class: PipeClass::MainProcess,
                            lane_hint: LaneHint::Recycle,
                        },
                        rect,
                        anchor_point: (rect.min_x(), y_rec),
                        display_title: n.tag.clone(),
                        badge_rect: Rect::new(
                            rect.max_x() - 104.0,
                            rect.max_y() - 32.0,
                            82.0,
                            24.0,
                        ),
                    });
                    node_pos.insert(n.id.clone(), (rect.min_x(), y_rec));
                    node_in_port.insert(n.id.clone(), (rect.min_x(), y_rec));
                    node_rect_map.insert(n.id.clone(), rect);
                    placed_node_ids.insert(n.id.clone());
                }
            }
        }
    }

    // 10. Place Vertical Crossovers (`LO`/`LC` between parallel trains) strictly inside their IR segment `(u -> v)`!
    // When a relief branch ALSO anchors on the same segment `(u -> v)`, place the crossover downstream
    // (`0.78` of the segment) so ALL relief risers fit strictly upstream without branch drift!
    let relief_anchor_sources: HashSet<&str> = analysis
        .relief_branches
        .iter()
        .filter_map(|rb| rb.anchor_edge.as_ref().map(|(u, _)| u.as_str()))
        .collect();
    let mut crossover_x_by_anchor: HashMap<String, f64> = HashMap::new();
    let mut crossover_valve_ids: HashSet<String> = HashSet::new();
    for (c_idx, xover) in analysis.crossovers.iter().enumerate() {
        let ya = train_y_lines
            .get(xover.train_a)
            .copied()
            .unwrap_or(train_y_lines[0]);
        let yb = train_y_lines
            .get(xover.train_b)
            .copied()
            .unwrap_or(*train_y_lines.last().unwrap_or(&ya));
        let seg_has_relief = relief_anchor_sources.contains(xover.anchor_a.as_str())
            || relief_anchor_sources.contains(xover.anchor_b.as_str());
        let frac = if seg_has_relief { 0.78 } else { 0.48 };

        let compute_seg_x = |anchor_edge: &Option<(String, String)>, fallback_id: &str| -> f64 {
            if let Some((u, v)) = anchor_edge {
                if let (Some(pu), Some(pv)) = (node_out_port.get(u), node_in_port.get(v)) {
                    let lo = pu.0 + 24.0;
                    let hi = (pv.0 - 24.0).max(lo);
                    return (lo + frac * (hi - lo)).clamp(lo, hi);
                }
            }
            node_out_port
                .get(fallback_id)
                .map(|p| p.0 + 44.0)
                .or_else(|| node_pos.get(fallback_id).map(|p| p.0 + 70.0))
                .unwrap_or(backbone_start_x + 200.0)
        };
        let xa = compute_seg_x(&xover.anchor_edge_a, &xover.anchor_a);
        let xb = compute_seg_x(&xover.anchor_edge_b, &xover.anchor_b);
        let cx = (xa + xb) * 0.5;
        let cy = (ya + yb) * 0.5;
        crossover_x_by_anchor.insert(xover.anchor_a.clone(), cx);
        crossover_x_by_anchor.insert(xover.anchor_b.clone(), cx);

        if let Some((u, v)) = &xover.anchor_edge_a {
            branch_anchors.push(PlacedBranchAnchor {
                branch_id: format!("xover-{c_idx}-a"),
                kind: "crossover".to_string(),
                from_node: u.clone(),
                to_node: v.clone(),
                tap_x: cx,
                tap_y: ya,
                order_index: if seg_has_relief { 1 } else { 0 },
            });
        }
        if let Some((u, v)) = &xover.anchor_edge_b {
            branch_anchors.push(PlacedBranchAnchor {
                branch_id: format!("xover-{c_idx}-b"),
                kind: "crossover".to_string(),
                from_node: u.clone(),
                to_node: v.clone(),
                tap_x: cx,
                tap_y: yb,
                order_index: if seg_has_relief { 1 } else { 0 },
            });
        }

        if let Some(vid) = &xover.valve_node {
            crossover_valve_ids.insert(vid.clone());
            if let Some(vn) = nodes_by_id.get(vid.as_str()) {
                place_inline_node(
                    vn,
                    cx,
                    cy,
                    true,
                    &mut equipment,
                    &mut valves,
                    &mut flow_elements,
                    &mut node_pos,
                    &mut node_in_port,
                    &mut node_out_port,
                    &mut node_relief_port,
                    &mut node_rect_map,
                );
                placed_node_ids.insert(vn.id.clone());
            }
        }
    }

    // 11. Place Relief Devices (`PSV`, `RuptureDisc`) strictly inside their IR anchor segment `(u -> v)`
    // and strictly UPSTREAM of any crossover sharing that segment (ZERO branch drift)!
    let mut relief_riser_x: HashMap<String, f64> = HashMap::new();
    let mut psv_placed_count = 0usize;
    for (r_idx, rb) in analysis.relief_branches.iter().enumerate() {
        let (src_x, src_y) = node_relief_port
            .get(&rb.source_node)
            .copied()
            .or_else(|| {
                node_out_port
                    .get(&rb.source_node)
                    .map(|p| (p.0 + 42.0, p.1))
            })
            .or_else(|| node_pos.get(&rb.source_node).copied())
            .unwrap_or((backbone_start_x + 300.0, train_y_lines[0]));
        let src_is_valve = nodes_by_id
            .get(rb.source_node.as_str())
            .map(|n| n.subtype.is_valve())
            .unwrap_or(false);
        let train_i = node_train_idx.get(&rb.source_node).copied().unwrap_or(0);

        let rx = if let Some((u, v)) = &rb.anchor_edge {
            let seg_lo = node_out_port
                .get(u)
                .map(|p| p.0 + if src_is_valve { 28.0 } else { 18.0 })
                .unwrap_or(src_x + 28.0);
            let seg_hi_raw = node_in_port
                .get(v)
                .map(|p| p.0 - 24.0)
                .unwrap_or(seg_lo + 160.0);
            // If a crossover also anchors on `(u -> v)`, cap relief riser strictly UPSTREAM of `xover_x - 36px`!
            let seg_hi = crossover_x_by_anchor
                .get(u)
                .map(|&xo_x| seg_hi_raw.min(xo_x - 36.0))
                .unwrap_or(seg_hi_raw)
                .max(seg_lo + 12.0);
            let frac = if train_i == 0 {
                0.22
            } else {
                (0.22 + (train_i as f64) * 0.44).min(0.82)
            };
            let candidate = (seg_lo + frac * (seg_hi - seg_lo)).clamp(seg_lo, seg_hi);
            branch_anchors.push(PlacedBranchAnchor {
                branch_id: format!("relief-{r_idx}:{}", rb.source_node),
                kind: "relief".to_string(),
                from_node: u.clone(),
                to_node: v.clone(),
                tap_x: candidate,
                tap_y: src_y,
                order_index: 0,
            });
            candidate
        } else {
            // Direct vessel/tank top relief nozzle (e.g. Rupture Disc on Tank A)
            src_x
        };
        relief_riser_x.insert(format!("rel-{r_idx}"), rx);

        let mut psv_in_branch = 0usize;
        let mut non_psv_in_branch = 0usize;
        for dev_id in &rb.devices {
            let Some(dn) = nodes_by_id.get(dev_id.as_str()) else {
                continue;
            };
            let is_psv = dn.subtype == NodeSubtype::Psv;
            let (dev_x, dy) = if is_psv {
                let dx = (rx + (psv_in_branch as f64) * 165.0).min(relief_out_x - 120.0);
                psv_in_branch += 1;
                (dx, y_relief)
            } else {
                // e.g. RuptureDisc sits cleanly on the vertical relief riser between source and relief header
                let base_dy = safe_clamp(
                    y_relief + (src_y - y_relief) * 0.36,
                    y_relief + 46.0,
                    src_y - 54.0,
                );
                let dy = (base_dy + (non_psv_in_branch as f64) * 76.0).min(src_y - 44.0);
                non_psv_in_branch += 1;
                (rx, dy)
            };
            let psv_right = if is_psv {
                let right = psv_placed_count % 2 == 1;
                psv_placed_count += 1;
                right
            } else {
                false
            };
            let pv =
                build_placed_valve_ex(&graph_node_to_valve_node(dn), dev_x, dy, psv_right, !is_psv);
            node_pos.insert(dn.id.clone(), (dev_x, dy));
            node_in_port.insert(dn.id.clone(), (dev_x, dy + 24.0));
            node_out_port.insert(
                dn.id.clone(),
                if is_psv {
                    (dev_x + 24.0, dy)
                } else {
                    (dev_x, dy - 24.0)
                },
            );
            node_rect_map.insert(dn.id.clone(), pv.body_rect);
            valves.push(pv);
            placed_node_ids.insert(dn.id.clone());
        }
    }

    // 12. Place Utility Sources (STRICTLY ISOLATED from process piping!)
    for (u_idx, util) in analysis.utilities.iter().enumerate() {
        let Some(un) = nodes_by_id.get(util.source_node.as_str()) else {
            continue;
        };
        let uy = if has_common_source {
            proc_bot - 95.0 - (u_idx as f64) * 86.0
        } else {
            proc_top + 90.0 + (u_idx as f64) * 86.0
        };
        let uw = (feed_col_w - 36.0).clamp(210.0, 290.0);
        let rect = Rect::new(OUTER_MARGIN + 18.0, uy - 30.0, uw, 60.0);
        let preferred_util = if analysis.utilities.len() > 1 {
            format!("UTIL-{}", u_idx + 1)
        } else {
            "UTIL".to_string()
        };
        let sheet_ref = allocate_unique_sheet_ref(&preferred_util, &mut used_sheet_refs);
        connectors.push(PlacedConnector {
            node: OffPageConnector {
                direction: ConnectorDirection::Inbound,
                title: un.tag.clone(),
                line_number: util.line_number.clone(),
                sheet_ref,
                pipe_class: PipeClass::Utility,
                lane_hint: LaneHint::Recycle,
            },
            rect,
            anchor_point: (rect.max_x(), uy),
            display_title: un.tag.clone(),
            badge_rect: Rect::new(rect.max_x() - 92.0, rect.max_y() - 28.0, 70.0, 22.0),
        });
        node_pos.insert(un.id.clone(), (rect.max_x(), uy));
        node_out_port.insert(un.id.clone(), (rect.max_x(), uy));
        node_rect_map.insert(un.id.clone(), rect);
        placed_node_ids.insert(un.id.clone());
    }

    // 13. Place Instrument Faceplates (`FC`, `TI`, `AI`, etc.) grouped per train in dedicated non-overlapping strips!
    let mut inst_rect_by_id: HashMap<String, Rect> = HashMap::new();
    for (t_idx, train) in analysis.trains.iter().enumerate() {
        if train.instruments.is_empty() {
            continue;
        }
        let zr = train_zone_rects[t_idx];
        // Sort instruments by the average X coordinate of their connected process/valve targets so signals stay short and uncrossed!
        let mut sorted_insts: Vec<(f64, &String)> = train
            .instruments
            .iter()
            .map(|iid| {
                let target_xs: Vec<f64> = graph
                    .edges
                    .iter()
                    .filter(|e| e.domain == EdgeDomain::ControlSignal)
                    .filter_map(|e| {
                        if &e.from_node == iid {
                            node_pos.get(&e.to_node).map(|p| p.0)
                        } else if &e.to_node == iid {
                            node_pos.get(&e.from_node).map(|p| p.0)
                        } else {
                            None
                        }
                    })
                    .collect();
                let avg_x = if target_xs.is_empty() {
                    backbone_start_x + 200.0
                } else {
                    target_xs.iter().sum::<f64>() / (target_xs.len() as f64)
                };
                (avg_x, iid)
            })
            .collect();
        sorted_insts.sort_by(|a, b| a.0.total_cmp(&b.0));

        // Multi-row aware left-to-right sweep avoiding previous faceplates AND vertical relief risers!
        // Automatically wraps overflow instruments to a second row (or compact size) instead of piling onto min_ix.
        let min_ix = zr.min_x() + 26.0;
        let max_right = out_conn_x - 24.0;
        let avail_row_w = (max_right - min_ix).max(DATA_BOX_W);
        let max_per_row = (((avail_row_w + 24.0) / (DATA_BOX_W + 24.0)).floor() as usize).max(1);
        let (box_w, box_h, gap_x) = if sorted_insts.len() <= max_per_row {
            (DATA_BOX_W, DATA_BOX_H, 24.0)
        } else if sorted_insts.len() <= max_per_row * 2 {
            (188.0, 96.0, 14.0)
        } else {
            (156.0, 78.0, 10.0)
        };
        let max_ix = (max_right - box_w).max(min_ix);
        let is_bottom_strip = train_count >= 2 && t_idx > 0;
        let base_y = if is_bottom_strip {
            zr.max_y() - box_h - 18.0
        } else {
            zr.min_y() + 48.0
        };
        let row_dir = if is_bottom_strip { -1.0 } else { 1.0 };

        let mut placements: Vec<(f64, f64)> = Vec::with_capacity(sorted_insts.len());
        let mut cur_row = 0usize;
        let mut prev_right = min_ix - gap_x;
        let single_row_fits = sorted_insts.len() <= max_per_row;
        for (ideal_x, _) in &sorted_insts {
            let mut x = if single_row_fits {
                (ideal_x - box_w * 0.5).clamp(min_ix, max_ix)
            } else {
                prev_right + gap_x
            };
            x = x.max(prev_right + gap_x);
            // On Train 0 (top strip), shift clear of any vertical relief riser crossing the strip
            if t_idx == 0 {
                for &rx in relief_riser_x.values() {
                    if rx >= x - 18.0 && rx <= x + box_w + 18.0 {
                        let try_left = rx - box_w - 22.0;
                        let try_right = rx + 22.0;
                        if try_left >= prev_right + gap_x && try_left >= min_ix {
                            x = try_left;
                        } else {
                            x = try_right;
                        }
                    }
                }
            }
            if x > max_ix {
                if single_row_fits {
                    // Right-to-left back-shift handled below when single row fits
                } else {
                    cur_row += 1;
                    x = min_ix;
                }
            }
            let y = (base_y + row_dir * (cur_row as f64) * (box_h + 12.0)).clamp(
                zr.min_y() + 44.0,
                (zr.max_y() - box_h - 12.0).max(zr.min_y() + 44.0),
            );
            placements.push((x, y));
            prev_right = x + box_w;
        }
        // Right-to-left back-shift only when everything sits on row 0 and rightmost slightly exceeded max_ix
        if cur_row == 0 {
            if let Some(&(last_x, _)) = placements.last() {
                if last_x > max_ix {
                    let mut cur_max = max_ix;
                    for (x, _) in placements.iter_mut().rev() {
                        if *x > cur_max {
                            *x = cur_max.max(min_ix);
                        }
                        cur_max = (*x - box_w - gap_x).max(min_ix);
                    }
                }
            }
        }
        for ((_, iid), (x, y)) in sorted_insts.into_iter().zip(placements) {
            let Some(in_node) = nodes_by_id.get(iid.as_str()) else {
                continue;
            };
            let rect = if in_node.is_local_gauge {
                let tag_w =
                    (estimate_text_width(&in_node.tag, 14.0, true) + 12.0).clamp(56.0, box_w);
                Rect::new(x, y, tag_w, 82.0_f64.min(box_h))
            } else {
                Rect::new(x, y, box_w, box_h)
            };
            inst_rect_by_id.insert(in_node.id.clone(), rect);
            node_pos.insert(in_node.id.clone(), (rect.cx(), rect.cy()));
            node_rect_map.insert(in_node.id.clone(), rect);
            let eff_safety = in_node.effective_safety();
            instruments.push(PlacedInstrument {
                node: InstrumentNode {
                    tag: in_node.tag.clone(),
                    transmitter_tag: in_node.transmitter_tag.clone(),
                    unit: in_node.unit.clone(),
                    alarms: in_node.alarms.clone(),
                    alarm_limits: in_node.alarm_limits.clone(),
                    is_psd: eff_safety.is_confirmed_shutdown(),
                    safety: Some(eff_safety),
                    is_local_gauge: in_node.is_local_gauge,
                    detail_note: in_node.detail_note.clone(),
                    linked_to: None,
                    attached_to: AttachmentRef::AuxZone {
                        zone: if t_idx == 0 {
                            ZoneHint::MainProcess
                        } else {
                            ZoneHint::DischargeDrains
                        },
                    },
                    controls_valve: None,
                },
                rect,
                tap_points: Vec::new(),
                zone_bounds: (zr.min_x() + 22.0, out_conn_x - 20.0),
            });
            placed_node_ids.insert(in_node.id.clone());
        }
    }

    // 13b. Safety-net placement for any instrument in graph.nodes that wasn't assigned to a train
    let unplaced_insts: Vec<&GraphNode> = graph
        .nodes
        .iter()
        .filter(|n| n.subtype.is_instrument() && !placed_node_ids.contains(&n.id))
        .collect();
    if !unplaced_insts.is_empty() {
        let fallback_zr = train_zone_rects.first().copied().unwrap_or_else(|| {
            Rect::new(train_zone_x, proc_top, train_zone_w, proc_bot - proc_top)
        });
        let mut fx = fallback_zr.min_x() + 26.0;
        let fy = (fallback_zr.max_y() - 92.0).max(fallback_zr.min_y() + 48.0);
        for in_node in unplaced_insts {
            let rect = Rect::new(fx.min(out_conn_x - 190.0), fy, 180.0, 82.0);
            fx += 192.0;
            inst_rect_by_id.insert(in_node.id.clone(), rect);
            node_pos.insert(in_node.id.clone(), (rect.cx(), rect.cy()));
            node_rect_map.insert(in_node.id.clone(), rect);
            let eff_safety = in_node.effective_safety();
            instruments.push(PlacedInstrument {
                node: InstrumentNode {
                    tag: in_node.tag.clone(),
                    transmitter_tag: in_node.transmitter_tag.clone(),
                    unit: in_node.unit.clone(),
                    alarms: in_node.alarms.clone(),
                    alarm_limits: in_node.alarm_limits.clone(),
                    is_psd: eff_safety.is_confirmed_shutdown(),
                    safety: Some(eff_safety),
                    is_local_gauge: in_node.is_local_gauge,
                    detail_note: in_node.detail_note.clone(),
                    linked_to: None,
                    attached_to: AttachmentRef::AuxZone {
                        zone: ZoneHint::MainProcess,
                    },
                    controls_valve: None,
                },
                rect,
                tap_points: Vec::new(),
                zone_bounds: (fallback_zr.min_x() + 22.0, out_conn_x - 20.0),
            });
            placed_node_ids.insert(in_node.id.clone());
        }
    }

    // 14. Route ALL Typed Graph Edges with Strict Domain Separation!
    let mut pipe_counter = 0usize;
    let mut junction_dots: Vec<(f64, f64)> = Vec::new();

    // 14a. ProcessPipe edges (backbone, common-source splits, crossovers, bypass loops, manifolds, recycle)
    for edge in &graph.edges {
        if edge.domain != EdgeDomain::ProcessPipe {
            continue;
        }
        let Some(from_n) = nodes_by_id.get(edge.from_node.as_str()) else {
            continue;
        };
        let Some(_to_n) = nodes_by_id.get(edge.to_node.as_str()) else {
            continue;
        };

        let p0 = node_out_port
            .get(&edge.from_node)
            .copied()
            .or_else(|| node_pos.get(&edge.from_node).copied());
        let p1 = node_in_port
            .get(&edge.to_node)
            .copied()
            .or_else(|| node_pos.get(&edge.to_node).copied());
        let (Some((x0, y0)), Some((x1, y1))) = (p0, p1) else {
            continue;
        };

        let pts = if edge.is_crossover {
            // Single crisp vertical crossover line strictly centered on the crossover valve X!
            if crossover_valve_ids.contains(&edge.to_node) {
                let vx = node_pos.get(&edge.to_node).map(|p| p.0).unwrap_or(x1);
                let src_y = node_pos.get(&edge.from_node).map(|p| p.1).unwrap_or(y0);
                junction_dots.push((vx, src_y));
                vec![(vx, src_y), (vx, y1)]
            } else if crossover_valve_ids.contains(&edge.from_node) {
                let vx = node_pos.get(&edge.from_node).map(|p| p.0).unwrap_or(x0);
                let dst_y = node_pos.get(&edge.to_node).map(|p| p.1).unwrap_or(y1);
                junction_dots.push((vx, dst_y));
                vec![(vx, y0), (vx, dst_y)]
            } else {
                let mid_x = (x0 + x1) * 0.5;
                junction_dots.push((mid_x, y0));
                junction_dots.push((mid_x, y1));
                vec![(mid_x, y0), (mid_x, y1)]
            }
        } else if edge.is_bypass {
            // Bypass loop segment: connect cleanly via vertical risers at xs / xr without cutting through HX or control valve!
            let t_idx = node_train_idx
                .get(&edge.from_node)
                .or_else(|| node_train_idx.get(&edge.to_node))
                .copied()
                .unwrap_or(0);
            let spine_y = train_y_lines[t_idx];
            if (y0 - spine_y).abs() < 8.0 && (y1 - spine_y).abs() > 20.0 {
                if vertical_bypass_valves.contains(&edge.to_node) {
                    // Splitting off main spine into vertical bypass riser valve (3-node HX bypass)
                    let v_edge_y = if y1 < spine_y {
                        node_pos
                            .get(&edge.to_node)
                            .map(|p| p.1 + 24.0)
                            .unwrap_or(y1)
                    } else {
                        node_pos
                            .get(&edge.to_node)
                            .map(|p| p.1 - 24.0)
                            .unwrap_or(y1)
                    };
                    junction_dots.push((x1, spine_y));
                    vec![(x1, spine_y), (x1, v_edge_y)]
                } else {
                    // Splitting off main spine at xs, stepping down/up to y_bypass, then horizontally into horizontal bypass node
                    let xs = bypass_span_by_node
                        .get(&edge.to_node)
                        .map(|s| s.0)
                        .unwrap_or(x0 + 36.0);
                    junction_dots.push((xs, spine_y));
                    route_manhattan(&[(xs, spine_y), (xs, y1), (x1, y1)])
                }
            } else if (y1 - spine_y).abs() < 8.0 && (y0 - spine_y).abs() > 20.0 {
                if vertical_bypass_valves.contains(&edge.from_node) {
                    // Rejoining main spine from vertical bypass riser valve (3-node HX bypass)
                    let v_edge_y = if y0 < spine_y {
                        node_pos
                            .get(&edge.from_node)
                            .map(|p| p.1 + 24.0)
                            .unwrap_or(y0)
                    } else {
                        node_pos
                            .get(&edge.from_node)
                            .map(|p| p.1 - 24.0)
                            .unwrap_or(y0)
                    };
                    junction_dots.push((x0, spine_y));
                    vec![(x0, v_edge_y), (x0, spine_y)]
                } else {
                    // Leaving horizontal bypass node out to xr, then stepping back up/down to rejoin main spine cleanly
                    let xr = bypass_span_by_node
                        .get(&edge.from_node)
                        .map(|s| s.1)
                        .unwrap_or(x1 - 36.0);
                    junction_dots.push((xr, spine_y));
                    route_manhattan(&[(x0, y0), (xr, y0), (xr, spine_y)])
                }
            } else if from_n.subtype.is_equipment() {
                // Leaving HX right nozzle horizontally to vertical return riser, then down/up to return valve
                let vx = node_pos.get(&edge.to_node).map(|p| p.0).unwrap_or(x1);
                let vy = if y0 < y1 {
                    node_pos
                        .get(&edge.to_node)
                        .map(|p| p.1 - 24.0)
                        .unwrap_or(y1)
                } else {
                    node_pos
                        .get(&edge.to_node)
                        .map(|p| p.1 + 24.0)
                        .unwrap_or(y1)
                };
                vec![(x0, y0), (vx, y0), (vx, vy)]
            } else if vertical_bypass_valves.contains(&edge.from_node) {
                // Rising/dropping from vertical inlet valve to HX centerline y1, then horizontally into HX left nozzle
                let vx = node_pos.get(&edge.from_node).map(|p| p.0).unwrap_or(x0);
                let vy = if y1 < y0 {
                    node_pos
                        .get(&edge.from_node)
                        .map(|p| p.1 - 24.0)
                        .unwrap_or(y0)
                } else {
                    node_pos
                        .get(&edge.from_node)
                        .map(|p| p.1 + 24.0)
                        .unwrap_or(y0)
                };
                vec![(vx, vy), (vx, y1), (x1, y1)]
            } else {
                // Direct horizontal segment between consecutive nodes on a multi-node horizontal bypass
                vec![(x0, y0), (x1, y1)]
            }
        } else if analysis
            .common_source_inlets
            .iter()
            .any(|(in_id, src_id)| in_id == &edge.from_node && src_id == &edge.to_node)
        {
            // Vertical feed line from common-source inlet connector straight down into top of storage tank
            vec![(x1, y0), (x1, y1)]
        } else if analysis.common_sources.iter().any(|s| s == &edge.from_node) {
            // Common tank feeding multiple parallel trains: step out cleanly then branch vertically to each train spine
            let bus_x = (x0 + 52.0).min(x1 - 45.0);
            junction_dots.push((bus_x, y0));
            route_manhattan(&[(x0, y0), (bus_x, y0), (bus_x, y1), (x1, y1)])
        } else if (y0 - y1).abs() > 16.0 {
            // Manifold fan-out or recycle split: vertical bar at split_x with real T-junction dot
            let t_idx = node_train_idx.get(&edge.from_node).copied().unwrap_or(0);
            let lo_x = x0.min(x1) + 28.0;
            let hi_x = (x0.max(x1) - 28.0).max(lo_x);
            let split_x = manifold_header_x_by_train
                .get(&t_idx)
                .copied()
                .unwrap_or((x0 + x1) * 0.5)
                .clamp(lo_x, hi_x);
            junction_dots.push((split_x, y0));
            route_manhattan(&[(x0, y0), (split_x, y0), (split_x, y1), (x1, y1)])
        } else {
            // Direct inline horizontal segment on the same train spine
            vec![(x0, y0), (x1, y1)]
        };

        // Add hydraulic section label only on clean long horizontal segments (never duplicated, never wrong section!)
        let seg_len = if pts.len() >= 2 {
            (pts[pts.len() - 1].0 - pts[0].0).abs()
        } else {
            0.0
        };
        let label = if !edge.line_number.trim().is_empty()
            && !edge.is_crossover
            && !edge.is_bypass
            && seg_len >= 135.0
            && (y0 - y1).abs() < 8.0
        {
            let lx = (x0 + x1) * 0.5;
            let ly = y0 - 20.0;
            Some(FloatingLabel {
                id: format!("pipe-lbl-{}", edge.id),
                text: edge.line_number.clone(),
                x: lx,
                y: ly,
                font_size: 13.5,
                anchor: "middle".to_string(),
                rect: text_rect(lx, ly, &edge.line_number, 13.5, true, "middle"),
                candidates: vec![(lx, ly), (lx, y0 + 28.0)],
            })
        } else {
            None
        };

        let chevrons = if seg_len >= 90.0 && (y0 - y1).abs() < 8.0 {
            let angle = if x1 < x0 { 180.0 } else { 0.0 };
            vec![((x0 + x1) * 0.5, y0, angle)]
        } else {
            Vec::new()
        };

        pipe_counter += 1;
        pipes.push(PlacedPipe {
            id: if edge.id.is_empty() {
                format!("pipe-proc-{pipe_counter}")
            } else {
                edge.id.clone()
            },
            line_number: edge.line_number.clone(),
            class: PipeClass::MainProcess,
            lane: LaneHint::Main,
            points: pts,
            chevrons,
            label,
        });
    }

    // 14b. SampleLine edges (e.g. Solenoid3Way → ConductivityCell → downstream return after check valve)
    for edge in &graph.edges {
        if edge.domain != EdgeDomain::SampleLine {
            continue;
        }
        let (Some(&(x0, y0)), Some(&(x1, y1))) =
            (node_pos.get(&edge.from_node), node_pos.get(&edge.to_node))
        else {
            continue;
        };
        let pts = if let Some(&(tap_x, tap_y)) = sample_return_tap_by_node.get(&edge.from_node) {
            // Returning from ConductivityCell to exact downstream tap point (e.g. after CheckValve)
            junction_dots.push((tap_x, tap_y));
            route_manhattan(&[(x0 + 36.0, y0), (tap_x, y0), (tap_x, tap_y)])
        } else if (y1 - y0).abs() > 16.0 {
            if y1 > y0 {
                route_manhattan(&[(x0, y0 + 20.0), (x0, y1), (x1 - 36.0, y1)])
            } else {
                route_manhattan(&[(x0, y0 - 20.0), (x0, y1), (x1 - 36.0, y1)])
            }
        } else {
            vec![(x0 + 36.0, y0), (x1 - 36.0, y1)]
        };
        pipes.push(PlacedPipe {
            id: edge.id.clone(),
            line_number: edge.line_number.clone(),
            class: PipeClass::Sample,
            lane: LaneHint::Main,
            points: pts,
            chevrons: Vec::new(),
            label: None,
        });
    }

    // 14c. ReliefLine edges (anchored at REAL hydraulic origin → PSV/RuptureDisc → ReliefHeader!)
    if has_relief {
        let header_target_x = analysis
            .relief_headers
            .first()
            .and_then(|id| node_in_port.get(id).map(|p| p.0))
            .unwrap_or(relief_out_x);
        let min_relief_x = (0..analysis.relief_branches.len())
            .filter_map(|r_idx| relief_riser_x.get(&format!("rel-{r_idx}")).copied())
            .fold(header_target_x, f64::min);

        for (r_idx, rb) in analysis.relief_branches.iter().enumerate() {
            let rx = relief_riser_x
                .get(&format!("rel-{r_idx}"))
                .copied()
                .unwrap_or(backbone_start_x + 300.0);
            let src_y = node_relief_port
                .get(&rb.source_node)
                .or_else(|| node_pos.get(&rb.source_node))
                .map(|p| p.1)
                .unwrap_or(train_y_lines[0]);
            junction_dots.push((rx, src_y));
            if rx > min_relief_x + 4.0 {
                junction_dots.push((rx, y_relief));
            }

            // Vertical riser from hydraulic origin up to PSV/ReliefHeader
            let top_y = rb
                .devices
                .last()
                .and_then(|d| node_pos.get(d).map(|p| p.1))
                .unwrap_or(y_relief);
            pipes.push(PlacedPipe {
                id: format!("pipe-relief-riser-{r_idx}"),
                line_number: String::new(),
                class: PipeClass::AuxReliefLube,
                lane: LaneHint::Flare,
                points: vec![(rx, src_y), (rx, top_y)],
                chevrons: vec![(rx, (src_y + top_y) * 0.5, -90.0)],
                label: None,
            });
            // Multi-PSV ReliefBranch: add inlet sub-header from primary riser rx to each secondary PSV
            let secondary_psv_xs: Vec<f64> = rb
                .devices
                .iter()
                .filter_map(|dev_id| {
                    let dn = nodes_by_id.get(dev_id.as_str())?;
                    if dn.subtype != NodeSubtype::Psv {
                        return None;
                    }
                    let &(dx, _) = node_pos.get(dev_id)?;
                    ((dx - rx).abs() > 6.0).then_some(dx)
                })
                .collect();
            if !secondary_psv_xs.is_empty() {
                let sub_y = safe_clamp(y_relief + 64.0, y_relief + 36.0, src_y - 24.0);
                let max_psv_x = secondary_psv_xs.iter().copied().fold(rx, f64::max);
                junction_dots.push((rx, sub_y));
                pipes.push(PlacedPipe {
                    id: format!("pipe-relief-subhdr-{r_idx}"),
                    line_number: String::new(),
                    class: PipeClass::AuxReliefLube,
                    lane: LaneHint::Flare,
                    points: vec![(rx, sub_y), (max_psv_x, sub_y)],
                    chevrons: Vec::new(),
                    label: None,
                });
                for (si, &psv_x) in secondary_psv_xs.iter().enumerate() {
                    if si + 1 < secondary_psv_xs.len() {
                        junction_dots.push((psv_x, sub_y));
                    }
                    junction_dots.push((psv_x, y_relief));
                    pipes.push(PlacedPipe {
                        id: format!("pipe-relief-subriser-{r_idx}-{si}"),
                        line_number: String::new(),
                        class: PipeClass::AuxReliefLube,
                        lane: LaneHint::Flare,
                        points: vec![(psv_x, sub_y), (psv_x, y_relief)],
                        chevrons: vec![(psv_x, (sub_y + y_relief) * 0.5, -90.0)],
                        label: None,
                    });
                }
            }
            if (top_y - y_relief).abs() > 6.0 {
                pipes.push(PlacedPipe {
                    id: format!("pipe-relief-top-{r_idx}"),
                    line_number: String::new(),
                    class: PipeClass::AuxReliefLube,
                    lane: LaneHint::Flare,
                    points: vec![(rx, top_y - 20.0), (rx, y_relief)],
                    chevrons: Vec::new(),
                    label: None,
                });
                junction_dots.push((rx, y_relief));
            }
        }

        // Single continuous horizontal Relief Header running from leftmost relief branch into ReliefHeader connector
        if min_relief_x < header_target_x - 20.0 {
            let lx = (min_relief_x + header_target_x) * 0.5;
            pipes.push(PlacedPipe {
                id: "pipe-relief-header".to_string(),
                line_number: "RELIEF HEADER".to_string(),
                class: PipeClass::AuxReliefLube,
                lane: LaneHint::Flare,
                points: vec![(min_relief_x, y_relief), (header_target_x, y_relief)],
                chevrons: vec![(header_target_x - 140.0, y_relief, 0.0)],
                label: Some(FloatingLabel {
                    id: "pipe-lbl-relief-hdr".to_string(),
                    text: "RELIEF HEADER".to_string(),
                    x: lx,
                    y: y_relief - 18.0,
                    font_size: 13.5,
                    anchor: "middle".to_string(),
                    rect: text_rect(lx, y_relief - 18.0, "RELIEF HEADER", 13.5, true, "middle"),
                    candidates: vec![(lx, y_relief - 18.0)],
                }),
            });
        }
    }

    // 14d. UtilityLine edges (STRICTLY isolated from ProcessPipe and logical faceplates —
    // routed EXCLUSIVELY to physical pneumatic/utility consumers via >= 16px cleared gutters!)
    for (u_idx, util) in analysis.utilities.iter().enumerate() {
        let Some(&(ux, uy)) = node_out_port.get(&util.source_node) else {
            continue;
        };
        // Center vertically in the 34px feed-to-train gutter (>= 17px clearance from both zone borders!)
        let bus_x = if feed_col_w > 0.0 {
            train_zone_x - (feed_col_gap * 0.5)
        } else {
            ux + ROUTE_CLEARANCE_PX
        };
        for (ti, tgt_id) in util.target_nodes.iter().enumerate() {
            // Physical-vs-logical separation: NEVER route UtilityLine to a logical DCS faceplate
            let is_physical = nodes_by_id
                .get(tgt_id.as_str())
                .map(|n| n.subtype.is_physical_utility_consumer())
                .unwrap_or(false);
            if !is_physical || inst_rect_by_id.contains_key(tgt_id) {
                continue;
            }
            let Some(&(tx, ty)) = node_pos.get(tgt_id) else {
                continue;
            };
            let target_train = node_train_idx.get(tgt_id).copied().unwrap_or(0);
            // Use the dedicated 36px inter-train gutter (>= 18px clear of BOTH train borders and zone headers!)
            let corr_y = if train_count >= 2 {
                if target_train == 0 {
                    train_zone_rects[0].max_y() + (train_gutter * 0.5)
                } else {
                    train_zone_rects[target_train].min_y() - (train_gutter * 0.5)
                }
            } else {
                (proc_bot - ROUTE_CLEARANCE_PX).max(ty + 96.0)
            };
            // Enter the pneumatic actuator / I/P converter dome from the left side clear of valve body and chip
            let tap_x = tx - 56.0 - ((ti % 3) as f64) * 10.0;
            let dome_y = ty - 48.0;
            let pts = route_manhattan(&[
                (ux, uy),
                (bus_x, uy),
                (bus_x, corr_y),
                (tap_x, corr_y),
                (tap_x, dome_y),
                (tx - 24.0, dome_y),
            ]);
            pipes.push(PlacedPipe {
                id: format!("pipe-util-{u_idx}-{ti}"),
                line_number: util.line_number.clone(),
                class: PipeClass::Utility,
                lane: LaneHint::Recycle,
                points: pts,
                chevrons: Vec::new(),
                label: None,
            });
        }
    }

    // 14e. ControlSignal edges (short clean dashed lines between faceplates and their real sensors/valves!)
    for (s_idx, edge) in graph
        .edges
        .iter()
        .filter(|e| e.domain == EdgeDomain::ControlSignal)
        .enumerate()
    {
        let from_inst = inst_rect_by_id.get(&edge.from_node).copied();
        let to_inst = inst_rect_by_id.get(&edge.to_node).copied();
        let (Some(&(fx, fy)), Some(&(tx, ty))) =
            (node_pos.get(&edge.from_node), node_pos.get(&edge.to_node))
        else {
            continue;
        };
        let to_node_opt = nodes_by_id.get(edge.to_node.as_str()).copied();
        let from_node_opt = nodes_by_id.get(edge.from_node.as_str()).copied();
        let to_tag = to_node_opt
            .map(|n| n.tag.clone())
            .unwrap_or_else(|| edge.to_node.clone());
        let from_tag = from_node_opt
            .map(|n| n.tag.clone())
            .unwrap_or_else(|| edge.from_node.clone());
        let from_sk = from_node_opt
            .map(|n| n.effective_safety().signal_safety_kind())
            .unwrap_or(SignalSafetyKind::Normal);
        let to_sk = to_node_opt
            .map(|n| n.effective_safety().signal_safety_kind())
            .unwrap_or(SignalSafetyKind::Normal);
        let sig_safety_kind = from_sk.merge(to_sk);
        let sig_is_shutdown = sig_safety_kind.is_shutdown();

        // Special physical rule: HeatExchanger -> TempInstrument anchors on INLET/OUTLET nozzle pipes (TE),
        // NEVER in the middle of the exchanger shell!
        if let (Some(fn_n), Some(ir)) = (from_node_opt, to_inst) {
            if fn_n.subtype == NodeSubtype::HeatExchanger {
                if let Some(eq_r) = node_rect_map.get(&edge.from_node).copied() {
                    let inst_above = ir.max_y() < eq_r.cy();
                    let ir_edge_y = if inst_above { ir.max_y() } else { ir.min_y() };
                    let port_lo = edge.from_port.to_ascii_lowercase();
                    let tx_up = to_node_opt
                        .and_then(|n| n.transmitter_tag.as_deref())
                        .unwrap_or("")
                        .to_ascii_uppercase();
                    let is_dual_te = !port_lo.contains("inlet")
                        && !port_lo.contains("outlet")
                        && (tx_up.contains("TE/TE")
                            || tx_up.contains("2XTE")
                            || tx_up.contains("IN/OUT"));
                    let corr_y = if inst_above {
                        ir.max_y() + ROUTE_CLEARANCE_PX + 2.0
                    } else {
                        ir.min_y() - ROUTE_CLEARANCE_PX - 2.0
                    };
                    let in_tap = (eq_r.min_x() - 20.0, eq_r.cy());
                    let out_tap = (eq_r.max_x() + 20.0, eq_r.cy());

                    if is_dual_te {
                        let pts_in = route_manhattan(&[
                            in_tap,
                            (in_tap.0, corr_y),
                            (ir.min_x() + 44.0, corr_y),
                            (ir.min_x() + 44.0, ir_edge_y),
                        ]);
                        let pts_out = route_manhattan(&[
                            out_tap,
                            (out_tap.0, corr_y),
                            (ir.max_x() - 44.0, corr_y),
                            (ir.max_x() - 44.0, ir_edge_y),
                        ]);
                        signals.push(RoutedSignal {
                            from_tag: format!("{from_tag}:IN"),
                            to_tag: to_tag.clone(),
                            is_psd: sig_is_shutdown,
                            safety_kind: sig_safety_kind,
                            points: pts_in,
                        });
                        signals.push(RoutedSignal {
                            from_tag: format!("{from_tag}:OUT"),
                            to_tag,
                            is_psd: sig_is_shutdown,
                            safety_kind: sig_safety_kind,
                            points: pts_out,
                        });
                        continue;
                    } else {
                        let tap = if port_lo.contains("inlet") {
                            in_tap
                        } else {
                            out_tap
                        };
                        let pts = route_manhattan(&[
                            tap,
                            (tap.0, corr_y),
                            (ir.cx(), corr_y),
                            (ir.cx(), ir_edge_y),
                        ]);
                        signals.push(RoutedSignal {
                            from_tag,
                            to_tag,
                            is_psd: sig_is_shutdown,
                            safety_kind: sig_safety_kind,
                            points: pts,
                        });
                        continue;
                    }
                }
            }
        }

        let pts = if let (Some(ir_from), Some(ir_to)) = (from_inst, to_inst) {
            // Instrument-to-instrument signal (e.g. cascade REMOTE SETPOINT or RATIO SETPOINT)
            if (ir_from.cy() - ir_to.cy()).abs() < 40.0 {
                // Same horizontal faceplate strip: check if any other faceplate lies between them
                let lo_x = ir_from.max_x().min(ir_to.max_x());
                let hi_x = ir_from.min_x().max(ir_to.min_x());
                let blocked_inst = instruments.iter().any(|other| {
                    (other.rect.cy() - ir_from.cy()).abs() < 40.0
                        && other.rect.cx() > lo_x + 4.0
                        && other.rect.cx() < hi_x - 4.0
                });
                if !blocked_inst && hi_x > lo_x + 12.0 {
                    // Direct clean horizontal dashed link between facing edges
                    let (sx, ex) = if ir_from.cx() <= ir_to.cx() {
                        (ir_from.max_x(), ir_to.min_x())
                    } else {
                        (ir_from.min_x(), ir_to.max_x())
                    };
                    vec![(sx, ir_from.cy()), (ex, ir_to.cy())]
                } else {
                    // Step cleanly outside the faceplate strip with >= ROUTE_CLEARANCE_PX
                    let in_top_strip = ir_from.cy() < (proc_top + proc_bot) * 0.5;
                    let bus_y = if in_top_strip {
                        ir_from.max_y() + ROUTE_CLEARANCE_PX
                    } else {
                        ir_from.min_y() - ROUTE_CLEARANCE_PX
                    };
                    let sy = if in_top_strip {
                        ir_from.max_y()
                    } else {
                        ir_from.min_y()
                    };
                    let ey = if in_top_strip {
                        ir_to.max_y()
                    } else {
                        ir_to.min_y()
                    };
                    route_manhattan(&[
                        (ir_from.cx(), sy),
                        (ir_from.cx(), bus_y),
                        (ir_to.cx(), bus_y),
                        (ir_to.cx(), ey),
                    ])
                }
            } else {
                // Cross-train cascade / ratio signal: connect bottom of upper faceplate to top of lower faceplate
                let (upper, lower) = if ir_from.cy() < ir_to.cy() {
                    (ir_from, ir_to)
                } else {
                    (ir_to, ir_from)
                };
                if (upper.cx() - lower.cx()).abs() < 24.0 {
                    let mid_x = upper.cx();
                    vec![(mid_x, upper.max_y()), (mid_x, lower.min_y())]
                } else {
                    let mid_y = upper.max_y() + ROUTE_CLEARANCE_PX;
                    route_manhattan(&[
                        (upper.cx(), upper.max_y()),
                        (upper.cx(), mid_y),
                        (lower.cx(), mid_y),
                        (lower.cx(), lower.min_y()),
                    ])
                }
            }
        } else if let Some(ir) = from_inst {
            // Controller faceplate → Valve / Actuator (routing cleanly around intermediate valves AND bypass HX shells!)
            let from_below = ir.min_y() > ty;
            let blocking_eq = equipment.iter().find(|e| {
                let y_lo = ty.min(ir.cy());
                let y_hi = ty.max(ir.cy());
                e.body_rect.min_x() - 16.0 <= tx
                    && tx <= e.body_rect.max_x() + 16.0
                    && e.body_rect.cy() > y_lo + 20.0
                    && e.body_rect.cy() < y_hi - 20.0
            });
            if from_below {
                let corr_y = ir.min_y() - ROUTE_CLEARANCE_PX - 4.0 - ((s_idx % 4) as f64) * 12.0;
                let blocked_v = valves.iter().any(|v| {
                    v.node.tag != to_tag
                        && (v.cx - tx).abs() < 38.0
                        && v.cy > ty + 20.0
                        && v.cy < corr_y + 30.0
                });
                if let Some(eq) = blocking_eq {
                    // Step cleanly around the RIGHT of the intermediate HX shell into the right side of the AOV dome
                    let side_x = eq.body_rect.max_x() + 34.0;
                    route_manhattan(&[
                        (ir.cx(), ir.min_y()),
                        (ir.cx(), corr_y),
                        (side_x, corr_y),
                        (side_x, ty - 48.0),
                        (tx + 24.0, ty - 48.0),
                    ])
                } else if blocked_v {
                    let side_x = tx - 64.0 - ((s_idx % 4) as f64) * 12.0;
                    route_manhattan(&[
                        (ir.cx(), ir.min_y()),
                        (ir.cx(), corr_y),
                        (side_x, corr_y),
                        (side_x, ty - 48.0),
                        (tx - 24.0, ty - 48.0),
                    ])
                } else {
                    let side_x = if ir.cx() <= tx { tx - 62.0 } else { tx + 62.0 };
                    let dome_x = if ir.cx() <= tx { tx - 24.0 } else { tx + 24.0 };
                    route_manhattan(&[
                        (ir.cx(), ir.min_y()),
                        (ir.cx(), corr_y),
                        (side_x, corr_y),
                        (side_x, ty - 48.0),
                        (dome_x, ty - 48.0),
                    ])
                }
            } else {
                let corr_y = ir.max_y() + ROUTE_CLEARANCE_PX + 4.0 + ((s_idx % 4) as f64) * 12.0;
                let blocked_v = valves.iter().any(|v| {
                    v.node.tag != to_tag
                        && (v.cx - tx).abs() < 38.0
                        && v.cy > corr_y - 30.0
                        && v.cy < ty - 20.0
                });
                if let Some(eq) = blocking_eq {
                    // Step cleanly around the RIGHT of the intermediate HX shell into the right side of the AOV dome
                    let side_x = eq.body_rect.max_x() + 34.0;
                    route_manhattan(&[
                        (ir.cx(), ir.max_y()),
                        (ir.cx(), corr_y),
                        (side_x, corr_y),
                        (side_x, ty - 48.0),
                        (tx + 24.0, ty - 48.0),
                    ])
                } else if blocked_v {
                    let side_x = tx - 64.0 - ((s_idx % 4) as f64) * 12.0;
                    route_manhattan(&[
                        (ir.cx(), ir.max_y()),
                        (ir.cx(), corr_y),
                        (side_x, corr_y),
                        (side_x, ty - 48.0),
                        (tx - 24.0, ty - 48.0),
                    ])
                } else {
                    route_manhattan(&[
                        (ir.cx(), ir.max_y()),
                        (ir.cx(), corr_y),
                        (tx, corr_y),
                        (tx, ty - 66.0),
                    ])
                }
            }
        } else if let Some(ir) = to_inst {
            // Process sensor / flow element / conductivity cell → Instrument faceplate
            let inst_above = ir.max_y() < fy;
            let pick_clear_corr_y = |base_y: f64, dir: f64| -> f64 {
                let x_min = fx.min(ir.cx()) - 4.0;
                let x_max = fx.max(ir.cx()) + 4.0;
                let seg_w = (x_max - x_min).max(8.0);
                for k in 0..8 {
                    let cand = (base_y + dir * (k as f64) * 18.0).clamp(132.0, 2100.0);
                    let h_rect = Rect::new(x_min, cand - 5.0, seg_w, 10.0);
                    let hits_inst = instruments.iter().any(|inst| {
                        inst.node.tag != from_tag
                            && inst.node.tag != to_tag
                            && inst.rect.expanded(-4.0).intersection_area(&h_rect) > 1.0
                    });
                    let hits_eq = equipment.iter().any(|eq| {
                        eq.node.tag != from_tag
                            && eq.node.tag != to_tag
                            && eq.body_rect.expanded(-4.0).intersection_area(&h_rect) > 1.0
                    });
                    let hits_valve = valves.iter().any(|v| {
                        v.node.tag != from_tag
                            && v.node.tag != to_tag
                            && v.body_rect.expanded(-4.0).intersection_area(&h_rect) > 1.0
                    });
                    if !hits_inst && !hits_eq && !hits_valve {
                        return cand;
                    }
                }
                base_y
            };
            if inst_above {
                let base_corr_y = ir.max_y() + ROUTE_CLEARANCE_PX + ((s_idx % 4) as f64) * 10.0;
                let corr_y = pick_clear_corr_y(base_corr_y, 1.0);
                let v_min_y = corr_y.min(fy - 24.0);
                let v_max_y = corr_y.max(fy - 24.0);
                let v_rect = Rect::new(fx - 5.0, v_min_y, 10.0, (v_max_y - v_min_y).max(2.0));
                let blocked_v = valves.iter().any(|v| {
                    v.node.tag != from_tag
                        && (v.cx - fx).abs() < 58.0
                        && v.cy > corr_y - 20.0
                        && v.cy < fy - 20.0
                }) || instruments.iter().any(|inst| {
                    inst.node.tag != from_tag
                        && inst.node.tag != to_tag
                        && inst.rect.expanded(-4.0).intersection_area(&v_rect) > 1.0
                }) || equipment.iter().any(|eq| {
                    eq.node.tag != from_tag
                        && eq.node.tag != to_tag
                        && eq.body_rect.expanded(-4.0).intersection_area(&v_rect) > 1.0
                });
                if blocked_v {
                    let side_x = fx - 54.0 - ((s_idx % 3) as f64) * 10.0;
                    route_manhattan(&[
                        (fx, fy - 24.0),
                        (side_x, fy - 24.0),
                        (side_x, corr_y),
                        (ir.cx(), corr_y),
                        (ir.cx(), ir.max_y()),
                    ])
                } else {
                    route_manhattan(&[
                        (fx, fy - 24.0),
                        (fx, corr_y),
                        (ir.cx(), corr_y),
                        (ir.cx(), ir.max_y()),
                    ])
                }
            } else {
                let base_corr_y = ir.min_y() - ROUTE_CLEARANCE_PX - ((s_idx % 4) as f64) * 10.0;
                let corr_y = pick_clear_corr_y(base_corr_y, -1.0);
                let v_min_y = corr_y.min(fy + 24.0);
                let v_max_y = corr_y.max(fy + 24.0);
                let v_rect = Rect::new(fx - 5.0, v_min_y, 10.0, (v_max_y - v_min_y).max(2.0));
                let blocked_v = valves.iter().any(|v| {
                    v.node.tag != from_tag
                        && (v.cx - fx).abs() < 58.0
                        && v.cy > fy + 20.0
                        && v.cy < corr_y + 20.0
                }) || instruments.iter().any(|inst| {
                    inst.node.tag != from_tag
                        && inst.node.tag != to_tag
                        && inst.rect.expanded(-4.0).intersection_area(&v_rect) > 1.0
                }) || equipment.iter().any(|eq| {
                    eq.node.tag != from_tag
                        && eq.node.tag != to_tag
                        && eq.body_rect.expanded(-4.0).intersection_area(&v_rect) > 1.0
                });
                if blocked_v {
                    let side_x = fx - 54.0 - ((s_idx % 3) as f64) * 10.0;
                    route_manhattan(&[
                        (fx, fy + 24.0),
                        (side_x, fy + 24.0),
                        (side_x, corr_y),
                        (ir.cx(), corr_y),
                        (ir.cx(), ir.min_y()),
                    ])
                } else {
                    route_manhattan(&[
                        (fx, fy + 24.0),
                        (fx, corr_y),
                        (ir.cx(), corr_y),
                        (ir.cx(), ir.min_y()),
                    ])
                }
            }
        } else {
            route_manhattan(&[(fx, fy), (tx, ty)])
        };

        signals.push(RoutedSignal {
            from_tag,
            to_tag,
            is_psd: sig_is_shutdown,
            safety_kind: sig_safety_kind,
            points: pts,
        });
    }

    // 15. Orientation-aware label placement for all vertical valves (bypass risers & crossovers):
    // automatically pick the free side (left "end" vs right "start") with >= 8px clearance from
    // valve body, vertical pipe, signal traces, and neighbor symbols!
    optimize_vertical_valve_labels(
        &mut valves,
        &pipes,
        &signals,
        &equipment,
        &instruments,
        &zones,
    );

    // 15b. Preserve model.valves spec_break & solenoid_tag metadata on placed topology valves
    if !model.valves.is_empty() {
        let model_valves_by_tag: HashMap<String, &ValveNode> = model
            .valves
            .iter()
            .map(|mv| (crate::ir::normalize_tag_canonical(&mv.tag), mv))
            .collect();
        for pv in &mut valves {
            let key = crate::ir::normalize_tag_canonical(&pv.node.tag);
            if let Some(mv) = model_valves_by_tag.get(&key) {
                if pv.node.spec_break.is_none() && mv.spec_break.is_some() {
                    pv.node.spec_break = mv.spec_break.clone();
                    if let Some(sb) = &mv.spec_break {
                        let sx = pv.cx;
                        let sy = pv.cy - 98.0;
                        let r = text_rect(sx, sy, sb, 15.0, true, "middle");
                        pv.spec_break_label = Some(FloatingLabel {
                            id: format!("spec-break:{}", pv.node.tag),
                            text: sb.clone(),
                            x: sx,
                            y: sy,
                            font_size: 15.0,
                            anchor: "middle".to_string(),
                            rect: r,
                            candidates: vec![
                                (sx, pv.cy - 98.0),
                                (sx + 85.0, pv.cy - 98.0),
                                (sx - 85.0, pv.cy - 98.0),
                                (sx, pv.cy + 68.0),
                            ],
                        });
                    }
                }
                if let (
                    ValveKind::ShutdownActuated {
                        solenoid_tag: dst_sol,
                        ..
                    },
                    ValveKind::ShutdownActuated {
                        solenoid_tag: src_sol,
                        ..
                    },
                ) = (&mut pv.node.kind, &mv.kind)
                {
                    if dst_sol.is_none() && src_sol.is_some() {
                        *dst_sol = src_sol.clone();
                        let updated = build_placed_valve_ex(
                            &pv.node,
                            pv.cx,
                            pv.cy,
                            pv.label_anchor == "start",
                            pv.is_vertical,
                        );
                        pv.actuator_rect = updated.actuator_rect;
                    }
                }
            }
        }
    }

    // 15c. Place model.nav_packages cleanly instead of dropping them
    let mut nav_packages: Vec<crate::stage3_layout::PlacedNavPackage> = Vec::new();
    if !model.nav_packages.is_empty() {
        let nav_x = OUTER_MARGIN + 18.0;
        let nav_w = if has_common_source || has_utility {
            (feed_col_w - 36.0).clamp(220.0, 320.0)
        } else {
            340.0
        };
        let mut nav_y = proc_bot - 140.0;
        for pkg in &model.nav_packages {
            let chip_rows = pkg.status_chips.len().div_ceil(2).max(1);
            let h = (118.0 + (chip_rows.saturating_sub(1) as f64) * 38.0).min(180.0);
            let y = nav_y.clamp(proc_top + 48.0, (proc_bot - h - 14.0).max(proc_top + 48.0));
            nav_packages.push(crate::stage3_layout::PlacedNavPackage {
                node: pkg.clone(),
                rect: Rect::new(nav_x, y, nav_w, h),
            });
            nav_y = (y - h - 18.0).max(proc_top + 48.0);
        }
    }

    // 16. Unified Stage 3 post-processing (`line_hops` & junction consistency)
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
        junction_dots,
        line_hops: Vec::new(),
        node_positions: node_pos,
        is_topology_driven: true,
        branch_anchors,
    };
    finalize_layout_plan(&mut plan);
    plan
}

/// Orientation-aware label placement for vertical valves (in bypass loops and crossovers).
/// Evaluates right-side (`start`) vs left-side (`end`) candidates with strict >= 8px padding
/// outside `body_rect` and picks the lowest-conflict side against pipes, signals, and symbols.
fn optimize_vertical_valve_labels(
    valves: &mut [PlacedValve],
    pipes: &[PlacedPipe],
    signals: &[RoutedSignal],
    equipment: &[PlacedEquipment],
    instruments: &[PlacedInstrument],
    zones: &[ZoneBox],
) {
    let mut obstacle_rects: Vec<Rect> = Vec::new();
    for p in pipes {
        for win in p.points.windows(2) {
            let (x1, y1) = win[0];
            let (x2, y2) = win[1];
            obstacle_rects.push(Rect::new(
                x1.min(x2) - 4.0,
                y1.min(y2) - 4.0,
                (x1 - x2).abs().max(2.0) + 8.0,
                (y1 - y2).abs().max(2.0) + 8.0,
            ));
        }
    }
    for s in signals {
        for win in s.points.windows(2) {
            let (x1, y1) = win[0];
            let (x2, y2) = win[1];
            obstacle_rects.push(Rect::new(
                x1.min(x2) - 3.0,
                y1.min(y2) - 3.0,
                (x1 - x2).abs().max(2.0) + 6.0,
                (y1 - y2).abs().max(2.0) + 6.0,
            ));
        }
    }
    for eq in equipment {
        obstacle_rects.push(eq.body_rect.expanded(4.0));
        obstacle_rects.push(eq.text_rect);
    }
    for inst in instruments {
        obstacle_rects.push(inst.rect.expanded(4.0));
    }
    for z in zones {
        obstacle_rects.push(Rect::new(z.rect.x, z.rect.y, z.rect.w, 32.0));
    }

    let valve_bodies: Vec<(usize, Rect)> = valves
        .iter()
        .enumerate()
        .map(|(i, v)| (i, v.body_rect.expanded(4.0)))
        .collect();

    for v in valves.iter_mut() {
        if !v.is_vertical || matches!(v.node.kind, ValveKind::PressureSafetyAngle { .. }) {
            continue;
        }
        // Strict side candidates: right grows rightward (`start`), left grows leftward (`end`)
        // Both maintain >= 8px clearance outside `body_rect` (`cx ± 20`) and 28px from vertical pipe (`cx`)!
        let candidates: [(f64, f64, &str); 6] = [
            (v.cx + 28.0, v.cy + 6.0, "start"),
            (v.cx - 28.0, v.cy + 6.0, "end"),
            (v.cx + 30.0, v.cy - 14.0, "start"),
            (v.cx - 30.0, v.cy - 14.0, "end"),
            (v.cx + 30.0, v.cy + 24.0, "start"),
            (v.cx - 30.0, v.cy + 24.0, "end"),
        ];
        let mut best: Option<(f64, f64, f64, &str, Rect)> = None;
        for (cx_lbl, cy_lbl, anchor) in candidates {
            let r = text_rect(cx_lbl, cy_lbl, &v.node.tag, 20.0, true, anchor);
            let mut penalty = 0.0;
            for ob in &obstacle_rects {
                penalty += r.intersection_area(ob);
            }
            for &(vi, vb) in &valve_bodies {
                let _ = vi;
                penalty += r.intersection_area(&vb) * 10.0;
            }
            if best.map(|b| penalty < b.0 - 0.1).unwrap_or(true) {
                best = Some((penalty, cx_lbl, cy_lbl, anchor, r));
            }
            if penalty <= 0.01 {
                break;
            }
        }
        if let Some((_, nx, ny, anchor, nr)) = best {
            v.label_x = nx;
            v.label_y = ny;
            v.label_anchor = anchor.to_string();
            v.label_rect = nr;
            // Place normal_state (`LO`/`LC`/`NC`) on the opposite clean side of the vertical valve!
            if let Some(st) = &v.node.normal_state {
                let (sx, sy, st_anchor) = if anchor == "start" {
                    (v.cx - 28.0, v.cy + 5.0, "end")
                } else {
                    (v.cx + 28.0, v.cy + 5.0, "start")
                };
                let sr = text_rect(sx, sy, st, 15.0, true, st_anchor);
                v.state_label_pos = Some((sx, sy, sr));
            }
        }
    }
}

pub(crate) fn subtype_to_equipment_kind(sub: NodeSubtype) -> EquipmentKind {
    match sub {
        NodeSubtype::Tank => EquipmentKind::Tank,
        NodeSubtype::VerticalVessel => EquipmentKind::VerticalVessel,
        NodeSubtype::HorizontalVessel => EquipmentKind::HorizontalVessel,
        NodeSubtype::CentrifugalPump => EquipmentKind::CentrifugalPump,
        NodeSubtype::Compressor => EquipmentKind::Compressor,
        NodeSubtype::HeatExchanger => EquipmentKind::HeatExchanger,
        NodeSubtype::DuplexFilter => EquipmentKind::DuplexFilter,
        _ => EquipmentKind::Generic,
    }
}

pub(crate) fn graph_node_to_valve_node(n: &GraphNode) -> ValveNode {
    let kind = match n.subtype {
        NodeSubtype::ManualValve => ValveKind::ManualIsolation,
        NodeSubtype::CheckValve => ValveKind::CheckNonReturn,
        NodeSubtype::ShutdownValve => ValveKind::ShutdownActuated {
            fail_mode: n.fail_mode.clone().unwrap_or_default(),
            size: n.size.clone(),
            solenoid_tag: None,
        },
        NodeSubtype::Mov => ValveKind::MotorOperated {
            fail_mode: n.fail_mode.clone().unwrap_or_default(),
            size: n.size.clone(),
        },
        NodeSubtype::Aov => ValveKind::ControlModulating {
            // Never fabricate "I/P" or "FC"/"FO" as a fail mode when omitted in the source.
            fail_mode: n.fail_mode.clone().unwrap_or_default(),
            size: n.size.clone(),
        },
        NodeSubtype::Psv => {
            // Never fabricate "N/S" as a numeric relief setpoint.
            let setting = n.pressure_setting.clone().or_else(|| {
                n.setpoint
                    .as_deref()
                    .and_then(crate::ir::PressureSetting::parse_explicit)
            });
            let setpoint = setting
                .as_ref()
                .and_then(|s| s.formatted_value())
                .unwrap_or_default();
            ValveKind::PressureSafetyAngle {
                setpoint,
                setting,
                note: n.detail_note.clone(),
            }
        }
        NodeSubtype::Solenoid2Way => ValveKind::SolenoidTwoWay {
            fail_mode: n.fail_mode.clone().unwrap_or_default(),
            size: n.size.clone(),
        },
        NodeSubtype::Solenoid3Way => ValveKind::SolenoidThreeWay {
            fail_mode: n.fail_mode.clone().unwrap_or_default(),
            size: n.size.clone(),
        },
        NodeSubtype::RuptureDisc => {
            let burst_setting = n.pressure_setting.clone().or_else(|| {
                n.setpoint
                    .as_deref()
                    .and_then(crate::ir::PressureSetting::parse_explicit)
            });
            let burst_pressure = burst_setting
                .as_ref()
                .and_then(|s| s.formatted_value())
                .unwrap_or_default();
            ValveKind::RuptureDisc {
                burst_pressure,
                burst_setting,
            }
        }
        _ => ValveKind::ManualIsolation,
    };
    ValveNode {
        tag: n.tag.clone(),
        kind,
        line_ref: n.label.clone(),
        lane_hint: LaneHint::Main,
        order: 0,
        normal_state: n.normal_state.clone(),
        spec_break: None,
        safety: Some(n.effective_safety()),
    }
}

#[allow(clippy::too_many_arguments)]
fn place_compact_equipment(
    n: &GraphNode,
    cx: f64,
    cy: f64,
    bw: f64,
    bh: f64,
    equipment: &mut Vec<PlacedEquipment>,
    node_pos: &mut HashMap<String, (f64, f64)>,
    node_in_port: &mut HashMap<String, (f64, f64)>,
    node_out_port: &mut HashMap<String, (f64, f64)>,
    node_relief_port: &mut HashMap<String, (f64, f64)>,
    node_rect_map: &mut HashMap<String, Rect>,
) {
    let body_rect = Rect::new(cx - bw * 0.5, cy - bh * 0.5, bw, bh);
    let tw = estimate_text_width(&n.tag, 18.0, true).clamp(90.0, 210.0);
    let text_rect = Rect::new(cx - tw * 0.5, body_rect.max_y() + 8.0, tw, 36.0);
    let motor_rect = n
        .motor_tag
        .as_ref()
        .filter(|m| !m.trim().is_empty())
        .map(|_| Rect::new(body_rect.max_x() + 14.0, cy - 28.0, 80.0, 56.0));
    equipment.push(PlacedEquipment {
        node: EquipmentNode {
            tag: n.tag.clone(),
            label: n.label.clone(),
            subtitle: String::new(),
            ref_doc: None,
            kind: subtype_to_equipment_kind(n.subtype),
            is_primary: false,
            motor_tag: n.motor_tag.clone(),
            motor_power: None,
            nozzles: Vec::new(),
            zone_hint: ZoneHint::MainProcess,
        },
        body_rect,
        motor_rect,
        text_rect,
        suction_x: body_rect.min_x(),
        discharge_x: body_rect.max_x(),
    });
    node_pos.insert(n.id.clone(), (cx, cy));
    node_in_port.insert(n.id.clone(), (body_rect.min_x(), cy));
    node_out_port.insert(n.id.clone(), (body_rect.max_x(), cy));
    node_relief_port.insert(n.id.clone(), (cx, body_rect.min_y()));
    node_rect_map.insert(n.id.clone(), body_rect);
}

#[allow(clippy::too_many_arguments)]
fn place_inline_node(
    n: &GraphNode,
    cx: f64,
    cy: f64,
    is_vertical: bool,
    equipment: &mut Vec<PlacedEquipment>,
    valves: &mut Vec<PlacedValve>,
    flow_elements: &mut Vec<PlacedFlowElement>,
    node_pos: &mut HashMap<String, (f64, f64)>,
    node_in_port: &mut HashMap<String, (f64, f64)>,
    node_out_port: &mut HashMap<String, (f64, f64)>,
    node_relief_port: &mut HashMap<String, (f64, f64)>,
    node_rect_map: &mut HashMap<String, Rect>,
) {
    if n.subtype.is_equipment() {
        let (bw, bh) = match n.subtype {
            NodeSubtype::CentrifugalPump => (96.0, 96.0),
            NodeSubtype::Compressor => (124.0, 88.0),
            NodeSubtype::HeatExchanger => (144.0, 66.0),
            NodeSubtype::HorizontalVessel => (190.0, 96.0),
            NodeSubtype::VerticalVessel | NodeSubtype::Tank => (116.0, 150.0),
            _ => (120.0, 84.0),
        };
        place_compact_equipment(
            n,
            cx,
            cy,
            bw,
            bh,
            equipment,
            node_pos,
            node_in_port,
            node_out_port,
            node_relief_port,
            node_rect_map,
        );
    } else if n.subtype.is_valve() {
        let pv = build_placed_valve_ex(&graph_node_to_valve_node(n), cx, cy, false, is_vertical);
        node_pos.insert(n.id.clone(), (cx, cy));
        if is_vertical {
            node_in_port.insert(n.id.clone(), (cx, cy - 24.0));
            node_out_port.insert(n.id.clone(), (cx, cy + 24.0));
        } else {
            node_in_port.insert(n.id.clone(), (cx - 24.0, cy));
            node_out_port.insert(n.id.clone(), (cx + 24.0, cy));
        }
        node_relief_port.insert(n.id.clone(), (cx + 28.0, cy));
        node_rect_map.insert(n.id.clone(), pv.body_rect);
        valves.push(pv);
    } else if n.subtype.is_flow_or_analyzer() {
        let element_type = match n.subtype {
            NodeSubtype::Venturi => "VENTURI",
            NodeSubtype::ConductivityCell => "CONDUCTIVITY_CELL",
            _ => "ORIFICE",
        };
        let half_w = match n.subtype {
            NodeSubtype::ConductivityCell => 36.0,
            NodeSubtype::Venturi => 26.0,
            _ => 18.0,
        };
        let fe_tag_w = (estimate_text_width(&n.tag, 18.0, true) + 12.0).max(half_w * 2.0);
        let rect = Rect::new(cx - fe_tag_w * 0.5, cy - 28.0, fe_tag_w, 76.0);
        flow_elements.push(PlacedFlowElement {
            node: FlowElementNode {
                tag: n.tag.clone(),
                element_type: element_type.to_string(),
                line_ref: n.label.clone(),
                lane_hint: LaneHint::Main,
                order: 0,
            },
            cx,
            cy,
            rect,
        });
        node_pos.insert(n.id.clone(), (cx, cy));
        node_in_port.insert(n.id.clone(), (cx - half_w, cy));
        node_out_port.insert(n.id.clone(), (cx + half_w, cy));
        node_relief_port.insert(n.id.clone(), (cx, cy));
        node_rect_map.insert(n.id.clone(), rect);
    } else {
        // JunctionTee / helper point
        node_pos.insert(n.id.clone(), (cx, cy));
        node_in_port.insert(n.id.clone(), (cx, cy));
        node_out_port.insert(n.id.clone(), (cx, cy));
        node_relief_port.insert(n.id.clone(), (cx, cy));
    }
}

/// Clamps `val` to `[lo, hi]` without panicking when `lo > hi` (returns midpoint instead).
fn safe_clamp(val: f64, lo: f64, hi: f64) -> f64 {
    if lo <= hi {
        val.clamp(lo, hi)
    } else {
        (lo + hi) * 0.5
    }
}
