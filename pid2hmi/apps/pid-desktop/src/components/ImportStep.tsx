import {
  ArrowRight,
  Database,
  FileCode2,
  FileSpreadsheet,
  FileText,
  ScanText,
  SlidersHorizontal,
  UploadCloud,
} from "lucide-react";
import type { ActiveNav, AppSnapshot } from "../types";
import { tr, type Lang } from "../i18n";

interface ImportStepProps {
  snapshot: AppSnapshot;
  busy: boolean;
  dragOver: boolean;
  lang: Lang;
  onImportCad: () => void;
  onImportPdf: () => void;
  onImportOcr: () => void;
  onToggleSettings: (autoAssign: boolean, isaHeuristic: boolean, expandMultiple: boolean) => void;
  onNavigate: (nav: ActiveNav) => void;
}

export function ImportStep({
  snapshot,
  busy,
  dragOver,
  lang,
  onImportCad,
  onImportPdf,
  onImportOcr,
  onToggleSettings,
  onNavigate,
}: ImportStepProps) {
  const ready = !busy && !snapshot.staged;

  return (
    <div className="mx-auto max-w-5xl space-y-6 p-6">
      {/* Page Intro */}
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="text-xl font-semibold tracking-tight text-slate-900 dark:text-slate-100">
            {tr(lang, "1. Importar Diagrama P&ID", "1. Import P&ID Diagram")}
          </h1>
          <p className="mt-1 text-sm text-slate-500 dark:text-slate-400">
            {tr(
              lang,
              "Escolha ou arraste um arquivo CAD, PDF ou imagem escaneada. O motor Rust extrai as tags e atribui automaticamente a função HMI e a unidade.",
              "Choose or drag a CAD, PDF, or scanned image file. The Rust engine extracts tags and automatically assigns HMI functions and engineering units."
            )}
          </p>
        </div>

        {snapshot.project.instruments.length > 0 && (
          <button
            type="button"
            onClick={() => onNavigate("review")}
            className="inline-flex items-center gap-1.5 rounded-lg border border-slate-200 bg-white px-3 py-1.5 text-xs font-medium text-slate-700 transition hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-900 dark:text-slate-200 dark:hover:bg-slate-800"
          >
            {tr(lang, "Continuar revisão atual", "Continue current review")}
            <ArrowRight className="h-3.5 w-3.5" />
          </button>
        )}
      </div>

      {/* Dropzone */}
      <div
        className={`flex flex-col items-center justify-center rounded-xl border-2 border-dashed px-6 py-8 text-center transition ${
          dragOver
            ? "border-sky-500 bg-sky-500/10"
            : "border-slate-300 bg-white/70 dark:border-slate-700/80 dark:bg-[#141c2b]/70"
        }`}
      >
        <div className="flex h-11 w-11 items-center justify-center rounded-full bg-sky-500/12 text-sky-600 dark:text-sky-400">
          <UploadCloud className="h-5 w-5" />
        </div>
        <p className="mt-3 text-sm font-medium text-slate-800 dark:text-slate-100">
          {dragOver
            ? tr(lang, "Solte o arquivo aqui para importar", "Drop the file here to import")
            : tr(
                lang,
                "Arraste e solte um PDF, DXF, DWG ou imagem P&ID aqui",
                "Drag & drop a PDF, DXF, DWG, or P&ID image here"
              )}
        </p>
        <p className="mt-1 text-xs text-slate-500 dark:text-slate-400">
          {tr(
            lang,
            "Ou selecione a origem abaixo · Até 64 MB por arquivo · Processamento 100% local",
            "Or pick a source below · Up to 64 MB per file · 100% local processing"
          )}
        </p>
      </div>

      {/* 3 Clean Source Cards */}
      <div className="grid grid-cols-1 gap-4 md:grid-cols-3">
        {/* CAD DXF / DWG */}
        <button
          type="button"
          disabled={!ready}
          onClick={onImportCad}
          className="group flex flex-col items-start rounded-xl border border-slate-200 bg-white p-5 text-left shadow-xs transition hover:border-sky-500/60 hover:shadow-md disabled:cursor-not-allowed disabled:opacity-50 dark:border-slate-800 dark:bg-[#141c2b] dark:hover:border-sky-500/50"
        >
          <div className="flex h-10 w-10 items-center justify-center rounded-lg bg-sky-500/12 text-sky-600 dark:text-sky-400">
            <FileCode2 className="h-5 w-5" />
          </div>
          <div className="mt-4 text-sm font-semibold text-slate-900 dark:text-slate-100">
            {tr(lang, "Arquivo CAD (DXF / DWG)", "CAD File (DXF / DWG)")}
          </div>
          <p className="mt-1 flex-1 text-xs leading-relaxed text-slate-500 dark:text-slate-400">
            {tr(
              lang,
              "Leitura nativa de DXF ASCII/Binário e DWG (R12–R2018+) com resolução de blocos e atributos.",
              "Native DXF ASCII/Binary & DWG (R12–R2018+) parsing with blocks and attribute resolution."
            )}
          </p>
          <span className="mt-4 inline-flex items-center gap-1 text-xs font-semibold text-sky-600 group-hover:translate-x-0.5 transition dark:text-sky-400">
            {tr(lang, "Selecionar DXF / DWG", "Choose DXF / DWG")}
            <ArrowRight className="h-3.5 w-3.5" />
          </span>
        </button>

        {/* PDF Vectorial */}
        <button
          type="button"
          disabled={!ready}
          onClick={onImportPdf}
          className="group flex flex-col items-start rounded-xl border border-slate-200 bg-white p-5 text-left shadow-xs transition hover:border-sky-500/60 hover:shadow-md disabled:cursor-not-allowed disabled:opacity-50 dark:border-slate-800 dark:bg-[#141c2b] dark:hover:border-sky-500/50"
        >
          <div className="flex h-10 w-10 items-center justify-center rounded-lg bg-emerald-500/12 text-emerald-600 dark:text-emerald-400">
            <FileText className="h-5 w-5" />
          </div>
          <div className="mt-4 text-sm font-semibold text-slate-900 dark:text-slate-100">
            {tr(lang, "Diagrama em PDF", "PDF Diagram")}
          </div>
          <p className="mt-1 flex-1 text-xs leading-relaxed text-slate-500 dark:text-slate-400">
            {tr(
              lang,
              "Extração nativa de texto vetorial e coordenadas (sem Poppler). Detecta páginas que exigem OCR.",
              "Native vector text & coordinate extraction (no Poppler). Detects pages requiring OCR."
            )}
          </p>
          <span className="mt-4 inline-flex items-center gap-1 text-xs font-semibold text-emerald-600 group-hover:translate-x-0.5 transition dark:text-emerald-400">
            {tr(lang, "Selecionar PDF", "Choose PDF")}
            <ArrowRight className="h-3.5 w-3.5" />
          </span>
        </button>

        {/* Scanned Image OCR */}
        <button
          type="button"
          disabled={!ready}
          onClick={onImportOcr}
          className="group flex flex-col items-start rounded-xl border border-slate-200 bg-white p-5 text-left shadow-xs transition hover:border-sky-500/60 hover:shadow-md disabled:cursor-not-allowed disabled:opacity-50 dark:border-slate-800 dark:bg-[#141c2b] dark:hover:border-sky-500/50"
        >
          <div className="flex items-center justify-between w-full">
            <div className="flex h-10 w-10 items-center justify-center rounded-lg bg-amber-500/12 text-amber-600 dark:text-amber-400">
              <ScanText className="h-5 w-5" />
            </div>
            <span
              className={`rounded-full px-2 py-0.5 text-[10px] font-semibold ${
                snapshot.ocr_enabled
                  ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300"
                  : "bg-slate-200/80 text-slate-600 dark:bg-slate-800 dark:text-slate-400"
              }`}
            >
              {snapshot.ocr_enabled
                ? tr(lang, "Ativo", "Active")
                : tr(lang, "Opcional", "Optional")}
            </span>
          </div>
          <div className="mt-4 text-sm font-semibold text-slate-900 dark:text-slate-100">
            {tr(lang, "Imagem Escaneada (OCR)", "Scanned Image (OCR)")}
          </div>
          <p className="mt-1 flex-1 text-xs leading-relaxed text-slate-500 dark:text-slate-400">
            {tr(
              lang,
              "Reconhecimento de tags horizontais e rotacionados (90°/270°) em PNG, JPG ou TIFF.",
              "Recognizes horizontal and rotated (90°/270°) tags in PNG, JPG, or TIFF scans."
            )}
          </p>
          <span className="mt-4 inline-flex items-center gap-1 text-xs font-semibold text-amber-600 group-hover:translate-x-0.5 transition dark:text-amber-400">
            {tr(lang, "Selecionar Imagem", "Choose Image")}
            <ArrowRight className="h-3.5 w-3.5" />
          </span>
        </button>
      </div>

      {/* Auto-Assignment Settings + Knowledge Base Status */}
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-5">
        <div className="rounded-xl border border-slate-200 bg-white p-5 lg:col-span-3 dark:border-slate-800 dark:bg-[#141c2b]">
          <div className="flex items-center gap-2 text-xs font-semibold uppercase tracking-wider text-slate-500 dark:text-slate-400">
            <SlidersHorizontal className="h-3.5 w-3.5" />
            {tr(lang, "Atribuição Automática na Importação", "Automatic Assignment on Import")}
          </div>

          <div className="mt-4 space-y-3">
            <label className="flex cursor-pointer items-start gap-3">
              <input
                type="checkbox"
                checked={snapshot.auto_assign_on_import}
                onChange={(e) =>
                  onToggleSettings(
                    e.target.checked,
                    snapshot.allow_isa_heuristic,
                    snapshot.expand_registry_multiple
                  )
                }
                className="mt-0.5 h-4 w-4 rounded border-slate-300 accent-sky-500"
              />
              <div>
                <div className="text-xs font-semibold text-slate-800 dark:text-slate-100">
                  {tr(
                    lang,
                    "Atribuir Função HMI e Unidade automaticamente",
                    "Auto-assign HMI Function & Engineering Unit"
                  )}
                </div>
                <div className="text-[11px] text-slate-500 dark:text-slate-400">
                  {tr(
                    lang,
                    "Ordem de prioridade: Base de Tags (Excel) → Registro HMI CSV → Heurística ISA-5.1.",
                    "Priority order: Tag Database (Excel) → HMI Registry CSV → ISA-5.1 Heuristic."
                  )}
                </div>
              </div>
            </label>

            <label className="flex cursor-pointer items-start gap-3">
              <input
                type="checkbox"
                checked={snapshot.allow_isa_heuristic}
                disabled={!snapshot.auto_assign_on_import}
                onChange={(e) =>
                  onToggleSettings(
                    snapshot.auto_assign_on_import,
                    e.target.checked,
                    snapshot.expand_registry_multiple
                  )
                }
                className="mt-0.5 h-4 w-4 rounded border-slate-300 accent-sky-500 disabled:opacity-40"
              />
              <div>
                <div className="text-xs font-medium text-slate-700 dark:text-slate-200">
                  {tr(
                    lang,
                    "Usar heurística ISA-5.1 quando a tag não constar nas bases",
                    "Use ISA-5.1 heuristic fallback when tag is not in Tag DB or Registry"
                  )}
                </div>
                <div className="text-[11px] text-slate-500 dark:text-slate-400">
                  {tr(
                    lang,
                    "Ex.: PIT → PI [barg], PDIT → PDI [bar], TIT → TI [degC], FIT → FI [m3/h], LIT → LI [%].",
                    "E.g.: PIT → PI [barg], PDIT → PDI [bar], TIT → TI [degC], FIT → FI [m3/h], LIT → LI [%]."
                  )}
                </div>
              </div>
            </label>

            <label className="flex cursor-pointer items-start gap-3">
              <input
                type="checkbox"
                checked={snapshot.expand_registry_multiple}
                onChange={(e) =>
                  onToggleSettings(
                    snapshot.auto_assign_on_import,
                    snapshot.allow_isa_heuristic,
                    e.target.checked
                  )
                }
                className="mt-0.5 h-4 w-4 rounded border-slate-300 accent-sky-500"
              />
              <div>
                <div className="text-xs font-medium text-slate-700 dark:text-slate-200">
                  {tr(
                    lang,
                    "Expandir múltiplos pares função/unidade do Registro HMI",
                    "Expand multiple function/unit pairs from HMI Registry"
                  )}
                </div>
              </div>
            </label>
          </div>
        </div>

        {/* Connected Reference Sources */}
        <div className="flex flex-col justify-between rounded-xl border border-slate-200 bg-white p-5 lg:col-span-2 dark:border-slate-800 dark:bg-[#141c2b]">
          <div>
            <div className="flex items-center gap-2 text-xs font-semibold uppercase tracking-wider text-slate-500 dark:text-slate-400">
              <Database className="h-3.5 w-3.5" />
              {tr(lang, "Bases de Referência Ativas", "Active Reference Sources")}
            </div>

            <div className="mt-4 space-y-2.5 text-xs">
              <div className="flex items-center justify-between rounded-lg bg-slate-50 px-3 py-2 dark:bg-slate-900/60">
                <span className="text-slate-600 dark:text-slate-300">
                  {tr(lang, "Base de Tags (Excel)", "Tag Database (Excel)")}
                </span>
                <span className="font-mono-tech font-semibold text-slate-900 dark:text-slate-100">
                  {snapshot.tag_db_count}
                </span>
              </div>
              <div className="flex items-center justify-between rounded-lg bg-slate-50 px-3 py-2 dark:bg-slate-900/60">
                <span className="text-slate-600 dark:text-slate-300">
                  {tr(lang, "Registro HMI (CSV)", "HMI Registry (CSV)")}
                </span>
                <span className="font-mono-tech font-semibold text-slate-900 dark:text-slate-100">
                  {snapshot.registry.length}
                </span>
              </div>
              <div className="flex items-center justify-between rounded-lg bg-slate-50 px-3 py-2 dark:bg-slate-900/60">
                <span className="text-slate-600 dark:text-slate-300">
                  {tr(lang, "Catálogo de Unidades", "Unit Catalog")}
                </span>
                <span className="font-mono-tech font-semibold text-slate-900 dark:text-slate-100">
                  {snapshot.catalog.units.length}
                </span>
              </div>
            </div>
          </div>

          <button
            type="button"
            onClick={() => onNavigate("tags")}
            className="mt-4 inline-flex w-full items-center justify-center gap-1.5 rounded-lg border border-slate-200 bg-slate-50 px-3 py-2 text-xs font-semibold text-slate-700 transition hover:bg-slate-100 dark:border-slate-700 dark:bg-slate-900 dark:text-slate-200 dark:hover:bg-slate-800"
          >
            <FileSpreadsheet className="h-3.5 w-3.5 text-emerald-500" />
            {tr(lang, "Importar ou gerenciar Base Excel (.xlsx)", "Import or manage Excel Tag DB (.xlsx)")}
          </button>
        </div>
      </div>
    </div>
  );
}
