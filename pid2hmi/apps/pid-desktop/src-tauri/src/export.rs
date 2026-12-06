//! Ponte de exportação do desktop `PID2HMI` para os exportadores reais do workspace:
//! - FUXA (`hmi-export-fuxa`, MIT, compatível com FUXA >= 1.3.6)
//! - AVEVA PI Vision (`hmi-export-pivision`: fundo estático ≤ 2 MB + tags e pacote Custom Symbol AngularJS)
//! - AVEVA InTouch Industrial Graphics (`hmi-export-svg::InTouchSvgExporter`)
//! - Rapid SCADA (`hmi-export-rapidscada`: par `fundo.svg` + `esquema.xml`)
//! - DEXPI 2.0.1 XML (`pid-dexpi`, clean-room `quick-xml`, MIT)
//! - JointJS JSON (`hmi-export-jointjs`)
//! - Relatório de Conferência e Rastreabilidade (`pid-report`)
//! - Projeto desktop JSON (`Project` DTO)
//!
//! Toda geração e escrita de arquivos ocorre fora da thread principal da UI via `tokio::task::spawn_blocking`.

use crate::domain::Project;
use hmi_core::{ExportOptions, Exporter};
use hmi_export_fuxa::{FuxaExporter, FUXA_MIN_VERSION};
use hmi_export_jointjs::JointJsExporter;
use hmi_export_pivision::{PiVisionExporter, PI_VISION_MAX_SVG_BYTES};
use hmi_export_rapidscada::MimExporter;
use hmi_export_svg::InTouchSvgExporter;
use pid_dexpi::{export_dexpi_xml, DEXPI_SPEC_VERSION};
use pid_isa::{parse_tag, IsaTag};
use pid_model::{Decision, Instrument as ModelInstrument, PidModel};
use pid_report::{ConferenceReport, TraceabilityMatrix};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportTarget {
    #[default]
    Experion4kPiVisionZip,
    Experion4kSvg,
    FuxaSvg,
    NormalizedHmiSvg,
    PiVisionStatic,
    PiVisionCustomSymbol,
    InTouchSvg,
    RapidScadaScheme,
    DexpiXml,
    JointJsJson,
    ConferenceReport,
    ProjectJson,
}

pub const ALL_TARGETS: &[ExportTarget] = &[
    ExportTarget::Experion4kPiVisionZip,
    ExportTarget::Experion4kSvg,
    ExportTarget::FuxaSvg,
    ExportTarget::NormalizedHmiSvg,
    ExportTarget::PiVisionStatic,
    ExportTarget::PiVisionCustomSymbol,
    ExportTarget::InTouchSvg,
    ExportTarget::RapidScadaScheme,
    ExportTarget::DexpiXml,
    ExportTarget::JointJsJson,
    ExportTarget::ConferenceReport,
    ExportTarget::ProjectJson,
];

