import { useEffect, useMemo, useState } from "react";
import {
  ArrowRight,
  Check,
  CheckCheck,
  Clock,
  FileUp,
  Save,
  Search,
  Sparkles,
  X,
} from "lucide-react";
import {
  formatAlarmLimit,
  type ActiveNav,
  type AppSnapshot,
  type UpdateInstrumentInput,
} from "../types";
import { decisionLabel, sourceLabel, tr, type Lang } from "../i18n";

interface ReviewStepProps {
  snapshot: AppSnapshot;
  selectedIndex: number | null;
  onSelectIndex: (idx: number | null) => void;
  onUpdateInstrument: (input: UpdateInstrumentInput) => Promise<void>;
  onBulkDecision: (indices: number[], decision: string) => Promise<void>;
  onRunAutoAssign: () => Promise<void>;
  onNavigate: (nav: ActiveNav) => void;
  busy: boolean;
  lang: Lang;
}

type StatusFilter = "all" | "pending" | "accepted" | "rejected" | "unmapped";

export function ReviewStep({
  snapshot,
  selectedIndex,
  onSelectIndex,
  onUpdateInstrument,
  onBulkDecision,
  onRunAutoAssign,
  onNavigate,
  busy,
  lang,
}: ReviewStepProps) {
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState<StatusFilter>("all");

  const instruments = snapshot.project.instruments;
  const ready = !busy;

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return instruments
      .map((inst, index) => ({ inst, index }))
      .filter(({ inst }) => {
        if (filter === "pending" && inst.decision !== "pending") return false;
        if (filter === "accepted" && inst.decision !== "accepted") return false;
        if (filter === "rejected" && inst.decision !== "rejected") return false;
        if (filter === "unmapped" && inst.function.trim() !== "") return false;
        if (!q) return true;
        return `${inst.tag} ${inst.function} ${inst.unit} ${inst.description ?? ""} ${inst.assignment_source ?? ""}`
          .toLowerCase()
          .includes(q);
      });
  }, [instruments, query, filter]);

  const activeIdx =
    selectedIndex !== null && selectedIndex < instruments.length
      ? selectedIndex
      : filtered.length > 0
        ? filtered[0].index
        : null;

  const activeInst = activeIdx !== null ? instruments[activeIdx] : null;

  const [editFn, setEditFn] = useState("");
  const [editUnit, setEditUnit] = useState("");
  const [editDesc, setEditDesc] = useState("");

  useEffect(() => {
    if (activeInst) {
      setEditFn(activeInst.function);
      setEditUnit(activeInst.unit);
      setEditDesc(activeInst.description ?? "");
    }
  }, [activeIdx, activeInst?.tag, activeInst?.function, activeInst?.unit, activeInst?.description]);

  if (instruments.length === 0) {
    return (
      <div className="flex h-full flex-col items-center justify-center p-8 text-center">
        <div className="flex h-14 w-14 items-center justify-center rounded-2xl bg-slate-200/70 text-slate-500 dark:bg-slate-800 dark:text-slate-400">
          <FileUp className="h-6 w-6" />
        </div>
        <h2 className="mt-4 text-base font-semibold text-slate-900 dark:text-slate-100">
          {tr(lang, "Nenhum P&ID carregado", "No P&ID loaded")}
        </h2>
        <p className="mt-1 max-w-md text-xs text-slate-500 dark:text-slate-400">
          {tr(
            lang,
            "Arraste ou selecione um arquivo PDF, DXF, DWG ou Excel (.xlsx) na aba Importar.",
            "Drag or select a PDF, DXF, DWG, or Excel (.xlsx) file on the Import tab."
          )}
        </p>
        <button
          type="button"
          onClick={() => onNavigate("import")}
          className="mt-5 inline-flex items-center gap-1.5 rounded-lg bg-sky-600 px-4 py-2 text-xs font-semibold text-white transition hover:bg-sky-500"
        >
          {tr(lang, "Abrir arquivo", "Open file")}
          <ArrowRight className="h-3.5 w-3.5" />
        </button>
      </div>
    );
  }

  const pendingFilteredIndices = filtered
    .filter(({ inst }) => inst.decision !== "accepted")
    .map(({ index }) => index);

  const isDirty =
    activeInst !== null &&
    (editFn.trim() !== activeInst.function ||
      editUnit.trim() !== activeInst.unit ||
      editDesc.trim() !== (activeInst.description ?? ""));

  const saveEdit = async (decisionOverride?: string) => {
    if (activeIdx === null || !activeInst) return;
    await onUpdateInstrument({
      index: activeIdx,
      function: editFn,
      unit: editUnit,
      description: editDesc,
      decision: decisionOverride ?? activeInst.decision,
    });
  };

  return (
    <div className="flex h-full flex-col overflow-hidden">
      {/* Top Toolbar */}
      <div className="flex flex-wrap items-center justify-between gap-3 border-b border-slate-200 bg-white px-5 py-3 dark:border-slate-800/80 dark:bg-[#0f1623]">
        <div className="flex flex-wrap items-center gap-3">
          <div className="relative">
            <Search className="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-slate-400" />
            <input
              type="text"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder={tr(lang, "Buscar tag, função, unidade…", "Search tag, function, unit…")}
              className="w-60 rounded-lg border border-slate-200 bg-slate-50 py-1.5 pl-8 pr-3 text-xs text-slate-800 outline-none focus:border-sky-500 focus:bg-white dark:border-slate-700/80 dark:bg-slate-900 dark:text-slate-100"
            />
          </div>

          <div className="flex items-center gap-1 rounded-lg bg-slate-100 p-0.5 dark:bg-slate-900">
            {(
              [
                ["all", tr(lang, "Todos", "All"), snapshot.quality.total],
                ["pending", tr(lang, "Para revisar", "To review"), snapshot.quality.pending],
                ["accepted", tr(lang, "Prontos", "Ready"), snapshot.quality.accepted],
                ["rejected", tr(lang, "Rejeitados", "Rejected"), snapshot.quality.rejected],
                ["unmapped", tr(lang, "Sem função", "Unmapped"), snapshot.quality.orphans.length],
              ] as Array<[StatusFilter, string, number]>
            ).map(([id, label, count]) => (
              <button
                key={id}
                type="button"
                onClick={() => setFilter(id)}
                className={`flex items-center gap-1.5 rounded-md px-2.5 py-1 text-[11px] font-medium transition ${
                  filter === id
                    ? "bg-white text-slate-900 shadow-xs dark:bg-slate-800 dark:text-slate-100"
                    : "text-slate-500 hover:text-slate-800 dark:text-slate-400 dark:hover:text-slate-200"
                }`}
              >
                <span>{label}</span>
                <span className="font-mono-tech text-[10px] opacity-70">{count}</span>
              </button>
            ))}
          </div>
        </div>

        <div className="flex items-center gap-2">
          <button
            type="button"
            disabled={!ready}
            onClick={() => void onRunAutoAssign()}
            className="inline-flex items-center gap-1.5 rounded-lg border border-sky-500/40 bg-sky-500/10 px-3 py-1.5 text-xs font-semibold text-sky-700 transition hover:bg-sky-500/20 disabled:opacity-40 dark:text-sky-300"
          >
            <Sparkles className="h-3.5 w-3.5" />
            {tr(lang, "Reexecutar ISA-5.1", "Re-run ISA-5.1")}
          </button>

          {pendingFilteredIndices.length > 0 && (
            <button
              type="button"
              disabled={!ready}
              onClick={() => void onBulkDecision(pendingFilteredIndices, "accepted")}
              className="inline-flex items-center gap-1.5 rounded-lg border border-emerald-500/40 bg-emerald-500/10 px-3 py-1.5 text-xs font-semibold text-emerald-700 transition hover:bg-emerald-500/20 disabled:opacity-40 dark:text-emerald-300"
            >
              <CheckCheck className="h-3.5 w-3.5" />
              {tr(
                lang,
                `Marcar prontos (${pendingFilteredIndices.length})`,
                `Mark ready (${pendingFilteredIndices.length})`
              )}
            </button>
          )}

          <button
            type="button"
            onClick={() => onNavigate("preview")}
            className="inline-flex items-center gap-1.5 rounded-lg border border-slate-200 bg-white px-3 py-1.5 text-xs font-semibold text-slate-700 transition hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-900 dark:text-slate-200 dark:hover:bg-slate-800"
          >
            {tr(lang, "Ver desenho", "View drawing")}
          </button>

          <button
            type="button"
            onClick={() => onNavigate("export")}
            className="inline-flex items-center gap-1.5 rounded-lg bg-emerald-600 px-3 py-1.5 text-xs font-semibold text-white transition hover:bg-emerald-500"
          >
            {tr(lang, "Exportar", "Export")}
            <ArrowRight className="h-3.5 w-3.5" />
          </button>
        </div>
      </div>

      {/* Split Master-Detail Body */}
      <div className="flex min-h-0 flex-1 overflow-hidden">
        {/* Left: Data Table */}
        <div className="flex-1 overflow-y-auto">
          <table className="w-full border-collapse text-left text-xs">
            <thead className="sticky top-0 z-10 border-b border-slate-200 bg-slate-50/95 backdrop-blur dark:border-slate-800 dark:bg-[#0f1623]/95">
              <tr className="text-[11px] font-semibold uppercase tracking-wider text-slate-500 dark:text-slate-400">
                <th className="px-4 py-2.5">Tag</th>
                <th className="px-3 py-2.5">{tr(lang, "Função HMI", "HMI Function")}</th>
                <th className="px-3 py-2.5">{tr(lang, "Unidade", "Unit")}</th>
                <th className="px-3 py-2.5">{tr(lang, "Origem", "Source")}</th>
                <th className="px-4 py-2.5 text-right">{tr(lang, "Status", "Status")}</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-200/70 dark:divide-slate-800/70">
              {filtered.map(({ inst, index }) => {
                const isSelected = index === activeIdx;
                return (
                  <tr
                    key={`${inst.tag}-${index}`}
                    onClick={() => onSelectIndex(index)}
                    className={`cursor-pointer transition-colors ${
                      isSelected
                        ? "bg-sky-500/12 dark:bg-sky-500/15"
                        : "hover:bg-slate-100/70 dark:hover:bg-slate-800/40"
                    }`}
                  >
                    <td className="font-mono-tech px-4 py-2.5 font-semibold text-slate-900 dark:text-slate-100">
                      {inst.tag}
                    </td>
                    <td className="font-mono-tech px-3 py-2.5 text-slate-700 dark:text-slate-200">
                      {inst.function || <span className="text-slate-400">—</span>}
                    </td>
                    <td className="font-mono-tech px-3 py-2.5 text-slate-700 dark:text-slate-300">
                      {inst.unit || <span className="text-slate-400">—</span>}
                    </td>
                    <td className="px-3 py-2.5">
                      <span className="rounded bg-slate-100 px-1.5 py-0.5 text-[10px] font-medium text-slate-600 dark:bg-slate-800 dark:text-slate-300">
                        {sourceLabel(lang, inst.assignment_source)}
                      </span>
                    </td>
                    <td className="px-4 py-2.5 text-right">
                      <span
                        className={`inline-flex items-center rounded-full px-2 py-0.5 text-[10px] font-semibold ${
                          inst.decision === "accepted"
                            ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300"
                            : inst.decision === "rejected"
                              ? "bg-red-500/15 text-red-700 dark:text-red-300"
                              : "bg-amber-500/15 text-amber-700 dark:text-amber-300"
                        }`}
                      >
                        {decisionLabel(lang, inst.decision)}
                      </span>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>

          {filtered.length === 0 && (
            <div className="p-10 text-center text-xs text-slate-500 dark:text-slate-400">
              {tr(lang, "Nenhum tag corresponde ao filtro atual.", "No tags match the current filter.")}
            </div>
          )}
        </div>

        {/* Right: Sticky Inspector */}
        <aside className="flex w-92 shrink-0 flex-col border-l border-slate-200 bg-white dark:border-slate-800/80 dark:bg-[#111927]">
          {activeInst ? (
            <div className="flex h-full flex-col overflow-y-auto p-5 space-y-5">
              {/* Tag Header */}
              <div>
                <div className="flex items-center justify-between gap-2">
                  <span className="font-mono-tech text-lg font-bold tracking-tight text-slate-900 dark:text-slate-50">
                    {activeInst.tag}
                  </span>
                  <span
                    className={`rounded-full px-2.5 py-0.5 text-[11px] font-semibold ${
                      activeInst.decision === "accepted"
                        ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300"
                        : activeInst.decision === "rejected"
                          ? "bg-red-500/15 text-red-700 dark:text-red-300"
                          : "bg-amber-500/15 text-amber-700 dark:text-amber-300"
                    }`}
                  >
                    {decisionLabel(lang, activeInst.decision)}
                  </span>
                </div>
                <div className="mt-1 flex flex-wrap items-center gap-2 text-[11px] text-slate-500 dark:text-slate-400">
                  <span>{activeInst.layer}</span>
                  <span>·</span>
                  <span>
                    {tr(lang, "Origem", "Source")}:{" "}
                    <strong className="text-slate-700 dark:text-slate-200">
                      {sourceLabel(lang, activeInst.assignment_source)}
                    </strong>
                  </span>
                </div>
              </div>

              {/* Decision Action Buttons */}
              <div className="grid grid-cols-3 gap-2">
                <button
                  type="button"
                  disabled={!ready}
                  onClick={() => void saveEdit("accepted")}
                  className={`inline-flex items-center justify-center gap-1 rounded-lg py-2 text-xs font-semibold transition ${
                    activeInst.decision === "accepted"
                      ? "bg-emerald-600 text-white shadow-xs"
                      : "border border-emerald-500/35 bg-emerald-500/10 text-emerald-700 hover:bg-emerald-500/20 dark:text-emerald-300"
                  }`}
                >
                  <Check className="h-3.5 w-3.5" />
                  {tr(lang, "Aceitar", "Accept")}
                </button>
                <button
                  type="button"
                  disabled={!ready}
                  onClick={() => void saveEdit("pending")}
                  className={`inline-flex items-center justify-center gap-1 rounded-lg py-2 text-xs font-semibold transition ${
                    activeInst.decision === "pending"
                      ? "bg-amber-500 text-slate-950 shadow-xs"
                      : "border border-amber-500/35 bg-amber-500/10 text-amber-700 hover:bg-amber-500/20 dark:text-amber-300"
                  }`}
                >
                  <Clock className="h-3.5 w-3.5" />
                  {tr(lang, "Pendente", "Pending")}
                </button>
                <button
                  type="button"
                  disabled={!ready}
                  onClick={() => void saveEdit("rejected")}
                  className={`inline-flex items-center justify-center gap-1 rounded-lg py-2 text-xs font-semibold transition ${
                    activeInst.decision === "rejected"
                      ? "bg-red-600 text-white shadow-xs"
                      : "border border-red-500/35 bg-red-500/10 text-red-700 hover:bg-red-500/20 dark:text-red-300"
                  }`}
                >
                  <X className="h-3.5 w-3.5" />
                  {tr(lang, "Rejeitar", "Reject")}
                </button>
              </div>

              {/* Inline Engineering Fields */}
              <div className="space-y-3 border-t border-slate-200 pt-4 dark:border-slate-800">
                <div>
                  <label className="block text-[11px] font-semibold text-slate-600 dark:text-slate-300">
                    {tr(lang, "Função HMI (Function Tag)", "HMI Function Tag")}
                  </label>
                  <input
                    type="text"
                    value={editFn}
                    onChange={(e) => setEditFn(e.target.value)}
                    placeholder="PI-1001-08"
                    className="font-mono-tech mt-1 w-full rounded-lg border border-slate-200 bg-slate-50 px-3 py-1.5 text-xs text-slate-900 outline-none focus:border-sky-500 focus:bg-white dark:border-slate-700 dark:bg-slate-900 dark:text-slate-100"
                  />
                </div>

                <div>
                  <label className="block text-[11px] font-semibold text-slate-600 dark:text-slate-300">
                    {tr(lang, "Unidade de Engenharia", "Engineering Unit")}
                  </label>
                  <input
                    type="text"
                    list="pid2hmi-unit-catalog"
                    value={editUnit}
                    onChange={(e) => setEditUnit(e.target.value)}
                    placeholder="barg, degC, m3/h, %"
                    className="font-mono-tech mt-1 w-full rounded-lg border border-slate-200 bg-slate-50 px-3 py-1.5 text-xs text-slate-900 outline-none focus:border-sky-500 focus:bg-white dark:border-slate-700 dark:bg-slate-900 dark:text-slate-100"
                  />
                  <datalist id="pid2hmi-unit-catalog">
                    {snapshot.catalog.units.map((u) => (
                      <option key={u.canonical} value={u.canonical} />
                    ))}
                  </datalist>
                </div>

                <div>
                  <label className="block text-[11px] font-semibold text-slate-600 dark:text-slate-300">
                    {tr(lang, "Descrição", "Description")}
                  </label>
                  <textarea
                    rows={2}
                    value={editDesc}
                    onChange={(e) => setEditDesc(e.target.value)}
                    placeholder={tr(lang, "Descrição do instrumento…", "Instrument description…")}
                    className="mt-1 w-full rounded-lg border border-slate-200 bg-slate-50 px-3 py-1.5 text-xs text-slate-900 outline-none focus:border-sky-500 focus:bg-white dark:border-slate-700 dark:bg-slate-900 dark:text-slate-100"
                  />
                </div>

                {isDirty && (
                  <button
                    type="button"
                    disabled={!ready}
                    onClick={() => void saveEdit()}
                    className="inline-flex w-full items-center justify-center gap-1.5 rounded-lg bg-sky-600 py-2 text-xs font-semibold text-white transition hover:bg-sky-500"
                  >
                    <Save className="h-3.5 w-3.5" />
                    {tr(lang, "Salvar alterações do tag", "Save tag changes")}
                  </button>
                )}
              </div>

              {/* Alarm Limits */}
              {activeInst.alarms &&
                (activeInst.alarms.ll ||
                  activeInst.alarms.l ||
                  activeInst.alarms.h ||
                  activeInst.alarms.hh) && (
                  <div className="space-y-2 border-t border-slate-200 pt-4 dark:border-slate-800">
                    <div className="text-[11px] font-semibold uppercase tracking-wider text-slate-500 dark:text-slate-400">
                      {tr(lang, "Limites de Alarme", "Alarm Limits")}
                    </div>
                    <div className="grid grid-cols-4 gap-1.5 text-center">
                      {(
                        [
                          ["LL", activeInst.alarms.ll, "text-red-600 dark:text-red-400"],
                          ["L", activeInst.alarms.l, "text-amber-600 dark:text-amber-400"],
                          ["H", activeInst.alarms.h, "text-amber-600 dark:text-amber-400"],
                          ["HH", activeInst.alarms.hh, "text-red-600 dark:text-red-400"],
                        ] as const
                      ).map(([lbl, val, color]) => (
                        <div
                          key={lbl}
                          className="rounded-lg border border-slate-200 bg-slate-50 px-1.5 py-2 dark:border-slate-800 dark:bg-slate-900/70"
                        >
                          <div className={`text-[10px] font-bold ${color}`}>{lbl}</div>
                          <div className="font-mono-tech mt-0.5 text-xs font-medium text-slate-800 dark:text-slate-100">
                            {formatAlarmLimit(val) || "—"}
                          </div>
                        </div>
                      ))}
                    </div>
                  </div>
                )}

              {/* Spatial / PDF Traceability */}
              <div className="space-y-1.5 border-t border-slate-200 pt-4 text-[11px] text-slate-500 dark:border-slate-800 dark:text-slate-400">
                <div className="font-semibold uppercase tracking-wider">
                  {tr(lang, "Rastreabilidade", "Traceability")}
                </div>
                <div className="font-mono-tech">
                  X={activeInst.x !== null ? activeInst.x.toFixed(1) : "—"} · Y=
                  {activeInst.y !== null ? activeInst.y.toFixed(1) : "—"}
                  {activeInst.handle ? ` · handle ${activeInst.handle}` : ""}
                </div>
                {activeInst.pdf_sources?.map((src, i) => (
                  <div
                    key={i}
                    className="rounded-md bg-slate-50 p-2 font-mono-tech text-[10px] dark:bg-slate-900/70"
                  >
                    PDF p.{src.page} · {src.method} · {src.raw_text.replace(/\n/g, " / ")}
                  </div>
                ))}
              </div>
            </div>
          ) : (
            <div className="flex h-full items-center justify-center p-6 text-center text-xs text-slate-400">
              {tr(
                lang,
                "Selecione um tag na lista para inspecionar e editar.",
                "Select a tag in the list to inspect and edit."
              )}
            </div>
          )}
        </aside>
      </div>
    </div>
  );
}
