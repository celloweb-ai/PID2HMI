//! Parser de arquivos DXF ASCII.
//!
//! O formato DXF usa pares de codigo de grupo e valor. Cada entidade
//! comeca com o codigo 0 seguido do tipo da entidade.

use crate::drawing::Drawing;
use crate::entity::DxfEntity;
use crate::error::DxfError;
use crate::Result;

/// Par codigo de grupo + valor extraido do DXF.
#[derive(Debug, Clone)]
struct DxfPair {
    code: i32,
    value: String,
}

/// Lê o conteúdo de um arquivo DXF ASCII e retorna um Drawing.
pub fn parse_dxf(content: &str) -> Result<Drawing> {
    let pairs = parse_pairs(content)?;
    let mut drawing = Drawing::new();

    let mut i = 0;
    while i < pairs.len() {
        let pair = &pairs[i];

        if pair.code == 0 {
            let entity_type = pair.value.as_str();

            match entity_type {
                "SECTION" | "ENDSEC" | "EOF" | "TABLE" | "ENDTAB" | "BLOCK" | "ENDBLK" => {
                    i += 1;
                    continue;
                }
                "LINE" | "CIRCLE" | "INSERT" | "ATTRIB" | "TEXT" | "MTEXT" => {
                    let entity = parse_entity(&pairs, i)?;
                    drawing.add_entity(entity);
                    // Avanca para o proximo par; os pares restantes da entidade
                    // (codigo diferente de 0) sao pulados pelo incremento do fim do laco.
                    i += 1;
                    continue;
                }
                _ => {
                    i += 1;
                    continue;
                }
            }
        }

        i += 1;
    }

    Ok(drawing)
}

fn parse_pairs(content: &str) -> Result<Vec<DxfPair>> {
    let lines: Vec<&str> = content.lines().collect();
    let mut pairs = Vec::new();
    let mut i = 0;

    while i < lines.len() {
        let code_line = lines[i].trim();
        if code_line.is_empty() {
            i += 1;
            continue;
        }

        let code: i32 = code_line.parse()
            .map_err(|_| DxfError::UnexpectedGroupCode(0))?;

        i += 1;
        if i >= lines.len() {
            return Err(DxfError::UnexpectedEof);
        }

        let value = lines[i].trim().to_string();
        i += 1;

        pairs.push(DxfPair { code, value });
    }

    Ok(pairs)
}

fn parse_entity(pairs: &[DxfPair], index: usize) -> Result<DxfEntity> {
    let type_pair = &pairs[index];
    let entity_type = type_pair.value.clone();
    let mut index = index + 1;

    let mut entity = DxfEntity::new(&entity_type, "0", "");

    while index < pairs.len() {
        let pair = &pairs[index];

        if pair.code == 0 {
            break;
        }

        match pair.code {
            8 => { entity.layer = pair.value.clone(); }
            5 => { entity.handle = pair.value.clone(); }
            10 => { entity.start_x = Some(pair.value.parse().unwrap_or(0.0)); entity.center_x = entity.start_x; }
            20 => { entity.start_y = Some(pair.value.parse().unwrap_or(0.0)); entity.center_y = entity.start_y; }
            11 => { entity.end_x = Some(pair.value.parse().unwrap_or(0.0)); }
            21 => { entity.end_y = Some(pair.value.parse().unwrap_or(0.0)); }
            40 => { entity.radius = Some(pair.value.parse().unwrap_or(0.0)); }
            2 => { if entity.r#type == "INSERT" { entity.block_name = Some(pair.value.clone()); } else if entity.r#type == "ATTRIB" { entity.set_attribute("tag", &pair.value); } }
            1 => { if entity.r#type == "ATTRIB" { entity.set_attribute("value", &pair.value); } }
            _ => {}
        }

        index += 1;
    }

    Ok(entity)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIMPLE_DXF: &str = r"  0
SECTION
  2
HEADER
  9
$ACADVER
  1
AC1032
  0
ENDSEC
  0
SECTION
  2
ENTITIES
  0
LINE
  8
PROCESS
  10
100.0
  20
200.0
  11
300.0
  21
200.0
  0
CIRCLE
  8
INSTRUMENTS
  10
150.0
  20
200.0
  40
5.0
  0
INSERT
  8
INSTRUMENTS
  10
150.0
  20
200.0
  2
FT-101
  0
ENDSEC
  0
EOF
";

    #[test]
    fn test_parse_simple_dxf() {
        let drawing = parse_dxf(SIMPLE_DXF).expect("Deve parsear DXF simples");
        assert_eq!(drawing.entities.len(), 3);
        assert_eq!(drawing.entities_by_type("LINE").len(), 1);
        assert_eq!(drawing.entities_by_type("CIRCLE").len(), 1);
        assert_eq!(drawing.entities_by_type("INSERT").len(), 1);
    }

    #[test]
    fn test_parse_line_coordinates() {
        let drawing = parse_dxf(SIMPLE_DXF).expect("Deve parsear DXF");
        let line = &drawing.entities[0];
        assert_eq!(line.r#type, "LINE");
        assert_eq!(line.layer, "PROCESS");
        assert_eq!(line.start_x, Some(100.0));
        assert_eq!(line.start_y, Some(200.0));
        assert_eq!(line.end_x, Some(300.0));
        assert_eq!(line.end_y, Some(200.0));
    }

    #[test]
    fn test_parse_circle() {
        let drawing = parse_dxf(SIMPLE_DXF).expect("Deve parsear DXF");
        let circle = &drawing.entities[1];
        assert_eq!(circle.r#type, "CIRCLE");
        assert_eq!(circle.layer, "INSTRUMENTS");
        assert_eq!(circle.center_x, Some(150.0));
        assert_eq!(circle.center_y, Some(200.0));
        assert_eq!(circle.radius, Some(5.0));
    }

    #[test]
    fn test_parse_insert() {
        let drawing = parse_dxf(SIMPLE_DXF).expect("Deve parsear DXF");
        let insert = &drawing.entities[2];
        assert_eq!(insert.r#type, "INSERT");
        assert_eq!(insert.block_name, Some("FT-101".to_string()));
    }

    #[test]
    fn test_parse_entidade_no_fim_sem_eof() {
        let dxf = "  0\nLINE\n  8\nPROCESS\n  10\n1.0\n  20\n2.0\n";
        let drawing = parse_dxf(dxf).expect("Deve parsear DXF truncado");
        assert_eq!(drawing.entities.len(), 1);
    }

    #[test]
    fn test_parse_varias_entidades_seguidas() {
        let dxf = "  0\nLINE\n  0\nLINE\n  0\nCIRCLE\n";
        let drawing = parse_dxf(dxf).expect("Deve parsear DXF");
        assert_eq!(drawing.entities.len(), 3);
    }

    #[test]
    fn test_parse_conteudo_vazio() {
        let drawing = parse_dxf("").expect("Deve aceitar conteudo vazio");
        assert!(drawing.entities.is_empty());
    }
}
