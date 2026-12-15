export type Lang = "pt" | "en";

export function tr(lang: Lang, pt: string, en: string): string {
  return lang === "pt" ? pt : en;
}

export function sourceLabel(lang: Lang, src?: string): string {
  if (!src) return "—";
  return src
    .split("+")
    .map((p) => {
      switch (p) {
        case "tag_db":
          return tr(lang, "Base de Tags", "Tag DB");
        case "registry":
          return tr(lang, "Registro HMI", "Registry");
        case "isa_heuristic":
          return "ISA-5.1";
        case "manual":
          return "Manual";
        case "demo_fixture":
          return tr(lang, "Demo P-101A", "P-101A Demo");
        case "hmi_model_json":
          return tr(lang, "Modelo JSON", "Model JSON");
        case "pdf_drawing":
          return tr(lang, "Desenho PDF", "PDF Drawing");
        case "vlm_extraction":
          return tr(lang, "Extração VLM", "VLM Extraction");
        default:
          return p;
      }
    })
    .join(" + ");
}

export function decisionLabel(lang: Lang, decision: string): string {
  switch (decision) {
    case "accepted":
      return tr(lang, "Aceito", "Accepted");
    case "rejected":
      return tr(lang, "Rejeitado", "Rejected");
    default:
      return tr(lang, "Pendente", "Pending");
  }
}

export function tagStatusLabel(lang: Lang, status: string): string {
  switch (status.toLowerCase()) {
    case "active":
      return tr(lang, "Ativo", "Active");
    case "inactive":
      return tr(lang, "Inativo", "Inactive");
    case "struck":
      return tr(lang, "Cancelado", "Struck");
    case "future":
      return tr(lang, "Futuro", "Future");
    default:
      return status;
  }
}
