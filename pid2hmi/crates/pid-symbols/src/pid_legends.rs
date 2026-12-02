//! Simbolos exclusivos das legendas de P&ID (P01-P14), sem shape proprio no HMI.
//!
//! Fonte: Relacao_Simbolos_HMI_PID_ISA_5_1.docx, Secao 8. Textos sem acentos.
//! Nao foi compilado nem testado.

use crate::dictionary::{SymbolDef, SymbolDictionary};

const G6: &str = "Simbolos exclusivos de P&ID (legendas PID, folhas 1 e 2)";

fn p(id: &str, name: &str, shape: &str, table: &str, letters: &str) -> SymbolDef {
    SymbolDef {
        id: id.to_string(),
        name: name.to_string(),
        category: G6.to_string(),
        shape: shape.to_string(),
        isa_table: table.to_string(),
        isa_letters: letters.to_string(),
    }
}

/// Os 14 grupos P01-P14.
pub fn pid_legend_symbols() -> Vec<SymbolDef> {
    vec![
        p("P01", "Instrument Signal Lines", "Linhas de sinal: eletrica tracejada, pneumatica, hidraulica, capilar, software link, wireless", "5.3.1, 5.3.2", ""),
        p("P02", "Location and Dual Function Bubbles", "Bolhas de campo, painel local/remoto frontal ou traseiro e funcao dupla", "5.1.1", ""),
        p("P03", "Control System Designations", "Designacao de sistemas: PCS, ESD, PSD, FGS, LCP, UCP, AMS, BCP, CCC, CCR, ECC, ICSS, MCC, SIS, TGU, TMS, VRCS", "5.1.1", ""),
        p("P04", "Mechanical Block and Regulating Valves", "Gaveta, globo, macho, agulha, diafragma, double block and bleed", "5.4.1, 4.1", "HV"),
        p("P05", "Check Valves", "Retencao: swing, dual plate, lift, stop check, excess flow", "5.4.1, 5.4.3", ""),
        p("P06", "Safety and Relief Valves PSV, Rupture Disc", "PSV mola, piloto, bellows, PSV pressao-vacuo, disco de ruptura", "5.4.3, 4.1", "PSV, PSE, TSE"),
        p("P07", "Self-Operated Regulators", "Reguladores auto-operados de pressao, contrapressao, temperatura e pressao diferencial", "5.4.3, 4.1", "PCV, TCV, PDCV"),
        p("P08", "Choke Valves and Special Actuators", "Choke ajustavel/fixo, operador de mola, override manual, rele pneumatico", "5.4.1, 5.4.2", ""),
        p("P09", "Orifice Primary Elements", "Flanges de orificio, orificio multi-estagio, porta-placa, choke nipple", "5.2.1, 4.1", "FE, FO"),
        p("P10", "Differential Pressure and Open Channel Flow Elements", "Bocal, Venturi, wedge, V-Cone, Pitot, weir, flume", "5.2.1, 4.1", "FE"),
        p("P11", "Electronic, Volumetric and Mass Flow Meters", "Ultrassonico, vortex, magnetico, turbina, rotametro, Coriolis, visor de fluxo", "5.2.1, 4.1", "FE, FT, FI, FG, AE"),
        p("P12", "Marine Level Gauges and Sight Glass", "Medidores de nivel tipo float, air purge, radar e visor maritimo", "5.2.1, 4.1", "LE, LT, LG"),
        p("P13", "Fire, Smoke Detectors and Fusible Plug", "Detector de incendio, de fumaca e plugue fusivel", "5.2.1, 4.1", "BE, AE, TSE"),
        p("P14", "Local Commands and Motor Starters", "Motor starter MS, HOA, start-stop, rearme manual R, transdutor de monitoramento de tanque", "5.1.1, 5.8, 4.1", "HS, YS, ZT"),
    ]
}

impl SymbolDictionary {
    /// Apenas os 14 grupos P01-P14.
    pub fn with_pid_legends() -> Self {
        let mut d = Self::new();
        for s in pid_legend_symbols() {
            d.add(s);
        }
        d
    }

    /// S01-S43 mais P01-P14 (57 entradas).
    pub fn with_all() -> Self {
        let mut d = Self::with_isa51();
        for s in pid_legend_symbols() {
            d.add(s);
        }
        d
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catorze_grupos_pid() {
        assert_eq!(pid_legend_symbols().len(), 14);
        assert_eq!(SymbolDictionary::with_pid_legends().len(), 14);
    }

    #[test]
    fn dicionario_completo_tem_57() {
        let d = SymbolDictionary::with_all();
        assert_eq!(d.len(), 57);
        assert!(d.find_by_id("S43").is_some());
        assert!(d.find_by_id("P14").is_some());
    }

    #[test]
    fn psv_e_reguladores() {
        let d = SymbolDictionary::with_all();
        assert!(d
            .find_by_id("P06")
            .map_or(false, |s| s.isa_letters.contains("PSV")));
        assert!(d
            .find_by_id("P07")
            .map_or(false, |s| s.isa_letters.contains("PCV")));
    }
}
