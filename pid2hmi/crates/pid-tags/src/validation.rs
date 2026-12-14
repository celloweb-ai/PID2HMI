//! Validação de registros de tags, unidades e consistência de limites de alarme.

use crate::error::{Result, TagDbError};
use crate::model::{AlarmLimit, AlarmLimits, TagRecord};

/// Configuração das regras de validação aplicadas na importação e edição manual.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ValidationConfig {
    /// Exige unidade de engenharia preenchida quando o tag possui limites numéricos de alarme.
    pub require_unit_for_numeric_alarms: bool,
    /// Exige unidade de engenharia obrigatória para todos os tags ativos.
    pub require_unit_always: bool,
}

impl Default for ValidationConfig {
    fn default() -> Self {
        Self {
            require_unit_for_numeric_alarms: true,
            require_unit_always: false,
        }
    }
}

/// Gera a chave canônica única de um tag (sem espaços nas extremidades, em maiúsculas).
pub fn canonical_tag_key(tag: &str) -> String {
    tag.trim().to_uppercase()
}

/// Valida a consistência estrita entre todos os limites numéricos de alarme presentes:
/// `LL < L < H < HH`.
///
/// Limites marcados apenas como `AlarmLimit::Configured` (`"X"`) ou ausentes (`None`)
/// são ignorados na comparação numérica, mas todos os pares numéricos presentes
/// devem obedecer estritamente à ordem crescente.
pub fn validate_alarm_consistency(alarms: &AlarmLimits) -> Result<()> {
    let ordered: [(&str, Option<f64>); 4] = [
        ("LL", alarms.ll.as_ref().and_then(AlarmLimit::as_number)),
        ("L", alarms.l.as_ref().and_then(AlarmLimit::as_number)),
        ("H", alarms.h.as_ref().and_then(AlarmLimit::as_number)),
        ("HH", alarms.hh.as_ref().and_then(AlarmLimit::as_number)),
    ];

    for (name, val) in ordered {
        if let Some(v) = val {
            if !v.is_finite() {
                return Err(TagDbError::Validation(format!(
                    "limite de alarme {name} não é um número finito"
                )));
            }
        }
    }

    let present: Vec<(&str, f64)> = ordered
        .into_iter()
        .filter_map(|(name, opt)| opt.map(|v| (name, v)))
        .collect();

    for pair in present.windows(2) {
        let [(low_name, low_val), (high_name, high_val)] = pair else {
            continue;
        };
        if low_val.total_cmp(high_val) != std::cmp::Ordering::Less {
            return Err(TagDbError::Validation(format!(
                "inconsistência de alarmes: {low_name} ({low_val}) deve ser estritamente menor que {high_name} ({high_val}) [regra LL < L < H < HH]"
            )));
        }
    }

    Ok(())
}

/// Valida um `TagRecord` completo (tag obrigatório, unidade quando aplicável e consistência de alarmes).
pub fn validate_tag_record(record: &TagRecord, config: &ValidationConfig) -> Result<()> {
    let tag = record.tag.trim();
    if tag.is_empty() {
        return Err(TagDbError::Validation(
            "campo Tag é obrigatório".to_string(),
        ));
    }
    if tag.chars().count() > 128 {
        return Err(TagDbError::Validation(format!(
            "tag '{tag}' excede o limite de 128 caracteres"
        )));
    }
    if tag.chars().any(|c| c.is_control()) {
        return Err(TagDbError::Validation(format!(
            "tag '{tag}' contém caracteres de controle inválidos"
        )));
    }

    let unit = record.engineering_unit.trim();
    if config.require_unit_always && unit.is_empty() {
        return Err(TagDbError::Validation(format!(
            "unidade de engenharia é obrigatória para o tag '{tag}'"
        )));
    }
    if config.require_unit_for_numeric_alarms && record.alarms.has_numeric() && unit.is_empty() {
        return Err(TagDbError::Validation(format!(
            "unidade de engenharia é obrigatória quando há limites numéricos de alarme (tag '{tag}')"
        )));
    }

    validate_alarm_consistency(&record.alarms)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{AlarmLimits, TagStatus};

    #[test]
    fn tag_length_limit_counts_unicode_chars_not_utf8_bytes() {
        let accented_128: String = "Ã".repeat(128);
        assert!(accented_128.len() > 128, "UTF-8 byte length exceeds 128");
        let rec_ok = TagRecord::new(
            accented_128,
            "Tag acentuado no limite exato",
            "barg",
            AlarmLimits::default(),
            "test",
            TagStatus::Active,
        );
        validate_tag_record(&rec_ok, &ValidationConfig::default())
            .expect("128 Unicode characters must be accepted");

        let accented_129: String = "Ã".repeat(129);
        let rec_too_long = TagRecord::new(
            accented_129,
            "Tag acima do limite",
            "barg",
            AlarmLimits::default(),
            "test",
            TagStatus::Active,
        );
        assert!(
            validate_tag_record(&rec_too_long, &ValidationConfig::default()).is_err(),
            "129 Unicode characters must be rejected"
        );
    }
}
