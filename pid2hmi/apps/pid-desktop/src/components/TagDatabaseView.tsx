import { useEffect, useMemo, useState } from "react";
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

  // Reset manual column mapping override whenever a new Excel file or worksheet is inspected
  useEffect(() => {
    setMappingOverride(null);
  }, [pendingXlsx?.file_name, pendingXlsx?.preview.selected_sheet]);

  // Close open dialogs on Escape key
  useEffect(() => {
    if (!modalOpen && !confirmDelete && !pendingXlsx) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      if (confirmDelete) {
        setConfirmDelete(null);
      } else if (modalOpen) {
        setModalOpen(false);
      } else if (pendingXlsx) {
        void onCancelXlsx();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [modalOpen, confirmDelete, pendingXlsx, onCancelXlsx]);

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
    const fnEntry = Object.entries(rec.extra_columns).find(([k]) => {
      const low = k.trim().toLowerCase();
      return (
        low === "function tag" ||
        low === "function_tag" ||
        low === "function_tag_norm" ||
        low === "função hmi"
      );
    });
    setForm({
      original_tag: rec.tag,
      tag: rec.tag,
      description: rec.description,
      engineering_unit: rec.engineering_unit,
      function_tag: fnEntry?.[1] ?? "",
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
      <div className="neu-bar flex flex-wrap items-center justify-between gap-3 px-5 py-3.5">
        <div className="flex items-center gap-3">
          <div style={{ color: "var(--hmi-emerald)" }} className="neu-icon-orb h-10 w-10 shrink-0">
            <FileSpreadsheet className="h-4.5 w-4.5" />
          </div>
          <div>
            <h1 style={{ color: "var(--hmi-text)" }} className="text-base font-bold">
              {tr(lang, "Base de Tags (Excel .xlsx)", "Tag Database (Excel .xlsx)")}
            </h1>
            <p style={{ color: "var(--hmi-muted)" }} className="text-[11px]">
              {snapshot.tag_db_count} {tr(lang, "tags cadastrados", "registered tags")}
              {snapshot.last_tag_import
                ? ` · ${tr(lang, "Última importação", "Last import")}: ${snapshot.last_tag_import}`
                : ""}
            </p>
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            disabled={busy}
            onClick={() => {
              setMappingOverride(null);
              void onPickXlsx(false);
            }}
            title={tr(
              lang,
              "Selecionar uma planilha Excel (.xlsx) e importar tags automaticamente para a Base Excel",
              "Select an Excel workbook (.xlsx) and automatically import tags into the Excel DB"
            )}
            className="hmi-btn hmi-btn-emerald h-8 px-3 text-xs"
          >
            <Upload className="h-3.5 w-3.5" />
            <span>{tr(lang, "Importar Excel", "Import Excel")}</span>
          </button>

          <button
            type="button"
            disabled={busy}
            onClick={() => {
              setMappingOverride(null);
              void onPickXlsx(true);
            }}
            className="hmi-btn h-8 px-2.5 text-xs"
            title={tr(
              lang,
              "Escolher planilha Excel e ajustar manualmente o mapeamento de aba e colunas antes de importar",
              "Pick spreadsheet and manually adjust worksheet and column mapping before importing"
            )}
          >
            {tr(lang, "Mapear colunas…", "Map columns…")}
          </button>

          <button
            type="button"
            disabled={busy || snapshot.tag_db_count === 0}
            onClick={() => void onExportXlsx()}
            title={tr(
              lang,
              "Exportar toda a Base Excel atual (incluindo colunas extras) para um arquivo .xlsx editável",
              "Export the entire current Excel DB (including extra columns) to an editable .xlsx file"
            )}
            className="hmi-btn h-8 px-3 text-xs"
          >
            <Download className="h-3.5 w-3.5" />
            <span>{tr(lang, "Exportar .xlsx", "Export .xlsx")}</span>
          </button>

          <button
            type="button"
            disabled={busy}
            onClick={() => void onDownloadTemplate()}
            title={tr(
              lang,
              "Salvar a planilha Excel padrão (.xlsx) com cabeçalhos, exemplos, lista suspensa de Status e aba de Instruções para preenchimento e importação",
              "Save the standard Excel template (.xlsx) with headers, examples, Status dropdown, and Instructions sheet for filling and import"
            )}
            className="hmi-btn h-8 px-3 text-xs"
          >
            <FileDown className="h-3.5 w-3.5" />
            <span>{tr(lang, "Planilha Padrão", "Standard Template")}</span>
          </button>

          <button
            type="button"
            disabled={busy}
            onClick={openNew}
            title={tr(
              lang,
              "Cadastrar manualmente um novo tag com descrição, unidade, função HMI e limites LL/L/H/HH",
              "Manually add a new tag with description, unit, HMI function, and LL/L/H/HH limits"
            )}
            className="hmi-btn hmi-btn-teal h-8 px-3 text-xs"
          >
            <Plus className="h-3.5 w-3.5" />
            <span>{tr(lang, "Novo Tag", "New Tag")}</span>
          </button>

          {snapshot.project.instruments.length > 0 && snapshot.tag_db_count > 0 && (
            <button
              type="button"
              disabled={busy}
              onClick={() => void onEnrichProject()}
              title={tr(
                lang,
                "Cruzar os tags do P&ID aberto com a Base Excel para preencher descrições, unidades, funções HMI e alarmes",
                "Match tags in the open P&ID against the Excel DB to populate descriptions, units, HMI functions, and alarms"
              )}
              className="hmi-btn hmi-btn-indigo h-8 px-3 text-xs"
            >
              <Sparkles className="h-3.5 w-3.5" />
              <span>{tr(lang, "Enriquecer Projeto", "Enrich Project")}</span>
            </button>
          )}

          {filtered.length > 0 && (() => {
            const screenCandidates =
              statusFilter === "struck"
                ? filtered
                : filtered.filter((r) => formatTagStatus(r.status).toLowerCase() !== "struck");
            if (screenCandidates.length === 0) return null;
            const cappedCount = Math.min(screenCandidates.length, 200);
            const willTruncate = screenCandidates.length > 200;
            return (
              <button
                type="button"
                disabled={busy}
                onClick={() =>
                  void onGenerateScreen(screenCandidates.slice(0, 200).map((r) => r.tag))
                }
                title={
                  willTruncate
                    ? tr(
                        lang,
                        `Atenção: ${screenCandidates.length} tags filtrados excedem o limite de 200 tags por tela — apenas os primeiros 200 (excluindo Cancelados) serão incluídos.`,
                        `Warning: ${screenCandidates.length} filtered tags exceed the 200-tag screen cap — only the first 200 (excluding Struck) will be included.`
                      )
                    : tr(
                        lang,
                        `Criar um novo projeto/tela Experion PKS com ${cappedCount} tag(s) filtrado(s) (excluindo Cancelados)`,
                        `Create a new Experion PKS screen project from ${cappedCount} filtered tag(s) (excluding Struck)`
                      )
                }
                className="hmi-btn hmi-btn-violet h-8 px-3 text-xs"
              >
                <LayoutGrid className="h-3.5 w-3.5" />
                <span>
                  {willTruncate
                    ? tr(
                        lang,
                        `Gerar Tela (200/${screenCandidates.length})`,
                        `Generate Screen (200/${screenCandidates.length})`
                      )
                    : tr(lang, "Gerar Tela Experion", "Generate Experion Screen")}
                </span>
              </button>
            );
          })()}
        </div>
      </div>

      {/* Last Import Report Banner */}
      {snapshot.last_import_report && snapshot.last_import_report.errors.length > 0 && (
        <div
          style={{
            backgroundColor: "var(--hmi-warning-soft)",
            borderColor: "var(--hmi-warning)",
            color: "var(--hmi-warning)",
          }}
          className="mx-5 mt-3 rounded-2xl border px-4 py-2.5 text-xs"
        >
          <div className="flex items-center gap-2 font-bold">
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
        <div className="flex flex-wrap items-center gap-2.5">
          <div className="relative">
            <Search
              style={{ color: "var(--hmi-muted)" }}
              className="pointer-events-none absolute left-3 top-1/2 h-3.5 w-3.5 -translate-y-1/2"
            />
            <input
              type="text"
              value={query}
              onChange={(e) => {
                setQuery(e.target.value);
                setPage(0);
              }}
              placeholder={tr(lang, "Filtrar por tag, descrição ou unidade…", "Filter by tag, description or unit…")}
              title={tr(lang, "Pesquisar tags na Base Excel por código, descrição, unidade ou status", "Search Excel DB tags by code, description, unit, or status")}
              className="hmi-input h-8.5 w-72 pl-8.5 pr-3 text-xs"
            />
          </div>

          <div className="neu-pill-track">
            {[
              ["all", tr(lang, "Todos", "All"), tr(lang, "Exibir todos os tags da Base Excel", "Show all Excel DB tags")],
              ["active", tr(lang, "Ativos", "Active"), tr(lang, "Filtrar apenas tags com status Ativo", "Filter only Active tags")],
              ["inactive", tr(lang, "Inativos", "Inactive"), tr(lang, "Filtrar apenas tags com status Inativo", "Filter only Inactive tags")],
              ["struck", tr(lang, "Cancelados", "Struck"), tr(lang, "Filtrar tags cancelados / excluídos", "Filter Struck / deleted tags")],
              ["future", tr(lang, "Futuro", "Future"), tr(lang, "Filtrar tags marcados como Escopo Futuro", "Filter Future scope tags")],
            ].map(([id, label, tip]) => (
              <button
                key={id}
                type="button"
                title={tip}
                onClick={() => {
                  setStatusFilter(id);
                  setPage(0);
                }}
                className={
                  statusFilter === id
                    ? "hmi-btn hmi-btn-teal h-7 px-2.5 text-[11px]"
                    : "neu-pill-item h-7 px-2.5 text-[11px]"
                }
              >
                {label}
              </button>
            ))}
          </div>
        </div>

        <div style={{ color: "var(--hmi-muted)" }} className="flex items-center gap-2 text-xs">
          <span
            className="neu-badge font-mono-tech px-2.5 py-1 text-[11px]"
            title={tr(lang, "Contagem de itens filtrados e página atual da tabela", "Filtered item count and current table page")}
          >
            {filtered.length} {tr(lang, "itens", "items")} · {tr(lang, "Pág.", "Page")}{" "}
            {safePage + 1}/{totalPages}
          </span>
          {totalPages > 1 && (
            <div className="flex gap-1.5">
              <button
                type="button"
                disabled={safePage === 0}
                onClick={() => setPage((p) => Math.max(0, p - 1))}
                title={tr(lang, "Página anterior", "Previous page")}
                className="hmi-btn h-7 w-7 rounded-full p-0 text-[11px]"
              >
                ←
              </button>
              <button
                type="button"
                disabled={safePage >= totalPages - 1}
                onClick={() => setPage((p) => Math.min(totalPages - 1, p + 1))}
                title={tr(lang, "Próxima página", "Next page")}
                className="hmi-btn h-7 w-7 rounded-full p-0 text-[11px]"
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
          <div
            role="button"
            tabIndex={0}
            onClick={() => {
              if (!busy) {
                setMappingOverride(null);
                void onPickXlsx(false);
              }
            }}
            onKeyDown={(e) => {
              if ((e.key === "Enter" || e.key === " ") && !busy) {
                e.preventDefault();
                setMappingOverride(null);
                void onPickXlsx(false);
              }
            }}
            className="neu-dropzone flex h-68 cursor-pointer flex-col items-center justify-center px-6 text-center"
          >
            <div style={{ color: "var(--hmi-emerald)" }} className="neu-icon-orb h-16 w-16">
              <FileSpreadsheet className="h-7 w-7" />
            </div>
            <p style={{ color: "var(--hmi-text)" }} className="mt-4 text-sm font-bold">
              {tr(lang, "Base de Tags vazia — clique para importar Excel (.xlsx)", "Tag Database is empty — click to import Excel (.xlsx)")}
            </p>
            <p style={{ color: "var(--hmi-muted)" }} className="mt-1.5 max-w-md text-xs leading-relaxed">
              {tr(
                lang,
                "Importe sua planilha Excel (.xlsx) para preencher automaticamente funções HMI, unidades e limites LL/L/H/HH em todos os P&IDs.",
                "Import your Excel (.xlsx) workbook to automatically populate HMI functions, units, and LL/L/H/HH alarm limits across all P&IDs."
              )}
            </p>
            <button
              type="button"
              disabled={busy}
              onClick={(e) => {
                e.stopPropagation();
                void onDownloadTemplate();
              }}
              title={tr(
                lang,
                "Baixar a planilha Excel padrão (.xlsx) pronta para preenchimento e posterior importação",
                "Download the standard Excel template (.xlsx) ready for filling and later import"
              )}
              className="hmi-btn hmi-btn-teal mt-4 h-9 px-4 text-xs"
            >
              <FileDown className="h-3.5 w-3.5" />
              <span>{tr(lang, "Baixar Planilha Padrão (.xlsx)", "Download Standard Template (.xlsx)")}</span>
            </button>
          </div>
        ) : (
          <div className="hmi-panel overflow-hidden">
            <table className="w-full border-collapse text-left text-xs">
              <thead
                style={{
                  backgroundColor: "var(--hmi-subtle)",
                  borderColor: "var(--hmi-divider)",
                  color: "var(--hmi-muted)",
                }}
                className="border-b text-[11px] font-bold uppercase tracking-wider"
              >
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
              <tbody>
                {visible.map((r) => (
                  <tr
                    key={r.tag}
                    style={{ borderColor: "var(--hmi-divider)" }}
                    className="border-b transition hover:bg-[var(--hmi-hover)]"
                  >
                    <td
                      style={{ color: "var(--hmi-text)" }}
                      className="font-mono-tech px-4 py-2 font-bold"
                    >
                      {r.tag}
                    </td>
                    <td
                      style={{ color: "var(--hmi-muted)" }}
                      className="max-w-xs truncate px-3 py-2"
                    >
                      {r.description || "—"}
                    </td>
                    <td
                      style={{ color: "var(--hmi-teal)" }}
                      className="font-mono-tech px-3 py-2 font-semibold"
                    >
                      {r.engineering_unit || "—"}
                    </td>
                    <td style={{ color: "var(--hmi-muted)" }} className="font-mono-tech px-2 py-2 text-center">
                      {formatAlarmLimit(r.alarms.ll) || "—"}
                    </td>
                    <td style={{ color: "var(--hmi-muted)" }} className="font-mono-tech px-2 py-2 text-center">
                      {formatAlarmLimit(r.alarms.l) || "—"}
                    </td>
                    <td style={{ color: "var(--hmi-muted)" }} className="font-mono-tech px-2 py-2 text-center">
                      {formatAlarmLimit(r.alarms.h) || "—"}
                    </td>
                    <td style={{ color: "var(--hmi-muted)" }} className="font-mono-tech px-2 py-2 text-center">
                      {formatAlarmLimit(r.alarms.hh) || "—"}
                    </td>
                    <td className="px-3 py-2">
                      <span
                        style={{ color: "var(--hmi-text)" }}
                        className="neu-badge px-2.5 py-0.5 text-[10px] font-semibold"
                      >
                        {tagStatusLabel(lang, formatTagStatus(r.status))}
                      </span>
                    </td>
                    <td className="px-4 py-2 text-right">
                      <div className="inline-flex items-center gap-1.5">
                        <button
                          type="button"
                          onClick={() => openEdit(r)}
                          className="hmi-btn h-7 w-7 justify-center rounded-full p-0"
                          title={tr(lang, "Editar", "Edit")}
                        >
                          <Edit2 className="h-3.5 w-3.5" />
                        </button>
                        <button
                          type="button"
                          onClick={() => setConfirmDelete(r.tag)}
                          className="hmi-btn hmi-btn-danger h-7 w-7 justify-center rounded-full p-0"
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
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/50 p-4 backdrop-blur-sm"
          onClick={() => !busy && void onCancelXlsx()}
        >
          <div
            role="dialog"
            aria-modal="true"
            className="hmi-panel flex max-h-[88vh] w-full max-w-3xl flex-col overflow-hidden rounded-3xl"
            onClick={(e) => e.stopPropagation()}
          >
            <div
              style={{ borderColor: "var(--hmi-divider)" }}
              className="flex items-center justify-between border-b px-5 py-4"
            >
              <div>
                <h2 style={{ color: "var(--hmi-text)" }} className="text-sm font-bold">
                  {tr(lang, "Importar Planilha Excel", "Import Excel Workbook")} ·{" "}
                  <span style={{ color: "var(--hmi-teal)" }} className="font-mono-tech">
                    {pendingXlsx.file_name}
                  </span>
                </h2>
                <p style={{ color: "var(--hmi-muted)" }} className="text-[11px]">
                  {pendingXlsx.preview.total_rows} {tr(lang, "linhas detectadas", "rows detected")}
                </p>
              </div>
              <button
                type="button"
                onClick={() => void onCancelXlsx()}
                title={tr(lang, "Fechar e cancelar importação da planilha (Esc)", "Close and cancel workbook import (Esc)")}
                className="hmi-btn h-8 w-8 justify-center rounded-full p-0"
              >
                <X className="h-4 w-4" />
              </button>
            </div>

            <div className="flex-1 space-y-4 overflow-y-auto p-5 text-xs">
              {/* Sheet + Mode */}
              <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
                <div>
                  <label style={{ color: "var(--hmi-text)" }} className="block font-bold">
                    {tr(lang, "Aba da Planilha", "Worksheet")}
                  </label>
                  <select
                    value={pendingXlsx.preview.selected_sheet}
                    onChange={(e) => {
                      setMappingOverride(null);
                      void onSwitchSheet(e.target.value);
                    }}
                    className="hmi-input mt-1 w-full px-3 py-2 text-xs"
                  >
                    {pendingXlsx.preview.sheet_names.map((s) => (
                      <option key={s} value={s}>
                        {s}
                      </option>
                    ))}
                  </select>
                </div>

                <div>
                  <label style={{ color: "var(--hmi-text)" }} className="block font-bold">
                    {tr(lang, "Modo de Importação", "Import Mode")}
                  </label>
                  <div className="neu-pill-track mt-1 grid w-full grid-cols-2">
                    <button
                      type="button"
                      onClick={() => setImportMode("Merge")}
                      title={tr(lang, "Atualiza tags existentes, adiciona novos e mantém os demais tags já cadastrados", "Updates existing tags, inserts new ones, and keeps other existing records")}
                      className={
                        importMode === "Merge"
                          ? "hmi-btn hmi-btn-teal justify-center px-3 py-1.5 text-xs"
                          : "neu-pill-item justify-center px-3 py-1.5 text-xs"
                      }
                    >
                      {tr(lang, "Mesclar (seguro)", "Merge (safe)")}
                    </button>
                    <button
                      type="button"
                      onClick={() => setImportMode("Replace")}
                      title={tr(lang, "Apaga toda a Base Excel atual e substitui apenas pelos tags desta planilha", "Clears the entire current Excel DB and replaces it with only this workbook's tags")}
                      className={
                        importMode === "Replace"
                          ? "hmi-btn hmi-btn-danger justify-center px-3 py-1.5 text-xs"
                          : "neu-pill-item justify-center px-3 py-1.5 text-xs"
                      }
                    >
                      {tr(lang, "Substituir base", "Replace DB")}
                    </button>
                  </div>
                </div>
              </div>

              {/* Column Mapping Grid */}
              <div>
                <div style={{ color: "var(--hmi-text)" }} className="mb-2 font-bold">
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
                      ["origin", tr(lang, "Origem", "Origin")],
                      ["updated_at", tr(lang, "Atualizado em", "Updated At")],
                    ] as Array<[keyof ColumnMapping, string]>
                  ).map(([field, label]) => (
                    <div key={field}>
                      <label style={{ color: "var(--hmi-muted)" }} className="block text-[11px]">
                        {label}
                      </label>
                      <select
                        value={activeMapping[field] ?? ""}
                        onChange={(e) => setMapField(field, e.target.value)}
                        className="hmi-input mt-1 w-full px-2 py-1.5 text-[11px]"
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
                <div className="hmi-subtle overflow-x-auto">
                  <table className="w-full text-left text-[11px]">
                    <thead style={{ backgroundColor: "var(--hmi-subtle)", color: "var(--hmi-muted)" }}>
                      <tr>
                        {pendingXlsx.preview.headers.slice(0, 7).map((h, i) => (
                          <th key={i} className="px-2.5 py-1.5 font-bold">
                            {h || `Col ${i + 1}`}
                          </th>
                        ))}
                      </tr>
                    </thead>
                    <tbody>
                      {pendingXlsx.preview.sample_rows.slice(0, 4).map((row, rIdx) => (
                        <tr key={rIdx} style={{ borderColor: "var(--hmi-divider)" }} className="border-t">
                          {row.slice(0, 7).map((cell, cIdx) => (
                            <td key={cIdx} style={{ color: "var(--hmi-text)" }} className="font-mono-tech px-2.5 py-1.5">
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

            <div
              style={{ borderColor: "var(--hmi-divider)" }}
              className="flex items-center justify-end gap-2 border-t px-5 py-3.5"
            >
              <button
                type="button"
                onClick={() => void onCancelXlsx()}
                title={tr(lang, "Cancelar importação sem alterar a Base Excel", "Cancel import without changing the Excel DB")}
                className="hmi-btn h-8 px-3.5 text-xs"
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
                title={tr(lang, "Executar a importação da aba e mapeamento configurados para a Base Excel", "Execute import of the selected worksheet and column mapping into the Excel DB")}
                className="hmi-btn hmi-btn-emerald h-8 px-4 text-xs"
              >
                {tr(lang, "Confirmar importação", "Confirm import")}
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Manual Add/Edit Tag Modal */}
      {modalOpen && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/50 p-4 backdrop-blur-sm"
          onClick={() => !busy && setModalOpen(false)}
        >
          <div
            role="dialog"
            aria-modal="true"
            className="hmi-panel w-full max-w-lg rounded-3xl"
            onClick={(e) => e.stopPropagation()}
          >
            <div
              style={{ borderColor: "var(--hmi-divider)" }}
              className="flex items-center justify-between border-b px-5 py-4"
            >
              <h2 style={{ color: "var(--hmi-text)" }} className="text-sm font-bold">
                {form.original_tag
                  ? tr(lang, "Editar Tag", "Edit Tag")
                  : tr(lang, "Novo Tag na Base", "New Tag Record")}
              </h2>
              <button
                type="button"
                onClick={() => setModalOpen(false)}
                title={tr(lang, "Fechar janela sem salvar (Esc)", "Close window without saving (Esc)")}
                className="hmi-btn h-8 w-8 justify-center rounded-full p-0"
              >
                <X className="h-4 w-4" />
              </button>
            </div>

            <div className="space-y-3 p-5 text-xs">
              {formErr && (
                <div
                  style={{
                    backgroundColor: "var(--hmi-danger-soft)",
                    borderColor: "var(--hmi-danger)",
                    color: "var(--hmi-danger)",
                  }}
                  className="rounded-xl border px-3 py-2 font-medium"
                >
                  {formErr}
                </div>
              )}

              <div className="grid grid-cols-2 gap-3">
                <div>
                  <label style={{ color: "var(--hmi-text)" }} className="block font-bold">
                    Tag *
                  </label>
                  <input
                    type="text"
                    value={form.tag}
                    onChange={(e) => setForm({ ...form, tag: e.target.value })}
                    placeholder="PIT-1001-08"
                    className="hmi-input font-mono-tech mt-1 w-full px-3 py-1.5 text-xs"
                  />
                </div>
                <div>
                  <label style={{ color: "var(--hmi-text)" }} className="block font-bold">
                    {tr(lang, "Tag de Função", "Function Tag")}
                  </label>
                  <input
                    type="text"
                    value={form.function_tag ?? ""}
                    onChange={(e) => setForm({ ...form, function_tag: e.target.value })}
                    placeholder="PI-1001-08"
                    className="hmi-input font-mono-tech mt-1 w-full px-3 py-1.5 text-xs"
                  />
                </div>
              </div>

              <div>
                <label style={{ color: "var(--hmi-text)" }} className="block font-bold">
                  {tr(lang, "Descrição", "Description")}
                </label>
                <input
                  type="text"
                  value={form.description}
                  onChange={(e) => setForm({ ...form, description: e.target.value })}
                  className="hmi-input mt-1 w-full px-3 py-1.5 text-xs"
                />
              </div>

              <div className="grid grid-cols-2 gap-3">
                <div>
                  <label style={{ color: "var(--hmi-text)" }} className="block font-bold">
                    {tr(lang, "Unidade de Engenharia", "Engineering Unit")}
                  </label>
                  <input
                    type="text"
                    value={form.engineering_unit}
                    onChange={(e) => setForm({ ...form, engineering_unit: e.target.value })}
                    placeholder="barg, degC, m3/h, %"
                    className="hmi-input font-mono-tech mt-1 w-full px-3 py-1.5 text-xs"
                  />
                </div>
                <div>
                  <label style={{ color: "var(--hmi-text)" }} className="block font-bold">
                    Status
                  </label>
                  <select
                    value={form.status}
                    onChange={(e) => setForm({ ...form, status: e.target.value })}
                    className="hmi-input mt-1 w-full px-3 py-1.5 text-xs"
                  >
                    <option value="Active">{tagStatusLabel(lang, "Active")}</option>
                    <option value="Inactive">{tagStatusLabel(lang, "Inactive")}</option>
                    <option value="Struck">{tagStatusLabel(lang, "Struck")}</option>
                    <option value="Future">{tagStatusLabel(lang, "Future")}</option>
                    {form.status &&
                      !["Active", "Inactive", "Struck", "Future"].includes(form.status) && (
                        <option value={form.status}>{form.status}</option>
                      )}
                  </select>
                </div>
              </div>

              <div>
                <label style={{ color: "var(--hmi-text)" }} className="block font-bold">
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
                      className="hmi-input font-mono-tech px-2.5 py-1.5 text-center text-xs"
                    />
                  ))}
                </div>
              </div>
            </div>

            <div
              style={{ borderColor: "var(--hmi-divider)" }}
              className="flex items-center justify-end gap-2 border-t px-5 py-3.5"
            >
              <button
                type="button"
                onClick={() => setModalOpen(false)}
                title={tr(lang, "Descartar alterações e fechar", "Discard changes and close")}
                className="hmi-btn h-8 px-3.5 text-xs"
              >
                {tr(lang, "Cancelar", "Cancel")}
              </button>
              <button
                type="button"
                disabled={busy}
                onClick={() => void submitForm()}
                title={tr(lang, "Gravar este tag na Base Excel persistida", "Save this tag record to the persisted Excel DB")}
                className="hmi-btn hmi-btn-teal h-8 px-4 text-xs"
              >
                {tr(lang, "Salvar Tag", "Save Tag")}
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Confirm Delete Dialog */}
      {confirmDelete && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/50 p-4 backdrop-blur-sm"
          onClick={() => !busy && setConfirmDelete(null)}
        >
          <div
            role="dialog"
            aria-modal="true"
            className="hmi-panel w-full max-w-sm rounded-3xl p-5"
            onClick={(e) => e.stopPropagation()}
          >
            <h3 style={{ color: "var(--hmi-text)" }} className="text-sm font-bold">
              {tr(lang, "Excluir tag da base?", "Delete tag from database?")}
            </h3>
            <p style={{ color: "var(--hmi-muted)" }} className="mt-1.5 text-xs">
              {tr(
                lang,
                `O tag ${confirmDelete} será removido permanentemente do arquivo local.`,
                `Tag ${confirmDelete} will be permanently removed from the local database.`
              )}
            </p>
            <div className="mt-5 flex justify-end gap-2">
              <button
                type="button"
                disabled={busy}
                onClick={() => setConfirmDelete(null)}
                title={tr(lang, "Manter o tag na Base Excel", "Keep the tag in the Excel DB")}
                className="hmi-btn h-8 px-3.5 text-xs"
              >
                {tr(lang, "Cancelar", "Cancel")}
              </button>
              <button
                type="button"
                disabled={busy}
                onClick={() => {
                  const t = confirmDelete;
                  setConfirmDelete(null);
                  void onDeleteTag(t);
                }}
                title={tr(lang, "Remover permanentemente este tag da Base Excel", "Permanently remove this tag from the Excel DB")}
                className="hmi-btn hmi-btn-danger h-8 px-3.5 text-xs"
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
