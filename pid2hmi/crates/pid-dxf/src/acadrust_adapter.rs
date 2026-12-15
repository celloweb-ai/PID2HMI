//! Adaptador industrial DXF (ASCII/Binário) e DWG usando `acadrust 0.6.9` (MPL-2.0)
//! como dependência não modificada, com leitura segura em memória (`std::fs::read`) e resolução de `BLOCKS`/`INSERT`/`ATTRIB`.

use crate::drawing::Drawing;
use crate::entity::DxfEntity;
use crate::error::DxfError;
use crate::Result;
use acadrust::{CadDocument, DwgReader, DxfReader, DxfReaderConfiguration, EntityType};
use kurbo::{Arc as KurboArc, BezPath, PathEl, Point, Shape, Vec2};
use std::collections::HashSet;
use std::io::Cursor;
use std::path::Path;

const MAX_BLOCK_DEPTH: usize = 8;
const CURVE_FLATTEN_TOLERANCE: f64 = 0.25;
/// Limite máximo padrão seguro de tamanho para leitura de arquivos CAD em memória (100 MB).
/// Pode ser ajustado via variável de ambiente `PID2HMI_MAX_CAD_MB` (`1..=1024` MB) ou
/// usando [`parse_cad_file_with_limit`].
const DEFAULT_MAX_CAD_FILE_BYTES: u64 = 100 * 1024 * 1024;
const MIN_CAD_FILE_MB: u64 = 1;
const MAX_CAD_FILE_MB: u64 = 1024;
const DWG_MAGIC_PREFIX: &[u8; 4] = b"AC10";
const BINARY_DXF_SENTINEL: &[u8] = b"AutoCAD Binary DXF";

fn configured_max_cad_bytes() -> u64 {
    std::env::var("PID2HMI_MAX_CAD_MB")
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
        .map(|mb| mb.clamp(MIN_CAD_FILE_MB, MAX_CAD_FILE_MB) * 1024 * 1024)
        .unwrap_or(DEFAULT_MAX_CAD_FILE_BYTES)
}

/// Verifica se os bytes correspondem a um arquivo DWG binário nativo (`AC10xx`).
pub fn is_dwg_bytes(bytes: &[u8]) -> bool {
    bytes.starts_with(DWG_MAGIC_PREFIX)
        && bytes.get(4).is_some_and(u8::is_ascii_digit)
        && bytes.get(5).is_some_and(u8::is_ascii_digit)
}

/// Verifica se os bytes correspondem a um DXF binário.
pub fn is_binary_dxf_bytes(bytes: &[u8]) -> bool {
    bytes.starts_with(BINARY_DXF_SENTINEL)
}

/// Lê um arquivo CAD (`.dxf` ASCII/Binário ou `.dwg`) do disco com `std::fs::read`
/// respeitando `PID2HMI_MAX_CAD_MB` (`1..=1024` MB, padrão 100 MB), evitando `unsafe` / `mmap` (`SIGBUS`).
pub fn parse_cad_file(path: &Path) -> Result<Drawing> {
    parse_cad_file_with_limit(path, configured_max_cad_bytes())
}

/// Lê um arquivo CAD (`.dxf` ASCII/Binário ou `.dwg`) do disco com limite máximo explícito em bytes.
pub fn parse_cad_file_with_limit(path: &Path, max_bytes: u64) -> Result<Drawing> {
    let effective_limit = max_bytes.max(1024 * 1024);
    let meta = std::fs::metadata(path).map_err(|e| DxfError::ReadError(e.to_string()))?;
    if meta.len() == 0 {
        return Ok(Drawing::new());
    }
    if meta.len() > effective_limit {
        return Err(DxfError::ReadError(format!(
            "arquivo CAD excede o limite de segurança de {} MB ({} bytes)",
            effective_limit / (1024 * 1024),
            meta.len()
        )));
    }

    let bytes = std::fs::read(path)
        .map_err(|e| DxfError::ReadError(format!("falha ao ler arquivo CAD: {e}")))?;

    parse_cad_bytes(&bytes)
}

