//! Catalogo de shapes HMI (DDS Honeywell, Secao 10) e tokens visuais (Secao 6.1.1).
//!
//! Fonte: DDS HMI (DOC-DDS-HMI rev AB1).
//! Dados em data/hmi_catalog.yaml. Nao foi compilado nem testado.

use std::io::{Error, ErrorKind};
use std::path::Path;

use serde::{Deserialize, Serialize};

const EMBEDDED: &str = include_str!("../data/hmi_catalog.yaml");

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HmiShapeDef {
    pub section: String,
    pub page: u32,
    pub name: String,
    pub system: String,
    /// Sistemas adicionais que usam o mesmo shape ("Common for SIS & FGS").
    #[serde(default)]
    pub also_systems: Vec<String>,
    /// Ids das familias S01-S43 do dicionario ISA relacionadas a este shape.
    #[serde(default)]
    pub families: Vec<String>,
    /// Subconjunto de `families` que a relacao de simbolos nao cita (vinculo inferido).
    #[serde(default)]
    pub inferred_families: Vec<String>,
    /// Arquivos .sha citados no DDS (preenchido so para 10.5 e 10.6).
    #[serde(default)]
    pub shape_files: Vec<String>,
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
    /// Versao falivel do catalogo embutido no binario.
    pub fn try_embedded() -> Result<Self, Error> {
        Self::from_yaml_str(EMBEDDED)
    }

    /// Catalogo embutido no binario.
    #[allow(
        clippy::expect_used,
        reason = "YAML embutido validado pelo teste embedded_catalog_always_parses"
    )]
    pub fn embedded() -> Self {
        Self::try_embedded().expect("catalogo HMI embutido invalido")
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

    /// Shapes de um sistema, inclusive os compartilhados (`also_systems`).
    pub fn by_system(&self, system: &str) -> Vec<&HmiShapeDef> {
        self.shapes
            .iter()
            .filter(|s| {
                s.system.eq_ignore_ascii_case(system)
                    || s.also_systems
                        .iter()
                        .any(|a| a.eq_ignore_ascii_case(system))
            })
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
        self.tokens
            .get("lines")?
            .get(kind)?
            .get("width_px")?
            .as_u64()
    }

    /// Cor RGB de um token (ex: "alarm_urgent").
    pub fn color_rgb(&self, name: &str) -> Option<[u8; 3]> {
        let seq = self.tokens.get("colors_rgb")?.get(name)?.as_sequence()?;
        let [r, g, b] = seq.as_slice() else {
            return None;
        };
        Some([
            u8::try_from(r.as_u64()?).ok()?,
            u8::try_from(g.as_u64()?).ok()?,
            u8::try_from(b.as_u64()?).ok()?,
        ])
    }

    /// Significado de uma abreviatura do DDS (MOS, MSUO, ASUO, SUO).
    pub fn abbreviation(&self, key: &str) -> Option<&str> {
        self.tokens.get("abbreviations")?.get(key)?.as_str()
    }

    /// Elementos que o DDS manda omitir da HMI, salvo necessidade.
    pub fn omit_unless_needed(&self) -> Vec<&str> {
        self.tokens
            .get("omit_unless_needed")
            .and_then(|v| v.as_sequence())
            .map(|s| s.iter().filter_map(|v| v.as_str()).collect())
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogo_embutido_tem_80_shapes() {
        assert_eq!(HmiCatalog::embedded().len(), 80);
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
        assert!(c
            .by_family("S13")
            .iter()
            .any(|s| s.section == "10.8.9/10.8.10"));
    }

    #[test]
    fn soft_cap_sem_familia_e_il_com_s34() {
        let c = HmiCatalog::embedded();
        assert!(c
            .find_by_section("10.3.12")
            .expect("10.3.12")
            .families
            .is_empty());
        assert_eq!(
            c.find_by_section("10.3.13").expect("10.3.13").families,
            vec!["S34".to_string()]
        );
    }

    #[test]
    fn causa_e_efeito_na_s34_e_grades_sem_familia() {
        let c = HmiCatalog::embedded();
        for sec in ["10.5.2", "10.5.3", "10.5.8", "10.6.2", "10.6.3"] {
            let s = c.find_by_section(sec).expect(sec);
            assert!(s.families.iter().any(|f| f == "S34"), "{}", sec);
        }
        for sec in ["10.5.1", "10.6.1"] {
            assert!(
                c.find_by_section(sec).expect(sec).families.is_empty(),
                "{}",
                sec
            );
        }
    }

    #[test]
    fn shapes_comuns_sis_fgs_e_arquivos() {
        let c = HmiCatalog::embedded();
        let fgs_ce: Vec<&str> = c
            .by_system("FGS-CE")
            .iter()
            .map(|s| s.section.as_str())
            .collect();
        for sec in ["10.5.3", "10.5.4", "10.5.7", "10.5.9", "10.6.1"] {
            assert!(fgs_ce.contains(&sec), "{}", sec);
        }
        assert_eq!(
            c.find_by_section("10.5.4")
                .expect("10.5.4")
                .shape_files
                .len(),
            3
        );
        assert_eq!(
            c.find_by_section("10.6.4").expect("10.6.4").shape_files,
            vec!["FGS_VotingTxt_lib_h_pi_02.sha".to_string()]
        );
    }

    #[test]
    fn vinculos_inferidos_marcados() {
        let c = HmiCatalog::embedded();
        assert_eq!(
            c.find_by_section("10.8.2")
                .expect("10.8.2")
                .inferred_families,
            vec!["S26".to_string(), "S34".to_string()]
        );
        assert!(c
            .find_by_section("10.2.5")
            .expect("10.2.5")
            .inferred_families
            .is_empty());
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

    #[test]
    fn embedded_catalog_always_parses() {
        let parsed = HmiCatalog::try_embedded().expect("catalogo embutido deve fazer parse");
        assert!(!parsed.is_empty());
        assert_eq!(parsed.len(), HmiCatalog::embedded().len());
    }
}
