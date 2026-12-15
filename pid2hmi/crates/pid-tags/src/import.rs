//! Serviço de inspeção e importação de planilhas Excel (`.xlsx`) via `calamine` (MIT).

use crate::error::{Result, TagDbError};
use crate::mapping::{auto_detect_mapping, ColumnMapping};
use crate::model::{
    current_operator_name, now_rfc3339, AlarmLimit, AlarmLimits, ImportAuditEntry, ImportMode,
    RowError, TagDatabase, TagRecord, TagStatus,
};
use crate::validation::{canonical_tag_key, validate_tag_record, ValidationConfig};
use calamine::{Data, Reader, Xlsx};
use std::collections::{BTreeMap, HashMap};
use std::io::Cursor;
use std::path::Path;

/// Limite de segurança de bytes para leitura de planilhas `.xlsx` (64 MB).
pub const MAX_XLSX_BYTES: usize = 64 * 1024 * 1024;
/// Limite de segurança de bytes descompactados somados dentro do container ZIP `.xlsx` (256 MB).
pub const MAX_XLSX_UNCOMPRESSED_BYTES: u64 = 256 * 1024 * 1024;
/// Limite de segurança de entradas dentro do container ZIP `.xlsx`.
pub const MAX_XLSX_ENTRIES: usize = 2_000;
/// Limite de segurança de linhas processadas por planilha.
pub const MAX_XLSX_ROWS: usize = 100_000;

/// Valida limites anti-zip-bomb no container ZIP de um `.xlsx` lendo os bytes efetivamente
/// descompactados com `Read::take`, sem confiar apenas nos cabeçalhos de tamanho do ZIP.
fn validate_xlsx_zip_limits_with(
    bytes: &[u8],
    max_uncompressed_bytes: u64,
    max_entries: usize,
) -> Result<()> {
    use std::io::Read;

    let mut archive = zip::ZipArchive::new(Cursor::new(bytes))
        .map_err(|e| TagDbError::ExcelRead(format!("container ZIP .xlsx inválido: {e}")))?;
    if archive.len() > max_entries {
        return Err(TagDbError::ExcelRead(format!(
            "planilha .xlsx contém {} entradas no ZIP (limite máximo: {max_entries})",
            archive.len()
        )));
    }

    let mut total_uncompressed: u64 = 0;
    let mut buf = [0u8; 8192];
    for idx in 0..archive.len() {
        let entry = archive
            .by_index(idx)
            .map_err(|e| TagDbError::ExcelRead(format!("entrada ZIP #{idx} inválida: {e}")))?;
        let remaining = max_uncompressed_bytes.saturating_sub(total_uncompressed);
        let mut limited = entry.take(remaining.saturating_add(1));
        loop {
            let n = limited.read(&mut buf).map_err(|e| {
                TagDbError::ExcelRead(format!("falha ao descompactar entrada ZIP #{idx}: {e}"))
            })?;
            if n == 0 {
                break;
            }
            total_uncompressed = total_uncompressed.saturating_add(n as u64);
            if total_uncompressed > max_uncompressed_bytes {
                return Err(TagDbError::ExcelRead(format!(
                    "planilha .xlsx rejeitada: conteúdo descompactado excede o limite de {} MB (proteção anti-zip-bomb)",
                    max_uncompressed_bytes / (1024 * 1024)
                )));
            }
        }
    }
    Ok(())
}

fn validate_xlsx_zip_limits(bytes: &[u8]) -> Result<()> {
    validate_xlsx_zip_limits_with(bytes, MAX_XLSX_UNCOMPRESSED_BYTES, MAX_XLSX_ENTRIES)
}

/// Prévia estrutural de uma planilha Excel antes da importação definitiva.
#[derive(Debug, Clone)]
pub struct SheetPreview {
    /// Nome de todas as abas disponíveis no arquivo `.xlsx`.
    pub sheet_names: Vec<String>,
    /// Aba selecionada (detectada automaticamente ou escolhida pelo usuário).
    pub selected_sheet: String,
    /// Linha de cabeçalho detectada (1-indexed na planilha Excel).
    pub header_row_number: usize,
    /// Nomes dos cabeçalhos lidos da linha de cabeçalho.
    pub headers: Vec<String>,
    /// Primeiras linhas de amostra para conferência na etapa de mapeamento.
    pub sample_rows: Vec<Vec<String>>,
    /// Total estimado de linhas de dados abaixo do cabeçalho.
    pub total_rows: usize,
    /// Mapeamento sugerido automaticamente para os cabeçalhos encontrados.
    pub suggested_mapping: ColumnMapping,
    /// Indica se algum campo principal não foi reconhecido e requer atenção no mapeamento.
    pub needs_manual_mapping: bool,
}

