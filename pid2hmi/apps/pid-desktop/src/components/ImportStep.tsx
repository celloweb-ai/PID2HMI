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
                  : `${tr(lang, "Origem", "Source")}: ${snapshot.preview.source_kind.toUpperCase()}`}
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
    </div>
  );
}
