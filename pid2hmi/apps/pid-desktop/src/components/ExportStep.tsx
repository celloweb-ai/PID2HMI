import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  AlertTriangle,
  CheckCircle2,
  Download,
  FileOutput,
  FolderOutput,
  Layers,
  Settings2,
  Sparkles,
} from "lucide-react";
import { isTauriRuntime } from "../api";
import type {
  ActiveNav,
  AppSnapshot,
  ExportTarget,
  ExportTargetInfo,
  PipelineProgress,
  VlmConfigInput,
} from "../types";
import { tr, type Lang } from "../i18n";

interface ExportStepProps {
  snapshot: AppSnapshot;
  targets: ExportTargetInfo[];
  onExport: (target: ExportTarget, acceptedOnly: boolean, includeMetadata: boolean) => Promise<void>;
  onExportExperionZip: (
    acceptedOnly: boolean,
    vlmConfig: VlmConfigInput | null,
    pdfiumDir: string | null
  ) => Promise<boolean>;
  onLoadPbeDemo: () => Promise<void>;
  onNavigate: (nav: ActiveNav) => void;
  busy: boolean;
  lang: Lang;
}

export function ExportStep({
  snapshot,
  targets,
  onExport,
  onExportExperionZip,
  onLoadPbeDemo,
  onNavigate,
  busy,
  lang,
}: ExportStepProps) {
  const [selectedTarget, setSelectedTarget] = useState<ExportTarget>("experion_4k_pivision_zip");
  const [acceptedOnly, setAcceptedOnly] = useState(true);
  const [includeMetadata, setIncludeMetadata] = useState(true);
  const [showVlmPanel, setShowVlmPanel] = useState(false);
  const [vlmEndpoint, setVlmEndpoint] = useState("https://api.openai.com/v1/chat/completions");
  const [vlmModel, setVlmModel] = useState("gpt-4o");
  const [vlmApiKey, setVlmApiKey] = useState("");
  const [pdfiumDir, setPdfiumDir] = useState("");
  const [progress, setProgress] = useState<PipelineProgress | null>(null);

  useEffect(() => {
    if (!isTauriRuntime()) return;
    let disposed = false;
    let unlisten: (() => void) | undefined;
    void listen<PipelineProgress>("pid2hmi://pipeline-progress", (event) => {
      if (!disposed) setProgress(event.payload);
    }).then((fn) => {
      if (disposed) {
        fn();
      } else {
        unlisten = fn;
      }
    });
    return () => {
      disposed = true;
      if (unlisten) unlisten();
    };
  }, []);

  const { quality } = snapshot;
  const activeTarget = targets.find((t) => t.id === selectedTarget) ?? targets[0];
  const includesRejectedWhenNotAcceptedOnly =
    selectedTarget === "project_json" || selectedTarget === "conference_report";
  const exportCount = acceptedOnly
    ? quality.accepted
    : includesRejectedWhenNotAcceptedOnly
      ? quality.total
      : Math.max(0, quality.total - quality.rejected);
  const isExperionTarget =
    selectedTarget === "experion_4k_pivision_zip" || selectedTarget === "experion_4k_svg";

  const triggerExperionPipeline = async () => {
    setProgress({
      stage: "ingest",
      percent: 5,
      message: tr(
        lang,
        "Iniciando pipeline Experion PKS 4K (resvg / tiny-skia)...",
        "Starting Experion PKS 4K pipeline (resvg / tiny-skia)..."
      ),
    });
    const vlmCfg: VlmConfigInput | null =
      vlmApiKey.trim() && vlmEndpoint.trim()
        ? {
            endpoint_url: vlmEndpoint.trim(),
            api_key: vlmApiKey.trim(),
            model: vlmModel.trim() || "gpt-4o",
            timeout_secs: 90,
          }
        : null;
    const completed = await onExportExperionZip(acceptedOnly, vlmCfg, pdfiumDir.trim() || null);
    if (!completed) {
      setProgress(null);
    }
  };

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
              "Escolha o formato de destino compatível com o seu supervisório SCADA/HMI ou gere o pacote completo Experion PKS 4K + AVEVA PI Vision.",
              "Choose your SCADA/HMI target format or generate the full Experion PKS 4K + AVEVA PI Vision bundle."
            )}
          </p>
        </div>

        <button
          type="button"
          disabled={busy || (!isExperionTarget && exportCount === 0)}
          onClick={() => {
            if (selectedTarget === "experion_4k_pivision_zip") {
              void triggerExperionPipeline();
            } else {
              void onExport(selectedTarget, acceptedOnly, includeMetadata);
            }
          }}
          className="inline-flex items-center gap-2 rounded-lg bg-emerald-600 px-5 py-2.5 text-xs font-semibold text-white shadow-sm transition hover:bg-emerald-500 disabled:cursor-not-allowed disabled:opacity-45"
        >
          <Download className="h-4 w-4" />
          {selectedTarget === "experion_4k_pivision_zip"
            ? tr(lang, "Gerar Pacote 4K (.zip)", "Generate 4K Bundle (.zip)")
            : tr(lang, `Exportar (${exportCount} tags)`, `Export (${exportCount} tags)`)}
        </button>
      </div>

      {/* Experion PKS 4K + AVEVA PI Vision 6-Stage Pipeline Control Card */}
      <div className="rounded-xl border border-sky-500/30 bg-sky-500/[0.06] p-4 text-xs dark:border-sky-400/25 dark:bg-sky-500/[0.08]">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-start gap-3">
            <div className="mt-0.5 flex h-9 w-9 shrink-0 items-center justify-center rounded-lg bg-sky-600 text-white">
              <Layers className="h-4 w-4" />
            </div>
            <div>
              <div className="font-semibold text-slate-900 dark:text-slate-100">
                {tr(
                  lang,
                  "Pipeline Experion PKS 4K & AVEVA PI Vision (100% Rust Nativo)",
                  "Experion PKS 4K & AVEVA PI Vision Pipeline (Pure Native Rust)"
                )}
              </div>
              <p className="mt-0.5 text-[11px] text-slate-600 dark:text-slate-300">
                {tr(
                  lang,
                  "Gera em um único .zip (nível 9): SVG 4K (3840×2160, 9 camadas, solver de colisões) + PNG 4K Lossless RGB8 + PNG 3072×1806 Lossless (escala 0.8 ancorada em y=0 sobre #C0C0C0) + *_overlay_map.json.",
                  "Packages in one level-9 .zip: 4K SVG (3840×2160, 9 layers, collision solver) + Lossless 4K RGB8 PNG + Lossless 3072×1806 PNG (0.8 scale top-anchored over #C0C0C0) + *_overlay_map.json."
                )}
              </p>
            </div>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              disabled={busy}
              onClick={() => void onLoadPbeDemo()}
              className="inline-flex items-center gap-1.5 rounded-lg border border-slate-300 bg-white px-3 py-1.5 text-[11px] font-semibold text-slate-700 transition hover:bg-slate-50 disabled:opacity-45 dark:border-slate-700 dark:bg-slate-900 dark:text-slate-200 dark:hover:bg-slate-800"
            >
              <Sparkles className="h-3.5 w-3.5 text-amber-500" />
              {tr(lang, "Carregar Fixture PBE-1210B", "Load PBE-1210B Fixture")}
            </button>
            <button
              type="button"
              onClick={() => setShowVlmPanel((v) => !v)}
              className="inline-flex items-center gap-1.5 rounded-lg border border-slate-300 bg-white px-3 py-1.5 text-[11px] font-semibold text-slate-700 transition hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-900 dark:text-slate-200 dark:hover:bg-slate-800"
            >
              <Settings2 className="h-3.5 w-3.5" />
              {tr(lang, "VLM / PDFium (Opcional)", "VLM / PDFium (Optional)")}
            </button>
          </div>
        </div>

        {/* Optional Stage 1 & 2 VLM + PDFium Settings */}
        {showVlmPanel && (
          <div className="mt-3 grid grid-cols-1 gap-2.5 rounded-lg border border-slate-200 bg-white p-3 sm:grid-cols-2 dark:border-slate-800 dark:bg-[#0f1623]">
            <label className="block">
              <span className="text-[11px] font-semibold text-slate-600 dark:text-slate-300">
                {tr(lang, "Endpoint VLM (OpenAI-compat)", "VLM Endpoint (OpenAI-compat)")}
              </span>
              <input
                type="text"
                value={vlmEndpoint}
                onChange={(e) => setVlmEndpoint(e.target.value)}
                className="mt-1 w-full rounded border border-slate-300 bg-transparent px-2.5 py-1.5 text-xs dark:border-slate-700"
                placeholder="https://api.openai.com/v1/chat/completions"
              />
            </label>
            <label className="block">
              <span className="text-[11px] font-semibold text-slate-600 dark:text-slate-300">
                {tr(lang, "Modelo VLM", "VLM Model")}
              </span>
              <input
                type="text"
                value={vlmModel}
                onChange={(e) => setVlmModel(e.target.value)}
                className="mt-1 w-full rounded border border-slate-300 bg-transparent px-2.5 py-1.5 text-xs dark:border-slate-700"
                placeholder="gpt-4o"
              />
            </label>
            <label className="block">
              <span className="text-[11px] font-semibold text-slate-600 dark:text-slate-300">
                {tr(
                  lang,
                  "API Key (vazio = conversão determinística offline)",
                  "API Key (empty = offline deterministic conversion)"
                )}
              </span>
              <input
                type="password"
                value={vlmApiKey}
                onChange={(e) => setVlmApiKey(e.target.value)}
                className="mt-1 w-full rounded border border-slate-300 bg-transparent px-2.5 py-1.5 text-xs dark:border-slate-700"
                placeholder="sk-..."
              />
            </label>
            <label className="block">
              <span className="text-[11px] font-semibold text-slate-600 dark:text-slate-300">
                {tr(
                  lang,
                  "Pasta da pdfium.dll (opcional — padrão: pasta do .exe)",
                  "pdfium.dll folder (optional — default: next to .exe)"
                )}
              </span>
              <input
                type="text"
                value={pdfiumDir}
                onChange={(e) => setPdfiumDir(e.target.value)}
                className="mt-1 w-full rounded border border-slate-300 bg-transparent px-2.5 py-1.5 text-xs dark:border-slate-700"
                placeholder="C:\PID2HMI\"
              />
            </label>
          </div>
        )}

        {/* Live 6-Stage Async Progress Bar */}
        {progress && (
          <div className="mt-3 space-y-1.5">
            <div className="flex items-center justify-between text-[11px]">
              <span className="font-mono-tech font-semibold text-sky-700 dark:text-sky-300">
                [{progress.stage.toUpperCase()}] {progress.message}
              </span>
              <span className="font-mono-tech font-bold text-slate-700 dark:text-slate-200">
                {progress.percent}%
              </span>
            </div>
            <div className="h-2 w-full overflow-hidden rounded-full bg-slate-200 dark:bg-slate-800">
              <div
                className="h-full rounded-full bg-sky-500 transition-all duration-300"
                style={{ width: `${Math.min(100, Math.max(4, progress.percent))}%` }}
              />
            </div>
          </div>
        )}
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

      {/* UARU FPSO HMI Quality Compliance Panel (4103-50-6200-G18-0007-001 Rev AB1) */}
      {quality.uaru_compliance && (
        <div className="rounded-xl border border-slate-200 bg-white p-4 text-xs dark:border-slate-800 dark:bg-[#141c2b]">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex items-center gap-2">
              <span
                className={`inline-flex items-center gap-1 rounded-full px-2.5 py-0.5 text-[11px] font-semibold ${
                  quality.uaru_compliance.compliant
                    ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300"
                    : "bg-amber-500/15 text-amber-700 dark:text-amber-300"
                }`}
              >
                {quality.uaru_compliance.compliant
                  ? tr(lang, "Conforme UARU AB1", "UARU AB1 Compliant")
                  : tr(lang, "Revisão QA UARU", "UARU QA Attention")}
              </span>
              <span className="font-mono-tech text-[11px] text-slate-500 dark:text-slate-400">
                {quality.uaru_compliance.document_number} Rev {quality.uaru_compliance.revision} · ASM Silver #C0C0C0 · 3840×2160 / 3072×1806 · Arial/Segoe UI
              </span>
            </div>
            <div className="font-mono-tech flex flex-wrap items-center gap-3 text-[11px] text-slate-600 dark:text-slate-300">
              <span>
                {tr(lang, "Dados", "Bound")}: {quality.uaru_compliance.data_bound_objects}/
                {quality.uaru_compliance.max_data_bound_objects}
              </span>
              <span>
                {tr(lang, "Objetos", "Objects")}: {quality.uaru_compliance.estimated_total_objects}/
                {quality.uaru_compliance.max_total_objects}
              </span>
              <span>
                {tr(lang, "Grupos", "Groups")}: {quality.uaru_compliance.estimated_groups}/
                {quality.uaru_compliance.max_groups_and_embedded_shapes}
              </span>
              {quality.uaru_compliance.safety_actuators_neutralized > 0 && (
                <span>
                  PROC-08 (#CECECE): {quality.uaru_compliance.safety_actuators_neutralized}
                </span>
              )}
            </div>
          </div>

          {(quality.uaru_compliance.detected_areas.length > 0 ||
            quality.uaru_compliance.tagnames_over_max.length > 0 ||
            quality.uaru_compliance.non_whitelisted_units.length > 0) && (
            <div className="mt-2.5 flex flex-wrap items-center gap-2 text-[11px]">
              {quality.uaru_compliance.detected_areas.map((area) => (
                <span
                  key={area}
                  className="rounded bg-slate-100 px-2 py-0.5 text-slate-600 dark:bg-slate-800 dark:text-slate-300"
                >
                  {tr(lang, "Área", "Area")} {area}
                </span>
              ))}
              {quality.uaru_compliance.tagnames_over_max.length > 0 && (
                <span className="rounded bg-amber-500/15 px-2 py-0.5 text-amber-700 dark:text-amber-300">
                  {tr(
                    lang,
                    `${quality.uaru_compliance.tagnames_over_max.length} tag(s) > 16 caracteres`,
                    `${quality.uaru_compliance.tagnames_over_max.length} tag(s) > 16 chars`
                  )}
                </span>
              )}
              {quality.uaru_compliance.non_whitelisted_units.length > 0 && (
                <span className="rounded bg-amber-500/15 px-2 py-0.5 text-amber-700 dark:text-amber-300">
                  {tr(lang, "Unidades fora da whitelist UARU", "Units outside UARU whitelist")}:{" "}
                  {quality.uaru_compliance.non_whitelisted_units.join(", ")}
                </span>
              )}
            </div>
          )}
        </div>
      )}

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

      {activeTarget && !isExperionTarget && exportCount === 0 && (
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
