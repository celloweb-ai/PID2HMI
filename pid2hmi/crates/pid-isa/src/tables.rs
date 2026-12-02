//! Tabelas de letras da ISA-5.1 (Tabela 4.1).
//!
//! Conteudo conferido contra a tabela de identificacao reproduzida em material do ISA
//! (capitulo de documentacao de instrumentacao) e em resumos da edicao 2009. Nao foi
//! conferido contra o texto completo da norma, e nao foi compilado nem testado.
//!
//! A norma tem cinco colunas: variavel medida (1a letra), modificador de variavel,
//! funcao passiva, funcao ativa e modificador de funcao. Aqui:
//! - `measured_variables`: 26 letras da coluna 1.
//! - `variable_modifiers`: letras da coluna 2 (D, F, J, K, Q, S, X, Y, Z).
//! - `modifiers`: letras que podem aparecer depois da primeira (colunas 3 a 5).
//!   F e J nao entram, porque so existem como modificador de variavel.

pub struct MeasuredVariable {
    pub code: String,
    pub name: String,
}

pub struct Modifier {
    pub code: String,
    pub name: String,
}

pub struct Tables {
    pub measured_variables: Vec<MeasuredVariable>,
    pub modifiers: Vec<Modifier>,
    pub variable_modifiers: Vec<Modifier>,
}

const FIRST_LETTERS: [(char, &str); 26] = [
    ('A', "Analysis"),
    ('B', "Burner, combustion"),
    ('C', "User's choice"),
    ('D', "User's choice"),
    ('E', "Voltage"),
    ('F', "Flow"),
    ('G', "User's choice"),
    ('H', "Hand"),
    ('I', "Current"),
    ('J', "Power"),
    ('K', "Time, schedule"),
    ('L', "Level"),
    ('M', "User's choice"),
    ('N', "User's choice"),
    ('O', "User's choice"),
    ('P', "Pressure"),
    ('Q', "Quantity"),
    ('R', "Radiation"),
    ('S', "Speed, frequency"),
    ('T', "Temperature"),
    ('U', "Multivariable"),
    ('V', "Vibration, mechanical analysis"),
    ('W', "Weight, force"),
    ('X', "Unclassified"),
    ('Y', "Event, state, presence"),
    ('Z', "Position, dimension"),
];

const SUCCEEDING_LETTERS: [(char, &str); 24] = [
    ('A', "Alarm"),
    ('B', "User's choice"),
    ('C', "Control, close"),
    ('D', "Deviation"),
    ('E', "Sensor, primary element"),
    ('G', "Glass, gauge, viewing device"),
    ('H', "High"),
    ('I', "Indicate"),
    ('K', "Control station"),
    ('L', "Light, low"),
    ('M', "Middle, intermediate"),
    ('N', "User's choice"),
    ('O', "Orifice, restriction, open"),
    ('P', "Point (test connection)"),
    ('Q', "Integrate, totalize"),
    ('R', "Record, run"),
    ('S', "Switch, stop"),
    ('T', "Transmit"),
    ('U', "Multifunction"),
    ('V', "Valve, damper, louver"),
    ('W', "Well, probe"),
    ('X', "Unclassified"),
    ('Y', "Relay, compute, convert"),
    ('Z', "Driver, actuator, final control element"),
];

const VARIABLE_MODIFIERS: [(char, &str); 9] = [
    ('D', "Differential"),
    ('F', "Ratio (fraction)"),
    ('J', "Scan"),
    ('K', "Time rate of change"),
    ('Q', "Integrate, totalize"),
    ('S', "Safety"),
    ('X', "X-axis"),
    ('Y', "Y-axis"),
    ('Z', "Z-axis"),
];

/// Primeiras letras que a norma deixa para o usuario definir (a legenda do projeto manda).
const FIRST_USER_CHOICE: &str = "CDGMNO";
/// Letras seguintes que a norma deixa para o usuario definir.
const SUCCEEDING_USER_CHOICE: &str = "BN";

/// A primeira letra e de escolha do usuario (C, D, G, M, N, O)?
pub fn is_first_letter_user_choice(c: char) -> bool {
    FIRST_USER_CHOICE.contains(c)
}