/// Lê um desenho DXF (ASCII ou Binário) ou DWG a partir de bytes em memória.
pub fn parse_cad_bytes(bytes: &[u8]) -> Result<Drawing> {
    if bytes.is_empty() {
        return Ok(Drawing::new());
    }

    if is_dwg_bytes(bytes) {
        let cursor = Cursor::new(bytes.to_vec());
        let mut reader = DwgReader::from_stream(cursor);
        let doc = reader
            .read()
            .map_err(|e| DxfError::ReadError(format!("falha ao ler DWG: {e}")))?;
        return Ok(convert_document(&doc));
    }

    if is_binary_dxf_bytes(bytes) {
        let cursor = Cursor::new(bytes.to_vec());
        let config = DxfReaderConfiguration {
            failsafe: true,
            ..DxfReaderConfiguration::default()
        };
        let reader = DxfReader::from_reader(cursor)
            .map_err(|e| DxfError::ReadError(format!("falha ao abrir DXF binario: {e}")))?
            .with_configuration(config);
        let doc = reader
            .read()
            .map_err(|e| DxfError::ReadError(format!("falha ao ler DXF binario: {e}")))?;
        return Ok(convert_document(&doc));
    }

    // DXF ASCII: prioriza `acadrust` (suporte completo a `BLOCKS`, `INSERT`, `ATTRIB`,
    // `LWPOLYLINE`, `POLYLINE2D/3D`, `LEADER`, `MLEADER`, `DIMENSION`, code pages e failsafe).
    let text = String::from_utf8_lossy(bytes);
    let has_sections = has_dxf_section_structure(&text);
    let candidate_bytes: Vec<u8> = if has_sections {
        bytes.to_vec()
    } else {
        format!(
            "  0\nSECTION\n  2\nENTITIES\n{}\n  0\nENDSEC\n  0\nEOF\n",
            text.trim()
        )
        .into_bytes()
    };

    let config = DxfReaderConfiguration {
        failsafe: true,
        ..DxfReaderConfiguration::default()
    };
    if let Ok(reader) = DxfReader::from_reader(Cursor::new(candidate_bytes)) {
        if let Ok(doc) = reader.with_configuration(config).read() {
            let converted = convert_document(&doc);
            if !converted.entities.is_empty() || !converted.blocks.is_empty() {
                return Ok(converted);
            }
        }
    }

    if !has_sections {
        return Ok(parse_minimal_dxf_fragment(&text));
    }

    Err(DxfError::ReadError(
        "falha ao interpretar DXF ASCII com acadrust".to_string(),
    ))
}

/// Remove códigos de formatação AutoCAD MTEXT (`\P`, `\f...;`, `\H...;`, `\C...;`, `{...}`,
/// frações `\Sa^b;`, `\L`/`\O`/`\K`, `\~`) preservando texto limpo para detecção de tags ISA-5.1.
pub fn strip_mtext_formatting(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some('P') => out.push('\n'),
                Some('~') => out.push(' '),
                Some('\\') => out.push('\\'),
                Some('{') => out.push('{'),
                Some('}') => out.push('}'),
                Some('L' | 'l' | 'O' | 'o' | 'K' | 'k') => {}
                Some('S' | 's') => {
                    for sc in chars.by_ref() {
                        if sc == ';' {
                            break;
                        }
                        if sc == '^' || sc == '#' {
                            out.push('/');
                        } else {
                            out.push(sc);
                        }
                    }
                }
                Some(
                    'f' | 'F' | 'H' | 'h' | 'W' | 'w' | 'Q' | 'q' | 'C' | 'c' | 'T' | 't' | 'A'
                    | 'a' | 'p',
                ) => {
                    for sc in chars.by_ref() {
                        if sc == ';' {
                            break;
                        }
                    }
                }
                Some(other) => out.push(other),
                None => {}
            },
            '{' | '}' => {}
            other => out.push(other),
        }
    }
    out
}

/// Parser enxuto exclusivo para fragmentos sintéticos de entidades DXF sem cabeçalho `SECTION`
/// (por exemplo, um único `ATTRIB` isolado em testes unitários que `acadrust` descarta sem `INSERT`).
fn parse_minimal_dxf_fragment(text: &str) -> Drawing {
    let mut drawing = Drawing::new();
    let lines: Vec<&str> = text.lines().collect();
    let mut current: Option<DxfEntity> = None;
    let mut i = 0;
    while i + 1 < lines.len() {
        let Ok(code) = lines[i].trim().parse::<i32>() else {
            i += 2;
            continue;
        };
        let value = lines[i + 1].trim();
        i += 2;
        if code == 0 {
            if let Some(ent) = current.take() {
                drawing.add_entity(ent);
            }
            if !value.eq_ignore_ascii_case("EOF")
                && !value.eq_ignore_ascii_case("ENDSEC")
                && !value.eq_ignore_ascii_case("SEQEND")
            {
                current = Some(DxfEntity::new(&value.to_ascii_uppercase(), "0", ""));
            }
            continue;
        }
        let Some(ent) = current.as_mut() else {
            continue;
        };
        match code {
            1 => {
                let cleaned = if ent.r#type == "MTEXT" {
                    strip_mtext_formatting(value)
                } else {
                    value.to_string()
                };
                if ent.r#type == "ATTRIB" {
                    ent.set_attribute("value", &cleaned);
                } else {
                    ent.set_attribute("text", &cleaned);
                }
            }
            2 => {
                if ent.r#type == "INSERT" {
                    ent.block_name = Some(value.to_string());
                } else if ent.r#type == "ATTRIB" {
                    ent.set_attribute("tag", value);
                }
            }
            5 => ent.handle = value.to_string(),
            8 => ent.layer = value.to_string(),
            10 => {
                if let Ok(v) = value.parse::<f64>() {
                    if ent.r#type == "CIRCLE" {
                        ent.center_x = Some(v);
                    } else {
                        ent.start_x = Some(v);
                    }
                }
            }
            20 => {
                if let Ok(v) = value.parse::<f64>() {
                    if ent.r#type == "CIRCLE" {
                        ent.center_y = Some(v);
                    } else {
                        ent.start_y = Some(v);
                    }
                }
            }
            11 => ent.end_x = value.parse::<f64>().ok(),
            21 => ent.end_y = value.parse::<f64>().ok(),
            40 if ent.r#type == "CIRCLE" => {
                ent.radius = value.parse::<f64>().ok();
            }
            _ => {}
        }
    }
    if let Some(ent) = current.take() {
        drawing.add_entity(ent);
    }
    drawing
}

