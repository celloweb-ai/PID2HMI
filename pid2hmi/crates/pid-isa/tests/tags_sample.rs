//! Teste de integracao: registro de tags x parser x busca em texto x validador.
//!
//! Usa uma amostra anonimizada (150 linhas) da lista de tags e unidades do projeto: areas e
//! descricoes foram trocadas por valores genericos, e a estrutura (variantes de grafia, tags
//! com mais de uma funcao HMI, linhas tachadas e de escopo futuro, repeticoes exatas) foi
//! mantida. Rodar com: cargo test -p pid-isa --test tags_sample
//! Nao foi compilado nem testado.

use std::collections::BTreeSet;

use pid_isa::{
    check_tag, find_tags_with, parse_tag, HmiResolution, RegistryStatus, ScanOptions, TagKind,
    TagRegistry,
};

const SAMPLE_PATH: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/fixtures/tags_sample.csv"
);

const EXPECTED_ROWS: usize = 150;
const EXPECTED_ENTRIES: usize = 148;
const EXPECTED_UNIQUE_TAGS: usize = 125;
const EXPECTED_AMBIGUOUS_TAGS: usize = 20;
const EXPECTED_ROWS_WITH_RAW_DIFFERENCE: usize = 19;

struct Row {
    tag_no: String,
    function_tag: String,
    tag_no_norm: String,
    function_tag_norm: String,
}

fn sample_text() -> String {
    std::fs::read_to_string(SAMPLE_PATH).expect("amostra de tags nao encontrada")
}

fn registry() -> TagRegistry {
    TagRegistry::from_csv_str(&sample_text()).expect("CSV da amostra invalido")
}

/// Le as colunas de texto original e normalizado. A amostra nao tem virgulas nem aspas
/// dentro dos campos, entao a divisao simples basta.
fn rows() -> Vec<Row> {
    let text = sample_text();
    text.trim_start_matches('\u{feff}')
        .lines()
        .skip(1)
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            let c: Vec<&str> = l.split(',').collect();
            assert_eq!(c.len(), 7, "numero inesperado de colunas: {}", l);
            Row {
                tag_no: c[0].to_string(),
                function_tag: c[1].to_string(),
                tag_no_norm: c[2].to_string(),
                function_tag_norm: c[3].to_string(),
            }
        })
        .collect()
}

#[test]
fn amostra_tem_o_tamanho_esperado() {
    assert_eq!(rows().len(), EXPECTED_ROWS);
    let reg = registry();
    assert_eq!(reg.len(), EXPECTED_ENTRIES);
    assert_eq!(reg.keys().len(), EXPECTED_ENTRIES);
}

#[test]
fn formas_originais_e_normalizadas_sao_interpretadas() {
    let rows = rows();
    let mut com_diferenca = 0;
    for r in &rows {
        for (original, normalizada) in [
            (&r.tag_no, &r.tag_no_norm),
            (&r.function_tag, &r.function_tag_norm),
        ] {
            let tag = parse_tag(original).unwrap_or_else(|e| panic!("{:?}: {}", original, e));
            assert_eq!(&tag.full_code(), normalizada, "{}", original);
            assert!(parse_tag(normalizada).is_ok(), "{}", normalizada);
        }
        if r.tag_no != r.tag_no_norm || r.function_tag != r.function_tag_norm {
            com_diferenca += 1;
        }
    }
    assert_eq!(com_diferenca, EXPECTED_ROWS_WITH_RAW_DIFFERENCE);
}

#[test]
fn resolucao_da_funcao_hmi_segue_a_regra_de_prioridade() {
    let reg = registry();
    let tags: BTreeSet<String> = reg.iter().map(|e| e.tag_no.clone()).collect();
    assert_eq!(tags.len(), EXPECTED_UNIQUE_TAGS);

    let mut ambiguas = 0;
    for tag in &tags {
        let linhas = reg.lookup(tag);
        let ativas: BTreeSet<String> = linhas
            .iter()
            .filter(|e| e.status == RegistryStatus::Active)
            .map(|e| e.function_tag.clone())
            .collect();
        let todas: BTreeSet<String> = linhas.iter().map(|e| e.function_tag.clone()).collect();
        let escolhidas = if ativas.is_empty() { todas } else { ativas };
        let esperado: Vec<String> = escolhidas.into_iter().collect();

        match reg.resolve_hmi_tag(tag) {
            HmiResolution::Registry(f) => assert_eq!(esperado, vec![f], "{}", tag),
            HmiResolution::Ambiguous(fs) => {
                ambiguas += 1;
                assert_eq!(esperado, fs, "{}", tag);
            }
            outro => panic!("{}: resolucao inesperada {:?}", tag, outro),
        }
    }
    assert_eq!(ambiguas, EXPECTED_AMBIGUOUS_TAGS);
}

