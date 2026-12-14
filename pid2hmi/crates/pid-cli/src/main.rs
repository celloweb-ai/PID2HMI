//! CLI do PID2HMI: conversor de P&ID (DXF/DWG/PDF/Imagem/JSON) para telas sinóticas
//! Honeywell Experion PKS 4K compatíveis como fundo estático no AVEVA PI Vision (SVG, PNG, JPG, ZIP).

use anyhow::Result;
use clap::Parser;
use pid_dxf::DxfEntity;
use pid_isa::find_tags;
use pid_model::{Decision, Instrument, PidModel};
use std::path::Path;

#[derive(Parser)]
#[command(name = "pid2hmi")]
#[command(
    about = "PID2HMI — Conversor de P&ID para telas sinóticas Honeywell Experion PKS / AVEVA PI Vision"
)]
struct Cli {
    #[command(subcommand)]
    cmd: Commands,
}

#[derive(clap::Subcommand)]
enum Commands {
    /// Extrai tags ISA-5.1 de um arquivo CAD (DXF/DWG) para JSON PidModel
    Parse {
        #[arg(short, long)]
        input: String,
        #[arg(short, long)]
        output: String,
    },
    /// Gera relatório de cobertura (TXT ou CSV quando extensão .csv) a partir de um JSON PidModel
    Report {
        #[arg(short, long)]
        model: String,
        #[arg(short, long)]
        output: String,
    },
    /// Gera a planilha modelo Excel (.xlsx) usando o exportador oficial de pid-tags
    TemplateXlsx {
        #[arg(short, long, default_value = "base_tags_modelo.xlsx")]
        output: String,
    },
    /// Gera tela Experion PKS 4K + AVEVA PI Vision (.zip, .svg, .png ou .jpg)
    Experion {
        /// Arquivo de entrada: JSON (HmiModel), DXF, DWG, PDF ou Imagem (omitir para usar modelo demo P-101A)
        #[arg(short, long)]
        input: Option<String>,
        /// Caminho de saída (.zip pacote completo, .svg 4K, .png ou .jpg)
        #[arg(short, long, default_value = "P-101A_Experion_PIVision_Bundle.zip")]
        output: String,
        /// Opcional: exportar também o SVG 4K avulso para o caminho informado
        #[arg(long)]
        export_svg: Option<String>,
        /// Opcional: exportar também o PNG (3072×1806 se contiver 3072/pivision, senão 4K)
        #[arg(long)]
        export_png: Option<String>,
        /// Opcional: exportar também o JPG (3072×1806 se contiver 3072/pivision, senão 4K)
        #[arg(long)]
        export_jpg: Option<String>,
        /// Opcional: exportar modelo semântico em DEXPI 2.0.1 XML (clean-room MIT via quick-xml)
        #[arg(long)]
        export_dexpi: Option<String>,
        /// Opcional: exportar widget SVG dinâmico compatível com FUXA (>= 1.3.6, bloco //!export-start)
        #[arg(long)]
        export_fuxa: Option<String>,
        /// Opcional: exportar SVG agrupado para AVEVA InTouch Industrial Graphics
        #[arg(long)]
        export_intouch: Option<String>,
        /// Opcional: exportar esquema XML (.sch) para Rapid SCADA 6.x
        #[arg(long)]
        export_rapid_scada: Option<String>,
    },
}

