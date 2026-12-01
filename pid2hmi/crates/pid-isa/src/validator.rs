//! Validacao de tags conforme a norma ISA-5.1.

use crate::tag::IsaTag;

pub fn validate_tag(tag: &IsaTag) -> Result<(), String> {
    if tag.measured_variable.is_empty() {
        return Err(format!("tag invalida: variavel medida vazia em {}", tag.raw));
    }
    Ok(())
}
