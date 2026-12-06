import { useState } from "react";
import {
  ArrowRight,
  CheckCircle2,
  ChevronDown,
  ChevronUp,
  FolderOpen,
  SlidersHorizontal,
  Sparkles,
  UploadCloud,
  Zap,
} from "lucide-react";
import type { ActiveNav, AppSnapshot } from "../types";
import { tr, type Lang } from "../i18n";

interface ImportStepProps {
  snapshot: AppSnapshot;
  busy: boolean;
  dragOver: boolean;
  lang: Lang;
  onPickAny: () => void;
  onToggleSettings: (
    autoAssign: boolean,
    isaHeuristic: boolean,
    autoAcceptResolved: boolean,
    expandMultiple: boolean
  ) => void;
  onNavigate: (nav: ActiveNav) => void;
}

export function ImportStep({
  snapshot,
  busy,
  dragOver,
  lang,
  onPickAny,
  onToggleSettings,
  onNavigate,
}: ImportStepProps) {
  const [showAdvanced, setShowAdvanced] = useState(false);

  return (
    <div className="mx-auto flex max-w-4xl flex-col justify-center space-y-6 p-6 md:py-10">
      {/* Clean Hero Header */}
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight text-slate-900 dark:text-slate-50">
            {tr(lang, "Comece com um arquivo", "Start with a single file")}
          </h1>
          <p className="mt-1.5 text-sm text-slate-500 dark:text-slate-400">
            {tr(
              lang,
              "Nenhuma configuração prévia necessária. O PID2HMI já traz as regras ISA-5.1 e o catálogo de unidades industriais integrados.",
              "Zero configuration required. PID2HMI ships with built-in ISA-5.1 rules and an industrial unit catalog ready to go."
            )}
          </p>
        </div>

        {snapshot.project.instruments.length > 0 && (
          <button
            type="button"
            onClick={() => onNavigate("review")}
            className="inline-flex items-center gap-1.5 rounded-lg border border-slate-200 bg-white px-3.5 py-2 text-xs font-semibold text-slate-700 transition hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-900 dark:text-slate-200 dark:hover:bg-slate-800"
          >
            {tr(
              lang,
              `Voltar ao projeto (${snapshot.project.instruments.length} tags)`,
              `Back to project (${snapshot.project.instruments.length} tags)`
            )}
            <ArrowRight className="h-3.5 w-3.5" />
          </button>
        )}
      </div>

      {/* Unified Smart Dropzone */}
      <div
        onClick={() => !busy && onPickAny()}
        role="button"
        tabIndex={0}
        onKeyDown={(e) => {
          if ((e.key === "Enter" || e.key === " ") && !busy) onPickAny();
        }}
        className={`group flex cursor-pointer flex-col items-center justify-center rounded-2xl border-2 border-dashed px-8 py-14 text-center transition ${
          dragOver
            ? "border-sky-500 bg-sky-500/10"
            : "border-slate-300 bg-white hover:border-sky-500/60 hover:bg-sky-500/[0.03] dark:border-slate-700/90 dark:bg-[#141c2b] dark:hover:border-sky-400/60"
        }`}
      >
        <div className="flex h-14 w-14 items-center justify-center rounded-2xl bg-sky-500/12 text-sky-600 transition group-hover:scale-105 dark:text-sky-400">
          <UploadCloud className="h-7 w-7" />
        </div>

        <h2 className="mt-4 text-base font-semibold text-slate-900 dark:text-slate-100">
          {dragOver
            ? tr(lang, "Solte para processar imediatamente", "Drop to process immediately")
            : tr(
                lang,
                "Arraste seu P&ID ou planilha Excel aqui",
                "Drag & drop your P&ID or Excel spreadsheet here"
              )}
        </h2>

        <p className="mt-1.5 max-w-md text-xs text-slate-500 dark:text-slate-400">
          {tr(
            lang,
            "Aceita PDF, DXF, DWG, imagem escaneada (PNG/JPG/TIFF) ou lista de tags Excel (.xlsx). O formato é detectado automaticamente.",
            "Accepts PDF, DXF, DWG, scanned image (PNG/JPG/TIFF), or Excel tag list (.xlsx). Format is detected automatically."
          )}
        </p>

        <button
          type="button"
          disabled={busy}
          onClick={(e) => {
            e.stopPropagation();
            onPickAny();
          }}
          className="mt-6 inline-flex items-center gap-2 rounded-xl bg-sky-600 px-5 py-2.5 text-xs font-semibold text-white shadow-sm transition hover:bg-sky-500 disabled:opacity-50"
        >
          <FolderOpen className="h-4 w-4" />
          {tr(lang, "Selecionar arquivo…", "Choose file…")}
        </button>

        {/* Subtle Zero-Config Assurance Strip */}
        <div className="mt-6 flex flex-wrap items-center justify-center gap-x-5 gap-y-1.5 text-[11px] text-slate-500 dark:text-slate-400">
          <span className="inline-flex items-center gap-1.5">
            <CheckCircle2 className="h-3.5 w-3.5 text-emerald-500" />
            {tr(lang, "ISA-5.1 automático", "Automatic ISA-5.1")}
          </span>
          <span className="inline-flex items-center gap-1.5">
            <CheckCircle2 className="h-3.5 w-3.5 text-emerald-500" />
            {snapshot.catalog.units.length}{" "}
            {tr(lang, "unidades embutidas", "built-in units")}
          </span>
          <span className="inline-flex items-center gap-1.5">
            <CheckCircle2 className="h-3.5 w-3.5 text-emerald-500" />
            {snapshot.tag_db_count > 0
              ? tr(
                  lang,
                  `Base Excel ativa (${snapshot.tag_db_count} tags)`,
                  `Excel DB active (${snapshot.tag_db_count} tags)`
                )
              : tr(lang, "100% local e offline", "100% local & offline")}
          </span>
        </div>
      </div>

      {/* Simple 3-step Flow Explanation */}
      <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
        <div className="rounded-xl border border-slate-200 bg-white p-4 dark:border-slate-800 dark:bg-[#141c2b]">
          <div className="flex items-center gap-2 text-xs font-semibold text-slate-900 dark:text-slate-100">
            <Zap className="h-4 w-4 text-sky-500" />
            {tr(lang, "Sem etapas intermediárias", "No intermediate hoops")}
          </div>
          <p className="mt-1.5 text-[11px] leading-relaxed text-slate-500 dark:text-slate-400">
            {tr(
              lang,
              "O diagrama abre direto com funções HMI e unidades preenchidas. Se quiser voltar atrás, há Desfazer em 1 clique.",
              "Diagrams open directly with HMI functions and units populated. Want to revert? One-click Undo is always available."
            )}
          </p>
        </div>

        <div className="rounded-xl border border-slate-200 bg-white p-4 dark:border-slate-800 dark:bg-[#141c2b]">
          <div className="flex items-center gap-2 text-xs font-semibold text-slate-900 dark:text-slate-100">
            <Sparkles className="h-4 w-4 text-emerald-500" />
            {tr(lang, "Revisão só nas exceções", "Review exceptions only")}
          </div>
          <p className="mt-1.5 text-[11px] leading-relaxed text-slate-500 dark:text-slate-400">
            {tr(
              lang,
              "Tags ISA-5.1 claros já vêm prontos para prévia e exportação; apenas ambiguidades ficam destacadas para revisão.",
              "Clear ISA-5.1 tags arrive ready for preview & export; only ambiguous or compound tags are flagged for review."
            )}
          </p>
        </div>

        <div className="rounded-xl border border-slate-200 bg-white p-4 dark:border-slate-800 dark:bg-[#141c2b]">
          <div className="flex items-center gap-2 text-xs font-semibold text-slate-900 dark:text-slate-100">
            <CheckCircle2 className="h-4 w-4 text-amber-500" />
            {tr(lang, "Excel opcional em 1 clique", "Optional 1-click Excel")}
          </div>
          <p className="mt-1.5 text-[11px] leading-relaxed text-slate-500 dark:text-slate-400">
            {tr(
              lang,
              "Se tiver uma planilha de tags (.xlsx), basta arrastá-la aqui a qualquer momento para enriquecer alarmes e descrições.",
              "Have a tag spreadsheet (.xlsx)? Drop it here anytime to automatically enrich descriptions and alarm limits."
            )}
          </p>
        </div>
      </div>

      {/* Collapsible Advanced Options (Hidden by default to keep UI clean!) */}
      <div className="rounded-xl border border-slate-200 bg-white dark:border-slate-800 dark:bg-[#141c2b]">
        <button
          type="button"
          onClick={() => setShowAdvanced((v) => !v)}
          className="flex w-full items-center justify-between px-4 py-3 text-left text-xs font-medium text-slate-600 transition hover:text-slate-900 dark:text-slate-300 dark:hover:text-slate-100"
        >
          <span className="inline-flex items-center gap-2">
            <SlidersHorizontal className="h-3.5 w-3.5" />
            {tr(lang, "Preferências de importação (opcional)", "Import preferences (optional)")}
          </span>
          {showAdvanced ? <ChevronUp className="h-4 w-4" /> : <ChevronDown className="h-4 w-4" />}
        </button>

        {showAdvanced && (
          <div className="space-y-3 border-t border-slate-200 px-4 py-4 text-xs dark:border-slate-800">
            <label className="flex cursor-pointer items-center gap-2.5 text-slate-700 dark:text-slate-200">
              <input
                type="checkbox"
                checked={snapshot.auto_assign_on_import}
                onChange={(e) =>
                  onToggleSettings(
                    e.target.checked,
                    snapshot.allow_isa_heuristic,
                    snapshot.auto_accept_resolved,
                    snapshot.expand_registry_multiple
                  )
                }
                className="h-4 w-4 rounded accent-sky-500"
              />
              {tr(
                lang,
                "Atribuir função HMI e unidade automaticamente ao importar",
                "Auto-assign HMI function & unit on import"
              )}
            </label>

            <label className="flex cursor-pointer items-center gap-2.5 text-slate-700 dark:text-slate-200">
              <input
                type="checkbox"
                checked={snapshot.allow_isa_heuristic}
                disabled={!snapshot.auto_assign_on_import}
                onChange={(e) =>
                  onToggleSettings(
                    snapshot.auto_assign_on_import,
                    e.target.checked,
                    snapshot.auto_accept_resolved,
                    snapshot.expand_registry_multiple
                  )
                }
                className="h-4 w-4 rounded accent-sky-500 disabled:opacity-40"
              />
              {tr(
                lang,
                "Usar heurística padrão ISA-5.1 (PIT → PI [barg], TIT → TI [degC], FIT → FI [m3/h], LIT → LI [%])",
                "Use standard ISA-5.1 heuristic (PIT → PI [barg], TIT → TI [degC], FIT → FI [m3/h], LIT → LI [%])"
              )}
            </label>

            <label className="flex cursor-pointer items-center gap-2.5 text-slate-700 dark:text-slate-200">
              <input
                type="checkbox"
                checked={snapshot.auto_accept_resolved}
                disabled={!snapshot.auto_assign_on_import}
                onChange={(e) =>
                  onToggleSettings(
                    snapshot.auto_assign_on_import,
                    snapshot.allow_isa_heuristic,
                    e.target.checked,
                    snapshot.expand_registry_multiple
                  )
                }
                className="h-4 w-4 rounded accent-sky-500 disabled:opacity-40"
              />
              {tr(
                lang,
                "Marcar tags resolvidos automaticamente como Prontos (revisar apenas exceções)",
                "Mark cleanly resolved tags as Ready automatically (review exceptions only)"
              )}
            </label>

            <label className="flex cursor-pointer items-center gap-2.5 text-slate-700 dark:text-slate-200">
              <input
                type="checkbox"
                checked={snapshot.expand_registry_multiple}
                disabled={!snapshot.auto_assign_on_import}
                onChange={(e) =>
                  onToggleSettings(
                    snapshot.auto_assign_on_import,
                    snapshot.allow_isa_heuristic,
                    snapshot.auto_accept_resolved,
                    e.target.checked
                  )
                }
                className="h-4 w-4 rounded accent-sky-500 disabled:opacity-40"
              />
              {tr(
                lang,
                "Expandir múltiplos pares função/unidade do Registro HMI automaticamente",
                "Expand multiple HMI Registry function/unit pairs automatically"
              )}
            </label>
          </div>
        )}
      </div>
    </div>
  );
}
