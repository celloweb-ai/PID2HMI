use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Decisão tipada de revisão de engenharia para cada tag/instrumento (P2 #6).
///
/// Serializa como `"accepted"`, `"pending"` ou `"rejected"`. Na desserialização aceita
/// sinônimos legados PT-BR/EN e aplica fallback seguro para `Pending`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewDecision {
    Accepted,
    #[default]
    Pending,
    Rejected,
}

impl ReviewDecision {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Accepted => "accepted",
            Self::Pending => "pending",
            Self::Rejected => "rejected",
        }
    }

    pub fn parse_str(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "accepted" | "aceito" | "aprovado" | "approved" => Self::Accepted,
            "rejected" | "rejeitado" | "excluido" | "excluído" => Self::Rejected,
            _ => Self::Pending,
        }
    }
}

impl std::fmt::Display for ReviewDecision {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl From<&str> for ReviewDecision {
    fn from(value: &str) -> Self {
        Self::parse_str(value)
    }
}

impl From<String> for ReviewDecision {
    fn from(value: String) -> Self {
        Self::parse_str(&value)
    }
}

impl PartialEq<&str> for ReviewDecision {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}

impl<'de> Deserialize<'de> for ReviewDecision {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer)?;
        Ok(Self::parse_str(&raw))
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Instrument {
    pub tag: String,
    pub function: String,
    pub unit: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alarms: Option<pid_tags::AlarmLimits>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub assignment_source: String,
    #[serde(default)]
    pub decision: ReviewDecision,
    pub layer: String,
    pub handle: String,
    pub x: Option<f64>,
    pub y: Option<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pdf_sources: Vec<crate::pdf::PdfSource>,
    /// Typed safety classification (never inferred as confirmed from HH/LL alarms or prefixes).
    #[serde(default)]
    pub safety: pid_pipeline::SafetyClassification,
    /// Explicit hydraulic attachment reference (defaults to `Unassigned`, never silently `MainDischarge`).
    #[serde(default)]
    pub attached_to: pid_pipeline::AttachmentRef,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Project {
    pub name: String,
    pub instruments: Vec<Instrument>,
    /// Distinguishes an uninitialized review session from an intentionally reviewed/emptied list (TOP-P03).
    #[serde(default)]
    pub review_initialized: bool,
}

/// Versão do esquema do arquivo de sessão persistida (`session_project.json`).
pub const SESSION_SCHEMA_VERSION: u32 = 1;
/// Limite máximo de tamanho do arquivo de sessão persistida (`64 MiB`).
pub const MAX_SESSION_BYTES: u64 = 64 * 1024 * 1024;

/// Retorna `true` se o caminho apontar para compartilhamento UNC (`\\servidor\...`, `//...`,
/// `\/...`, `\\?\UNC\...`) ou namespace de dispositivo Windows (`\\.\...`, `\??\...`).
/// Permite caminhos estendidos locais válidos no formato `\\?\C:\...`.
pub fn is_unc_or_device_path(path: &std::path::Path) -> bool {
    pid_pipeline::stage1_ingest::is_unc_or_device_path_str(&path.to_string_lossy())
}

/// Estado persistido da sessão ativa do PID2HMI Desktop (P2 #5).
/// Armazena projeto, modelo sinótico, registro, catálogo e preferências de atribuição
/// sem gravar blobs binários pesados de prévia PDF/imagem.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PersistedSession {
    pub schema_version: u32,
    pub project: Project,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub experion_model: Option<pid_pipeline::HmiModel>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub registry: Vec<Mapping>,
    #[serde(default)]
    pub catalog: Catalog,
    #[serde(default = "default_true")]
    pub auto_assign_on_import: bool,
    #[serde(default = "default_true")]
    pub allow_isa_heuristic: bool,
    #[serde(default = "default_true")]
    pub auto_accept_resolved: bool,
    #[serde(default)]
    pub expand_registry_multiple: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_source_path: Option<String>,
}

/// Caminho padrão multiplataforma do arquivo de sessão (`<app_data>/pid2hmi/session_project.json`).
pub fn default_session_path() -> std::path::PathBuf {
    let db_path = pid_tags::default_database_path();
    db_path
        .parent()
        .map(|p| p.join("session_project.json"))
        .unwrap_or_else(|| std::path::PathBuf::from("session_project.json"))
}

/// Persiste a sessão de trabalho de forma atômica em `path`.
pub fn save_session_to_path(
    path: &std::path::Path,
    session: &PersistedSession,
) -> Result<(), String> {
    if is_unc_or_device_path(path) {
        return Err("Caminho UNC ou de dispositivo não é permitido para arquivo de sessão.".into());
    }
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Falha ao criar diretório da sessão: {e}"))?;
    }
    let bytes = serde_json::to_vec_pretty(session)
        .map_err(|e| format!("Falha ao serializar sessão: {e}"))?;
    pid_pipeline::write_file_atomic(path, &bytes)
        .map_err(|e| format!("Falha ao gravar sessão atomicamente: {e}"))
}

/// Carrega a sessão persistida de `path`, distinguindo arquivo inexistente/vazio (`Ok(None)`)
/// de arquivo corrompido, acima do limite de tamanho ou com `schema_version` incompatível (`Err`).
pub fn load_session_result_from_path(
    path: &std::path::Path,
) -> Result<Option<PersistedSession>, String> {
    if is_unc_or_device_path(path) {
        return Err("Caminho UNC ou de dispositivo não é permitido para arquivo de sessão.".into());
    }
    let meta = match std::fs::metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("Falha ao inspecionar arquivo de sessão: {e}")),
    };
    if !meta.is_file() {
        return Err("Caminho da sessão não é um arquivo regular.".into());
    }
    if meta.len() > MAX_SESSION_BYTES {
        return Err(format!(
            "Arquivo de sessão excede o limite de {} MB.",
            MAX_SESSION_BYTES / (1024 * 1024)
        ));
    }
    let raw = std::fs::read_to_string(path)
        .map_err(|e| format!("Falha ao ler arquivo de sessão: {e}"))?;
    let session: PersistedSession = serde_json::from_str(&raw)
        .map_err(|e| format!("Arquivo de sessão JSON corrompido: {e}"))?;
    if session.schema_version > SESSION_SCHEMA_VERSION {
        return Err(format!(
            "Versão de esquema da sessão ({}) é mais recente que a suportada ({SESSION_SCHEMA_VERSION}).",
            session.schema_version
        ));
    }
    let has_custom_settings = !session.auto_assign_on_import
        || !session.allow_isa_heuristic
        || !session.auto_accept_resolved
        || session.expand_registry_multiple
        || session.last_source_path.is_some()
        || !session.project.name.trim().is_empty()
        || session.project.review_initialized
        || session.catalog != Catalog::default();
    if session.project.instruments.is_empty()
        && session.experion_model.is_none()
        && session.registry.is_empty()
        && !has_custom_settings
    {
        return Ok(None);
    }
    Ok(Some(session))
}

/// Carrega a sessão persistida de `path`, retornando `None` se o arquivo não existir,
/// estiver corrompido ou não contiver trabalho ativo.
#[cfg(test)]
pub fn load_session_from_path(path: &std::path::Path) -> Option<PersistedSession> {
    load_session_result_from_path(path).ok().flatten()
}

