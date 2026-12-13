//! Clean-room SCADA/HMI & DEXPI 2.0.1 XML Exporters (`quick-xml 0.42.0`, MIT).
//!
//! Implementa exportação estruturada em streaming XML (sem concatenação manual de strings XML)
//! para:
//! 1. **DEXPI 2.0.1 XML** (clean-room MIT, sem dependência de Proteus XML legado ou AGPL-3.0),
//!    preservando `ProcessGraph`, `SafetyClassification`, `FailMode`, `PressureSetting`,
//!    `StructuredAlarmLimits`, `AttachmentRef` e `TopologyVerification` sem fabricar certezas.
//! 2. **FUXA Dynamic SVG Widget** (MIT, alvo `FUXA >= 1.3.6` com bloco `//!export-start`,
//!    variáveis `_pn_`/`_ps_` e handlers `putValue`/`postValue`).
//! 3. **AVEVA InTouch Industrial Graphics SVG** (preserva hierarquia `<g id="...">` e adiciona
//!    agrupamentos determinísticos `IG_<TAG>` via pipeline `quick_xml::Reader` → `Writer`).
//! 4. **Rapid SCADA 6.x Scheme XML (`.sch`)** (referencia o SVG estático como fundo e declara
//!    componentes `DynamicText` / `DynamicPicture` com coordenadas exatas do `OverlayManifest`).

use crate::ir::{
    AttachmentRef, HmiModel, SafetyClassification, StructuredAlarmLimit, StructuredAlarmLimits,
};
use crate::stage5_svg::{OverlayKind, OverlayManifest};
use quick_xml::events::{BytesCData, BytesDecl, BytesEnd, BytesStart, BytesText, Event};
use quick_xml::{Reader, Writer};
use std::io::Cursor;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ScadaExportError {
    #[error("XML serialization error: {0}")]
    XmlWrite(String),
    #[error("XML parsing error: {0}")]
    XmlRead(String),
    #[error("UTF-8 encoding error: {0}")]
    Utf8(String),
}

fn map_xml_err(e: impl std::fmt::Display) -> ScadaExportError {
    ScadaExportError::XmlWrite(e.to_string())
}

fn sanitize_id(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    let trimmed = out.trim_matches('_');
    if trimmed.is_empty() {
        "ITEM".to_string()
    } else if trimmed.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        format!("T_{trimmed}")
    } else {
        trimmed.to_string()
    }
}

fn format_attachment_ref(att: &AttachmentRef) -> (&'static str, String) {
    match att {
        AttachmentRef::Unassigned => ("unassigned", String::new()),
        AttachmentRef::MainSuction => ("main_suction", String::new()),
        AttachmentRef::MainDischarge => ("main_discharge", String::new()),
        AttachmentRef::RecycleLine => ("recycle_line", String::new()),
        AttachmentRef::FlareLine => ("flare_line", String::new()),
        AttachmentRef::DrainLine { branch } => ("drain_line", format!("{branch}")),
        AttachmentRef::Equipment { tag } => ("equipment", tag.clone()),
        AttachmentRef::Valve { tag } => ("valve", tag.clone()),
        AttachmentRef::AuxZone { zone } => ("aux_zone", format!("{zone:?}").to_ascii_lowercase()),
    }
}

fn write_safety_element(
    writer: &mut Writer<Cursor<Vec<u8>>>,
    safety: &SafetyClassification,
) -> Result<(), ScadaExportError> {
    let mut elem = BytesStart::new("SafetyClassification");
    let functions: Vec<String> = safety
        .functions
        .iter()
        .map(|f| format!("{f:?}").to_ascii_lowercase())
        .collect();
    let funcs_str = if functions.is_empty() {
        "unknown".to_string()
    } else {
        functions.join(",")
    };
    let prov_str = format!("{:?}", safety.provenance).to_ascii_lowercase();
    let conf_str = format!("{:?}", safety.confirmation).to_ascii_lowercase();
    elem.push_attribute(("functions", funcs_str.as_str()));
    elem.push_attribute(("provenance", prov_str.as_str()));
    elem.push_attribute(("confirmation", conf_str.as_str()));
    elem.push_attribute((
        "confirmedSafety",
        if safety.is_confirmed_shutdown() {
            "true"
        } else {
            "false"
        },
    ));
    if let Some(note) = &safety.note {
        if !note.trim().is_empty() {
            elem.push_attribute(("note", note.trim()));
        }
    }
    writer
        .write_event(Event::Empty(elem))
        .map_err(map_xml_err)?;
    Ok(())
}

