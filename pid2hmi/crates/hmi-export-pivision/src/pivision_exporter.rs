//! SVG profile for PI Vision; not a native display or a live data binding.

use anyhow::{ensure, Result};
use hmi_core::{ExportOptions, Exporter};
use pid_model::PidModel;

pub struct PiVisionExporter;

fn escape_attribute(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

impl Exporter for PiVisionExporter {
    fn export(&self, model: &PidModel) -> Result<String> {
        self.export_with_options(model, &ExportOptions::default())
    }

    fn export_with_options(&self, model: &PidModel, options: &ExportOptions) -> Result<String> {
        let mut svg = String::from("<svg xmlns=\"http://www.w3.org/2000/svg\">");
        for inst in self.filtered_instruments(model, options) {
            ensure!(
                inst.x.is_finite() && inst.y.is_finite() && inst.confidence.is_finite(),
                "PI Vision: non-finite coordinates or confidence for {}",
                inst.full_code()
            );
            svg.push_str(&format!(
                "<circle data-tag=\"{}\" data-confidence=\"{:.2}\" cx=\"{}\" cy=\"{}\" r=\"20\" />",
                escape_attribute(&inst.full_code()),
                inst.confidence,
                inst.x,
                inst.y
            ));
        }
        svg.push_str("</svg>");
        Ok(svg)
    }

    fn target_name(&self) -> &str {
        "pivision"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pid_model::{Decision, Instrument};

    fn model() -> PidModel {
        let mut inst = Instrument::default();
        inst.tag.measured_variable = "F".into();
        inst.tag.modifier = "T".into();
        inst.tag.suffix = "101".into();
        inst.tag.raw = "FT 101".into();
        inst.x = 10.0;
        inst.y = 20.0;
        inst.decision = Some(Decision::Aceito);
        let mut model = PidModel::new();
        model.add_instrument(inst).unwrap();
        model
    }

    #[test]
    fn empty_svg_has_valid_root() {
        assert_eq!(
            PiVisionExporter.export(&PidModel::new()).unwrap(),
            "<svg xmlns=\"http://www.w3.org/2000/svg\"></svg>"
        );
    }

    #[test]
    fn exports_canonical_tag_and_coordinates() {
        let svg = PiVisionExporter.export(&model()).unwrap();
        assert!(svg.contains("data-tag=\"FT-101\""));
        assert!(svg.contains("cx=\"10\" cy=\"20\""));
        assert!(!svg.contains("FT 101"));
    }

    #[test]
    fn escapes_xml_attributes() {
        assert_eq!(escape_attribute("<&\"'>"), "&lt;&amp;&quot;&apos;&gt;");
    }

    #[test]
    fn rejects_non_finite_numbers() {
        let mut model = model();
        model.instruments[0].x = f64::NAN;
        assert!(PiVisionExporter.export(&model).is_err());
        model.instruments[0].x = 0.0;
        model.instruments[0].confidence = f64::INFINITY;
        assert!(PiVisionExporter.export(&model).is_err());
    }

    #[test]
    fn applies_review_filters() {
        let mut model = model();
        let accepted = ExportOptions {
            only_accepted: true,
            ..Default::default()
        };
        assert!(PiVisionExporter
            .export_with_options(&model, &accepted)
            .unwrap()
            .contains("<circle"));
        model.instruments[0].decision = Some(Decision::Pendente);
        assert!(!PiVisionExporter
            .export_with_options(&model, &accepted)
            .unwrap()
            .contains("<circle"));
        model.instruments[0].decision = Some(Decision::Rejeitado);
        let skip = ExportOptions {
            skip_rejected: true,
            ..Default::default()
        };
        assert!(!PiVisionExporter
            .export_with_options(&model, &skip)
            .unwrap()
            .contains("<circle"));
    }
}