/// Remove o arquivo de sessão persistida em `path` (idempotente se já ausente).
pub fn clear_session_at_path(path: &std::path::Path) -> Result<(), String> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("Falha ao limpar arquivo de sessão: {e}")),
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unit {
    pub canonical: String,
    pub aliases: Vec<String>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Catalog {
    pub units: Vec<Unit>,
}
impl Default for Catalog {
    fn default() -> Self {
        let values: &[(&str, &[&str])] = &[
            // Pressure: NEVER collapse absolute (bara), gauge (barg), and differential/generic (bar).
            ("barg", &["bar g", "bar(g)", "Barg"]),
            ("bara", &["bar a", "bar(a)", "barA"]),
            ("bar", &[]),
            ("bar/min", &[]),
            ("mbar", &[]),
            ("mmWC", &[]),
            ("kPa", &["kpa"]),
            ("MPa", &["mpa"]),
            ("psi", &[]),
            ("psig", &["psi g"]),
            ("m3/h", &["m3/hr", "m³/h", "m³/hr"]),
            ("Nm3/h", &["Nm3/hr", "Nm³/h"]),
            ("Sm3/h", &["Sm3/hr", "Sm³/h"]),
            ("MMSCFD", &[]),
            ("BOPD", &[]),
            ("BWPD", &[]),
            ("l/h", &["L/h", "l/hr", "L/hr"]),
            ("l/min", &["L/min"]),
            ("Kg", &["kg"]),
            ("kg/h", &["kg/hr", "Kg/hr"]),
            ("t/h", &["t/hr"]),
            ("degC", &["°C", "deg C", "ºC", "DegC"]),
            ("degF", &["°F", "deg F"]),
            ("K", &[]),
            ("mm", &[]),
            ("cm", &[]),
            ("m", &[]),
            ("%", &["pct"]),
            ("RH", &[]),
            ("LEL%", &[]),
            ("LEL.m", &[]),
            // Vibration: preserve amplitude convention (pk, rms, p-p) — NEVER silently collapse into generic mm/s.
            ("mm/s", &[]),
            ("mm/s pk", &["mm/s p", "mm/s peak"]),
            ("mm/s rms", &["mm/s RMS"]),
            ("mm/s p-p", &["mm/s pk-pk"]),
            ("dB", &[]),
            ("CPS", &[]),
            ("rpm", &["RPM"]),
            ("Hz", &[]),
            ("ppm", &[]),
            ("ppmCaCO3", &[]),
            ("ppb", &[]),
            ("mg/L", &["mg/l"]),
            ("pH", &[]),
            ("mS/cm", &[]),
            ("uS/cm", &["µS/cm"]),
            ("kg/m3", &["kg/m³", "Kg/m3"]),
            ("A", &[]),
            ("mA", &[]),
            ("V", &[]),
            ("kW", &[]),
            ("MW", &[]),
            ("s", &["sec"]),
            ("min", &["Minutes"]),
            ("hrs", &["h"]),
        ];
        Self {
            units: values
                .iter()
                .map(|(c, a)| Unit {
                    canonical: (*c).into(),
                    aliases: a.iter().map(|s| (*s).into()).collect(),
                })
                .collect(),
        }
    }
}
impl Catalog {
    pub fn validate(&self) -> Result<(), String> {
        if self.units.is_empty() || self.units.len() > 1000 {
            return Err("Invalid catalog size / Tamanho de catálogo inválido".into());
        }
        let mut seen = HashSet::new();
        for u in &self.units {
            for s in std::iter::once(&u.canonical).chain(u.aliases.iter()) {
                if s.is_empty() || s != s.trim() || !seen.insert(s) {
                    return Err("Invalid or duplicated alias / Alias inválido ou duplicado".into());
                }
            }
        }
        Ok(())
    }
    pub fn normalize(&self, value: &str) -> Option<String> {
        let v = value.trim();
        if v.is_empty() {
            return Some(String::new());
        }
        // 1. Exact case-sensitive match always wins (preserves distinct SI prefixes like `mbar` vs `Mbar`, `mW` vs `MW`).
        if let Some(u) = self
            .units
            .iter()
            .find(|u| u.canonical == v || u.aliases.iter().any(|a| a == v))
        {
            return Some(u.canonical.clone());
        }
        // 2. Unambiguous ASCII case-insensitive fallback (`BARG` -> `barg`, `KPA` -> `kPa`, `DEGC` -> `degC`, `AUD-M04`).
        let mut ci_matches = self.units.iter().filter(|u| {
            u.canonical.eq_ignore_ascii_case(v)
                || u.aliases.iter().any(|a| a.eq_ignore_ascii_case(v))
        });
        let first = ci_matches.next()?;
        if ci_matches.next().is_some() {
            return None;
        }
        Some(first.canonical.clone())
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Mapping {
    pub tag_no_norm: String,
    pub function_tag_norm: String,
    pub unit_canonical: String,
    pub description: String,
    pub status: String,
    /// Optional explicit safety class(es): `""` / `"unknown"`, `"process_control"`, `"alarm"`,
    /// `"psd"`, `"esd"`, `"fire_and_gas"`, or `+`-separated combinations (e.g. `"alarm+psd"`).
    /// Legacy 5-column CSVs default to empty (unknown/unverified).
    #[serde(default)]
    pub safety_class: String,
    /// Optional provenance: `""` / `"unknown"`, `"source_document"`, `"explicit_import"`,
    /// `"manual_review"`, `"heuristic_pending"`.
    #[serde(default)]
    pub safety_provenance: String,
}

impl Mapping {
    /// Converts the validated CSV safety columns into a typed `SafetyClassification`,
    /// returning `None` when unspecified/unknown so defaults stay unverified.
    pub fn to_safety_classification(&self) -> Option<pid_pipeline::SafetyClassification> {
        let raw = self.safety_class.trim().to_ascii_lowercase();
        if raw.is_empty() || raw == "unknown" {
            return None;
        }
        let mut functions = Vec::new();
        for part in raw.split('+').map(str::trim).filter(|s| !s.is_empty()) {
            let f = match part {
                "process_control" | "process" => pid_pipeline::SafetyFunction::ProcessControl,
                "alarm" => pid_pipeline::SafetyFunction::Alarm,
                "psd" => pid_pipeline::SafetyFunction::Psd,
                "esd" => pid_pipeline::SafetyFunction::Esd,
                "fire_and_gas" | "fgs" => pid_pipeline::SafetyFunction::Fgs,
                "relief" => pid_pipeline::SafetyFunction::Relief,
                "unknown" => continue,
                _ => return None,
            };
            functions.push(f);
        }
        if functions.is_empty() {
            return None;
        }
        let prov_raw = self.safety_provenance.trim().to_ascii_lowercase();
        match prov_raw.as_str() {
            "source_document" => Some(pid_pipeline::SafetyClassification::confirmed(
                functions,
                pid_pipeline::SafetyProvenance::SourceDocument,
            )),
            "explicit_import" | "imported_explicit_field" => {
                Some(pid_pipeline::SafetyClassification::confirmed(
                    functions,
                    pid_pipeline::SafetyProvenance::ImportedExplicitField,
                ))
            }
            "manual_review" => Some(pid_pipeline::SafetyClassification::confirmed(
                functions,
                pid_pipeline::SafetyProvenance::ManualReview,
            )),
            // Heuristic or missing provenance NEVER confirms PSD/ESD; stays SuggestedPending.
            _ => Some(pid_pipeline::SafetyClassification {
                functions: Vec::new(),
                suggested_function: functions.first().copied(),
                provenance: pid_pipeline::SafetyProvenance::HeuristicSuggestionPending,
                confirmation: pid_pipeline::SafetyConfirmation::SuggestedPending,
                note: Some(format!(
                    "CSV registry entry '{raw}' pending provenance confirmation"
                )),
            }),
        }
    }
}

fn validate_mapping_safety(m: &mut Mapping) -> Result<(), String> {
    let raw_cls = m.safety_class.trim().to_ascii_lowercase();
    if !raw_cls.is_empty() && raw_cls != "unknown" {
        let mut normalized_parts = Vec::new();
        for part in raw_cls.split('+').map(str::trim).filter(|s| !s.is_empty()) {
            let norm = match part {
                "process_control" | "process" => "process_control",
                "alarm" => "alarm",
                "psd" => "psd",
                "esd" => "esd",
                "fire_and_gas" | "fgs" => "fgs",
                "relief" => "relief",
                "unknown" => "unknown",
                other => {
                    return Err(format!(
                        "Unknown safety_class '{other}' for tag '{}' (expected: unknown, process_control, alarm, psd, esd, fgs, relief)",
                        m.tag_no_norm
                    ));
                }
            };
            normalized_parts.push(norm);
        }
        m.safety_class = normalized_parts.join("+");
    } else {
        m.safety_class = String::new();
    }

    let raw_prov = m.safety_provenance.trim().to_ascii_lowercase();
    m.safety_provenance = match raw_prov.as_str() {
        "" | "unknown" => String::new(),
        "source_document" | "manual_review" => raw_prov,
        "explicit_import" | "imported_explicit_field" => "imported_explicit_field".to_string(),
        "heuristic_pending" | "heuristic_suggestion_pending" => {
            "heuristic_suggestion_pending".to_string()
        }
        other => {
            return Err(format!(
                "Unknown safety_provenance '{other}' for tag '{}' (expected: unknown, source_document, imported_explicit_field, manual_review, heuristic_suggestion_pending)",
                m.tag_no_norm
            ));
        }
    };
    Ok(())
}

pub fn registry(source: &str, catalog: &Catalog) -> Result<Vec<Mapping>, String> {
    catalog.validate()?;
    let mut reader = csv::Reader::from_reader(source.trim_start_matches('\u{feff}').as_bytes());
    let mut out = Vec::new();
    for (n, record) in reader.deserialize::<Mapping>().enumerate() {
        if n >= 10000 {
            return Err("Maximum 10000 rows / Máximo de 10000 registros".into());
        }
        let mut m = record.map_err(|e| e.to_string())?;
        m.tag_no_norm = pid_isa::parse_tag(&m.tag_no_norm)
            .map_err(|e| e.to_string())?
            .full_code();
        m.function_tag_norm = pid_isa::parse_tag(&m.function_tag_norm)
            .map_err(|e| e.to_string())?
            .full_code();
        m.unit_canonical = catalog
            .normalize(&m.unit_canonical)
            .ok_or_else(|| format!("Unknown unit / Unidade desconhecida: {}", m.unit_canonical))?;
        m.status = match m.status.trim().to_lowercase().as_str() {
            "active" | "ativo" => "active",
            "inactive" | "inativo" | "desativado" => "inactive",
            "struck" | "tachado" | "tachado / excluído" | "excluído" | "excluido" => "struck",
            "future" | "futuro" | "future scope" | "future scope (tachado)" => "future",
            _ => return Err("Unknown status / Status desconhecido".into()),
        }
        .into();
        validate_mapping_safety(&mut m)?;
        out.push(m);
    }
    if out.is_empty() {
        return Err("Empty registry / Registro vazio".into());
    }
    Ok(out)
}
pub fn candidates<'a>(tag: &str, rows: &'a [Mapping]) -> Vec<&'a Mapping> {
    let mut seen = HashSet::new();
    rows.iter()
        .filter(|m| {
            m.tag_no_norm == tag
                && m.status == "active"
                && seen.insert((&m.function_tag_norm, &m.unit_canonical))
        })
        .collect()
}
pub fn enrich(project: &Project, rows: &[Mapping], expand: bool) -> Project {
    let mut out = project.clone();
    out.instruments.clear();
    for i in &project.instruments {
        let matches = candidates(&i.tag, rows);
        if i.function.is_empty() && (matches.len() == 1 || (expand && !matches.is_empty())) {
            for m in matches {
                let mut n = i.clone();
                n.function = m.function_tag_norm.clone();
                n.unit = m.unit_canonical.clone();
                if n.description.is_empty() && !m.description.is_empty() {
                    n.description = m.description.clone();
                }
                if n.safety.confirmation == pid_pipeline::SafetyConfirmation::Unverified
                    && n.safety.functions.is_empty()
                {
                    if let Some(sc) = m.to_safety_classification() {
                        n.safety = sc;
                    }
                }
                n.assignment_source = "registry".into();
                // Preserva decisão já revisada (`Accepted`/`Rejected`); só mantém `Pending` se ainda não foi aceito (`AUD-M04`).
                if i.decision == ReviewDecision::Pending {
                    n.decision = ReviewDecision::Pending;
                } else {
                    n.decision = i.decision;
                }
                out.instruments.push(n);
            }
        } else {
            out.instruments.push(i.clone());
        }
    }
    out
}

/// Opções para atribuição automática de função HMI e unidade de engenharia.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutoAssignOptions {
    /// Permite deduzir função HMI e unidade padrão ISA-5.1 quando a tag não está na Base de Tags nem no Registro HMI.
    pub allow_isa_heuristic: bool,
    /// Permite expandir múltiplos pares função/unidade quando o Registro HMI possui mais de uma correspondência ativa.
    pub expand_registry_multiple: bool,
    /// Marca automaticamente como prontos (`accepted`) os tags resolvidos sem ambiguidade,
    /// mantendo em `pending` apenas exceções/ambiguidades para revisão focada.
    #[serde(default = "default_true")]
    pub auto_accept_resolved: bool,
}

fn default_true() -> bool {
    true
}

impl Default for AutoAssignOptions {
    fn default() -> Self {
        Self {
            allow_isa_heuristic: true,
            expand_registry_multiple: false,
            auto_accept_resolved: true,
        }
    }
}

/// Resumo quantitativo da atribuição automática de função HMI e unidade.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutoAssignReport {
    pub total: usize,
    pub from_tag_db: usize,
    pub from_registry: usize,
    pub from_isa_heuristic: usize,
    pub unresolved: usize,
    pub functions_assigned: usize,
    pub units_assigned: usize,
}

/// Dedução de função HMI conforme ISA-5.1 para tags sem ambiguidade.
///
/// Retorna `None` para tags compostas (`/`), tags com letras de escolha do usuário
/// ou fora da tabela ISA-5.1, `ST` (ambíguo: Speed Transmitter vs Steam Trap),
/// transmissores com primeira letra não classificada (`X`) e elementos primários passivos
/// (`TE`, `FE`, `TW`, `RO`, etc.).
fn is_repeated_letters(s: &str) -> bool {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    s.len() >= 3 && chars.all(|c| c == first)
}

fn is_valid_isa_transmitter_modifier(modifier: &str) -> bool {
    let Some(before_t) = modifier.strip_suffix('T') else {
        return false;
    };
    match before_t.as_bytes() {
        [] | [b'I'] => true,
        [m] => pid_isa::tables::is_variable_modifier(*m as char),
        [m, b'I'] => pid_isa::tables::is_variable_modifier(*m as char),
        _ => false,
    }
}

fn split_optional_unit_prefix(tag: &str) -> (Option<&str>, &str) {
    if let Some((prefix, rest)) = tag.split_once('-') {
        if (1..=4).contains(&prefix.len())
            && prefix.bytes().all(|b| b.is_ascii_digit())
            && rest.bytes().next().is_some_and(|b| b.is_ascii_uppercase())
        {
            return (Some(prefix), rest);
        }
    }
    (None, tag)
}