fn write_alarm_limits_element(
    writer: &mut Writer<Cursor<Vec<u8>>>,
    alarms: &StructuredAlarmLimits,
) -> Result<(), ScadaExportError> {
    let pairs: [(&str, &Option<StructuredAlarmLimit>); 4] = [
        ("LL", &alarms.ll),
        ("L", &alarms.l),
        ("H", &alarms.h),
        ("HH", &alarms.hh),
    ];
    if pairs.iter().all(|(_, v)| v.is_none()) {
        return Ok(());
    }
    let mut parent = BytesStart::new("AlarmLimits");
    if !alarms.unit.trim().is_empty() {
        parent.push_attribute(("unit", alarms.unit.trim()));
    }
    if !alarms.origin.trim().is_empty() {
        parent.push_attribute(("origin", alarms.origin.trim()));
    }
    writer
        .write_event(Event::Start(parent))
        .map_err(map_xml_err)?;
    for (level, limit) in pairs {
        if let Some(lim) = limit {
            let mut item = BytesStart::new("AlarmLimit");
            item.push_attribute(("level", level));
            match lim {
                StructuredAlarmLimit::Value(v) => {
                    let s = format!("{v}");
                    item.push_attribute(("kind", "numeric"));
                    item.push_attribute(("value", s.as_str()));
                }
                StructuredAlarmLimit::Configured => {
                    item.push_attribute(("kind", "configured_no_setpoint"));
                }
            }
            writer
                .write_event(Event::Empty(item))
                .map_err(map_xml_err)?;
        }
    }
    writer
        .write_event(Event::End(BytesEnd::new("AlarmLimits")))
        .map_err(map_xml_err)?;
    Ok(())
}

