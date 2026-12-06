//! Dicionario de simbolos: 43 familias S01-S43 da relacao HMI x ISA-5.1.
//!
//! Fonte: relacao de simbolos HMI (Honeywell Experion PKS / ISA-101) x ISA-5.1.
//! Textos sem acentos, como no restante do repositorio.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SymbolDef {
    pub id: String,
    pub name: String,
    pub category: String,
    pub shape: String,
    pub isa_table: String,
    pub isa_letters: String,
}

#[derive(Debug, Clone, Default)]
pub struct SymbolDictionary {
    symbols: Vec<SymbolDef>,
    by_id: HashMap<String, usize>,
}

impl SymbolDictionary {
    pub fn new() -> Self {
        Self::default()
    }

    /// Dicionario embutido com as 43 familias S01-S43.
    pub fn with_isa51() -> Self {
        let mut d = Self::new();
        for s in isa51_symbols() {
            d.add(s);
        }
        d
    }

    /// Adiciona ou substitui (mesmo id) uma definicao.
    pub fn add(&mut self, def: SymbolDef) {
        if let Some(slot) = self
            .by_id
            .get(&def.id)
            .copied()
            .and_then(|i| self.symbols.get_mut(i))
        {
            *slot = def;
        } else {
            self.by_id.insert(def.id.clone(), self.symbols.len());
            self.symbols.push(def);
        }
    }

    pub fn find_by_id(&self, id: &str) -> Option<&SymbolDef> {
        self.by_id.get(id).and_then(|&i| self.symbols.get(i))
    }

    pub fn find_by_name(&self, name: &str) -> Option<&SymbolDef> {
        self.symbols
            .iter()
            .find(|s| s.name.eq_ignore_ascii_case(name))
    }

    pub fn iter(&self) -> impl Iterator<Item = &SymbolDef> {
        self.symbols.iter()
    }

    pub fn len(&self) -> usize {
        self.symbols.len()
    }

    pub fn is_empty(&self) -> bool {
        self.symbols.is_empty()
    }
}

fn sym(id: &str, name: &str, category: &str, shape: &str, table: &str, letters: &str) -> SymbolDef {
    SymbolDef {
        id: id.to_string(),
        name: name.to_string(),
        category: category.to_string(),
        shape: shape.to_string(),
        isa_table: table.to_string(),
        isa_letters: letters.to_string(),
    }
}

const G1: &str = "Elementos finais (valvulas, dampers, louvers)";
const G2: &str = "Acionadores e equipamentos";
const G3: &str = "Instrumentacao, indicacao, controle e logica";
const G4: &str = "Elementos primarios, detectores FGS e alarme";
const G5: &str = "Linhas de processo e indicadores de alarme";

