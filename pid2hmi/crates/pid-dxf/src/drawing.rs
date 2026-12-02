//! Representacao do desenho DXF.

use crate::entity::DxfEntity;

pub struct Drawing {
    pub entities: Vec<DxfEntity>,
    pub layers: Vec<String>,
    pub blocks: Vec<String>,
    pub header_version: Option<String>,
}

impl Default for Drawing {
    fn default() -> Self {
        Self::new()
    }
}

impl Drawing {
    pub fn new() -> Self {
        Drawing {
            entities: Vec::new(),
            layers: Vec::new(),
            blocks: Vec::new(),
            header_version: None,
        }
    }

    pub fn add_entity(&mut self, entity: DxfEntity) {
        self.entities.push(entity);
    }

    pub fn entities_by_layer(&self, layer: &str) -> Vec<&DxfEntity> {
        self.entities.iter().filter(|e| e.layer == layer).collect()
    }

    pub fn entities_by_type(&self, r#type: &str) -> Vec<&DxfEntity> {
        self.entities
            .iter()
            .filter(|e| e.r#type == r#type)
            .collect()
    }

    pub fn insert_entities(&self) -> Vec<&DxfEntity> {
        self.entities_by_type("INSERT")
    }
}