fn ensure_svg_tree<'a>(
    cache: &'a mut Option<pid_pipeline::SvgTree>,
    svg: &str,
) -> Result<&'a pid_pipeline::SvgTree> {
    if cache.is_none() {
        let tree = pid_pipeline::parse_svg_tree(svg)?;
        return Ok(cache.insert(tree));
    }
    cache
        .as_ref()
        .ok_or_else(|| anyhow::anyhow!("Falha interna ao acessar cache de árvore SVG"))
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.cmd {
        Commands::Parse { input, output } => {
            let (modelo, ignoradas) = carregar_modelo(&input)?;
            let json = serde_json::to_string_pretty(&modelo)?;
            pid_pipeline::write_file_atomic(Path::new(&output), json.as_bytes())?;
            println!(
                "Parse: {} -> {} ({} instrumentos, {} duplicadas ignoradas)",
                input,
                output,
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
            if output.to_ascii_lowercase().ends_with(".csv") {
                let mut csv = String::from("\u{FEFF}tag,symbol,layer,x,y,decision\n");
                for inst in &modelo.instruments {
                    let dec = inst
                        .decision
                        .as_ref()
                        .map(|d| format!("{d:?}"))
                        .unwrap_or_else(|| "Pending".to_string());
                    csv.push_str(&format!(
                        "{},{},{},{:.2},{:.2},{}\n",
                        pid_report::csv_escape(&inst.full_code()),
                        pid_report::csv_escape(&inst.symbol),
                        pid_report::csv_escape(&inst.layer),
                        inst.x,
                        inst.y,
                        pid_report::csv_escape(&dec)
                    ));
                }
                pid_pipeline::write_file_atomic(Path::new(&output), csv.as_bytes())?;
            } else {
                let txt = format!(
                    "total_tags={} mapped_tags={} coverage={:.2}%\n",
                    total,
                    mapped,
                    report.coverage_percent()
                );
                pid_pipeline::write_file_atomic(Path::new(&output), txt.as_bytes())?;
            }
            println!(
                "Report: {} -> {} (coverage: {:.2}%)",
                model,
                output,
                report.coverage_percent()
            );
        }
        Commands::TemplateXlsx { output } => {
            pid_tags::generate_template_xlsx(Path::new(&output))?;
            println!("Template XLSX gerado: {output}");
        }
        Commands::Experion {
            input,
            output,
            export_svg,
            export_png,
            export_jpg,
            export_dexpi,
            export_fuxa,
            export_intouch,
            export_rapid_scada,
        } => {
            let model = match input {
                Some(ref p) => {
                    let lower = p.to_ascii_lowercase();
                    if lower.ends_with(".json") {
                        let raw = std::fs::read_to_string(p)?;
                        serde_json::from_str::<pid_pipeline::HmiModel>(&raw)?
                    } else if lower.ends_with(".dxf") || lower.ends_with(".dwg") {
                        let (cad_model, _) = carregar_modelo(p)?;
                        let title = Path::new(p)
                            .file_stem()
                            .and_then(|s| s.to_str())
                            .unwrap_or("PID2HMI");
                        let (min_x, max_x, min_y, max_y) = cad_bounds(&cad_model.instruments);
                        let dx = (max_x - min_x).max(1.0);
                        let dy = (max_y - min_y).max(1.0);
                        let inputs: Vec<pid_pipeline::SimpleInstrumentInput> = cad_model
                            .instruments
                            .iter()
                            .map(|inst| pid_pipeline::SimpleInstrumentInput {
                                tag: inst.full_code(),
                                layer: inst.layer.clone(),
                                x_norm: Some(((inst.x - min_x) / dx).clamp(0.0, 1.0)),
                                y_norm: Some((1.0 - ((inst.y - min_y) / dy)).clamp(0.0, 1.0)),
                                ..Default::default()
                            })
                            .collect();
                        pid_pipeline::model_from_simple_instruments(title, None, &inputs)
                    } else {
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
                }
                None => pid_pipeline::sample_process_pump_model(),
            };

            let stem = if model.metadata.primary_tag.trim().is_empty() {
                "PID2HMI"
            } else {
                model.metadata.primary_tag.as_str()
            };
            let (plan, audit, rendered) = pid_pipeline::render_model_preview_sync(&model)?;

            // EXP-P01: blocking export gate BEFORE any file is written (never write then warn).
            let qa = pid_pipeline::validate_export_pre_write(&model, &plan, &audit, &rendered);
            for w in &qa.warnings {
                eprintln!("AVISO (nao bloqueante): {w}");
            }
            if !qa.passed {
                for v in &qa.blocking_violations {
                    eprintln!("BLOQUEIO QA [{:?}] {}: {}", v.kind, v.subject, v.message);
                }
                anyhow::bail!(
                    "Exportacao bloqueada pelo QA Gate ({} violacao(oes) bloqueante(s)); nenhum arquivo foi gravado",
                    qa.blocking_violations.len()
                );
            }

            let write = |path: &str, bytes: &[u8]| -> Result<()> {
                pid_pipeline::write_file_atomic(Path::new(path), bytes)?;
                Ok(())
            };
            let out_lower = output.to_ascii_lowercase();
            let mut cached_tree = None;
            if out_lower.ends_with(".svg") {
                write(&output, rendered.svg.as_bytes())?;
            } else if out_lower.ends_with(".png") {
                let tree = pid_pipeline::parse_svg_tree(&rendered.svg)?;
                let bytes = if out_lower.contains("3072") || out_lower.contains("pivision") {
                    pid_pipeline::rasterize_pivision_3072_png(&tree)?
                } else {
                    pid_pipeline::rasterize_4k_png(&tree)?
                };
                write(&output, &bytes)?;
                cached_tree = Some(tree);
            } else if out_lower.ends_with(".jpg") || out_lower.ends_with(".jpeg") {
                let tree = pid_pipeline::parse_svg_tree(&rendered.svg)?;
                let bytes = if out_lower.contains("3072") || out_lower.contains("pivision") {
                    pid_pipeline::rasterize_pivision_3072_jpg(&tree)?
                } else {
                    pid_pipeline::rasterize_4k_jpg(&tree)?
                };
                write(&output, &bytes)?;
                cached_tree = Some(tree);
            } else {
                let bundle = pid_pipeline::export_all_artifacts(
                    stem,
                    &rendered.svg,
                    &rendered.overlay_manifest,
                )?;
                write(&output, &bundle.zip_bytes)?;
            }

            if let Some(ref svg_path) = export_svg {
                write(svg_path, rendered.svg.as_bytes())?;
            }
            if let Some(ref png_path) = export_png {
                let tree = ensure_svg_tree(&mut cached_tree, &rendered.svg)?;
                let lower = png_path.to_ascii_lowercase();
                let bytes = if lower.contains("3072") || lower.contains("pivision") {
                    pid_pipeline::rasterize_pivision_3072_png(tree)?
                } else {
                    pid_pipeline::rasterize_4k_png(tree)?
                };
                write(png_path, &bytes)?;
            }
            if let Some(ref jpg_path) = export_jpg {
                let tree = ensure_svg_tree(&mut cached_tree, &rendered.svg)?;
                let lower = jpg_path.to_ascii_lowercase();
                let bytes = if lower.contains("3072") || lower.contains("pivision") {
                    pid_pipeline::rasterize_pivision_3072_jpg(tree)?
                } else {
                    pid_pipeline::rasterize_4k_jpg(tree)?
                };
                write(jpg_path, &bytes)?;
            }
            if let Some(ref dexpi_path) = export_dexpi {
                let xml = pid_pipeline::export_dexpi_2_0_1_xml(&model)?;
                write(dexpi_path, xml.as_bytes())?;
            }
            if let Some(ref fuxa_path) = export_fuxa {
                let svg = pid_pipeline::export_fuxa_svg_widget(&model, &rendered.overlay_manifest)?;
                write(fuxa_path, svg.as_bytes())?;
            }
            if let Some(ref intouch_path) = export_intouch {
                let svg = pid_pipeline::export_intouch_grouped_svg(
                    &model,
                    &rendered.overlay_manifest,
                    &rendered.svg,
                )?;
                write(intouch_path, svg.as_bytes())?;
            }
            if let Some(ref rapid_path) = export_rapid_scada {
                let bg_name = export_svg
                    .as_deref()
                    .and_then(|p| Path::new(p).file_name().and_then(|n| n.to_str()))
                    .map(String::from)
                    .unwrap_or_else(|| {
                        format!("{}_Experion_4K.svg", pid_pipeline::sanitize_stem(stem))
                    });
                let sch = pid_pipeline::export_rapid_scada_scheme_xml(
                    &model,
                    &rendered.overlay_manifest,
                    &bg_name,
                )?;
                write(rapid_path, sch.as_bytes())?;
            }

            println!(
                "Experion 4K / AVEVA PI Vision: {} ({} overlays PI Vision, {} colisoes residuais, topologia: {:?})",
                output,
                rendered.overlay_manifest.overlays.len(),
                audit.residual_overlaps.len(),
                model.topology_confidence
            );
        }
    }
    Ok(())
}

fn cad_bounds(instruments: &[Instrument]) -> (f64, f64, f64, f64) {
    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for i in instruments {
        min_x = min_x.min(i.x);
        max_x = max_x.max(i.x);
        min_y = min_y.min(i.y);
        max_y = max_y.max(i.y);
    }
    if !min_x.is_finite() {
        (0.0, 1.0, 0.0, 1.0)
    } else {
        (min_x, max_x, min_y, max_y)
    }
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
