use pid_tags::{
    export_xlsx_bytes, generate_template_xlsx_bytes, import_xlsx_bytes, inspect_xlsx_bytes,
    load_database, save_database, validate_alarm_consistency, AlarmLimit, AlarmLimits,
    ColumnMapping, ImportMode, ImportOptions, TagDatabase, TagRecord, TagStatus, ValidationConfig,
};
use rust_xlsxwriter::Workbook;

fn build_synthetic_multisheet_xlsx() -> Vec<u8> {
    let mut wb = Workbook::new();

    // Aba 1: Resumo (não deve ser selecionada automaticamente)
    let resumo = wb.add_worksheet();
    resumo.set_name("Resumo").unwrap();
    resumo.write_string(0, 0, "Resumo Gerencial").unwrap();
    resumo.write_string(1, 0, "Total de tags").unwrap();
    resumo.write_number(1, 1, 3.0).unwrap();

    // Aba 2: Lista de Tags (com colunas extras e ambos os formatos de alarme: numérico e "X")
    let sheet = wb.add_worksheet();
    sheet.set_name("Lista de Tags").unwrap();
    let headers = [
        "Seção",
        "Página",
        "S No",
        "Tag No",
        "Function Tag",
        "Unidade de Engenharia",
        "LL",
        "L",
        "H",
        "HH",
        "Descrição / Localização",
        "Status",
    ];
    for (c, h) in headers.iter().enumerate() {
        sheet.write_string(0, c as u16, *h).unwrap();
    }

    // Linha 2: alarme com marcador "X"
    sheet.write_string(1, 0, "Topside").unwrap();
    sheet.write_number(1, 1, 5.0).unwrap();
    sheet.write_number(1, 2, 1.0).unwrap();
    sheet.write_string(1, 3, "PIT-1001-08").unwrap();
    sheet.write_string(1, 4, "PI-1001-08").unwrap();
    sheet.write_string(1, 5, "bar g").unwrap();
    sheet.write_string(1, 6, "X").unwrap();
    sheet.write_string(1, 9, "X").unwrap();
    sheet
        .write_string(1, 10, "Pressão entrada coletor")
        .unwrap();
    sheet.write_string(1, 11, "Ativo").unwrap();

    // Linha 3: limites numéricos válidos LL < L < H < HH
    sheet.write_string(2, 0, "Marine").unwrap();
    sheet.write_number(2, 1, 12.0).unwrap();
    sheet.write_number(2, 2, 2.0).unwrap();
    sheet.write_string(2, 3, "TIT-2001-01").unwrap();
    sheet.write_string(2, 4, "TI-2001-01").unwrap();
    sheet.write_string(2, 5, "deg C").unwrap();
    sheet.write_number(2, 6, 10.5).unwrap();
    sheet.write_number(2, 7, 20.0).unwrap();
    sheet.write_number(2, 8, 85.25).unwrap();
    sheet.write_number(2, 9, 100.0).unwrap();
    sheet.write_string(2, 10, "Temperatura saída vaso").unwrap();
    sheet.write_string(2, 11, "Ativo").unwrap();

    // Linha 4: status futuro
    sheet.write_string(3, 0, "Topside").unwrap();
    sheet.write_number(3, 1, 15.0).unwrap();
    sheet.write_number(3, 2, 3.0).unwrap();
    sheet.write_string(3, 3, "LIT-3001-04").unwrap();
    sheet.write_string(3, 4, "LI-3001-04").unwrap();
    sheet.write_string(3, 5, "%").unwrap();
    sheet.write_number(3, 7, 15.0).unwrap();
    sheet.write_number(3, 8, 85.0).unwrap();
    sheet.write_string(3, 10, "Nível tanque reserva").unwrap();
    sheet.write_string(3, 11, "Future Scope (Tachado)").unwrap();

    wb.save_to_buffer().unwrap()
}

