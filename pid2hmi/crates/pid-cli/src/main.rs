//! CLI do PID2HMI: conversor de P&ID DXF/DWG para telas de SDCD/SCADA.

use anyhow::Result;
use clap::Parser;
use hmi_core::Exporter;
use hmi_export_jointjs::JointJsExporter;
use pid_dxf::DxfEntity;
use pid_isa::find_tags;
use pid_model::{Decision, Instrument, PidModel};
use std::path::Path;

#[derive(Parser)]
#[command(name = "pid2hmi")]
#[command(about = "PID2HMI — Conversor de P&ID DXF/DWG para telas de SDCD/SCADA")]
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
        /// Exporta apenas instrumentos marcados como aceitos no modelo
        #[arg(long, default_value_t = false)]
        only_accepted: bool,
    },
    Report {
        #[arg(short, long)]
        model: String,
        #[arg(short, long)]
        output: String,
    },
    /// Gera pacote Experion PKS 4K + AVEVA PI Vision (.zip: SVG 4K + PNG 4K + PNG 3072x1806 + JSON)
    Experion {
        /// Arquivo JSON de HmiModel ou PDF de entrada (omitir para usar fixture golden PBE-1210B)
        #[arg(short, long)]
        input: Option<String>,
        /// Caminho do arquivo .zip de saída
        #[arg(short, long, default_value = "PBE-1210B_Experion_PIVision_Bundle.zip")]
        output: String,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.cmd {
        Commands::Parse { input, output } => {
            let (modelo, ignoradas) = carregar_modelo(&input)?;
            std::fs::write(&output, serde_json::to_string(&modelo)?)?;
            println!(
                "Parse: {} -> {} ({} instrumentos, {} duplicadas ignoradas)",
                input,
                output,
                modelo.instruments.len(),
                ignoradas
            );
        }
        Commands::Convert {
            input,
            output,
            target,
            only_accepted,
        } => {
            let (modelo, ignoradas) = if input.to_ascii_lowercase().ends_with(".json") {
                let raw = std::fs::read_to_string(&input)?;
                (serde_json::from_str::<PidModel>(&raw)?, 0)
            } else {
                carregar_modelo(&input)?
            };
            let options = hmi_core::ExportOptions {
                only_accepted,
                skip_rejected: true,
                include_metadata: true,
            };
            let texto = match target.as_str() {
                "jointjs" => JointJsExporter::default().export_with_options(&modelo, &options)?,
                "svg" => hmi_export_svg::SvgExporter.export_with_options(&modelo, &options)?,
                "intouch" => {
                    hmi_export_svg::InTouchSvgExporter.export_with_options(&modelo, &options)?
                }
                "fuxa" => hmi_export_fuxa::FuxaExporter.export_with_options(&modelo, &options)?,
                "rapidscada" => {
                    hmi_export_rapidscada::MimExporter.export_with_options(&modelo, &options)?
                }
                "pivision" => {
                    hmi_export_pivision::PiVisionExporter.export_with_options(&modelo, &options)?
                }
                "dexpi" => {
                    pid_dexpi::DexpiExporter::default().export_with_options(&modelo, &options)?
                }
                _ => anyhow::bail!("target nao suportado: {}", target),
            };
            std::fs::write(&output, texto)?;
            println!(
                "Convert: {} -> {} (target: {}, {} instrumentos, {} duplicadas ignoradas)",
                input,
                output,
                target,
                modelo.instruments.len(),
                ignoradas
            );
        }
        Commands::Report { model, output } => {
            let conteudo = std::fs::read_to_string(&model)?;
            let modelo: PidModel = serde_json::from_str(&conteudo)?;
            let total = modelo.instruments.len();
            let mapped = modelo
                .instruments
                .iter()
                .filter(|i| !i.symbol.is_empty())
                .count();
            let report = pid_report::ConferenceReport::new(total, mapped);
            std::fs::write(
                &output,
                format!(
                    "total_tags={} mapped_tags={} coverage={:.2}%\n",
                    total,
                    mapped,
                    report.coverage_percent()
                ),
            )?;
            println!(
                "Report: {} -> {} (coverage: {:.2}%)",
                model,
                output,
                report.coverage_percent()
            );
        }
        Commands::Experion { input, output } => {
            let model = match input {
                Some(ref p) if p.to_ascii_lowercase().ends_with(".json") => {
                    let raw = std::fs::read_to_string(p)?;
                    serde_json::from_str::<pid_pipeline::HmiModel>(&raw)?
                }
                Some(ref p) => {
                    let ingest = pid_pipeline::ingest_pid_file(
                        Path::new(p),
                        &pid_pipeline::IngestConfig::default(),
                    )?;
                    let title = Path::new(p)
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("PID2HMI");
                    pid_pipeline::extract_offline_from_ingest(&ingest, title).0
                }
                None => pid_pipeline::sample_pbe_1210b_model(),
            };
            let stem = if model.metadata.primary_tag.trim().is_empty() {
                "PID2HMI"
            } else {
                model.metadata.primary_tag.as_str()
            };
            let (_plan, audit, rendered) = pid_pipeline::render_model_preview_sync(&model)?;
            let bundle = pid_pipeline::export_all_artifacts(
                stem,
                &rendered.svg,
                &rendered.overlay_manifest,
            )?;
            std::fs::write(&output, &bundle.zip_bytes)?;
            println!(
                "Experion 4K ZIP: {} ({} bytes, {} overlays PI Vision, {} colisoes residuais)",
                output,
                bundle.zip_bytes.len(),
                rendered.overlay_manifest.overlays.len(),
                audit.residual_overlaps.len()
            );
        }
    }
    Ok(())
}

