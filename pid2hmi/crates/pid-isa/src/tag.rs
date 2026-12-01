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

pub fn parse_tag(input: &str) -> Result<IsaTag, IsaError> {
    let re = regex::Regex::new(r"^([A-Z]{1,2})([A-Z]*)-?(\d+)$")
        .map_err(|e| IsaError::Regex(e.to_string()))?;
    let caps = re.captures(input).ok_or_else(|| IsaError::InvalidTag(input.to_string()))?;
    Ok(IsaTag {
        measured_variable: caps[1].to_string(),
        modifier: caps.get(2).map_or("".to_string(), |m| m.as_str().to_string()),
        suffix: caps[3].to_string(),
        raw: input.to_string(),
    })
}