#[test]
fn multisheet_auto_detection_import_and_extra_columns_preserved() {
    let bytes = build_synthetic_multisheet_xlsx();
    let preview = inspect_xlsx_bytes(&bytes, None).expect("inspect deve funcionar");
    assert_eq!(preview.selected_sheet, "Lista de Tags");
    assert!(!preview.needs_manual_mapping);
    assert_eq!(preview.total_rows, 3);
    assert_eq!(preview.suggested_mapping.tag.as_deref(), Some("Tag No"));

    let mut db = TagDatabase::new();
    let opts = ImportOptions {
        user: Some("engenheiro-teste".to_string()),
        ..ImportOptions::default()
    };
    let report = import_xlsx_bytes(&mut db, &bytes, "sintetico.xlsx", &opts)
        .expect("importação deve passar");

    assert_eq!(report.inserted, 3);
    assert_eq!(report.updated, 0);
    assert_eq!(report.rejected, 0);
    assert_eq!(db.len(), 3);
    assert!(db.last_import_at.is_some());
    assert_eq!(db.audit_log.len(), 1);
    assert_eq!(db.audit_log[0].user, "engenheiro-teste");
    assert_eq!(db.audit_log[0].file_name, "sintetico.xlsx");

    let pit = db.get("pit-1001-08").expect("busca case-insensitive");
    assert_eq!(pit.engineering_unit, "bar g");
    assert_eq!(pit.alarms.ll, Some(AlarmLimit::Configured));
    assert_eq!(pit.alarms.l, None);
    assert_eq!(pit.alarms.hh, Some(AlarmLimit::Configured));
    assert_eq!(
        pit.extra_columns.get("Seção").map(String::as_str),
        Some("Topside")
    );
    assert_eq!(pit.function_tag(), Some("PI-1001-08"));

    let tit = db.get("TIT-2001-01").expect("TIT deve existir");
    assert_eq!(tit.alarms.ll, Some(AlarmLimit::Value(10.5)));
    assert_eq!(tit.alarms.l, Some(AlarmLimit::Value(20.0)));
    assert_eq!(tit.alarms.h, Some(AlarmLimit::Value(85.25)));
    assert_eq!(tit.alarms.hh, Some(AlarmLimit::Value(100.0)));
    assert_eq!(tit.alarms.normal_operating_band(), Some((20.0, 85.25)));

    let lit = db.get("LIT-3001-04").expect("LIT deve existir");
    assert_eq!(lit.status, TagStatus::Future);
}

#[test]
fn export_edit_reimport_roundtrip_merges_without_duplicates_or_data_loss() {
    let initial_bytes = build_synthetic_multisheet_xlsx();
    let mut db = TagDatabase::new();
    import_xlsx_bytes(
        &mut db,
        &initial_bytes,
        "inicial.xlsx",
        &ImportOptions::default(),
    )
    .unwrap();

    // Exporta toda a base para Excel
    let exported = export_xlsx_bytes(&db).expect("exportação xlsx");
    let preview = inspect_xlsx_bytes(&exported, None).expect("inspeção do exportado");
    assert_eq!(preview.total_rows, 3);
    assert!(!preview.needs_manual_mapping);

    // Simula edição externa: nova planilha contendo 1 tag atualizado e 1 tag novo (sem os outros 2)
    let mut wb = Workbook::new();
    let sheet = wb.add_worksheet();
    sheet.set_name("Lista de Tags").unwrap();
    let headers = [
        "Tag",
        "Descrição",
        "Unidade de Engenharia",
        "LL",
        "L",
        "H",
        "HH",
        "Status",
        "Área",
    ];
    for (c, h) in headers.iter().enumerate() {
        sheet.write_string(0, c as u16, *h).unwrap();
    }
    // Atualiza TIT-2001-01 com novos limites numéricos e nova coluna extra "Área"
    sheet.write_string(1, 0, "TIT-2001-01").unwrap();
    sheet
        .write_string(1, 1, "Temperatura revisada vaso principal")
        .unwrap();
    sheet.write_string(1, 2, "deg C").unwrap();
    sheet.write_number(1, 3, 15.0).unwrap();
    sheet.write_number(1, 4, 25.0).unwrap();
    sheet.write_number(1, 5, 90.0).unwrap();
    sheet.write_number(1, 6, 110.0).unwrap();
    sheet.write_string(1, 7, "Ativo").unwrap();
    sheet.write_string(1, 8, "U-200").unwrap();

    // Novo tag FIT-4001-01
    sheet.write_string(2, 0, "FIT-4001-01").unwrap();
    sheet
        .write_string(2, 1, "Vazão de gás combustível")
        .unwrap();
    sheet.write_string(2, 2, "m3/hr").unwrap();
    sheet.write_number(2, 4, 100.0).unwrap();
    sheet.write_number(2, 5, 500.0).unwrap();
    sheet.write_string(2, 7, "Ativo").unwrap();
    sheet.write_string(2, 8, "U-400").unwrap();

    let edited_bytes = wb.save_to_buffer().unwrap();
    let rep = import_xlsx_bytes(
        &mut db,
        &edited_bytes,
        "editado.xlsx",
        &ImportOptions {
            mode: ImportMode::Merge,
            ..ImportOptions::default()
        },
    )
    .expect("reimportação em modo mesclar");

    assert_eq!(rep.inserted, 1);
    assert_eq!(rep.updated, 1);
    assert_eq!(rep.rejected, 0);
    assert_eq!(
        db.len(),
        4,
        "tags ausentes não podem ser apagados nem duplicados"
    );

    let tit = db.get("TIT-2001-01").unwrap();
    assert_eq!(tit.description, "Temperatura revisada vaso principal");
    assert_eq!(tit.alarms.hh, Some(AlarmLimit::Value(110.0)));
    // Coluna extra antiga preservada + nova coluna extra incorporada
    assert_eq!(
        tit.extra_columns.get("Seção").map(String::as_str),
        Some("Marine")
    );
    assert_eq!(
        tit.extra_columns.get("Área").map(String::as_str),
        Some("U-200")
    );
    assert!(
        db.get("PIT-1001-08").is_some(),
        "tag não presente deve ser mantido"
    );
    assert!(
        db.get("FIT-4001-01").is_some(),
        "novo tag deve ser incluído"
    );
}