#[test]
fn casos_conhecidos_da_amostra() {
    let reg = registry();
    assert_eq!(
        reg.resolve_hmi_tag("PIT-9004-11"),
        HmiResolution::Ambiguous(vec!["PIC-9004-11A".to_string(), "PIC-9004-11B".to_string()])
    );
    assert_eq!(
        reg.resolve_hmi_tag("PIT 9005-02"),
        HmiResolution::Registry("PI-9005-02".to_string())
    );
    assert_eq!(
        reg.resolve_hmi_tag("FIT-9014-06A"),
        HmiResolution::Registry("FIC-9014-06A".to_string())
    );
    assert_eq!(
        reg.resolve_hmi_tag("PIT-9020-08"),
        HmiResolution::Ambiguous(vec![
            "PI-9020-08".to_string(),
            "PI-9020-08A".to_string(),
            "PK-9020-08".to_string(),
        ])
    );
    assert_eq!(
        reg.resolve_hmi_tag("PS-9002A1-01"),
        HmiResolution::Registry("PAHH-9002A1-01".to_string())
    );
    assert_eq!(
        reg.resolve_hmi_tag("LS-9002A1-01"),
        HmiResolution::Registry("LALL-9002A1-01".to_string())
    );
    assert_eq!(
        reg.resolve_hmi_tag("LIT-1-01"),
        HmiResolution::Heuristic("LI-1-01".to_string())
    );

    let unidades: BTreeSet<&str> = reg
        .lookup("PIT-9020-08")
        .iter()
        .map(|e| e.unit.as_str())
        .collect();
    assert_eq!(unidades, BTreeSet::from(["barg", "bar/min"]));
}

#[test]
fn busca_acha_todas_as_tags_do_registro_no_texto() {
    let reg = registry();
    let mut ordem: Vec<String> = Vec::new();
    for e in reg.iter() {
        if !ordem.contains(&e.tag_no) {
            ordem.push(e.tag_no.clone());
        }
    }
    let texto = ordem.join("; ");
    let achadas: Vec<String> = find_tags_with(&texto, &ScanOptions::with_registry(&reg))
        .iter()
        .map(|m| m.tag.full_code())
        .collect();
    assert_eq!(achadas, ordem);
}

#[test]
fn busca_acha_as_funcoes_hmi_nas_grafias_originais() {
    let reg = registry();
    let mut vistas: BTreeSet<String> = BTreeSet::new();
    let mut originais: Vec<String> = Vec::new();
    let mut esperadas: Vec<String> = Vec::new();
    for r in rows() {
        if vistas.insert(r.function_tag_norm.clone()) {
            originais.push(r.function_tag.clone());
            esperadas.push(r.function_tag_norm.clone());
        }
    }
    let texto = originais.join("; ");
    let achadas: Vec<String> = find_tags_with(&texto, &ScanOptions::with_registry(&reg))
        .iter()
        .map(|m| m.tag.full_code())
        .collect();
    assert_eq!(achadas, esperadas);
}

#[test]
fn letras_da_amostra_nao_geram_aviso_e_alarmes_so_do_lado_hmi() {
    let reg = registry();
    let mut alarmes: BTreeSet<String> = BTreeSet::new();
    for e in reg.iter() {
        for (texto, lado_hmi) in [(&e.tag_no, false), (&e.function_tag, true)] {
            let tag = parse_tag(texto).expect("tag valida");
            let r = check_tag(&tag);
            assert!(r.warnings.is_empty(), "{}: {:?}", texto, r.warnings);
            if r.kind == TagKind::AlarmDesignation {
                assert!(lado_hmi, "{}", texto);
                alarmes.insert(tag.function_letters());
            }
        }
    }
    let esperado: BTreeSet<String> = ["LAH", "LALL", "PAHH"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    assert_eq!(alarmes, esperado);
}