/// Serializador clean-room MIT para **DEXPI 2.0.1 XML** (publicado em 30/09/2026, sem Proteus XML).
///
/// Preserva integralmente a topologia (`process_graph` / `pipes`), equipamentos, válvulas
/// (`FailMode`, `PressureSetting`), instrumentos (`AttachmentRef`, `SafetyClassification`,
/// `StructuredAlarmLimits`) e status de verificação (`TopologyVerification`) sem inventar
/// valores ou confirmações ausentes.
pub fn export_dexpi_2_0_1_xml(model: &HmiModel) -> Result<String, ScadaExportError> {
    let mut writer = Writer::new_with_indent(Cursor::new(Vec::new()), b' ', 2);
    writer
        .write_event(Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), None)))
        .map_err(map_xml_err)?;

    let mut root = BytesStart::new("DexpiModel");
    root.push_attribute(("xmlns", "https://dexpi.org/specifications/2.0.1"));
    root.push_attribute(("schemaVersion", "2.0.1"));
    root.push_attribute(("generator", "PID2HMI"));
    root.push_attribute(("license", "MIT"));
    writer
        .write_event(Event::Start(root))
        .map_err(map_xml_err)?;

    // Metadata + TopologyVerification
    let mut meta = BytesStart::new("Metadata");
    meta.push_attribute(("title", model.metadata.title.as_str()));
    if !model.metadata.doc_number.is_empty() {
        meta.push_attribute(("docNumber", model.metadata.doc_number.as_str()));
    }
    if !model.metadata.primary_tag.is_empty() {
        meta.push_attribute(("primaryTag", model.metadata.primary_tag.as_str()));
    }
    let conf_str = format!("{:?}", model.topology_confidence).to_ascii_lowercase();
    let src_str = format!("{:?}", model.topology_verification.source).to_ascii_lowercase();
    meta.push_attribute(("topologyConfidence", conf_str.as_str()));
    meta.push_attribute(("topologySource", src_str.as_str()));
    meta.push_attribute((
        "humanReviewed",
        if model.topology_verification.human_reviewed {
            "true"
        } else {
            "false"
        },
    ));
    writer
        .write_event(Event::Empty(meta))
        .map_err(map_xml_err)?;

    writer
        .write_event(Event::Start(BytesStart::new("PlantModel")))
        .map_err(map_xml_err)?;

    // Equipment
    writer
        .write_event(Event::Start(BytesStart::new("EquipmentList")))
        .map_err(map_xml_err)?;
    for eq in &model.equipment {
        let mut elem = BytesStart::new("Equipment");
        let id = format!("EQ_{}", sanitize_id(&eq.tag));
        let kind_str = format!("{:?}", eq.kind);
        elem.push_attribute(("id", id.as_str()));
        elem.push_attribute(("tag", eq.tag.as_str()));
        elem.push_attribute(("componentClass", kind_str.as_str()));
        if !eq.label.is_empty() {
            elem.push_attribute(("label", eq.label.as_str()));
        }
        writer
            .write_event(Event::Empty(elem))
            .map_err(map_xml_err)?;
    }
    writer
        .write_event(Event::End(BytesEnd::new("EquipmentList")))
        .map_err(map_xml_err)?;

    // PipingNetwork (prioriza ProcessGraph quando disponível; caso contrário usa pipes)
    writer
        .write_event(Event::Start(BytesStart::new("PipingNetwork")))
        .map_err(map_xml_err)?;
    if let Some(graph) = &model.process_graph {
        for (idx, edge) in graph.edges.iter().enumerate() {
            let mut seg = BytesStart::new("PipingNetworkSegment");
            let id = format!("EDGE_{idx}");
            let domain = format!("{:?}", edge.domain);
            seg.push_attribute(("id", id.as_str()));
            seg.push_attribute(("domain", domain.as_str()));
            if !edge.line_number.is_empty() {
                seg.push_attribute(("lineNumber", edge.line_number.as_str()));
            }
            seg.push_attribute(("fromNode", edge.from_node.as_str()));
            seg.push_attribute(("toNode", edge.to_node.as_str()));
            seg.push_attribute((
                "isReturnPath",
                if edge.is_return_path { "true" } else { "false" },
            ));
            writer.write_event(Event::Empty(seg)).map_err(map_xml_err)?;
        }
    } else {
        for (idx, pipe) in model.pipes.iter().enumerate() {
            let mut seg = BytesStart::new("PipingNetworkSegment");
            let id = format!("PIPE_{idx}");
            let cls = format!("{:?}", pipe.class);
            seg.push_attribute(("id", id.as_str()));
            seg.push_attribute(("pipeClass", cls.as_str()));
            if !pipe.line_number.is_empty() {
                seg.push_attribute(("lineNumber", pipe.line_number.as_str()));
            }
            seg.push_attribute(("fromNode", pipe.from.as_str()));
            seg.push_attribute(("toNode", pipe.to.as_str()));
            writer.write_event(Event::Empty(seg)).map_err(map_xml_err)?;
        }
    }
    writer
        .write_event(Event::End(BytesEnd::new("PipingNetwork")))
        .map_err(map_xml_err)?;

    // Valves
    writer
        .write_event(Event::Start(BytesStart::new("ActuatedValves")))
        .map_err(map_xml_err)?;
    for valve in &model.valves {
        let mut elem = BytesStart::new("ProcessValve");
        let id = format!("VLV_{}", sanitize_id(&valve.tag));
        let kind_str = format!("{:?}", valve.kind);
        let fail_str = format!("{:?}", valve.kind.resolved_fail_mode()).to_ascii_lowercase();
        elem.push_attribute(("id", id.as_str()));
        elem.push_attribute(("tag", valve.tag.as_str()));
        elem.push_attribute(("componentClass", kind_str.as_str()));
        elem.push_attribute(("failMode", fail_str.as_str()));
        if let Some(normal) = &valve.normal_state {
            if !normal.trim().is_empty() {
                elem.push_attribute(("normalPosition", normal.trim()));
            }
        }
        if let Some(ps) = valve.kind.psv_resolved_setting() {
            if let Some(val) = ps.value {
                let s = format!("{val}");
                elem.push_attribute(("psvSetpoint", s.as_str()));
            }
            if !ps.unit.trim().is_empty() {
                elem.push_attribute(("psvUnit", ps.unit.trim()));
            }
            if let Some(raw) = &ps.legacy_raw {
                if !raw.trim().is_empty() {
                    elem.push_attribute(("psvRawLegacy", raw.trim()));
                }
            }
        }
        if let Some(bs) = valve.kind.rupture_disc_resolved_setting() {
            if let Some(val) = bs.value {
                let s = format!("{val}");
                elem.push_attribute(("burstPressure", s.as_str()));
            }
            if !bs.unit.trim().is_empty() {
                elem.push_attribute(("burstUnit", bs.unit.trim()));
            }
        }
        writer
            .write_event(Event::Start(elem))
            .map_err(map_xml_err)?;
        write_safety_element(&mut writer, &valve.effective_safety())?;
        writer
            .write_event(Event::End(BytesEnd::new("ProcessValve")))
            .map_err(map_xml_err)?;
    }
    writer
        .write_event(Event::End(BytesEnd::new("ActuatedValves")))
        .map_err(map_xml_err)?;

    // Instrumentation
    writer
        .write_event(Event::Start(BytesStart::new("Instrumentation")))
        .map_err(map_xml_err)?;
    for inst in &model.instruments {
        let mut elem = BytesStart::new("ProcessInstrumentationFunction");
        let id = format!("INST_{}", sanitize_id(&inst.tag));
        let (att_kind, att_target) = format_attachment_ref(&inst.attached_to);
        elem.push_attribute(("id", id.as_str()));
        elem.push_attribute(("tag", inst.tag.as_str()));
        if !inst.unit.trim().is_empty() {
            elem.push_attribute(("unit", inst.unit.trim()));
        }
        if let Some(note) = &inst.detail_note {
            if !note.trim().is_empty() {
                elem.push_attribute(("detailNote", note.trim()));
            }
        }
        elem.push_attribute(("attachmentKind", att_kind));
        if !att_target.is_empty() {
            elem.push_attribute(("attachmentTarget", att_target.as_str()));
        }
        writer
            .write_event(Event::Start(elem))
            .map_err(map_xml_err)?;
        write_safety_element(&mut writer, &inst.effective_safety())?;
        if let Some(limits) = &inst.alarm_limits {
            write_alarm_limits_element(&mut writer, limits)?;
        }
        writer
            .write_event(Event::End(BytesEnd::new("ProcessInstrumentationFunction")))
            .map_err(map_xml_err)?;
    }
    writer
        .write_event(Event::End(BytesEnd::new("Instrumentation")))
        .map_err(map_xml_err)?;

    // Control signals
    writer
        .write_event(Event::Start(BytesStart::new("ControlSignals")))
        .map_err(map_xml_err)?;
    for sig in &model.control_signals {
        let mut elem = BytesStart::new("SignalConnection");
        elem.push_attribute(("fromTag", sig.from_tag.as_str()));
        elem.push_attribute(("toTag", sig.to_tag.as_str()));
        if !sig.label.trim().is_empty() {
            elem.push_attribute(("label", sig.label.trim()));
        }
        writer
            .write_event(Event::Empty(elem))
            .map_err(map_xml_err)?;
    }
    writer
        .write_event(Event::End(BytesEnd::new("ControlSignals")))
        .map_err(map_xml_err)?;

    writer
        .write_event(Event::End(BytesEnd::new("PlantModel")))
        .map_err(map_xml_err)?;
    writer
        .write_event(Event::End(BytesEnd::new("DexpiModel")))
        .map_err(map_xml_err)?;

    String::from_utf8(writer.into_inner().into_inner())
        .map_err(|e| ScadaExportError::Utf8(e.to_string()))
}