fn heuristic_hmi_letters(letters: &str) -> Option<String> {
    let base = letters.strip_suffix('T')?;
    if base.is_empty() {
        return None;
    }
    if base.ends_with('I') {
        Some(base.to_string())
    } else {
        Some(format!("{base}I"))
    }
}

pub fn infer_isa_hmi_function(tag: &str) -> Option<String> {
    if tag.contains('/') {
        return None;
    }
    let (unit_prefix, core_tag) = split_optional_unit_prefix(tag);
    let parsed = pid_isa::parse_tag(core_tag).ok()?;
    if parsed.modifier.is_empty() {
        return None;
    }
    let letters = parsed.function_letters();
    if is_repeated_letters(&letters) || letters == "ST" {
        return None;
    }
    let report = pid_isa::check_tag(&parsed);
    if !report.warnings.is_empty() {
        return None;
    }

    let format_out = |code: String| -> String {
        if let Some(u) = unit_prefix {
            format!("{u}-{code}")
        } else {
            code
        }
    };

    if parsed.modifier.ends_with('T') {
        if !is_valid_isa_transmitter_modifier(&parsed.modifier) {
            return None;
        }
        if let Some(hmi_letters) = heuristic_hmi_letters(&letters) {
            if parsed.measured_variable == "X" {
                return None;
            }
            return Some(format_out(format!("{hmi_letters}-{}", parsed.suffix)));
        }
        return None;
    }

    if report.kind == pid_isa::TagKind::AlarmDesignation {
        return Some(format_out(parsed.full_code()));
    }

    let modifier = parsed.modifier.as_str();
    let is_valve_or_actuator = modifier.ends_with('V') || modifier.ends_with('Z');
    let is_switch = modifier.contains('S');
    let is_alarm = modifier == "A";
    let is_hmi_display_or_control = modifier
        .chars()
        .any(|c| matches!(c, 'I' | 'C' | 'K' | 'R' | 'Q' | 'G'));

    if is_valve_or_actuator || is_switch || is_alarm || is_hmi_display_or_control {
        Some(format_out(parsed.full_code()))
    } else {
        None
    }
}

/// Dedução de unidade de engenharia padrão ISA-5.1 para instrumentos analógicos
/// (transmissores, indicadores, controladores, registradores, manômetros/visores e
/// indicadores com alarme combinado como `PIAH`/`TIAH`/`PDAH`), normalizada contra o catálogo ativo.
///
/// Nunca atribui unidade analógica para válvulas, chaves discretas, alarmes puros (`PAHH`),
/// totalizadores de volume (`FQ*`), tags compostas mistas ou letras de escolha do usuário (`D`, `G`, `M`).
pub fn infer_isa_default_unit(tag: &str, catalog: &Catalog) -> Option<String> {
    if tag.contains('/') {
        // Only infer for homogeneous multi-function tags sharing the exact same measured variable
        // (e.g., `PI/PT-1211` -> `barg`); skip mixed or gauge-combined tags like `LG/LIT-3326-17` or `TI/VI/KI-12`.
        let trimmed = tag.trim().to_ascii_uppercase();
        let (_, core) = split_optional_unit_prefix(&trimmed);
        let (letters_part, suffix_part) = core.split_once('-')?;
        let parts: Vec<&str> = letters_part.split('/').filter(|p| !p.is_empty()).collect();
        if parts.len() < 2
            || parts.iter().any(|p| p.ends_with('G'))
            || !suffix_part.chars().any(|c| c.is_ascii_digit())
        {
            return None;
        }
        let first_unit = infer_isa_default_unit(&format!("{}-{suffix_part}", parts[0]), catalog)?;
        if parts[1..].iter().all(|p| {
            infer_isa_default_unit(&format!("{p}-{suffix_part}"), catalog).as_deref()
                == Some(first_unit.as_str())
        }) {
            return Some(first_unit);
        }
        return None;
    }

    let (_, core_tag) = split_optional_unit_prefix(tag);
    let core_tag = strip_alphanumeric_module_prefix(core_tag);

    let (measured_var, modifier) = match pid_isa::parse_tag(core_tag) {
        Ok(parsed) => {
            if parsed.modifier.is_empty() {
                return None;
            }
            let letters = parsed.function_letters();
            if is_repeated_letters(&letters) || letters == "ST" {
                return None;
            }
            // Vibration amplitude convention (`mm/s pk`, `mm/s rms`, `mm/s p-p`, `mm/s`) must NEVER
            // be guessed heuristically (`AUD-M04` / metrology invariant).
            if matches!(
                letters.as_str(),
                "VXI" | "VXT" | "VYI" | "VYT" | "VZI" | "VZT"
            ) {
                return None;
            }
            let report = pid_isa::check_tag(&parsed);
            if !report.warnings.is_empty() {
                return None;
            }
            let is_combined_display_alarm = report.kind == pid_isa::TagKind::AlarmDesignation
                && parsed
                    .modifier
                    .chars()
                    .next()
                    .is_some_and(|c| matches!(c, 'I' | 'C' | 'R'))
                && !parsed.modifier.contains('S')
                && !parsed.modifier.contains('V');
            if report.kind != pid_isa::TagKind::Instrument && !is_combined_display_alarm {
                return None;
            }
            (parsed.measured_variable, parsed.modifier)
        }
        Err(_) => {
            // Extended suffixes not covered by strict 2-block regex (e.g. `PIT-1211-01-01`, `PIT-1211-01AB`)
            let (letters, rest) = core_tag.split_once('-')?;
            if !(2..=5).contains(&letters.len())
                || !letters.bytes().all(|b| b.is_ascii_uppercase())
                || !rest.bytes().next().is_some_and(|b| b.is_ascii_digit())
            {
                return None;
            }
            let synthetic = format!("{letters}-101");
            return infer_isa_default_unit(&synthetic, catalog);
        }
    };

    // Strip optional trailing alarm suffix (`AHH`/`ALL`/`AH`/`AL`) only when an analog readout precedes it (`PIAH`, `TIAH`, `PDAH`)
    let base_modifier = if modifier.len() > 2
        && modifier
            .chars()
            .next()
            .is_some_and(|c| matches!(c, 'I' | 'C' | 'R' | 'D'))
    {
        modifier
            .strip_suffix("AHH")
            .or_else(|| modifier.strip_suffix("ALL"))
            .or_else(|| modifier.strip_suffix("AH"))
            .or_else(|| modifier.strip_suffix("AL"))
            .unwrap_or(&modifier)
    } else {
        modifier.as_str()
    };

    if base_modifier.ends_with('T') && !is_valid_isa_transmitter_modifier(base_modifier) {
        return None;
    }
    if base_modifier
        .chars()
        .any(|c| matches!(c, 'V' | 'S' | 'A' | 'K' | 'Z' | 'H' | 'Y' | 'E' | 'W' | 'O'))
    {
        return None;
    }
    let is_analog_signal = base_modifier
        .chars()
        .last()
        .is_some_and(|c| matches!(c, 'T' | 'I' | 'C' | 'R' | 'G'));
    if !is_analog_signal {
        return None;
    }

    let suggested = match (measured_var.as_str(), base_modifier) {
        ("P", m) if m.starts_with('D') => "bar",
        ("P", _) => "barg",
        ("T", _) => "degC",
        ("F", m) if !m.contains('Q') => "m3/h",
        ("L", _) => "%",
        ("V", _) => return None,
        ("A", _) => "ppm",
        ("S", "I" | "IT" | "IC" | "IR") => "rpm",
        ("Z", "I" | "IT" | "IC") => "%",
        ("J", "I" | "IT" | "IC") => "kW",
        ("I", "I" | "IT" | "IC") => "A",
        ("E", "I" | "IT" | "IC") => "V",
        ("W", "I" | "IT" | "IC") => "Kg",
        _ => return None,
    };
    catalog.normalize(suggested).filter(|u| !u.is_empty())
}

fn strip_alphanumeric_module_prefix(tag: &str) -> &str {
    if let Some((prefix, rest)) = tag.split_once('-') {
        if (2..=4).contains(&prefix.len())
            && prefix.bytes().all(|b| b.is_ascii_alphanumeric())
            && prefix.bytes().any(|b| b.is_ascii_digit())
            && rest.contains('-')
            && rest.bytes().next().is_some_and(|b| b.is_ascii_uppercase())
        {
            return rest;
        }
    }
    tag
}

fn normalize_unit_for_catalog(raw_unit: &str, catalog: &Catalog) -> String {
    let trimmed = raw_unit.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    catalog
        .normalize(trimmed)
        .unwrap_or_else(|| trimmed.to_string())
}

fn combine_source(current: &str, added: &str) -> String {
    if added.is_empty() {
        return current.to_string();
    }
    if current.is_empty() || current == added {
        return added.to_string();
    }
    if current.split('+').any(|part| part == added) {
        return current.to_string();
    }
    format!("{current}+{added}")
}

