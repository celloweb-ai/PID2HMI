//! Mapeamento de alvos (PI Vision, Rapid SCADA, JointJS).

pub struct TargetMapping {
    pub name: String,
    pub format: String,
}

impl TargetMapping {
    pub fn new(name: &str, format: &str) -> Self {
        TargetMapping {
            name: name.to_string(),
            format: format.to_string(),
        }
    }
}
