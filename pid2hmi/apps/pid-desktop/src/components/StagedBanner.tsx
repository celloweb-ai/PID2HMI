import { Check, Sparkles, X } from "lucide-react";
import type { AutoAssignReport, Project } from "../types";
import { tr, type Lang } from "../i18n";

interface StagedBannerProps {
  staged: Project;
  report: AutoAssignReport | null;
  onConfirm: () => void;
  onCancel: () => void;
  busy: boolean;
  lang: Lang;
}

export function StagedBanner({
  staged,
  report,
  onConfirm,
  onCancel,
  busy,
  lang,
}: StagedBannerProps) {
  const sample = staged.instruments.slice(0, 8);

  return (
    <div className="mx-5 mt-4 rounded-xl border border-sky-500/30 bg-sky-500/[0.06] p-4 shadow-sm dark:border-sky-400/25 dark:bg-sky-500/[0.08]">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div className="min-w-0 flex-1 space-y-2">
          <div className="flex flex-wrap items-center gap-2">
            <Sparkles className="h-4 w-4 text-sky-600 dark:text-sky-400" />
            <h2 className="text-sm font-semibold text-slate-900 dark:text-slate-100">
              {tr(lang, "Substituição pronta para confirmar", "Replacement ready to confirm")}
            </h2>
            <span className="font-mono-tech rounded-md bg-slate-900/8 px-2 py-0.5 text-xs font-medium text-slate-700 dark:bg-slate-800 dark:text-slate-200">
              {staged.name} · {staged.instruments.length}{" "}
              {tr(lang, "registros", "records")}
            </span>
          </div>

          {/* Auto-assign Breakdown */}
          {report ? (
            <div className="flex flex-wrap items-center gap-2 text-xs">
              <span className="font-medium text-slate-700 dark:text-slate-200">
                {tr(
                  lang,
                  `Atribuição automática: ${report.functions_assigned}/${report.total} funções HMI · ${report.units_assigned}/${report.total} unidades`,
                  `Auto-assigned: ${report.functions_assigned}/${report.total} HMI functions · ${report.units_assigned}/${report.total} units`
                )}
              </span>
              <span className="rounded-full bg-emerald-500/15 px-2 py-0.5 text-[11px] font-medium text-emerald-700 dark:text-emerald-300">
                {tr(lang, "Base de Tags", "Tag DB")}: {report.from_tag_db}
              </span>
              <span className="rounded-full bg-sky-500/15 px-2 py-0.5 text-[11px] font-medium text-sky-700 dark:text-sky-300">
                {tr(lang, "Registro", "Registry")}: {report.from_registry}
              </span>
              <span className="rounded-full bg-amber-500/15 px-2 py-0.5 text-[11px] font-medium text-amber-700 dark:text-amber-300">
                ISA-5.1: {report.from_isa_heuristic}
              </span>
              {report.unresolved > 0 && (
                <span className="rounded-full bg-slate-500/15 px-2 py-0.5 text-[11px] font-medium text-slate-600 dark:text-slate-300">
                  {tr(lang, "Sem atribuição", "Unresolved")}: {report.unresolved}
                </span>
              )}
            </div>
          ) : (
            <p className="text-xs text-slate-600 dark:text-slate-300">
              {tr(
                lang,
                "Tags importadas permanecem pendentes para revisão de engenharia.",
                "Imported tags remain pending for engineering review."
              )}
            </p>
          )}

          {/* Sample TAG → FUNCTION [UNIT] Chips */}
          <div className="flex flex-wrap gap-1.5 pt-0.5">
            {sample.map((inst, i) => (
              <span
                key={`${inst.tag}-${i}`}
                className="font-mono-tech inline-flex items-center gap-1 rounded-md border border-slate-200 bg-white/90 px-2 py-0.5 text-[11px] text-slate-700 dark:border-slate-700/80 dark:bg-slate-900/80 dark:text-slate-200"
              >
                <span className="font-semibold">{inst.tag}</span>
                {inst.function && (
                  <>
                    <span className="text-slate-400">→</span>
                    <span className="text-sky-600 dark:text-sky-400">{inst.function}</span>
                  </>
                )}
                {inst.unit && (
                  <span className="text-emerald-600 dark:text-emerald-400">[{inst.unit}]</span>
                )}
              </span>
            ))}
            {staged.instruments.length > sample.length && (
              <span className="px-1.5 py-0.5 text-[11px] text-slate-500 dark:text-slate-400">
                +{staged.instruments.length - sample.length} {tr(lang, "mais", "more")}
              </span>
            )}
          </div>
        </div>

        {/* Actions */}
        <div className="flex shrink-0 items-center gap-2">
          <button
            type="button"
            disabled={busy}
            onClick={onCancel}
            className="inline-flex items-center gap-1.5 rounded-lg border border-slate-300 bg-white px-3 py-1.5 text-xs font-medium text-slate-700 transition hover:bg-slate-50 disabled:opacity-50 dark:border-slate-700 dark:bg-slate-900 dark:text-slate-200 dark:hover:bg-slate-800"
          >
            <X className="h-3.5 w-3.5" />
            {tr(lang, "Cancelar", "Cancel")}
          </button>
          <button
            type="button"
            disabled={busy}
            onClick={onConfirm}
            className="inline-flex items-center gap-1.5 rounded-lg bg-emerald-600 px-3.5 py-1.5 text-xs font-semibold text-white shadow-sm transition hover:bg-emerald-500 disabled:opacity-50"
          >
            <Check className="h-3.5 w-3.5" />
            {tr(lang, "Confirmar e abrir Revisão", "Confirm & open Review")}
          </button>
        </div>
      </div>
    </div>
  );
}