fn has_dxf_section_structure(text: &str) -> bool {
    let lines: Vec<&str> = text.lines().take(64).collect();
    lines
        .windows(2)
        .any(|w| matches!(w, [a, b] if a.trim() == "0" && b.trim().eq_ignore_ascii_case("SECTION")))
}

fn convert_document(doc: &CadDocument) -> Drawing {
    let mut drawing = Drawing::new();
    drawing.header_version = Some(format!("{:?}", doc.version));

    let mut layer_set = HashSet::new();
    for layer in doc.layers.iter() {
        if layer_set.insert(layer.name.clone()) {
            drawing.layers.push(layer.name.clone());
        }
    }
    for block in doc.block_records.iter() {
        if !block.name.starts_with('*') {
            drawing.blocks.push(block.name.clone());
        }
    }

    let mut seen_attribs = HashSet::new();
    let model_entities: Vec<&EntityType> = doc.model_space_entities().collect();
    if !model_entities.is_empty() {
        for entity in model_entities {
            emit_entity(
                doc,
                entity,
                None,
                0,
                &mut drawing,
                &mut layer_set,
                &mut seen_attribs,
            );
        }
    } else {
        // Fallback para DXFs sem registro explícito `*Model_Space`: exclui handles que pertencem
        // a definições de blocos nomeados para evitar duplicar geometria não transformada.
        let mut block_def_handles = HashSet::new();
        for br in doc.block_records.iter() {
            if !br.name.eq_ignore_ascii_case("*Model_Space")
                && !br.name.to_ascii_lowercase().starts_with("*paper_space")
            {
                for h in &br.entity_handles {
                    block_def_handles.insert(h.value());
                }
            }
        }
        for entity in doc.entities() {
            let h = entity.common().handle.value();
            if h != 0 && block_def_handles.contains(&h) {
                continue;
            }
            emit_entity(
                doc,
                entity,
                None,
                0,
                &mut drawing,
                &mut layer_set,
                &mut seen_attribs,
            );
        }
    }

    drawing
}

fn effective_layer(entity_layer: &str, inherited: Option<&str>) -> String {
    let trimmed = entity_layer.trim();
    if (trimmed.is_empty() || trimmed == "0") && inherited.is_some() {
        inherited.unwrap_or("0").to_string()
    } else if trimmed.is_empty() {
        "0".to_string()
    } else {
        trimmed.to_string()
    }
}

fn format_handle(handle: acadrust::Handle) -> String {
    let raw = handle.value();
    if raw == 0 {
        String::new()
    } else {
        format!("{raw:X}")
    }
}

fn register_layer(layer: &str, drawing: &mut Drawing, layer_set: &mut HashSet<String>) {
    if !layer.is_empty() && layer_set.insert(layer.to_string()) {
        drawing.layers.push(layer.to_string());
    }
}

type AttribKey = (u64, String, String, i64, i64);

fn attrib_dedup_key(attr: &acadrust::entities::AttributeEntity) -> AttribKey {
    (
        attr.common.handle.value(),
        attr.tag.clone(),
        attr.value.clone(),
        (attr.insertion_point.x * 1000.0).round() as i64,
        (attr.insertion_point.y * 1000.0).round() as i64,
    )
}

fn emit_line_segment(drawing: &mut Drawing, layer: &str, handle: &str, a: Point, b: Point) {
    if !a.x.is_finite() || !a.y.is_finite() || !b.x.is_finite() || !b.y.is_finite() {
        return;
    }
    if (a.x - b.x).hypot(a.y - b.y) < 1e-6 {
        return;
    }
    let mut e = DxfEntity::new("LINE", layer, handle);
    e.start_x = Some(a.x);
    e.start_y = Some(a.y);
    e.end_x = Some(b.x);
    e.end_y = Some(b.y);
    drawing.add_entity(e);
}

