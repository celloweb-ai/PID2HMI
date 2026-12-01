//! Resolucao de blocos aninhados no DXF.

use crate::entity::DxfEntity;

pub struct BlockResolver {
    blocks: std::collections::HashMap<String, Vec<DxfEntity>>,
}

impl BlockResolver {
    pub fn new() -> Self {
        BlockResolver {
            blocks: std::collections::HashMap::new(),
        }
    }

    pub fn register_block(&mut self, name: &str, entities: Vec<DxfEntity>) {
        self.blocks.insert(name.to_string(), entities);
    }

    pub fn resolve_block(&self, name: &str) -> Option<&Vec<DxfEntity>> {
        self.blocks.get(name)
    }

    pub fn expand_insert(&self, insert: &DxfEntity) -> Option<Vec<DxfEntity>> {
        let block_name = insert.block_name.as_ref()?;
        self.resolve_block(block_name).cloned()
    }
}

impl Default for BlockResolver {
    fn default() -> Self {
        Self::new()
    }
}