/// Le o arquivo CAD (DXF ASCII/Binario ou DWG via mmap + acadrust) e monta o modelo.
/// Devolve tambem quantas tags repetidas foram ignoradas.
fn carregar_modelo(input: &str) -> Result<(PidModel, usize)> {
    let dxf = pid_dxf::parse_cad_file(Path::new(input))?;
    Ok(modelo_das_entidades(&dxf.entities))
}

/// Cria um instrumento por tag encontrada no texto das entidades. A tag repetida (mesmo
/// codigo normalizado) fica so na primeira ocorrencia.
fn modelo_das_entidades(entidades: &[DxfEntity]) -> (PidModel, usize) {
    let mut modelo = PidModel::new();
    let mut ignoradas = 0;
    for ent in entidades {
        for inst in instrumentos_da_entidade(ent) {
            if modelo.add_instrument(inst).is_err() {
                ignoradas += 1;
            }
        }
    }
    (modelo, ignoradas)
}

/// Tags no texto de uma entidade (`TEXT`, `MTEXT`, `ATTRIB`), com a posicao e a camada dela.
/// O nome do bloco de um `INSERT` nao e lido: ele costuma nomear o simbolo, nao a tag.
fn instrumentos_da_entidade(ent: &DxfEntity) -> Vec<Instrument> {
    let texto = match ent.text_content() {
        Some(t) => t,
        None => return Vec::new(),
    };
    find_tags(&texto)
        .into_iter()
        .map(|m| Instrument {
            tag: m.tag,
            x: ent.start_x.unwrap_or(0.0),
            y: ent.start_y.unwrap_or(0.0),
            layer: ent.layer.clone(),
            symbol: String::new(),
            confidence: 0.0,
            origin: "dxf".into(),
            decision: Some(Decision::Pendente),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use pid_dxf::parse_dxf;

    fn modelo(dxf: &str) -> (PidModel, usize) {
        let desenho = parse_dxf(dxf).expect("DXF valido");
        modelo_das_entidades(&desenho.entities)
    }

    #[test]
    fn texto_vira_instrumento_com_posicao_e_camada() {
        let (m, ignoradas) =
            modelo("  0\nTEXT\n  8\nINSTRUMENTS\n 10\n10.0\n 20\n20.0\n  1\nFT-101\n");
        assert_eq!(ignoradas, 0);
        assert_eq!(m.instruments.len(), 1);
        let i = &m.instruments[0];
        assert_eq!(i.full_code(), "FT-101");
        assert_eq!(i.x, 10.0);
        assert_eq!(i.y, 20.0);
        assert_eq!(i.layer, "INSTRUMENTS");
        assert_eq!(i.origin, "dxf");
        assert_eq!(i.decision, Some(Decision::Pendente));
    }

    #[test]
    fn mtext_com_varias_linhas_composta_e_codigo_de_linha() {
        let (m, _) = modelo(
            "  0\nMTEXT\n  8\nL\n 10\n1.0\n 20\n2.0\n  1\nFT-101\\PLG/LIT 3326-17\\P3326-002 VC1\n",
        );
        let codigos: Vec<String> = m.instruments.iter().map(|i| i.full_code()).collect();
        assert_eq!(codigos, vec!["FT-101", "LG-3326-17", "LIT-3326-17"]);
        assert!(m.instruments.iter().all(|i| i.x == 1.0 && i.y == 2.0));
    }

    #[test]
    fn atributo_vira_instrumento() {
        let (m, _) =
            modelo("  0\nATTRIB\n  8\nI\n 10\n5.0\n 20\n6.0\n  2\nTAG\n  1\nLIT 3326-17\n");
        assert_eq!(m.instruments.len(), 1);
        assert_eq!(m.instruments[0].full_code(), "LIT-3326-17");
    }

    #[test]
    fn tag_repetida_conta_como_ignorada() {
        let (m, ignoradas) = modelo("  0\nTEXT\n  1\nFT-101\n  0\nTEXT\n  1\nFT 101\n");
        assert_eq!(m.instruments.len(), 1);
        assert_eq!(ignoradas, 1);
    }

    #[test]
    fn entidades_sem_texto_nao_geram_instrumentos() {
        let (m, ignoradas) =
            modelo("  0\nLINE\n  8\nPROCESS\n 10\n0.0\n 20\n0.0\n  0\nINSERT\n  2\nFT-101\n");
        assert!(m.instruments.is_empty());
        assert_eq!(ignoradas, 0);
    }
}
