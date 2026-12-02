//! Serializador clean-room DEXPI 2.0.1 XML baseado em `quick-xml 0.42.0` (MIT).

use anyhow::{ensure, Context, Result};
use hmi_core::{ExportOptions, Exporter};
use pid_model::{Instrument, PidModel};
use quick_xml::events::{BytesDecl, BytesEnd, BytesStart, Event};
use quick_xml::Writer;
use std::io::Cursor;

/// Versão alvo da especificação DEXPI suportada pelo serializador.
pub const DEXPI_SPEC_VERSION: &str = "2.0.1";
const PROTEUS_SCHEMA_VERSION: &str = "4.1.1";
const ORIGINATING_SYSTEM: &str = "P&Id2HMI";

pub struct DexpiExporter {
    pub project_name: String,
}

impl Default for DexpiExporter {
    fn default() -> Self {
        Self {
            project_name: "P&Id2HMI Diagram".to_string(),
        }
    }
}

impl DexpiExporter {
    pub fn with_project_name(project_name: impl Into<String>) -> Self {
        let name = project_name.into();
        if name.trim().is_empty() {
            Self::default()
        } else {
            Self { project_name: name }
        }
    }
}

fn sanitize_xml_id(raw: &str, idx: usize) -> String {
    let mut out = String::with_capacity(raw.len() + 8);
    out.push_str(&format!("PIF_{idx}_"));
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    out
}

fn compute_extent(instruments: &[&Instrument]) -> Result<(f64, f64, f64, f64)> {
    if instruments.is_empty() {
        return Ok((0.0, 0.0, 0.0, 0.0));
    }
    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;

    for inst in instruments {
        ensure!(
            inst.x.is_finite() && inst.y.is_finite() && inst.confidence.is_finite(),
            "DEXPI 2.0.1: non-finite coordinates or confidence for {}",
            inst.full_code()
        );
        min_x = min_x.min(inst.x);
        max_x = max_x.max(inst.x);
        min_y = min_y.min(inst.y);
        max_y = max_y.max(inst.y);
    }
    Ok((min_x, min_y, max_x, max_y))
}

fn write_empty_tag(
    writer: &mut Writer<Cursor<Vec<u8>>>,
    name: &str,
    attrs: &[(&str, &str)],
) -> Result<()> {
    let mut tag = BytesStart::new(name);
    for &(k, v) in attrs {
        tag.push_attribute((k, v));
    }
    writer
        .write_event(Event::Empty(tag))
        .with_context(|| format!("failed to write XML element <{name} />"))
}

fn write_extent(
    writer: &mut Writer<Cursor<Vec<u8>>>,
    min_x: f64,
    min_y: f64,
    max_x: f64,
    max_y: f64,
) -> Result<()> {
    writer.write_event(Event::Start(BytesStart::new("Extent")))?;
    let min_xs = format!("{min_x:.3}");
    let min_ys = format!("{min_y:.3}");
    let max_xs = format!("{max_x:.3}");
    let max_ys = format!("{max_y:.3}");
    write_empty_tag(
        writer,
        "Min",
        &[("X", &min_xs), ("Y", &min_ys), ("Z", "0.000")],
    )?;
    write_empty_tag(
        writer,
        "Max",
        &[("X", &max_xs), ("Y", &max_ys), ("Z", "0.000")],
    )?;
    writer.write_event(Event::End(BytesEnd::new("Extent")))?;
    Ok(())
}