/// Opções configuráveis para executar uma importação `.xlsx`.
#[derive(Debug, Clone, Default)]
pub struct ImportOptions {
    /// Aba específica a importar; quando `None`, seleciona automaticamente a melhor aba.
    pub sheet_name: Option<String>,
    /// Mapeamento de colunas; quando `None`, aplica detecção automática.
    pub mapping: Option<ColumnMapping>,
    /// Modo de gravação na base (`Merge` ou `Replace`).
    pub mode: ImportMode,
    /// Regras de validação.
    pub validation: ValidationConfig,
    /// Nome do usuário para rastreabilidade; quando `None`, obtém do ambiente.
    pub user: Option<String>,
}

/// Relatório detalhado retornado após cada importação.
#[derive(Debug, Clone)]
pub struct ImportReport {
    pub sheet_name: String,
    pub mode: ImportMode,
    pub inserted: usize,
    pub updated: usize,
    pub rejected: usize,
    pub skipped_blank: usize,
    pub total_tags_after: usize,
    pub inserted_tags: Vec<String>,
    pub updated_tags: Vec<String>,
    pub errors: Vec<RowError>,
    pub audit_entry: ImportAuditEntry,
}

/// Inspeciona um arquivo `.xlsx` no disco, retornando abas, cabeçalhos, amostras e mapeamento sugerido.
pub fn inspect_xlsx(path: &Path, preferred_sheet: Option<&str>) -> Result<SheetPreview> {
    let bytes = read_xlsx_file(path)?;
    inspect_xlsx_bytes(&bytes, preferred_sheet)
}

/// Inspeciona bytes de um arquivo `.xlsx` em memória.
pub fn inspect_xlsx_bytes(bytes: &[u8], preferred_sheet: Option<&str>) -> Result<SheetPreview> {
    if bytes.len() > MAX_XLSX_BYTES {
        return Err(TagDbError::ExcelRead(format!(
            "arquivo excede o limite de {} MB",
            MAX_XLSX_BYTES / (1024 * 1024)
        )));
    }
    validate_xlsx_zip_limits(bytes)?;
    let mut workbook: Xlsx<Cursor<&[u8]>> =
        Xlsx::new(Cursor::new(bytes)).map_err(|e| TagDbError::ExcelRead(e.to_string()))?;
    let sheet_names = workbook.sheet_names();
    if sheet_names.is_empty() {
        return Err(TagDbError::InvalidSheet(
            "arquivo .xlsx não contém nenhuma aba".to_string(),
        ));
    }

    let selected_sheet = match preferred_sheet {
        Some(name) if sheet_names.iter().any(|s| s == name) => name.to_string(),
        Some(name) => {
            return Err(TagDbError::InvalidSheet(format!(
                "aba '{name}' não encontrada (disponíveis: {})",
                sheet_names.join(", ")
            )));
        }
        None => choose_best_sheet(&mut workbook, &sheet_names)?,
    };

    let range = workbook
        .worksheet_range(&selected_sheet)
        .map_err(|e| TagDbError::ExcelRead(e.to_string()))?;

    let (header_idx, headers) = detect_header_row(&range)?;
    let suggested_mapping = auto_detect_mapping(&headers);
    let needs_manual_mapping = !suggested_mapping.is_complete_auto_match();

    let mut sample_rows = Vec::new();
    let mut total_rows = 0usize;
    for row in range.rows().skip(header_idx + 1) {
        if is_row_empty(row) {
            continue;
        }
        total_rows += 1;
        if sample_rows.len() < 5 {
            let cells: Vec<String> = (0..headers.len())
                .map(|c| row.get(c).map(cell_to_string).unwrap_or_default())
                .collect();
            sample_rows.push(cells);
        }
    }

    let start_row_excel = range.start().map_or(1, |(r, _)| r as usize + 1);
    Ok(SheetPreview {
        sheet_names,
        selected_sheet,
        header_row_number: start_row_excel + header_idx,
        headers,
        sample_rows,
        total_rows,
        suggested_mapping,
        needs_manual_mapping,
    })
}

