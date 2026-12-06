import { useMemo, useState } from "react";
import {
  AlertCircle,
  Download,
  Edit2,
  FileDown,
  FileSpreadsheet,
  LayoutGrid,
  Plus,
  Search,
  Sparkles,
  Trash2,
  Upload,
  X,
} from "lucide-react";
import {
  formatAlarmLimit,
  formatTagStatus,
  type AppSnapshot,
  type ColumnMapping,
  type TagRecord,
  type UpsertTagInput,
  type XlsxInspectDto,
} from "../types";
import { tagStatusLabel, tr, type Lang } from "../i18n";

interface TagDatabaseViewProps {
  snapshot: AppSnapshot;
  pendingXlsx: XlsxInspectDto | null;
  onPickXlsx: (forceManual: boolean) => Promise<void>;
  onSwitchSheet: (sheetName: string) => Promise<void>;
  onCommitXlsx: (
    sheetName: string,
    mapping: ColumnMapping,
    mode: "Merge" | "Replace"
  ) => Promise<void>;
  onCancelXlsx: () => Promise<void>;
  onUpsertTag: (input: UpsertTagInput) => Promise<void>;
  onDeleteTag: (tag: string) => Promise<void>;
  onExportXlsx: () => Promise<void>;
  onDownloadTemplate: () => Promise<void>;
  onEnrichProject: () => Promise<void>;
  onGenerateScreen: (tags: string[]) => Promise<void>;
  busy: boolean;
  lang: Lang;
}

const PAGE_SIZE = 50;

