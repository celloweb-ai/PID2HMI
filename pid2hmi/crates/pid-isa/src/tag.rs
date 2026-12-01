//! Estrutura da tag ISA-5.1.

#[derive(Debug, Clone, PartialEq)]
pub struct IsaTag {
    pub measured_variable: String,
    pub modifier: String,
    pub suffix: String,
    pub raw: String,
}

impl IsaTag {
    pub fn full_code(&self) -> String {
        format!("{}{}-{}", self.measured_variable, self.modifier, self.suffix)
    }
}