#[test]
fn validates_alarm_order_and_reports_invalid_rows() {
    // Validação direta da regra LL < L < H < HH
    assert!(validate_alarm_consistency(&AlarmLimits {
        ll: Some(AlarmLimit::Value(10.0)),
        l: Some(AlarmLimit::Value(20.0)),
        h: Some(AlarmLimit::Value(80.0)),
        hh: Some(AlarmLimit::Value(90.0)),
    })
    .is_ok());

    assert!(validate_alarm_consistency(&AlarmLimits {
        ll: Some(AlarmLimit::Value(25.0)),
        l: Some(AlarmLimit::Value(20.0)),
        h: None,
        hh: None,
    })
    .is_err());

    assert!(validate_alarm_consistency(&AlarmLimits {
        ll: Some(AlarmLimit::Value(10.0)),
        l: None,
        h: Some(AlarmLimit::Value(10.0)),
        hh: None,
    })
    .is_err());

    // Planilha com 1 linha válida e 4 linhas inválidas
    let mut wb = Workbook::new();
    let s = wb.add_worksheet();
    s.set_name("Dados").unwrap();
    for (c, h) in ["Tag", "Descrição", "Unidade", "LL", "L", "H", "HH"]
        .iter()
        .enumerate()
    {
        s.write_string(0, c as u16, *h).unwrap();
    }
    // Linha 2: válida
    s.write_string(1, 0, "PT-101").unwrap();
    s.write_string(1, 1, "OK").unwrap();
    s.write_string(1, 2, "bar").unwrap();
    s.write_number(1, 3, 1.0).unwrap();
    s.write_number(1, 4, 2.0).unwrap();
    s.write_number(1, 5, 8.0).unwrap();
    s.write_number(1, 6, 10.0).unwrap();

    // Linha 3: tag vazio
    s.write_string(2, 1, "Sem tag").unwrap();
    s.write_string(2, 2, "bar").unwrap();

    // Linha 4: alarme não numérico inválido
    s.write_string(3, 0, "PT-102").unwrap();
    s.write_string(3, 2, "bar").unwrap();
    s.write_string(3, 4, "texto_invalido").unwrap();

    // Linha 5: L > H (viola LL < L < H < HH)
    s.write_string(4, 0, "PT-103").unwrap();
    s.write_string(4, 2, "bar").unwrap();
    s.write_number(4, 4, 50.0).unwrap();
    s.write_number(4, 5, 30.0).unwrap();

    // Linha 6: alarme numérico sem unidade de engenharia
    s.write_string(5, 0, "PT-104").unwrap();
    s.write_number(5, 5, 45.0).unwrap();

    let bytes = wb.save_to_buffer().unwrap();
    let mut db = TagDatabase::new();
    let rep = import_xlsx_bytes(&mut db, &bytes, "erros.xlsx", &ImportOptions::default()).unwrap();

    assert_eq!(rep.inserted, 1);
    assert_eq!(rep.rejected, 4);
    assert_eq!(rep.errors.len(), 4);
    assert_eq!(rep.errors[0].row_number, 3);
    assert_eq!(rep.errors[1].row_number, 4);
    assert_eq!(rep.errors[2].row_number, 5);
    assert_eq!(rep.errors[3].row_number, 6);
}

