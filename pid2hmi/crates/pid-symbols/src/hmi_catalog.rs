//! Catalogo de shapes HMI (DDS Honeywell, Secao 10) e tokens visuais (Secao 6.1.1).
//!
//! Fonte: Safari.pdf (doc. 4103-50-6200-G18-0007-001 rev AB1).
//! Dados em data/safari_hmi_catalog.yaml. Nao foi compilado nem testado.

use std::io::{Error, ErrorKind};
use std::path::Path;

use serde::{Deserialize, Serialize};

const EMBEDDED: &str = include_str!("../data/safari_hmi_catalog.yaml");

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HmiShapeDef {
    pub section: String,
    pub page: u32,
    pub name: String,
    pub system: String,
    /// Ids das familias S01-S43 do dicionario ISA relacionadas a este shape.
    #[serde(default)]
    pub families: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct CatalogFile {
    #[serde(default)]
    source_note: String,
    shapes: Vec<HmiShapeDef>,
    design_tokens: serde_yaml::Value,
}

#[derive(Debug, Clone)]
pub struct HmiCatalog {
    source_note: String,
    shapes: Vec<HmiShapeDef>,
    tokens: serde_yaml::Value,
}

impl HmiCatalog {
    /// Catalogo embutido no binario.
    pub fn embedded() -> Self {
        Self::from_yaml_str(EMBEDDED).expect("catalogo HMI embutido invalido")
    }

    pub fn from_yaml_str(text: &str) -> Result<Self, Error> {
        let file: CatalogFile = serde_yaml::from_str(text)
            .map_err(|e| Error::new(ErrorKind::InvalidData, e.to_string()))?;
        Ok(Self {
            source_note: file.source_note,
            shapes: file.shapes,
            tokens: file.design_tokens,
        })
    }

    pub fn load_yaml(path: &Path) -> Result<Self, Error> {
        let text = std::fs::read_to_string(path)?;
        Self::from_yaml_str(&text)
    }

    pub fn source_note(&self) -> &str {
        &self.source_note
    }

    pub fn iter(&self) -> impl Iterator<Item = &HmiShapeDef> {
        self.shapes.iter()
    }

    pub fn len(&self) -> usize {
        self.shapes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.shapes.is_empty()
    }

    /// Busca por numero de secao (ex: "10.5.6"). Secoes combinadas ("10.8.9/10.8.10") casam por parte.
    pub fn find_by_section(&self, section: &str) -> Option<&HmiShapeDef> {
        self.shapes
            .iter()
            .find(|s| s.section.split('/').any(|p| p == section))
    }

    pub fn by_system(&self, system: &str) -> Vec<&HmiShapeDef> {
        self.shapes
            .iter()
            .filter(|s| s.system.eq_ignore_ascii_case(system))
            .collect()
    }

    /// Shapes ligados a uma familia do dicionario (ex: "S07").
    pub fn by_family(&self, family: &str) -> Vec<&HmiShapeDef> {
        self.shapes
            .iter()
            .filter(|s| s.families.iter().any(|f| f == family))
            .collect()
    }

    /// Largura em pixels de um tipo de linha (main_process, utility_non_main, instrument_signal).
    pub fn line_width_px(&self, kind: &str) -> Option<u64> {
        self.tokens["lines"][kind]["width_px"].as_u64()
    }

    /// Cor RGB de um token (ex: "alarm_urgent").
    pub fn color_rgb(&self, name: &str) -> Option<[u8; 3]> {
        let seq = self.tokens["colors_rgb"][name].as_sequence()?;
        if seq.len() != 3 {
            return None;
        }
        let mut out = [0u8; 3];
        for (i, v) in seq.iter().enumerate() {
            out[i] = u8::try_from(v.as_u64()?).ok()?;
        }
        Some(out)
    }

    /// Significado de uma abreviatura do DDS (MOS, MSUO, ASUO, SUO).
    pub fn abbreviation(&self, key: &str) -> Option<&str> {
        self.tokens["abbreviations"][key].as_str()
    }

    /// Elementos que o DDS manda omitir da HMI, salvo necessidade.
    pub fn omit_unless_needed(&self) -> Vec<&str> {
        self.tokens["omit_unless_needed"]
            .as_sequence()
            .map(|s| s.iter().filter_map(|v| v.as_str()).collect())
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogo_embutido_tem_79_shapes() {
        assert_eq!(HmiCatalog::embedded().len(), 79);
    }

    #[test]
    fn busca_por_secao_inclusive_combinada() {
        let c = HmiCatalog::embedded();
        let asuo = c.find_by_section("10.5.6").expect("10.5.6");
        assert!(asuo.name.contains("ASUO"));
        assert_eq!(asuo.page, 252);
        let borboleta = c.find_by_section("10.8.10").expect("10.8.10");
        assert_eq!(borboleta.section, "10.8.9/10.8.10");
        assert!(c.find_by_section("99.9").is_none());
    }

    #[test]
    fn filtros_por_sistema_e_familia() {
        let c = HmiCatalog::embedded();
        assert!(c.by_system("fgs").iter().all(|s| s.system == "FGS"));
        let sdv = c.by_family("S07");
        assert_eq!(sdv.len(), 2);
        assert!(c.by_family("S13").iter().any(|s| s.section == "10.8.9/10.8.10"));
    }

    #[test]
    fn tokens_visuais() {
        let c = HmiCatalog::embedded();
        assert_eq!(c.line_width_px("main_process"), Some(3));
        assert_eq!(c.line_width_px("instrument_signal"), Some(1));
        assert_eq!(c.color_rgb("alarm_urgent"), Some([238, 49, 36]));
        assert_eq!(c.color_rgb("display_background"), Some([192, 192, 192]));
        assert!(c.color_rgb("inexistente").is_none());
        assert_eq!(c.abbreviation("MOS"), Some("Maintenance Override Switch"));
        assert_eq!(c.omit_unless_needed().len(), 4);
    }
}
