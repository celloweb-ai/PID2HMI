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