impl ExportTarget {
    pub const fn label_en(self) -> &'static str {
        match self {
            Self::Experion4kPiVisionZip => {
                "Honeywell Experion PKS 4K + AVEVA PI Vision Bundle (.zip: SVG + 4K/3072 PNG + JSON)"
            }
            Self::Experion4kSvg => {
                "Honeywell Experion PKS 4K Normalized SVG (3840×2160 · 9 Layers · PI Vision BG)"
            }
            Self::FuxaSvg => "FUXA Dynamic SVG Widget (MIT, >= 1.3.6)",
            Self::NormalizedHmiSvg => {
                "Normalized HMI Screen (UARU ASM Silver / ISA-101 · 1908×1032 SVG)"
            }
            Self::PiVisionStatic => "AVEVA PI Vision — Static SVG (<= 2 MB) + Tag List",
            Self::PiVisionCustomSymbol => "AVEVA PI Vision — Custom Symbol (AngularJS + HTML)",
            Self::InTouchSvg => "AVEVA InTouch Industrial Graphics (Grouped SVG)",
            Self::RapidScadaScheme => "Rapid SCADA — fundo.svg + esquema.xml (Apache-2.0)",
            Self::DexpiXml => "DEXPI 2.0.1 XML (Clean-Room quick-xml)",
            Self::JointJsJson => "JointJS Diagram JSON",
            Self::ConferenceReport => "Conference & Traceability Report (CSV + TXT)",
            Self::ProjectJson => "PID2HMI Desktop Project JSON",
        }
    }

    pub const fn label_pt(self) -> &'static str {
        match self {
            Self::Experion4kPiVisionZip => {
                "Pacote Experion PKS 4K + AVEVA PI Vision (.zip: SVG + PNG 4K/3072 + JSON)"
            }
            Self::Experion4kSvg => {
                "SVG 4K Honeywell Experion PKS (3840×2160 · 9 Camadas · Fundo PI Vision)"
            }
            Self::FuxaSvg => "FUXA Widget SVG Dinâmico (MIT, >= 1.3.6)",
            Self::NormalizedHmiSvg => {
                "Tela HMI Normalizada (UARU ASM Silver / ISA-101 · 1908×1032 SVG)"
            }
            Self::PiVisionStatic => "AVEVA PI Vision — Fundo Estático (<= 2 MB) + Lista de Tags",
            Self::PiVisionCustomSymbol => "AVEVA PI Vision — Custom Symbol (AngularJS + HTML)",
            Self::InTouchSvg => "AVEVA InTouch Industrial Graphics (SVG Agrupado)",
            Self::RapidScadaScheme => "Rapid SCADA — fundo.svg + esquema.xml (Apache-2.0)",
            Self::DexpiXml => "DEXPI 2.0.1 XML (Clean-Room quick-xml)",
            Self::JointJsJson => "JointJS Diagrama JSON",
            Self::ConferenceReport => "Relatório de Conferência e Rastreabilidade (CSV + TXT)",
            Self::ProjectJson => "Projeto Desktop PID2HMI (JSON)",
        }
    }

    pub fn technical_note(self, pt: bool) -> String {
        match self {
            Self::Experion4kPiVisionZip => {
                if pt {
                    "Pipeline completo 100% Rust (resvg/tiny-skia): empacota em .zip (nível 9) o SVG 4K Experion PKS (3840×2160, 9 camadas, zero colisões), PNG 4K Lossless RGB8, PNG 3072×1806 Lossless (escala 0.8 ancorada no topo sobre #C0C0C0) e *_overlay_map.json para PI Vision."
                        .to_string()
                } else {
                    "Full pure-Rust pipeline (resvg/tiny-skia): packages level-9 .zip with 4K Experion PKS SVG (3840×2160, 9 layers, collision-solved), Lossless 4K RGB8 PNG, Lossless 3072×1806 RGB8 PNG (0.8 uniform scale top-anchored over #C0C0C0), and *_overlay_map.json for PI Vision."
                        .to_string()
                }
            }
            Self::Experion4kSvg => {
                if pt {
                    "Gera SVG vetorial 4K (3840×2160) no padrão Honeywell Experion PKS / ISA-101 com 9 camadas ordenadas, gradientes 2.5D metálicos, roteamento Manhattan 90°, solver de colisões e campos de valor vivo sempre vazios para PI Vision."
                        .to_string()
                } else {
                    "Generates a 4K vector SVG (3840×2160) in Honeywell Experion PKS / ISA-101 style with 9 ordered layers, 2.5D metallic gradients, 90° Manhattan routing, collision solver, and strictly empty live value boxes for PI Vision."
                        .to_string()
                }
            }
            Self::FuxaSvg => {
                if pt {
                    format!("Gera widget SVG dinâmico com bloco //!export-start / //!export-end (_pn_, _ps_, _pc_) em paleta UARU ASM Silver (#C0C0C0) e formatação D3/D2/D1/D0. Requisito: FUXA >= {FUXA_MIN_VERSION}.")
                } else {
                    format!("Generates a dynamic SVG widget with //!export-start / //!export-end (_pn_, _ps_, _pc_) using UARU ASM Silver (#C0C0C0) palette and D3/D2/D1/D0 formatting. Requires FUXA >= {FUXA_MIN_VERSION}.")
                }
            }
            Self::NormalizedHmiSvg => {
                if pt {
                    "Gera tela HMI em conformidade com uaru_rules.json (4103-50-6200-G18-0007-001 Rev AB1): 1908×1032, fundo ASM Silver #C0C0C0, caixas #DDDDDD, tipografia Arial, precisão D3/D2/D1/D0, linhas #5F5F5F e atuadores PROC-08 neutralizados (#CECECE)."
                        .to_string()
                } else {
                    "Generates an HMI screen compliant with uaru_rules.json (4103-50-6200-G18-0007-001 Rev AB1): 1908×1032, ASM Silver #C0C0C0 background, #DDDDDD data boxes, Arial typography, D3/D2/D1/D0 precision, #5F5F5F lines, and PROC-08 neutralized actuators (#CECECE)."
                        .to_string()
                }
            }
            Self::PiVisionStatic => {
                if pt {
                    format!("PI Vision importa SVGs comuns apenas como fundo estático (máx. {} MB). Exporta background.svg validado + tags.csv + tags.json em uma pasta.", PI_VISION_MAX_SVG_BYTES / (1024 * 1024))
                } else {
                    format!("PI Vision imports standard SVGs as static backgrounds only (max {} MB). Exports validated background.svg + tags.csv + tags.json to a folder.", PI_VISION_MAX_SVG_BYTES / (1024 * 1024))
                }
            }
            Self::PiVisionCustomSymbol => {
                if pt {
                    "Gera pacote real de extensibilidade PI Vision Custom Symbol (controller AngularJS + templates HTML + README) para dados ao vivo."
                        .to_string()
                } else {
                    "Generates an authentic PI Vision Custom Symbol package (AngularJS controller + HTML templates + README) for live data binding."
                        .to_string()
                }
            }
            Self::InTouchSvg => {
                if pt {
                    "Gera SVG limpo em escala neutra agrupado por camada (<g id=\"layer_...\">) e símbolo (<g id=\"sym_...\">) para AVEVA InTouch Industrial Graphics."
                        .to_string()
                } else {
                    "Generates a clean neutral-palette SVG grouped by layer (<g id=\"layer_...\">) and symbol (<g id=\"sym_...\">) for AVEVA InTouch Industrial Graphics."
                        .to_string()
                }
            }
            Self::RapidScadaScheme => {
                if pt {
                    "Exporta o par fundo.svg + esquema.xml (<SchemeView> com DynamicText e InCnlNum) compatível com Rapid SCADA Scheme Editor."
                        .to_string()
                } else {
                    "Exports the fundo.svg + esquema.xml pair (<SchemeView> with DynamicText and InCnlNum) for Rapid SCADA Scheme Editor."
                        .to_string()
                }
            }
            Self::DexpiXml => {
                if pt {
                    format!("Serialização clean-room em Rust para DEXPI {DEXPI_SPEC_VERSION} XML usando quick-xml (MIT), sem código AGPL/GPL.")
                } else {
                    format!("Clean-room Rust serialization to DEXPI {DEXPI_SPEC_VERSION} XML using quick-xml (MIT), zero AGPL/GPL code.")
                }
            }
            Self::JointJsJson => {
                if pt {
                    "Exporta células JointJS em JSON para integração com editores web baseados em JointJS."
                        .to_string()
                } else {
                    "Exports JointJS cells as JSON for web diagram editors built on JointJS."
                        .to_string()
                }
            }
            Self::ConferenceReport => {
                if pt {
                    "Gera traceability.csv (matriz tag -> símbolo -> destino) e conference_report.txt com cobertura de revisão via pid-report."
                        .to_string()
                } else {
                    "Generates traceability.csv (tag -> symbol -> target matrix) and conference_report.txt with review coverage via pid-report."
                        .to_string()
                }
            }
            Self::ProjectJson => {
                if pt {
                    "Salva o DTO JSON nativo do desktop PID2HMI para backup do estado em memória."
                        .to_string()
                } else {
                    "Saves the PID2HMI desktop JSON DTO to back up the current in-memory project state."
                        .to_string()
                }
            }
        }
    }

    pub const fn is_folder_bundle(self) -> bool {
        matches!(
            self,
            Self::PiVisionStatic
                | Self::PiVisionCustomSymbol
                | Self::RapidScadaScheme
                | Self::ConferenceReport
        )
    }

    pub const fn default_filename(self) -> &'static str {
        match self {
            Self::Experion4kPiVisionZip => "pid2hmi_Experion_PIVision_Bundle.zip",
            Self::Experion4kSvg => "pid2hmi_Experion_4K.svg",
            Self::FuxaSvg => "pid2hmi-fuxa-widget.svg",
            Self::NormalizedHmiSvg => "pid2hmi-normalized-hmi.svg",
            Self::InTouchSvg => "pid2hmi-intouch.svg",
            Self::DexpiXml => "pid2hmi-dexpi-2.0.1.xml",
            Self::JointJsJson => "pid2hmi-jointjs.json",
            Self::ProjectJson => "pid2hmi-project.json",
            Self::PiVisionStatic
            | Self::PiVisionCustomSymbol
            | Self::RapidScadaScheme
            | Self::ConferenceReport => "",
        }
    }

    pub const fn file_filter(self) -> (&'static str, &'static [&'static str]) {
        match self {
            Self::Experion4kPiVisionZip => ("ZIP Bundle", &["zip"]),
            Self::Experion4kSvg | Self::FuxaSvg | Self::NormalizedHmiSvg | Self::InTouchSvg => {
                ("SVG", &["svg"])
            }
            Self::DexpiXml => ("DEXPI XML", &["xml"]),
            Self::JointJsJson | Self::ProjectJson => ("JSON", &["json"]),
            Self::PiVisionStatic
            | Self::PiVisionCustomSymbol
            | Self::RapidScadaScheme
            | Self::ConferenceReport => ("All", &["*"]),
        }
    }
}

