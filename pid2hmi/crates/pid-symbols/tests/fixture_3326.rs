//! Teste de integracao: fixture do P&ID 3326 (floculante) x parser de tags x catalogo HMI.
//!
//! Rodar com: cargo test -p pid-symbols --test fixture_3326
//! Nao foi compilado nem testado.

use std::collections::BTreeSet;

use pid_isa::{parse_tag, IsaTag};
use pid_symbols::HmiCatalog;
use serde_yaml::Value;

const FIXTURE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/fixtures/pid_3326_flocculant.yaml"
);

fn load() -> Value {
    let text = std::fs::read_to_string(FIXTURE).expect("fixture 3326 nao encontrada");
    serde_yaml::from_str(&text).expect("fixture 3326 invalida")
}

fn s<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key]
        .as_str()
        .unwrap_or_else(|| panic!("campo de texto ausente na fixture: {}", key))
}

fn seq(v: &Value) -> &Vec<Value> {
    v.as_sequence().expect("lista esperada na fixture")
}

fn tag(text: &str) -> IsaTag {
    parse_tag(text).unwrap_or_else(|e| panic!("tag {:?} invalida: {}", text, e))
}

#[test]
fn casos_do_parser_de_tags() {
    let fx = load();
    let cases = seq(&fx["tag_parser_cases"]["must_parse"]);
    assert!(!cases.is_empty());
    for c in cases {
        let input = s(c, "input");
        let t = tag(input);
        assert_eq!(t.function_letters(), s(c, "function"), "{}", input);
        let p = t
            .parts()
            .unwrap_or_else(|| panic!("sufixo sem partes: {}", input));
        assert_eq!(p.area, s(c, "area"), "{}", input);
        assert_eq!(p.sequence.as_deref(), Some(s(c, "seq")), "{}", input);
        assert_eq!(p.unit.as_deref(), c["unit_letter"].as_str(), "{}", input);
    }
    for bad in seq(&fx["tag_parser_cases"]["must_not_parse_as_instrument"]) {
        let text = bad.as_str().expect("texto esperado");
        assert!(parse_tag(text).is_err(), "{}", text);
    }
}

#[test]
fn tags_de_valvulas_e_nivel_viram_a_mesma_tag_na_hmi() {
    let fx = load();
    for v in seq(&fx["valves"]) {
        assert_eq!(tag(s(v, "pid_tag")).full_code(), s(v, "hmi_tag"));
    }
    let li = &fx["tank"]["level_instrument"];
    let pid_li = seq(&li["pid_tags"])
        .iter()
        .filter_map(|t| t.as_str())
        .find(|t| parse_tag(t).is_ok())
        .expect("nenhuma tag de nivel interpretavel");
    assert_eq!(tag(pid_li).full_code(), s(li, "hmi_tag"));
}

#[test]
fn pit_do_pid_vira_pi_na_hmi_com_a_mesma_area_e_sequencia() {
    let fx = load();
    let pi = &fx["pressure_indicators"];
    let heads_with_pi: BTreeSet<&str> = seq(&pi["heads_with_pi"])
        .iter()
        .filter_map(|v| v.as_str())
        .collect();
    for it in seq(&pi["items"]) {
        let pid = tag(s(it, "pid_tag"));
        let hmi = tag(s(it, "hmi_tag"));
        assert_eq!(pid.function_letters(), "PIT");
        assert_eq!(hmi.function_letters(), "PI");
        assert_eq!(pid.parts(), hmi.parts());
        let head_seq = tag(s(it, "head"))
            .parts()
            .and_then(|p| p.sequence)
            .expect("sequencia da cabeca");
        assert!(heads_with_pi.contains(head_seq.as_str()), "{}", head_seq);
    }
}

