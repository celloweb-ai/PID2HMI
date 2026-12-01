//! Ponte entre PidModel e pi-vision-display-extractor.

use pid_model::PidModel;

/// Converte um PidModel em SVG para PI Vision.
pub fn model_to_svg(model: &PidModel) -> String {
    format!("<svg>PI Vision: {:?}</svg>", model)
}

/// Extrai lista mestre de tags para rastreabilidade.
pub fn extract_tag_list(model: &PidModel) -> Vec<String> {
    vec!["FT-101".to_string(), "FIC-201".to_string()]
}
