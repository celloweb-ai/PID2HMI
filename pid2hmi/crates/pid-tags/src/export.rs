//! Serviço de exportação da base de tags para `.xlsx` e geração de modelo padrão
//! usando `rust_xlsxwriter` (MIT OR Apache-2.0).

use crate::error::{Result, TagDbError};
use crate::model::{AlarmLimit, TagDatabase};
use rust_xlsxwriter::{Color, DataValidation, Format, FormatAlign, FormatBorder, Workbook};
use std::path::Path;

/// Cabeçalhos padronizados gerados na exportação (100% compatíveis com a reimportação).
pub const EXPORT_STANDARD_HEADERS: &[&str] = &[
    "Tag",
    "Descrição",
    "Unidade de Engenharia",
    "LL",
    "L",
    "H",
    "HH",
    "Status",
    "Origem",
    "Última Atualização",
];

/// Exporta toda a base de tags para um arquivo `.xlsx` compatível com edição externa e reimportação.
pub fn export_xlsx(db: &TagDatabase, path: &Path) -> Result<()> {
    let bytes = export_xlsx_bytes(db)?;
    crate::storage::write_file_atomic(path, &bytes)
}

/// Gera os bytes `.xlsx` da base completa preservando todas as colunas adicionais.
pub fn export_xlsx_bytes(db: &TagDatabase) -> Result<Vec<u8>> {
    let mut workbook = Workbook::new();
    let worksheet = workbook.add_worksheet();
    worksheet
        .set_name("Lista de Tags")
        .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;

    let header_fmt = Format::new()
        .set_bold()
        .set_font_color(Color::White)
        .set_background_color(Color::RGB(0x1B365D))
        .set_align(FormatAlign::Center)
        .set_border(FormatBorder::Thin);
    let extra_header_fmt = Format::new()
        .set_bold()
        .set_font_color(Color::White)
        .set_background_color(Color::RGB(0x2F5597))
        .set_align(FormatAlign::Center)
        .set_border(FormatBorder::Thin);
    let num_fmt = Format::new().set_num_format("#,##0.00");
    let flag_fmt = Format::new().set_align(FormatAlign::Center).set_bold();

    let mut all_extra_cols = db.extra_column_order.clone();
    for rec in db.records.values() {
        for key in rec.extra_columns.keys() {
            if !all_extra_cols.iter().any(|existing| existing == key) {
                all_extra_cols.push(key.clone());
            }
        }
    }

    for (idx, header) in EXPORT_STANDARD_HEADERS.iter().enumerate() {
        let col = u16::try_from(idx)
            .map_err(|_| TagDbError::ExcelWrite("excesso de colunas".to_string()))?;
        worksheet
            .write_string_with_format(0, col, *header, &header_fmt)
            .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;
    }

    let extra_start = EXPORT_STANDARD_HEADERS.len();
    for (offset, extra_name) in all_extra_cols.iter().enumerate() {
        let col = u16::try_from(extra_start + offset)
            .map_err(|_| TagDbError::ExcelWrite("excesso de colunas adicionais".to_string()))?;
        worksheet
            .write_string_with_format(0, col, extra_name, &extra_header_fmt)
            .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;
    }

    for (row_offset, rec) in db.records.values().enumerate() {
        let row = u32::try_from(row_offset + 1)
            .map_err(|_| TagDbError::ExcelWrite("excesso de linhas".to_string()))?;

        worksheet
            .write_string(row, 0, &rec.tag)
            .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;
        worksheet
            .write_string(row, 1, &rec.description)
            .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;
        worksheet
            .write_string(row, 2, &rec.engineering_unit)
            .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;

        write_alarm_cell(
            worksheet,
            row,
            3,
            rec.alarms.ll.as_ref(),
            &num_fmt,
            &flag_fmt,
        )?;
        write_alarm_cell(
            worksheet,
            row,
            4,
            rec.alarms.l.as_ref(),
            &num_fmt,
            &flag_fmt,
        )?;
        write_alarm_cell(
            worksheet,
            row,
            5,
            rec.alarms.h.as_ref(),
            &num_fmt,
            &flag_fmt,
        )?;
        write_alarm_cell(
            worksheet,
            row,
            6,
            rec.alarms.hh.as_ref(),
            &num_fmt,
            &flag_fmt,
        )?;

        worksheet
            .write_string(row, 7, rec.status.label_pt())
            .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;
        worksheet
            .write_string(row, 8, &rec.origin)
            .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;
        worksheet
            .write_string(row, 9, &rec.updated_at)
            .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;

        for (offset, col_name) in all_extra_cols.iter().enumerate() {
            if let Some(val) = rec.extra_columns.get(col_name) {
                let col = u16::try_from(extra_start + offset)
                    .map_err(|_| TagDbError::ExcelWrite("excesso de colunas".to_string()))?;
                worksheet
                    .write_string(row, col, val)
                    .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;
            }
        }
    }

    // Larguras confortáveis para edição externa.
    let widths = [18.0, 38.0, 22.0, 12.0, 12.0, 12.0, 12.0, 20.0, 26.0, 24.0];
    for (idx, width) in widths.iter().enumerate() {
        if let Ok(col) = u16::try_from(idx) {
            let _ = worksheet.set_column_width(col, *width);
        }
    }
    for offset in 0..all_extra_cols.len() {
        if let Ok(col) = u16::try_from(extra_start + offset) {
            let _ = worksheet.set_column_width(col, 18.0);
        }
    }

    let _ = worksheet.set_freeze_panes(1, 0);
    if !db.records.is_empty() {
        if let (Ok(last_row), Ok(last_col)) = (
            u32::try_from(db.records.len()),
            u16::try_from(EXPORT_STANDARD_HEADERS.len() + all_extra_cols.len() - 1),
        ) {
            let _ = worksheet.autofilter(0, 0, last_row, last_col);
        }
    }

    workbook
        .save_to_buffer()
        .map_err(|e| TagDbError::ExcelWrite(e.to_string()))
}

