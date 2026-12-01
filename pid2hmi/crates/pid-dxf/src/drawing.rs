//! Representacao do desenho DXF.

use crate::entity::DxfEntity;

pub struct Drawing {
    pub entities: Vec<DxfEntity>,
    pub layers: Vec<String>,
    pub blocks: Vec<String>,
}

impl Drawing {
    pub fn new() -> Self {
        Drawing {
            entities: Vec::new(),
            layers: Vec::new(),
            blocks: Vec::new(),
        }
    }
}