/// A letra e de escolha do usuario quando aparece depois da primeira (B, N)?
pub fn is_succeeding_user_choice(c: char) -> bool {
    SUCCEEDING_USER_CHOICE.contains(c)
}

/// A letra pode aparecer depois da primeira (colunas 3 a 5 da tabela)?
pub fn is_succeeding_letter(c: char) -> bool {
    SUCCEEDING_LETTERS.iter().any(|(l, _)| *l == c)
}

/// A letra e modificador de variavel (coluna 2: D, F, J, K, Q, S, X, Y, Z)?
pub fn is_variable_modifier(c: char) -> bool {
    VARIABLE_MODIFIERS.iter().any(|(l, _)| *l == c)
}

impl Tables {
    pub fn new() -> Self {
        let mv = |c: &char, n: &&str| MeasuredVariable {
            code: c.to_string(),
            name: n.to_string(),
        };
        let md = |c: &char, n: &&str| Modifier {
            code: c.to_string(),
            name: n.to_string(),
        };
        Tables {
            measured_variables: FIRST_LETTERS.iter().map(|(c, n)| mv(c, n)).collect(),
            modifiers: SUCCEEDING_LETTERS.iter().map(|(c, n)| md(c, n)).collect(),
            variable_modifiers: VARIABLE_MODIFIERS.iter().map(|(c, n)| md(c, n)).collect(),
        }
    }

    pub fn measured_variable(&self, c: char) -> Option<&MeasuredVariable> {
        let code = c.to_string();
        self.measured_variables.iter().find(|m| m.code == code)
    }

    pub fn succeeding_letter(&self, c: char) -> Option<&Modifier> {
        let code = c.to_string();
        self.modifiers.iter().find(|m| m.code == code)
    }

    pub fn variable_modifier(&self, c: char) -> Option<&Modifier> {
        let code = c.to_string();
        self.variable_modifiers.iter().find(|m| m.code == code)
    }
}

impl Default for Tables {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn primeiras_letras_cobrem_o_alfabeto() {
        let t = Tables::new();
        assert_eq!(t.measured_variables.len(), 26);
        assert_eq!(
            t.measured_variable('P').map(|m| m.name.as_str()),
            Some("Pressure")
        );
        assert_eq!(
            t.measured_variable('K').map(|m| m.name.as_str()),
            Some("Time, schedule")
        );
        assert!(t.measured_variable('p').is_none());
    }

    #[test]
    fn letras_seguintes_nao_incluem_f_nem_j() {
        let t = Tables::new();
        assert_eq!(t.modifiers.len(), 24);
        assert!(!is_succeeding_letter('F'));
        assert!(!is_succeeding_letter('J'));
        for c in ['I', 'C', 'R', 'T', 'A', 'H', 'L', 'S', 'V', 'Z', 'K', 'Q'] {
            assert!(is_succeeding_letter(c), "{}", c);
        }
        assert_eq!(
            t.succeeding_letter('T').map(|m| m.name.as_str()),
            Some("Transmit")
        );
    }

    #[test]
    fn modificadores_de_variavel() {
        let t = Tables::new();
        assert_eq!(t.variable_modifiers.len(), 9);
        for c in ['D', 'F', 'J', 'K', 'Q', 'S', 'X', 'Y', 'Z'] {
            assert!(is_variable_modifier(c), "{}", c);
        }
        assert!(!is_variable_modifier('I'));
        assert_eq!(
            t.variable_modifier('K').map(|m| m.name.as_str()),
            Some("Time rate of change")
        );
    }

    #[test]
    fn letras_de_escolha_do_usuario() {
        for c in ['C', 'D', 'G', 'M', 'N', 'O'] {
            assert!(is_first_letter_user_choice(c), "{}", c);
        }
        assert!(!is_first_letter_user_choice('B'));
        assert!(is_succeeding_user_choice('B'));
        assert!(is_succeeding_user_choice('N'));
        assert!(!is_succeeding_user_choice('C'));
    }
}
