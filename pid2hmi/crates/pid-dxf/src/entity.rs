//! Entidades DXF (LINE, CIRCLE, INSERT, ATTRIB, etc.).

#[derive(Debug, Clone)]
pub struct DxfEntity {
    pub r#type: String,
    pub layer: String,
    pub handle: String,
    pub attributes: Vec<(String, String)>
}

impl DxfEntity {
    pub fn new(r#type: &str, layer: &str, handle: &str) -> Self {
        DxfEntity {
            r#type: r#type.to_string(),
            layer: layer.to_string(),
            handle: handle.to_string(),
            attributes: Vec::new(),
        }
    }
}
