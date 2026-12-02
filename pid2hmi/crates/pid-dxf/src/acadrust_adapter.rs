//! Adaptador industrial DXF (ASCII/Binário) e DWG usando `acadrust 0.6.9` (MPL-2.0)
//! como dependência não modificada, com leitura via `memmap2` e resolução de `BLOCKS`/`INSERT`/`ATTRIB`.

use crate::drawing::Drawing;
use crate::entity::DxfEntity;
use crate::error::DxfError;
use crate::parser;
use crate::Result;
use acadrust::{CadDocument, DwgReader, DxfReader, DxfReaderConfiguration, EntityType};
use std::collections::HashSet;
use std::fs::File;
use std::io::Cursor;
use std::path::Path;

const MAX_BLOCK_DEPTH: usize = 8;
const DWG_MAGIC_PREFIX: &[u8; 4] = b"AC10";
const BINARY_DXF_SENTINEL: &[u8] = b"AutoCAD Binary DXF";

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

/// Lê um arquivo CAD (`.dxf` ASCII/Binário ou `.dwg`) do disco usando `memmap2` para
/// suportar P&IDs industriais grandes com baixo consumo de memória.
pub fn parse_cad_file(path: &Path) -> Result<Drawing> {
    let file = File::open(path).map_err(|e| DxfError::ReadError(e.to_string()))?;
    let meta = file
        .metadata()
        .map_err(|e| DxfError::ReadError(e.to_string()))?;
    if meta.len() == 0 {
        return Ok(Drawing::new());
    }

    // SAFETY: O mapeamento somente-leitura (`Mmap::map`) assume que o arquivo não é truncado
    // concorrentemente durante a leitura; é o padrão industrial do `memmap2` para parsers CAD.
    let mmap = unsafe { memmap2::Mmap::map(&file) }
        .map_err(|e| DxfError::ReadError(format!("falha ao mapear arquivo CAD via mmap: {e}")))?;
    let bytes: &[u8] = &mmap;

    if is_dwg_bytes(bytes) {
        let mut reader = DwgReader::from_mmap(path)
            .map_err(|e| DxfError::ReadError(format!("falha ao abrir DWG: {e}")))?;
        let doc = reader
            .read()
            .map_err(|e| DxfError::ReadError(format!("falha ao ler DWG: {e}")))?;
        return Ok(convert_document(&doc));
    }

    parse_cad_bytes(bytes)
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

    // DXF ASCII: se houver seções estruturadas (`SECTION`), prioriza `acadrust` (com suporte
    // completo a `BLOCKS`, `INSERT`, `ATTRIB`, `LWPOLYLINE`, code pages e failsafe).
    let text = String::from_utf8_lossy(bytes);
    if has_dxf_section_structure(&text) {
        let cursor = Cursor::new(bytes.to_vec());
        let config = DxfReaderConfiguration {
            failsafe: true,
            ..DxfReaderConfiguration::default()
        };
        if let Ok(reader) = DxfReader::from_reader(cursor) {
            if let Ok(doc) = reader.with_configuration(config).read() {
                let converted = convert_document(&doc);
                if !converted.entities.is_empty() || !converted.blocks.is_empty() {
                    return Ok(converted);
                }
            }
        }
    }

    // Fallback seguro para fragmentos mínimos de DXF ASCII (ex.: snippets sintéticos sem SECTION).
    parser::parse_dxf(&text)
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
                    let mut e = DxfEntity::new("LINE", &layer, &handle);
                    e.start_x = Some(a.location.x);
                    e.start_y = Some(a.location.y);
                    e.end_x = Some(b.location.x);
                    e.end_y = Some(b.location.y);
                    drawing.add_entity(e);
                }
                if poly.is_closed {
                    if let (Some(first), Some(last)) = (poly.vertices.first(), poly.vertices.last())
                    {
                        let mut e = DxfEntity::new("LINE", &layer, &handle);
                        e.start_x = Some(last.location.x);
                        e.start_y = Some(last.location.y);
                        e.end_x = Some(first.location.x);
                        e.end_y = Some(first.location.y);
                        drawing.add_entity(e);
                    }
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
            e.set_attribute("text", &m.value);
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
    fn parses_synthetic_fpso_dxf_via_mmap() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../exemplo_fpso/PID_FPSO_Topsides.dxf");
        let drawing = parse_cad_file(&path).expect("deve ler PID_FPSO_Topsides.dxf via mmap");
        assert!(!drawing.entities.is_empty());
    }
}
