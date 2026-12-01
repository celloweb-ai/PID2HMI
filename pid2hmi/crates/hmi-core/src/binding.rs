//! Vinculacao de elementos a tags.

pub struct Binding {
    pub element_id: String,
    pub tag: String,
}

impl Binding {
    pub fn new(element_id: &str, tag: &str) -> Self {
        Binding {
            element_id: element_id.to_string(),
            tag: tag.to_string(),
        }
    }
}