/// Gera um widget SVG dinâmico compatível com **FUXA** (`>= 1.3.6`, licença MIT) via `quick-xml`,
/// incluindo o bloco `//!export-start` / `//!export-end`, variáveis `_pn_` (PV numérico) e
/// `_ps_` (status/posição de válvula ou pacote) e handlers `putValue` / `postValue`, preservando
/// slots vazios `#F2F4F6` sem cores ativas de alarme embutidas.
pub fn export_fuxa_svg_widget(
    model: &HmiModel,
    manifest: &OverlayManifest,
) -> Result<String, ScadaExportError> {
    let mut writer = Writer::new_with_indent(Cursor::new(Vec::new()), b' ', 2);
    writer
        .write_event(Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), None)))
        .map_err(map_xml_err)?;

    let mut svg = BytesStart::new("svg");
    svg.push_attribute(("xmlns", "http://www.w3.org/2000/svg"));
    svg.push_attribute(("viewBox", "0 0 3840 2160"));
    svg.push_attribute(("width", "3840"));
    svg.push_attribute(("height", "2160"));
    svg.push_attribute(("data-scada-target", "FUXA"));
    svg.push_attribute(("data-title", model.metadata.title.as_str()));
    writer.write_event(Event::Start(svg)).map_err(map_xml_err)?;

    // ASM Silver background
    let mut bg = BytesStart::new("rect");
    bg.push_attribute(("id", "fuxa-bg"));
    bg.push_attribute(("x", "0"));
    bg.push_attribute(("y", "0"));
    bg.push_attribute(("width", "3840"));
    bg.push_attribute(("height", "2160"));
    bg.push_attribute(("fill", crate::design_constants::ASM_SILVER_HEX));
    writer.write_event(Event::Empty(bg)).map_err(map_xml_err)?;

    // Dynamic slots group
    let mut slots_g = BytesStart::new("g");
    slots_g.push_attribute(("id", "fuxa-dynamic-slots"));
    writer
        .write_event(Event::Start(slots_g))
        .map_err(map_xml_err)?;

    let mut export_vars = Vec::new();
    let mut bindings = Vec::new();

    for (idx, ov) in manifest.overlays.iter().enumerate() {
        let sid = format!("{}_{}", sanitize_id(&ov.tag), idx);
        let var_name = match ov.kind {
            OverlayKind::InstrumentValue => format!("_pn_{sid}"),
            OverlayKind::ValveStatusChip
            | OverlayKind::ValvePositionChip
            | OverlayKind::PackageStatusChip => format!("_ps_{sid}"),
        };
        export_vars.push(format!("let {var_name} = '';"));
        let txt_id = format!("val_{sid}");
        bindings.push(format!(
            "  if (id === '{var_name}') {{ var el = document.getElementById('{txt_id}'); if (el) el.textContent = String(value); }}"
        ));

        let mut g = BytesStart::new("g");
        let gid = format!("slot_{sid}");
        g.push_attribute(("id", gid.as_str()));
        g.push_attribute(("data-tag", ov.tag.as_str()));
        writer.write_event(Event::Start(g)).map_err(map_xml_err)?;

        let mut rect = BytesStart::new("rect");
        let x_s = format!("{:.1}", ov.x);
        let y_s = format!("{:.1}", ov.y);
        let w_s = format!("{:.1}", ov.width);
        let h_s = format!("{:.1}", ov.height);
        rect.push_attribute(("x", x_s.as_str()));
        rect.push_attribute(("y", y_s.as_str()));
        rect.push_attribute(("width", w_s.as_str()));
        rect.push_attribute(("height", h_s.as_str()));
        rect.push_attribute(("fill", crate::design_constants::EMPTY_SLOT_FILL_HEX));
        rect.push_attribute(("stroke", "#46505A"));
        rect.push_attribute(("stroke-width", "2"));
        writer
            .write_event(Event::Empty(rect))
            .map_err(map_xml_err)?;

        let mut txt = BytesStart::new("text");
        let tx = format!("{:.1}", ov.x + ov.width * 0.5);
        let ty = format!("{:.1}", ov.y + ov.height * 0.65);
        txt.push_attribute(("id", txt_id.as_str()));
        txt.push_attribute(("x", tx.as_str()));
        txt.push_attribute(("y", ty.as_str()));
        txt.push_attribute(("text-anchor", "middle"));
        txt.push_attribute(("font-family", crate::design_constants::FONT_STACK));
        txt.push_attribute(("font-size", "18"));
        txt.push_attribute(("fill", "#1F2933"));
        writer.write_event(Event::Start(txt)).map_err(map_xml_err)?;
        writer
            .write_event(Event::Text(BytesText::new("")))
            .map_err(map_xml_err)?;
        writer
            .write_event(Event::End(BytesEnd::new("text")))
            .map_err(map_xml_err)?;

        writer
            .write_event(Event::End(BytesEnd::new("g")))
            .map_err(map_xml_err)?;
    }

    writer
        .write_event(Event::End(BytesEnd::new("g")))
        .map_err(map_xml_err)?;

    // FUXA widget script block (`//!export-start` / `putValue` / `postValue`)
    let script_body = format!(
        "\n//!export-start\n{}\n//!export-end\nfunction putValue(id, value) {{\n{}\n}}\nfunction postValue(id, value) {{\n  putValue(id, value);\n}}\n",
        export_vars.join("\n"),
        bindings.join("\n"),
    );
    let mut script = BytesStart::new("script");
    script.push_attribute(("type", "text/javascript"));
    writer
        .write_event(Event::Start(script))
        .map_err(map_xml_err)?;
    writer
        .write_event(Event::CData(BytesCData::new(&script_body)))
        .map_err(map_xml_err)?;
    writer
        .write_event(Event::End(BytesEnd::new("script")))
        .map_err(map_xml_err)?;

    writer
        .write_event(Event::End(BytesEnd::new("svg")))
        .map_err(map_xml_err)?;

    String::from_utf8(writer.into_inner().into_inner())
        .map_err(|e| ScadaExportError::Utf8(e.to_string()))
}

