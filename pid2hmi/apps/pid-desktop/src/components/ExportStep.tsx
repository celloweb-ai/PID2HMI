import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  AlertTriangle,
  CheckCircle2,
  Copy,
  Download,
  FileOutput,
  Settings2,
  ShieldAlert,
  Sparkles,
} from "lucide-react";
import { api, isTauriRuntime } from "../api";
import type {
  ActiveNav,
  AppSnapshot,
  ExportTarget,
  ExportTargetInfo,
  ExportValidationReport,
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
    vlmConsentAcknowledged: boolean,
    pdfiumDir: string | null
  ) => Promise<boolean>;
  onLoadSampleDemo: () => Promise<void>;
  onConfirmTopology?: () => Promise<void>;
  onConfirmPendingSafety?: () => Promise<void>;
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
  onConfirmTopology,
  onConfirmPendingSafety,
  onNavigate,
  busy,
  lang,
}: ExportStepProps) {
  const [selectedTarget, setSelectedTarget] = useState<ExportTarget>("experion_4k_pivision_zip");
  const [showVlmPanel, setShowVlmPanel] = useState(false);
  const [vlmEndpoint, setVlmEndpoint] = useState("https://api.openai.com/v1/chat/completions");
  const [vlmModel, setVlmModel] = useState("gpt-4o");
  const [vlmApiKey, setVlmApiKey] = useState("");
  const [requireCompleteTiles, setRequireCompleteTiles] = useState(true);
  const [showVlmConsent, setShowVlmConsent] = useState(false);
  const [pdfiumDir, setPdfiumDir] = useState("");
  const [progress, setProgress] = useState<PipelineProgress | null>(null);
  const [qaReport, setQaReport] = useState<ExportValidationReport | null>(null);
  const [qaLoading, setQaLoading] = useState(false);
  const [qaCopied, setQaCopied] = useState(false);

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
  const selectedFormatLabel =
    SHORT_FORMAT_LABEL[selectedTarget] ??
    (activeTarget
      ? lang === "pt"
        ? activeTarget.label_pt
        : activeTarget.label_en
      : selectedTarget);

  useEffect(() => {
    if (targets.length > 0 && !targets.some((t) => t.id === selectedTarget)) {
      setSelectedTarget(targets[0].id);
    }
  }, [targets, selectedTarget]);
  const structuralPending = acceptedOnly ? quality.structural_pending_count : 0;
  const exportCount = acceptedOnly
    ? quality.accepted + structuralPending
    : Math.max(0, quality.total - quality.rejected);
  const hasExportableContent = snapshot.has_experion_model || exportCount > 0;
  const vlmConfigured = Boolean(vlmApiKey.trim() && vlmEndpoint.trim());

  const safeStem = snapshot.resolved_export_stem || "Experion_HMI";

  // Pre-flight QA Gate check so blocking violations are visible BEFORE clicking Export
  useEffect(() => {
    if (!isTauriRuntime() || !hasExportableContent) {
      setQaReport(null);
      setQaLoading(false);
      return;
    }
    let cancelled = false;
    setQaLoading(true);
    void api
      .renderExperion4kPreview(false, acceptedOnly)
      .then((dto) => {
        if (!cancelled) setQaReport(dto.qa_report);
      })
      .catch(() => {
        if (!cancelled) setQaReport(null);
      })
      .finally(() => {
        if (!cancelled) setQaLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [
    hasExportableContent,
    acceptedOnly,
    snapshot.source_revision,
    snapshot.topology_confidence,
    quality.accepted,
    quality.pending,
    quality.rejected,
    quality.total,
  ]);

  const blockingCount = qaReport?.blocking_violations.length ?? 0;
  const qaWarningCount = qaReport?.warnings.length ?? 0;
  const totalAlertCount = blockingCount + quality.unit_conflicts.length;

  const copyQaReport = () => {
    if (!qaReport) return;
    const lines = [
      `PID2HMI QA Gate Report — ${snapshot.project.name || safeStem}`,
      `Blocking violations (${qaReport.blocking_violations.length}):`,
      ...qaReport.blocking_violations.map(
        (v, i) => `  ${i + 1}. [${v.kind}] ${v.subject}: ${v.message}`
      ),
      ...(qaReport.warnings.length > 0
        ? [
            `Warnings (${qaReport.warnings.length}):`,
            ...qaReport.warnings.map((w, i) => `  ${i + 1}. ${w}`),
          ]
        : []),
    ];
    void navigator.clipboard?.writeText(lines.join("\n")).then(() => {
      setQaCopied(true);
      setTimeout(() => setQaCopied(false), 2000);
    });
  };

  const executeExperionPipeline = async (vlmConsentAcknowledged: boolean) => {
    setProgress({
      stage: "ingest",
      percent: 5,
      message: tr(
        lang,
        "Iniciando pipeline Experion PKS 4K (SVG, PNG e JPG para AVEVA PI Vision)...",
        "Starting Experion PKS 4K pipeline (SVG, PNG & JPG for AVEVA PI Vision)..."
      ),
    });
    const vlmCfg: VlmConfigInput | null = vlmConfigured
      ? {
          endpoint_url: vlmEndpoint.trim(),
          api_key: vlmApiKey.trim(),
          model: vlmModel.trim() || "gpt-4o",
          timeout_secs: 90,
          require_complete_tiles: requireCompleteTiles,
        }
      : null;
    const completed = await onExportExperionZip(
      acceptedOnly,
      vlmCfg,
      vlmConsentAcknowledged,
      pdfiumDir.trim() || null
    );
    if (!completed) {
      setProgress(null);
    }
  };

  const triggerExperionPipeline = () => {
    if (vlmConfigured) {
      setShowVlmConsent(true);
      return;
    }
    void executeExperionPipeline(false);
  };

  const handlePrimaryExport = () => {
    if (selectedTarget === "experion_4k_pivision_zip") {
      triggerExperionPipeline();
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
      {/* Explicit VLM External Transmission Consent Modal (SEG-02 / SEG-03) */}
      {showVlmConsent && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/65 p-4 backdrop-blur-xs"
          onClick={() => setShowVlmConsent(false)}
        >
          <div
            className="hmi-panel w-full max-w-lg space-y-4 p-5 shadow-2xl"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-center gap-2 text-sm font-bold text-[var(--hmi-warning)]">
              <AlertTriangle className="h-4 w-4 shrink-0" />
              <span>
                {tr(
                  lang,
                  "Confirmar envio de dados do P&ID ao endpoint VLM",
                  "Confirm P&ID data transmission to VLM endpoint"
                )}
              </span>
            </div>
            <div className="space-y-2 text-xs leading-relaxed">
              <p>
                {tr(
                  lang,
                  "Ao continuar, o PID2HMI transmitirá os seguintes dados do documento de origem para extração assistida:",
                  "By continuing, PID2HMI will transmit the following source document data for assisted extraction:"
                )}
              </p>
              <ul
                style={{ color: "var(--hmi-muted)" }}
                className="list-disc space-y-1 pl-5 text-[11.5px]"
              >
                <li>
                  {tr(
                    lang,
                    "Recortes PNG em alta resolução do P&ID (incluindo legenda/carimbo).",
                    "High-resolution PNG tiles of the P&ID (including titleblock)."
                  )}
                </li>
                <li>
                  {tr(
                    lang,
                    "Dicas de texto vetorial extraídas do PDF/DXF.",
                    "Vector text hints extracted from the PDF/DXF."
                  )}
                </li>
              </ul>
              <div className="hmi-subtle p-2.5 text-[11px]">
                <div style={{ color: "var(--hmi-muted)" }} className="font-bold uppercase">
                  {tr(lang, "Endpoint de destino", "Destination endpoint")}
                </div>
                <div className="font-mono-tech mt-0.5 break-all font-semibold">{vlmEndpoint}</div>
              </div>
            </div>
            <div className="flex items-center justify-end gap-2 pt-1">
              <button
                type="button"
                onClick={() => setShowVlmConsent(false)}
                title={tr(lang, "Fechar sem enviar dados ao endpoint VLM", "Close without sending data to VLM endpoint")}
                className="hmi-btn h-8 px-3.5 text-xs"
              >
                {tr(lang, "Cancelar (não enviar)", "Cancel (do not send)")}
              </button>
              <button
                type="button"
                disabled={busy}
                onClick={() => {
                  setShowVlmConsent(false);
                  void executeExperionPipeline(true);
                }}
                title={tr(lang, "Autorizar o envio dos recortes do P&ID ao endpoint VLM configurado", "Authorize sending P&ID tiles to the configured VLM endpoint")}
                className="hmi-btn hmi-btn-teal h-8 px-4 text-xs"
              >
                {tr(lang, "Confirmar envio ao VLM", "Confirm VLM transmission")}
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Left Configuration Rail */}
      <aside
        style={{
          backgroundColor: "var(--hmi-bg)",
          borderRight: "1px solid var(--hmi-divider)",
        }}
        className="w-full shrink-0 space-y-5 overflow-y-auto p-5 lg:w-80"
      >
        <div className="hmi-panel space-y-4 p-5 text-xs">
          <div style={{ color: "var(--hmi-teal)" }} className="text-[12px] font-extrabold uppercase tracking-wider">
            {tr(lang, "Saída", "Output")}
          </div>

          <div className="space-y-2.5">
            <div className="flex items-center gap-1.5 font-semibold">
              <span>{tr(lang, "Escopo de tags", "Tag scope")}</span>
              <span
                className="hmi-help-tip"
                title={tr(
                  lang,
                  "Quando marcado, exporta tags aprovados na Revisão (e equipamentos/elementos primários estruturais pendentes; válvulas exigem aprovação explícita).",
                  "When checked, exports tags approved in Review (plus pending structural equipment/primary elements; valves require explicit approval)."
                )}
              >
                ?
              </span>
            </div>
            <label
              className="flex cursor-pointer items-center gap-2.5"
              title={tr(
                lang,
                "Alternar entre exportar apenas tags aprovados (+ estruturais pendentes) ou todos os tags não rejeitados",
                "Toggle between exporting only approved tags (+ pending structural items) or all non-rejected tags"
              )}
            >
              <input
                type="checkbox"
                checked={acceptedOnly}
                onChange={(e) => onSetAcceptedOnly(e.target.checked)}
                className="neu-switch"
              />
              <span className="font-medium">{tr(lang, "Somente tags aceitos", "Accepted tags only")}</span>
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

          <div className="flex flex-col gap-2.5 pt-1">
            <button
              type="button"
              disabled={busy}
              onClick={() => void onLoadSampleDemo()}
              title={tr(
                lang,
                "Carregar o projeto de demonstração P-101A pré-validado para testar o fluxo de exportação",
                "Load the pre-validated P-101A demo project to test the export workflow"
              )}
              className="hmi-btn h-9 w-full px-3 text-[11.5px]"
            >
              <Sparkles style={{ color: "var(--hmi-warning)" }} className="h-3.5 w-3.5" />
              <span>{tr(lang, "Carregar Demo (P-101A)", "Load Demo (P-101A)")}</span>
            </button>
            <button
              type="button"
              onClick={() => setShowVlmPanel((v) => !v)}
              title={tr(
                lang,
                "Configurar endpoint de IA visual (VLM) opcional e caminho local da biblioteca pdfium.dll",
                "Configure optional Vision Language Model (VLM) endpoint and local pdfium.dll folder"
              )}
              className={`hmi-btn h-9 w-full px-3 text-[11.5px] ${showVlmPanel ? "hmi-btn-indigo" : ""}`}
            >
              <Settings2 className="h-3.5 w-3.5" />
              <span>{tr(lang, "VLM / PDFium (Opcional)", "VLM / PDFium (Optional)")}</span>
            </button>
          </div>

          {showVlmPanel && (
            <div style={{ borderTop: "1px solid var(--hmi-divider)" }} className="space-y-2.5 pt-3.5">
              <label className="block">
                <span style={{ color: "var(--hmi-muted)" }} className="text-[10.5px] font-semibold">
                  {tr(lang, "Endpoint VLM (HTTPS ou localhost)", "VLM Endpoint (HTTPS or localhost)")}
                </span>
                <input
                  type="text"
                  value={vlmEndpoint}
                  onChange={(e) => setVlmEndpoint(e.target.value)}
                  className="hmi-input mt-1 w-full px-3 py-1.5 text-[11.5px]"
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
                  className="hmi-input mt-1 w-full px-3 py-1.5 text-[11.5px]"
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
                  className="hmi-input mt-1 w-full px-3 py-1.5 text-[11.5px]"
                />
              </label>
              <label className="flex cursor-pointer items-center gap-2.5 pt-1 text-[11px]">
                <input
                  type="checkbox"
                  checked={requireCompleteTiles}
                  onChange={(e) => setRequireCompleteTiles(e.target.checked)}
                  className="neu-switch"
                />
                <span>
                  {tr(lang, "Bloquear exportação se algum tile VLM falhar", "Block export if any VLM tile fails")}
                </span>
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
                  className="hmi-input mt-1 w-full px-3 py-1.5 text-[11.5px]"
                />
              </label>
            </div>
          )}
        </div>

        {/* Batch / Export Summary Recessed Card */}
        <div className="hmi-subtle space-y-2 p-4 text-xs">
          <div
            style={{ color: "var(--hmi-teal)" }}
            className="text-[10.5px] font-extrabold uppercase tracking-wider"
          >
            {tr(lang, "RESUMO DA EXPORTAÇÃO", "EXPORT SUMMARY")}
          </div>
          <div className="font-bold">
            {exportCount} {tr(lang, "de", "of")} {quality.total}{" "}
            {tr(lang, "tags no escopo", "tags in scope")}
          </div>
          {structuralPending > 0 && (
            <div style={{ color: "var(--hmi-warning)" }} className="text-[11px] font-medium">
              {tr(
                lang,
                `Inclui ${structuralPending} equipamento(s)/válvula(s) estrutural(is) pendente(s) para manter o contexto do processo.`,
                `Includes ${structuralPending} pending structural equipment/valve tag(s) to preserve process context.`
              )}
            </div>
          )}
          <p style={{ color: "var(--hmi-muted)" }} className="text-[11px] leading-relaxed">
            {tr(
              lang,
              "Gera fundos estáticos em SVG, PNG e JPG com caixas vazias reservadas para posicionamento manual de valores e status no AVEVA PI Vision. Verifique o relatório de colisões residuais após cada exportação.",
              "Generates static SVG, PNG, and JPG backgrounds with empty boxes reserved for manual live value and status placement in AVEVA PI Vision. Review the residual collision audit after each export."
            )}
          </p>
        </div>
      </aside>

      {/* Right Main Export Area */}
      <div className="flex-1 overflow-y-auto p-6">
        <div className="mx-auto max-w-4xl space-y-6">
          {/* Header + Primary Export CTA */}
          <div className="flex flex-wrap items-end justify-between gap-4">
            <div>
              <h1 className="text-[23px] font-extrabold tracking-tight">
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
              title={
                blockingCount > 0
                  ? tr(
                      lang,
                      `A exportação está bloqueada por ${blockingCount} violação(ões) do QA Gate — veja os detalhes abaixo`,
                      `Export is blocked by ${blockingCount} QA Gate violation(s) — see details below`
                    )
                  : tr(
                      lang,
                      `Gerar e salvar a saída selecionada (${selectedFormatLabel}) em disco`,
                      `Generate and save the selected output (${selectedFormatLabel}) to disk`
                    )
              }
              className="hmi-btn hmi-btn-teal h-11 px-6 text-xs"
            >
              <Download className="h-4 w-4" />
              <span>
                {selectedTarget === "experion_4k_pivision_zip"
                  ? tr(lang, "Exportar Pacote (.zip)", "Export Bundle (.zip)")
                  : tr(lang, `Exportar ${selectedFormatLabel}`, `Export ${selectedFormatLabel}`)}
              </span>
            </button>
          </div>

          {/* 4 Extruded Neumorphic KPI Tiles */}
          <div className="grid grid-cols-2 gap-4 md:grid-cols-4">
            <div
              className="hmi-panel p-4"
              title={tr(
                lang,
                "Quantidade total de tags incluídos no escopo atual de exportação",
                "Total number of tags included in the current export scope"
              )}
            >
              <div
                style={{ color: "var(--hmi-muted)" }}
                className="text-[10.5px] font-bold uppercase tracking-wider"
              >
                {tr(lang, "TAGS NO ESCOPO", "TAGS IN SCOPE")}
              </div>
              <div
                style={{ color: "var(--hmi-teal)" }}
                className="font-mono-tech mt-1.5 text-2xl font-extrabold"
              >
                {exportCount}
              </div>
            </div>

            <div
              className="hmi-panel p-4"
              title={tr(
                lang,
                "Resolução base em pixels do formato de saída selecionado",
                "Base pixel resolution of the selected output format"
              )}
            >
              <div
                style={{ color: "var(--hmi-muted)" }}
                className="text-[10.5px] font-bold uppercase tracking-wider"
              >
                {tr(lang, "RESOLUÇÃO BASE", "BASE RESOLUTION")}
              </div>
              <div
                style={{ color: "var(--hmi-teal)" }}
                className="font-mono-tech mt-1.5 text-xl font-extrabold"
              >
                {selectedTarget.includes("3072") ? "3072 × 1806" : "3840 × 2160"}
              </div>
            </div>

            <div
              className="hmi-panel p-4"
              title={
                blockingCount > 0
                  ? tr(
                      lang,
                      `${blockingCount} violação(ões) bloqueante(s) no QA Gate e ${quality.unit_conflicts.length} conflito(s) de unidade`,
                      `${blockingCount} blocking QA Gate violation(s) and ${quality.unit_conflicts.length} unit conflict(s)`
                    )
                  : tr(
                      lang,
                      `0 bloqueios no QA Gate · ${quality.unit_conflicts.length} conflito(s) de unidade · ${qaWarningCount} aviso(s)`,
                      `0 QA Gate blockers · ${quality.unit_conflicts.length} unit conflict(s) · ${qaWarningCount} warning(s)`
                    )
              }
            >
              <div
                style={{ color: "var(--hmi-muted)" }}
                className="text-[10.5px] font-bold uppercase tracking-wider"
              >
                {tr(lang, "ALERTAS QA", "QA ALERTS")}
              </div>
              <div className="font-mono-tech mt-1.5 flex items-center justify-between text-xl font-extrabold">
                <span
                  style={{
                    color:
                      blockingCount > 0
                        ? "var(--hmi-danger)"
                        : totalAlertCount === 0 && qaWarningCount === 0
                          ? "var(--hmi-emerald)"
                          : "var(--hmi-warning)",
                  }}
                  className="inline-flex items-center gap-1.5"
                >
                  {blockingCount > 0 ? (
                    <ShieldAlert className="h-5 w-5" />
                  ) : totalAlertCount === 0 && qaWarningCount === 0 ? (
                    <CheckCircle2 className="h-5 w-5" />
                  ) : (
                    <AlertTriangle className="h-5 w-5" />
                  )}
                  {qaLoading ? "…" : blockingCount > 0 ? blockingCount : totalAlertCount}
                </span>
                {quality.unit_conflicts.length > 0 && (
                  <button
                    type="button"
                    onClick={() => onNavigate("tools")}
                    title={tr(
                      lang,
                      "Abrir aba Qualidade para inspecionar conflitos de unidade",
                      "Open Quality tab to inspect unit conflicts"
                    )}
                    style={{ color: "var(--hmi-teal)" }}
                    className="text-[11px] font-semibold hover:underline"
                  >
                    {tr(lang, "Auditar", "Audit")}
                  </button>
                )}
              </div>
            </div>

            <div
              className="hmi-panel p-4"
              title={tr(
                lang,
                "Formato de saída atualmente selecionado para exportação",
                "Currently selected output format for export"
              )}
            >
              <div
                style={{ color: "var(--hmi-muted)" }}
                className="text-[10.5px] font-bold uppercase tracking-wider"
              >
                {tr(lang, "FORMATO", "FORMAT")}
              </div>
              <div
                style={{ color: "var(--hmi-teal)" }}
                className="mt-1.5 truncate text-base font-extrabold"
              >
                {selectedFormatLabel}
              </div>
            </div>
          </div>

          {/* Pre-flight QA Gate Blocking Violations Panel */}
          {qaReport && !qaReport.passed && (
            <div
              style={{
                backgroundColor: "var(--hmi-danger-soft)",
                borderColor: "var(--hmi-danger)",
                color: "var(--hmi-danger)",
              }}
              className="space-y-3 rounded-2xl border p-4 text-xs"
            >
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex items-center gap-2 font-bold">
                  <ShieldAlert className="h-4 w-4 shrink-0" />
                  <span>
                    {tr(
                      lang,
                      `Exportação bloqueada pelo QA Gate (${qaReport.blocking_violations.length} violação(ões) bloqueante(s))`,
                      `Export blocked by QA Gate (${qaReport.blocking_violations.length} blocking violation(s))`
                    )}
                  </span>
                </div>
                <div className="flex flex-wrap items-center gap-2">
                  <button
                    type="button"
                    onClick={copyQaReport}
                    title={tr(
                      lang,
                      "Copiar lista completa de violações do QA Gate para a área de transferência",
                      "Copy full list of QA Gate violations to clipboard"
                    )}
                    className="hmi-btn h-7 px-2.5 text-[11px]"
                  >
                    <Copy className="h-3 w-3" />
                    <span>
                      {qaCopied
                        ? tr(lang, "Copiado!", "Copied!")
                        : tr(lang, "Copiar relatório", "Copy report")}
                    </span>
                  </button>
                  <button
                    type="button"
                    onClick={() => onNavigate("review")}
                    title={tr(
                      lang,
                      "Voltar à etapa de revisão de tags para corrigir limites, unidades ou vínculos",
                      "Return to tag review step to fix limits, units, or attachments"
                    )}
                    className="hmi-btn h-7 px-2.5 text-[11px]"
                  >
                    {tr(lang, "2. Revisar tags", "2. Review tags")}
                  </button>
                  <button
                    type="button"
                    onClick={() => onNavigate("preview")}
                    title={tr(
                      lang,
                      "Abrir prévia 4K para inspecionar colisões geométricas e topologia",
                      "Open 4K preview to inspect geometric collisions and topology"
                    )}
                    className="hmi-btn h-7 px-2.5 text-[11px]"
                  >
                    {tr(lang, "3. Prévia 4K", "3. 4K Preview")}
                  </button>
                </div>
              </div>

              {(() => {
                const byKind = new Map<string, number>();
                for (const v of qaReport.blocking_violations) {
                  byKind.set(v.kind, (byKind.get(v.kind) ?? 0) + 1);
                }
                return (
                  <div className="flex flex-wrap gap-1.5 font-mono-tech text-[11px]">
                    {Array.from(byKind.entries()).map(([kind, count]) => (
                      <span
                        key={kind}
                        style={{
                          backgroundColor: "var(--hmi-panel)",
                          borderColor: "var(--hmi-danger)",
                        }}
                        className="rounded-full border px-2.5 py-0.5 font-bold"
                      >
                        {kind}: {count}
                      </span>
                    ))}
                  </div>
                );
              })()}

              <ul className="max-h-40 space-y-1 overflow-y-auto pr-1 font-mono-tech text-[11px]">
                {qaReport.blocking_violations.slice(0, 25).map((v, i) => (
                  <li key={i} className="leading-snug">
                    • <strong>[{v.kind}]</strong> {v.subject}: {v.message}
                  </li>
                ))}
                {qaReport.blocking_violations.length > 25 && (
                  <li className="italic opacity-80">
                    {tr(
                      lang,
                      `… e mais ${qaReport.blocking_violations.length - 25} violação(ões). Use "Copiar relatório" para ver todas.`,
                      `… and ${qaReport.blocking_violations.length - 25} more violation(s). Click "Copy report" to see all.`
                    )}
                  </li>
                )}
              </ul>
            </div>
          )}

          {/* Non-blocking QA Gate Warnings Strip */}
          {qaReport && qaReport.passed && qaReport.warnings.length > 0 && (
            <div
              style={{
                backgroundColor: "var(--hmi-warning-soft)",
                borderColor: "var(--hmi-warning)",
                color: "var(--hmi-warning)",
              }}
              className="space-y-1.5 rounded-2xl border px-4 py-3 text-xs"
            >
              <div className="flex items-center gap-2 font-bold">
                <AlertTriangle className="h-4 w-4 shrink-0" />
                <span>
                  {tr(
                    lang,
                    `Avisos não bloqueantes do QA Gate (${qaReport.warnings.length})`,
                    `Non-blocking QA Gate warnings (${qaReport.warnings.length})`
                  )}
                </span>
              </div>
              <ul className="max-h-24 space-y-0.5 overflow-y-auto font-mono-tech text-[11px]">
                {qaReport.warnings.map((w, i) => (
                  <li key={i}>• {w}</li>
                ))}
              </ul>
            </div>
          )}

          {/* Live 6-Stage Async Progress Bar (Neumorphic Recessed Groove) */}
          {progress && (
            <div className="hmi-panel space-y-2.5 p-5">
              <div className="flex items-center justify-between text-xs">
                <span
                  style={{ color: "var(--hmi-teal)" }}
                  className="font-mono-tech font-bold"
                >
                  [{progress.stage.toUpperCase()}] {progress.message}
                </span>
                <span className="font-mono-tech font-extrabold">{progress.percent}%</span>
              </div>
              <div className="neu-progress-track h-2.5 w-full">
                <div
                  style={{
                    width: `${Math.min(100, Math.max(4, progress.percent))}%`,
                  }}
                  className="neu-progress-fill h-full transition-all duration-300"
                />
              </div>
            </div>
          )}

          {/* Tactile Soft-3D Output Format Cards */}
          <div className="space-y-3">
            <div className="flex items-center gap-1.5">
              <span
                style={{ color: "var(--hmi-teal)" }}
                className="text-[11px] font-extrabold uppercase tracking-wider"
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

            <div className="grid grid-cols-1 gap-3.5 md:grid-cols-2">
              {targets.map((t) => {
                const isSelected = t.id === selectedTarget;
                return (
                  <button
                    key={t.id}
                    type="button"
                    onClick={() => setSelectedTarget(t.id)}
                    title={lang === "pt" ? t.note_pt : t.note_en}
                    className={`flex cursor-pointer items-start gap-3.5 p-4 text-left ${
                      isSelected ? "neu-select-card-active" : "neu-select-card"
                    }`}
                  >
                    <div
                      style={
                        isSelected
                          ? { background: "var(--hmi-teal-grad)", color: "#ffffff" }
                          : { color: "var(--hmi-muted)" }
                      }
                      className={`mt-0.5 flex h-9 w-9 shrink-0 items-center justify-center rounded-full ${
                        isSelected ? "shadow-md" : "neu-icon-orb"
                      }`}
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

          {/* Package Contents Preview Recessed Box */}
          <div className="hmi-subtle space-y-2 p-4">
            <div
              style={{ color: "var(--hmi-teal)" }}
              className="text-[10.5px] font-extrabold uppercase tracking-wider"
            >
              {tr(lang, "CONTEÚDO DO PACOTE", "PACKAGE CONTENTS")}
            </div>
            <div className="font-mono-tech space-y-1 text-[11.5px]">
              {packagePreviewLines.map((line) => (
                <div key={line}>{line}</div>
              ))}
            </div>
          </div>

          {/* Experion PKS / ISA-101 Profile Check & Topology Verification Strip */}
          {quality.hmi_compliance && (() => {
            const hc = quality.hmi_compliance;
            const hasData = hc.data_bound_objects > 0;
            const profileClean =
              hasData &&
              hc.compliant &&
              hc.missing_eu_count === 0 &&
              quality.unit_conflicts.length === 0;
            const topoConfirmed = snapshot.topology_confidence === "confirmed";
            return (
              <div className="hmi-subtle space-y-2 px-4 py-3 text-xs">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex flex-wrap items-center gap-2">
                    <span
                      style={{
                        backgroundColor: !hasData
                          ? "var(--hmi-panel)"
                          : profileClean
                            ? "var(--hmi-success-bg)"
                            : "var(--hmi-warning-soft)",
                        color: !hasData
                          ? "var(--hmi-muted)"
                          : profileClean
                            ? "var(--hmi-emerald)"
                            : "var(--hmi-warning)",
                      }}
                      className="rounded-full px-2.5 py-0.5 text-[11px] font-bold"
                    >
                      {!hasData
                        ? tr(lang, "Sem tags avaliados", "No tags evaluated")
                        : profileClean
                          ? tr(
                              lang,
                              "Perfil QA verificado (checagens automáticas)",
                              "QA profile passed (automated checks)"
                            )
                          : tr(lang, "Pendências no perfil QA", "QA profile attention")}
                    </span>
                    <span
                      style={{
                        backgroundColor: topoConfirmed
                          ? "var(--hmi-success-bg)"
                          : "var(--hmi-warning-soft)",
                        color: topoConfirmed ? "var(--hmi-emerald)" : "var(--hmi-warning)",
                      }}
                      className="rounded-full px-2.5 py-0.5 text-[11px] font-bold"
                    >
                      {tr(lang, "Topologia", "Topology")}:{" "}
                      {topoConfirmed
                        ? tr(lang, "Confirmada", "Confirmed")
                        : tr(lang, "Não verificada", "Unverified")}
                    </span>
                    <span style={{ color: "var(--hmi-muted)" }} className="font-mono-tech text-[11px]">
                      {hc.document_number} v{hc.revision} · ASM Silver #C0C0C0
                    </span>
                  </div>
                  <div
                    style={{ color: "var(--hmi-muted)" }}
                    className="font-mono-tech flex flex-wrap items-center gap-3 text-[11px]"
                  >
                    <span>
                      {tr(lang, "Dados", "Bound")}: {hc.data_bound_objects}/
                      {hc.max_data_bound_objects}
                    </span>
                    <span>
                      {tr(lang, "Objetos", "Objects")}: {hc.estimated_total_objects}/
                      {hc.max_total_objects}
                    </span>
                  </div>
                </div>
                {!topoConfirmed && onConfirmTopology && hasExportableContent && (
                  <div className="flex flex-wrap items-center justify-between gap-2 pt-1 text-[11px]">
                    <span style={{ color: "var(--hmi-muted)" }}>
                      {tr(
                        lang,
                        "A topologia só passa a confirmada após revisão humana explícita.",
                        "Topology becomes confirmed only after explicit human review."
                      )}
                    </span>
                    <button
                      type="button"
                      disabled={busy}
                      onClick={() => void onConfirmTopology()}
                      title={tr(
                        lang,
                        "Registrar revisão humana e marcar a topologia do processo como confirmada",
                        "Record human review and mark process topology as confirmed"
                      )}
                      className="hmi-btn hmi-btn-teal h-7 px-2.5 text-[11px]"
                    >
                      {tr(lang, "Confirmar Topologia", "Confirm Topology")}
                    </button>
                  </div>
                )}
                {onConfirmPendingSafety && hasExportableContent && (() => {
                  const pendingSafety = snapshot.project.instruments.filter(
                    (i) =>
                      i.decision !== "rejected" &&
                      i.safety?.confirmation === "suggested_pending" &&
                      Boolean(i.safety?.suggested_function)
                  ).length;
                  if (pendingSafety === 0) return null;
                  return (
                    <div className="flex flex-wrap items-center justify-between gap-2 pt-1 text-[11px]">
                      <span style={{ color: "var(--hmi-warning)" }}>
                        {tr(
                          lang,
                          `${pendingSafety} sugestão(ões) de segurança PSD/ESD/F&G detectada(s) aguardando confirmação humana para exibição na tela.`,
                          `${pendingSafety} PSD/ESD/F&G safety suggestion(s) awaiting human confirmation to render on screen.`
                        )}
                      </span>
                      <button
                        type="button"
                        disabled={busy}
                        onClick={() => void onConfirmPendingSafety()}
                        title={tr(
                          lang,
                          "Confirmar manualmente os sinais de segurança PSD/ESD/F&G detectados no P&ID",
                          "Manually confirm PSD/ESD/F&G safety signals detected on the P&ID"
                        )}
                        className="hmi-btn hmi-btn-emerald h-7 px-2.5 text-[11px]"
                      >
                        {tr(
                          lang,
                          `Confirmar PSD/ESD (${pendingSafety})`,
                          `Confirm PSD/ESD (${pendingSafety})`
                        )}
                      </button>
                    </div>
                  );
                })()}
              </div>
            );
          })()}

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