/// Importa um arquivo `.xlsx` do disco para a base de tags informada.
pub fn import_xlsx(
    db: &mut TagDatabase,
    path: &Path,
    options: &ImportOptions,
) -> Result<ImportReport> {
    let bytes = read_xlsx_file(path)?;
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "planilha.xlsx".to_string());
    import_xlsx_bytes(db, &bytes, &file_name, options)
}

/// Importa bytes de um arquivo `.xlsx` em memória para a base de tags informada.
pub fn import_xlsx_bytes(
    db: &mut TagDatabase,
    bytes: &[u8],
    file_name: &str,
    options: &ImportOptions,
) -> Result<ImportReport> {
    if bytes.len() > MAX_XLSX_BYTES {
        return Err(TagDbError::ExcelRead(format!(
            "arquivo excede o limite de {} MB",
            MAX_XLSX_BYTES / (1024 * 1024)
        )));
    }
    validate_xlsx_zip_limits(bytes)?;
    let mut workbook: Xlsx<Cursor<&[u8]>> =
        Xlsx::new(Cursor::new(bytes)).map_err(|e| TagDbError::ExcelRead(e.to_string()))?;
    let sheet_names = workbook.sheet_names();
    if sheet_names.is_empty() {
        return Err(TagDbError::InvalidSheet(
            "arquivo .xlsx não contém nenhuma aba".to_string(),
        ));
    }

    let sheet_name = match options.sheet_name.as_deref() {
        Some(name) if sheet_names.iter().any(|s| s == name) => name.to_string(),
        Some(name) => {
            return Err(TagDbError::InvalidSheet(format!(
                "aba '{name}' não encontrada"
            )));
        }
        None => choose_best_sheet(&mut workbook, &sheet_names)?,
    };

    let range = workbook
        .worksheet_range(&sheet_name)
        .map_err(|e| TagDbError::ExcelRead(e.to_string()))?;

    let (header_idx, headers) = detect_header_row(&range)?;
    let mapping = match &options.mapping {
        Some(custom) => custom.clone(),
        None => auto_detect_mapping(&headers),
    };

    let tag_header = mapping.tag.as_deref().ok_or_else(|| {
        TagDbError::InvalidMapping(
            "coluna de Tag (chave única) não mapeada; associe uma coluna antes de importar"
                .to_string(),
        )
    })?;

    let header_index: HashMap<&str, usize> = headers
        .iter()
        .enumerate()
        .filter(|(_, h)| !h.trim().is_empty())
        .map(|(i, h)| (h.as_str(), i))
        .collect();

    let tag_col = *header_index.get(tag_header).ok_or_else(|| {
        TagDbError::InvalidMapping(format!(
            "coluna mapeada para Tag ('{tag_header}') não existe na aba '{sheet_name}'"
        ))
    })?;

    let resolve_opt = |col_name: Option<&str>| -> Option<usize> {
        col_name.and_then(|name| header_index.get(name).copied())
    };
    let desc_col = resolve_opt(mapping.description.as_deref());
    let unit_col = resolve_opt(mapping.unit.as_deref());
    let ll_col = resolve_opt(mapping.ll.as_deref());
    let l_col = resolve_opt(mapping.l.as_deref());
    let h_col = resolve_opt(mapping.h.as_deref());
    let hh_col = resolve_opt(mapping.hh.as_deref());
    let status_col = resolve_opt(mapping.status.as_deref());
    let origin_col = resolve_opt(mapping.origin.as_deref());

    let mapped_headers = mapping.mapped_headers();
    let extra_cols: Vec<(usize, String)> = headers
        .iter()
        .enumerate()
        .filter(|(_, h)| !h.trim().is_empty() && !mapped_headers.contains(h.as_str()))
        .map(|(i, h)| (i, h.clone()))
        .collect();

    let timestamp = now_rfc3339();
    let user = options
        .user
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(current_operator_name);

    let start_row_excel = range.start().map_or(1, |(r, _)| r as usize + 1);
    let mut parsed_records: Vec<(usize, TagRecord, bool)> = Vec::new();
    let mut errors: Vec<RowError> = Vec::new();
    let mut skipped_blank = 0usize;

    for (offset, row) in range.rows().skip(header_idx + 1).enumerate() {
        if offset >= MAX_XLSX_ROWS {
            return Err(TagDbError::ExcelRead(format!(
                "planilha excede o limite de {MAX_XLSX_ROWS} linhas"
            )));
        }
        if is_row_empty(row) {
            skipped_blank += 1;
            continue;
        }
        let excel_row_no = start_row_excel + header_idx + 1 + offset;
        let tag_raw = row.get(tag_col).map(cell_to_string).unwrap_or_default();
        let tag_trimmed = tag_raw.trim().to_string();

        if tag_trimmed.is_empty() {
            errors.push(RowError {
                row_number: excel_row_no,
                tag: String::new(),
                column: tag_header.to_string(),
                message: "Tag obrigatório está vazio".to_string(),
            });
            continue;
        }

        let description = desc_col
            .and_then(|c| row.get(c))
            .map(cell_to_string)
            .unwrap_or_default()
            .trim()
            .to_string();

        let engineering_unit = unit_col
            .and_then(|c| row.get(c))
            .map(cell_to_string)
            .unwrap_or_default()
            .trim()
            .to_string();

        let mut row_failed = false;
        let parse_alarm_col = |col_opt: Option<usize>,
                               label: &str,
                               errs: &mut Vec<RowError>|
         -> Option<Option<AlarmLimit>> {
            let Some(c) = col_opt else {
                return Some(None);
            };
            let Some(cell) = row.get(c) else {
                return Some(None);
            };
            match parse_alarm_data(cell) {
                Ok(limit) => Some(limit),
                Err(msg) => {
                    errs.push(RowError {
                        row_number: excel_row_no,
                        tag: tag_trimmed.clone(),
                        column: headers.get(c).cloned().unwrap_or_else(|| label.to_string()),
                        message: msg,
                    });
                    None
                }
            }
        };

        let ll = match parse_alarm_col(ll_col, "LL", &mut errors) {
            Some(v) => v,
            None => {
                row_failed = true;
                None
            }
        };
        let l = match parse_alarm_col(l_col, "L", &mut errors) {
            Some(v) => v,
            None => {
                row_failed = true;
                None
            }
        };
        let h = match parse_alarm_col(h_col, "H", &mut errors) {
            Some(v) => v,
            None => {
                row_failed = true;
                None
            }
        };
        let hh = match parse_alarm_col(hh_col, "HH", &mut errors) {
            Some(v) => v,
            None => {
                row_failed = true;
                None
            }
        };

        if row_failed {
            continue;
        }

        let status_cell_raw = status_col
            .and_then(|c| row.get(c))
            .map(cell_to_string)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let row_has_status = status_cell_raw.is_some();
        let status = status_cell_raw
            .as_deref()
            .map(TagStatus::parse_str)
            .unwrap_or(TagStatus::Active);

        let origin = origin_col
            .and_then(|c| row.get(c))
            .map(cell_to_string)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("excel:{file_name}"));

        let mut extra_columns = BTreeMap::new();
        for (idx, col_name) in &extra_cols {
            let val = row.get(*idx).map(cell_to_string).unwrap_or_default();
            if !val.trim().is_empty() {
                extra_columns.insert(col_name.clone(), val.trim().to_string());
            }
        }

        let record = TagRecord {
            tag: tag_trimmed.clone(),
            description,
            engineering_unit,
            alarms: AlarmLimits { ll, l, h, hh },
            updated_at: timestamp.clone(),
            origin,
            status,
            extra_columns,
        };

        if let Err(err) = validate_tag_record(&record, &options.validation) {
            errors.push(RowError {
                row_number: excel_row_no,
                tag: tag_trimmed,
                column: "Validação".to_string(),
                message: err.to_string(),
            });
            continue;
        }

        parsed_records.push((excel_row_no, record, row_has_status));
    }

    if options.mode == ImportMode::Replace {
        if parsed_records.is_empty() {
            return Err(TagDbError::Validation(
                "nenhum registro válido encontrado; substituição completa abortada para proteger a base atual"
                    .to_string(),
            ));
        }
        db.records.clear();
        db.extra_column_order.clear();
    }

    db.register_extra_columns(extra_cols.iter().map(|(_, name)| name.clone()));

    let mut inserted = 0usize;
    let mut updated = 0usize;
    let mut inserted_tags = Vec::new();
    let mut updated_tags = Vec::new();

    for (excel_row_no, record, row_has_status) in parsed_records {
        let tag_label = record.tag.clone();
        let was_new = if options.mode == ImportMode::Merge {
            match db.merge_validated(record, row_has_status) {
                Ok(is_new) => is_new,
                Err(err) => {
                    errors.push(RowError {
                        row_number: excel_row_no,
                        tag: tag_label,
                        column: "Alarmes".to_string(),
                        message: err.to_string(),
                    });
                    continue;
                }
            }
        } else {
            db.upsert_validated(record)
        };
        if was_new {
            inserted += 1;
            inserted_tags.push(tag_label);
        } else {
            updated += 1;
            updated_tags.push(tag_label);
        }
    }

    let rejected = errors.len();
    db.last_import_at = Some(timestamp.clone());

    let audit_entry = ImportAuditEntry {
        timestamp,
        user,
        file_name: file_name.to_string(),
        sheet_name: sheet_name.clone(),
        mode: options.mode,
        inserted,
        updated,
        rejected,
        errors: errors.clone(),
    };
    db.audit_log.push(audit_entry.clone());

    Ok(ImportReport {
        sheet_name,
        mode: options.mode,
        inserted,
        updated,
        rejected,
        skipped_blank,
        total_tags_after: db.len(),
        inserted_tags,
        updated_tags,
        errors,
        audit_entry,
    })
}

