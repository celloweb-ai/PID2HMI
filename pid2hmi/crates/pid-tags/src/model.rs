//! Modelo de dados da base de tags, limites de alarme e trilha de auditoria.

use crate::error::{Result, TagDbError};
use crate::validation::{
    canonical_tag_key, validate_alarm_consistency, validate_tag_record, ValidationConfig,
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Versão atual do esquema de persistência da base de tags.
pub const TAG_DB_SCHEMA_VERSION: u32 = 1;

/// Representa um limite de alarme/trip (LL, L, H ou HH).
///
/// Suporta tanto valores numéricos decimais de setpoint (`Value(f64)`) quanto
/// marcadores de configuração presentes em listas de engenharia (ex.: `"X"`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value")]
pub enum AlarmLimit {
    /// Setpoint numérico em unidade de engenharia do instrumento.
    Value(f64),
    /// Alarme/trip configurado sem setpoint numérico definido na planilha (ex.: `"X"`).
    Configured,
}

impl AlarmLimit {
    /// Interpreta uma string de célula de planilha ou formulário manual.
    ///
    /// - Célula vazia, `"-"` ou `"N/A"` -> `Ok(None)`
    /// - `"X"`, `"SIM"`, `"YES"`, `"TRUE"`, `"ON"`, `"ATIVO"` -> `Ok(Some(AlarmLimit::Configured))`
    /// - Número decimal (com ponto ou vírgula) finito -> `Ok(Some(AlarmLimit::Value(v)))`
    /// - Qualquer outro texto -> `Err(mensagem)`
    pub fn parse_cell(raw: &str) -> std::result::Result<Option<Self>, String> {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed == "-" || trimmed.eq_ignore_ascii_case("n/a") {
            return Ok(None);
        }
        if matches!(
            trimmed.to_ascii_uppercase().as_str(),
            "X" | "SIM" | "S" | "YES" | "Y" | "TRUE" | "ON" | "ATIVO"
        ) {
            return Ok(Some(Self::Configured));
        }

        let normalized = normalize_decimal_string(trimmed);
        match normalized.parse::<f64>() {
            Ok(v) if v.is_finite() => Ok(Some(Self::Value(v))),
            _ => Err(format!(
                "valor de alarme inválido '{trimmed}' (esperado número decimal ou marcador 'X')"
            )),
        }
    }

    /// Retorna o valor numérico caso este limite possua setpoint numérico.
    pub fn as_number(&self) -> Option<f64> {
        match self {
            Self::Value(v) => Some(*v),
            Self::Configured => None,
        }
    }

    /// Formatação concisa para exibição em tabelas, telas HMI e exportação.
    pub fn display_label(&self) -> String {
        match self {
            Self::Value(v) => format_number(*v),
            Self::Configured => "X".to_string(),
        }
    }
}

fn normalize_decimal_string(input: &str) -> String {
    let compact: String = input.chars().filter(|c| !c.is_whitespace()).collect();
    if compact.contains(',') && !compact.contains('.') {
        compact.replace(',', ".")
    } else if compact.contains(',') && compact.contains('.') {
        // Heurística pt-BR (1.234,56) vs en-US (1,234.56): o último separador é o decimal.
        match (compact.rfind(','), compact.rfind('.')) {
            (Some(c), Some(d)) if c > d => compact.replace('.', "").replace(',', "."),
            _ => compact.replace(',', ""),
        }
    } else {
        compact
    }
}

fn format_number(v: f64) -> String {
    if (v.fract()).abs() <= 1e-9 && v.abs() < 1e15 {
        format!("{:.0}", v)
    } else {
        let s = format!("{:.4}", v);
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

/// Conjunto dos quatro níveis de alarme/trip de um tag.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AlarmLimits {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ll: Option<AlarmLimit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub l: Option<AlarmLimit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub h: Option<AlarmLimit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hh: Option<AlarmLimit>,
}

impl AlarmLimits {
    /// Retorna `true` se ao menos um limite (LL, L, H ou HH) estiver configurado.
    pub fn has_any(&self) -> bool {
        self.ll.is_some() || self.l.is_some() || self.h.is_some() || self.hh.is_some()
    }

    /// Retorna `true` se ao menos um limite possuir valor numérico.
    pub fn has_numeric(&self) -> bool {
        self.ll.as_ref().and_then(AlarmLimit::as_number).is_some()
            || self.l.as_ref().and_then(AlarmLimit::as_number).is_some()
            || self.h.as_ref().and_then(AlarmLimit::as_number).is_some()
            || self.hh.as_ref().and_then(AlarmLimit::as_number).is_some()
    }

    /// Retorna a faixa normal de operação `(L, H)` quando ambos são numéricos.
    pub fn normal_operating_band(&self) -> Option<(f64, f64)> {
        let low = self.l.as_ref().and_then(AlarmLimit::as_number)?;
        let high = self.h.as_ref().and_then(AlarmLimit::as_number)?;
        if low < high {
            Some((low, high))
        } else {
            None
        }
    }

    /// Retorna a faixa operacional completa `(min, max)` considerando todos os limites numéricos presentes.
    pub fn operational_range(&self) -> Option<(f64, f64)> {
        let mut min_v = f64::INFINITY;
        let mut max_v = f64::NEG_INFINITY;
        for limit in [&self.ll, &self.l, &self.h, &self.hh] {
            if let Some(v) = limit.as_ref().and_then(AlarmLimit::as_number) {
                min_v = min_v.min(v);
                max_v = max_v.max(v);
            }
        }
        if min_v.is_finite() && max_v.is_finite() {
            Some((min_v, max_v))
        } else {
            None
        }
    }

    /// Lista rótulos dos níveis configurados (`LL`, `L`, `H`, `HH`).
    pub fn configured_levels(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        if self.ll.is_some() {
            out.push("LL");
        }
        if self.l.is_some() {
            out.push("L");
        }
        if self.h.is_some() {
            out.push("H");
        }
        if self.hh.is_some() {
            out.push("HH");
        }
        out
    }

    /// Formata um resumo compacto dos alarmes configurados para visualização.
    pub fn summary(&self) -> String {
        let mut parts = Vec::new();
        if let Some(v) = &self.ll {
            parts.push(format!("LL:{}", v.display_label()));
        }
        if let Some(v) = &self.l {
            parts.push(format!("L:{}", v.display_label()));
        }
        if let Some(v) = &self.h {
            parts.push(format!("H:{}", v.display_label()));
        }
        if let Some(v) = &self.hh {
            parts.push(format!("HH:{}", v.display_label()));
        }
        if parts.is_empty() {
            "—".to_string()
        } else {
            parts.join(" | ")
        }
    }
}

/// Status operacional ou de engenharia do registro do tag.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum TagStatus {
    #[default]
    Active,
    Inactive,
    Struck,
    Future,
    Custom(String),
}

impl TagStatus {
    /// Interpreta rótulos de status em português ou inglês.
    pub fn parse_str(raw: &str) -> Self {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Self::Active;
        }
        let lower = trimmed.to_lowercase();
        if lower == "ativo" || lower == "active" || lower == "ok" {
            Self::Active
        } else if lower == "inativo" || lower == "inactive" || lower == "desativado" {
            Self::Inactive
        } else if lower.contains("future") || lower.contains("futuro") {
            Self::Future
        } else if lower.contains("tachado")
            || lower.contains("exclu")
            || lower.contains("struck")
            || lower.contains("delet")
            || lower.contains("remov")
        {
            Self::Struck
        } else {
            Self::Custom(trimmed.to_string())
        }
    }

    /// Texto legível em português para exportação e interface.
    pub fn label_pt(&self) -> &str {
        match self {
            Self::Active => "Ativo",
            Self::Inactive => "Inativo",
            Self::Struck => "Tachado / Excluído",
            Self::Future => "Escopo Futuro",
            Self::Custom(s) => s.as_str(),
        }
    }

    /// Texto legível em inglês para interface.
    pub fn label_en(&self) -> &str {
        match self {
            Self::Active => "Active",
            Self::Inactive => "Inactive",
            Self::Struck => "Struck / Excluded",
            Self::Future => "Future Scope",
            Self::Custom(s) => s.as_str(),
        }
    }
}