#[test]
fn mapeamento_das_cabecas_de_bomba() {
    let fx = load();
    let heads = &fx["pump_head_elements"];
    let mapping = heads["mapping"].as_mapping().expect("mapping");
    assert_eq!(mapping.len(), 6);
    let keys: BTreeSet<&str> = mapping.keys().filter_map(|k| k.as_str()).collect();
    let letters: BTreeSet<&str> = mapping.values().filter_map(|v| v.as_str()).collect();
    assert_eq!(keys.len(), 6);
    assert_eq!(letters.len(), 6);

    let order: Vec<&str> = seq(&heads["hmi_order_top_to_bottom"])
        .iter()
        .filter_map(|v| v.as_str())
        .collect();
    assert_eq!(order.len(), 6);
    assert_eq!(order.iter().copied().collect::<BTreeSet<&str>>(), keys);

    let with_pi: BTreeSet<&str> = seq(&fx["pressure_indicators"]["heads_with_pi"])
        .iter()
        .filter_map(|v| v.as_str())
        .collect();
    let grouped: BTreeSet<&str> = seq(&heads["grouped_in_pid"])
        .iter()
        .filter_map(|v| v.as_str())
        .collect();
    assert!(with_pi.is_disjoint(&grouped));
    assert_eq!(
        with_pi.union(&grouped).copied().collect::<BTreeSet<&str>>(),
        keys
    );
}

#[test]
fn tags_das_bombas() {
    let fx = load();
    for pump in seq(&fx["pumps"]) {
        let t = tag(s(pump, "tag"));
        let p = t.parts().expect("partes da bomba");
        let ultima = s(pump, "tag").chars().last().expect("letra").to_string();
        assert_eq!(p.unit.as_deref(), Some(ultima.as_str()));
        let status = tag(s(pump, "status_field_hmi"));
        assert_eq!(status.function_letters(), "XY");
        if let Some(pid_ref) = pump["pid_ref"].as_str() {
            let words: Vec<&str> = pid_ref.split_whitespace().collect();
            let tail = words[words.len() - 2..].join(" ");
            assert_eq!(tag(&tail).full_code(), s(pump, "status_field_hmi"));
        }
    }
}

#[test]
fn tabela_de_nivel_e_valores_de_ajuste() {
    let fx = load();
    let lt = &fx["tank"]["level_table_mm"];
    let vals: Vec<u64> = ["LAH", "NLL", "LAL", "LALL", "bottom_of_tank"]
        .iter()
        .map(|k| {
            lt[*k]
                .as_u64()
                .unwrap_or_else(|| panic!("nivel ausente: {}", k))
        })
        .collect();
    assert!(vals.windows(2).all(|w| w[0] > w[1]), "{:?}", vals);

    for v in seq(&fx["valves"]) {
        let sp = &v["set_point_barg"];
        if sp.is_null() {
            continue;
        }
        let text = s(v, "hmi_text");
        if let Some(n) = sp.as_f64() {
            assert!(text.contains(&format!("{}", n)), "{}", text);
        } else {
            let a = sp.as_sequence().expect("valor ou par de valores");
            assert_eq!(a.len(), 2);
            let lo = a[0].as_f64().expect("minimo");
            let hi = a[1].as_f64().expect("maximo");
            assert!(lo < hi);
            assert!(text.contains(&format!("{}/{}", lo, hi)), "{}", text);
        }
    }
}

#[test]
fn indicadores_de_override_batem_com_o_catalogo() {
    let fx = load();
    let cat = HmiCatalog::embedded();
    let ov = &fx["hmi_override_indicators"];
    for sh in seq(&ov["shapes"]) {
        let abbr = s(sh, "abbr");
        let section = s(sh, "dds_section");
        let def = cat
            .find_by_section(section)
            .unwrap_or_else(|| panic!("secao {} fora do catalogo", section));
        assert_eq!(
            u64::from(def.page),
            sh["page"].as_u64().expect("page"),
            "{}",
            section
        );
        let files: Vec<&str> = seq(&sh["files"])
            .iter()
            .filter_map(|v| v.as_str())
            .collect();
        let cat_files: Vec<&str> = def.shape_files.iter().map(|f| f.as_str()).collect();
        assert_eq!(files, cat_files, "{}", section);
        assert!(def.name.contains(abbr), "{} nao esta em {}", abbr, def.name);
        assert_eq!(
            cat.abbreviation(abbr),
            ov["abbreviations"][abbr].as_str(),
            "{}",
            abbr
        );
    }
}