#[test]
fn custom_column_names_support_explicit_mapping() {
    let mut wb = Workbook::new();
    let s = wb.add_worksheet();
    s.set_name("Custom").unwrap();
    for (c, h) in [
        "ID_EQUIP",
        "TEXTO_DESC",
        "U_ENG",
        "LIM_BAIXISSIMO",
        "LIM_ALTO",
        "EXTRA_LOOP",
    ]
    .iter()
    .enumerate()
    {
        s.write_string(0, c as u16, *h).unwrap();
    }
    s.write_string(1, 0, "FT-900").unwrap();
    s.write_string(1, 1, "Medidor principal").unwrap();
    s.write_string(1, 2, "m3/h").unwrap();
    s.write_string(1, 3, "5,5").unwrap(); // vírgula decimal
    s.write_string(1, 4, "42,75").unwrap();
    s.write_string(1, 5, "LOOP-900").unwrap();

    let bytes = wb.save_to_buffer().unwrap();
    let preview = inspect_xlsx_bytes(&bytes, None).unwrap();
    assert!(preview.needs_manual_mapping);

    let custom_mapping = ColumnMapping {
        tag: Some("ID_EQUIP".into()),
        description: Some("TEXTO_DESC".into()),
        unit: Some("U_ENG".into()),
        ll: Some("LIM_BAIXISSIMO".into()),
        h: Some("LIM_ALTO".into()),
        ..ColumnMapping::default()
    };

    let mut db = TagDatabase::new();
    let rep = import_xlsx_bytes(
        &mut db,
        &bytes,
        "custom.xlsx",
        &ImportOptions {
            mapping: Some(custom_mapping),
            ..ImportOptions::default()
        },
    )
    .unwrap();

    assert_eq!(rep.inserted, 1);
    let rec = db.get("FT-900").unwrap();
    assert_eq!(rec.alarms.ll, Some(AlarmLimit::Value(5.5)));
    assert_eq!(rec.alarms.h, Some(AlarmLimit::Value(42.75)));
    assert_eq!(
        rec.extra_columns.get("EXTRA_LOOP").map(String::as_str),
        Some("LOOP-900")
    );
}

#[test]
fn template_workbook_imports_cleanly_and_roundtrips_storage() {
    let tpl_bytes = generate_template_xlsx_bytes().expect("gerar modelo padrão");
    let preview = inspect_xlsx_bytes(&tpl_bytes, None).expect("inspecionar modelo");
    assert_eq!(preview.sheet_names, vec!["Lista de Tags", "Instruções"]);
    assert_eq!(preview.selected_sheet, "Lista de Tags");
    assert!(!preview.needs_manual_mapping);

    let mut db = TagDatabase::new();
    let rep = import_xlsx_bytes(
        &mut db,
        &tpl_bytes,
        "modelo.xlsx",
        &ImportOptions::default(),
    )
    .expect("modelo deve importar sem erros");
    assert_eq!(rep.inserted, 4);
    assert_eq!(rep.rejected, 0);

    // Persistência em disco (save + load)
    let tmp = std::env::temp_dir().join("pid2hmi_test_tags_db_roundtrip.json");
    save_database(&db, &tmp).expect("salvar base JSON");
    let reloaded = load_database(&tmp).expect("carregar base JSON");
    let _ = std::fs::remove_file(&tmp);
    assert_eq!(reloaded.len(), db.len());
    assert_eq!(reloaded.get("PIT-1001-01"), db.get("PIT-1001-01"));

    // Mesclagem parcial que quebraria LL < L < H < HH deve ser rejeitada sem corromper a base
    let mut conflicting = reloaded.get("PIT-1001-01").expect("PIT-1001-01").clone();
    conflicting.alarms = AlarmLimits {
        ll: None,
        l: None,
        h: Some(AlarmLimit::Value(1.0)), // menor que LL=2.5 e L=4.0 existentes
        hh: None,
    };
    let mut check_db = reloaded;
    assert!(
        check_db.merge_validated(conflicting, false).is_err(),
        "merge parcial que inverte limites de alarme deve ser rejeitado"
    );
}

