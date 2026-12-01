//! CLI do pid2hmi: conversor de P&ID DXF para telas de SDCD/SCADA.

use clap::Parser;
use anyhow::Result;
use pid_dxf::parse_dxf;
use pid_model::{Decision, Instrument, PidModel};
use pid_isa::parse_tag;
use hmi_core::Exporter;
use hmi_export_jointjs::JointJsExporter;
use std::path::Path;

#[derive(Parser)]
#[command(name = "pid2hmi")]
#[command(about = "Conversor de P&ID DXF para telas de SDCD/SCADA")]
struct Cli {
    #[command(subcommand)]
    cmd: Commands,
}

#[derive(clap::Subcommand)]
enum Commands {
    Parse {
        #[arg(short, long)]
        input: String,
        #[arg(short, long)]
        output: String,
    },
    Convert {
        #[arg(short, long)]
        input: String,
        #[arg(short, long)]
        output: String,
        #[arg(short, long, default_value = "pivision")]
        target: String,
    },
    Report {
        #[arg(short, long)]
        model: String,
        #[arg(short, long)]
        output: String,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.cmd {
        Commands::Parse { input, output } => {
            let dxf = parse_dxf(Path::new(&input))?;
            let mut modelo = PidModel::new();
            for ent in dxf.entities {
                if let Some(tag) = extrair_tag(&ent) {
                    if let Ok(inst) = construir_instrumento(&tag) {
                        let _ = modelo.add_instrument(inst);
                    }
                }
            }
            std::fs::write(&output, serde_json::to_string(&modelo)?)?;
            println!("Parse: {} -> {} ({} instrumentos)", input, output, modelo.instruments.len());
        }
        Commands::Convert { input, output, target } => {
            let dxf = parse_dxf(Path::new(&input))?;
            let mut modelo = PidModel::new();
            for ent in dxf.entities {
                if let Some(tag) = extrair_tag(&ent) {
                    if let Ok(inst) = construir_instrumento(&tag) {
                        let _ = modelo.add_instrument(inst);
                    }
                }
            }
            let texto = match target.as_str() {
                "jointjs" => JointJsExporter::default().export(&modelo)?,
                "svg" => hmi_export_svg::SvgExporter.export(&modelo)?,
                "rapidscada" => hmi_export_rapidscada::MimExporter.export(&modelo)?,
                "pivision" => hmi_export_pivision::PiVisionExporter.export(&modelo)?,
                _ => anyhow::bail!("target nao suportado: {}", target),
            };
            std::fs::write(&output, texto)?;
            println!("Convert: {} -> {} (target: {}, {} instrumentos)", input, output, target, modelo.instruments.len());
        }
        Commands::Report { model, output } => {
            let conteudo = std::fs::read_to_string(&model)?;
            let modelo: PidModel = serde_json::from_str(&conteudo)?;
            let total = modelo.instruments.len();
            let mapped = modelo.instruments.iter().filter(|i| !i.symbol.is_empty()).count();
            let report = pid_report::ConferenceReport::new(total, mapped);
            std::fs::write(&output, format!("total_tags={} mapped_tags={} coverage={:.2}%\n", total, mapped, report.coverage_percent()))?;
            println!("Report: {} -> {} (coverage: {:.2}%)", model, output, report.coverage_percent());
        }
    }
    Ok(())
}

fn extrair_tag(ent: &pid_dxf::DxfEntity) -> Option<String> {
    None
}

fn construir_instrumento(tag: &str) -> Result<Instrument> {
    let parsed = parse_tag(tag)?;
    Ok(Instrument {
        tag: parsed,
        x: 0.0,
        y: 0.0,
        layer: String::new(),
        symbol: String::new(),
        confidence: 0.0,
        origin: "dxf".into(),
        decision: Some(Decision::Pendente),
    })
}
