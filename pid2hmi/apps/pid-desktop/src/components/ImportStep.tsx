import { useState } from "react";
import {
  CheckCircle2,
  ChevronDown,
  ChevronUp,
  Database,
  FilePlus2,
  SlidersHorizontal,
  Sparkles,
  Undo2,
  UploadCloud,
} from "lucide-react";
import type { ActiveNav, AppSnapshot } from "../types";
import { tr, type Lang } from "../i18n";

interface ImportStepProps {
  snapshot: AppSnapshot;
  busy: boolean;
  dragOver: boolean;
  lang: Lang;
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

export function ImportStep({
  snapshot,
  busy,
  dragOver,
  lang,
  onPickAny,
  onLoadSampleDemo,
  onUndo,
  onToggleSettings,
  onNavigate,
}: ImportStepProps) {
  const [showAdvanced, setShowAdvanced] = useState(false);
  const { quality } = snapshot;
  const hasLoaded = quality.total > 0 || snapshot.has_experion_model || snapshot.preview.has_source_preview;

  return (
    <div className="mx-auto flex max-w-6xl flex-col space-y-5 px-6 py-6">
      {/* Exact HMI-Migration-Tool Step 1 Title & Subtitle */}
      <div>
        <h1 className="text-[22px] font-bold tracking-tight">
          {tr(lang, "Seus P&IDs, em um só lugar", "Your P&IDs, all in one place")}
        </h1>
        <p style={{ color: "var(--hmi-muted)" }} className="mt-1 text-[13px]">
          {tr(
            lang,
            "PDF vetorial ou escaneado, DXF, DWG, imagens, planilhas Excel (.xlsx), registro HMI (.csv) e modelos/catálogos (.json). Os originais são preservados.",
            "Vector or scanned PDF, DXF, DWG, images, Excel tag sheets (.xlsx), HMI registry (.csv), and models/catalogs (.json). Originals are preserved."
          )}
        </p>
      </div>

      {/* Exact HMI-Migration-Tool Horizontal Action Bar */}
      <div className="flex flex-wrap items-center gap-2">
        <button
          type="button"
          disabled={busy}
          onClick={onPickAny}
          className="hmi-btn hmi-btn-indigo h-9 px-4 text-xs"
        >
          <FilePlus2 className="h-4 w-4" />
          <span>{tr(lang, "+ Abrir P&ID / Arquivo", "+ Open P&ID / File")}</span>
        </button>

        <button
          type="button"
          disabled={busy}
          onClick={() => void onLoadSampleDemo()}
          className="hmi-btn hmi-btn-teal h-9 px-4 text-xs"
        >
          <Sparkles className="h-4 w-4" />
          <span>{tr(lang, "+ Carregar Demo (P-101A)", "+ Load Demo (P-101A)")}</span>
        </button>

        <button
          type="button"
          onClick={() => onNavigate("tags")}
          className="hmi-btn h-9 px-3.5 text-xs"
        >
          <Database className="h-3.5 w-3.5" />
          <span>
            {tr(lang, "Base Excel", "Excel DB")} ({snapshot.tag_db_count})
          </span>
        </button>

        <button
          type="button"
          disabled={busy || !snapshot.can_undo}
          onClick={onUndo}
          className="hmi-btn h-9 px-3.5 text-xs"
        >
          <Undo2 className="h-3.5 w-3.5" />
          <span>{tr(lang, "Desfazer", "Undo")}</span>
        </button>

        <button
          type="button"
          onClick={() => setShowAdvanced((v) => !v)}
          className="hmi-btn h-9 px-3.5 text-xs"
        >
          <SlidersHorizontal className="h-3.5 w-3.5" />
          <span>{tr(lang, "Preferências", "Preferences")}</span>
          {showAdvanced ? <ChevronUp className="h-3.5 w-3.5" /> : <ChevronDown className="h-3.5 w-3.5" />}
        </button>
      </div>

      {/* Collapsible Import Preferences Panel */}
      {showAdvanced && (
        <div className="hmi-subtle grid grid-cols-1 gap-3 p-4 text-xs md:grid-cols-2">
          <label className="flex cursor-pointer items-center gap-2.5">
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
              className="h-4 w-4 rounded accent-[var(--hmi-teal-btn)]"
            />
            <span>
              {tr(
                lang,
                "Atribuir função HMI e unidade automaticamente ao importar",
                "Auto-assign HMI function & unit on import"
              )}
            </span>
          </label>

          <label className="flex cursor-pointer items-center gap-2.5">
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
              className="h-4 w-4 rounded accent-[var(--hmi-teal-btn)] disabled:opacity-40"
            />
            <span>
              {tr(
                lang,
                "Usar heurística ISA-5.1 (PIT→PI, TIT→TI, FIT→FI, LIT→LI)",
                "Use ISA-5.1 heuristic (PIT→PI, TIT→TI, FIT→FI, LIT→LI)"
              )}
            </span>
          </label>

          <label className="flex cursor-pointer items-center gap-2.5">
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
              className="h-4 w-4 rounded accent-[var(--hmi-teal-btn)] disabled:opacity-40"
            />
            <span>
              {tr(
                lang,
                "Marcar tags resolvidos automaticamente como Prontos",
                "Auto-mark resolved tags as Ready"
              )}
            </span>
          </label>

          <label className="flex cursor-pointer items-center gap-2.5">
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
              className="h-4 w-4 rounded accent-[var(--hmi-teal-btn)] disabled:opacity-40"
            />
            <span>
              {tr(
                lang,
                "Expandir múltiplos pares função/unidade do Registro CSV",
                "Expand multiple CSV Registry function/unit pairs"
              )}
            </span>
          </label>
        </div>
      )}

      {/* Main Workspace Dropzone + Active Project Card */}
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-12">
        {/* Dropzone */}
        <div
          onClick={() => !busy && onPickAny()}
          role="button"
          tabIndex={0}
          onKeyDown={(e) => {
            if ((e.key === "Enter" || e.key === " ") && !busy) onPickAny();
          }}
          style={{
            backgroundColor: dragOver ? "var(--hmi-hover)" : "var(--hmi-panel)",
            borderColor: dragOver ? "var(--hmi-teal)" : "var(--hmi-border)",
          }}
          className={`group flex cursor-pointer flex-col items-center justify-center rounded-xl border-2 border-dashed px-8 py-12 text-center transition hover:border-[var(--hmi-teal)] ${
            hasLoaded ? "lg:col-span-7" : "lg:col-span-12"
          }`}
        >
          <div
            style={{
              backgroundColor: "var(--hmi-teal-soft)",
              color: "var(--hmi-teal)",
            }}
            className="flex h-14 w-14 items-center justify-center rounded-xl transition group-hover:scale-105"
          >
            <UploadCloud className="h-7 w-7" />
          </div>

          <h2 className="mt-4 text-[15px] font-bold">
            {dragOver
              ? tr(lang, "Solte para processar imediatamente", "Drop to process immediately")
              : tr(
                  lang,
                  "Arraste seu P&ID, planilha Excel, CSV ou JSON aqui",
                  "Drag & drop your P&ID, Excel sheet, CSV, or JSON here"
                )}
          </h2>

          <p style={{ color: "var(--hmi-muted)" }} className="mt-1.5 max-w-lg text-xs">
            {tr(
              lang,
              "Aceita PDF, DXF, DWG, imagem escaneada (PNG/JPG/TIFF/BMP/WebP), planilha Excel (.xlsx), registro HMI (.csv) e catálogo/modelo (.json). Saídas exclusivas AVEVA PI Vision em SVG, PNG e JPG.",
              "Accepts PDF, DXF, DWG, scanned image (PNG/JPG/TIFF/BMP/WebP), Excel sheet (.xlsx), HMI registry (.csv), and catalog/model (.json). Exclusive AVEVA PI Vision outputs in SVG, PNG, and JPG."
            )}
          </p>

          <div
            style={{ color: "var(--hmi-muted)" }}
            className="mt-5 flex flex-wrap items-center justify-center gap-x-5 gap-y-1.5 text-[11.5px]"
          >
            <span className="inline-flex items-center gap-1.5">
              <CheckCircle2 style={{ color: "var(--hmi-emerald)" }} className="h-3.5 w-3.5" />
              {tr(lang, "ISA-5.1 + Experion PKS", "ISA-5.1 + Experion PKS")}
            </span>
            <span className="inline-flex items-center gap-1.5">
              <CheckCircle2 style={{ color: "var(--hmi-emerald)" }} className="h-3.5 w-3.5" />
              {snapshot.catalog.units.length} {tr(lang, "unidades embutidas", "built-in units")}
            </span>
            <span className="inline-flex items-center gap-1.5">
              <CheckCircle2 style={{ color: "var(--hmi-emerald)" }} className="h-3.5 w-3.5" />
              {tr(lang, "SVG ≤ 2 MB · PNG · JPG", "SVG ≤ 2 MB · PNG · JPG")}
            </span>
          </div>
        </div>

        {/* Selected Active Document Card (matching step1_select.png teal-bordered card!) */}
        {hasLoaded && (
          <div
            style={{
              backgroundColor: "var(--hmi-panel)",
              border: "2px solid var(--hmi-teal)",
            }}
            className="relative flex flex-col justify-between rounded-xl p-5 lg:col-span-5"
          >
            <span
              style={{ backgroundColor: "var(--hmi-teal-btn)" }}
              className="absolute right-3.5 top-3.5 flex h-6 w-6 items-center justify-center rounded-full text-white"
              title={tr(lang, "Projeto carregado", "Project loaded")}
            >
              <CheckCircle2 className="h-4 w-4" />
            </span>

            <div>
              <div
                style={{ color: "var(--hmi-teal)" }}
                className="text-[11px] font-bold uppercase tracking-wider"
              >
                {tr(lang, "Tela ativa no workspace", "Active workspace display")}
              </div>
              <div className="mt-1 pr-8 text-base font-bold">
                {snapshot.project.name || tr(lang, "Projeto sem nome", "Untitled project")}
              </div>
              <div style={{ color: "var(--hmi-muted)" }} className="mt-1 text-xs">
                {snapshot.has_experion_model
                  ? tr(lang, "Modelo semântico Experion PKS ativo", "Active Experion PKS semantic model")
                  : `${tr(lang, "Origem", "Source")}: ${snapshot.preview.source_kind.toUpperCase()}`}
              </div>

              <div className="mt-4 grid grid-cols-3 gap-2">
                <div className="hmi-subtle p-2.5 text-center">
                  <div style={{ color: "var(--hmi-muted)" }} className="text-[10px] font-semibold uppercase">
                    {tr(lang, "Total", "Total")}
                  </div>
                  <div className="font-mono-tech mt-0.5 text-lg font-bold">{quality.total}</div>
                </div>
                <div className="hmi-subtle p-2.5 text-center">
                  <div style={{ color: "var(--hmi-muted)" }} className="text-[10px] font-semibold uppercase">
                    {tr(lang, "Prontos", "Ready")}
                  </div>
                  <div
                    style={{ color: "var(--hmi-emerald)" }}
                    className="font-mono-tech mt-0.5 text-lg font-bold"
                  >
                    {quality.accepted}
                  </div>
                </div>
                <div className="hmi-subtle p-2.5 text-center">
                  <div style={{ color: "var(--hmi-muted)" }} className="text-[10px] font-semibold uppercase">
                    {tr(lang, "Revisar", "Review")}
                  </div>
                  <div
                    style={{ color: quality.pending > 0 ? "var(--hmi-warning)" : "var(--hmi-teal)" }}
                    className="font-mono-tech mt-0.5 text-lg font-bold"
                  >
                    {quality.pending}
                  </div>
                </div>
              </div>
            </div>

            <div className="mt-4 flex flex-wrap gap-2">
              <button
                type="button"
                onClick={() => onNavigate("review")}
                className="hmi-btn hmi-btn-indigo h-8 flex-1 px-3 text-xs"
              >
                {tr(lang, "2. Revisar tags", "2. Review tags")}
              </button>
              <button
                type="button"
                onClick={() => onNavigate("preview")}
                className="hmi-btn hmi-btn-violet h-8 flex-1 px-3 text-xs"
              >
                {tr(lang, "3. Prévia 4K", "3. 4K Preview")}
              </button>
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
