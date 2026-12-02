//! Registro de tags: consulta da funcao HMI (`Function Tag`) e da unidade de cada tag.
//!
//! A funcao HMI nao se deduz da tag do P&ID: na lista de ranges do projeto, `PIT` vira `PI`
//! em 1060 casos, mas tambem `PIC` (129), `PK` (6) e outros. Por isso a fonte de verdade e a
//! tabela carregada aqui; a heuristica `heuristic_hmi_letters` so serve de reserva.
//! O registro pode ser carregado do CSV normalizado (`from_csv_str`).
//! Nao foi compilado nem testado.

use std::collections::{BTreeSet, HashMap, HashSet};

use crate::tag::{normalize_tag_text, parse_tag};
use crate::IsaError;

/// Situacao de uma linha da lista de tags.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum RegistryStatus {
    Active,
    /// Tag tachada ou excluida.
    Struck,
    /// Escopo futuro.
    FutureScope,
    Other(String),
}

impl RegistryStatus {
    pub fn from_text(text: &str) -> Self {
        let lower = text.trim().to_lowercase();
        if lower == "ativo" {
            RegistryStatus::Active
        } else if lower.contains("future") {
            RegistryStatus::FutureScope
        } else if lower.starts_with("tachado") {
            RegistryStatus::Struck
        } else {
            RegistryStatus::Other(text.trim().to_string())
        }
    }
}

/// Chave de identificacao de um item: so a tag nao basta, porque uma tag pode ter mais de
/// uma funcao HMI e mais de uma unidade.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TagKey {
    pub tag: String,
    pub hmi_function: String,
    pub unit: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryEntry {
    pub tag_no: String,
    pub function_tag: String,
    pub unit: String,
    pub description: String,
    pub status: RegistryStatus,
}

impl RegistryEntry {
    /// Normaliza `tag_no` e `function_tag` com `normalize_tag_text`.
    pub fn new(
        tag_no: &str,
        function_tag: &str,
        unit: &str,
        description: &str,
        status: RegistryStatus,
    ) -> Self {
        RegistryEntry {
            tag_no: normalize_tag_text(tag_no),
            function_tag: normalize_tag_text(function_tag),
            unit: unit.trim().to_string(),
            description: description.trim().to_string(),
            status,
        }
    }

    pub fn key(&self) -> TagKey {
        TagKey {
            tag: self.tag_no.clone(),
            hmi_function: self.function_tag.clone(),
            unit: self.unit.clone(),
        }
    }
}

/// Resultado da resolucao da tag HMI de uma tag do P&ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HmiResolution {
    /// Uma unica funcao HMI no registro.
    Registry(String),
    /// Mais de uma funcao HMI no registro; a escolha depende do contexto.
    Ambiguous(Vec<String>),
    /// Tag fora do registro; valor deduzido por heuristica, com confianca baixa.
    Heuristic(String),
    /// Texto que nao e uma tag.
    Unknown,
}

/// Deducao de reserva das letras HMI: `PIT` -> `PI`, `PT` -> `PI`, `PDIT` -> `PDI`.
/// Devolve `None` quando a regra nao se aplica.
pub fn heuristic_hmi_letters(letters: &str) -> Option<String> {
    if letters.len() < 2 || !letters.ends_with('T') || letters.ends_with("ST") {
        return None;
    }
    let stem = &letters[..letters.len() - 1];
    if letters.ends_with("IT") {
        Some(stem.to_string())
    } else {
        Some(format!("{}I", stem))
    }
}

#[derive(Debug, Clone, Default)]
pub struct TagRegistry {
    entries: Vec<RegistryEntry>,
    by_tag: HashMap<String, Vec<usize>>,
}