/// Arquivo gerado em memória pronto para gravação em disco (texto UTF-8 ou binário ZIP/PNG).
#[derive(Debug, Clone)]
pub struct ExportArtifact {
    pub filename: String,
    pub contents: String,
    pub binary_bytes: Option<Vec<u8>>,
}

impl ExportArtifact {
    pub fn text(filename: impl Into<String>, contents: String) -> Self {
        Self {
            filename: filename.into(),
            contents,
            binary_bytes: None,
        }
    }

    pub fn binary(filename: impl Into<String>, bytes: Vec<u8>) -> Self {
        Self {
            filename: filename.into(),
            contents: String::new(),
            binary_bytes: Some(bytes),
        }
    }

    pub fn as_bytes(&self) -> &[u8] {
        self.binary_bytes
            .as_deref()
            .unwrap_or(self.contents.as_bytes())
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.binary_bytes
            .unwrap_or_else(|| self.contents.into_bytes())
    }
}

/// Converte o `Project` desktop (ou um `HmiModel` semântico já extraído/demo) para `pid_pipeline::HmiModel`.
pub fn project_to_hmi_model(
    project: &Project,
    only_accepted: bool,
    override_model: Option<&pid_pipeline::HmiModel>,
) -> pid_pipeline::HmiModel {
    if let Some(m) = override_model {
        return m.clone();
    }
    let inputs: Vec<pid_pipeline::SimpleInstrumentInput> = project
        .instruments
        .iter()
        .filter(|i| {
            if only_accepted {
                i.decision == "accepted"
            } else {
                i.decision != "rejected"
            }
        })
        .map(|i| {
            let mut alarms = Vec::new();
            if let Some(al) = &i.alarms {
                if al.ll.is_some() {
                    alarms.push("LL".to_string());
                }
                if al.l.is_some() {
                    alarms.push("L".to_string());
                }
                if al.h.is_some() {
                    alarms.push("H".to_string());
                }
                if al.hh.is_some() {
                    alarms.push("HH".to_string());
                }
            }
            pid_pipeline::SimpleInstrumentInput {
                tag: i.tag.clone(),
                function: i.function.clone(),
                unit: i.unit.clone(),
                description: i.description.clone(),
                alarms,
                layer: i.layer.clone(),
            }
        })
        .collect();
    pid_pipeline::model_from_simple_instruments(&project.name, None, &inputs)
}

