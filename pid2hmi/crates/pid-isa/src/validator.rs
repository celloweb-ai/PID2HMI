//! Validacao de tags conforme a norma ISA-5.1.

use crate::tag::IsaTag;

pub fn validate_tag(tag: &IsaTag) -> Result<(), IsaError> {
    if tag.measured_variable.is_empty() {
        return Err(IsaError::InvalidTag(tag.raw.clone()));
    }
    Ok(())
}