/// Registro completo de um tag armazenado no banco de dados.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TagRecord {
    /// Identificador único do tag (ex.: `PIT-1001-08`).
    pub tag: String,
    /// Descrição funcional ou localização do instrumento/equipamento.
    pub description: String,
    /// Unidade de engenharia (ex.: `bar g`, `deg C`, `m3/hr`).
    pub engineering_unit: String,
    /// Limites de alarme e trip (LL, L, H, HH).
    pub alarms: AlarmLimits,
    /// Data e hora UTC (RFC 3339) da última criação ou atualização.
    pub updated_at: String,
    /// Origem do registro (ex.: `excel:arquivo.xlsx`, `manual`).
    pub origin: String,
    /// Status do registro.
    pub status: TagStatus,
    /// Colunas adicionais preservadas dinamicamente durante importação e exportação.
    #[serde(default)]
    pub extra_columns: BTreeMap<String, String>,
}

impl TagRecord {
    /// Cria um novo registro com timestamp UTC atual.
    pub fn new(
        tag: impl Into<String>,
        description: impl Into<String>,
        engineering_unit: impl Into<String>,
        alarms: AlarmLimits,
        origin: impl Into<String>,
        status: TagStatus,
    ) -> Self {
        Self {
            tag: tag.into().trim().to_string(),
            description: description.into().trim().to_string(),
            engineering_unit: engineering_unit.into().trim().to_string(),
            alarms,
            updated_at: now_rfc3339(),
            origin: origin.into(),
            status,
            extra_columns: BTreeMap::new(),
        }
    }