fn read_xlsx_file(path: &Path) -> Result<Vec<u8>> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase());
    if ext.as_deref() != Some("xlsx") {
        return Err(TagDbError::ExcelRead(
            "formato não suportado: selecione um arquivo .xlsx".to_string(),
        ));
    }
    let meta = std::fs::metadata(path)?;
    if meta.len() > MAX_XLSX_BYTES as u64 {
        return Err(TagDbError::ExcelRead(format!(
            "arquivo excede o limite de {} MB",
            MAX_XLSX_BYTES / (1024 * 1024)
        )));
    }
    Ok(std::fs::read(path)?)
}

fn choose_best_sheet(workbook: &mut Xlsx<Cursor<&[u8]>>, sheet_names: &[String]) -> Result<String> {
    let mut best: Option<(usize, usize, String)> = None;
    for name in sheet_names {
        let Ok(range) = workbook.worksheet_range(name) else {
            continue;
        };
        let Ok((_, headers)) = detect_header_row(&range) else {
            continue;
        };
        let mapping = auto_detect_mapping(&headers);
        let score = mapping.match_score();
        let rows = range.height();
        let replace = match &best {
            None => true,
            Some((best_score, best_rows, _)) => {
                score > *best_score || (score == *best_score && rows > *best_rows)
            }
        };
        if replace {
            best = Some((score, rows, name.clone()));
        }
    }

    best.map(|(_, _, name)| name)
        .or_else(|| sheet_names.first().cloned())
        .ok_or_else(|| TagDbError::InvalidSheet("nenhuma aba legível no arquivo .xlsx".to_string()))
}

