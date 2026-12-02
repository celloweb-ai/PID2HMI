import { useState } from "react";
import { AlertTriangle, CheckCircle2, Download, FolderOutput, FileOutput } from "lucide-react";
import type {
  ActiveNav,
  AppSnapshot,
  ExportTarget,
  ExportTargetInfo,
} from "../types";
import { tr, type Lang } from "../i18n";

interface ExportStepProps {
  snapshot: AppSnapshot;
  targets: ExportTargetInfo[];
  onExport: (target: ExportTarget, acceptedOnly: boolean, includeMetadata: boolean) => Promise<void>;
  onNavigate: (nav: ActiveNav) => void;
  busy: boolean;
  lang: Lang;
}

export function ExportStep({
  snapshot,
  targets,
  onExport,
  onNavigate,
  busy,
  lang,
}: ExportStepProps) {
  const [selectedTarget, setSelectedTarget] = useState<ExportTarget>("fuxa_svg");
  const [acceptedOnly, setAcceptedOnly] = useState(true);
  const [includeMetadata, setIncludeMetadata] = useState(true);

  const { quality } = snapshot;
  const activeTarget = targets.find((t) => t.id === selectedTarget) ?? targets[0];
  const exportCount = acceptedOnly ? quality.accepted : quality.total;

  return (
    <div className="mx-auto max-w-5xl space-y-6 p-6">
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="text-xl font-semibold tracking-tight text-slate-900 dark:text-slate-100">
            {tr(lang, "4. Exportar Tela HMI e Relatórios", "4. Export HMI Screen & Reports")}
          </h1>
          <p className="mt-1 text-sm text-slate-500 dark:text-slate-400">
            {tr(
              lang,
              "Escolha o formato de destino compatível com o seu supervisório SCADA/HMI ou relatório de engenharia.",
              "Choose the target format compatible with your SCADA/HMI system or engineering report."
            )}
          </p>
        </div>

        <button
          type="button"
          disabled={busy || exportCount === 0}
          onClick={() => void onExport(selectedTarget, acceptedOnly, includeMetadata)}
          className="inline-flex items-center gap-2 rounded-lg bg-emerald-600 px-5 py-2.5 text-xs font-semibold text-white shadow-sm transition hover:bg-emerald-500 disabled:cursor-not-allowed disabled:opacity-45"
        >
          <Download className="h-4 w-4" />
          {tr(lang, `Exportar (${exportCount} tags)`, `Export (${exportCount} tags)`)}
        </button>
      </div>

      {/* Readiness Bar */}
      <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
        <div className="rounded-xl border border-slate-200 bg-white p-4 dark:border-slate-800 dark:bg-[#141c2b]">
          <div className="text-[11px] font-medium text-slate-500 dark:text-slate-400">
            {tr(lang, "Tags prontos (Aceitos)", "Ready tags (Accepted)")}
          </div>
          <div className="font-mono-tech mt-1 flex items-baseline gap-2">
            <span className="text-2xl font-bold text-emerald-600 dark:text-emerald-400">
              {quality.accepted}
            </span>
            <span className="text-xs text-slate-400">/ {quality.total}</span>
          </div>
        </div>

        <div className="rounded-xl border border-slate-200 bg-white p-4 dark:border-slate-800 dark:bg-[#141c2b]">
          <div className="text-[11px] font-medium text-slate-500 dark:text-slate-400">
            {tr(lang, "Tags com Função HMI", "Mapped HMI Functions")}
          </div>
          <div className="font-mono-tech mt-1 flex items-baseline gap-2">
            <span className="text-2xl font-bold text-sky-600 dark:text-sky-400">
              {quality.mapped}
            </span>
            <span className="text-xs text-slate-400">/ {quality.total}</span>
          </div>
        </div>

        <div className="flex items-center justify-between rounded-xl border border-slate-200 bg-white p-4 dark:border-slate-800 dark:bg-[#141c2b]">
          <div>
            <div className="text-[11px] font-medium text-slate-500 dark:text-slate-400">
              {tr(lang, "Alertas de Qualidade", "Quality Alerts")}
            </div>
            <div className="font-mono-tech mt-1 flex items-center gap-1.5 text-2xl font-bold">
              {quality.unit_conflicts.length === 0 ? (
                <>
                  <CheckCircle2 className="h-5 w-5 text-emerald-500" />
                  <span className="text-emerald-600 dark:text-emerald-400">0</span>
                </>
              ) : (
                <>
                  <AlertTriangle className="h-5 w-5 text-amber-500" />
                  <span className="text-amber-600 dark:text-amber-400">
                    {quality.unit_conflicts.length}
                  </span>
                </>
              )}
            </div>
          </div>
          {quality.unit_conflicts.length > 0 && (
            <button
              type="button"
              onClick={() => onNavigate("tools")}
              className="text-xs font-semibold text-amber-600 hover:underline dark:text-amber-400"
            >
              {tr(lang, "Ver auditoria", "Inspect")}
            </button>
          )}
        </div>
      </div>

      {/* Options Strip */}
      <div className="flex flex-wrap items-center gap-6 rounded-xl border border-slate-200 bg-white px-5 py-3.5 text-xs dark:border-slate-800 dark:bg-[#141c2b]">
        <label className="flex cursor-pointer items-center gap-2 font-medium text-slate-700 dark:text-slate-200">
          <input
            type="checkbox"
            checked={acceptedOnly}
            onChange={(e) => setAcceptedOnly(e.target.checked)}
            className="h-4 w-4 rounded accent-sky-500"
          />
          {tr(lang, "Exportar somente tags aceitos", "Export accepted tags only")}
        </label>
        <label className="flex cursor-pointer items-center gap-2 font-medium text-slate-700 dark:text-slate-200">
          <input
            type="checkbox"
            checked={includeMetadata}
            onChange={(e) => setIncludeMetadata(e.target.checked)}
            className="h-4 w-4 rounded accent-sky-500"
          />
          {tr(lang, "Incluir metadados de rastreabilidade", "Include traceability metadata")}
        </label>
      </div>

      {/* Export Target Cards */}
      <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
        {targets.map((t) => {
          const isSelected = t.id === selectedTarget;
          return (
            <button
              key={t.id}
              type="button"
              onClick={() => setSelectedTarget(t.id)}
              className={`flex items-start gap-3 rounded-xl border p-4 text-left transition ${
                isSelected
                  ? "border-sky-500 bg-sky-500/[0.07] shadow-xs dark:border-sky-400 dark:bg-sky-500/[0.11]"
                  : "border-slate-200 bg-white hover:border-slate-300 dark:border-slate-800 dark:bg-[#141c2b] dark:hover:border-slate-700"
              }`}
            >
              <div
                className={`mt-0.5 flex h-8 w-8 shrink-0 items-center justify-center rounded-lg ${
                  isSelected
                    ? "bg-sky-500 text-white"
                    : "bg-slate-100 text-slate-500 dark:bg-slate-800 dark:text-slate-400"
                }`}
              >
                {t.is_directory ? (
                  <FolderOutput className="h-4 w-4" />
                ) : (
                  <FileOutput className="h-4 w-4" />
                )}
              </div>
              <div className="min-w-0 flex-1">
                <div className="text-xs font-semibold text-slate-900 dark:text-slate-100">
                  {lang === "pt" ? t.label_pt : t.label_en}
                </div>
                <p className="mt-1 text-[11px] leading-relaxed text-slate-500 dark:text-slate-400">
                  {lang === "pt" ? t.note_pt : t.note_en}
                </p>
              </div>
            </button>
          );
        })}
      </div>

      {activeTarget && exportCount === 0 && (
        <div className="rounded-lg border border-amber-500/30 bg-amber-500/10 px-4 py-3 text-xs text-amber-800 dark:text-amber-300">
          {tr(
            lang,
            "Nenhum tag aceito para exportar. Aprove os tags na etapa de Revisão ou desmarque 'Exportar somente tags aceitos'.",
            "No accepted tags to export. Approve tags in the Review step or uncheck 'Export accepted tags only'."
          )}
        </div>
      )}
    </div>
  );
}