    /// Retorna o `Function Tag` preservado nas colunas extras, se presente.
    pub fn function_tag(&self) -> Option<&str> {
        self.extra_columns
            .iter()
            .find(|(k, v)| {
                let norm = k.trim().to_ascii_lowercase();
                (norm == "function tag" || norm == "function_tag" || norm == "function_tag_norm")
                    && !v.trim().is_empty()
            })
            .map(|(_, v)| v.trim())
    }
}

/// Modo de importação de uma planilha Excel sobre a base existente.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ImportMode {
    /// Mescla com a base atual: inclui novos, atualiza existentes e preserva tags ausentes na planilha.
    #[default]
    Merge,
    /// Substitui completamente a base atual pelos registros válidos da planilha.
    Replace,
}

/// Detalhe de erro em uma linha específica durante a importação.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RowError {
    /// Número da linha na planilha Excel (1-indexed, incluindo cabeçalho).
    pub row_number: usize,
    /// Tag encontrado na linha (quando disponível).
    pub tag: String,
    /// Coluna associada ao erro.
    pub column: String,
    /// Descrição clara do problema encontrado.
    pub message: String,
}

/// Registro de auditoria e rastreabilidade de uma operação de importação.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportAuditEntry {
    /// Data e hora UTC (RFC 3339) da operação.
    pub timestamp: String,
    /// Usuário responsável pela operação.
    pub user: String,
    /// Nome do arquivo importado.
    pub file_name: String,
    /// Nome da aba (planilha) lida.
    pub sheet_name: String,
    /// Modo aplicado (`Merge` ou `Replace`).
    pub mode: ImportMode,
    /// Quantidade de registros incluídos.
    pub inserted: usize,
    /// Quantidade de registros atualizados.
    pub updated: usize,
    /// Quantidade de registros rejeitados por erro de validação.
    pub rejected: usize,
    /// Lista detalhada das linhas com erro.
    pub errors: Vec<RowError>,
}

