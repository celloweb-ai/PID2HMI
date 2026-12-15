//! Detecção automática e mapeamento configurável de colunas de planilhas Excel.
//!
//! Nunca assume nomes fixos de colunas: sugere o mapeamento automaticamente por
//! normalização (sem acentos, minúsculas) e permite que o usuário remapeie qualquer
//! campo antes de executar a importação.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Campos conhecidos da base de tags que podem ser associados às colunas da planilha.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MappedField {
    Tag,
    Description,
    Unit,
    AlarmLL,
    AlarmL,
    AlarmH,
    AlarmHH,
    Status,
    Origin,
    UpdatedAt,
}

/// Associação entre os campos da aplicação e os nomes exatos dos cabeçalhos da planilha.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColumnMapping {
    /// Coluna definida como chave única do tag (obrigatória).
    pub tag: Option<String>,
    pub description: Option<String>,
    pub unit: Option<String>,
    pub ll: Option<String>,
    pub l: Option<String>,
    pub h: Option<String>,
    pub hh: Option<String>,
    pub status: Option<String>,
    /// Colunas de metadados reconhecidas na reimportação de arquivos exportados pelo app.
    pub origin: Option<String>,
    pub updated_at: Option<String>,
}

impl ColumnMapping {
    /// Retorna a coluna atualmente associada ao campo informado.
    pub fn get(&self, field: MappedField) -> Option<&str> {
        match field {
            MappedField::Tag => self.tag.as_deref(),
            MappedField::Description => self.description.as_deref(),
            MappedField::Unit => self.unit.as_deref(),
            MappedField::AlarmLL => self.ll.as_deref(),
            MappedField::AlarmL => self.l.as_deref(),
            MappedField::AlarmH => self.h.as_deref(),
            MappedField::AlarmHH => self.hh.as_deref(),
            MappedField::Status => self.status.as_deref(),
            MappedField::Origin => self.origin.as_deref(),
            MappedField::UpdatedAt => self.updated_at.as_deref(),
        }
    }

    /// Atualiza a coluna associada a um campo específico.
    pub fn set(&mut self, field: MappedField, header: Option<String>) {
        match field {
            MappedField::Tag => self.tag = header,
            MappedField::Description => self.description = header,
            MappedField::Unit => self.unit = header,
            MappedField::AlarmLL => self.ll = header,
            MappedField::AlarmL => self.l = header,
            MappedField::AlarmH => self.h = header,
            MappedField::AlarmHH => self.hh = header,
            MappedField::Status => self.status = header,
            MappedField::Origin => self.origin = header,
            MappedField::UpdatedAt => self.updated_at = header,
        }
    }

    /// Conjunto de nomes de cabeçalhos mapeados para campos internos da base.
    /// Todas as demais colunas são preservadas automaticamente em `extra_columns`.
    pub fn mapped_headers(&self) -> HashSet<&str> {
        [
            self.tag.as_deref(),
            self.description.as_deref(),
            self.unit.as_deref(),
            self.ll.as_deref(),
            self.l.as_deref(),
            self.h.as_deref(),
            self.hh.as_deref(),
            self.status.as_deref(),
            self.origin.as_deref(),
            self.updated_at.as_deref(),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    /// Retorna as colunas da planilha que serão preservadas como colunas adicionais.
    pub fn extra_headers<'a>(&self, headers: &'a [String]) -> Vec<&'a str> {
        let mapped = self.mapped_headers();
        headers
            .iter()
            .map(String::as_str)
            .filter(|h| !h.trim().is_empty() && !mapped.contains(h))
            .collect()
    }

    /// Indica se os campos principais mínimos foram identificados automaticamente
    /// (Tag + Unidade + ao menos Descrição ou algum alarme). Caso contrário, a UI
    /// deve destacar a etapa de mapeamento manual.
    pub fn is_complete_auto_match(&self) -> bool {
        self.tag.is_some()
            && self.unit.is_some()
            && (self.description.is_some()
                || self.ll.is_some()
                || self.l.is_some()
                || self.h.is_some()
                || self.hh.is_some())
    }