fn detect_header_row(range: &calamine::Range<Data>) -> Result<(usize, Vec<String>)> {
    let mut best_candidate: Option<(usize, usize, Vec<String>)> = None;
    let mut first_non_empty: Option<(usize, Vec<String>)> = None;

    for (idx, row) in range.rows().take(15).enumerate() {
        if is_row_empty(row) {
            continue;
        }
        let headers: Vec<String> = row
            .iter()
            .map(cell_to_string)
            .map(|s| s.trim().to_string())
            .collect();
        let non_empty_count = headers.iter().filter(|h| !h.is_empty()).count();
        if first_non_empty.is_none() && non_empty_count >= 1 {
            first_non_empty = Some((idx, headers.clone()));
        }
        let score = auto_detect_mapping(&headers).match_score();
        if score > 0 {
            let replace = match &best_candidate {
                None => true,
                Some((best_score, _, _)) => score > *best_score,
            };
            if replace {
                best_candidate = Some((score, idx, headers));
            }
        }
    }

    if let Some((_, idx, headers)) = best_candidate {
        return Ok((idx, deduplicate_headers(headers)));
    }
    if let Some((idx, headers)) = first_non_empty {
        return Ok((idx, deduplicate_headers(headers)));
    }
    Err(TagDbError::InvalidSheet(
        "aba está vazia ou não possui cabeçalhos legíveis".to_string(),
    ))
}

