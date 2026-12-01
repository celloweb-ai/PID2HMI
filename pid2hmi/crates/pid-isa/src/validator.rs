//! Validacao de tags conforme a norma ISA-5.1.

use crate::tag::IsaTag;
use crate::IsaError;

pub fn validate_tag(tag: &IsaTag) -> Result<(), IsaError> {
    if tag.measured_variable.is_empty() {
        return Err(IsaError::InvalidTag(tag.raw.clone()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tag::parse_tag;

    #[test]
    fn aceita_tag_valida() {
        let tag = parse_tag("FT-101").expect("tag valida");
        assert!(validate_tag(&tag).is_ok());
    }

    #[test]
    fn rejeita_variavel_medida_vazia() {
        let tag = IsaTag {
            measured_variable: String::new(),
            modifier: String::new(),
            suffix: "1".to_string(),
            raw: "-1".to_string(),
        };
        assert!(validate_tag(&tag).is_err());
    }
}
