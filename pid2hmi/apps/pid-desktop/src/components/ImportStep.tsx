import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  AlertTriangle,
  CheckCircle2,
  ChevronDown,
  ChevronUp,
  Cpu,
  Database,
  FilePlus2,
  SlidersHorizontal,
  Sparkles,
  Undo2,
  UploadCloud,
} from "lucide-react";
import { isTauriRuntime } from "../api";
import type { ActiveNav, AppSnapshot, PipelineProgress, VlmConfigInput } from "../types";
import { tr, type Lang } from "../i18n";

interface ImportStepProps {
  snapshot: AppSnapshot;
  busy: boolean;
  dragOver: boolean;
  lang: Lang;
  vlmEndpoint: string;
  onSetVlmEndpoint: (v: string) => void;
  vlmModel: string;
  onSetVlmModel: (v: string) => void;
  vlmApiKey: string;
  onSetVlmApiKey: (v: string) => void;
  vlmRequireCompleteTiles: boolean;
  onSetVlmRequireCompleteTiles: (v: boolean) => void;
  pdfiumDir: string;
  onSetPdfiumDir: (v: string) => void;
  onRunVlmExtraction: (
    vlmConfig: VlmConfigInput,
    vlmConsentAcknowledged: boolean,
    pdfiumDir: string | null
  ) => Promise<boolean>;
  onPickAny: () => void;
  onLoadSampleDemo: () => Promise<void>;
  onUndo: () => void;
  onToggleSettings: (
    autoAssign: boolean,
    isaHeuristic: boolean,
    autoAcceptResolved: boolean,
    expandMultiple: boolean
  ) => void;
  onNavigate: (nav: ActiveNav) => void;
}

function isLoopbackEndpoint(url: string): boolean {
  const low = url.trim().toLowerCase();
  return (
    low.startsWith("http://localhost") ||
    low.startsWith("https://localhost") ||
    low.startsWith("http://127.0.0.1") ||
    low.startsWith("https://127.0.0.1") ||
    low.startsWith("http://[::1]") ||
    low.startsWith("https://[::1]")
  );
}

