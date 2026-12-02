//! Regras UARU: DDS 4103-50-6200-G18-0007-001 AB1.
//! Limites Honeywell são referência de engenharia, não capacidade nativa PI Vision.

pub const RESOLUTION: (u32, u32) = (1920, 1200);
pub const TEMPLATE: (u32, u32) = (1908, 1032);
pub const BACKGROUND: &str = "Silver";
pub const TITLE_BACKGROUND: &str = "#DDDDDD";
pub const TITLE_FONT: &str = "Arial";
pub const TITLE_SIZE: u32 = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Domain { Topside, Marine }

/// Área alfanumérica: aceita exemplos 2A e 2400A; tipos são allowlist do DDS.
pub fn validate_display_name(name: &str, domain: Domain) -> Result<u8, &'static str> {
    let p: Vec<_> = name.split('-').collect();
    if p.len() != 4 { return Err("Esperado Ln-AREA-TIPO-NNN"); }
    let level = match p[0] { "L1" => 1, "L2" => 2, "L3" => 3, "L4" => 4, _ => return Err("Nível inválido") };
    if !matches!(p[1].len(), 2 | 4 | 5) || !p[1].bytes().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()) {
        return Err("Código de área inválido");
    }
    if !["PRO", "PKG", "PSD", "ESD", "ASD", "FGS", "FZ", "MOS", "SEQ", "CAB", "MISC"].contains(&p[2]) {
        return Err("Tipo não aprovado; exceções como EBD exigem revisão");
    }
    if p[3].len() != 3 || !p[3].bytes().all(|c| c.is_ascii_digit()) { return Err("Sequência inválida"); }
    let seq: u16 = p[3].parse().map_err(|_| "Sequência inválida")?;
    if seq == 0 || (domain == Domain::Marine && seq < 501) || (domain == Domain::Topside && seq >= 501) {
        return Err("Sequência incompatível com domínio");
    }
    Ok(level)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlarmPresentation { Hidden, Steady, Blinking, Disabled, Shelved, Suppressed }

/// DDS tabela 7-6: RTN não reconhecido continua piscando.
pub fn alarm_presentation(active: bool, acknowledged: bool, disabled: bool, shelved: bool, suppressed: bool) -> AlarmPresentation {
    if disabled { AlarmPresentation::Disabled }
    else if shelved { AlarmPresentation::Shelved }
    else if suppressed { AlarmPresentation::Suppressed }
    else if !acknowledged { AlarmPresentation::Blinking }
    else if active { AlarmPresentation::Steady }
    else { AlarmPresentation::Hidden }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quality { Good, Inactive, BadPv, CommunicationError, ConfigurationError, ScriptError }

/// A qualidade é independente de prioridade e reconhecimento de alarme.
pub fn quality_marker(quality: Quality, discrete: bool, scada: bool) -> &'static str {
    match quality {
        Quality::Good => "",
        Quality::Inactive if discrete => "X",
        Quality::Inactive if scada => "LAST_VALUE_GRAY",
        Quality::Inactive => "INACTIVE_CHECK_PARAMETER_LINK",
        Quality::BadPv if discrete => "MAGENTA_FRAME",
        Quality::BadPv => "BAD_MAGENTA_FRAME",
        _ if discrete => "?",
        Quality::CommunicationError => "NaN",
        _ => "------",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LimitStatus { Pass, Warning, Fail }

pub const PERFORMANCE_LIMITS: &[(&str, usize)] = &[
    ("bound", 700), ("on_demand", 200), ("fast_update", 200),
    ("total", 1200), ("vector", 800), ("scripts", 100),
    ("groups_embedded", 250), ("color_breakpoints", 100), ("activex", 30),
];

/// Retorna None para indicador sem limite verificado; nunca inventa capacidade.
pub fn check_limit(metric: &str, count: usize) -> Option<LimitStatus> {
    PERFORMANCE_LIMITS.iter().find(|(key, _)| *key == metric).map(|(_, limit)| {
        if count > *limit { LimitStatus::Fail }
        else if count >= limit * 4 / 5 { LimitStatus::Warning }
        else { LimitStatus::Pass }
    })
}

#[derive(Debug, Clone)]
pub struct TraceRow {
    pub pid_document: String,
    pub pid_tag: String,
    pub honeywell_shape: String,
    pub display: String,
    pub pi_af_path: String,
    pub engineering_unit: Option<String>,
    pub analog: bool,
    pub reviewed: bool,
}

impl TraceRow {
    /// Só aceita vínculos fornecidos e revisados; não deriva tags PI de tags P&ID.
    pub fn validate(&self, domain: Domain) -> Result<u8, &'static str> {
        if !self.reviewed { return Err("Revisão de engenharia pendente"); }
        if [&self.pid_document, &self.pid_tag, &self.honeywell_shape, &self.pi_af_path].iter().any(|s| s.trim().is_empty()) {
            return Err("Rastreabilidade incompleta");
        }
        if self.analog && self.engineering_unit.as_ref().map_or(true, |s| s.trim().is_empty()) {
            return Err("Unidade de engenharia ausente");
        }
        validate_display_name(&self.display, domain)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn display_names() {
        assert_eq!(validate_display_name("L3-8200-PRO-501", Domain::Marine), Ok(3));
        assert_eq!(validate_display_name("L2-2A-ESD-001", Domain::Topside), Ok(2));
        assert!(validate_display_name("L3-8200-PRO-501", Domain::Topside).is_err());
        assert!(validate_display_name("L5-00-PRO-001", Domain::Topside).is_err());
    }
    #[test]
    fn rtn_unack_keeps_blinking() {
        assert_eq!(alarm_presentation(false, false, false, false, false), AlarmPresentation::Blinking);
        assert_eq!(alarm_presentation(true, true, false, false, false), AlarmPresentation::Steady);
        assert_eq!(alarm_presentation(false, true, false, false, false), AlarmPresentation::Hidden);
        assert_eq!(alarm_presentation(true, false, true, false, false), AlarmPresentation::Disabled);
    }
    #[test]
    fn performance_boundaries() {
        assert_eq!(check_limit("bound", 559), Some(LimitStatus::Pass));
        assert_eq!(check_limit("bound", 560), Some(LimitStatus::Warning));
        assert_eq!(check_limit("bound", 700), Some(LimitStatus::Warning));
        assert_eq!(check_limit("bound", 701), Some(LimitStatus::Fail));
        assert_eq!(check_limit("linked_shapes", 1), None);
    }
    #[test]
    fn quality_does_not_imply_normal() {
        assert_eq!(quality_marker(Quality::CommunicationError, true, false), "?");
        assert_eq!(quality_marker(Quality::BadPv, false, false), "BAD_MAGENTA_FRAME");
    }
}