#[test]
fn manual_crud_and_replace_mode_behave_safely() {
    let mut db = TagDatabase::new();
    let cfg = ValidationConfig::default();

    let rec = TagRecord::new(
        "PT-500",
        "Pressão linha auxiliar",
        "barg",
        AlarmLimits {
            ll: Some(AlarmLimit::Value(1.0)),
            l: Some(AlarmLimit::Value(2.0)),
            h: Some(AlarmLimit::Value(8.0)),
            hh: Some(AlarmLimit::Value(9.5)),
        },
        "manual",
        TagStatus::Active,
    );
    db.insert_manual(rec.clone(), &cfg).unwrap();
    assert!(
        db.insert_manual(rec, &cfg).is_err(),
        "duplicidade deve falhar"
    );

    let mut edited = db.get("PT-500").unwrap().clone();
    edited.description = "Pressão atualizada".to_string();
    db.update_manual("PT-500", edited, &cfg).unwrap();
    assert_eq!(db.get("PT-500").unwrap().description, "Pressão atualizada");

    // Modo Replace substitui base anterior
    let tpl_bytes = generate_template_xlsx_bytes().unwrap();
    let rep = import_xlsx_bytes(
        &mut db,
        &tpl_bytes,
        "replace.xlsx",
        &ImportOptions {
            mode: ImportMode::Replace,
            ..ImportOptions::default()
        },
    )
    .unwrap();
    assert_eq!(rep.inserted, 4);
    assert_eq!(db.len(), 4);
    assert!(db.get("PT-500").is_none());

    db.remove("PIT-1001-01").unwrap();
    assert_eq!(db.len(), 3);
}

#[test]
#[ignore = "requires local xlsx via PID2HMI_TEST_TAGS_XLSX env var"]
fn external_xlsx_import_export_reimport_roundtrip() {
    let path = std::env::var_os("PID2HMI_TEST_TAGS_XLSX")
        .expect("Set PID2HMI_TEST_TAGS_XLSX to test an external spreadsheet");
    let preview =
        pid_tags::inspect_xlsx(std::path::Path::new(&path), None).expect("inspect external xlsx");
    assert!(
        !preview.headers.is_empty() && preview.total_rows > 0,
        "external xlsx should have headers and rows"
    );

    let mut db = TagDatabase::new();
    let rep1 = pid_tags::import_xlsx(
        &mut db,
        std::path::Path::new(&path),
        &ImportOptions::default(),
    )
    .expect("import external xlsx");
    assert_eq!(rep1.rejected, 0, "unexpected errors: {:?}", rep1.errors);
    assert!(!db.is_empty());
    let initial_len = db.len();

    // Exporta e reimporta para confirmar round-trip sem duplicidades nem perda de dados
    let exported = export_xlsx_bytes(&db).expect("export external db");
    let rep2 = import_xlsx_bytes(
        &mut db,
        &exported,
        "roundtrip_export.xlsx",
        &ImportOptions {
            mode: ImportMode::Merge,
            ..ImportOptions::default()
        },
    )
    .expect("reimport exported xlsx");
    assert_eq!(rep2.inserted, 0, "reimport must not create duplicates");
    assert_eq!(rep2.updated, initial_len);
    assert_eq!(rep2.rejected, 0);
    assert_eq!(db.len(), initial_len);
    eprintln!(
        "External xlsx verified: sheet='{}', rows_in={}, unique_tags={}, active={}, with_alarms={}, extra_cols={:?}",
        rep1.sheet_name,
        rep1.inserted + rep1.updated,
        db.len(),
        db.active_count(),
        db.with_alarms_count(),
        db.extra_column_order
    );
}