/// Gera SVG agrupado para **AVEVA InTouch Industrial Graphics** usando `quick-xml`
/// (`Reader` → `Writer`), preservando todas as camadas originais do SVG Experion 4K e anexando
/// grupos nomeados `IG_<TAG>` para mapeamento direto ao importar no Industrial Graphics Editor.
pub fn export_intouch_grouped_svg(
    model: &HmiModel,
    manifest: &OverlayManifest,
    base_experion_svg: &str,
) -> Result<String, ScadaExportError> {
    let mut reader = Reader::from_str(base_experion_svg);
    let mut writer = Writer::new(Cursor::new(Vec::new()));
    let mut injected = false;

    loop {
        match reader.read_event() {
            Ok(Event::End(ref e)) if e.name().as_ref() == "svg" && !injected => {
                let mut ig_group = BytesStart::new("g");
                ig_group.push_attribute(("id", "intouch-industrial-graphics-bindings"));
                ig_group.push_attribute(("data-target", "AVEVA-InTouch-Industrial-Graphics"));
                ig_group.push_attribute(("data-title", model.metadata.title.as_str()));
                writer
                    .write_event(Event::Start(ig_group))
                    .map_err(map_xml_err)?;

                for (idx, ov) in manifest.overlays.iter().enumerate() {
                    let mut item = BytesStart::new("g");
                    let gid = format!("IG_{}_{}", sanitize_id(&ov.tag), idx);
                    let kind_str = match ov.kind {
                        OverlayKind::InstrumentValue => "AnalogPV",
                        OverlayKind::ValveStatusChip => "ValveStatus",
                        OverlayKind::ValvePositionChip => "ValvePosition",
                        OverlayKind::PackageStatusChip => "PackageStatus",
                    };
                    item.push_attribute(("id", gid.as_str()));
                    item.push_attribute(("data-tag", ov.tag.as_str()));
                    item.push_attribute(("data-ig-type", kind_str));
                    if !ov.unit.is_empty() {
                        item.push_attribute(("data-unit", ov.unit.as_str()));
                    }
                    writer
                        .write_event(Event::Start(item))
                        .map_err(map_xml_err)?;

                    let mut anchor = BytesStart::new("rect");
                    let x_s = format!("{:.1}", ov.x);
                    let y_s = format!("{:.1}", ov.y);
                    let w_s = format!("{:.1}", ov.width);
                    let h_s = format!("{:.1}", ov.height);
                    anchor.push_attribute(("x", x_s.as_str()));
                    anchor.push_attribute(("y", y_s.as_str()));
                    anchor.push_attribute(("width", w_s.as_str()));
                    anchor.push_attribute(("height", h_s.as_str()));
                    anchor.push_attribute(("fill", "none"));
                    anchor.push_attribute(("stroke", "none"));
                    writer
                        .write_event(Event::Empty(anchor))
                        .map_err(map_xml_err)?;

                    writer
                        .write_event(Event::End(BytesEnd::new("g")))
                        .map_err(map_xml_err)?;
                }

                writer
                    .write_event(Event::End(BytesEnd::new("g")))
                    .map_err(map_xml_err)?;
                injected = true;
                writer
                    .write_event(Event::End(e.to_owned()))
                    .map_err(map_xml_err)?;
            }
            Ok(Event::Eof) => break,
            Ok(ev) => writer.write_event(ev).map_err(map_xml_err)?,
            Err(e) => return Err(ScadaExportError::XmlRead(e.to_string())),
        }
    }

    String::from_utf8(writer.into_inner().into_inner())
        .map_err(|e| ScadaExportError::Utf8(e.to_string()))
}