impl TagRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Monta o registro descartando repeticoes exatas (mesma chave e mesmo status).
    pub fn from_entries<I: IntoIterator<Item = RegistryEntry>>(entries: I) -> Self {
        let mut registry = Self::default();
        let mut seen: HashSet<(TagKey, RegistryStatus)> = HashSet::new();
        for entry in entries {
            if !seen.insert((entry.key(), entry.status.clone())) {
                continue;
            }
            let index = registry.entries.len();
            registry
                .by_tag
                .entry(entry.tag_no.clone())
                .or_default()
                .push(index);
            registry.entries.push(entry);
        }
        registry
    }

    /// Carrega o CSV normalizado. Colunas obrigatorias: `tag_no_norm`, `function_tag_norm`,
    /// `unit_canonical`, `description` e `status`. Aceita BOM e campos entre aspas.
    pub fn from_csv_str(text: &str) -> Result<Self, IsaError> {
        let mut rows = parse_csv(text.trim_start_matches('\u{feff}')).into_iter();
        let header = rows
            .next()
            .ok_or_else(|| IsaError::Registry("CSV vazio".to_string()))?;
        let col = |name: &str| {
            header
                .iter()
                .position(|h| h.trim() == name)
                .ok_or_else(|| IsaError::Registry(format!("coluna ausente: {}", name)))
        };
        let i_tag = col("tag_no_norm")?;
        let i_fn = col("function_tag_norm")?;
        let i_unit = col("unit_canonical")?;
        let i_desc = col("description")?;
        let i_status = col("status")?;
        let max_index = [i_tag, i_fn, i_unit, i_desc, i_status]
            .into_iter()
            .max()
            .unwrap_or(0);

        let mut entries = Vec::new();
        for (n, row) in rows.enumerate() {
            if let [only] = row.as_slice() {
                if only.trim().is_empty() {
                    continue;
                }
            }
            if row.len() <= max_index {
                return Err(IsaError::Registry(format!(
                    "linha {} tem {} colunas",
                    n + 2,
                    row.len()
                )));
            }
            let cell = |idx: usize| -> Result<&str, IsaError> {
                row.get(idx).map(String::as_str).ok_or_else(|| {
                    IsaError::Registry(format!("linha {} tem {} colunas", n + 2, row.len()))
                })
            };
            entries.push(RegistryEntry::new(
                cell(i_tag)?,
                cell(i_fn)?,
                cell(i_unit)?,
                cell(i_desc)?,
                RegistryStatus::from_text(cell(i_status)?),
            ));
        }
        Ok(Self::from_entries(entries))
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &RegistryEntry> {
        self.entries.iter()
    }

    /// Todas as linhas de uma tag do P&ID (o texto e normalizado antes da busca).
    pub fn lookup(&self, tag: &str) -> Vec<&RegistryEntry> {
        let key = normalize_tag_text(tag);
        self.by_tag
            .get(&key)
            .map(|idx| idx.iter().filter_map(|&i| self.entries.get(i)).collect())
            .unwrap_or_default()
    }

    /// Funcoes HMI distintas de uma tag. Se houver linhas ativas, so elas contam.
    pub fn hmi_functions(&self, tag: &str) -> Vec<String> {
        let all = self.lookup(tag);
        let active: Vec<&RegistryEntry> = all
            .iter()
            .copied()
            .filter(|e| e.status == RegistryStatus::Active)
            .collect();
        let chosen = if active.is_empty() { all } else { active };
        let set: BTreeSet<String> = chosen.iter().map(|e| e.function_tag.clone()).collect();
        set.into_iter().collect()
    }

    /// Descobre a tag que a HMI mostra para uma tag do P&ID.
    pub fn resolve_hmi_tag(&self, tag: &str) -> HmiResolution {
        let functions = self.hmi_functions(tag);
        if functions.len() == 1 {
            return HmiResolution::Registry(functions.into_iter().next().unwrap_or_default());
        }
        if functions.len() > 1 {
            return HmiResolution::Ambiguous(functions);
        }
        match parse_tag(tag) {
            Ok(t) => {
                let letters = t.function_letters();
                let hmi = heuristic_hmi_letters(&letters).unwrap_or(letters);
                HmiResolution::Heuristic(format!("{}-{}", hmi, t.suffix))
            }
            Err(_) => HmiResolution::Unknown,
        }
    }

    /// Letras de funcao conhecidas, do lado do P&ID e do lado da HMI. Serve de lista
    /// de permissao para `scan::ScanOptions`.
    pub fn function_letters(&self) -> BTreeSet<String> {
        let mut set = BTreeSet::new();
        for e in &self.entries {
            for text in [&e.tag_no, &e.function_tag] {
                if let Ok(t) = parse_tag(text) {
                    set.insert(t.function_letters());
                }
            }
        }
        set
    }

    /// Chaves (tag, funcao HMI, unidade) distintas.
    pub fn keys(&self) -> BTreeSet<TagKey> {
        self.entries.iter().map(|e| e.key()).collect()
    }
}

fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    field.push('"');
                    chars.next();
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(c);
            }
        } else {
            match c {
                '"' => in_quotes = true,
                ',' => row.push(std::mem::take(&mut field)),
                '\r' => {}
                '\n' => {
                    row.push(std::mem::take(&mut field));
                    rows.push(std::mem::take(&mut row));
                }
                _ => field.push(c),
            }
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(tag: &str, function: &str, unit: &str, status: RegistryStatus) -> RegistryEntry {
        RegistryEntry::new(tag, function, unit, "descricao", status)
    }

    fn sample() -> TagRegistry {
        TagRegistry::from_entries(vec![
            entry("PIT-3326-41", "PI-3326-41", "barg", RegistryStatus::Active),
            entry("PIT-2071-08", "PI-2071-08", "barg", RegistryStatus::Active),
            entry("PIT-2071-08", "PI-2071-08A", "barg", RegistryStatus::Active),
            entry(
                "PIT-2071-08",
                "PK-2071-08",
                "bar/min",
                RegistryStatus::Active,
            ),
            entry(
                "FIT-1435-06A",
                "FIC-1435-06A",
                "m3/h",
                RegistryStatus::FutureScope,
            ),
            entry("FIT-1561-01", "FI-1561-01", "m3/h", RegistryStatus::Active),
            entry("FIT-1561-01", "FI-1561-01", "m3/h", RegistryStatus::Active),
            entry("TIT-1001-09", "TI-1001-09", "degC", RegistryStatus::Active),
            entry("TIT-1001-09", "TIC-1001-09", "degC", RegistryStatus::Struck),
        ])
    }

    #[test]
    fn resolve_com_uma_unica_funcao() {
        let r = sample();
        assert_eq!(
            r.resolve_hmi_tag("PIT-3326-41"),
            HmiResolution::Registry("PI-3326-41".to_string())
        );
        assert_eq!(
            r.resolve_hmi_tag("PIT 3326-41"),
            HmiResolution::Registry("PI-3326-41".to_string())
        );
    }

    #[test]
    fn resolve_com_funcoes_ambiguas() {
        let r = sample();
        assert_eq!(
            r.resolve_hmi_tag("PIT-2071-08"),
            HmiResolution::Ambiguous(vec![
                "PI-2071-08".to_string(),
                "PI-2071-08A".to_string(),
                "PK-2071-08".to_string(),
            ])
        );
    }

    #[test]
    fn linhas_ativas_tem_prioridade_sobre_tachadas() {
        let r = sample();
        assert_eq!(
            r.resolve_hmi_tag("TIT-1001-09"),
            HmiResolution::Registry("TI-1001-09".to_string())
        );
    }

    #[test]
    fn sem_linhas_ativas_usa_as_demais() {
        let r = sample();
        assert_eq!(
            r.resolve_hmi_tag("FIT-1435-06A"),
            HmiResolution::Registry("FIC-1435-06A".to_string())
        );
    }

    #[test]
    fn repeticoes_exatas_sao_descartadas() {
        let r = sample();
        assert_eq!(r.len(), 8);
        assert_eq!(r.lookup("FIT-1561-01").len(), 1);
    }

    #[test]
    fn chave_distingue_funcao_e_unidade() {
        let r = sample();
        let keys = r.keys();
        assert_eq!(keys.len(), 8);
        let a = TagKey {
            tag: "PIT-2071-08".to_string(),
            hmi_function: "PI-2071-08".to_string(),
            unit: "barg".to_string(),
        };
        let b = TagKey {
            hmi_function: "PK-2071-08".to_string(),
            unit: "bar/min".to_string(),
            ..a.clone()
        };
        assert!(keys.contains(&a));
        assert!(keys.contains(&b));
        assert_ne!(a, b);
    }

    #[test]
    fn tag_fora_do_registro_usa_heuristica() {
        let r = sample();
        assert_eq!(
            r.resolve_hmi_tag("LIT-9999-01"),
            HmiResolution::Heuristic("LI-9999-01".to_string())
        );
        assert_eq!(
            r.resolve_hmi_tag("PT-9-1"),
            HmiResolution::Heuristic("PI-9-1".to_string())
        );
        assert_eq!(
            r.resolve_hmi_tag("PDIT-9-1"),
            HmiResolution::Heuristic("PDI-9-1".to_string())
        );
        assert_eq!(
            r.resolve_hmi_tag("PCV-3326-04"),
            HmiResolution::Heuristic("PCV-3326-04".to_string())
        );
        assert_eq!(r.resolve_hmi_tag("???"), HmiResolution::Unknown);
    }

    #[test]
    fn heuristica_das_letras() {
        assert_eq!(heuristic_hmi_letters("PIT").as_deref(), Some("PI"));
        assert_eq!(heuristic_hmi_letters("PT").as_deref(), Some("PI"));
        assert_eq!(heuristic_hmi_letters("PDT").as_deref(), Some("PDI"));
        assert_eq!(heuristic_hmi_letters("LST"), None);
        assert_eq!(heuristic_hmi_letters("T"), None);
        assert_eq!(heuristic_hmi_letters("PCV"), None);
    }

    #[test]
    fn letras_de_funcao_conhecidas() {
        let letters = sample().function_letters();
        for l in ["PIT", "PI", "PK", "FIT", "FIC", "TIT", "TI", "TIC"] {
            assert!(letters.contains(l), "{}", l);
        }
        assert!(!letters.contains("VC"));
    }

    #[test]
    fn carrega_csv_com_bom_aspas_e_colunas_extras() {
        let csv = "\u{feff}row_xlsx,tag_no_norm,function_tag_norm,unit_canonical,description,status,active\n\
2,PIT-1001-08,PI-1001-08,barg,\"PRD RR, PR - P1\",Ativo,True\n\
3,TIT-1001-09,TI-1001-09,degC,\"EQ. \"\"HCV\"\" TEMP\",Ativo,True\n\
4,FIT-1435-06A,FIC-1435-06A,m3/h,PW B,Future Scope (Tachado),False\n";
        let r = TagRegistry::from_csv_str(csv).expect("csv valido");
        assert_eq!(r.len(), 3);
        let e = r.lookup("PIT-1001-08");
        assert_eq!(e.len(), 1);
        assert_eq!(e[0].description, "PRD RR, PR - P1");
        assert_eq!(e[0].status, RegistryStatus::Active);
        assert_eq!(r.lookup("TIT-1001-09")[0].description, "EQ. \"HCV\" TEMP");
        assert_eq!(
            r.lookup("FIT-1435-06A")[0].status,
            RegistryStatus::FutureScope
        );
    }

    #[test]
    fn csv_sem_coluna_obrigatoria_falha() {
        let csv = "tag_no_norm,function_tag_norm\nPIT-1-1,PI-1-1\n";
        match TagRegistry::from_csv_str(csv) {
            Err(IsaError::Registry(msg)) => assert!(msg.contains("unit_canonical"), "{}", msg),
            outro => panic!("resultado inesperado: {:?}", outro.map(|r| r.len())),
        }
        assert!(TagRegistry::from_csv_str("").is_err());
    }

    #[test]
    fn status_a_partir_do_texto() {
        assert_eq!(RegistryStatus::from_text("Ativo"), RegistryStatus::Active);
        assert_eq!(
            RegistryStatus::from_text("Tachado / Exclu\u{00ed}do"),
            RegistryStatus::Struck
        );
        assert_eq!(
            RegistryStatus::from_text("Future Scope (Tachado)"),
            RegistryStatus::FutureScope
        );
        assert_eq!(
            RegistryStatus::from_text("outro"),
            RegistryStatus::Other("outro".to_string())
        );
    }
}