/// Converte o `Project` desktop no `PidModel` canônico consumido pelos exportadores nativos.
pub fn project_to_pid_model(project: &Project) -> PidModel {
    let mut model = PidModel::new();
    for inst in &project.instruments {
        let tag = parse_tag(&inst.tag).unwrap_or_else(|_| {
            // Preserva intactos formatos industriais estendidos (`10-PI-1211-05`,
            // `LG/LIT-3326-17`, `PSV-1211-04A/B`) sem duplicar o primeiro caractere.
            let trimmed = inst.tag.trim();
            if let Some((prefix, rest)) = trimmed.split_once('-') {
                let mut chars = prefix.chars();
                if let Some(first) = chars.next() {
                    if first.is_ascii_alphabetic() && !rest.is_empty() {
                        return IsaTag {
                            measured_variable: first.to_string(),
                            modifier: chars.collect(),
                            suffix: rest.to_string(),
                            raw: trimmed.to_string(),
                        };
                    }
                }
            }
            IsaTag {
                measured_variable: String::new(),
                modifier: String::new(),
                suffix: trimmed.to_string(),
                raw: trimmed.to_string(),
            }
        });
        let decision = match inst.decision.as_str() {
            "accepted" => Some(Decision::Aceito),
            "rejected" => Some(Decision::Rejeitado),
            _ => Some(Decision::Pendente),
        };
        let origin = if !inst.pdf_sources.is_empty() {
            let first = &inst.pdf_sources[0];
            format!("pdf:p{}:{}", first.page, first.method)
        } else if !inst.handle.is_empty() {
            format!("cad:{}", inst.handle)
        } else {
            "desktop".to_string()
        };
        let symbol = if !inst.function.is_empty() && !inst.unit.is_empty() {
            format!("{} [{}]", inst.function, inst.unit)
        } else if !inst.function.is_empty() {
            inst.function.clone()
        } else {
            String::new()
        };
        let confidence = match decision {
            Some(Decision::Aceito) => 1.0,
            Some(Decision::Rejeitado) => 0.0,
            _ => 0.5,
        };
        let x = inst.x.filter(|v| v.is_finite()).unwrap_or(0.0);
        let y = inst.y.filter(|v| v.is_finite()).unwrap_or(0.0);

        let _ = model.add_instrument(ModelInstrument {
            tag,
            x,
            y,
            layer: inst.layer.clone(),
            symbol,
            confidence,
            origin,
            decision,
        });
    }
    model
}