fn emit_flattened_bezpath(
    drawing: &mut Drawing,
    layer: &str,
    handle: &str,
    path: &BezPath,
    tolerance: f64,
) {
    let mut current: Option<Point> = None;
    let mut start: Option<Point> = None;
    kurbo::flatten(path.iter(), tolerance.max(1e-3), |el| match el {
        PathEl::MoveTo(p) => {
            current = Some(p);
            start = Some(p);
        }
        PathEl::LineTo(p) => {
            if let Some(prev) = current {
                emit_line_segment(drawing, layer, handle, prev, p);
            }
            current = Some(p);
        }
        PathEl::ClosePath => {
            if let (Some(prev), Some(s)) = (current, start) {
                emit_line_segment(drawing, layer, handle, prev, s);
            }
            current = start;
        }
        _ => {}
    });
}

fn emit_bulge_segment(
    drawing: &mut Drawing,
    layer: &str,
    handle: &str,
    p0: Point,
    p1: Point,
    bulge: f64,
) {
    if !bulge.is_finite() || bulge.abs() <= 1e-9 {
        emit_line_segment(drawing, layer, handle, p0, p1);
        return;
    }
    let dx = p1.x - p0.x;
    let dy = p1.y - p0.y;
    let chord = dx.hypot(dy);
    if chord < 1e-6 {
        return;
    }
    // DXF bulge = tan(sweep / 4); positivo = CCW, negativo = CW.
    let sweep = 4.0 * bulge.atan();
    let half_sweep = sweep * 0.5;
    let sin_half = half_sweep.sin();
    if sin_half.abs() < 1e-9 {
        emit_line_segment(drawing, layer, handle, p0, p1);
        return;
    }
    let radius = (chord / (2.0 * sin_half)).abs();
    let cot_half = half_sweep.cos() / sin_half;
    let mid_x = (p0.x + p1.x) * 0.5;
    let mid_y = (p0.y + p1.y) * 0.5;
    let cx = mid_x - dy * 0.5 * cot_half;
    let cy = mid_y + dx * 0.5 * cot_half;
    let start_angle = (p0.y - cy).atan2(p0.x - cx);
    let tol = (radius * 0.005).clamp(0.05, CURVE_FLATTEN_TOLERANCE);
    let arc = KurboArc::new(
        Point::new(cx, cy),
        Vec2::new(radius, radius),
        start_angle,
        sweep,
        0.0,
    );
    let path: BezPath = arc.to_path(tol);
    emit_flattened_bezpath(drawing, layer, handle, &path, tol);
}

fn emit_lwpolyline_segment(
    drawing: &mut Drawing,
    layer: &str,
    handle: &str,
    a: acadrust::entities::LwVertex,
    b: acadrust::entities::LwVertex,
) {
    emit_bulge_segment(
        drawing,
        layer,
        handle,
        Point::new(a.location.x, a.location.y),
        Point::new(b.location.x, b.location.y),
        a.bulge,
    );
}