fn isa51_symbols() -> Vec<SymbolDef> {
    vec![
        sym(
            "S01",
            "PCS Control Valve",
            G1,
            "Valvula globo 2 vias com atuador a diafragma",
            "5.4.1, 5.4.2, 5.4.4, 4.1",
            "V (FCV, LCV, PCV, TCV)",
        ),
        sym(
            "S02",
            "PCS VRCS Modulating Valve",
            G1,
            "Valvula modulante com atuador remoto, falha-ultima",
            "5.4.1, 5.4.2, 5.4.4, 4.1",
            "V, Z",
        ),
        sym(
            "S03",
            "PCS/SCADA On-Off Valve",
            G1,
            "Valvula 2 vias com atuador a pistao/cilindro",
            "5.4.1, 5.4.2, 4.1",
            "XV",
        ),
        sym(
            "S04",
            "PCS VRCS On-Off Valve",
            G1,
            "Valvula on-off com atuador remoto e falha-ultima",
            "5.4.1, 5.4.2, 5.4.4, 4.1",
            "XV",
        ),
        sym(
            "S05",
            "PCS Local Manual Operated Valve",
            G1,
            "Valvula 2 vias com fim de curso e indicacao remota",
            "5.4.1, 4.1",
            "HV, XV, ZSO, ZSC",
        ),
        sym(
            "S06",
            "SIS Blowdown Valve BDV",
            G1,
            "Valvula de despressurizacao com solenoide, falha-abre",
            "5.4.1, 5.4.2, 5.4.4, 4.1",
            "BDV, XV, ZV",
        ),
        sym(
            "S07",
            "SIS Shutdown Valve SDV",
            G1,
            "Valvula de bloqueio SIS com solenoide, falha-fecha, PST",
            "5.4.1, 5.4.2, 5.4.4, 4.1",
            "SDV, XV, ZV",
        ),
        sym(
            "S08",
            "SIS Emergency Shutdown Valve ESDV",
            G1,
            "Valvula ESD com 2 ou 3 solenoides redundantes",
            "5.4.1, 5.4.2, 5.4.4, 4.1",
            "ESDV, XV, ZV",
        ),
        sym(
            "S09",
            "SIS Manual Valve",
            G1,
            "Valvula manual generica 2 vias",
            "5.4.1, 4.1",
            "HV",
        ),
        sym(
            "S10",
            "FGS Deluge Valve",
            G1,
            "Valvula de diluvio de combate a incendio",
            "5.4.1, 5.4.2, 5.4.4, 4.1",
            "XV, ZV",
        ),
        sym(
            "S11",
            "FGS Solenoid Valve",
            G1,
            "Valvula atuada diretamente por solenoide",
            "5.4.1, 5.4.2, 4.1",
            "XY, SV, ZY",
        ),
        sym(
            "S12",
            "FGS/SCADA Motor Operated Valve MOV",
            G1,
            "Valvula com atuador eletrico rotativo (M)",
            "5.4.1, 5.4.2, 4.1",
            "MOV, XV, ZV",
        ),
        sym(
            "S13",
            "Manual Ball Valve",
            G1,
            "Valvula esfera manual estatica",
            "5.4.1, 4.1",
            "HV",
        ),
        sym(
            "S14",
            "Manual Butterfly Valve",
            G1,
            "Valvula borboleta manual estatica",
            "5.4.1, 4.1",
            "HV",
        ),
        sym(
            "S15",
            "SCADA 3-Way On-Off Valve",
            G1,
            "Valvula de 3 vias on-off",
            "5.4.1, 5.4.2, 4.1",
            "XV",
        ),
        sym(
            "S16",
            "SCADA 3-Way Regulating Control Valve",
            G1,
            "Valvula de controle modulante 3 vias com diafragma",
            "5.4.1, 5.4.2, 4.1",
            "FCV, TCV, V",
        ),
        sym(
            "S17",
            "SCADA 4-Way Valve",
            G1,
            "Valvula direcional de 4 vias",
            "5.4.1, 4.1",
            "XV, V",
        ),
        sym(
            "S18",
            "SCADA Damper",
            G1,
            "Damper de controle/bloqueio HVAC com atuador",
            "5.4.1, 5.4.2, 4.1",
            "V, HSD",
        ),
        sym(
            "S19",
            "SCADA Louver",
            G1,
            "Louver (veneziana) atuado de ventilacao",
            "5.4.1, 5.4.2, 4.1",
            "V, DYV",
        ),
        sym(
            "S20",
            "Pump",
            G2,
            "Bomba centrifuga como elemento final/acionador",
            "5.4.1, 4.1",
            "Z",
        ),
        sym(
            "S21",
            "Motor",
            G2,
            "Motor eletrico (acionador)",
            "5.4.1, 5.4.2, 4.1",
            "Z, J",
        ),
        sym(
            "S22",
            "Heater",
            G2,
            "Aquecedor eletrico",
            "5.4.1, 4.1",
            "TY, TZ",
        ),
        sym(
            "S23",
            "Fan",
            G2,
            "Ventilador motorizado",
            "5.4.1, 5.4.2, 4.1",
            "Z",
        ),
        sym(
            "S24",
            "SCADA Blower Type 1",
            G2,
            "Soprador centrifugo",
            "5.4.1, 4.1",
            "Z",
        ),
        sym(
            "S25",
            "SCADA Blower Type 2",
            G2,
            "Soprador, variante grafica",
            "5.4.1, 4.1",
            "Z",
        ),
        sym(
            "S26",
            "Analog Indicator",
            G3,
            "Indicador em display compartilhado DCS/SIS/SCADA",
            "5.1.1, 4.1",
            "I (PI, TI, FI, LI, AI)",
        ),
        sym(
            "S27",
            "Level Indicator Bar Graph",
            G3,
            "Indicador/controlador de nivel em barra PV/SP",
            "5.1.1, 4.1",
            "LI, LIC",
        ),
        sym(
            "S28",
            "PCS/SCADA Controller PID",
            G3,
            "Controlador indicador PV/SP/OP",
            "5.1.1, 5.6, 4.1",
            "IC (PIC, LIC, FIC, TIC)",
        ),
        sym(
            "S29",
            "PCS Totalizer",
            G3,
            "Totalizador/integrador diario acumulado",
            "5.1.1, 5.6, 4.1",
            "QI, FQI",
        ),
        sym(
            "S30",
            "Digital State LED Indicator",
            G3,
            "Indicador de estado discreto, luz piloto",
            "5.1.1, 5.1.2, 4.1",
            "YI, YL, XI, XL",
        ),
        sym(
            "S31",
            "Selector Switch / Signal Selector",
            G3,
            "Chave seletora manual e seletor de sinal alto/baixo",
            "5.1.1, 5.6, 4.1",
            "HS, UY, FY, PY",
        ),
        sym(
            "S32",
            "Discrepancy / Deviation Alarm",
            G3,
            "Alarme de desvio ou discrepancia",
            "5.1.1, 4.1",
            "DA, PDA, TDA, ZDA",
        ),
        sym(
            "S33",
            "Timer",
            G3,
            "Temporizador HH:MM:SS",
            "5.1.1, 5.6, 5.7, 4.1",
            "KI, KT, KC",
        ),
        sym(
            "S34",
            "SIS/FGS Interlock, Trip, Voting",
            G3,
            "Intertravamento, votacao e bypass SIS",
            "5.1.1, 5.1.2, 5.7, 4.1",
            "I, Z, HS",
        ),
        sym(
            "S35",
            "FGS Point Gas Detector",
            G4,
            "Detector pontual de gas (O2, H2, H2S, combustivel)",
            "5.2.1, 5.1.1, 4.1",
            "AE, AT, AI",
        ),
        sym(
            "S36",
            "FGS Flame Detector",
            G4,
            "Detector optico de chama",
            "5.2.1, 5.1.1, 4.1",
            "BE, BT",
        ),
        sym(
            "S37",
            "FGS Open Path Gas Detector",
            G4,
            "Detector de gas de caminho aberto (OPGD)",
            "5.2.1, 5.1.1, 4.1",
            "AE, AT",
        ),
        sym(
            "S38",
            "FGS Ultrasonic Gas Detector",
            G4,
            "Detector ultrassonico de vazamento de gas (UGD)",
            "5.2.1, 5.1.1, 4.1",
            "AE, AT, XE, XT",
        ),
        sym(
            "S39",
            "FGS CO2 Detector",
            G4,
            "Detector de dioxido de carbono",
            "5.2.1, 5.1.1, 4.1",
            "AE, AT, AI",
        ),
        sym(
            "S40",
            "FGS Manual Call Point",
            G4,
            "Botoeira manual de campo (GA/ESD/PB)",
            "5.1.1, 4.1",
            "HS",
        ),
        sym(
            "S41",
            "FGS Sounder",
            G4,
            "Sinalizador sonoro (sirene)",
            "5.1.1, 5.1.2, 4.1",
            "XA, UA, A",
        ),
        sym(
            "S42",
            "Process and Signal Lines",
            G5,
            "Linha principal 3px, utilidade 2px, sinal tracejado 1px",
            "5.3.1, 5.3.2",
            "",
        ),
        sym(
            "S43",
            "Alarm Priority/Type Indicators",
            G5,
            "Formas de prioridade e mnemonicos HH, HI, LO, LL, DEV, BAD",
            "4.1",
            "A, H, L, D",
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dicionario_tem_43_familias() {
        assert_eq!(SymbolDictionary::with_isa51().len(), 43);
    }

    #[test]
    fn busca_por_id_e_nome() {
        let d = SymbolDictionary::with_isa51();
        assert_eq!(
            d.find_by_id("S12").map(|s| s.name.as_str()),
            Some("FGS/SCADA Motor Operated Valve MOV")
        );
        assert!(d.find_by_name("pcs control valve").is_some());
        assert!(d.find_by_id("S99").is_none());
    }

    #[test]
    fn add_com_mesmo_id_substitui() {
        let mut d = SymbolDictionary::with_isa51();
        d.add(sym("S01", "Outro", "x", "y", "z", "w"));
        assert_eq!(d.len(), 43);
        assert_eq!(d.find_by_id("S01").map(|s| s.name.as_str()), Some("Outro"));
    }
}
