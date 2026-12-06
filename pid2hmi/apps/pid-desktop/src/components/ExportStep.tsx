import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  AlertTriangle,
  CheckCircle2,
  Download,
  FileOutput,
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
  acceptedOnly: boolean;
  onSetAcceptedOnly: (v: boolean) => void;
  onExport: (target: ExportTarget, acceptedOnly: boolean) => Promise<void>;
  onExportExperionZip: (
    acceptedOnly: boolean,
    vlmConfig: VlmConfigInput | null,
    pdfiumDir: string | null
  ) => Promise<boolean>;
  onLoadSampleDemo: () => Promise<void>;
  onNavigate: (nav: ActiveNav) => void;
  busy: boolean;
  lang: Lang;
}

const SHORT_FORMAT_LABEL: Record<ExportTarget, string> = {
  experion_4k_pivision_zip: "ZIP (SVG+PNG+JPG)",
  experion_4k_svg: "SVG 4K",
  pi_vision_3072_png: "PNG 3072×1806",
  experion_4k_png: "PNG 4K",
  pi_vision_3072_jpg: "JPG 3072×1806",
  experion_4k_jpg: "JPG 4K",
};

export function ExportStep({
  snapshot,
  targets,
  acceptedOnly,
  onSetAcceptedOnly,
  onExport,
  onExportExperionZip,
  onLoadSampleDemo,
  onNavigate,
  busy,
  lang,
}: ExportStepProps) {
  const [selectedTarget, setSelectedTarget] = useState<ExportTarget>("experion_4k_pivision_zip");
  const [showVlmPanel, setShowVlmPanel] = useState(false);
  const [vlmEndpoint, setVlmEndpoint] = useState("https://api.openai.com/v1/chat/completions");
  const [vlmModel, setVlmModel] = useState("gpt-4o");
  const [vlmApiKey, setVlmApiKey] = useState("");
  const [pdfiumDir, setPdfiumDir] = useState("");
  const [progress, setProgress] = useState<PipelineProgress | null>(null);

  useEffect(() => {
    setProgress(null);
  }, [snapshot.source_revision, selectedTarget]);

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
  const exportCount = acceptedOnly
    ? quality.accepted
    : Math.max(0, quality.total - quality.rejected);
  const hasExportableContent = snapshot.has_experion_model || exportCount > 0;

  const safeStem = (snapshot.project.name || "Experion_HMI")
    .replace(/[^a-zA-Z0-9_-]+/g, "_")
    .replace(/^_+|_+$/g, "")
    .slice(0, 40) || "Experion_HMI";

  const triggerExperionPipeline = async () => {
    setProgress({
      stage: "ingest",
      percent: 5,
      message: tr(
        lang,
        "Iniciando pipeline Experion PKS 4K (SVG, PNG e JPG para AVEVA PI Vision)...",
        "Starting Experion PKS 4K pipeline (SVG, PNG & JPG for AVEVA PI Vision)..."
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

  const handlePrimaryExport = () => {
    if (selectedTarget === "experion_4k_pivision_zip") {
      void triggerExperionPipeline();
    } else {
      void onExport(selectedTarget, acceptedOnly);
    }
  };

  const packagePreviewLines: string[] =
    selectedTarget === "experion_4k_pivision_zip"
      ? [
          `${safeStem}_Experion_4K.svg  (3840×2160 · ≤ 2 MB · 9 camadas)`,
          `${safeStem}_Experion_3072x1806.png  (Lossless RGB8 · escala 0.8)`,
          `${safeStem}_Experion_4K.png  (Lossless RGB8 · 3840×2160)`,
          `${safeStem}_Experion_3072x1806.jpg  (RGB8 Q=96 · 3072×1806)`,
          `${safeStem}_Experion_4K.jpg  (RGB8 Q=96 · 3840×2160)`,
          `${safeStem}_overlay_map.json  (coordenadas dos boxes vazios PI Vision)`,
        ]
      : selectedTarget === "experion_4k_svg"
        ? [`${safeStem}_Experion_4K.svg  (3840×2160 · ≤ 2 MB · 9 camadas)`]
        : selectedTarget === "pi_vision_3072_png"
          ? [`${safeStem}_Experion_3072x1806.png  (Lossless RGB8 · #C0C0C0)`]
          : selectedTarget === "experion_4k_png"
            ? [`${safeStem}_Experion_4K.png  (Lossless RGB8 · 3840×2160)`]
            : selectedTarget === "pi_vision_3072_jpg"
              ? [`${safeStem}_Experion_3072x1806.jpg  (RGB8 Q=96 · #C0C0C0)`]
              : [`${safeStem}_Experion_4K.jpg  (RGB8 Q=96 · 3840×2160)`];

  return (
    <div className="flex h-full min-h-0 flex-col overflow-y-auto lg:flex-row lg:overflow-hidden">
      {/* Left Configuration Rail (1:1 with HMI-Migration-Tool step4_export.png) */}
      <aside
        style={{
          backgroundColor: "var(--hmi-panel)",
          borderRight: "1px solid var(--hmi-border)",
        }}
        className="w-full shrink-0 space-y-4 overflow-y-auto p-4 lg:w-80"
      >
        <div className="hmi-subtle space-y-3.5 p-4 text-xs">
          <div style={{ color: "var(--hmi-teal)" }} className="text-[12px] font-bold">
            {tr(lang, "Saída", "Output")}
          </div>

          <div className="space-y-2">
            <div className="flex items-center gap-1.5 font-semibold">
              <span>{tr(lang, "Escopo de tags", "Tag scope")}</span>
              <span
                className="hmi-help-tip"
                title={tr(
                  lang,
                  "Quando marcado, exporta apenas instrumentos aprovados na Revisão.",
                  "When checked, exports only instruments approved in Review."
                )}
              >
                ?
              </span>
            </div>
            <label className="flex cursor-pointer items-center gap-2">
              <input
                type="checkbox"
                checked={acceptedOnly}
                onChange={(e) => onSetAcceptedOnly(e.target.checked)}
                className="h-4 w-4 rounded accent-[var(--hmi-teal-btn)]"
              />
              <span>{tr(lang, "Somente tags aceitos", "Accepted tags only")}</span>
            </label>
          </div>

          <div className="space-y-1.5">
            <div className="flex items-center gap-1.5 font-semibold">
              <span>{tr(lang, "Padrão de fundo", "Background standard")}</span>
              <span
                className="hmi-help-tip"
                title={tr(
                  lang,
                  "Fundo estático ASM Silver #C0C0C0 com caixas de PV/status vazias para inserção manual dos valores no AVEVA PI Vision.",
                  "Static ASM Silver #C0C0C0 background with empty PV/status boxes for manual value placement in AVEVA PI Vision."
                )}
              >
                ?
              </span>
            </div>
            <p style={{ color: "var(--hmi-muted)" }} className="text-[11px] leading-relaxed">
              {tr(
                lang,
                "Para máxima nitidez em textos pequenos e linhas, prefira SVG 4K (≤ 2 MB) ou PNG sem perdas. JPG Q=96 gera arquivos mais leves.",
                "For sharpest small text and crisp lines, prefer 4K SVG (≤ 2 MB) or lossless PNG. JPG Q=96 produces smaller files."
              )}
            </p>
          </div>

          <div className="flex flex-col gap-2 pt-1">
            <button
              type="button"
              disabled={busy}
              onClick={() => void onLoadSampleDemo()}
              className="hmi-btn h-8 w-full px-3 text-[11.5px]"
            >
              <Sparkles style={{ color: "var(--hmi-warning)" }} className="h-3.5 w-3.5" />
              <span>{tr(lang, "Carregar Demo (P-101A)", "Load Demo (P-101A)")}</span>
            </button>
            <button
              type="button"
              onClick={() => setShowVlmPanel((v) => !v)}
              className="hmi-btn h-8 w-full px-3 text-[11.5px]"
            >
              <Settings2 className="h-3.5 w-3.5" />
              <span>{tr(lang, "VLM / PDFium (Opcional)", "VLM / PDFium (Optional)")}</span>
            </button>
          </div>

          {showVlmPanel && (
            <div className="space-y-2 border-t border-[var(--hmi-border)] pt-3">
              <label className="block">
                <span style={{ color: "var(--hmi-muted)" }} className="text-[10.5px] font-semibold">
                  {tr(lang, "Endpoint VLM (OpenAI-compat)", "VLM Endpoint")}
                </span>
                <input
                  type="text"
                  value={vlmEndpoint}
                  onChange={(e) => setVlmEndpoint(e.target.value)}
                  className="hmi-input mt-1 w-full px-2.5 py-1.5 text-[11.5px]"
                />
              </label>
              <label className="block">
                <span style={{ color: "var(--hmi-muted)" }} className="text-[10.5px] font-semibold">
                  {tr(lang, "Modelo VLM", "VLM Model")}
                </span>
                <input
                  type="text"
                  value={vlmModel}
                  onChange={(e) => setVlmModel(e.target.value)}
                  className="hmi-input mt-1 w-full px-2.5 py-1.5 text-[11.5px]"
                />
              </label>
              <label className="block">
                <span style={{ color: "var(--hmi-muted)" }} className="text-[10.5px] font-semibold">
                  {tr(lang, "API Key (vazio = offline)", "API Key (empty = offline)")}
                </span>
                <input
                  type="password"
                  value={vlmApiKey}
                  onChange={(e) => setVlmApiKey(e.target.value)}
                  placeholder="sk-..."
                  className="hmi-input mt-1 w-full px-2.5 py-1.5 text-[11.5px]"
                />
              </label>
              <label className="block">
                <span style={{ color: "var(--hmi-muted)" }} className="text-[10.5px] font-semibold">
                  {tr(lang, "Pasta pdfium.dll (opcional)", "pdfium.dll folder (optional)")}
                </span>
                <input
                  type="text"
                  value={pdfiumDir}
                  onChange={(e) => setPdfiumDir(e.target.value)}
                  placeholder="C:\PID2HMI\"
                  className="hmi-input mt-1 w-full px-2.5 py-1.5 text-[11.5px]"
                />
              </label>
            </div>
          )}
        </div>

        {/* Batch / Export Summary Box (matching step4_export.png bottom-left card) */}
        <div className="hmi-subtle space-y-2 p-4 text-xs">
          <div
            style={{ color: "var(--hmi-teal)" }}
            className="text-[10.5px] font-bold uppercase tracking-wider"
          >
            {tr(lang, "RESUMO DA EXPORTAÇÃO", "EXPORT SUMMARY")}
          </div>
          <div className="font-semibold">
            {exportCount} {tr(lang, "de", "of")} {quality.total}{" "}
            {tr(lang, "tags no escopo", "tags in scope")}
          </div>
          <p style={{ color: "var(--hmi-muted)" }} className="text-[11px] leading-relaxed">
            {tr(
              lang,
              "Todas as saídas são 100% compatíveis com fundo de tela estático no AVEVA PI Vision (SVG, PNG e JPG) com caixas vazias para posicionamento manual dos valores.",
              "All outputs are 100% compatible with AVEVA PI Vision static display backgrounds (SVG, PNG, and JPG) with empty boxes for manual live value placement."
            )}
          </p>
        </div>
      </aside>

      {/* Right Main Export Area (1:1 with HMI-Migration-Tool step4_export.png) */}
      <div className="flex-1 overflow-y-auto p-6">
        <div className="mx-auto max-w-4xl space-y-5">
          {/* Header + Primary Export CTA */}
          <div className="flex flex-wrap items-end justify-between gap-4">
            <div>
              <h1 className="text-[22px] font-bold tracking-tight">
                {tr(lang, "Pronto para o AVEVA PI Vision", "Ready for AVEVA PI Vision")}
              </h1>
              <p style={{ color: "var(--hmi-muted)" }} className="mt-1 text-[13px]">
                {tr(
                  lang,
                  "Um pacote ou arquivo individual Honeywell Experion PKS / ISA-101 em SVG, PNG ou JPG.",
                  "A complete bundle or standalone Honeywell Experion PKS / ISA-101 background in SVG, PNG, or JPG."
                )}
              </p>
            </div>

            <button
              type="button"
              disabled={busy || !hasExportableContent}
              onClick={handlePrimaryExport}
              className="hmi-btn hmi-btn-teal h-10 px-5 text-xs"
            >
              <Download className="h-4 w-4" />
              <span>
                {selectedTarget === "experion_4k_pivision_zip"
                  ? tr(lang, "Exportar Pacote (.zip)", "Export Bundle (.zip)")
                  : tr(lang, `Exportar ${SHORT_FORMAT_LABEL[selectedTarget]}`, `Export ${SHORT_FORMAT_LABEL[selectedTarget]}`)}
              </span>
            </button>
          </div>

          {/* 4 KPI Summary Cards Row (matching step4_export.png) */}
          <div className="grid grid-cols-2 gap-3 md:grid-cols-4">
            <div className="hmi-panel p-4">
              <div
                style={{ color: "var(--hmi-muted)" }}
                className="text-[10.5px] font-bold uppercase tracking-wider"
              >
                {tr(lang, "TAGS NO ESCOPO", "TAGS IN SCOPE")}
              </div>
              <div
                style={{ color: "var(--hmi-teal)" }}
                className="font-mono-tech mt-1.5 text-xl font-bold"
              >
                {exportCount}
              </div>
            </div>

            <div className="hmi-panel p-4">
              <div
                style={{ color: "var(--hmi-muted)" }}
                className="text-[10.5px] font-bold uppercase tracking-wider"
              >
                {tr(lang, "RESOLUÇÃO BASE", "BASE RESOLUTION")}
              </div>
              <div
                style={{ color: "var(--hmi-teal)" }}
                className="font-mono-tech mt-1.5 text-xl font-bold"
              >
                {selectedTarget.includes("3072") ? "3072 × 1806" : "3840 × 2160"}
              </div>
            </div>

            <div className="hmi-panel p-4">
              <div
                style={{ color: "var(--hmi-muted)" }}
                className="text-[10.5px] font-bold uppercase tracking-wider"
              >
                {tr(lang, "ALERTAS QA", "QA ALERTS")}
              </div>
              <div className="font-mono-tech mt-1.5 flex items-center justify-between text-xl font-bold">
                <span
                  style={{
                    color:
                      quality.unit_conflicts.length === 0
                        ? "var(--hmi-emerald)"
                        : "var(--hmi-warning)",
                  }}
                  className="inline-flex items-center gap-1.5"
                >
                  {quality.unit_conflicts.length === 0 ? (
                    <CheckCircle2 className="h-5 w-5" />
                  ) : (
                    <AlertTriangle className="h-5 w-5" />
                  )}
                  {quality.unit_conflicts.length}
                </span>
                {quality.unit_conflicts.length > 0 && (
                  <button
                    type="button"
                    onClick={() => onNavigate("tools")}
                    style={{ color: "var(--hmi-teal)" }}
                    className="text-[11px] font-semibold hover:underline"
                  >
                    {tr(lang, "Auditar", "Audit")}
                  </button>
                )}
              </div>
            </div>

            <div className="hmi-panel p-4">
              <div
                style={{ color: "var(--hmi-muted)" }}
                className="text-[10.5px] font-bold uppercase tracking-wider"
              >
                {tr(lang, "FORMATO", "FORMAT")}
              </div>
              <div
                style={{ color: "var(--hmi-teal)" }}
                className="mt-1.5 truncate text-base font-bold"
              >
                {SHORT_FORMAT_LABEL[selectedTarget]}
              </div>
            </div>
          </div>

          {/* Live 6-Stage Async Progress Bar */}
          {progress && (
            <div className="hmi-panel space-y-2 p-4">
              <div className="flex items-center justify-between text-xs">
                <span
                  style={{ color: "var(--hmi-teal)" }}
                  className="font-mono-tech font-semibold"
                >
                  [{progress.stage.toUpperCase()}] {progress.message}
                </span>
                <span className="font-mono-tech font-bold">{progress.percent}%</span>
              </div>
              <div className="h-2 w-full overflow-hidden rounded-full bg-[var(--hmi-subtle)]">
                <div
                  style={{
                    width: `${Math.min(100, Math.max(4, progress.percent))}%`,
                    backgroundColor: "var(--hmi-teal-btn)",
                  }}
                  className="h-full rounded-full transition-all duration-300"
                />
              </div>
            </div>
          )}

          {/* Output Format Cards */}
          <div className="space-y-2.5">
            <div className="flex items-center gap-1.5">
              <span
                style={{ color: "var(--hmi-teal)" }}
                className="text-[11px] font-bold uppercase tracking-wider"
              >
                {tr(lang, "FORMATO DE SAÍDA (EXCLUSIVO AVEVA PI VISION)", "OUTPUT FORMAT (EXCLUSIVE AVEVA PI VISION)")}
              </span>
              <span
                className="hmi-help-tip"
                title={tr(
                  lang,
                  "Escolha o pacote .zip completo ou exporte individualmente em SVG, PNG ou JPG.",
                  "Pick the complete .zip bundle or export standalone SVG, PNG, or JPG."
                )}
              >
                ?
              </span>
            </div>

            <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
              {targets.map((t) => {
                const isSelected = t.id === selectedTarget;
                return (
                  <button
                    key={t.id}
                    type="button"
                    onClick={() => setSelectedTarget(t.id)}
                    style={{
                      backgroundColor: isSelected ? "var(--hmi-hover)" : "var(--hmi-panel)",
                      borderColor: isSelected ? "var(--hmi-teal)" : "var(--hmi-border)",
                    }}
                    className="flex items-start gap-3 rounded-xl border p-3.5 text-left transition hover:border-[var(--hmi-teal)]"
                  >
                    <div
                      style={{
                        backgroundColor: isSelected ? "var(--hmi-teal-btn)" : "var(--hmi-subtle)",
                        color: isSelected ? "#ffffff" : "var(--hmi-muted)",
                      }}
                      className="mt-0.5 flex h-8 w-8 shrink-0 items-center justify-center rounded-lg"
                    >
                      <FileOutput className="h-4 w-4" />
                    </div>
                    <div className="min-w-0 flex-1">
                      <div className="text-xs font-bold">
                        {lang === "pt" ? t.label_pt : t.label_en}
                      </div>
                      <p
                        style={{ color: "var(--hmi-muted)" }}
                        className="mt-1 text-[11px] leading-relaxed"
                      >
                        {lang === "pt" ? t.note_pt : t.note_en}
                      </p>
                    </div>
                  </button>
                );
              })}
            </div>
          </div>

          {/* Package Contents Preview Box (1:1 with step4_export.png "CONTEÚDO DO PACOTE") */}
          <div className="hmi-panel space-y-2 p-4">
            <div
              style={{ color: "var(--hmi-teal)" }}
              className="text-[10.5px] font-bold uppercase tracking-wider"
            >
              {tr(lang, "CONTEÚDO DO PACOTE", "PACKAGE CONTENTS")}
            </div>
            <div className="font-mono-tech space-y-1 text-[11.5px]">
              {packagePreviewLines.map((line) => (
                <div key={line}>{line}</div>
              ))}
            </div>
          </div>

          {/* Experion PKS / ISA-101 / ASM Compliance Strip */}
          {quality.hmi_compliance && (
            <div className="hmi-subtle flex flex-wrap items-center justify-between gap-2 px-4 py-3 text-xs">
              <div className="flex flex-wrap items-center gap-2">
                <span
                  style={{
                    backgroundColor: quality.hmi_compliance.compliant
                      ? "var(--hmi-success-bg)"
                      : "var(--hmi-warning-soft)",
                    color: quality.hmi_compliance.compliant
                      ? "var(--hmi-emerald)"
                      : "var(--hmi-warning)",
                  }}
                  className="rounded-full px-2.5 py-0.5 text-[11px] font-bold"
                >
                  {quality.hmi_compliance.compliant
                    ? tr(lang, "Conforme Experion PKS / ISA-101", "Experion PKS / ISA-101 Compliant")
                    : tr(lang, "Revisão QA Experion PKS", "Experion PKS QA Attention")}
                </span>
                <span style={{ color: "var(--hmi-muted)" }} className="font-mono-tech text-[11px]">
                  {quality.hmi_compliance.document_number} v{quality.hmi_compliance.revision} ·
                  ASM Silver #C0C0C0
                </span>
              </div>
              <div
                style={{ color: "var(--hmi-muted)" }}
                className="font-mono-tech flex flex-wrap items-center gap-3 text-[11px]"
              >
                <span>
                  {tr(lang, "Dados", "Bound")}: {quality.hmi_compliance.data_bound_objects}/
                  {quality.hmi_compliance.max_data_bound_objects}
                </span>
                <span>
                  {tr(lang, "Objetos", "Objects")}: {quality.hmi_compliance.estimated_total_objects}/
                  {quality.hmi_compliance.max_total_objects}
                </span>
              </div>
            </div>
          )}

          {activeTarget && !hasExportableContent && (
            <div
              style={{
                backgroundColor: "var(--hmi-warning-soft)",
                borderColor: "var(--hmi-warning)",
                color: "var(--hmi-warning)",
              }}
              className="rounded-xl border px-4 py-3 text-xs font-medium"
            >
              {tr(
                lang,
                "Nenhum tag pronto para exportar. Importe um P&ID (ou carregue a demonstração P-101A), aprove os tags na etapa 2 ou desmarque 'Somente tags aceitos'.",
                "No ready tags to export. Import a P&ID (or load the P-101A demo), approve tags in step 2, or uncheck 'Accepted tags only'."
              )}
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