/// Banco de dados em memória (e persistível em disco) de tags da aplicação.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TagDatabase {
    pub schema_version: u32,
    /// Registros indexados por chave canônica única (`canonical_tag_key(&record.tag)`).
    pub records: BTreeMap<String, TagRecord>,
    /// Ordem das colunas extras conhecidas para exportação consistente.
    #[serde(default)]
    pub extra_column_order: Vec<String>,
    /// Data e hora UTC da última importação bem-sucedida.
    #[serde(default)]
    pub last_import_at: Option<String>,
    /// Histórico de auditoria de importações.
    #[serde(default)]
    pub audit_log: Vec<ImportAuditEntry>,
}

impl Default for TagDatabase {
    fn default() -> Self {
        Self::new()
    }
}

impl TagDatabase {
    pub fn new() -> Self {
        Self {
            schema_version: TAG_DB_SCHEMA_VERSION,
            records: BTreeMap::new(),
            extra_column_order: Vec::new(),
            last_import_at: None,
            audit_log: Vec::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.records.len()
    }

    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    /// Busca um tag pela chave única (insensível a maiúsculas/minúsculas e espaços nas bordas).
    pub fn get(&self, tag: &str) -> Option<&TagRecord> {
        self.records.get(&canonical_tag_key(tag))
    }

    /// Retorna iterador sobre todos os tags ordenados pela chave única.
    pub fn iter(&self) -> impl Iterator<Item = &TagRecord> {
        self.records.values()
    }

    /// Retorna a lista ordenada de unidades de engenharia distintas presentes na base.
    pub fn distinct_units(&self) -> Vec<String> {
        let set: BTreeSet<String> = self
            .records
            .values()
            .map(|r| r.engineering_unit.trim().to_string())
            .filter(|u| !u.is_empty())
            .collect();
        set.into_iter().collect()
    }

    /// Conta quantos registros estão com status `Active`.
    pub fn active_count(&self) -> usize {
        self.records
            .values()
            .filter(|r| r.status == TagStatus::Active)
            .count()
    }

    /// Conta quantos registros possuem ao menos um alarme/trip configurado.
    pub fn with_alarms_count(&self) -> usize {
        self.records.values().filter(|r| r.alarms.has_any()).count()
    }

    /// Registra nomes de colunas adicionais mantendo a ordem de aparição sem duplicar.
    pub fn register_extra_columns<I, S>(&mut self, names: I)
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        for name in names {
            let n = name.into().trim().to_string();
            if !n.is_empty()
                && !self
                    .extra_column_order
                    .iter()
                    .any(|existing| existing == &n)
            {
                self.extra_column_order.push(n);
            }
        }
    }

    /// Insere um novo tag manualmente, rejeitando se já existir na base.
    pub fn insert_manual(
        &mut self,
        mut record: TagRecord,
        config: &ValidationConfig,
    ) -> Result<()> {
        record.tag = record.tag.trim().to_string();
        validate_tag_record(&record, config)?;
        let key = canonical_tag_key(&record.tag);
        if self.records.contains_key(&key) {
            return Err(TagDbError::DuplicateTag(record.tag));
        }
        record.updated_at = now_rfc3339();
        self.register_extra_columns(record.extra_columns.keys().cloned());
        self.records.insert(key, record);
        Ok(())
    }

    /// Atualiza um tag existente manualmente (suportando renomeação controlada sem duplicar).
    pub fn update_manual(
        &mut self,
        original_tag: &str,
        mut updated: TagRecord,
        config: &ValidationConfig,
    ) -> Result<()> {
        updated.tag = updated.tag.trim().to_string();
        validate_tag_record(&updated, config)?;
        let old_key = canonical_tag_key(original_tag);
        let new_key = canonical_tag_key(&updated.tag);
        if !self.records.contains_key(&old_key) {
            return Err(TagDbError::NotFound(original_tag.to_string()));
        }
        if new_key != old_key && self.records.contains_key(&new_key) {
            return Err(TagDbError::DuplicateTag(updated.tag));
        }
        updated.updated_at = now_rfc3339();
        self.register_extra_columns(updated.extra_columns.keys().cloned());
        if new_key != old_key {
            self.records.remove(&old_key);
        }
        self.records.insert(new_key, updated);
        Ok(())
    }