/// Atribui automaticamente função HMI e unidade de engenharia seguindo hierarquia determinística:
/// 1. Base de Tags (`pid_tags::TagDatabase`, exceto registros `Struck` ou `Future`),
/// 2. Registro HMI CSV ativo (`registry`),
/// 3. Heurística ISA-5.1 (`allow_isa_heuristic`), sem sobrescrever ambiguidades explícitas do Registro HMI.
///
/// Todas as tags recém-atribuídas mantêm `decision = "pending"` para revisão de engenharia obrigatória.
pub fn auto_assign_hmi_and_units(
    project: &Project,
    db: &pid_tags::TagDatabase,
    registry: &[Mapping],
    catalog: &Catalog,
    options: &AutoAssignOptions,
) -> (Project, AutoAssignReport) {
    let mut out = Project {
        name: project.name.clone(),
        instruments: Vec::with_capacity(project.instruments.len()),
        review_initialized: project.review_initialized,
    };
    let mut report = AutoAssignReport::default();

    for orig in &project.instruments {
        let mut inst = orig.clone();
        let active_registry = candidates(&inst.tag, registry);
        let mut used_db = false;
        let mut used_registry = false;
        let mut used_heuristic = false;

        // 1. Base de Tags (prioridade máxima; ignora tachados e escopo futuro)
        if let Some(tag_rec) = db.get(&inst.tag).filter(|r| {
            !matches!(
                r.status,
                pid_tags::TagStatus::Struck | pid_tags::TagStatus::Future
            )
        }) {
            let mut db_changed = false;
            if inst.function.is_empty() {
                if let Some(ft) = tag_rec.function_tag() {
                    let normalized_ft = pid_isa::parse_tag(ft)
                        .map(|t| t.full_code())
                        .unwrap_or_else(|_| ft.trim().to_string());
                    if !normalized_ft.is_empty() {
                        inst.function = normalized_ft;
                        db_changed = true;
                    }
                }
            }
            if inst.unit.is_empty() && !tag_rec.engineering_unit.trim().is_empty() {
                inst.unit = normalize_unit_for_catalog(&tag_rec.engineering_unit, catalog);
                db_changed = true;
            }
            if inst.description.is_empty() && !tag_rec.description.trim().is_empty() {
                inst.description = tag_rec.description.clone();
                db_changed = true;
            }
            if tag_rec.alarms.has_any() {
                let dst = inst
                    .alarms
                    .get_or_insert_with(pid_tags::AlarmLimits::default);
                for (dst_lim, src_lim) in [
                    (&mut dst.ll, &tag_rec.alarms.ll),
                    (&mut dst.l, &tag_rec.alarms.l),
                    (&mut dst.h, &tag_rec.alarms.h),
                    (&mut dst.hh, &tag_rec.alarms.hh),
                ] {
                    if let Some(src) = src_lim {
                        let should_upgrade = dst_lim.is_none()
                            || (matches!(dst_lim, Some(pid_tags::AlarmLimit::Configured))
                                && matches!(src, pid_tags::AlarmLimit::Value(_)));
                        if should_upgrade {
                            *dst_lim = Some(src.clone());
                            db_changed = true;
                        }
                    }
                }
            }
            if db_changed {
                inst.assignment_source = combine_source(&inst.assignment_source, "tag_db");
                used_db = true;
            }
        }

        // 2. Registro HMI CSV ativo (para preencher função/unidade faltantes ou expandir múltiplos)
        if inst.function.is_empty()
            && (active_registry.len() == 1
                || (options.expand_registry_multiple && !active_registry.is_empty()))
        {
            let is_multi_expansion = active_registry.len() > 1;
            for m in &active_registry {
                let mut expanded = inst.clone();
                expanded.function = m.function_tag_norm.clone();
                let mut used_isa_unit = false;
                if !m.unit_canonical.is_empty() && (is_multi_expansion || expanded.unit.is_empty())
                {
                    expanded.unit = m.unit_canonical.clone();
                } else if expanded.unit.is_empty() && options.allow_isa_heuristic {
                    if let Some(unit) = infer_isa_default_unit(&expanded.tag, catalog) {
                        expanded.unit = unit;
                        used_isa_unit = true;
                    }
                }
                if expanded.description.is_empty() && !m.description.is_empty() {
                    expanded.description = m.description.clone();
                }
                if expanded.safety.confirmation == pid_pipeline::SafetyConfirmation::Unverified
                    && expanded.safety.functions.is_empty()
                {
                    if let Some(sc) = m.to_safety_classification() {
                        expanded.safety = sc;
                    } else if expanded.safety.suggested_function.is_none() {
                        let (_, prefix, _) = pid_pipeline::extract_isa_parts(&expanded.tag);
                        let sug = pid_pipeline::suggest_safety_heuristic(
                            &prefix,
                            &expanded.description,
                            &expanded.layer,
                        );
                        if sug.suggested_function.is_some() {
                            expanded.safety = sug;
                        }
                    }
                }
                expanded.assignment_source =
                    combine_source(&expanded.assignment_source, "registry");
                if used_isa_unit {
                    expanded.assignment_source =
                        combine_source(&expanded.assignment_source, "isa_heuristic");
                }
                if expanded.decision == ReviewDecision::Pending && options.auto_accept_resolved {
                    expanded.decision = ReviewDecision::Accepted;
                }
                if used_db {
                    report.from_tag_db += 1;
                } else {
                    report.from_registry += 1;
                }
                out.instruments.push(expanded);
            }
            continue;
        } else if !inst.function.is_empty() && inst.unit.is_empty() && !active_registry.is_empty() {
            if let Some(m) = active_registry
                .iter()
                .find(|m| m.function_tag_norm == inst.function && !m.unit_canonical.is_empty())
            {
                inst.unit = m.unit_canonical.clone();
                if inst.safety.confirmation == pid_pipeline::SafetyConfirmation::Unverified
                    && inst.safety.functions.is_empty()
                {
                    if let Some(sc) = m.to_safety_classification() {
                        inst.safety = sc;
                    }
                }
                inst.assignment_source = combine_source(&inst.assignment_source, "registry");
                used_registry = true;
            }
        }

        // 3. Heurística ISA-5.1 (somente se habilitada e sem ambiguidade explícita no registro;
        //    também preenche unidade faltante quando o Registro CSV não forneceu unidade).
        let registry_has_units = active_registry.iter().any(|m| !m.unit_canonical.is_empty());
        if options.allow_isa_heuristic && (active_registry.is_empty() || !registry_has_units) {
            let mut h_changed = false;
            if active_registry.is_empty() && inst.function.is_empty() {
                if let Some(hmi_fn) = infer_isa_hmi_function(&inst.tag) {
                    inst.function = hmi_fn;
                    h_changed = true;
                }
            }
            if inst.unit.is_empty() {
                if let Some(unit) = infer_isa_default_unit(&inst.tag, catalog) {
                    inst.unit = unit;
                    h_changed = true;
                }
            }
            if h_changed {
                inst.assignment_source = combine_source(&inst.assignment_source, "isa_heuristic");
                used_heuristic = true;
            }
        }

        // Sugestão heurística pendente de segurança (PSD/ESD/F&G) quando ainda não verificado (SEG-P01: nunca confirma sozinho)
        if inst.safety.confirmation == pid_pipeline::SafetyConfirmation::Unverified
            && inst.safety.functions.is_empty()
            && inst.safety.suggested_function.is_none()
        {
            let (_, letters, _) = pid_pipeline::extract_isa_parts(&inst.tag);
            let suggested =
                pid_pipeline::suggest_safety_heuristic(&letters, &inst.description, &inst.layer);
            if suggested.confirmation == pid_pipeline::SafetyConfirmation::SuggestedPending {
                inst.safety = suggested;
            }
        }

        if options.auto_accept_resolved
            && !inst.function.is_empty()
            && inst.decision == ReviewDecision::Pending
        {
            inst.decision = ReviewDecision::Accepted;
        }

        if used_db {
            report.from_tag_db += 1;
        } else if used_registry {
            report.from_registry += 1;
        } else if used_heuristic {
            report.from_isa_heuristic += 1;
        }
        out.instruments.push(inst);
    }

    report.total = out.instruments.len();
    report.functions_assigned = out
        .instruments
        .iter()
        .filter(|i| !i.function.is_empty())
        .count();
    report.units_assigned = out
        .instruments
        .iter()
        .filter(|i| !i.unit.is_empty())
        .count();
    report.unresolved = report.total.saturating_sub(report.functions_assigned);
    (out, report)
}

/// Limite padrão de tamanho de arquivo CAD DXF/DWG (64 MB, configurável via `PID2HMI_MAX_CAD_MB`).
pub const DEFAULT_MAX_CAD_BYTES: u64 = 64 * 1024 * 1024;
/// Limite padrão para arquivos de texto auxiliares (CSV do registro e JSON do catálogo).
pub const DEFAULT_MAX_TEXT_BYTES: u64 = 16 * 1024 * 1024;
const MAX_CANDIDATES: usize = 20_000;

/// Limite máximo de bytes permitido para leitura de DXF/DWG (fonte única de verdade).
pub fn max_cad_bytes() -> u64 {
    std::env::var("PID2HMI_MAX_CAD_MB")
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
        .filter(|&mb| mb > 0 && mb <= 1024)
        .map(|mb| mb * 1024 * 1024)
        .unwrap_or(DEFAULT_MAX_CAD_BYTES)
}

/// Faz o parse e validação de um catálogo de unidades JSON fora da thread de UI.
pub fn parse_units_catalog(source: &str) -> Result<Catalog, String> {
    let catalog = serde_json::from_str::<Catalog>(source).map_err(|e| e.to_string())?;
    catalog.validate()?;
    Ok(catalog)
}

/// Enriquece os instrumentos de um `Project` com dados da base de tags (`pid_tags::TagDatabase`):
/// preenche descrição, unidade de engenharia (normalizada pelo catálogo ativo), limites de alarme
/// (LL, L, H, HH) e `Function Tag` para registros ativos, ignorando tags `Struck`/`Future`.
pub fn enrich_from_tag_database(
    project: &Project,
    db: &pid_tags::TagDatabase,
    catalog: &Catalog,
) -> (Project, usize) {
    let mut out = project.clone();
    let mut matched = 0usize;
    for inst in &mut out.instruments {
        let rec = db.get(&inst.tag).or_else(|| {
            if !inst.function.is_empty() {
                db.get(&inst.function)
            } else {
                None
            }
        });
        if let Some(tag_rec) = rec {
            if matches!(
                tag_rec.status,
                pid_tags::TagStatus::Struck | pid_tags::TagStatus::Future
            ) {
                continue;
            }
            matched += 1;
            let mut changed = false;
            if inst.description.trim().is_empty() && !tag_rec.description.trim().is_empty() {
                inst.description = tag_rec.description.clone();
                changed = true;
            }
            if inst.unit.trim().is_empty() && !tag_rec.engineering_unit.trim().is_empty() {
                inst.unit = catalog
                    .normalize(&tag_rec.engineering_unit)
                    .unwrap_or_else(|| tag_rec.engineering_unit.clone());
                changed = true;
            }
            if inst.function.trim().is_empty() {
                if let Some(ft) = tag_rec.function_tag() {
                    if !ft.trim().is_empty() {
                        inst.function = ft.trim().to_string();
                        changed = true;
                    }
                }
            }
            if tag_rec.alarms.has_any() {
                let dst = inst
                    .alarms
                    .get_or_insert_with(pid_tags::AlarmLimits::default);
                for (dst_lim, src_lim) in [
                    (&mut dst.ll, &tag_rec.alarms.ll),
                    (&mut dst.l, &tag_rec.alarms.l),
                    (&mut dst.h, &tag_rec.alarms.h),
                    (&mut dst.hh, &tag_rec.alarms.hh),
                ] {
                    if let Some(src) = src_lim {
                        let should_upgrade = dst_lim.is_none()
                            || (matches!(dst_lim, Some(pid_tags::AlarmLimit::Configured))
                                && matches!(src, pid_tags::AlarmLimit::Value(_)));
                        if should_upgrade {
                            *dst_lim = Some(src.clone());
                            changed = true;
                        }
                    }
                }
            }
            if inst.safety.confirmation == pid_pipeline::SafetyConfirmation::Unverified
                && inst.safety.functions.is_empty()
                && inst.safety.suggested_function.is_none()
            {
                let (_, letters, _) = pid_pipeline::extract_isa_parts(&inst.tag);
                let suggested = pid_pipeline::suggest_safety_heuristic(
                    &letters,
                    &inst.description,
                    &inst.layer,
                );
                if suggested.confirmation == pid_pipeline::SafetyConfirmation::SuggestedPending {
                    inst.safety = suggested;
                    changed = true;
                }
            }
            if changed {
                inst.assignment_source = combine_source(&inst.assignment_source, "tag_db");
            }
        }
    }
    (out, matched)
}

/// Gera um `Project` normalizado diretamente a partir de registros da base de tags
/// sem necessidade de cadastro manual de cada tag, usando o catálogo padrão.
#[cfg(test)]
pub fn project_from_tag_records(name: &str, records: &[&pid_tags::TagRecord]) -> Project {
    project_from_tag_records_with_catalog(name, records, &Catalog::default())
}

