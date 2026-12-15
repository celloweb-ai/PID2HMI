import { BookOpen, HelpCircle, ShieldCheck, X } from "lucide-react";
import pkg from "../../package.json";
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
      grad: "var(--hmi-teal-grad)",
      title: tr(lang, "Importar P&ID ou Planilha", "Import P&ID or Spreadsheet"),
      body: tr(
        lang,
        "Arraste ou selecione um arquivo PDF, DXF, DWG, imagem escaneada (PNG/JPG/TIFF) ou planilha de tags Excel (.xlsx). O motor Rust extrai e classifica automaticamente os tags ISA-5.1; opcionalmente, execute a extração assistida por VLM ainda nesta etapa antes da revisão.",
        "Drag or choose a PDF, DXF, DWG, scanned image (PNG/JPG/TIFF), or Excel tag sheet (.xlsx). The Rust engine automatically extracts and classifies ISA-5.1 tags; optionally run VLM-assisted extraction here before review."
      ),
    },
    {
      num: "2",
      grad: "var(--hmi-indigo-grad)",
      title: tr(lang, "Revisar tags, segurança e vínculos", "Review tags, safety & attachments"),
      body: tr(
        lang,
        "Ajuste funções HMI (com validação ISA-5.1 inline), unidades canônicas (bar ≠ bara ≠ barg; mm/s ≠ mm/s pk), classificação de segurança (PSD/ESD nunca é confirmada automaticamente por HH/LL ou prefixo) e associação hidráulica dos instrumentos.",
        "Adjust HMI functions (with live ISA-5.1 validation), canonical units (bar ≠ bara ≠ barg; mm/s ≠ mm/s pk), safety classification (PSD/ESD is never auto-confirmed from HH/LL or tag prefix), and hydraulic instrument attachments."
      ),
    },
    {
      num: "3",
      grad: "var(--hmi-violet-grad)",
      title: tr(lang, "Prévia, Lado a Lado, Topologia e QA Gate", "Preview, Side-by-Side, Topology & QA Gate"),
      body: tr(
        lang,
        "Inspecione os tags sobre o P&ID original, compare Lado a Lado ou alterne para Experion 4K (PI Vision) para revisar o QA Gate bloqueante, colisões e confirmar explicitamente a topologia antes da exportação.",
        "Inspect tags over the original P&ID, compare Side-by-Side, or switch to Experion 4K (PI Vision) to review the blocking QA Gate, collisions, and explicitly confirm topology before export."
      ),
    },
    {
      num: "4",
      grad: "var(--hmi-emerald-grad)",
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
      className="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/45 p-4 backdrop-blur-sm"
      onClick={onClose}
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-label={tr(lang, "Guia Rápido — PID2HMI", "Quick Guide — PID2HMI")}
        className="hmi-panel w-full max-w-2xl overflow-hidden"
        onClick={(e) => e.stopPropagation()}
      >
        <div
          style={{ borderBottom: "1px solid var(--hmi-divider)" }}
          className="flex items-center justify-between px-6 py-4"
        >
          <div className="flex items-center gap-3">
            <span className="neu-icon-orb h-9 w-9" style={{ color: "var(--hmi-teal)" }}>
              <HelpCircle className="h-4 w-4" />
            </span>
            <span className="text-sm font-extrabold tracking-tight">
              {tr(lang, "Guia Rápido — PID2HMI", "Quick Guide — PID2HMI")}
            </span>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="hmi-btn h-8 w-8 rounded-full p-0"
            aria-label={tr(lang, "Fechar", "Close")}
            title={tr(lang, "Fechar janela de ajuda (Esc)", "Close help window (Esc)")}
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="space-y-3 p-6">
          {guideSteps.map((s) => (
            <div key={s.num} className="hmi-subtle flex items-start gap-3.5 p-4">
              <span
                style={{ background: s.grad }}
                className="font-mono-tech mt-0.5 flex h-7 w-7 shrink-0 items-center justify-center rounded-full text-xs font-bold text-white shadow-sm"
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
            <button
              type="button"
              onClick={onClose}
              title={tr(lang, "Fechar guia rápido", "Close quick guide")}
              className="hmi-btn hmi-btn-teal h-9 px-5 text-xs"
            >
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
      className="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/45 p-4 backdrop-blur-sm"
      onClick={onClose}
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-label={tr(lang, "Sobre o PID2HMI", "About PID2HMI")}
        className="hmi-panel w-full max-w-2xl overflow-hidden"
        onClick={(e) => e.stopPropagation()}
      >
        <div
          style={{ borderBottom: "1px solid var(--hmi-divider)" }}
          className="flex items-center justify-between px-6 py-4"
        >
          <div className="flex items-center gap-3">
            <span className="neu-icon-orb h-9 w-9" style={{ color: "var(--hmi-indigo)" }}>
              <BookOpen className="h-4 w-4" />
            </span>
            <span className="text-sm font-extrabold tracking-tight">
              {tr(lang, "Sobre o PID2HMI", "About PID2HMI")}
            </span>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="hmi-btn h-8 w-8 rounded-full p-0"
            aria-label={tr(lang, "Fechar", "Close")}
            title={tr(lang, "Fechar janela Sobre (Esc)", "Close About window (Esc)")}
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="space-y-4 p-6">
          <div className="hmi-subtle flex flex-wrap items-center justify-between gap-3 p-4">
            <div className="flex items-center gap-3.5">
              <img
                src="/app-icon.png"
                alt="PID2HMI"
                draggable={false}
                className="h-12 w-12 shrink-0 rounded-xl shadow-md"
              />
              <div>
                <div className="text-base font-extrabold tracking-tight">PID2HMI v{pkg.version}</div>
                <div style={{ color: "var(--hmi-muted)" }} className="mt-0.5 text-xs">
                  {tr(
                    lang,
                    "Conversor offline de P&IDs para telas estáticas Honeywell Experion PKS / ISA-101 compatíveis com AVEVA PI Vision (SVG, PNG e JPG).",
                    "Offline P&ID converter to static Honeywell Experion PKS / ISA-101 backgrounds compatible with AVEVA PI Vision (SVG, PNG & JPG)."
                  )}
                </div>
              </div>
            </div>
            <span
              style={{ color: "var(--hmi-emerald)" }}
              className="neu-badge px-3 py-1 text-[11px] font-bold"
            >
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
            <div className="max-h-60 space-y-2 overflow-y-auto pr-1">
              {credits.map((c) => (
                <div
                  key={c.name}
                  className="hmi-subtle flex flex-col gap-0.5 px-3.5 py-2.5 text-xs"
                >
                  <div className="flex items-center justify-between gap-2">
                    <span className="font-bold">{c.name}</span>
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
            <button
              type="button"
              onClick={onClose}
              title={tr(lang, "Fechar janela Sobre o PID2HMI", "Close About PID2HMI window")}
              className="hmi-btn hmi-btn-teal h-9 px-5 text-xs"
            >
              {tr(lang, "Fechar", "Close")}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