/// Gera arquivo de esquema **Rapid SCADA 6.x (`.sch`)** em XML via `quick-xml`, referenciando
/// o SVG estático de fundo e listando componentes `DynamicText` (`InstrumentValue`) e
/// `DynamicPicture` (`ValveStatusChip`/`ValvePositionChip`/`PackageStatusChip`) com coordenadas
/// exatas para vinculação de canais no Scheme Editor.
pub fn export_rapid_scada_scheme_xml(
    model: &HmiModel,
    manifest: &OverlayManifest,
    background_svg_filename: &str,
) -> Result<String, ScadaExportError> {
    let mut writer = Writer::new_with_indent(Cursor::new(Vec::new()), b' ', 2);
    writer
        .write_event(Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), None)))
        .map_err(map_xml_err)?;

    let mut root = BytesStart::new("SchemeView");
    root.push_attribute(("xmlns", "https://rapidscada.org/scheme/6"));
    root.push_attribute(("version", "6.x"));
    writer
        .write_event(Event::Start(root))
        .map_err(map_xml_err)?;

    // Scheme header
    let mut scheme = BytesStart::new("Scheme");
    scheme.push_attribute(("Title", model.metadata.title.as_str()));
    scheme.push_attribute(("Width", "3840"));
    scheme.push_attribute(("Height", "2160"));
    scheme.push_attribute(("BackColor", "#C0C0C0"));
    scheme.push_attribute(("BackgroundImage", background_svg_filename));
    writer
        .write_event(Event::Empty(scheme))
        .map_err(map_xml_err)?;

    // Components
    writer
        .write_event(Event::Start(BytesStart::new("Components")))
        .map_err(map_xml_err)?;
    for (idx, ov) in manifest.overlays.iter().enumerate() {
        let elem_name = match ov.kind {
            OverlayKind::InstrumentValue => "DynamicText",
            OverlayKind::ValveStatusChip
            | OverlayKind::ValvePositionChip
            | OverlayKind::PackageStatusChip => "DynamicPicture",
        };
        let mut comp = BytesStart::new(elem_name);
        let cid = format!("{}", idx + 1);
        let x_s = format!("{}", ov.x.round() as i32);
        let y_s = format!("{}", ov.y.round() as i32);
        let w_s = format!("{}", ov.width.round() as i32);
        let h_s = format!("{}", ov.height.round() as i32);
        comp.push_attribute(("ID", cid.as_str()));
        comp.push_attribute(("Name", ov.tag.as_str()));
        comp.push_attribute(("X", x_s.as_str()));
        comp.push_attribute(("Y", y_s.as_str()));
        comp.push_attribute(("Width", w_s.as_str()));
        comp.push_attribute(("Height", h_s.as_str()));
        comp.push_attribute(("InCnlNum", "0"));
        if !ov.unit.is_empty() {
            comp.push_attribute(("Unit", ov.unit.as_str()));
        }
        writer
            .write_event(Event::Empty(comp))
            .map_err(map_xml_err)?;
    }
    writer
        .write_event(Event::End(BytesEnd::new("Components")))
        .map_err(map_xml_err)?;

    writer
        .write_event(Event::End(BytesEnd::new("SchemeView")))
        .map_err(map_xml_err)?;

    String::from_utf8(writer.into_inner().into_inner())
        .map_err(|e| ScadaExportError::Utf8(e.to_string()))
}