/// Gera um `Project` normalizado a partir de registros da base de tags usando o catálogo de unidades ativo (`AUD-M04`).
pub fn project_from_tag_records_with_catalog(
    name: &str,
    records: &[&pid_tags::TagRecord],
    catalog: &Catalog,
) -> Project {
    let cols = ((records.len() as f64).sqrt().ceil() as usize).max(1);
    let instruments = records
        .iter()
        .enumerate()
        .map(|(idx, rec)| {
            let col = idx % cols;
            let row = idx / cols;
            let layer = rec
                .extra_columns
                .get("Seção")
                .or_else(|| rec.extra_columns.get("Secao"))
                .or_else(|| rec.extra_columns.get("Section"))
                .cloned()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "TAG_DB".to_string());
            let decision = match rec.status {
                pid_tags::TagStatus::Active => ReviewDecision::Accepted,
                pid_tags::TagStatus::Struck => ReviewDecision::Rejected,
                _ => ReviewDecision::Pending,
            };
            let unit = catalog
                .normalize(&rec.engineering_unit)
                .unwrap_or_else(|| rec.engineering_unit.trim().to_string());
            let (_, tag_prefix, _) = pid_pipeline::extract_isa_parts(&rec.tag);
            let safety =
                pid_pipeline::suggest_safety_heuristic(&tag_prefix, &rec.description, &layer);
            Instrument {
                tag: rec.tag.clone(),
                function: rec.function_tag().unwrap_or_default().to_string(),
                unit,
                description: rec.description.clone(),
                alarms: rec.alarms.has_any().then(|| rec.alarms.clone()),
                safety,
                assignment_source: "tag_db".into(),
                decision,
                layer,
                handle: format!("tagdb-{}", idx + 1),
                x: Some(col as f64 * 120.0 + 60.0),
                y: Some(row as f64 * 110.0 + 60.0),
                pdf_sources: Vec::new(),
                ..Default::default()
            }
        })
        .collect();
    Project {
        name: name.to_string(),
        instruments,
        review_initialized: true,
    }
}

fn is_dxf_bubble_number(s: &str) -> bool {
    let cleaned = s.trim().trim_matches(|c: char| {
        matches!(
            c,
            '(' | ')' | '[' | ']' | '{' | '}' | ',' | '.' | ';' | ':' | '"' | '\''
        )
    });
    cleaned.len() <= 32
        && cleaned.bytes().take_while(|b| b.is_ascii_digit()).count() >= 2
        && pid_isa::parse_tag(&format!("PIT-{cleaned}")).is_ok()
}

fn is_valid_dxf_candidate_tag(tag: &str) -> bool {
    let upper = tag.trim().to_ascii_uppercase();
    if upper.is_empty() {
        return false;
    }
    let (_, core) = split_optional_unit_prefix(&upper);
    let Some((letters, suffix)) = core.split_once('-') else {
        return false;
    };
    if letters.is_empty() || suffix.is_empty() {
        return false;
    }
    let primary_letters = letters.split('/').next().unwrap_or(letters);
    if crate::pdf::NON_INSTRUMENT_ABBREVS.contains(&primary_letters) {
        return false;
    }
    if crate::pdf::is_piping_spec_or_reducer_suffix(suffix) {
        return false;
    }
    true
}

fn drawing_to_project_inner(
    name: &str,
    drawing: &pid_dxf::Drawing,
    require_tags: bool,
    catalog: &Catalog,
) -> Result<Project, String> {
    let mut out = Project {
        name: name.into(),
        instruments: vec![],
        review_initialized: false,
    };
    let mut seen = HashSet::new();
    let mut matched_entities = HashSet::new();
    let mut circles: Vec<(f64, f64, f64)> = Vec::new();
    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;

    for (idx, entity) in drawing.entities.iter().enumerate() {
        if let (Some(x), Some(y)) = (entity.start_x, entity.start_y) {
            if x.is_finite() && y.is_finite() {
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
        if let (Some(cx), Some(cy), Some(r)) = (entity.center_x, entity.center_y, entity.radius) {
            if cx.is_finite() && cy.is_finite() && r.is_finite() && r.abs() > 0.0 {
                circles.push((cx, cy, r.abs()));
            }
        }
        if let Some(content) = entity.text_content() {
            if crate::pdf::is_narrative_drawing_note_or_stamp(content.trim()) {
                continue;
            }
            let mut found_any = false;
            let mut push_cad_tag = |tag: String| -> Result<(), String> {
                if !is_valid_dxf_candidate_tag(&tag) {
                    return Ok(());
                }
                found_any = true;
                if seen.insert(tag.clone()) {
                    if out.instruments.len() >= MAX_CANDIDATES {
                        return Err(format!(
                            "Maximum {MAX_CANDIDATES} candidates / Máximo de {MAX_CANDIDATES} candidatas"
                        ));
                    }
                    out.instruments.push(Instrument {
                        tag,
                        function: String::new(),
                        unit: String::new(),
                        description: String::new(),
                        alarms: None,
                        assignment_source: String::new(),
                        decision: ReviewDecision::Pending,
                        layer: entity.layer.clone(),
                        handle: entity.handle.clone(),
                        x: entity.start_x,
                        y: entity.start_y,
                        pdf_sources: Vec::new(),
                        ..Default::default()
                    });
                }
                Ok(())
            };

            // 1a/1b. Analisa cada token: prioriza formatos industriais estendidos (`10-PI-1211-05`,
            // `PSV-1211-04A/B`, `LG/LIT-3326-17`, `FT101`) para não duplicar tags com `/` via `find_tags`.
            let mut has_slash_whole_tag = false;
            for token in content.split_whitespace() {
                if let Some((tag, _)) = crate::pdf::whole_word_tag(token) {
                    if tag.contains('/') {
                        has_slash_whole_tag = true;
                    }
                    push_cad_tag(tag)?;
                } else {
                    for found in pid_isa::find_tags(token) {
                        push_cad_tag(found.tag.full_code())?;
                    }
                }
            }
            // Fallback multi-token (ex.: `"FT 101"` com espaço entre prefixo e número)
            if !has_slash_whole_tag {
                for found in pid_isa::find_tags(&content) {
                    push_cad_tag(found.tag.full_code())?;
                }
            }

            // 1c. Bolhas MTEXT multi-linha (`PI\n1211-05`, `PSV\n2482\n01A`, `LG/LIT\n3326-17`)
            let lines: Vec<&str> = content
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .collect();
            if lines.len() >= 2 {
                let mut li = 0usize;
                while li + 1 < lines.len() {
                    let l1 = lines[li];
                    let l2 = lines[li + 1];
                    if crate::pdf::is_valid_bubble_prefix(l1) && is_dxf_bubble_number(l2) {
                        let p_up = l1.to_ascii_uppercase();
                        let mut suffix = l2.to_ascii_uppercase();
                        let mut consumed = 2usize;
                        if !suffix.contains('-') && li + 2 < lines.len() {
                            let l3 = lines[li + 2].trim_start_matches('-');
                            if !l3.is_empty()
                                && l3.len() <= 8
                                && l3.bytes().next().is_some_and(|b| b.is_ascii_digit())
                                && l3.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'/')
                            {
                                suffix = format!("{suffix}-{}", l3.to_ascii_uppercase());
                                consumed = 3;
                            }
                        }
                        let joined = format!("{p_up}-{suffix}");
                        if p_up.contains('/') {
                            push_cad_tag(joined)?;
                        } else if let Some((tag, _)) = crate::pdf::whole_word_tag(&joined) {
                            push_cad_tag(tag)?;
                        } else if let Ok(parsed) = pid_isa::parse_tag(&joined) {
                            push_cad_tag(parsed.full_code())?;
                        }
                        li += consumed;
                        continue;
                    }
                    li += 1;
                }
            }

            if found_any {
                matched_entities.insert(idx);
            }
        }
    }

    // Passo 2: Associa bolhas divididas em duas entidades TEXT/ATTRIB empilhadas no CAD
    // (ex.: "PSV" acima de "2482-01A" ou "XS" acima de "2410C-15", eixo Y para cima no DXF/DWG),
    // usando matching bipartido guloso para preservar bolhas vizinhas em painéis DCS densos.
    let mut prefixes: Vec<(usize, String, f64, f64)> = Vec::new();
    let mut numbers: Vec<(usize, String, f64, f64)> = Vec::new();
    for (idx, entity) in drawing.entities.iter().enumerate() {
        if matched_entities.contains(&idx) {
            continue;
        }
        let (Some(x), Some(y), Some(content)) =
            (entity.start_x, entity.start_y, entity.text_content())
        else {
            continue;
        };
        if !x.is_finite() || !y.is_finite() {
            continue;
        }
        let trimmed = content.trim();
        if trimmed.is_empty() || trimmed.contains(char::is_whitespace) {
            continue;
        }
        if crate::pdf::is_valid_bubble_prefix(trimmed) {
            prefixes.push((idx, trimmed.to_ascii_uppercase(), x, y));
        } else if is_dxf_bubble_number(trimmed) {
            numbers.push((idx, trimmed.to_ascii_uppercase(), x, y));
        }
    }

    if !prefixes.is_empty() && !numbers.is_empty() {
        let diag =
            if min_x.is_finite() && max_x.is_finite() && min_y.is_finite() && max_y.is_finite() {
                (max_x - min_x).hypot(max_y - min_y)
            } else {
                1000.0
            };
        let median_circle_r = if circles.is_empty() {
            None
        } else {
            let mut rs: Vec<f64> = circles.iter().map(|&(_, _, r)| r).collect();
            rs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            Some(rs[rs.len() / 2])
        };
        let default_max_dy = median_circle_r
            .map(|r| (r * 2.8).clamp(4.0, 80.0))
            .unwrap_or_else(|| (diag * 0.06).clamp(10.0, 80.0));

        let mut edges: Vec<(usize, usize, f64)> = Vec::new();
        for (pi, (_, _, px, py)) in prefixes.iter().enumerate() {
            // Se houver um círculo de bolha envolvendo o prefixo, usa o raio dele como escala.
            let bubble_r = circles
                .iter()
                .filter(|&&(cx, cy, r)| (px - cx).hypot(py - cy) <= r * 1.35)
                .map(|&(_, _, r)| r)
                .fold(f64::INFINITY, f64::min);
            let max_dy = if bubble_r.is_finite() {
                (bubble_r * 2.8).max(2.0)
            } else {
                default_max_dy
            };
            let max_dx = max_dy * 1.05;

            for (ni, (_, _, nx, ny)) in numbers.iter().enumerate() {
                let dy = py - ny; // DXF/DWG usa eixo Y para cima: prefixo acima do número.
                let dx = (px - nx).abs();
                if dy > 0.0 && dy <= max_dy && dx <= max_dx {
                    let dist = ((dx * 1.8).powi(2) + dy.powi(2)).sqrt();
                    edges.push((pi, ni, dist));
                }
            }
        }

        let mut by_prefix: std::collections::HashMap<usize, Vec<(usize, f64)>> =
            std::collections::HashMap::new();
        let mut by_number: std::collections::HashMap<usize, Vec<(usize, f64)>> =
            std::collections::HashMap::new();
        for &(pi, ni, dist) in &edges {
            by_prefix.entry(pi).or_default().push((ni, dist));
            by_number.entry(ni).or_default().push((pi, dist));
        }
        for list in by_prefix.values_mut() {
            list.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
        }
        for list in by_number.values_mut() {
            list.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
        }

        let mut ambiguous_p: HashSet<usize> = HashSet::new();
        let mut ambiguous_n: HashSet<usize> = HashSet::new();
        for (&pi, cands) in &by_prefix {
            if cands.len() >= 2 && cands[1].1 <= cands[0].1 * 1.15 {
                let rival = cands[1].0;
                let has_owner = by_number
                    .get(&rival)
                    .and_then(|o| o.first())
                    .is_some_and(|&(bp, bd)| bp != pi && bd < cands[1].1 * 0.92);
                if !has_owner {
                    ambiguous_p.insert(pi);
                }
            }
        }
        for (&ni, owners) in &by_number {
            if owners.len() >= 2 && owners[1].1 <= owners[0].1 * 1.15 {
                let rival = owners[1].0;
                let has_num = by_prefix
                    .get(&rival)
                    .and_then(|c| c.first())
                    .is_some_and(|&(bn, bd)| bn != ni && bd < owners[1].1 * 0.92);
                if !has_num {
                    ambiguous_n.insert(ni);
                }
            }
        }

        edges.sort_by(|a, b| {
            a.2.partial_cmp(&b.2)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.0.cmp(&b.0))
                .then_with(|| a.1.cmp(&b.1))
        });

        let mut used_p: HashSet<usize> = HashSet::new();
        let mut used_n: HashSet<usize> = HashSet::new();
        for (pi, ni, _) in edges {
            if ambiguous_p.contains(&pi)
                || ambiguous_n.contains(&ni)
                || used_p.contains(&pi)
                || used_n.contains(&ni)
            {
                continue;
            }
            used_p.insert(pi);
            used_n.insert(ni);

            let (p_ent_idx, ref p_txt, px, py) = prefixes[pi];
            let (_, ref n_txt, nx, ny) = numbers[ni];
            let joined = format!("{p_txt}-{n_txt}");
            let tag = if p_txt.contains('/') {
                joined
            } else if let Some((t, _)) = crate::pdf::whole_word_tag(&joined) {
                t
            } else if let Ok(parsed) = pid_isa::parse_tag(&joined) {
                parsed.full_code()
            } else {
                continue;
            };
            if !is_valid_dxf_candidate_tag(&tag) {
                continue;
            }
            if seen.insert(tag.clone()) {
                if out.instruments.len() >= MAX_CANDIDATES {
                    return Err(format!(
                        "Maximum {MAX_CANDIDATES} candidates / Máximo de {MAX_CANDIDATES} candidatas"
                    ));
                }
                let ent = &drawing.entities[p_ent_idx];
                out.instruments.push(Instrument {
                    tag,
                    function: String::new(),
                    unit: String::new(),
                    description: String::new(),
                    alarms: None,
                    assignment_source: String::new(),
                    decision: ReviewDecision::Pending,
                    layer: ent.layer.clone(),
                    handle: ent.handle.clone(),
                    x: Some((px + nx) * 0.5),
                    y: Some((py + ny) * 0.5),
                    pdf_sources: Vec::new(),
                    ..Default::default()
                });
            }
        }
    }

    // Passo 3 (`AUD-H09`): Extração espacial de unidades, alarmes, dicas PSD/ESD e título de carimbo em CAD.
    if min_x.is_finite() && max_x.is_finite() && min_y.is_finite() && max_y.is_finite() {
        let span_x = (max_x - min_x).abs().max(1.0);
        let span_y = (max_y - min_y).abs().max(1.0);
        let scale = 1000.0 / span_x.max(span_y);
        let page_w = (span_x * scale).max(100.0);
        let page_h = (span_y * scale).max(100.0);
        let mut cad_words: Vec<crate::pdf::Word> = Vec::new();
        let mut used_words: HashSet<usize> = HashSet::new();

        for (idx, entity) in drawing.entities.iter().enumerate() {
            let (Some(x), Some(y), Some(content)) =
                (entity.start_x, entity.start_y, entity.text_content())
            else {
                continue;
            };
            if !x.is_finite() || !y.is_finite() {
                continue;
            }
            let nx = (x - min_x) * scale;
            let ny = (max_y - y) * scale;
            let is_matched = matched_entities.contains(&idx);
            for (line_idx, line) in content.lines().enumerate() {
                let line_y = ny + (line_idx as f64) * 12.0;
                let mut lx = nx;
                for tok in line.split_whitespace() {
                    let w_est = (tok.chars().count() as f64 * 4.5).max(8.0);
                    let wi = cad_words.len();
                    cad_words.push(crate::pdf::Word {
                        text: tok.to_string(),
                        b: [lx, line_y - 5.0, lx + w_est, line_y + 5.0],
                        rotated: Some(false),
                    });
                    if is_matched {
                        used_words.insert(wi);
                    }
                    lx += w_est + 4.0;
                }
            }
        }

        if !cad_words.is_empty() {
            let inst_coords_norm: Vec<(usize, [f64; 4])> = out
                .instruments
                .iter()
                .enumerate()
                .filter_map(|(i, inst)| {
                    let (ix, iy) = (inst.x?, inst.y?);
                    if !ix.is_finite() || !iy.is_finite() {
                        return None;
                    }
                    let nx = (ix - min_x) * scale;
                    let ny = (max_y - iy) * scale;
                    Some((i, [nx - 8.0, ny - 6.0, nx + 8.0, ny + 6.0]))
                })
                .collect();
            crate::pdf::enrich_cad_project_from_spatial_words(
                &mut out,
                [page_w, page_h],
                &cad_words,
                &used_words,
                catalog,
                &inst_coords_norm,
            );
            let cad_page = crate::pdf::ExtractedPage {
                width: page_w,
                height: page_h,
                words: cad_words,
                annotation_words: 0,
                total_paths: 0,
                short_paths: 0,
                ocr_reason: None,
            };
            if let Some(title) = crate::pdf::extract_titleblock_title(&[cad_page]) {
                out.name = title;
            }
        }
    }

    if require_tags && out.instruments.is_empty() {
        return Err("No candidate tags / Nenhuma tag candidata".into());
    }
    Ok(out)
}

