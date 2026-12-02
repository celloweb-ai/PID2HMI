//! Imprime no stdout o JSON gerado pelo JointJsExporter para tres instrumentos.
//!
//! Uso: cargo run -p hmi-export-jointjs --example dump > saida.json

use hmi_core::Exporter;
use hmi_export_jointjs::JointJsExporter;
use pid_isa::parse_tag;
use pid_model::{Instrument, PidModel};

fn main() -> anyhow::Result<()> {
    let mut m = PidModel::new();
    for (t, x, y) in [
        ("FT-101", 100.0, 200.0),
        ("FIC-201", 300.0, 200.0),
        ("PT-102", 100.0, 50.0),
    ] {
        m.add_instrument(Instrument {
            tag: parse_tag(t)?,
            x,
            y,
            layer: "INSTRUMENTS".into(),
            ..Instrument::default()
        })?;
    }
    println!("{}", JointJsExporter::default().export(&m)?);
    Ok(())
}