/// Gera o modelo padrão de planilha `.xlsx` para download no caminho informado.
pub fn generate_template_xlsx(path: &Path) -> Result<()> {
    let bytes = generate_template_xlsx_bytes()?;
    crate::storage::write_file_atomic(path, &bytes)
}

/// Gera os bytes `.xlsx` do modelo padrão contendo:
/// - Aba `"Lista de Tags"` com cabeçalhos esperados, exemplos (numérico e marcador `"X"`) e formatação numérica;
/// - Aba `"Instruções"` com orientações de preenchimento, campos obrigatórios e regra `LL < L < H < HH`.
pub fn generate_template_xlsx_bytes() -> Result<Vec<u8>> {
    let mut workbook = Workbook::new();

    let header_req_fmt = Format::new()
        .set_bold()
        .set_font_color(Color::White)
        .set_background_color(Color::RGB(0x1B365D))
        .set_align(FormatAlign::Center)
        .set_border(FormatBorder::Thin);
    let header_opt_fmt = Format::new()
        .set_bold()
        .set_font_color(Color::White)
        .set_background_color(Color::RGB(0x2F5597))
        .set_align(FormatAlign::Center)
        .set_border(FormatBorder::Thin);
    let num_fmt = Format::new().set_num_format("#,##0.00");
    let flag_fmt = Format::new().set_align(FormatAlign::Center).set_bold();
    let title_fmt = Format::new().set_bold().set_font_size(13.0);
    let bold_fmt = Format::new().set_bold();

    // Aba 1: Lista de Tags
    let sheet = workbook.add_worksheet();
    sheet
        .set_name("Lista de Tags")
        .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;

    let template_headers: [(&str, bool, f64); 10] = [
        ("Tag", true, 18.0),
        ("Descrição", false, 38.0),
        ("Unidade de Engenharia", true, 22.0),
        ("LL", false, 12.0),
        ("L", false, 12.0),
        ("H", false, 12.0),
        ("HH", false, 12.0),
        ("Status", false, 18.0),
        ("Function Tag", false, 18.0),
        ("Seção", false, 16.0),
    ];

    for (idx, (name, required, width)) in template_headers.iter().enumerate() {
        let col = u16::try_from(idx)
            .map_err(|_| TagDbError::ExcelWrite("índice de coluna inválido".to_string()))?;
        let fmt = if *required {
            &header_req_fmt
        } else {
            &header_opt_fmt
        };
        sheet
            .write_string_with_format(0, col, *name, fmt)
            .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;
        let _ = sheet.set_column_width(col, *width);
    }

    // Linha 2: Exemplo com limites numéricos decimais (LL < L < H < HH)
    sheet
        .write_string(1, 0, "PIT-1001-01")
        .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;
    sheet
        .write_string(1, 1, "Pressão de descarga da bomba principal")
        .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;
    sheet
        .write_string(1, 2, "bar g")
        .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;
    sheet
        .write_number_with_format(1, 3, 2.50, &num_fmt)
        .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;
    sheet
        .write_number_with_format(1, 4, 4.00, &num_fmt)
        .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;
    sheet
        .write_number_with_format(1, 5, 12.00, &num_fmt)
        .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;
    sheet
        .write_number_with_format(1, 6, 15.00, &num_fmt)
        .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;
    sheet
        .write_string(1, 7, "Ativo")
        .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;
    sheet
        .write_string(1, 8, "PI-1001-01")
        .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;
    sheet
        .write_string(1, 9, "Processo")
        .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;

    // Linha 3: Exemplo com marcadores "X" (lista de alarmes configurados)
    sheet
        .write_string(2, 0, "TIT-1002-02")
        .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;
    sheet
        .write_string(2, 1, "Temperatura de saída do trocador")
        .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;
    sheet
        .write_string(2, 2, "deg C")
        .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;
    sheet
        .write_string_with_format(2, 3, "X", &flag_fmt)
        .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;
    sheet
        .write_string(2, 4, "")
        .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;
    sheet
        .write_string_with_format(2, 5, "X", &flag_fmt)
        .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;
    sheet
        .write_string_with_format(2, 6, "X", &flag_fmt)
        .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;
    sheet
        .write_string(2, 7, "Ativo")
        .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;
    sheet
        .write_string(2, 8, "TI-1002-02")
        .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;
    sheet
        .write_string(2, 9, "Utilidades")
        .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;

    // Linha 4: Exemplo de instrumento de nível com limites parciais (apenas L e H)
    sheet
        .write_string(3, 0, "LIT-1003-01")
        .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;
    sheet
        .write_string(3, 1, "Nível do vaso separador")
        .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;
    sheet
        .write_string(3, 2, "%")
        .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;
    sheet
        .write_number_with_format(3, 3, 10.00, &num_fmt)
        .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;
    sheet
        .write_number_with_format(3, 4, 20.00, &num_fmt)
        .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;
    sheet
        .write_number_with_format(3, 5, 80.00, &num_fmt)
        .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;
    sheet
        .write_number_with_format(3, 6, 90.00, &num_fmt)
        .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;
    sheet
        .write_string(3, 7, "Ativo")
        .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;
    sheet
        .write_string(3, 8, "LI-1003-01")
        .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;
    sheet
        .write_string(3, 9, "Processo")
        .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;

    // Linha 5: Exemplo de válvula discreta (sem unidade numérica obrigatória)
    sheet
        .write_string(4, 0, "XV-1004-01")
        .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;
    sheet
        .write_string(4, 1, "Válvula de bloqueio de entrada")
        .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;
    sheet
        .write_string(4, 2, "")
        .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;
    sheet
        .write_string(4, 7, "Ativo")
        .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;
    sheet
        .write_string(4, 8, "VALVE")
        .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;
    sheet
        .write_string(4, 9, "Bloqueio")
        .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;

    // Validação de lista suspensa na coluna Status (linhas 2 a 1000)
    let status_validation = DataValidation::new()
        .allow_list_strings(&["Ativo", "Inativo", "Tachado", "Escopo Futuro"])
        .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?
        .set_input_title("Status do Tag")
        .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?
        .set_input_message("Selecione: Ativo, Inativo, Tachado ou Escopo Futuro.")
        .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;
    let _ = sheet.add_data_validation(1, 7, 999, 7, &status_validation);
    let _ = sheet.autofilter(0, 0, 999, 9);

    let _ = sheet.set_freeze_panes(1, 0);

    // Aba 2: Instruções de preenchimento
    let help = workbook.add_worksheet();
    help.set_name("Instruções")
        .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;
    let _ = help.set_column_width(0, 28.0);
    let _ = help.set_column_width(1, 84.0);

    help.write_string_with_format(0, 0, "PID2HMI — Modelo Padrão de Base de Tags", &title_fmt)
        .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;

    let rows: [(&str, &str); 10] = [
        (
            "Campo obrigatório: Tag",
            "Identificador único do instrumento ou equipamento (ex.: PIT-1001-01). Não pode ficar vazio nem duplicado.",
        ),
        (
            "Descrição",
            "Descrição funcional ou localização do tag para exibição nas telas HMI normalizadas.",
        ),
        (
            "Unidade de Engenharia",
            "Obrigatória quando houver limites numéricos de alarme (ex.: bar g, deg C, m3/hr, %, mm).",
        ),
        (
            "Limites LL, L, H, HH",
            "Aceitam números decimais (ex.: 2.50 ou 2,50) OU marcador 'X' (quando o alarme existe sem setpoint numérico).",
        ),
        (
            "Regra de consistência",
            "Quando numéricos, todos os limites presentes devem obedecer estritamente: LL < L < H < HH.",
        ),
        (
            "Status",
            "Valores aceitos: Ativo, Inativo, Tachado / Excluído, Escopo Futuro (padrão: Ativo se vazio).",
        ),
        (
            "Colunas adicionais",
            "Você pode adicionar quaisquer colunas extras (ex.: Function Tag, Seção, Área, Loop). Todas serão preservadas na importação e exportação.",
        ),
        (
            "Mapeamento de colunas",
            "Se a sua planilha usar outros nomes de coluna, o PID2HMI permite associar cada coluna na tela de importação.",
        ),
        (
            "Reimportação segura",
            "Ao reimportar no modo Mesclar, tags existentes são atualizados, novos são incluídos e tags ausentes não são apagados.",
        ),
        (
            "Linhas de exemplo",
            "Substitua ou remova as linhas de exemplo na aba 'Lista de Tags' antes de importar sua base oficial.",
        ),
    ];

    for (idx, (topic, desc)) in rows.iter().enumerate() {
        let r = (idx + 2) as u32;
        help.write_string_with_format(r, 0, *topic, &bold_fmt)
            .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;
        help.write_string(r, 1, *desc)
            .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;
    }

    workbook
        .save_to_buffer()
        .map_err(|e| TagDbError::ExcelWrite(e.to_string()))
}

fn write_alarm_cell(
    sheet: &mut rust_xlsxwriter::Worksheet,
    row: u32,
    col: u16,
    limit: Option<&AlarmLimit>,
    num_fmt: &Format,
    flag_fmt: &Format,
) -> Result<()> {
    match limit {
        Some(AlarmLimit::Value(v)) => {
            sheet
                .write_number_with_format(row, col, *v, num_fmt)
                .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;
        }
        Some(AlarmLimit::Configured) => {
            sheet
                .write_string_with_format(row, col, "X", flag_fmt)
                .map_err(|e| TagDbError::ExcelWrite(e.to_string()))?;
        }
        None => {}
    }
    Ok(())
}