/// Serializa um `PidModel` para XML DEXPI 2.0.1 clean-room usando `quick-xml 0.42.0`.
pub fn export_dexpi_xml(
    model: &PidModel,
    options: &ExportOptions,
    project_name: &str,
) -> Result<String> {
    let exporter = DexpiExporter::with_project_name(project_name);
    let instruments = exporter.filtered_instruments(model, options);
    let (min_x, min_y, max_x, max_y) = compute_extent(&instruments)?;

    let mut writer = Writer::new_with_indent(Cursor::new(Vec::with_capacity(4096)), b' ', 2);
    writer.write_event(Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), None)))?;

    let mut root = BytesStart::new("PlantModel");
    root.push_attribute(("xmlns:xsi", "http://www.w3.org/2001/XMLSchema-instance"));
    root.push_attribute(("DexpiVersion", DEXPI_SPEC_VERSION));
    root.push_attribute(("SchemaVersion", PROTEUS_SCHEMA_VERSION));
    root.push_attribute(("OriginatingSystem", ORIGINATING_SYSTEM));
    writer.write_event(Event::Start(root))?;

    // PlantInformation
    let mut plant_info = BytesStart::new("PlantInformation");
    plant_info.push_attribute(("SchemaVersion", PROTEUS_SCHEMA_VERSION));
    plant_info.push_attribute(("OriginatingSystem", ORIGINATING_SYSTEM));
    plant_info.push_attribute(("Application", ORIGINATING_SYSTEM));
    plant_info.push_attribute(("ApplicationVersion", model.version.as_str()));
    plant_info.push_attribute(("Discipline", "Process"));
    plant_info.push_attribute(("UnitsOfMeasure", "Metre"));
    writer.write_event(Event::Start(plant_info))?;
    write_empty_tag(&mut writer, "UnitsOfMeasure", &[("Distance", "Millimetre")])?;
    writer.write_event(Event::End(BytesEnd::new("PlantInformation")))?;

    // Global Extent
    write_extent(&mut writer, min_x, min_y, max_x, max_y)?;

    // Drawing header
    let mut drawing = BytesStart::new("Drawing");
    drawing.push_attribute(("Name", exporter.project_name.as_str()));
    drawing.push_attribute(("Type", "PID"));
    writer.write_event(Event::Start(drawing))?;
    write_extent(&mut writer, min_x, min_y, max_x, max_y)?;
    writer.write_event(Event::End(BytesEnd::new("Drawing")))?;

    // ProcessInstrumentationFunctions (DEXPI 2.0.1 instrumentation entities)
    writer.write_event(Event::Start(BytesStart::new(
        "ProcessInstrumentationFunctions",
    )))?;
    for (idx, inst) in instruments.iter().enumerate() {
        let tag_code = inst.full_code();
        let xml_id = sanitize_xml_id(&tag_code, idx + 1);

        let mut pif = BytesStart::new("ProcessInstrumentationFunction");
        pif.push_attribute(("ID", xml_id.as_str()));
        pif.push_attribute(("ComponentClass", "ProcessInstrumentationFunction"));
        pif.push_attribute((
            "ComponentClassURI",
            "http://sandbox.dexpi.org/rdl/ProcessInstrumentationFunction",
        ));
        pif.push_attribute(("TagName", tag_code.as_str()));
        writer.write_event(Event::Start(pif))?;

        // Position
        writer.write_event(Event::Start(BytesStart::new("Position")))?;
        let xs = format!("{:.3}", inst.x);
        let ys = format!("{:.3}", inst.y);
        write_empty_tag(
            &mut writer,
            "Location",
            &[("X", &xs), ("Y", &ys), ("Z", "0.000")],
        )?;
        write_empty_tag(&mut writer, "Axis", &[("X", "0"), ("Y", "0"), ("Z", "1")])?;
        write_empty_tag(
            &mut writer,
            "Reference",
            &[("X", "1"), ("Y", "0"), ("Z", "0")],
        )?;
        writer.write_event(Event::End(BytesEnd::new("Position")))?;

        // GenericAttributes (DEXPI attribute set)
        let decision_str = inst
            .decision
            .map(|d| format!("{d:?}"))
            .unwrap_or_else(|| "Pendente".to_string());
        let confidence_str = format!("{:.3}", inst.confidence);
        let mut attrs: Vec<(&str, &str, &str)> = vec![
            ("TagNameAssignmentClass", tag_code.as_str(), "string"),
            (
                "MeasuredVariable",
                inst.tag.measured_variable.as_str(),
                "string",
            ),
            ("FunctionModifier", inst.tag.modifier.as_str(), "string"),
            ("LoopIdentifier", inst.tag.suffix.as_str(), "string"),
            ("Layer", inst.layer.as_str(), "string"),
            ("ReviewDecision", decision_str.as_str(), "string"),
        ];
        if options.include_metadata || !inst.symbol.is_empty() {
            attrs.push(("SymbolId", inst.symbol.as_str(), "string"));
            attrs.push(("Confidence", confidence_str.as_str(), "double"));
            attrs.push(("Origin", inst.origin.as_str(), "string"));
        }

        let attr_count = attrs.len().to_string();
        let mut ga_set = BytesStart::new("GenericAttributes");
        ga_set.push_attribute(("Number", attr_count.as_str()));
        ga_set.push_attribute(("Set", "DexpiAttributes"));
        writer.write_event(Event::Start(ga_set))?;
        for (name, value, format) in attrs {
            write_empty_tag(
                &mut writer,
                "GenericAttribute",
                &[("Name", name), ("Value", value), ("Format", format)],
            )?;
        }
        writer.write_event(Event::End(BytesEnd::new("GenericAttributes")))?;

        writer.write_event(Event::End(BytesEnd::new("ProcessInstrumentationFunction")))?;
    }
    writer.write_event(Event::End(BytesEnd::new("ProcessInstrumentationFunctions")))?;

    writer.write_event(Event::End(BytesEnd::new("PlantModel")))?;

    let bytes = writer.into_inner().into_inner();
    let mut xml = String::from_utf8(bytes).context("DEXPI 2.0.1 output is not valid UTF-8")?;
    xml.push('\n');
    Ok(xml)
}