export function TagDatabaseView({
  snapshot,
  pendingXlsx,
  onPickXlsx,
  onSwitchSheet,
  onCommitXlsx,
  onCancelXlsx,
  onUpsertTag,
  onDeleteTag,
  onExportXlsx,
  onDownloadTemplate,
  onEnrichProject,
  onGenerateScreen,
  busy,
  lang,
}: TagDatabaseViewProps) {
  const [query, setQuery] = useState("");
  const [statusFilter, setStatusFilter] = useState("all");
  const [page, setPage] = useState(0);

  // Import wizard local state
  const [importMode, setImportMode] = useState<"Merge" | "Replace">("Merge");
  const [mappingOverride, setMappingOverride] = useState<ColumnMapping | null>(null);

  // Manual CRUD modal
  const [modalOpen, setModalOpen] = useState(false);
  const [formErr, setFormErr] = useState<string | null>(null);
  const [form, setForm] = useState<UpsertTagInput>({
    original_tag: null,
    tag: "",
    description: "",
    engineering_unit: "",
    function_tag: "",
    ll: "",
    l: "",
    h: "",
    hh: "",
    status: "Active",
    extra_columns: {},
  });

  // Delete confirmation
  const [confirmDelete, setConfirmDelete] = useState<string | null>(null);

  const activeMapping = mappingOverride ?? pendingXlsx?.preview.suggested_mapping ?? null;

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return snapshot.tag_records.filter((r) => {
      const st = formatTagStatus(r.status).toLowerCase();
      if (statusFilter !== "all" && st !== statusFilter) return false;
      if (!q) return true;
      return `${r.tag} ${r.description} ${r.engineering_unit} ${st}`
        .toLowerCase()
        .includes(q);
    });
  }, [snapshot.tag_records, query, statusFilter]);

  const totalPages = Math.max(1, Math.ceil(filtered.length / PAGE_SIZE));
  const safePage = Math.min(page, totalPages - 1);
  const visible = filtered.slice(safePage * PAGE_SIZE, (safePage + 1) * PAGE_SIZE);

  const openNew = () => {
    setFormErr(null);
    setForm({
      original_tag: null,
      tag: "",
      description: "",
      engineering_unit: "",
      function_tag: "",
      ll: "",
      l: "",
      h: "",
      hh: "",
      status: "Active",
      extra_columns: {},
    });
    setModalOpen(true);
  };

  const openEdit = (rec: TagRecord) => {
    setFormErr(null);
    setForm({
      original_tag: rec.tag,
      tag: rec.tag,
      description: rec.description,
      engineering_unit: rec.engineering_unit,
      function_tag: rec.extra_columns["Function Tag"] ?? "",
      ll: formatAlarmLimit(rec.alarms.ll),
      l: formatAlarmLimit(rec.alarms.l),
      h: formatAlarmLimit(rec.alarms.h),
      hh: formatAlarmLimit(rec.alarms.hh),
      status: formatTagStatus(rec.status),
      extra_columns: { ...rec.extra_columns },
    });
    setModalOpen(true);
  };

  const submitForm = async () => {
    setFormErr(null);
    try {
      await onUpsertTag(form);
      setModalOpen(false);
    } catch (e) {
      setFormErr(String(e));
    }
  };

  const setMapField = (field: keyof ColumnMapping, val: string) => {
    if (!activeMapping) return;
    setMappingOverride({
      ...activeMapping,
      [field]: val === "" ? null : val,
    });
  };

  return (
    <div className="flex h-full flex-col overflow-hidden">
      {/* Header & Action Bar */}
      <div className="flex flex-wrap items-center justify-between gap-3 border-b border-slate-200 bg-white px-5 py-3.5 dark:border-slate-800/80 dark:bg-[#0f1623]">
        <div>
          <h1 className="text-base font-semibold text-slate-900 dark:text-slate-100">
            {tr(lang, "Base de Tags (Excel .xlsx)", "Tag Database (Excel .xlsx)")}
          </h1>
          <p className="text-[11px] text-slate-500 dark:text-slate-400">
            {snapshot.tag_db_count} {tr(lang, "tags cadastrados", "registered tags")}
            {snapshot.last_tag_import
              ? ` · ${tr(lang, "Última importação", "Last import")}: ${snapshot.last_tag_import}`
              : ""}
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            disabled={busy}
            onClick={() => {
              setMappingOverride(null);
              void onPickXlsx(false);
            }}
            className="inline-flex items-center gap-1.5 rounded-lg bg-emerald-600 px-3 py-1.5 text-xs font-semibold text-white transition hover:bg-emerald-500 disabled:opacity-50"
          >
            <Upload className="h-3.5 w-3.5" />
            {tr(lang, "Importar Excel", "Import Excel")}
          </button>

          <button
            type="button"
            disabled={busy}
            onClick={() => {
              setMappingOverride(null);
              void onPickXlsx(true);
            }}
            className="inline-flex items-center gap-1.5 rounded-lg border border-slate-200 bg-white px-2.5 py-1.5 text-xs font-medium text-slate-600 hover:bg-slate-50 disabled:opacity-45 dark:border-slate-700 dark:bg-slate-900 dark:text-slate-300 dark:hover:bg-slate-800"
            title={tr(
              lang,
              "Escolher planilha e ajustar o mapeamento de colunas manualmente",
              "Pick spreadsheet and adjust column mapping manually"
            )}
          >
            {tr(lang, "Mapear colunas…", "Map columns…")}
          </button>

          <button
            type="button"
            disabled={busy || snapshot.tag_db_count === 0}
            onClick={() => void onExportXlsx()}
            className="inline-flex items-center gap-1.5 rounded-lg border border-slate-200 bg-white px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-50 disabled:opacity-45 dark:border-slate-700 dark:bg-slate-900 dark:text-slate-200 dark:hover:bg-slate-800"
          >
            <Download className="h-3.5 w-3.5" />
            {tr(lang, "Exportar .xlsx", "Export .xlsx")}
          </button>

          <button
            type="button"
            disabled={busy}
            onClick={() => void onDownloadTemplate()}
            className="inline-flex items-center gap-1.5 rounded-lg border border-slate-200 bg-white px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-50 disabled:opacity-45 dark:border-slate-700 dark:bg-slate-900 dark:text-slate-200 dark:hover:bg-slate-800"
          >
            <FileDown className="h-3.5 w-3.5" />
            {tr(lang, "Modelo", "Template")}
          </button>

          <button
            type="button"
            disabled={busy}
            onClick={openNew}
            className="inline-flex items-center gap-1.5 rounded-lg bg-sky-600 px-3 py-1.5 text-xs font-semibold text-white hover:bg-sky-500 disabled:opacity-50"
          >
            <Plus className="h-3.5 w-3.5" />
            {tr(lang, "Novo Tag", "New Tag")}
          </button>

          {snapshot.project.instruments.length > 0 && snapshot.tag_db_count > 0 && (
            <button
              type="button"
              disabled={busy}
              onClick={() => void onEnrichProject()}
              className="inline-flex items-center gap-1.5 rounded-lg border border-sky-500/40 bg-sky-500/10 px-3 py-1.5 text-xs font-semibold text-sky-700 hover:bg-sky-500/20 dark:text-sky-300"
            >
              <Sparkles className="h-3.5 w-3.5" />
              {tr(lang, "Enriquecer Projeto", "Enrich Project")}
            </button>
          )}

          {filtered.length > 0 && (
            <button
              type="button"
              disabled={busy}
              onClick={() => void onGenerateScreen(filtered.slice(0, 200).map((r) => r.tag))}
              className="inline-flex items-center gap-1.5 rounded-lg border border-slate-200 bg-slate-900 px-3 py-1.5 text-xs font-semibold text-white hover:bg-slate-800 dark:border-slate-700 dark:bg-slate-800 dark:hover:bg-slate-700"
            >
              <LayoutGrid className="h-3.5 w-3.5" />
              {tr(lang, "Gerar Tela HMI", "Generate HMI Screen")}
            </button>
          )}
        </div>
      </div>

      {/* Last Import Report Banner */}
      {snapshot.last_import_report && snapshot.last_import_report.errors.length > 0 && (
        <div className="mx-5 mt-3 rounded-lg border border-amber-500/30 bg-amber-500/10 px-4 py-2.5 text-xs text-amber-800 dark:text-amber-200">
          <div className="flex items-center gap-2 font-semibold">
            <AlertCircle className="h-4 w-4" />
            {tr(
              lang,
              `Última importação (${snapshot.last_import_report.file_name}): ${snapshot.last_import_report.inserted} incluídos, ${snapshot.last_import_report.updated} atualizados, ${snapshot.last_import_report.rejected} rejeitados.`,
              `Last import (${snapshot.last_import_report.file_name}): ${snapshot.last_import_report.inserted} inserted, ${snapshot.last_import_report.updated} updated, ${snapshot.last_import_report.rejected} rejected.`
            )}
          </div>
          <div className="mt-1 max-h-20 overflow-y-auto font-mono-tech text-[11px] opacity-90">
            {snapshot.last_import_report.errors.slice(0, 10).map((err, i) => (
              <div key={i}>
                L{err.row_number} ({err.tag || "—"}): {err.message}
              </div>
            ))}
          </div>
        </div>
      )}

      {/* Search & Filter Strip */}
      <div className="flex flex-wrap items-center justify-between gap-3 px-5 py-3">
        <div className="flex flex-wrap items-center gap-2">
          <div className="relative">
            <Search className="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-slate-400" />
            <input
              type="text"
              value={query}
              onChange={(e) => {
                setQuery(e.target.value);
                setPage(0);
              }}
              placeholder={tr(lang, "Filtrar por tag, descrição ou unidade…", "Filter by tag, description or unit…")}
              className="w-72 rounded-lg border border-slate-200 bg-white py-1.5 pl-8 pr-3 text-xs text-slate-800 outline-none focus:border-sky-500 dark:border-slate-700/80 dark:bg-slate-900 dark:text-slate-100"
            />
          </div>

          <div className="flex items-center gap-1 rounded-lg bg-slate-200/70 p-0.5 dark:bg-slate-900">
            {[
              ["all", tr(lang, "Todos", "All")],
              ["active", tr(lang, "Ativos", "Active")],
              ["inactive", tr(lang, "Inativos", "Inactive")],
              ["struck", tr(lang, "Tachados", "Struck")],
              ["future", tr(lang, "Futuro", "Future")],
            ].map(([id, label]) => (
              <button
                key={id}
                type="button"
                onClick={() => {
                  setStatusFilter(id);
                  setPage(0);
                }}
                className={`rounded-md px-2.5 py-1 text-[11px] font-medium transition ${
                  statusFilter === id
                    ? "bg-white text-slate-900 shadow-xs dark:bg-slate-800 dark:text-slate-100"
                    : "text-slate-500 hover:text-slate-800 dark:text-slate-400"
                }`}
              >
                {label}
              </button>
            ))}
          </div>
        </div>

        <div className="flex items-center gap-2 text-xs text-slate-500 dark:text-slate-400">
          <span>
            {filtered.length} {tr(lang, "itens", "items")} · {tr(lang, "Pág.", "Page")}{" "}
            {safePage + 1}/{totalPages}
          </span>
          {totalPages > 1 && (
            <div className="flex gap-1">
              <button
                type="button"
                disabled={safePage === 0}
                onClick={() => setPage((p) => Math.max(0, p - 1))}
                className="rounded border border-slate-200 px-2 py-0.5 text-[11px] disabled:opacity-40 dark:border-slate-700"
              >
                ←
              </button>
              <button
                type="button"
                disabled={safePage >= totalPages - 1}
                onClick={() => setPage((p) => Math.min(totalPages - 1, p + 1))}
                className="rounded border border-slate-200 px-2 py-0.5 text-[11px] disabled:opacity-40 dark:border-slate-700"
              >
                →
              </button>
            </div>
          )}
        </div>
      </div>

      {/* Data Table */}
      <div className="flex-1 overflow-y-auto px-5 pb-5">
        {snapshot.tag_db_count === 0 ? (
          <div className="flex h-64 flex-col items-center justify-center rounded-xl border border-dashed border-slate-300 bg-white/60 text-center dark:border-slate-700 dark:bg-[#141c2b]/60">
            <FileSpreadsheet className="h-8 w-8 text-emerald-500" />
            <p className="mt-3 text-sm font-semibold text-slate-800 dark:text-slate-100">
              {tr(lang, "Base de Tags vazia", "Tag Database is empty")}
            </p>
            <p className="mt-1 max-w-md text-xs text-slate-500 dark:text-slate-400">
              {tr(
                lang,
                "Importe sua planilha Excel (.xlsx) para preencher automaticamente funções HMI, unidades e limites LL/L/H/HH em todos os P&IDs.",
                "Import your Excel (.xlsx) workbook to automatically populate HMI functions, units, and LL/L/H/HH alarm limits across all P&IDs."
              )}
            </p>
          </div>
        ) : (
          <div className="overflow-hidden rounded-xl border border-slate-200 bg-white dark:border-slate-800 dark:bg-[#141c2b]">
            <table className="w-full border-collapse text-left text-xs">
              <thead className="border-b border-slate-200 bg-slate-50 text-[11px] font-semibold uppercase tracking-wider text-slate-500 dark:border-slate-800 dark:bg-slate-900/70 dark:text-slate-400">
                <tr>
                  <th className="px-4 py-2.5">Tag</th>
                  <th className="px-3 py-2.5">{tr(lang, "Descrição", "Description")}</th>
                  <th className="px-3 py-2.5">{tr(lang, "Unidade", "Unit")}</th>
                  <th className="px-2 py-2.5 text-center">LL</th>
                  <th className="px-2 py-2.5 text-center">L</th>
                  <th className="px-2 py-2.5 text-center">H</th>
                  <th className="px-2 py-2.5 text-center">HH</th>
                  <th className="px-3 py-2.5">Status</th>
                  <th className="px-4 py-2.5 text-right">{tr(lang, "Ações", "Actions")}</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-200/70 dark:divide-slate-800/70">
                {visible.map((r) => (
                  <tr
                    key={r.tag}
                    className="hover:bg-slate-50 dark:hover:bg-slate-800/40"
                  >
                    <td className="font-mono-tech px-4 py-2 font-semibold text-slate-900 dark:text-slate-100">
                      {r.tag}
                    </td>
                    <td className="max-w-xs truncate px-3 py-2 text-slate-600 dark:text-slate-300">
                      {r.description || "—"}
                    </td>
                    <td className="font-mono-tech px-3 py-2 text-sky-700 dark:text-sky-400">
                      {r.engineering_unit || "—"}
                    </td>
                    <td className="font-mono-tech px-2 py-2 text-center text-slate-500">
                      {formatAlarmLimit(r.alarms.ll) || "—"}
                    </td>
                    <td className="font-mono-tech px-2 py-2 text-center text-slate-500">
                      {formatAlarmLimit(r.alarms.l) || "—"}
                    </td>
                    <td className="font-mono-tech px-2 py-2 text-center text-slate-500">
                      {formatAlarmLimit(r.alarms.h) || "—"}
                    </td>
                    <td className="font-mono-tech px-2 py-2 text-center text-slate-500">
                      {formatAlarmLimit(r.alarms.hh) || "—"}
                    </td>
                    <td className="px-3 py-2">
                      <span className="rounded-full bg-slate-100 px-2 py-0.5 text-[10px] font-semibold text-slate-700 dark:bg-slate-800 dark:text-slate-300">
                        {tagStatusLabel(lang, formatTagStatus(r.status))}
                      </span>
                    </td>
                    <td className="px-4 py-2 text-right">
                      <div className="inline-flex items-center gap-1">
                        <button
                          type="button"
                          onClick={() => openEdit(r)}
                          className="rounded p-1 text-slate-500 hover:bg-slate-200/70 hover:text-slate-900 dark:hover:bg-slate-700 dark:hover:text-slate-100"
                          title={tr(lang, "Editar", "Edit")}
                        >
                          <Edit2 className="h-3.5 w-3.5" />
                        </button>
                        <button
                          type="button"
                          onClick={() => setConfirmDelete(r.tag)}
                          className="rounded p-1 text-slate-500 hover:bg-red-500/15 hover:text-red-600 dark:hover:text-red-400"
                          title={tr(lang, "Excluir", "Delete")}
                        >
                          <Trash2 className="h-3.5 w-3.5" />
                        </button>
                      </div>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>

      {/* XLSX Import Mapping Modal */}
      {pendingXlsx && activeMapping && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/65 p-4 backdrop-blur-xs">
          <div className="flex max-h-[88vh] w-full max-w-3xl flex-col overflow-hidden rounded-2xl border border-slate-200 bg-white shadow-2xl dark:border-slate-700 dark:bg-[#141c2b]">
            <div className="flex items-center justify-between border-b border-slate-200 px-5 py-4 dark:border-slate-800">
              <div>
                <h2 className="text-sm font-semibold text-slate-900 dark:text-slate-100">
                  {tr(lang, "Importar Planilha Excel", "Import Excel Workbook")} ·{" "}
                  <span className="font-mono-tech text-sky-600 dark:text-sky-400">
                    {pendingXlsx.file_name}
                  </span>
                </h2>
                <p className="text-[11px] text-slate-500 dark:text-slate-400">
                  {pendingXlsx.preview.total_rows} {tr(lang, "linhas detectadas", "rows detected")}
                </p>
              </div>
              <button
                type="button"
                onClick={() => void onCancelXlsx()}
                className="rounded-lg p-1.5 text-slate-400 hover:bg-slate-100 dark:hover:bg-slate-800"
              >
                <X className="h-4 w-4" />
              </button>
            </div>

            <div className="flex-1 space-y-4 overflow-y-auto p-5 text-xs">
              {/* Sheet + Mode */}
              <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
                <div>
                  <label className="block font-semibold text-slate-700 dark:text-slate-200">
                    {tr(lang, "Aba da Planilha", "Worksheet")}
                  </label>
                  <select
                    value={pendingXlsx.preview.selected_sheet}
                    onChange={(e) => {
                      setMappingOverride(null);
                      void onSwitchSheet(e.target.value);
                    }}
                    className="mt-1 w-full rounded-lg border border-slate-200 bg-slate-50 px-3 py-2 dark:border-slate-700 dark:bg-slate-900"
                  >
                    {pendingXlsx.preview.sheet_names.map((s) => (
                      <option key={s} value={s}>
                        {s}
                      </option>
                    ))}
                  </select>
                </div>

                <div>
                  <label className="block font-semibold text-slate-700 dark:text-slate-200">
                    {tr(lang, "Modo de Importação", "Import Mode")}
                  </label>
                  <div className="mt-1 grid grid-cols-2 gap-2">
                    <button
                      type="button"
                      onClick={() => setImportMode("Merge")}
                      className={`rounded-lg border px-3 py-2 font-semibold ${
                        importMode === "Merge"
                          ? "border-sky-500 bg-sky-500/12 text-sky-700 dark:text-sky-300"
                          : "border-slate-200 text-slate-500 dark:border-slate-700"
                      }`}
                    >
                      {tr(lang, "Mesclar (seguro)", "Merge (safe)")}
                    </button>
                    <button
                      type="button"
                      onClick={() => setImportMode("Replace")}
                      className={`rounded-lg border px-3 py-2 font-semibold ${
                        importMode === "Replace"
                          ? "border-red-500 bg-red-500/12 text-red-700 dark:text-red-300"
                          : "border-slate-200 text-slate-500 dark:border-slate-700"
                      }`}
                    >
                      {tr(lang, "Substituir base", "Replace DB")}
                    </button>
                  </div>
                </div>
              </div>

              {/* Column Mapping Grid */}
              <div>
                <div className="mb-2 font-semibold text-slate-700 dark:text-slate-200">
                  {tr(lang, "Mapeamento de Colunas (colunas extras são preservadas)", "Column Mapping (extra columns are preserved)")}
                </div>
                <div className="grid grid-cols-2 gap-3 sm:grid-cols-4">
                  {(
                    [
                      ["tag", "Tag *"],
                      ["description", tr(lang, "Descrição", "Description")],
                      ["unit", tr(lang, "Unidade", "Unit")],
                      ["status", "Status"],
                      ["ll", "LL"],
                      ["l", "L"],
                      ["h", "H"],
                      ["hh", "HH"],
                    ] as Array<[keyof ColumnMapping, string]>
                  ).map(([field, label]) => (
                    <div key={field}>
                      <label className="block text-[11px] text-slate-500 dark:text-slate-400">
                        {label}
                      </label>
                      <select
                        value={activeMapping[field] ?? ""}
                        onChange={(e) => setMapField(field, e.target.value)}
                        className="mt-1 w-full rounded-md border border-slate-200 bg-slate-50 px-2 py-1.5 text-[11px] dark:border-slate-700 dark:bg-slate-900"
                      >
                        <option value="">
                          {field === "tag"
                            ? tr(lang, "— Selecione —", "— Select —")
                            : tr(lang, "— Ignorar —", "— Ignore —")}
                        </option>
                        {pendingXlsx.preview.headers
                          .filter((h) => h.trim() !== "")
                          .map((h, i) => (
                            <option key={`${h}-${i}`} value={h}>
                              {h}
                            </option>
                          ))}
                      </select>
                    </div>
                  ))}
                </div>
              </div>

              {/* Sample Preview */}
              {pendingXlsx.preview.sample_rows.length > 0 && (
                <div className="overflow-x-auto rounded-lg border border-slate-200 dark:border-slate-800">
                  <table className="w-full text-left text-[11px]">
                    <thead className="bg-slate-50 dark:bg-slate-900">
                      <tr>
                        {pendingXlsx.preview.headers.slice(0, 7).map((h, i) => (
                          <th key={i} className="px-2.5 py-1.5 font-semibold">
                            {h || `Col ${i + 1}`}
                          </th>
                        ))}
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-slate-200/70 dark:divide-slate-800">
                      {pendingXlsx.preview.sample_rows.slice(0, 4).map((row, rIdx) => (
                        <tr key={rIdx}>
                          {row.slice(0, 7).map((cell, cIdx) => (
                            <td key={cIdx} className="font-mono-tech px-2.5 py-1.5">
                              {cell}
                            </td>
                          ))}
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              )}
            </div>

            <div className="flex items-center justify-end gap-2 border-t border-slate-200 px-5 py-3.5 dark:border-slate-800">
              <button
                type="button"
                onClick={() => void onCancelXlsx()}
                className="rounded-lg border border-slate-200 px-3.5 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-50 dark:border-slate-700 dark:text-slate-200 dark:hover:bg-slate-800"
              >
                {tr(lang, "Cancelar", "Cancel")}
              </button>
              <button
                type="button"
                disabled={busy || !activeMapping.tag}
                onClick={() =>
                  void onCommitXlsx(
                    pendingXlsx.preview.selected_sheet,
                    activeMapping,
                    importMode
                  )
                }
                className="rounded-lg bg-emerald-600 px-4 py-1.5 text-xs font-semibold text-white hover:bg-emerald-500 disabled:opacity-50"
              >
                {tr(lang, "Confirmar importação", "Confirm import")}
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Manual Add/Edit Tag Modal */}
      {modalOpen && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/65 p-4 backdrop-blur-xs">
          <div className="w-full max-w-lg rounded-2xl border border-slate-200 bg-white shadow-2xl dark:border-slate-700 dark:bg-[#141c2b]">
            <div className="flex items-center justify-between border-b border-slate-200 px-5 py-4 dark:border-slate-800">
              <h2 className="text-sm font-semibold text-slate-900 dark:text-slate-100">
                {form.original_tag
                  ? tr(lang, "Editar Tag", "Edit Tag")
                  : tr(lang, "Novo Tag na Base", "New Tag Record")}
              </h2>
              <button
                type="button"
                onClick={() => setModalOpen(false)}
                className="rounded p-1 text-slate-400 hover:bg-slate-100 dark:hover:bg-slate-800"
              >
                <X className="h-4 w-4" />
              </button>
            </div>

            <div className="space-y-3 p-5 text-xs">
              {formErr && (
                <div className="rounded-lg border border-red-500/30 bg-red-500/10 px-3 py-2 text-red-700 dark:text-red-300">
                  {formErr}
                </div>
              )}

              <div className="grid grid-cols-2 gap-3">
                <div>
                  <label className="block font-semibold">Tag *</label>
                  <input
                    type="text"
                    value={form.tag}
                    onChange={(e) => setForm({ ...form, tag: e.target.value })}
                    placeholder="PIT-1001-08"
                    className="font-mono-tech mt-1 w-full rounded-lg border border-slate-200 bg-slate-50 px-3 py-1.5 dark:border-slate-700 dark:bg-slate-900"
                  />
                </div>
                <div>
                  <label className="block font-semibold">Function Tag</label>
                  <input
                    type="text"
                    value={form.function_tag ?? ""}
                    onChange={(e) => setForm({ ...form, function_tag: e.target.value })}
                    placeholder="PI-1001-08"
                    className="font-mono-tech mt-1 w-full rounded-lg border border-slate-200 bg-slate-50 px-3 py-1.5 dark:border-slate-700 dark:bg-slate-900"
                  />
                </div>
              </div>

              <div>
                <label className="block font-semibold">{tr(lang, "Descrição", "Description")}</label>
                <input
                  type="text"
                  value={form.description}
                  onChange={(e) => setForm({ ...form, description: e.target.value })}
                  className="mt-1 w-full rounded-lg border border-slate-200 bg-slate-50 px-3 py-1.5 dark:border-slate-700 dark:bg-slate-900"
                />
              </div>

              <div className="grid grid-cols-2 gap-3">
                <div>
                  <label className="block font-semibold">
                    {tr(lang, "Unidade de Engenharia", "Engineering Unit")}
                  </label>
                  <input
                    type="text"
                    value={form.engineering_unit}
                    onChange={(e) => setForm({ ...form, engineering_unit: e.target.value })}
                    placeholder="barg, degC, m3/h, %"
                    className="font-mono-tech mt-1 w-full rounded-lg border border-slate-200 bg-slate-50 px-3 py-1.5 dark:border-slate-700 dark:bg-slate-900"
                  />
                </div>
                <div>
                  <label className="block font-semibold">Status</label>
                  <select
                    value={form.status}
                    onChange={(e) => setForm({ ...form, status: e.target.value })}
                    className="mt-1 w-full rounded-lg border border-slate-200 bg-slate-50 px-3 py-1.5 dark:border-slate-700 dark:bg-slate-900"
                  >
                    <option value="Active">{tagStatusLabel(lang, "Active")}</option>
                    <option value="Inactive">{tagStatusLabel(lang, "Inactive")}</option>
                    <option value="Struck">{tagStatusLabel(lang, "Struck")}</option>
                    <option value="Future">{tagStatusLabel(lang, "Future")}</option>
                  </select>
                </div>
              </div>

              <div>
                <label className="block font-semibold">
                  {tr(lang, "Limites de Alarme (LL < L < H < HH)", "Alarm Limits (LL < L < H < HH)")}
                </label>
                <div className="mt-1 grid grid-cols-4 gap-2">
                  {(["ll", "l", "h", "hh"] as const).map((k) => (
                    <input
                      key={k}
                      type="text"
                      value={form[k]}
                      onChange={(e) => setForm({ ...form, [k]: e.target.value })}
                      placeholder={k.toUpperCase()}
                      className="font-mono-tech rounded-lg border border-slate-200 bg-slate-50 px-2.5 py-1.5 text-center dark:border-slate-700 dark:bg-slate-900"
                    />
                  ))}
                </div>
              </div>
            </div>

            <div className="flex items-center justify-end gap-2 border-t border-slate-200 px-5 py-3.5 dark:border-slate-800">
              <button
                type="button"
                onClick={() => setModalOpen(false)}
                className="rounded-lg border border-slate-200 px-3.5 py-1.5 text-xs font-medium dark:border-slate-700"
              >
                {tr(lang, "Cancelar", "Cancel")}
              </button>
              <button
                type="button"
                disabled={busy}
                onClick={() => void submitForm()}
                className="rounded-lg bg-sky-600 px-4 py-1.5 text-xs font-semibold text-white hover:bg-sky-500"
              >
                {tr(lang, "Salvar Tag", "Save Tag")}
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Confirm Delete Dialog */}
      {confirmDelete && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/65 p-4 backdrop-blur-xs">
          <div className="w-full max-w-sm rounded-2xl border border-slate-200 bg-white p-5 shadow-2xl dark:border-slate-700 dark:bg-[#141c2b]">
            <h3 className="text-sm font-semibold text-slate-900 dark:text-slate-100">
              {tr(lang, "Excluir tag da base?", "Delete tag from database?")}
            </h3>
            <p className="mt-1.5 text-xs text-slate-500 dark:text-slate-400">
              {tr(
                lang,
                `O tag ${confirmDelete} será removido permanentemente do arquivo local.`,
                `Tag ${confirmDelete} will be permanently removed from the local database.`
              )}
            </p>
            <div className="mt-4 flex justify-end gap-2">
              <button
                type="button"
                onClick={() => setConfirmDelete(null)}
                className="rounded-lg border border-slate-200 px-3 py-1.5 text-xs font-medium dark:border-slate-700"
              >
                {tr(lang, "Cancelar", "Cancel")}
              </button>
              <button
                type="button"
                onClick={() => {
                  const t = confirmDelete;
                  setConfirmDelete(null);
                  void onDeleteTag(t);
                }}
                className="rounded-lg bg-red-600 px-3.5 py-1.5 text-xs font-semibold text-white hover:bg-red-500"
              >
                {tr(lang, "Excluir", "Delete")}
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
