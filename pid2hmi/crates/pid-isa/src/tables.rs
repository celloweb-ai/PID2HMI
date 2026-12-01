//! Tabelas de letras da ISA-5.1.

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
}

impl Tables {
    pub fn new() -> Self {
        Tables {
            measured_variables: vec![
                MeasuredVariable { code: "F".to_string(), name: "Flow".to_string() },
                MeasuredVariable { code: "T".to_string(), name: "Temperature".to_string() },
                MeasuredVariable { code: "P".to_string(), name: "Pressure".to_string() },
                MeasuredVariable { code: "L".to_string(), name: "Level".to_string() },
            ],
            modifiers: vec![
                Modifier { code: "I".to_string(), name: "Indicator".to_string() },
                Modifier { code: "C".to_string(), name: "Controller".to_string() },
                Modifier { code: "R".to_string(), name: "Recorder".to_string() },
                Modifier { code: "T".to_string(), name: "Transmitter".to_string() },
            ],
        }
    }
}
