//! Entidades DXF (LINE, CIRCLE, INSERT, ATTRIB, etc.).

#[derive(Debug, Clone)]
pub struct DxfEntity {
    pub r#type: String,
    pub layer: String,
    pub handle: String,
    pub attributes: Vec<(String, String)>,
    pub start_x: Option<f64>,
    pub start_y: Option<f64>,
    pub end_x: Option<f64>,
    pub end_y: Option<f64>,
    pub center_x: Option<f64>,
    pub center_y: Option<f64>,
    pub radius: Option<f64>,
    pub block_name: Option<String>,
}

impl DxfEntity {
    pub fn new(r#type: &str, layer: &str, handle: &str) -> Self {
        DxfEntity {
            r#type: r#type.to_string(),
            layer: layer.to_string(),
            handle: handle.to_string(),
            attributes: Vec::new(),
            start_x: None,
            start_y: None,
            end_x: None,
            end_y: None,
            center_x: None,
            center_y: None,
            radius: None,
            block_name: None,
        }
    }

    pub fn set_attribute(&mut self, key: &str, value: &str) {
        self.attributes.push((key.to_string(), value.to_string()));
    }

    pub fn get_attribute(&self, key: &str) -> Option<&String> {
        self.attributes.iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v)
    }
}