export function ImportStep({
  snapshot,
  busy,
  dragOver,
  lang,
  vlmEndpoint,
  onSetVlmEndpoint,
  vlmModel,
  onSetVlmModel,
  vlmApiKey,
  onSetVlmApiKey,
  vlmRequireCompleteTiles,
  onSetVlmRequireCompleteTiles,
  pdfiumDir,
  onSetPdfiumDir,
  onRunVlmExtraction,
  onPickAny,
  onLoadSampleDemo,
  onUndo,
  onToggleSettings,
  onNavigate,
}: ImportStepProps) {
  const [showAdvanced, setShowAdvanced] = useState(false);
  const [showVlmPanel, setShowVlmPanel] = useState(false);
  const [showVlmConsent, setShowVlmConsent] = useState(false);
  const [vlmProgress, setVlmProgress] = useState<PipelineProgress | null>(null);
  const { quality } = snapshot;
  const hasLoaded = quality.total > 0 || snapshot.has_experion_model || snapshot.preview.has_source_preview;
  const supportsVlmSource =
    snapshot.preview.source_kind === "pdf_document" ||
    snapshot.preview.source_kind === "raster_image";
  const vlmEndpointTrimmed = vlmEndpoint.trim();
  const vlmReady =
    Boolean(vlmEndpointTrimmed) &&
    (Boolean(vlmApiKey.trim()) || isLoopbackEndpoint(vlmEndpointTrimmed));

  useEffect(() => {
    setVlmProgress(null);
  }, [snapshot.source_revision]);

  useEffect(() => {
    if (!showVlmConsent) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") setShowVlmConsent(false);
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [showVlmConsent]);

  useEffect(() => {
    if (!isTauriRuntime()) return;
    let disposed = false;
    let unlisten: (() => void) | undefined;
    void listen<PipelineProgress>("pid2hmi://pipeline-progress", (event) => {
      if (!disposed) setVlmProgress(event.payload);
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

  const executeVlmExtraction = async () => {
    setVlmProgress({
      stage: "ingest",
      percent: 8,
      message: tr(
        lang,
        "Preparando recortes HD do P&ID para extração VLM antes da Etapa 2...",
        "Preparing HD P&ID tiles for VLM extraction before Step 2..."
      ),
    });
    const ok = await onRunVlmExtraction(
      {
        endpoint_url: vlmEndpointTrimmed,
        api_key: vlmApiKey.trim(),
        model: vlmModel.trim() || "gpt-4o",
        timeout_secs: 90,
        require_complete_tiles: vlmRequireCompleteTiles,
      },
      true,
      pdfiumDir.trim() || null
    );
    if (!ok) {
      setVlmProgress(null);
    }
  };

  return (
    <div className="mx-auto flex max-w-6xl flex-col space-y-6 px-6 py-7">
      {/* Step 1 Title & Subtitle */}
      <div>
        <h1 className="text-[23px] font-extrabold tracking-tight">
          {tr(lang, "Seus P&IDs, em um só lugar", "Your P&IDs, all in one place")}
        </h1>
        <p style={{ color: "var(--hmi-muted)" }} className="mt-1 text-[13px] leading-relaxed">
          {tr(
            lang,
            "PDF vetorial ou escaneado, DXF, DWG, imagens, planilhas Excel (.xlsx), registro HMI (.csv) e modelos/catálogos (.json). Os originais são preservados.",
            "Vector or scanned PDF, DXF, DWG, images, Excel tag sheets (.xlsx), HMI registry (.csv), and models/catalogs (.json). Originals are preserved."
          )}
        </p>
      </div>

      {/* Tactile Soft-3D Action Bar */}
      <div className="flex flex-wrap items-center gap-2.5">
        <button
          type="button"
          disabled={busy}
          onClick={onPickAny}
          title={tr(
            lang,
            "Selecionar um P&ID (PDF, DXF, DWG, imagem), planilha Excel (.xlsx), registro CSV ou catálogo JSON",
            "Select a P&ID (PDF, DXF, DWG, image), Excel sheet (.xlsx), CSV registry, or JSON catalog"
          )}
          className="hmi-btn hmi-btn-indigo h-10 px-5 text-xs"
        >
          <FilePlus2 className="h-4 w-4" />
          <span>{tr(lang, "Abrir P&ID / Arquivo", "Open P&ID / File")}</span>
        </button>

        <button
          type="button"
          disabled={busy}
          onClick={() => void onLoadSampleDemo()}
          title={tr(
            lang,
            "Carregar projeto de exemplo completo (bomba P-101A) com topologia e alarmes configurados",
            "Load complete sample project (pump P-101A) with configured topology and alarms"
          )}
          className="hmi-btn hmi-btn-teal h-10 px-5 text-xs"
        >
          <Sparkles className="h-4 w-4" />
          <span>{tr(lang, "Carregar Demo (P-101A)", "Load Demo (P-101A)")}</span>
        </button>

        <button
          type="button"
          onClick={() => onNavigate("tags")}
          title={tr(
            lang,
            "Abrir a Base Excel de tags para importar planilhas, baixar modelo padrão ou enriquecer o P&ID",
            "Open the Excel Tag Database to import spreadsheets, download the standard template, or enrich the P&ID"
          )}
          className="hmi-btn h-10 px-4 text-xs"
        >
          <Database className="h-3.5 w-3.5" style={{ color: "var(--hmi-teal)" }} />
          <span>
            {tr(lang, "Base Excel", "Excel DB")} ({snapshot.tag_db_count})
          </span>
        </button>

        <button
          type="button"
          disabled={busy || !snapshot.can_undo}
          onClick={onUndo}
          title={tr(
            lang,
            "Desfazer a última operação realizada no projeto atual",
            "Undo the last operation performed on the current project"
          )}
          className="hmi-btn h-10 px-4 text-xs"
        >
          <Undo2 className="h-3.5 w-3.5" />
          <span>{tr(lang, "Desfazer", "Undo")}</span>
        </button>

        <button
          type="button"
          onClick={() => setShowAdvanced((v) => !v)}
          title={tr(
            lang,
            "Exibir ou ocultar preferências automáticas de importação e atribuição ISA-5.1",
            "Show or hide automatic import and ISA-5.1 assignment preferences"
          )}
          className={`hmi-btn h-10 px-4 text-xs ${showAdvanced ? "hmi-btn-indigo" : ""}`}
        >
          <SlidersHorizontal className="h-3.5 w-3.5" />
          <span>{tr(lang, "Preferências", "Preferences")}</span>
          {showAdvanced ? <ChevronUp className="h-3.5 w-3.5" /> : <ChevronDown className="h-3.5 w-3.5" />}
        </button>
      </div>

      {/* Collapsible Neumorphic Preferences Drawer with Tactile Switches */}
      {showAdvanced && (
        <div className="hmi-panel grid grid-cols-1 gap-4 p-5 text-xs md:grid-cols-2">
          <label
            className="flex cursor-pointer items-center gap-3"
            title={tr(
              lang,
              "Aplica automaticamente a Base Excel, o Registro CSV e regras ISA-5.1 logo após abrir um P&ID",
              "Automatically applies the Excel DB, CSV Registry, and ISA-5.1 rules right after opening a P&ID"
            )}
          >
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
              className="neu-switch"
            />
            <span className="font-medium">
              {tr(
                lang,
                "Atribuir função HMI e unidade automaticamente ao importar",
                "Auto-assign HMI function & unit on import"
              )}
            </span>
          </label>

          <label
            className="flex cursor-pointer items-center gap-3"
            title={tr(
              lang,
              "Deduz a função HMI padrão (ex.: PIT→PI, TIT→TI) quando o tag não constar na Base Excel ou Registro CSV",
              "Infers default HMI function (e.g. PIT→PI, TIT→TI) when the tag is not found in the Excel DB or CSV Registry"
            )}
          >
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
              className="neu-switch"
            />
            <span className="font-medium">
              {tr(
                lang,
                "Usar heurística ISA-5.1 (PIT→PI, TIT→TI, FIT→FI, LIT→LI)",
                "Use ISA-5.1 heuristic (PIT→PI, TIT→TI, FIT→FI, LIT→LI)"
              )}
            </span>
          </label>

          <label
            className="flex cursor-pointer items-center gap-3"
            title={tr(
              lang,
              "Aprova automaticamente tags que tiverem função e unidade resolvidas sem conflitos durante a importação",
              "Automatically approves tags whose function and unit resolve cleanly without conflicts during import"
            )}
          >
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
              className="neu-switch"
            />
            <span className="font-medium">
              {tr(
                lang,
                "Marcar tags resolvidos automaticamente como Prontos",
                "Auto-mark resolved tags as Ready"
              )}
            </span>
          </label>

          <label
            className="flex cursor-pointer items-center gap-3"
            title={tr(
              lang,
              "Quando um tag possui mais de um par função/unidade no Registro CSV, gera uma entrada para cada combinação",
              "When a tag has multiple function/unit pairs in the CSV Registry, creates an entry for each combination"
            )}
          >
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
              className="neu-switch"
            />
            <span className="font-medium">
              {tr(
                lang,
                "Expandir múltiplos pares função/unidade do Registro CSV",
                "Expand multiple CSV Registry function/unit pairs"
              )}
            </span>
          </label>
        </div>
      )}

      {/* Sculpted Concave Dropzone + Extruded Active Workspace Card */}
      <div className="grid grid-cols-1 gap-6 lg:grid-cols-12">
        {/* Concave Neumorphic Dropzone Cradle */}
        <div
          onClick={() => !busy && onPickAny()}
          role="button"
          tabIndex={0}
          title={tr(
            lang,
            "Clique para escolher um arquivo ou arraste e solte um P&ID / planilha Excel nesta área",
            "Click to browse for a file or drag and drop a P&ID / Excel workbook onto this area"
          )}
          onKeyDown={(e) => {
            if ((e.key === "Enter" || e.key === " ") && !busy) onPickAny();
          }}
          className={`neu-dropzone group flex cursor-pointer flex-col items-center justify-center px-8 py-14 text-center ${
            dragOver ? "neu-dropzone-active" : ""
          } ${hasLoaded ? "lg:col-span-7" : "lg:col-span-12"}`}
        >
          <div
            style={{ color: "var(--hmi-teal)" }}
            className="neu-icon-orb flex h-16 w-16 items-center justify-center transition group-hover:scale-105"
          >
            <UploadCloud className="h-7 w-7" />
          </div>

          <h2 className="mt-5 text-[16px] font-bold tracking-tight">
            {dragOver
              ? tr(lang, "Solte para processar imediatamente", "Drop to process immediately")
              : tr(
                  lang,
                  "Arraste seu P&ID, planilha Excel, CSV ou JSON aqui",
                  "Drag & drop your P&ID, Excel sheet, CSV, or JSON here"
                )}
          </h2>

          <p style={{ color: "var(--hmi-muted)" }} className="mt-2 max-w-lg text-xs leading-relaxed">
            {tr(
              lang,
              "Aceita PDF, DXF, DWG, imagem escaneada (PNG/JPG/TIFF/BMP/WebP), planilha Excel (.xlsx), registro HMI (.csv) e catálogo/modelo (.json). Saídas exclusivas AVEVA PI Vision em SVG, PNG e JPG.",
              "Accepts PDF, DXF, DWG, scanned image (PNG/JPG/TIFF/BMP/WebP), Excel sheet (.xlsx), HMI registry (.csv), and catalog/model (.json). Exclusive AVEVA PI Vision outputs in SVG, PNG, and JPG."
            )}
          </p>

          <div className="mt-6 flex flex-wrap items-center justify-center gap-2.5 text-[11px]">
            <span className="neu-badge px-3 py-1 font-semibold" style={{ color: "var(--hmi-muted)" }}>
              <CheckCircle2 style={{ color: "var(--hmi-emerald)" }} className="h-3.5 w-3.5" />
              {tr(lang, "ISA-5.1 + Experion PKS", "ISA-5.1 + Experion PKS")}
            </span>
            <span className="neu-badge px-3 py-1 font-semibold" style={{ color: "var(--hmi-muted)" }}>
              <CheckCircle2 style={{ color: "var(--hmi-emerald)" }} className="h-3.5 w-3.5" />
              {snapshot.catalog.units.length} {tr(lang, "unidades embutidas", "built-in units")}
            </span>
            <span className="neu-badge px-3 py-1 font-semibold" style={{ color: "var(--hmi-muted)" }}>
              <CheckCircle2 style={{ color: "var(--hmi-emerald)" }} className="h-3.5 w-3.5" />
              {tr(lang, "SVG ≤ 2 MB · PNG · JPG", "SVG ≤ 2 MB · PNG · JPG")}
            </span>
          </div>
        </div>

        {/* Extruded Active Workspace Card */}
        {hasLoaded && (
          <div className="hmi-panel relative flex flex-col justify-between p-6 lg:col-span-5">
            <span
              style={{ background: "var(--hmi-teal-grad)" }}
              className="absolute right-5 top-5 flex h-8 w-8 items-center justify-center rounded-full text-white shadow-md"
              title={tr(lang, "Projeto carregado", "Project loaded")}
            >
              <CheckCircle2 className="h-4 w-4" />
            </span>

            <div>
              <div
                style={{ color: "var(--hmi-teal)" }}
                className="text-[11px] font-extrabold uppercase tracking-wider"
              >
                {tr(lang, "Tela ativa no workspace", "Active workspace display")}
              </div>
              <div className="mt-1.5 pr-10 text-base font-extrabold tracking-tight">
                {snapshot.project.name || tr(lang, "Projeto sem nome", "Untitled project")}
              </div>
              <div style={{ color: "var(--hmi-muted)" }} className="mt-1 text-xs">
                {snapshot.has_experion_model
                  ? tr(lang, "Modelo semântico Experion PKS ativo", "Active Experion PKS semantic model")
                  : `${tr(lang, "Origem", "Source")}: ${
                      snapshot.preview.source_kind === "pdf_document"
                        ? "PDF"
                        : snapshot.preview.source_kind === "cad_vector"
                          ? "CAD (DXF/DWG)"
                          : snapshot.preview.source_kind === "raster_image"
                            ? tr(lang, "Imagem", "Image")
                            : tr(lang, "Sem arquivo de origem", "No source file")
                    }`}
              </div>

              <div className="mt-5 grid grid-cols-3 gap-3">
                <div className="hmi-subtle p-3 text-center">
                  <div style={{ color: "var(--hmi-muted)" }} className="text-[10px] font-bold uppercase">
                    {tr(lang, "Total", "Total")}
                  </div>
                  <div className="font-mono-tech mt-1 text-lg font-extrabold">{quality.total}</div>
                </div>
                <div className="hmi-subtle p-3 text-center">
                  <div style={{ color: "var(--hmi-muted)" }} className="text-[10px] font-bold uppercase">
                    {tr(lang, "Prontos", "Ready")}
                  </div>
                  <div
                    style={{ color: "var(--hmi-emerald)" }}
                    className="font-mono-tech mt-1 text-lg font-extrabold"
                  >
                    {quality.accepted}
                  </div>
                </div>
                <div className="hmi-subtle p-3 text-center">
                  <div style={{ color: "var(--hmi-muted)" }} className="text-[10px] font-bold uppercase">
                    {tr(lang, "Revisar", "Review")}
                  </div>
                  <div
                    style={{ color: quality.pending > 0 ? "var(--hmi-warning)" : "var(--hmi-teal)" }}
                    className="font-mono-tech mt-1 text-lg font-extrabold"
                  >
                    {quality.pending}
                  </div>
                </div>
              </div>
            </div>

            <div className="mt-6 flex flex-wrap gap-2.5">
              <button
                type="button"
                onClick={() => onNavigate("review")}
                title={tr(lang, "Ir para a Etapa 2 para revisar tags, unidades, segurança e vínculos", "Go to Step 2 to review tags, units, safety, and attachments")}
                className="hmi-btn hmi-btn-indigo h-9 flex-1 px-3.5 text-xs"
              >
                {tr(lang, "2. Revisar tags", "2. Review tags")}
              </button>
              <button
                type="button"
                onClick={() => onNavigate("preview")}
                title={tr(lang, "Ir para a Etapa 3 para inspecionar a prévia 4K Experion PKS e o QA Gate", "Go to Step 3 to inspect the 4K Experion PKS preview and QA Gate")}
                className="hmi-btn hmi-btn-violet h-9 flex-1 px-3.5 text-xs"
              >
                {tr(lang, "3. Prévia 4K", "3. 4K Preview")}
              </button>
            </div>
          </div>
        )}
      </div>

      {/* Optional Step-1 VLM Assisted Extraction (runs BEFORE Step 2 Review — AUD-C09) */}
      {supportsVlmSource && (
        <div className="hmi-panel space-y-4 p-5 text-xs">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="flex items-center gap-2.5">
              <span className="neu-icon-orb h-9 w-9" style={{ color: "var(--hmi-violet)" }}>
                <Cpu className="h-4 w-4" />
              </span>
              <div>
                <div className="text-xs font-extrabold">
                  {tr(
                    lang,
                    "Extração Assistida por IA Visual — VLM (Opcional, antes da Revisão)",
                    "Vision AI Assisted Extraction — VLM (Optional, before Review)"
                  )}
                </div>
                <p style={{ color: "var(--hmi-muted)" }} className="mt-0.5 text-[11px]">
                  {tr(
                    lang,
                    "Roda na Etapa 1 sobre o PDF/imagem importado e carrega o resultado na Etapa 2 para revisão humana antes de exportar. Suporta HTTPS remoto ou Ollama local (localhost sem API key).",
                    "Runs in Step 1 on the imported PDF/image and loads the result into Step 2 for human review before export. Supports remote HTTPS or local Ollama (localhost without API key)."
                  )}
                </p>
              </div>
            </div>
            <button
              type="button"
              onClick={() => setShowVlmPanel((v) => !v)}
              className={`hmi-btn h-8 px-3 text-[11.5px] ${showVlmPanel ? "hmi-btn-indigo" : ""}`}
            >
              <span>{tr(lang, "Configurar VLM", "Configure VLM")}</span>
              {showVlmPanel ? <ChevronUp className="h-3.5 w-3.5" /> : <ChevronDown className="h-3.5 w-3.5" />}
            </button>
          </div>

          {showVlmPanel && (
            <div style={{ borderTop: "1px solid var(--hmi-divider)" }} className="space-y-3.5 pt-4">
              <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
                <label className="block">
                  <span style={{ color: "var(--hmi-muted)" }} className="text-[10.5px] font-semibold">
                    {tr(lang, "Endpoint VLM (HTTPS ou localhost/Ollama)", "VLM Endpoint (HTTPS or localhost/Ollama)")}
                  </span>
                  <input
                    type="text"
                    value={vlmEndpoint}
                    onChange={(e) => onSetVlmEndpoint(e.target.value)}
                    placeholder="https://api.openai.com/v1/chat/completions"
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
                    onChange={(e) => onSetVlmModel(e.target.value)}
                    placeholder="gpt-4o / qwen2.5vl"
                    className="hmi-input mt-1 w-full px-3 py-1.5 text-[11.5px]"
                  />
                </label>
                <label className="block">
                  <span style={{ color: "var(--hmi-muted)" }} className="text-[10.5px] font-semibold">
                    {tr(
                      lang,
                      "API Key (opcional para localhost / Ollama)",
                      "API Key (optional for localhost / Ollama)"
                    )}
                  </span>
                  <input
                    type="password"
                    value={vlmApiKey}
                    onChange={(e) => onSetVlmApiKey(e.target.value)}
                    placeholder={tr(lang, "sk-... (vazio para localhost)", "sk-... (empty for localhost)")}
                    className="hmi-input mt-1 w-full px-3 py-1.5 text-[11.5px]"
                  />
                </label>
                <label className="block">
                  <span style={{ color: "var(--hmi-muted)" }} className="text-[10.5px] font-semibold">
                    {tr(lang, "Pasta pdfium.dll (opcional)", "pdfium.dll folder (optional)")}
                  </span>
                  <input
                    type="text"
                    value={pdfiumDir}
                    onChange={(e) => onSetPdfiumDir(e.target.value)}
                    placeholder="C:\PID2HMI\"
                    className="hmi-input mt-1 w-full px-3 py-1.5 text-[11.5px]"
                  />
                </label>
              </div>

              <div className="flex flex-wrap items-center justify-between gap-3">
                <label className="flex cursor-pointer items-center gap-2.5 text-[11px]">
                  <input
                    type="checkbox"
                    checked={vlmRequireCompleteTiles}
                    onChange={(e) => onSetVlmRequireCompleteTiles(e.target.checked)}
                    className="neu-switch"
                  />
                  <span>
                    {tr(
                      lang,
                      "Exigir 100% dos tiles sem falhas na extração VLM",
                      "Require 100% of VLM tiles to succeed without partial failure"
                    )}
                  </span>
                </label>

                <button
                  type="button"
                  disabled={busy || !vlmReady}
                  onClick={() => setShowVlmConsent(true)}
                  className="hmi-btn hmi-btn-violet h-9 px-4 text-xs"
                >
                  <Cpu className="h-3.5 w-3.5" />
                  <span>
                    {tr(lang, "Extrair P&ID com VLM → Etapa 2", "Extract P&ID with VLM → Step 2")}
                  </span>
                </button>
              </div>

              {vlmProgress && (
                <div className="hmi-subtle space-y-2 p-3.5">
                  <div className="flex items-center justify-between text-[11px]">
                    <span style={{ color: "var(--hmi-teal)" }} className="font-mono-tech font-bold">
                      [{vlmProgress.stage.toUpperCase()}] {vlmProgress.message}
                    </span>
                    <span className="font-mono-tech font-extrabold">{vlmProgress.percent}%</span>
                  </div>
                  <div className="neu-progress-track h-2 w-full">
                    <div
                      style={{ width: `${Math.min(100, Math.max(4, vlmProgress.percent))}%` }}
                      className="neu-progress-fill h-full transition-all duration-300"
                    />
                  </div>
                </div>
              )}
            </div>
          )}
        </div>
      )}

      {/* Explicit VLM External Transmission Consent Modal (SEG-02 / SEG-03) */}
      {showVlmConsent && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/65 p-4 backdrop-blur-xs"
          onClick={() => setShowVlmConsent(false)}
        >
          <div
            role="dialog"
            aria-modal="true"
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
                  "Ao continuar, o PID2HMI transmitirá recortes PNG em alta resolução do P&ID (incluindo legenda/carimbo) e dicas de texto vetorial para o endpoint abaixo, abrindo o resultado na Etapa 2 para revisão humana:",
                  "By continuing, PID2HMI will transmit high-resolution PNG tiles of the P&ID (including titleblock) and vector text hints to the endpoint below, opening the result in Step 2 for human review:"
                )}
              </p>
              <div className="hmi-subtle p-2.5 text-[11px]">
                <div style={{ color: "var(--hmi-muted)" }} className="font-bold uppercase">
                  {tr(lang, "Endpoint de destino", "Destination endpoint")}
                </div>
                <div className="font-mono-tech mt-0.5 break-all font-semibold">
                  {vlmEndpointTrimmed}
                </div>
              </div>
            </div>
            <div className="flex items-center justify-end gap-2 pt-1">
              <button
                type="button"
                onClick={() => setShowVlmConsent(false)}
                className="hmi-btn h-8 px-3.5 text-xs"
              >
                {tr(lang, "Cancelar (não enviar)", "Cancel (do not send)")}
              </button>
              <button
                type="button"
                disabled={busy}
                onClick={() => {
                  setShowVlmConsent(false);
                  void executeVlmExtraction();
                }}
                className="hmi-btn hmi-btn-teal h-8 px-4 text-xs"
              >
                {tr(lang, "Confirmar envio ao VLM", "Confirm VLM transmission")}
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