fn deduplicate_headers(headers: Vec<String>) -> Vec<String> {
    let mut seen: HashMap<String, usize> = HashMap::new();
    headers
        .into_iter()
        .map(|h| {
            let trimmed = h.trim().to_string();
            if trimmed.is_empty() {
                return String::new();
            }
            let key = canonical_tag_key(&trimmed);
            let count = seen.entry(key).or_insert(0);
            *count += 1;
            if *count == 1 {
                trimmed
            } else {
                format!("{trimmed} ({count})")
            }
        })
        .collect()
}

fn is_row_empty(row: &[Data]) -> bool {
    row.iter().all(|c| match c {
        Data::Empty => true,
        Data::String(s) => s.trim().is_empty(),
        _ => false,
    })
}

fn cell_to_string(cell: &Data) -> String {
    match cell {
        Data::Empty => String::new(),
        Data::String(s) => s.clone(),
        Data::Int(i) => i.to_string(),
        Data::Float(f) => {
            if f.fract().abs() <= 1e-9 && f.abs() < 1e15 {
                format!("{:.0}", f)
            } else {
                format!("{f}")
            }
        }
        Data::Bool(b) => if *b { "TRUE" } else { "FALSE" }.to_string(),
        Data::DateTime(dt) => dt.to_string(),
        Data::DateTimeIso(s) | Data::DurationIso(s) => s.clone(),
        Data::Error(e) => format!("#ERR:{e:?}"),
    }
}

fn parse_alarm_data(cell: &Data) -> std::result::Result<Option<AlarmLimit>, String> {
    match cell {
        Data::Empty => Ok(None),
        Data::Float(f) => {
            if f.is_finite() {
                Ok(Some(AlarmLimit::Value(*f)))
            } else {
                Err("valor numérico de alarme não finito".to_string())
            }
        }
        Data::Int(i) => Ok(Some(AlarmLimit::Value(*i as f64))),
        Data::Bool(b) => {
            if *b {
                Ok(Some(AlarmLimit::Configured))
            } else {
                Ok(None)
            }
        }
        Data::String(s) => AlarmLimit::parse_cell(s),
        Data::Error(e) => Err(format!("célula com erro de fórmula Excel ({e:?})")),
        Data::DateTime(_) | Data::DateTimeIso(_) | Data::DurationIso(_) => {
            Err("célula de alarme contém data/hora em vez de número ou 'X'".to_string())
        }
    }
}

#[cfg(test)]
mod zip_security_tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;
    use zip::{CompressionMethod, ZipWriter};

    #[test]
    fn rejects_synthetic_zip_bomb_exceeding_uncompressed_limit() {
        let mut cursor = Cursor::new(Vec::<u8>::new());
        {
            let mut zw = ZipWriter::new(&mut cursor);
            let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
            zw.start_file("xl/worksheets/sheet1.xml", opts)
                .expect("start zip entry");
            // 1 MiB of zeros compresses down to ~1 KiB
            let chunk = vec![0u8; 64 * 1024];
            for _ in 0..16 {
                zw.write_all(&chunk).expect("write zeros");
            }
            zw.finish().expect("finish zip");
        }
        let zip_bytes = cursor.into_inner();
        assert!(
            zip_bytes.len() < 16 * 1024,
            "compressed bomb should be tiny, got {} bytes",
            zip_bytes.len()
        );

        let err = validate_xlsx_zip_limits_with(&zip_bytes, 64 * 1024, MAX_XLSX_ENTRIES)
            .expect_err("zip bomb exceeding uncompressed limit must be rejected");
        assert!(
            err.to_string().contains("zip-bomb") || err.to_string().contains("excede o limite"),
            "unexpected error: {err}"
        );
    }

    #[test]
    fn rejects_xlsx_zip_exceeding_max_entries_limit() {
        let mut cursor = Cursor::new(Vec::<u8>::new());
        {
            let mut zw = ZipWriter::new(&mut cursor);
            let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
            for i in 0..=MAX_XLSX_ENTRIES {
                zw.start_file(format!("e{i}.xml"), opts)
                    .expect("start entry");
            }
            zw.finish().expect("finish zip");
        }
        let zip_bytes = cursor.into_inner();
        let err = inspect_xlsx_bytes(&zip_bytes, None)
            .expect_err("archive exceeding MAX_XLSX_ENTRIES must be rejected");
        assert!(
            err.to_string().contains("entradas no ZIP"),
            "unexpected error: {err}"
        );
    }
}