/// Gera os artefatos de exportação para o destino selecionado (sem tocar no disco).
pub fn build_artifacts(
    project: &Project,
    target: ExportTarget,
    only_accepted: bool,
    include_metadata: bool,
) -> Result<Vec<ExportArtifact>, String> {
    build_artifacts_with_model(project, target, only_accepted, include_metadata, None)
}

/// Variante de [`build_artifacts`] que aceita um `HmiModel` semântico opcional (ex.: extraído via VLM ou fixture `PBE-1210B`).
pub fn build_artifacts_with_model(
    project: &Project,
    target: ExportTarget,
    only_accepted: bool,
    include_metadata: bool,
    override_model: Option<&pid_pipeline::HmiModel>,
) -> Result<Vec<ExportArtifact>, String> {
    let options = ExportOptions {
        only_accepted,
        skip_rejected: true,
        include_metadata,
    };

    match target {
        ExportTarget::Experion4kPiVisionZip => {
            let hmi_model = project_to_hmi_model(project, only_accepted, override_model);
            let stem = if !hmi_model.metadata.primary_tag.trim().is_empty() {
                hmi_model.metadata.primary_tag.clone()
            } else if !project.name.trim().is_empty() {
                project.name.clone()
            } else {
                "PID2HMI".to_string()
            };
            let (_plan, _audit, rendered) =
                pid_pipeline::render_model_preview_sync(&hmi_model).map_err(|e| e.to_string())?;
            let bundle = pid_pipeline::export_all_artifacts(
                &stem,
                &rendered.svg,
                &rendered.overlay_manifest,
            )
            .map_err(|e| e.to_string())?;
            Ok(vec![ExportArtifact::binary(
                bundle.zip_filename,
                bundle.zip_bytes,
            )])
        }
        ExportTarget::Experion4kSvg => {
            let hmi_model = project_to_hmi_model(project, only_accepted, override_model);
            let (_plan, _audit, rendered) =
                pid_pipeline::render_model_preview_sync(&hmi_model).map_err(|e| e.to_string())?;
            Ok(vec![ExportArtifact::text(
                target.default_filename(),
                rendered.svg,
            )])
        }
        ExportTarget::ProjectJson => {
            let mut filtered = project.clone();
            if only_accepted {
                filtered.instruments.retain(|i| i.decision == "accepted");
            }
            let json = serde_json::to_string_pretty(&filtered).map_err(|e| e.to_string())?;
            Ok(vec![ExportArtifact::text(target.default_filename(), json)])
        }
        ExportTarget::FuxaSvg => {
            let model = project_to_pid_model(project);
            let svg = FuxaExporter
                .export_with_options(&model, &options)
                .map_err(|e| e.to_string())?;
            Ok(vec![ExportArtifact::text(target.default_filename(), svg)])
        }
        ExportTarget::NormalizedHmiSvg => {
            let records: Vec<pid_tags::TagRecord> = project
                .instruments
                .iter()
                .filter(|i| {
                    if only_accepted {
                        i.decision == "accepted"
                    } else {
                        i.decision != "rejected"
                    }
                })
                .map(|i| {
                    let mut rec = pid_tags::TagRecord::new(
                        &i.tag,
                        &i.description,
                        &i.unit,
                        i.alarms.clone().unwrap_or_default(),
                        "project",
                        pid_tags::TagStatus::Active,
                    );
                    if !i.function.is_empty() {
                        rec.extra_columns
                            .insert("Function Tag".to_string(), i.function.clone());
                    }
                    rec
                })
                .collect();
            let refs: Vec<&pid_tags::TagRecord> = records.iter().collect();
            let title = if project.name.trim().is_empty() {
                "Tela Normalizada"
            } else {
                project.name.as_str()
            };
            let screen = pid_tags::build_screen_from_tags(title, &refs);
            let svg = pid_tags::render_normalized_screen_svg(&screen, true);
            Ok(vec![ExportArtifact::text(target.default_filename(), svg)])
        }
        ExportTarget::PiVisionStatic => {
            let model = project_to_pid_model(project);
            let bundle = PiVisionExporter
                .export_static_bundle(&model, &options)
                .map_err(|e| e.to_string())?;
            Ok(vec![
                ExportArtifact::text("background.svg", bundle.background_svg),
                ExportArtifact::text("tags.csv", bundle.tags_csv),
                ExportArtifact::text("tags.json", bundle.tags_json),
            ])
        }
        ExportTarget::PiVisionCustomSymbol => {
            let model = project_to_pid_model(project);
            let symbol_seed = if project.name.trim().is_empty() {
                "pid2hmi-panel"
            } else {
                project.name.as_str()
            };
            let pkg = PiVisionExporter
                .export_custom_symbol_package(&model, &options, symbol_seed)
                .map_err(|e| e.to_string())?;
            Ok(vec![
                ExportArtifact::text(format!("sym-{}.js", pkg.symbol_name), pkg.controller_js),
                ExportArtifact::text(
                    format!("sym-{}-template.html", pkg.symbol_name),
                    pkg.template_html,
                ),
                ExportArtifact::text(
                    format!("sym-{}-config.html", pkg.symbol_name),
                    pkg.config_html,
                ),
                ExportArtifact::text("README.txt", pkg.readme_txt),
            ])
        }
        ExportTarget::InTouchSvg => {
            let model = project_to_pid_model(project);
            let svg = InTouchSvgExporter
                .export_with_options(&model, &options)
                .map_err(|e| e.to_string())?;
            Ok(vec![ExportArtifact::text(target.default_filename(), svg)])
        }
        ExportTarget::RapidScadaScheme => {
            let model = project_to_pid_model(project);
            let pair = MimExporter
                .export_scheme_pair(&model, &options)
                .map_err(|e| e.to_string())?;
            Ok(vec![
                ExportArtifact::text("fundo.svg", pair.fundo_svg),
                ExportArtifact::text("esquema.xml", pair.esquema_xml),
            ])
        }
        ExportTarget::DexpiXml => {
            let model = project_to_pid_model(project);
            let xml =
                export_dexpi_xml(&model, &options, &project.name).map_err(|e| e.to_string())?;
            Ok(vec![ExportArtifact::text(target.default_filename(), xml)])
        }
        ExportTarget::JointJsJson => {
            let model = project_to_pid_model(project);
            let json = JointJsExporter::default()
                .export_with_options(&model, &options)
                .map_err(|e| e.to_string())?;
            Ok(vec![ExportArtifact::text(target.default_filename(), json)])
        }
        ExportTarget::ConferenceReport => {
            let mut model = project_to_pid_model(project);
            if only_accepted {
                model
                    .instruments
                    .retain(|i| i.decision == Some(Decision::Aceito));
            }
            let total = model.instruments.len();
            let mapped = model
                .instruments
                .iter()
                .filter(|i| !i.symbol.is_empty())
                .count();
            let matrix = TraceabilityMatrix::from_model_for_target(&model, "hmi");
            let report = ConferenceReport::new(total, mapped);
            let project_label = if project.name.trim().is_empty() {
                "PID2HMI"
            } else {
                project.name.as_str()
            };
            Ok(vec![
                ExportArtifact::text("traceability.csv", matrix.to_csv()),
                ExportArtifact::text(
                    "conference_report.txt",
                    report.to_summary_text(project_label, &matrix),
                ),
            ])
        }
    }
}