impl Exporter for DexpiExporter {
    fn export(&self, model: &PidModel) -> Result<String> {
        self.export_with_options(model, &ExportOptions::default())
    }

    fn export_with_options(&self, model: &PidModel, options: &ExportOptions) -> Result<String> {
        export_dexpi_xml(model, options, &self.project_name)
    }

    fn target_name(&self) -> &str {
        "dexpi"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pid_isa::parse_tag;
    use pid_model::Decision;
    use quick_xml::Reader;

    fn sample_model() -> PidModel {
        let mut model = PidModel::new();
        model
            .add_instrument(Instrument {
                tag: parse_tag("FT-101").expect("tag"),
                x: 150.5,
                y: 220.25,
                layer: "INSTRUMENTS".into(),
                symbol: "S26".into(),
                confidence: 0.95,
                origin: "dxf:1A".into(),
                decision: Some(Decision::Aceito),
            })
            .expect("i1");
        model
            .add_instrument(Instrument {
                tag: parse_tag("PT-202").expect("tag"),
                x: 420.0,
                y: 310.0,
                layer: "PROCESS".into(),
                symbol: "S27".into(),
                confidence: 0.6,
                origin: "pdf:p1".into(),
                decision: Some(Decision::Rejeitado),
            })
            .expect("i2");
        model
    }

    #[test]
    fn serializes_valid_dexpi_201_xml_and_round_trips_via_quick_xml_reader() {
        let xml = export_dexpi_xml(
            &sample_model(),
            &ExportOptions {
                only_accepted: true,
                include_metadata: true,
                ..Default::default()
            },
            "FPSO & Topsides",
        )
        .expect("dexpi xml");

        assert!(xml.contains("DexpiVersion=\"2.0.1\""));
        assert!(xml.contains("OriginatingSystem=\"P&amp;Id2HMI\""));
        assert!(xml.contains("Name=\"FPSO &amp; Topsides\""));
        assert!(xml.contains("TagName=\"FT-101\""));
        assert!(!xml.contains("PT-202"));

        // Valida bem-formação XML lendo todos os eventos com quick_xml::Reader
        let mut reader = Reader::from_str(&xml);
        let mut pif_count = 0usize;
        let mut buf = Vec::new();
        loop {
            match reader.read_event_into(&mut buf).expect("XML bem formado") {
                Event::Start(ref e) if e.name().as_ref() == "ProcessInstrumentationFunction" => {
                    pif_count += 1;
                }
                Event::Eof => break,
                _ => {}
            }
            buf.clear();
        }
        assert_eq!(pif_count, 1);
    }

    #[test]
    fn rejects_non_finite_coordinates() {
        let mut model = sample_model();
        model.instruments[0].y = f64::INFINITY;
        assert!(DexpiExporter::default().export(&model).is_err());
    }
}