    /// Pontuação heurística (0..=11) usada para escolher automaticamente a melhor aba
    /// em arquivos Excel com múltiplas abas (ex.: ignorar aba "Resumo" e selecionar "Lista de Tags").
    pub fn match_score(&self) -> usize {
        let mut score = 0;
        if self.tag.is_some() {
            score += 3;
        }
        if self.unit.is_some() {
            score += 2;
        }
        if self.description.is_some() {
            score += 1;
        }
        if self.ll.is_some() {
            score += 1;
        }
        if self.l.is_some() {
            score += 1;
        }
        if self.h.is_some() {
            score += 1;
        }
        if self.hh.is_some() {
            score += 1;
        }
        if self.status.is_some() {
            score += 1;
        }
        score
    }
}

/// Normaliza um cabeçalho removendo acentos comuns, pontuação supérflua e espaços extras.
pub fn normalize_header(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_space = true;
    for ch in raw.trim().chars() {
        let mapped = match ch {
            'á' | 'à' | 'ã' | 'â' | 'ä' | 'Á' | 'À' | 'Ã' | 'Â' | 'Ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' | 'Í' | 'Ì' | 'Î' | 'Ï' => 'i',
            'ó' | 'ò' | 'õ' | 'ô' | 'ö' | 'Ó' | 'Ò' | 'Õ' | 'Ô' | 'Ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' | 'Ú' | 'Ù' | 'Û' | 'Ü' => 'u',
            'ç' | 'Ç' => 'c',
            '_' | '-' | '/' | '.' | ':' | '(' | ')' => ' ',
            other => other.to_ascii_lowercase(),
        };
        if mapped.is_whitespace() {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(mapped);
            prev_space = false;
        }
    }
    out.trim().to_string()
}

/// Sugere um [`ColumnMapping`] a partir dos cabeçalhos lidos da planilha.
pub fn auto_detect_mapping(headers: &[String]) -> ColumnMapping {
    let mut mapping = ColumnMapping::default();
    let normalized: Vec<(&String, String)> =
        headers.iter().map(|h| (h, normalize_header(h))).collect();

    let pick = |candidates: &[&str]| -> Option<String> {
        for cand in candidates {
            if let Some((orig, _)) = normalized.iter().find(|(_, n)| n == cand) {
                return Some((*orig).clone());
            }
        }
        None
    };

    mapping.tag = pick(&[
        "tag",
        "tag no",
        "tag number",
        "tag id",
        "tag no norm",
        "instrumento",
        "tag instrumento",
        "codigo",
        "code",
    ]);

    mapping.description = pick(&[
        "descricao",
        "descricao localizacao",
        "description",
        "desc",
        "servico",
        "service",
        "descricao do tag",
        "localizacao",
    ]);

    mapping.unit = pick(&[
        "unidade de engenharia",
        "unidade",
        "engineering unit",
        "unit",
        "eng unit",
        "unit canonical",
        "eu",
        "uom",
    ]);

    mapping.ll = pick(&[
        "ll",
        "alarme ll",
        "limite ll",
        "lolo",
        "lo lo",
        "muito baixo",
        "trip ll",
        "ll trip",
        "low low",
    ]);

    mapping.l = pick(&[
        "l",
        "alarme l",
        "limite l",
        "lo",
        "low",
        "baixo",
        "l alarme",
        "alarme baixo",
    ]);

    mapping.h = pick(&[
        "h",
        "alarme h",
        "limite h",
        "hi",
        "high",
        "alto",
        "h alarme",
        "alarme alto",
    ]);

    mapping.hh = pick(&[
        "hh",
        "alarme hh",
        "limite hh",
        "hihi",
        "hi hi",
        "muito alto",
        "trip hh",
        "hh trip",
        "high high",
    ]);

    mapping.status = pick(&["status", "estado", "situacao"]);
    mapping.origin = pick(&["origem", "origin", "fonte"]);
    mapping.updated_at = pick(&[
        "ultima atualizacao",
        "data da ultima atualizacao",
        "updated at",
        "last updated",
    ]);

    mapping
}