/// Abre o diálogo nativo adequado (arquivo único ou pasta de pacote) e executa geração + gravação em background.
pub async fn export_via_dialog(
    project: Project,
    target: ExportTarget,
    only_accepted: bool,
    include_metadata: bool,
    override_model: Option<pid_pipeline::HmiModel>,
) -> Result<Option<String>, String> {
    if target.is_folder_bundle() {
        let Some(folder) = rfd::AsyncFileDialog::new().pick_folder().await else {
            return Ok(None);
        };
        let dir: PathBuf = folder.path().to_path_buf();
        tokio::task::spawn_blocking(move || {
            let artifacts = build_artifacts_with_model(
                &project,
                target,
                only_accepted,
                include_metadata,
                override_model.as_ref(),
            )?;
            let mut written = Vec::with_capacity(artifacts.len());
            for art in artifacts {
                let dest = dir.join(&art.filename);
                std::fs::write(&dest, art.as_bytes())
                    .map_err(|e| format!("Failed writing {}: {e}", dest.display()))?;
                written.push(art.filename);
            }
            Ok(Some(format!(
                "{} ({}) -> {}",
                target.label_en(),
                written.join(", "),
                dir.display()
            )))
        })
        .await
        .map_err(|e| format!("Export worker failed: {e}"))?
    } else {
        let (filter_name, exts) = target.file_filter();
        let Some(file) = rfd::AsyncFileDialog::new()
            .set_file_name(target.default_filename())
            .add_filter(filter_name, exts)
            .save_file()
            .await
        else {
            return Ok(None);
        };
        let bytes = tokio::task::spawn_blocking(move || {
            let mut artifacts = build_artifacts_with_model(
                &project,
                target,
                only_accepted,
                include_metadata,
                override_model.as_ref(),
            )?;
            let art = artifacts
                .pop()
                .ok_or_else(|| "No export artifact generated".to_string())?;
            Ok::<Vec<u8>, String>(art.into_bytes())
        })
        .await
        .map_err(|e| format!("Export worker failed: {e}"))??;
        file.write(&bytes).await.map_err(|e| e.to_string())?;
        Ok(Some(format!(
            "{} -> {}",
            target.label_en(),
            file.file_name()
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::Instrument;

    fn sample_project() -> Project {
        Project {
            name: "FPSO Topsides".into(),
            instruments: vec![
                Instrument {
                    tag: "FT-101".into(),
                    function: "FI-101".into(),
                    unit: "m3/h".into(),
                    description: "Vazão de entrada".into(),
                    alarms: Some(pid_tags::AlarmLimits {
                        ll: Some(pid_tags::AlarmLimit::Value(5.0)),
                        l: Some(pid_tags::AlarmLimit::Value(10.0)),
                        h: Some(pid_tags::AlarmLimit::Value(90.0)),
                        hh: Some(pid_tags::AlarmLimit::Value(100.0)),
                    }),
                    assignment_source: String::new(),
                    decision: "accepted".into(),
                    layer: "INSTRUMENTS".into(),
                    handle: "10".into(),
                    x: Some(150.0),
                    y: Some(200.0),
                    pdf_sources: Vec::new(),
                },
                Instrument {
                    tag: "PT-202".into(),
                    function: String::new(),
                    unit: String::new(),
                    description: String::new(),
                    alarms: None,
                    assignment_source: String::new(),
                    decision: "pending".into(),
                    layer: "PROCESS".into(),
                    handle: "11".into(),
                    x: Some(320.0),
                    y: Some(260.0),
                    pdf_sources: Vec::new(),
                },
            ],
        }
    }

    #[test]
    fn builds_valid_artifacts_for_every_phase3_target() {
        let project = sample_project();

        // FUXA >= 1.3.6 dynamic SVG
        let fuxa = build_artifacts(&project, ExportTarget::FuxaSvg, true, true).expect("fuxa");
        assert_eq!(fuxa.len(), 1);
        assert!(fuxa[0].contents.contains("//!export-start"));
        assert!(fuxa[0].contents.contains("putValue"));
        assert!(fuxa[0].contents.contains("FT-101"));
        assert!(!fuxa[0].contents.contains("PT-202"));

        // Normalized ISA-101 HMI screen SVG
        let norm = build_artifacts(&project, ExportTarget::NormalizedHmiSvg, true, true)
            .expect("normalized hmi svg");
        assert_eq!(norm.len(), 1);
        assert!(norm[0].contents.contains("FT-101"));
        assert!(norm[0].contents.contains("m3/h"));
        assert!(norm[0].contents.contains("LL:5"));
        assert!(norm[0].contents.contains("HH:100"));

        // PI Vision static bundle <= 2 MB + tags
        let pv_static =
            build_artifacts(&project, ExportTarget::PiVisionStatic, true, true).expect("pv static");
        assert_eq!(pv_static.len(), 3);
        assert_eq!(pv_static[0].filename, "background.svg");
        assert!(pv_static[0].contents.len() <= PI_VISION_MAX_SVG_BYTES);
        assert_eq!(pv_static[1].filename, "tags.csv");
        assert!(pv_static[1].contents.contains("FT-101"));

        // PI Vision Custom Symbol package
        let pv_sym = build_artifacts(&project, ExportTarget::PiVisionCustomSymbol, true, true)
            .expect("pv custom");
        assert_eq!(pv_sym.len(), 4);
        assert!(pv_sym[0].filename.ends_with(".js"));
        assert!(pv_sym[0].contents.contains("PV.symbolCatalog.register"));

        // InTouch Industrial Graphics grouped SVG
        let intouch =
            build_artifacts(&project, ExportTarget::InTouchSvg, false, true).expect("intouch");
        assert_eq!(intouch.len(), 1);
        assert!(intouch[0].contents.contains("id=\"layer_INSTRUMENTS\""));
        assert!(intouch[0].contents.contains("id=\"sym_FT_101\""));

        // Rapid SCADA fundo.svg + esquema.xml pair
        let rs = build_artifacts(&project, ExportTarget::RapidScadaScheme, true, true)
            .expect("rapidscada");
        assert_eq!(rs.len(), 2);
        assert_eq!(rs[0].filename, "fundo.svg");
        assert_eq!(rs[1].filename, "esquema.xml");
        assert!(rs[1]
            .contents
            .contains("<BackImageName>fundo.svg</BackImageName>"));

        // DEXPI 2.0.1 clean-room XML
        let dexpi = build_artifacts(&project, ExportTarget::DexpiXml, true, true).expect("dexpi");
        assert_eq!(dexpi.len(), 1);
        assert!(dexpi[0].contents.contains("DexpiVersion=\"2.0.1\""));
        assert!(dexpi[0].contents.contains("TagName=\"FT-101\""));

        // JointJS JSON
        let jointjs =
            build_artifacts(&project, ExportTarget::JointJsJson, true, true).expect("jointjs");
        assert_eq!(jointjs.len(), 1);
        assert!(jointjs[0].contents.contains("\"cells\""));

        // Conference & Traceability report
        let report =
            build_artifacts(&project, ExportTarget::ConferenceReport, true, true).expect("report");
        assert_eq!(report.len(), 2);
        assert_eq!(report[0].filename, "traceability.csv");
        assert_eq!(report[1].filename, "conference_report.txt");
        assert!(report[1].contents.contains("100.00%"));

        // Experion PKS 4K Normalized SVG (3840x2160, 9 layers)
        let exp_svg =
            build_artifacts(&project, ExportTarget::Experion4kSvg, true, true).expect("exp svg");
        assert_eq!(exp_svg.len(), 1);
        assert!(exp_svg[0].contents.contains(r#"viewBox="0 0 3840 2160""#));
        assert!(exp_svg[0].contents.contains(r#"id="layer-header""#));

        // Experion PKS 4K + PI Vision ZIP Bundle (4 files)
        let exp_zip = build_artifacts(&project, ExportTarget::Experion4kPiVisionZip, true, true)
            .expect("exp zip");
        assert_eq!(exp_zip.len(), 1);
        assert!(exp_zip[0].filename.ends_with(".zip"));
        assert!(exp_zip[0].as_bytes().starts_with(b"PK\x03\x04"));

        // Desktop Project JSON
        let proj =
            build_artifacts(&project, ExportTarget::ProjectJson, true, true).expect("project json");
        assert_eq!(proj.len(), 1);
        assert!(proj[0].contents.contains("FPSO Topsides"));
    }

    #[test]
    fn extended_industrial_tags_round_trip_without_prefix_corruption() {
        let project = Project {
            name: "Extended Tags".into(),
            instruments: vec![
                crate::domain::Instrument {
                    tag: "10-PI-1211-05".into(),
                    function: "PI".into(),
                    unit: "barg".into(),
                    description: String::new(),
                    alarms: None,
                    assignment_source: String::new(),
                    decision: "accepted".into(),
                    layer: "INSTRUMENTS".into(),
                    handle: "H1".into(),
                    x: Some(10.0),
                    y: Some(20.0),
                    pdf_sources: Vec::new(),
                },
                crate::domain::Instrument {
                    tag: "LG/LIT-3326-17".into(),
                    function: "LI".into(),
                    unit: "%".into(),
                    description: String::new(),
                    alarms: None,
                    assignment_source: String::new(),
                    decision: "accepted".into(),
                    layer: "INSTRUMENTS".into(),
                    handle: "H2".into(),
                    x: Some(30.0),
                    y: Some(40.0),
                    pdf_sources: Vec::new(),
                },
                crate::domain::Instrument {
                    tag: "PSV-1211-04A/B".into(),
                    function: "PSV".into(),
                    unit: String::new(),
                    description: String::new(),
                    alarms: None,
                    assignment_source: String::new(),
                    decision: "accepted".into(),
                    layer: "VALVES".into(),
                    handle: "H3".into(),
                    x: Some(50.0),
                    y: Some(60.0),
                    pdf_sources: Vec::new(),
                },
            ],
        };

        let model = project_to_pid_model(&project);
        let codes: Vec<String> = model.instruments.iter().map(|i| i.full_code()).collect();
        assert_eq!(
            codes,
            vec!["10-PI-1211-05", "LG/LIT-3326-17", "PSV-1211-04A/B"]
        );

        let pi = build_artifacts(&project, ExportTarget::PiVisionStatic, true, true).expect("pi");
        assert!(pi[0].contents.contains("10-PI-1211-05"));
        assert!(!pi[0].contents.contains("1-10-PI-1211-05"));
        assert!(pi[0].contents.contains("LG/LIT-3326-17"));
        assert!(!pi[0].contents.contains("L-LG/LIT-3326-17"));
        assert!(pi[0].contents.contains("id=\"bg_LG_LIT-3326-17\""));
    }
}
