import { BookOpen, HelpCircle, ShieldCheck, X } from "lucide-react";
import type { CreditDto } from "../types";
import { tr, type Lang } from "../i18n";

interface HelpModalProps {
  open: boolean;
  onClose: () => void;
  lang: Lang;
}

export function HelpModal({ open, onClose, lang }: HelpModalProps) {
  if (!open) return null;

  const guideSteps = [
    {
      num: "1",
      color: "var(--hmi-teal-btn)",
      title: tr(lang, "Importar P&ID ou Planilha", "Import P&ID or Spreadsheet"),
      body: tr(
        lang,
        "Arraste ou selecione um arquivo PDF, DXF, DWG, imagem escaneada (PNG/JPG/TIFF) ou planilha de tags Excel (.xlsx). O motor Rust extrai e classifica automaticamente os tags ISA-5.1.",
        "Drag or choose a PDF, DXF, DWG, scanned image (PNG/JPG/TIFF), or Excel tag sheet (.xlsx). The Rust engine automatically extracts and classifies ISA-5.1 tags."
      ),
    },
    {
      num: "2",
      color: "var(--hmi-indigo-btn)",
      title: tr(lang, "Revisar tags, segurança e vínculos", "Review tags, safety & attachments"),
      body: tr(
        lang,
        "Ajuste funções HMI, unidades canônicas (bar ≠ bara ≠ barg; mm/s ≠ mm/s pk), classificação de segurança (PSD/ESD nunca é confirmada automaticamente por HH/LL ou prefixo) e associação hidráulica dos instrumentos.",
        "Adjust HMI functions, canonical units (bar ≠ bara ≠ barg; mm/s ≠ mm/s pk), safety classification (PSD/ESD is never auto-confirmed from HH/LL or tag prefix), and hydraulic instrument attachments."
      ),
    },
    {
      num: "3",
      color: "var(--hmi-violet-btn)",
      title: tr(lang, "Prévia, Topologia e QA Gate", "Preview, Topology & QA Gate"),
      body: tr(
        lang,
        "Inspecione os tags sobre o P&ID original e alterne para Experion 4K (PI Vision) para revisar o QA Gate bloqueante, colisões e confirmar explicitamente a topologia antes da exportação.",
        "Inspect tags over the original P&ID and switch to Experion 4K (PI Vision) to review the blocking QA Gate, collisions, and explicitly confirm topology before export."
      ),
    },
    {
      num: "4",
      color: "var(--hmi-emerald-btn)",
      title: tr(lang, "Exportar Fundo Estático PI Vision", "Export Static PI Vision Background"),
      body: tr(
        lang,
        "Exporte fundos estáticos com caixas de PV vazias (SVG 4K ≤ 2 MB, PNG/JPG 3072×1806 e 4K, ou pacote .zip com mapa de coordenadas). A tela gerada é fundo estático para revisão humana, não interface de controle ou SIS.",
        "Export static backgrounds with empty PV boxes (4K SVG ≤ 2 MB, 3072×1806 & 4K PNG/JPG, or .zip bundle with coordinate map). The output is a static background for engineering review, not a live control or SIS interface."
      ),
    },
  ];

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-4 backdrop-blur-xs"
      onClick={onClose}
    >
      <div
        className="hmi-panel w-full max-w-2xl overflow-hidden shadow-2xl"
        onClick={(e) => e.stopPropagation()}
      >
        <div
          style={{
            backgroundColor: "var(--hmi-header-top)",
            borderBottom: "1px solid var(--hmi-border)",
          }}
          className="flex items-center justify-between px-5 py-3.5 text-white"
        >
          <div className="flex items-center gap-2 text-sm font-bold">
            <HelpCircle className="h-4 w-4 text-[#5AE8B9]" />
            <span>{tr(lang, "Guia Rápido — PID2HMI", "Quick Guide — PID2HMI")}</span>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="rounded-md p-1 text-[#A5CDD4] transition hover:bg-white/10 hover:text-white"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="space-y-3 p-5">
          {guideSteps.map((s) => (
            <div key={s.num} className="hmi-subtle flex items-start gap-3 p-3.5">
              <span
                style={{ backgroundColor: s.color }}
                className="font-mono-tech mt-0.5 flex h-6 w-6 shrink-0 items-center justify-center rounded-md text-xs font-bold text-white"
              >
                {s.num}
              </span>
              <div>
                <div className="text-xs font-bold">{s.title}</div>
                <p
                  style={{ color: "var(--hmi-muted)" }}
                  className="mt-1 text-[11.5px] leading-relaxed"
                >
                  {s.body}
                </p>
              </div>
            </div>
          ))}

          <div
            style={{ color: "var(--hmi-muted)" }}
            className="flex flex-wrap items-center justify-between gap-2 pt-2 text-[11px]"
          >
            <span>
              {tr(
                lang,
                "Atalhos: F1 abre esta ajuda · Scroll do mouse aplica zoom na prévia · Arraste para mover o canvas.",
                "Shortcuts: F1 opens help · Mouse wheel zooms preview · Drag to pan canvas."
              )}
            </span>
            <button type="button" onClick={onClose} className="hmi-btn hmi-btn-teal h-8 px-4 text-xs">
              {tr(lang, "Entendi", "Got it")}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}

