//! Resolucao de blocos aninhados no DXF.

pub struct BlockResolver;

impl BlockResolver {
    pub fn new() -> Self {
        BlockResolver
    }

    pub fn resolve_block(&self, _name: &str) -> Option<String> {
        None
    }
}