/// Lê um arquivo DXF (ASCII/Binário) ou DWG do disco retornando o projeto e a geometria CAD completa
/// para renderização fiel do desenho original na prévia.
pub fn parse_cad_file_with_drawing(
    path: &std::path::Path,
) -> Result<(Project, pid_dxf::Drawing), String> {
    parse_cad_file_with_drawing_and_catalog(path, &Catalog::default())
}

/// Variante de [`parse_cad_file_with_drawing`] que usa o catálogo de unidades ativo da sessão.
pub fn parse_cad_file_with_drawing_and_catalog(
    path: &std::path::Path,
    catalog: &Catalog,
) -> Result<(Project, pid_dxf::Drawing), String> {
    let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
    let limit = max_cad_bytes();
    if meta.len() > limit {
        return Err(format!(
            "CAD file exceeds {} MB limit / Arquivo CAD excede o limite de {} MB",
            limit / (1024 * 1024),
            limit / (1024 * 1024)
        ));
    }
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "drawing.dxf".to_string());
    let drawing = pid_dxf::parse_cad_file_with_limit(path, limit).map_err(|e| e.to_string())?;
    let project = drawing_to_project_inner(&name, &drawing, false, catalog)?;
    Ok((project, drawing))
}

/// Lê DXF ASCII (com ou sem `BLOCKS`) a partir de texto em memória.
#[cfg(test)]
fn parse_dxf(name: &str, source: &str) -> Result<Project, String> {
    let limit = max_cad_bytes();
    if source.len() as u64 > limit {
        return Err(format!(
            "CAD content exceeds {} MB limit / Conteúdo CAD excede o limite de {} MB",
            limit / (1024 * 1024),
            limit / (1024 * 1024)
        ));
    }
    let drawing = pid_dxf::parse_dxf(source).map_err(|e| e.to_string())?;
    drawing_to_project_inner(name, &drawing, true, &Catalog::default())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn units_preserve_reference() {
        let c = Catalog::default();
        c.validate().unwrap();
        assert_eq!(c.normalize("bar g").unwrap(), "barg");
        assert_eq!(c.normalize("bar").unwrap(), "bar");
        assert_eq!(c.normalize("BARG").unwrap(), "barg");
        assert_eq!(c.normalize("KPA").unwrap(), "kPa");
        assert_eq!(c.normalize("DEGC").unwrap(), "degC");
        assert_ne!(c.normalize("bara"), c.normalize("barg"));
        assert_eq!(c.normalize("").unwrap(), "");
    }
    #[test]
    fn conflicting_alias_rejected() {
        let c = Catalog {
            units: vec![Unit {
                canonical: "bar".into(),
                aliases: vec!["bar".into()],
            }],
        };
        assert!(c.validate().is_err());
    }
    #[test]
    fn expansion_is_explicit() {
        let project = parse_dxf("demo", "0\nTEXT\n1\nPIT-9001-41\n0\nEOF\n").unwrap();
        let rows = registry("tag_no_norm,function_tag_norm,unit_canonical,description,status\nPIT-9001-41,PI-9001-41,barg,demo,Ativo\nPIT-9001-41,PK-9001-41,bar/min,demo,Ativo\n", &Catalog::default()).unwrap();
        assert!(enrich(&project, &rows, false).instruments[0]
            .function
            .is_empty());
        assert_eq!(enrich(&project, &rows, true).instruments.len(), 2);
    }
    #[test]
    fn future_excluded() {
        let m = Mapping {
            tag_no_norm: "PIT-1".into(),
            function_tag_norm: "PI-1".into(),
            unit_canonical: "barg".into(),
            description: String::new(),
            status: "future".into(),
            safety_class: String::new(),
            safety_provenance: String::new(),
        };
        assert!(candidates("PIT-1", &[m]).is_empty());
    }
    #[test]
    fn blocks_section_is_accepted_not_rejected() {
        let dxf = "0\nSECTION\n2\nBLOCKS\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nTEXT\n8\nINSTRUMENTS\n10\n50.0\n20\n75.0\n1\nFT-101\n0\nENDSEC\n0\nEOF\n";
        let project = parse_dxf("with_blocks.dxf", dxf).expect("BLOCKS deve ser aceito");
        assert_eq!(project.instruments.len(), 1);
        assert_eq!(project.instruments[0].tag, "FT-101");
    }

    #[test]
    fn tag_database_enriches_project_and_generates_normalized_project() {
        let mut db = pid_tags::TagDatabase::new();
        let mut rec = pid_tags::TagRecord::new(
            "FT-101",
            "Vazão principal da unidade",
            "m3/hr",
            pid_tags::AlarmLimits {
                ll: Some(pid_tags::AlarmLimit::Value(10.0)),
                l: Some(pid_tags::AlarmLimit::Value(20.0)),
                h: Some(pid_tags::AlarmLimit::Value(80.0)),
                hh: Some(pid_tags::AlarmLimit::Value(95.0)),
            },
            "manual",
            pid_tags::TagStatus::Active,
        );
        rec.extra_columns
            .insert("Function Tag".into(), "FI-101".into());
        rec.extra_columns.insert("Seção".into(), "Topside".into());
        db.upsert_validated(rec);

        let catalog = Catalog::default();
        let dxf = "0\nTEXT\n1\nFT-101\n0\nEOF\n";
        let base = parse_dxf("demo.dxf", dxf).unwrap();
        let (enriched, count) = enrich_from_tag_database(&base, &db, &catalog);
        assert_eq!(count, 1);
        assert_eq!(enriched.instruments[0].unit, "m3/h");
        assert_eq!(enriched.instruments[0].function, "FI-101");
        assert_eq!(
            enriched.instruments[0].description,
            "Vazão principal da unidade"
        );
        assert!(enriched.instruments[0].alarms.is_some());

        // Registros Struck/Future não devem sobrescrever instrumentos ativos
        let struck = pid_tags::TagRecord::new(
            "PT-999",
            "Cancelado",
            "barg",
            pid_tags::AlarmLimits::default(),
            "manual",
            pid_tags::TagStatus::Struck,
        );
        db.upsert_validated(struck);
        let dxf_struck = "0\nTEXT\n1\nPT-999\n0\nEOF\n";
        let base_struck = parse_dxf("struck.dxf", dxf_struck).unwrap();
        let (enriched_struck, struck_count) = enrich_from_tag_database(&base_struck, &db, &catalog);
        assert_eq!(struck_count, 0);
        assert!(enriched_struck.instruments[0].unit.is_empty());

        // Tags com barra no CAD não devem gerar duplicatas parciais
        let dxf_slash = "0\nTEXT\n1\nPSV-1211-04A/B\n0\nTEXT\n1\nLG/LIT-3326-17\n0\nEOF\n";
        let slash_proj = parse_dxf("slash.dxf", dxf_slash).unwrap();
        let slash_tags: Vec<&str> = slash_proj
            .instruments
            .iter()
            .map(|i| i.tag.as_str())
            .collect();
        assert_eq!(slash_tags, vec!["PSV-1211-04A/B", "LG/LIT-3326-17"]);

        let recs: Vec<&pid_tags::TagRecord> = db
            .iter()
            .filter(|r| r.status == pid_tags::TagStatus::Active)
            .collect();
        let generated = project_from_tag_records("Auto Screen", &recs);
        assert_eq!(generated.instruments.len(), 1);
        assert_eq!(generated.instruments[0].layer, "Topside");
        assert_eq!(generated.instruments[0].decision, "accepted");
    }

    fn blank_inst(tag: &str) -> Instrument {
        Instrument {
            tag: tag.into(),
            function: String::new(),
            unit: String::new(),
            description: String::new(),
            alarms: None,
            assignment_source: String::new(),
            decision: "pending".into(),
            layer: "INSTRUMENTS".into(),
            handle: "1".into(),
            x: Some(0.0),
            y: Some(0.0),
            pdf_sources: Vec::new(),
            ..Default::default()
        }
    }

    #[test]
    fn auto_assign_respects_priority_tag_db_then_registry_then_isa() {
        let catalog = Catalog::default();
        let mut db = pid_tags::TagDatabase::new();

        let mut db_full = pid_tags::TagRecord::new(
            "PIT-1001-08",
            "Pressão de descarga",
            "bar g",
            pid_tags::AlarmLimits {
                h: Some(pid_tags::AlarmLimit::Value(15.0)),
                ..Default::default()
            },
            "xlsx",
            pid_tags::TagStatus::Active,
        );
        db_full
            .extra_columns
            .insert("Function Tag".into(), "PIC-1001-08".into());
        db.upsert_validated(db_full);

        // Tag na base sem coluna Function Tag: unidade vem da base, função completa por ISA-5.1
        let db_unit_only = pid_tags::TagRecord::new(
            "TIT-1002-09",
            "Temperatura de entrada",
            "°C",
            pid_tags::AlarmLimits::default(),
            "xlsx",
            pid_tags::TagStatus::Active,
        );
        db.upsert_validated(db_unit_only);

        // Tag tachado na base: não deve sobrescrever via Tag DB
        let db_struck = pid_tags::TagRecord::new(
            "LIT-3010-04",
            "Removido",
            "mm",
            pid_tags::AlarmLimits::default(),
            "xlsx",
            pid_tags::TagStatus::Struck,
        );
        db.upsert_validated(db_struck);

        let reg = registry(
            "tag_no_norm,function_tag_norm,unit_canonical,description,status\n\
             PIT-1001-08,PI-1001-08,bar,Registry lower priority,Ativo\n\
             FIT-2040-12,FIC-2040-12,l/h,Vazão do registro,Ativo\n",
            &catalog,
        )
        .unwrap();

        let project = Project {
            name: "demo.pdf".into(),
            instruments: vec![
                blank_inst("PIT-1001-08"),
                blank_inst("TIT-1002-09"),
                blank_inst("FIT-2040-12"),
                blank_inst("LIT-3010-04"),
            ],
            ..Default::default()
        };

        let (assigned, report) =
            auto_assign_hmi_and_units(&project, &db, &reg, &catalog, &AutoAssignOptions::default());

        assert_eq!(report.total, 4);
        assert_eq!(report.from_tag_db, 2);
        assert_eq!(report.from_registry, 1);
        assert_eq!(report.from_isa_heuristic, 1);
        assert_eq!(report.functions_assigned, 4);
        assert_eq!(report.units_assigned, 4);
        assert_eq!(report.unresolved, 0);

        // 1) PIT-1001-08: Tag DB vence Registry e normaliza "bar g" -> "barg"
        let p0 = &assigned.instruments[0];
        assert_eq!(p0.function, "PIC-1001-08");
        assert_eq!(p0.unit, "barg");
        assert_eq!(p0.assignment_source, "tag_db");
        assert_eq!(p0.decision, "accepted");

        // 2) TIT-1002-09: unidade "°C" -> "degC" da Tag DB + função TI-1002-09 da heurística ISA-5.1
        let p1 = &assigned.instruments[1];
        assert_eq!(p1.function, "TI-1002-09");
        assert_eq!(p1.unit, "degC");
        assert_eq!(p1.assignment_source, "tag_db+isa_heuristic");
        assert_eq!(p1.decision, "accepted");

        // 3) FIT-2040-12: Registry vence heurística ISA-5.1
        let p2 = &assigned.instruments[2];
        assert_eq!(p2.function, "FIC-2040-12");
        assert_eq!(p2.unit, "l/h");
        assert_eq!(p2.description, "Vazão do registro");
        assert_eq!(p2.assignment_source, "registry");
        assert_eq!(p2.decision, "accepted");

        // 4) LIT-3010-04: registro tachado na Tag DB é ignorado; cai na heurística ISA-5.1
        let p3 = &assigned.instruments[3];
        assert_eq!(p3.function, "LI-3010-04");
        assert_eq!(p3.unit, "%");
        assert_eq!(p3.assignment_source, "isa_heuristic");
        assert_eq!(p3.decision, "accepted");
    }

    #[test]
    fn auto_assign_isa_heuristics_cover_analog_discrete_and_reject_non_isa() {
        let catalog = Catalog::default();
        let db = pid_tags::TagDatabase::new();
        let project = Project {
            name: "isa-check.pdf".into(),
            instruments: vec![
                blank_inst("PIT-1001-08"),
                blank_inst("PDIT-1406-03"),
                blank_inst("TIT-1002-09"),
                blank_inst("FIT-2040-12"),
                blank_inst("FQIT-1040-51"),
                blank_inst("LIT-3010-04"),
                blank_inst("VIT-5001-01"),
                blank_inst("AIT-6001-02"),
                blank_inst("PCV-1011-01"),
                blank_inst("XV-101"),
                blank_inst("SDV-3326-08"),
                blank_inst("PSH-1001-01"),
                blank_inst("ZSO-1001-01"),
                blank_inst("PAHH-1150A1-01"),
                blank_inst("PBE-3371A-01"),
                blank_inst("DT-1001"),
                blank_inst("ST-101"),
                blank_inst("TE-101"),
                blank_inst("LG/LIT-3326-17"),
            ],
            ..Default::default()
        };

        let (assigned, report) =
            auto_assign_hmi_and_units(&project, &db, &[], &catalog, &AutoAssignOptions::default());

        let by_tag = |t: &str| {
            assigned
                .instruments
                .iter()
                .find(|i| i.tag == t)
                .map(|i| (i.function.as_str(), i.unit.as_str(), i.decision.as_str()))
                .unwrap()
        };

        // Tags ISA-5.1 resolvidos sem ambiguidade ficam prontos (accepted) automaticamente
        assert_eq!(by_tag("PIT-1001-08"), ("PI-1001-08", "barg", "accepted"));
        assert_eq!(by_tag("PDIT-1406-03"), ("PDI-1406-03", "bar", "accepted"));
        assert_eq!(by_tag("TIT-1002-09"), ("TI-1002-09", "degC", "accepted"));
        assert_eq!(by_tag("FIT-2040-12"), ("FI-2040-12", "m3/h", "accepted"));
        assert_eq!(by_tag("FQIT-1040-51"), ("FQI-1040-51", "", "accepted"));
        assert_eq!(by_tag("LIT-3010-04"), ("LI-3010-04", "%", "accepted"));
        // Vibração não inventa unidade heurística (`mm/s pk` != `mm/s rms` != `mm/s`, AUD-M04)
        assert_eq!(by_tag("VIT-5001-01"), ("VI-5001-01", "", "accepted"));
        assert_eq!(by_tag("AIT-6001-02"), ("AI-6001-02", "ppm", "accepted"));

        // Válvulas, chaves e alarmes: recebem função HMI sem inventar unidade analógica
        assert_eq!(by_tag("PCV-1011-01"), ("PCV-1011-01", "", "accepted"));
        assert_eq!(by_tag("XV-101"), ("XV-101", "", "accepted"));
        assert_eq!(by_tag("SDV-3326-08"), ("SDV-3326-08", "", "accepted"));
        assert_eq!(by_tag("PSH-1001-01"), ("PSH-1001-01", "", "accepted"));
        assert_eq!(by_tag("ZSO-1001-01"), ("ZSO-1001-01", "", "accepted"));
        assert_eq!(by_tag("PAHH-1150A1-01"), ("PAHH-1150A1-01", "", "accepted"));

        // Letras de escolha do usuário, ambíguos, elementos passivos e compostos ficam em pending (Revisar)
        assert_eq!(by_tag("PBE-3371A-01"), ("", "", "pending"));
        assert_eq!(by_tag("DT-1001"), ("", "", "pending"));
        assert_eq!(by_tag("ST-101"), ("", "", "pending"));
        assert_eq!(by_tag("TE-101"), ("", "", "pending"));
        assert_eq!(by_tag("LG/LIT-3326-17"), ("", "", "pending"));

        assert_eq!(report.functions_assigned, 14);
        assert_eq!(report.units_assigned, 6);
        assert_eq!(report.unresolved, 5);

        // Nenhuma unidade inferida (nem válvulas aceitas sem unidade) pode gerar conflito no QualityReport
        let quality = crate::quality::QualityReport::compute(&assigned, &[], &catalog);
        assert!(quality.unit_conflicts.is_empty());
    }

    #[test]
    fn auto_assign_does_not_override_ambiguous_registry_and_respects_toggle() {
        let catalog = Catalog::default();
        let db = pid_tags::TagDatabase::new();
        let reg = registry(
            "tag_no_norm,function_tag_norm,unit_canonical,description,status\n\
             PIT-9001-41,PI-9001-41,barg,demo,Ativo\n\
             PIT-9001-41,PK-9001-41,bar/min,demo,Ativo\n",
            &catalog,
        )
        .unwrap();
        let project = Project {
            name: "ambiguous.pdf".into(),
            instruments: vec![blank_inst("PIT-9001-41"), blank_inst("TIT-1002-09")],
            ..Default::default()
        };

        // Com expand_registry_multiple = false, PIT-9001-41 fica pendente de desambiguação (não cai em heurística)
        let (assigned, report) = auto_assign_hmi_and_units(
            &project,
            &db,
            &reg,
            &catalog,
            &AutoAssignOptions {
                allow_isa_heuristic: true,
                expand_registry_multiple: false,
                auto_accept_resolved: true,
            },
        );
        assert_eq!(assigned.instruments.len(), 2);
        assert!(assigned.instruments[0].function.is_empty());
        assert_eq!(assigned.instruments[0].decision, "pending");
        assert_eq!(assigned.instruments[1].function, "TI-1002-09");
        assert_eq!(assigned.instruments[1].decision, "accepted");
        assert_eq!(report.unresolved, 1);

        // Modo estrito (auto_accept_resolved = false, allow_isa_heuristic = false)
        let (strict, strict_report) = auto_assign_hmi_and_units(
            &project,
            &db,
            &reg,
            &catalog,
            &AutoAssignOptions {
                allow_isa_heuristic: false,
                expand_registry_multiple: true,
                auto_accept_resolved: false,
            },
        );
        assert_eq!(strict.instruments.len(), 3);
        assert_eq!(strict.instruments[0].function, "PI-9001-41");
        assert_eq!(strict.instruments[0].decision, "pending");
        assert_eq!(strict.instruments[1].function, "PK-9001-41");
        assert!(strict.instruments[2].function.is_empty());
        assert_eq!(strict_report.from_registry, 2);
        assert_eq!(strict_report.from_isa_heuristic, 0);
    }

    #[test]
    fn equipment_tags_are_not_falsely_mapped_and_ucp_instruments_resolve() {
        let catalog = Catalog::default();
        let db = pid_tags::TagDatabase::new();
        let project = Project {
            name: "process-check.pdf".into(),
            instruments: vec![
                blank_inst("ZZZ-2420C"),
                blank_inst("ZGT-2510C"),
                blank_inst("CBA-2420C"),
                blank_inst("XS-2410C-15"),
                blank_inst("XA-2410C-02"),
                blank_inst("XI-2410C-06"),
                blank_inst("UZ-2410C-01"),
                blank_inst("HS-2410C-07"),
                blank_inst("ZSO-2514-049B"),
            ],
            ..Default::default()
        };

        let (assigned, _) =
            auto_assign_hmi_and_units(&project, &db, &[], &catalog, &AutoAssignOptions::default());

        let by_tag = |t: &str| {
            assigned
                .instruments
                .iter()
                .find(|i| i.tag == t)
                .map(|i| (i.function.as_str(), i.unit.as_str(), i.decision.as_str()))
                .unwrap()
        };

        // Tags de equipamentos/skids (ZZZ, ZGT, CBA) nunca devem ser renomeados (ex.: ZGT -> ZGI) nem aceitos automaticamente
        assert_eq!(by_tag("ZZZ-2420C"), ("", "", "pending"));
        assert_eq!(by_tag("ZGT-2510C"), ("", "", "pending"));
        assert_eq!(by_tag("CBA-2420C"), ("", "", "pending"));

        // Instrumentos discretos de painel UCP (XS, XA, XI, UZ, HS, ZSO) são resolvidos corretamente
        assert_eq!(by_tag("XS-2410C-15"), ("XS-2410C-15", "", "accepted"));
        assert_eq!(by_tag("XA-2410C-02"), ("XA-2410C-02", "", "accepted"));
        assert_eq!(by_tag("XI-2410C-06"), ("XI-2410C-06", "", "accepted"));
        assert_eq!(by_tag("UZ-2410C-01"), ("UZ-2410C-01", "", "accepted"));
        assert_eq!(by_tag("HS-2410C-07"), ("HS-2410C-07", "", "accepted"));
        assert_eq!(by_tag("ZSO-2514-049B"), ("ZSO-2514-049B", "", "accepted"));
    }

    #[test]
    fn dxf_extracts_split_instrument_bubbles() {
        let dxf = "0\nSECTION\n2\nENTITIES\n\
            0\nCIRCLE\n8\nINSTR\n10\n100.0\n20\n200.0\n40\n6.0\n\
            0\nTEXT\n8\nINSTR\n10\n100.0\n20\n202.0\n1\nPSV\n\
            0\nTEXT\n8\nINSTR\n10\n100.0\n20\n197.0\n1\n2482-01A\n\
            0\nTEXT\n8\nUCP\n10\n200.0\n20\n105.0\n1\nXS\n\
            0\nTEXT\n8\nUCP\n10\n200.0\n20\n98.0\n1\n2410C-15\n\
            0\nENDSEC\n0\nEOF\n";
        let project = parse_dxf("split.dxf", dxf).expect("deve extrair bolhas divididas no DXF");
        let tags: Vec<&str> = project.instruments.iter().map(|i| i.tag.as_str()).collect();
        assert!(
            tags.contains(&"PSV-2482-01A"),
            "faltou PSV-2482-01A em {tags:?}"
        );
        assert!(
            tags.contains(&"XS-2410C-15"),
            "faltou XS-2410C-15 em {tags:?}"
        );
    }

    #[test]
    fn dxf_extracts_mtext_multiline_and_dense_touching_bubbles() {
        let dxf = "0\nSECTION\n2\nENTITIES\n\
            0\nMTEXT\n8\nINSTR\n10\n50.0\n20\n200.0\n1\n{\\fSimplex|b0;PI}\\P1211-05\n\
            0\nMTEXT\n8\nINSTR\n10\n80.0\n20\n200.0\n1\nPSV\\P2482\\P01A\n\
            0\nTEXT\n8\nINSTR\n10\n150.0\n20\n200.0\n1\n10-PIT-1211-07\n\
            0\nTEXT\n8\nDCS\n10\n200.0\n20\n105.0\n1\nFIC\n\
            0\nTEXT\n8\nDCS\n10\n200.0\n20\n98.0\n1\n1211-11A\n\
            0\nTEXT\n8\nDCS\n10\n209.0\n20\n105.0\n1\nFI\n\
            0\nTEXT\n8\nDCS\n10\n209.0\n20\n98.0\n1\n1211-11B\n\
            0\nENDSEC\n0\nEOF\n";
        let project = parse_dxf("dense.dxf", dxf).expect("deve extrair MTEXT e bolhas densas");
        let tags: Vec<&str> = project.instruments.iter().map(|i| i.tag.as_str()).collect();
        for expected in [
            "PI-1211-05",
            "PSV-2482-01A",
            "10-PIT-1211-07",
            "FIC-1211-11A",
            "FI-1211-11B",
        ] {
            assert!(tags.contains(&expected), "faltou {expected} em {tags:?}");
        }
        assert_eq!(
            infer_isa_hmi_function("10-PIT-1211-07").as_deref(),
            Some("10-PI-1211-07")
        );
        assert_eq!(
            infer_isa_default_unit("10-PIT-1211-07", &Catalog::default()).as_deref(),
            Some("barg")
        );
    }

    #[test]
    fn infer_isa_default_unit_covers_extended_suffixes_combined_alarms_and_extra_variables() {
        let cat = Catalog::default();
        assert_eq!(
            infer_isa_default_unit("PIAH-1211-01", &cat).as_deref(),
            Some("barg")
        );
        assert_eq!(
            infer_isa_default_unit("TIAH-1211-02", &cat).as_deref(),
            Some("degC")
        );
        assert_eq!(
            infer_isa_default_unit("M10-PIT-1211-01", &cat).as_deref(),
            Some("barg")
        );
        assert_eq!(
            infer_isa_default_unit("PIT-1211-01-01", &cat).as_deref(),
            Some("barg")
        );
        assert_eq!(
            infer_isa_default_unit("PIT-1211-01AB", &cat).as_deref(),
            Some("barg")
        );
        assert_eq!(
            infer_isa_default_unit("PI/PT-1211-01", &cat).as_deref(),
            Some("barg")
        );
        assert_eq!(
            infer_isa_default_unit("SIT-1211-01", &cat).as_deref(),
            Some("rpm")
        );
        assert_eq!(
            infer_isa_default_unit("ZIT-1211-01", &cat).as_deref(),
            Some("%")
        );
        assert_eq!(
            infer_isa_default_unit("JIT-1211-01", &cat).as_deref(),
            Some("kW")
        );
        assert_eq!(
            infer_isa_default_unit("IIT-1211-01", &cat).as_deref(),
            Some("A")
        );
        assert_eq!(
            infer_isa_default_unit("EIT-1211-01", &cat).as_deref(),
            Some("V")
        );
        // Vibração nunca recebe unidade heurística automática (`mm/s pk` vs `mm/s rms`, AUD-M04)
        assert_eq!(infer_isa_default_unit("VXI-1211-01", &cat), None);
        // Mixed/discrete/ambiguous must remain None
        assert_eq!(infer_isa_default_unit("TI/VI/KI-12", &cat), None);
        assert_eq!(infer_isa_default_unit("LG/LIT-3326-17", &cat), None);
        assert_eq!(infer_isa_default_unit("ST-101", &cat), None);
        assert_eq!(infer_isa_default_unit("ZGT-2510C", &cat), None);
        assert_eq!(infer_isa_default_unit("PAHH-1150A1-01", &cat), None);
    }

    #[test]
    fn load_session_rejects_future_schema_corrupted_json_and_unc_paths() {
        let dir = std::env::temp_dir().join(format!("pid2hmi_session_m2_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");

        // 1. Future schema version rejected
        let future_path = dir.join("future_session.json");
        let future_session = PersistedSession {
            schema_version: SESSION_SCHEMA_VERSION + 9,
            project: Project {
                name: "FUTURE".into(),
                instruments: vec![blank_inst("PIT-101")],
                ..Default::default()
            },
            ..Default::default()
        };
        save_session_to_path(&future_path, &future_session).expect("write future session");
        let err = load_session_result_from_path(&future_path)
            .expect_err("future schema_version must be rejected");
        assert!(err.contains("mais recente") || err.contains("esquema"));

        // 2. Corrupted JSON explicitly reported as Err (not silently None)
        let bad_path = dir.join("corrupted_session.json");
        std::fs::write(&bad_path, "{ not valid json").expect("write bad json");
        let err = load_session_result_from_path(&bad_path)
            .expect_err("corrupted JSON must return explicit error");
        assert!(err.contains("corrompido"));

        // 3. UNC and device paths detected without network I/O
        assert!(is_unc_or_device_path(std::path::Path::new(
            r"\\evil-server\share\pid.pdf"
        )));
        assert!(is_unc_or_device_path(std::path::Path::new(
            "//evil-server/share/pid.pdf"
        )));
        assert!(is_unc_or_device_path(std::path::Path::new(
            r"\\.\PhysicalDrive0"
        )));
        assert!(is_unc_or_device_path(std::path::Path::new(
            r"\\?\UNC\server\share\file.pdf"
        )));
        assert!(!is_unc_or_device_path(std::path::Path::new(
            r"C:\Projects\demo.pdf"
        )));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