    /// Insere ou atualiza um registro (retorna `true` se inseriu novo, `false` se atualizou existente).
    pub fn upsert_validated(&mut self, mut record: TagRecord) -> bool {
        let key = canonical_tag_key(&record.tag);
        self.register_extra_columns(record.extra_columns.keys().cloned());
        if let Some(existing) = self.records.get_mut(&key) {
            // Preserva colunas extras pré-existentes que não vieram na nova planilha.
            let mut merged_extras = existing.extra_columns.clone();
            for (k, v) in record.extra_columns {
                merged_extras.insert(k, v);
            }
            record.extra_columns = merged_extras;
            *existing = record;
            false
        } else {
            self.records.insert(key, record);
            true
        }
    }

    /// Mescla um registro importado preservando campos não vazios já existentes quando a nova
    /// entrada traz células vazias ou colunas não mapeadas (`ImportMode::Merge`, IMP-08).
    ///
    /// Revalida a consistência dos limites de alarme (`LL < L < H < HH`) sobre o registro
    /// mesclado antes de gravá-lo, impedindo que um merge parcial corrompa a ordenação.
    pub fn merge_validated(
        &mut self,
        mut record: TagRecord,
        incoming_has_status: bool,
    ) -> Result<bool> {
        let key = canonical_tag_key(&record.tag);
        if let Some(existing) = self.records.get(&key) {
            if record.description.trim().is_empty() && !existing.description.trim().is_empty() {
                record.description = existing.description.clone();
            }
            if record.engineering_unit.trim().is_empty()
                && !existing.engineering_unit.trim().is_empty()
            {
                record.engineering_unit = existing.engineering_unit.clone();
            }
            if record.alarms.ll.is_none() {
                record.alarms.ll = existing.alarms.ll.clone();
            }
            if record.alarms.l.is_none() {
                record.alarms.l = existing.alarms.l.clone();
            }
            if record.alarms.h.is_none() {
                record.alarms.h = existing.alarms.h.clone();
            }
            if record.alarms.hh.is_none() {
                record.alarms.hh = existing.alarms.hh.clone();
            }
            validate_alarm_consistency(&record.alarms)?;
            if !incoming_has_status {
                record.status = existing.status.clone();
            }
            let mut merged_extras = existing.extra_columns.clone();
            for (k, v) in record.extra_columns {
                if !v.trim().is_empty() || !merged_extras.contains_key(&k) {
                    merged_extras.insert(k, v);
                }
            }
            record.extra_columns = merged_extras;
            self.register_extra_columns(record.extra_columns.keys().cloned());
            self.records.insert(key, record);
            Ok(false)
        } else {
            validate_alarm_consistency(&record.alarms)?;
            self.register_extra_columns(record.extra_columns.keys().cloned());
            self.records.insert(key, record);
            Ok(true)
        }
    }

    /// Remove um tag existente pela chave única.
    pub fn remove(&mut self, tag: &str) -> Result<TagRecord> {
        let key = canonical_tag_key(tag);
        self.records
            .remove(&key)
            .ok_or_else(|| TagDbError::NotFound(tag.to_string()))
    }
}

/// Retorna timestamp UTC atual em formato RFC 3339 (segundos).
pub fn now_rfc3339() -> String {
    Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

/// Obtém o usuário do sistema operacional para trilha de auditoria.
pub fn current_operator_name() -> String {
    std::env::var("PID2HMI_USER")
        .ok()
        .or_else(|| std::env::var("USER").ok())
        .or_else(|| std::env::var("USERNAME").ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "local-user".to_string())
}