fn emit_entity(
    doc: &CadDocument,
    entity: &EntityType,
    inherited_layer: Option<&str>,
    depth: usize,
    drawing: &mut Drawing,
    layer_set: &mut HashSet<String>,
    seen_attribs: &mut HashSet<AttribKey>,
) {
    match entity {
        EntityType::Line(line) => {
            let layer = effective_layer(&line.common.layer, inherited_layer);
            register_layer(&layer, drawing, layer_set);
            let mut e = DxfEntity::new("LINE", &layer, &format_handle(line.common.handle));
            e.start_x = Some(line.start.x);
            e.start_y = Some(line.start.y);
            e.end_x = Some(line.end.x);
            e.end_y = Some(line.end.y);
            drawing.add_entity(e);
        }
        EntityType::Circle(circle) => {
            let layer = effective_layer(&circle.common.layer, inherited_layer);
            register_layer(&layer, drawing, layer_set);
            let mut e = DxfEntity::new("CIRCLE", &layer, &format_handle(circle.common.handle));
            e.center_x = Some(circle.center.x);
            e.center_y = Some(circle.center.y);
            e.radius = Some(circle.radius);
            drawing.add_entity(e);
        }
        EntityType::Arc(arc) => {
            let layer = effective_layer(&arc.common.layer, inherited_layer);
            register_layer(&layer, drawing, layer_set);
            let handle = format_handle(arc.common.handle);
            let radius = arc.radius.abs();
            if radius > 1e-6 {
                let mut sweep = arc.end_angle - arc.start_angle;
                if sweep <= 0.0 {
                    sweep += std::f64::consts::TAU;
                }
                let tol = (radius * 0.005).clamp(0.05, CURVE_FLATTEN_TOLERANCE);
                let k_arc = KurboArc::new(
                    Point::new(arc.center.x, arc.center.y),
                    Vec2::new(radius, radius),
                    arc.start_angle,
                    sweep,
                    0.0,
                );
                let path: BezPath = k_arc.to_path(tol);
                emit_flattened_bezpath(drawing, &layer, &handle, &path, tol);
            }
        }
        EntityType::Ellipse(ell) => {
            let layer = effective_layer(&ell.common.layer, inherited_layer);
            register_layer(&layer, drawing, layer_set);
            let handle = format_handle(ell.common.handle);
            let rx = ell.major_axis.x.hypot(ell.major_axis.y);
            let ry = (rx * ell.minor_axis_ratio).abs();
            if rx > 1e-6 && ry > 1e-6 {
                let x_rot = ell.major_axis.y.atan2(ell.major_axis.x);
                let mut sweep = ell.end_parameter - ell.start_parameter;
                if sweep <= 0.0 {
                    sweep += std::f64::consts::TAU;
                }
                let tol = (rx.max(ry) * 0.005).clamp(0.05, CURVE_FLATTEN_TOLERANCE);
                let k_arc = KurboArc::new(
                    Point::new(ell.center.x, ell.center.y),
                    Vec2::new(rx, ry),
                    ell.start_parameter,
                    sweep,
                    x_rot,
                );
                let path: BezPath = k_arc.to_path(tol);
                emit_flattened_bezpath(drawing, &layer, &handle, &path, tol);
            }
        }
        EntityType::Spline(sp) => {
            let layer = effective_layer(&sp.common.layer, inherited_layer);
            register_layer(&layer, drawing, layer_set);
            let handle = format_handle(sp.common.handle);
            let pts: Vec<Point> = if !sp.control_points.is_empty() {
                sp.control_points
                    .iter()
                    .map(|p| Point::new(p.x, p.y))
                    .collect()
            } else {
                sp.fit_points.iter().map(|p| Point::new(p.x, p.y)).collect()
            };
            if pts.len() >= 2 {
                let mut path = BezPath::new();
                path.move_to(pts[0]);
                if sp.degree == 3 && pts.len() >= 4 {
                    let mut i = 1;
                    while i + 2 < pts.len() {
                        path.curve_to(pts[i], pts[i + 1], pts[i + 2]);
                        i += 3;
                    }
                    while i < pts.len() {
                        path.line_to(pts[i]);
                        i += 1;
                    }
                } else if sp.degree == 2 && pts.len() >= 3 {
                    let mut i = 1;
                    while i + 1 < pts.len() {
                        path.quad_to(pts[i], pts[i + 1]);
                        i += 2;
                    }
                    while i < pts.len() {
                        path.line_to(pts[i]);
                        i += 1;
                    }
                } else {
                    for &p in &pts[1..] {
                        path.line_to(p);
                    }
                }
                if sp.flags.closed {
                    path.close_path();
                }
                emit_flattened_bezpath(drawing, &layer, &handle, &path, CURVE_FLATTEN_TOLERANCE);
            }
        }
        EntityType::LwPolyline(poly) => {
            let layer = effective_layer(&poly.common.layer, inherited_layer);
            register_layer(&layer, drawing, layer_set);
            let handle = format_handle(poly.common.handle);
            let n = poly.vertices.len();
            if n >= 2 {
                for pair in poly.vertices.windows(2) {
                    let [a, b] = pair else {
                        continue;
                    };
                    emit_lwpolyline_segment(drawing, &layer, &handle, *a, *b);
                }
                if poly.is_closed {
                    if let (Some(&first), Some(&last)) =
                        (poly.vertices.first(), poly.vertices.last())
                    {
                        emit_lwpolyline_segment(drawing, &layer, &handle, last, first);
                    }
                }
            }
        }
        EntityType::Polyline2D(poly) => {
            let layer = effective_layer(&poly.common.layer, inherited_layer);
            register_layer(&layer, drawing, layer_set);
            let handle = format_handle(poly.common.handle);
            if poly.vertices.len() >= 2 {
                for pair in poly.vertices.windows(2) {
                    let [a, b] = pair else {
                        continue;
                    };
                    emit_bulge_segment(
                        drawing,
                        &layer,
                        &handle,
                        Point::new(a.location.x, a.location.y),
                        Point::new(b.location.x, b.location.y),
                        a.bulge,
                    );
                }
                if poly.flags.is_closed() {
                    if let (Some(first), Some(last)) = (poly.vertices.first(), poly.vertices.last())
                    {
                        emit_bulge_segment(
                            drawing,
                            &layer,
                            &handle,
                            Point::new(last.location.x, last.location.y),
                            Point::new(first.location.x, first.location.y),
                            last.bulge,
                        );
                    }
                }
            }
        }
        EntityType::Polyline3D(poly) => {
            let layer = effective_layer(&poly.common.layer, inherited_layer);
            register_layer(&layer, drawing, layer_set);
            let handle = format_handle(poly.common.handle);
            if poly.vertices.len() >= 2 {
                for pair in poly.vertices.windows(2) {
                    let [a, b] = pair else {
                        continue;
                    };
                    emit_line_segment(
                        drawing,
                        &layer,
                        &handle,
                        Point::new(a.position.x, a.position.y),
                        Point::new(b.position.x, b.position.y),
                    );
                }
                if poly.flags.closed {
                    if let (Some(first), Some(last)) = (poly.vertices.first(), poly.vertices.last())
                    {
                        emit_line_segment(
                            drawing,
                            &layer,
                            &handle,
                            Point::new(last.position.x, last.position.y),
                            Point::new(first.position.x, first.position.y),
                        );
                    }
                }
            }
        }
        EntityType::Polyline(poly) => {
            let layer = effective_layer(&poly.common.layer, inherited_layer);
            register_layer(&layer, drawing, layer_set);
            let handle = format_handle(poly.common.handle);
            if poly.vertices.len() >= 2 {
                for pair in poly.vertices.windows(2) {
                    let [a, b] = pair else {
                        continue;
                    };
                    emit_line_segment(
                        drawing,
                        &layer,
                        &handle,
                        Point::new(a.location.x, a.location.y),
                        Point::new(b.location.x, b.location.y),
                    );
                }
                if poly.is_closed() {
                    if let (Some(first), Some(last)) = (poly.vertices.first(), poly.vertices.last())
                    {
                        emit_line_segment(
                            drawing,
                            &layer,
                            &handle,
                            Point::new(last.location.x, last.location.y),
                            Point::new(first.location.x, first.location.y),
                        );
                    }
                }
            }
        }
        EntityType::Leader(leader) => {
            let layer = effective_layer(&leader.common.layer, inherited_layer);
            register_layer(&layer, drawing, layer_set);
            let handle = format_handle(leader.common.handle);
            for pair in leader.vertices.windows(2) {
                let [a, b] = pair else {
                    continue;
                };
                emit_line_segment(
                    drawing,
                    &layer,
                    &handle,
                    Point::new(a.x, a.y),
                    Point::new(b.x, b.y),
                );
            }
        }
        EntityType::MultiLeader(ml) => {
            let layer = effective_layer(&ml.common.layer, inherited_layer);
            register_layer(&layer, drawing, layer_set);
            let handle = format_handle(ml.common.handle);
            for root in &ml.context.leader_roots {
                for line in &root.lines {
                    for pair in line.points.windows(2) {
                        let [a, b] = pair else {
                            continue;
                        };
                        emit_line_segment(
                            drawing,
                            &layer,
                            &handle,
                            Point::new(a.x, a.y),
                            Point::new(b.x, b.y),
                        );
                    }
                }
            }
            if ml.context.has_text_contents && !ml.context.text_string.trim().is_empty() {
                let cleaned = strip_mtext_formatting(&ml.context.text_string);
                if !cleaned.trim().is_empty() {
                    let mut e = DxfEntity::new("MTEXT", &layer, &handle);
                    e.start_x = Some(ml.context.text_location.x);
                    e.start_y = Some(ml.context.text_location.y);
                    e.set_attribute("text", &cleaned);
                    e.set_attribute("mtext_stripped", "1");
                    drawing.add_entity(e);
                }
            }
        }
        EntityType::Dimension(dim) => {
            let base = dim.base();
            let layer = effective_layer(&base.common.layer, inherited_layer);
            register_layer(&layer, drawing, layer_set);
            let raw_text = base
                .user_text
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(base.text.as_str())
                .trim();
            if !raw_text.is_empty() && raw_text != "<>" {
                let cleaned = strip_mtext_formatting(raw_text);
                if !cleaned.trim().is_empty() {
                    let mut e = DxfEntity::new("TEXT", &layer, &format_handle(base.common.handle));
                    e.start_x = Some(base.text_middle_point.x);
                    e.start_y = Some(base.text_middle_point.y);
                    e.set_attribute("text", &cleaned);
                    e.set_attribute("mtext_stripped", "1");
                    drawing.add_entity(e);
                }
            }
        }
        EntityType::Text(t) => {
            let layer = effective_layer(&t.common.layer, inherited_layer);
            register_layer(&layer, drawing, layer_set);
            let mut e = DxfEntity::new("TEXT", &layer, &format_handle(t.common.handle));
            e.start_x = Some(t.insertion_point.x);
            e.start_y = Some(t.insertion_point.y);
            e.set_attribute("text", &t.value);
            drawing.add_entity(e);
        }
        EntityType::MText(m) => {
            let layer = effective_layer(&m.common.layer, inherited_layer);
            register_layer(&layer, drawing, layer_set);
            let mut e = DxfEntity::new("MTEXT", &layer, &format_handle(m.common.handle));
            e.start_x = Some(m.insertion_point.x);
            e.start_y = Some(m.insertion_point.y);
            e.set_attribute("text", &strip_mtext_formatting(&m.value));
            e.set_attribute("mtext_stripped", "1");
            drawing.add_entity(e);
        }
        EntityType::AttributeEntity(attr) => {
            if !seen_attribs.insert(attrib_dedup_key(attr)) {
                return;
            }
            let layer = effective_layer(&attr.common.layer, inherited_layer);
            register_layer(&layer, drawing, layer_set);
            let mut e = DxfEntity::new("ATTRIB", &layer, &format_handle(attr.common.handle));
            e.start_x = Some(attr.insertion_point.x);
            e.start_y = Some(attr.insertion_point.y);
            e.set_attribute("tag", &attr.tag);
            e.set_attribute("value", &attr.value);
            drawing.add_entity(e);
        }
        EntityType::Insert(ins) => {
            let layer = effective_layer(&ins.common.layer, inherited_layer);
            register_layer(&layer, drawing, layer_set);

            let mut ins_entity =
                DxfEntity::new("INSERT", &layer, &format_handle(ins.common.handle));
            ins_entity.block_name = Some(ins.block_name.clone());
            ins_entity.start_x = Some(ins.insert_point.x);
            ins_entity.start_y = Some(ins.insert_point.y);
            drawing.add_entity(ins_entity);

            // Emite atributos ATTRIB ligados à instância INSERT em coordenadas WCS.
            for attr in &ins.attributes {
                if !seen_attribs.insert(attrib_dedup_key(attr)) {
                    continue;
                }
                let attr_layer = effective_layer(&attr.common.layer, Some(&layer));
                register_layer(&attr_layer, drawing, layer_set);
                let mut e =
                    DxfEntity::new("ATTRIB", &attr_layer, &format_handle(attr.common.handle));
                e.start_x = Some(attr.insertion_point.x);
                e.start_y = Some(attr.insertion_point.y);
                e.set_attribute("tag", &attr.tag);
                e.set_attribute("value", &attr.value);
                drawing.add_entity(e);
            }

            // Expande a definição do bloco em `BLOCKS` com transformações aplicadas pelo `acadrust`.
            if depth < MAX_BLOCK_DEPTH {
                let exploded = ins.explode_from_document(doc);
                for child in &exploded {
                    if matches!(child, EntityType::AttributeEntity(_)) {
                        continue;
                    }
                    emit_entity(
                        doc,
                        child,
                        Some(&layer),
                        depth + 1,
                        drawing,
                        layer_set,
                        seen_attribs,
                    );
                }
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_blocks_insert_and_attrib_with_acadrust() {
        let dxf = "\
  0
SECTION
  2
HEADER
  9
$ACADVER
  1
AC1015
  0
ENDSEC
  0
SECTION
  2
BLOCKS
  0
BLOCK
  8
0
  2
INST_BUBBLE
 70
0
 10
0.0
 20
0.0
 30
0.0
  3
INST_BUBBLE
  0
CIRCLE
  8
0
 10
0.0
 20
0.0
 40
12.0
  0
TEXT
  8
0
 10
2.0
 20
3.0
 40
2.5
  1
FT-101
  0
ENDBLK
  8
0
  0
ENDSEC
  0
SECTION
  2
ENTITIES
  0
INSERT
  5
1A
  8
INSTRUMENTS
 66
1
  2
INST_BUBBLE
 10
100.0
 20
200.0
 30
0.0
  0
ATTRIB
  5
1B
  8
0
 10
105.0
 20
205.0
 40
2.5
  1
PT-202
  2
TAG
  0
SEQEND
  0
LINE
  5
1C
  8
PROCESS
 10
0.0
 20
200.0
 11
100.0
 21
200.0
  0
ENDSEC
  0
EOF
";

        let drawing =
            parse_cad_bytes(dxf.as_bytes()).expect("parse_cad_bytes deve resolver BLOCKS");
        assert!(drawing.blocks.iter().any(|b| b == "INST_BUBBLE"));
        assert_eq!(drawing.insert_entities().len(), 1);

        // Verifica que o TEXT interno do bloco foi transformado para (102, 203) na camada INSTRUMENTS.
        let texts: Vec<_> = drawing
            .entities_by_type("TEXT")
            .into_iter()
            .filter(|e| e.text_content().as_deref() == Some("FT-101"))
            .collect();
        assert_eq!(texts.len(), 1);
        assert_eq!(texts[0].layer, "INSTRUMENTS");
        assert!((texts[0].start_x.unwrap_or(0.0) - 102.0).abs() < 1e-3);
        assert!((texts[0].start_y.unwrap_or(0.0) - 203.0).abs() < 1e-3);

        // Verifica que o ATTRIB anexado ao INSERT foi preservado.
        let attribs: Vec<_> = drawing
            .entities_by_type("ATTRIB")
            .into_iter()
            .filter(|e| e.text_content().as_deref() == Some("PT-202"))
            .collect();
        assert_eq!(attribs.len(), 1);
        assert_eq!(attribs[0].layer, "INSTRUMENTS");
    }

    #[test]
    fn detects_dwg_and_binary_dxf_signatures() {
        assert!(is_dwg_bytes(b"AC1032\x00\x00"));
        assert!(!is_dwg_bytes(b"  0\nSECTION\n"));
        assert!(is_binary_dxf_bytes(b"AutoCAD Binary DXF\r\n\x1a\x00"));
        assert!(!is_binary_dxf_bytes(b"  0\nSECTION\n"));
    }

    #[test]
    fn parses_synthetic_fpso_dxf_from_disk() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../exemplo_fpso/PID_FPSO_Topsides.dxf");
        let drawing = parse_cad_file(&path).expect("deve ler PID_FPSO_Topsides.dxf do disco");
        assert!(!drawing.entities.is_empty());
    }

    #[test]
    fn strips_autocad_mtext_formatting_codes() {
        assert_eq!(
            strip_mtext_formatting(r"{\fArial|b1;PIT-101}\P{\H0.7x;12.5~barg}"),
            "PIT-101\n12.5~barg"
        );
        assert_eq!(
            strip_mtext_formatting(r"{\C1;\LFT-202\l}\P\S1^2; in\~line"),
            "FT-202\n1/2 in line"
        );
    }

    #[test]
    fn flattens_arc_ellipse_spline_and_lwpolyline_bulge_with_kurbo() {
        let mut doc = CadDocument::new();

        let mut arc = acadrust::entities::Arc::new();
        arc.common.layer = "PIPING".into();
        arc.center = acadrust::Vector3::new(0.0, 0.0, 0.0);
        arc.radius = 20.0;
        arc.start_angle = 0.0;
        arc.end_angle = std::f64::consts::FRAC_PI_2;
        doc.add_entity(EntityType::Arc(arc)).expect("add arc");

        let mut ellipse = acadrust::entities::Ellipse::from_center_axes(
            acadrust::Vector3::new(100.0, 0.0, 0.0),
            acadrust::Vector3::new(30.0, 0.0, 0.0),
            0.5,
        );
        ellipse.common.layer = "VESSELS".into();
        doc.add_entity(EntityType::Ellipse(ellipse))
            .expect("add ellipse");

        let mut poly = acadrust::entities::LwPolyline::new();
        poly.common.layer = "ELBOWS".into();
        poly.vertices.push(acadrust::entities::LwVertex::with_bulge(
            acadrust::Vector2::new(0.0, 50.0),
            1.0, // 180° CCW semicircle
        ));
        poly.vertices
            .push(acadrust::entities::LwVertex::from_coords(40.0, 50.0));
        doc.add_entity(EntityType::LwPolyline(poly))
            .expect("add lwpolyline with bulge");

        let mut spline = acadrust::entities::Spline::new();
        spline.common.layer = "SIGNALS".into();
        spline.degree = 3;
        spline.control_points = vec![
            acadrust::Vector3::new(0.0, 100.0, 0.0),
            acadrust::Vector3::new(10.0, 125.0, 0.0),
            acadrust::Vector3::new(30.0, 75.0, 0.0),
            acadrust::Vector3::new(40.0, 100.0, 0.0),
        ];
        doc.add_entity(EntityType::Spline(spline))
            .expect("add spline");

        let drawing = convert_document(&doc);
        let piping = drawing
            .entities_by_type("LINE")
            .into_iter()
            .filter(|e| e.layer == "PIPING")
            .count();
        let vessels = drawing
            .entities_by_type("LINE")
            .into_iter()
            .filter(|e| e.layer == "VESSELS")
            .count();
        let elbows = drawing
            .entities_by_type("LINE")
            .into_iter()
            .filter(|e| e.layer == "ELBOWS")
            .count();
        let signals = drawing
            .entities_by_type("LINE")
            .into_iter()
            .filter(|e| e.layer == "SIGNALS")
            .count();

        assert!(
            piping >= 3,
            "ARC must flatten to multiple chord segments, got {piping}"
        );
        assert!(
            vessels >= 8,
            "ELLIPSE must flatten to multiple segments, got {vessels}"
        );
        assert!(
            elbows >= 4,
            "LWPOLYLINE with bulge=1.0 must flatten to arc segments, got {elbows}"
        );
        assert!(
            signals >= 4,
            "Cubic SPLINE must flatten to multiple segments, got {signals}"
        );
    }
}