interface AboutModalProps {
  open: boolean;
  onClose: () => void;
  credits: CreditDto[];
  lang: Lang;
}

export function AboutModal({ open, onClose, credits, lang }: AboutModalProps) {
  if (!open) return null;

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-4 backdrop-blur-xs"
      onClick={onClose}
    >
      <div
        className="hmi-panel w-full max-w-2xl overflow-hidden shadow-2xl"
        onClick={(e) => e.stopPropagation()}
      >
        <div
          style={{
            backgroundColor: "var(--hmi-header-top)",
            borderBottom: "1px solid var(--hmi-border)",
          }}
          className="flex items-center justify-between px-5 py-3.5 text-white"
        >
          <div className="flex items-center gap-2 text-sm font-bold">
            <BookOpen className="h-4 w-4 text-[#5AE8B9]" />
            <span>{tr(lang, "Sobre o PID2HMI", "About PID2HMI")}</span>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="rounded-md p-1 text-[#A5CDD4] transition hover:bg-white/10 hover:text-white"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="space-y-4 p-5">
          <div className="hmi-subtle flex flex-wrap items-center justify-between gap-3 p-4">
            <div>
              <div className="text-base font-bold">PID2HMI v0.13.0</div>
              <div style={{ color: "var(--hmi-muted)" }} className="mt-0.5 text-xs">
                {tr(
                  lang,
                  "Conversor offline de P&IDs para telas estáticas Honeywell Experion PKS / ISA-101 compatíveis com AVEVA PI Vision (SVG, PNG e JPG).",
                  "Offline P&ID converter to static Honeywell Experion PKS / ISA-101 backgrounds compatible with AVEVA PI Vision (SVG, PNG & JPG)."
                )}
              </div>
            </div>
            <span className="inline-flex items-center gap-1.5 rounded-full bg-[var(--hmi-success-bg)] px-3 py-1 text-[11px] font-bold text-[var(--hmi-emerald)]">
              <ShieldCheck className="h-3.5 w-3.5" />
              {tr(lang, "LOCAL (VLM opcional) · MIT", "LOCAL (VLM optional) · MIT")}
            </span>
          </div>

          <div>
            <div
              style={{ color: "var(--hmi-muted)" }}
              className="mb-2 text-[11px] font-bold uppercase tracking-wider"
            >
              {tr(lang, "Bibliotecas e créditos", "Libraries & credits")}
            </div>
            <div className="max-h-60 space-y-1.5 overflow-y-auto pr-1">
              {credits.map((c) => (
                <div
                  key={c.name}
                  className="hmi-subtle flex flex-col gap-0.5 px-3 py-2 text-xs"
                >
                  <div className="flex items-center justify-between gap-2">
                    <span className="font-semibold">{c.name}</span>
                    <span
                      style={{ color: "var(--hmi-teal)" }}
                      className="font-mono-tech text-[10.5px] font-semibold"
                    >
                      {c.license}
                    </span>
                  </div>
                  <p style={{ color: "var(--hmi-muted)" }} className="text-[11px]">
                    {c.description}
                  </p>
                </div>
              ))}
            </div>
          </div>

          <div className="flex items-center justify-between pt-1 text-[11px]">
            <span style={{ color: "var(--hmi-muted)" }}>
              {tr(
                lang,
                "Ferramenta de engenharia para revisão humana. Não é sistema de controle em tempo real.",
                "Engineering review tool. Not a live plant control system."
              )}
            </span>
            <button type="button" onClick={onClose} className="hmi-btn hmi-btn-teal h-8 px-4 text-xs">
              {tr(lang, "Fechar", "Close")}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
