import { useEffect, useMemo, useState } from "react";
import {
  ArrowRight,
  Check,
  CheckCheck,
  Clock,
  FileUp,
  Plus,
  Save,
  Search,
  Sparkles,
  X,
} from "lucide-react";
import {
  formatAlarmLimit,
  type ActiveNav,
  type AddInstrumentInput,
  type AppSnapshot,
  type AttachmentRef,
  type SafetyClassification,
  type SafetyFunction,
  type UpdateInstrumentInput,
} from "../types";
import { decisionLabel, sourceLabel, tr, type Lang } from "../i18n";

const DEFAULT_SAFETY: SafetyClassification = {
  functions: [],
  provenance: "unknown",
  confirmation: "unverified",
  note: null,
};

const UNASSIGNED_ATTACH: AttachmentRef = { kind: "unassigned" };

function attachmentKey(a?: AttachmentRef): string {
  if (!a) return "unassigned";
  if (a.kind === "equipment") return `eq:${a.tag}`;
  if (a.kind === "valve") return `v:${a.tag}`;
  if (a.kind === "drain_line") return `drain:${a.branch}`;
  if (a.kind === "aux_zone") return `aux:${a.zone}`;
  return a.kind;
}

function attachmentFromKey(k: string): AttachmentRef {
  if (
    k === "unassigned" ||
    k === "main_suction" ||
    k === "main_discharge" ||
    k === "recycle_line" ||
    k === "flare_line"
  ) {
    return { kind: k };
  }
  if (k.startsWith("eq:")) return { kind: "equipment", tag: k.slice(3) };
  if (k.startsWith("v:")) return { kind: "valve", tag: k.slice(2) };
  if (k.startsWith("drain:")) return { kind: "drain_line", branch: Number(k.slice(6)) || 0 };
  if (k.startsWith("aux:")) return { kind: "aux_zone", zone: k.slice(4) };
  return UNASSIGNED_ATTACH;
}

interface ReviewStepProps {
  snapshot: AppSnapshot;
  selectedIndex: number | null;
  onSelectIndex: (idx: number | null) => void;
  onAddInstrument: (input: AddInstrumentInput) => Promise<void>;
  onUpdateInstrument: (input: UpdateInstrumentInput) => Promise<void>;
  onBulkDecision: (indices: number[], decision: string) => Promise<void>;
  onBulkSafety?: (indices: number[], safety: SafetyClassification) => Promise<void>;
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
  onAddInstrument,
  onUpdateInstrument,
  onBulkDecision,
  onBulkSafety,
  onRunAutoAssign,
  onNavigate,
  busy,
  lang,
}: ReviewStepProps) {
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState<StatusFilter>("all");
  const [addOpen, setAddOpen] = useState(false);
  const [addErr, setAddErr] = useState<string | null>(null);
  const [addForm, setAddForm] = useState<AddInstrumentInput>({
    tag: "",
    function: "",
    unit: "",
    description: "",
    layer: "MANUAL",
    attached_to: UNASSIGNED_ATTACH,
  });

  const instruments = snapshot.project.instruments;
  const ready = !busy;

  useEffect(() => {
    if (!addOpen) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") setAddOpen(false);
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [addOpen]);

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
    selectedIndex !== null && filtered.some(({ index }) => index === selectedIndex)
      ? selectedIndex
      : filtered.length > 0
        ? filtered[0].index
        : null;

  const activeInst = activeIdx !== null ? instruments[activeIdx] : null;

  const [editFn, setEditFn] = useState("");
  const [editUnit, setEditUnit] = useState("");
  const [editDesc, setEditDesc] = useState("");
  const [editLL, setEditLL] = useState("");
  const [editL, setEditL] = useState("");
  const [editH, setEditH] = useState("");
  const [editHH, setEditHH] = useState("");
  const [editSafety, setEditSafety] = useState<SafetyClassification>(DEFAULT_SAFETY);
  const [editAttach, setEditAttach] = useState<AttachmentRef>(UNASSIGNED_ATTACH);

  useEffect(() => {
    if (activeInst) {
      setEditFn(activeInst.function);
      setEditUnit(activeInst.unit);
      setEditDesc(activeInst.description ?? "");
      setEditLL(formatAlarmLimit(activeInst.alarms?.ll));
      setEditL(formatAlarmLimit(activeInst.alarms?.l));
      setEditH(formatAlarmLimit(activeInst.alarms?.h));
      setEditHH(formatAlarmLimit(activeInst.alarms?.hh));
      setEditSafety(activeInst.safety ?? DEFAULT_SAFETY);
      setEditAttach(activeInst.attached_to ?? UNASSIGNED_ATTACH);
    }
  }, [
    activeIdx,
    activeInst?.tag,
    activeInst?.function,
    activeInst?.unit,
    activeInst?.description,
    activeInst?.alarms?.ll,
    activeInst?.alarms?.l,
    activeInst?.alarms?.h,
    activeInst?.alarms?.hh,
    activeInst?.safety,
    activeInst?.attached_to,
  ]);

  const openAddModal = () => {
    setAddErr(null);
    setAddForm({
      tag: "",
      function: "",
      unit: "",
      description: "",
      layer: "MANUAL",
      attached_to: UNASSIGNED_ATTACH,
    });
    setAddOpen(true);
  };

  const submitAddForm = async () => {
    setAddErr(null);
    try {
      await onAddInstrument(addForm);
      setAddOpen(false);
    } catch (e) {
      setAddErr(String(e));
    }
  };

  const addModal = addOpen ? (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/65 p-4 backdrop-blur-xs"
      onClick={() => setAddOpen(false)}
    >
      <div
        className="hmi-panel w-full max-w-md rounded-2xl shadow-2xl"
        onClick={(e) => e.stopPropagation()}
      >
        <div
          style={{ borderColor: "var(--hmi-border)" }}
          className="flex items-center justify-between border-b px-5 py-4"
        >
          <h2 className="text-sm font-bold">
            {tr(lang, "Adicionar Tag Manualmente", "Add Tag Manually")}
          </h2>
          <button
            type="button"
            onClick={() => setAddOpen(false)}
            className="hmi-btn h-8 w-8 justify-center p-0"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="space-y-3 p-5 text-xs">
          {addErr && (
            <div
              style={{
                backgroundColor: "var(--hmi-danger-soft)",
                borderColor: "var(--hmi-danger)",
                color: "var(--hmi-danger)",
              }}
              className="rounded-lg border px-3 py-2 font-medium"
            >
              {addErr}
            </div>
          )}

          <div className="grid grid-cols-2 gap-3">
            <div>
              <label style={{ color: "var(--hmi-muted)" }} className="block font-bold">
                Tag *
              </label>
              <input
                type="text"
                value={addForm.tag}
                onChange={(e) => setAddForm({ ...addForm, tag: e.target.value })}
                placeholder="PIT-101"
                className="hmi-input font-mono-tech mt-1 w-full px-3 py-1.5 text-xs"
              />
            </div>
            <div>
              <label style={{ color: "var(--hmi-muted)" }} className="block font-bold">
                {tr(lang, "Função HMI", "HMI Function")}
              </label>
              <input
                type="text"
                value={addForm.function}
                onChange={(e) => setAddForm({ ...addForm, function: e.target.value })}
                placeholder="PI-101"
                className="hmi-input font-mono-tech mt-1 w-full px-3 py-1.5 text-xs"
              />
            </div>
          </div>

          <div className="grid grid-cols-2 gap-3">
            <div>
              <label style={{ color: "var(--hmi-muted)" }} className="block font-bold">
                {tr(lang, "Unidade", "Unit")}
              </label>
              <input
                type="text"
                list="pid2hmi-add-unit-catalog"
                value={addForm.unit}
                onChange={(e) => setAddForm({ ...addForm, unit: e.target.value })}
                placeholder="barg, degC, m3/h, %"
                className="hmi-input font-mono-tech mt-1 w-full px-3 py-1.5 text-xs"
              />
              <datalist id="pid2hmi-add-unit-catalog">
                {snapshot.catalog.units.map((u) => (
                  <option key={u.canonical} value={u.canonical} />
                ))}
              </datalist>
            </div>
            <div>
              <label style={{ color: "var(--hmi-muted)" }} className="block font-bold">
                {tr(lang, "Camada / Área", "Layer / Area")}
              </label>
              <input
                type="text"
                value={addForm.layer}
                onChange={(e) => setAddForm({ ...addForm, layer: e.target.value })}
                placeholder="MANUAL"
                className="hmi-input font-mono-tech mt-1 w-full px-3 py-1.5 text-xs"
              />
            </div>
          </div>

          <div>
            <label style={{ color: "var(--hmi-muted)" }} className="block font-bold">
              {tr(lang, "Descrição", "Description")}
            </label>
            <input
              type="text"
              value={addForm.description}
              onChange={(e) => setAddForm({ ...addForm, description: e.target.value })}
              placeholder={tr(lang, "Ex.: Pressão de descarga da bomba P-101A", "e.g., Pump P-101A discharge pressure")}
              className="hmi-input mt-1 w-full px-3 py-1.5 text-xs"
            />
          </div>

          <div>
            <label style={{ color: "var(--hmi-muted)" }} className="block font-bold">
              {tr(lang, "Associação Hidráulica (Opcional)", "Hydraulic Attachment (Optional)")}
            </label>
            <select
              value={attachmentKey(addForm.attached_to)}
              onChange={(e) =>
                setAddForm({ ...addForm, attached_to: attachmentFromKey(e.target.value) })
              }
              className="hmi-input mt-1 w-full px-3 py-1.5 text-xs"
            >
              <option value="unassigned">
                {tr(lang, "Não associado / pendente (padrão)", "Unassigned / pending (default)")}
              </option>
              <option value="main_suction">{tr(lang, "Sucção principal", "Main suction")}</option>
              <option value="main_discharge">
                {tr(lang, "Descarga principal", "Main discharge")}
              </option>
              <option value="recycle_line">{tr(lang, "Linha de reciclo", "Recycle line")}</option>
              <option value="flare_line">
                {tr(lang, "Linha de alívio / flare", "Relief / flare line")}
              </option>
            </select>
          </div>
        </div>

        <div
          style={{ borderColor: "var(--hmi-border)" }}
          className="flex items-center justify-end gap-2 border-t px-5 py-3.5"
        >
          <button
            type="button"
            onClick={() => setAddOpen(false)}
            className="hmi-btn h-8 px-3.5 text-xs"
          >
            {tr(lang, "Cancelar", "Cancel")}
          </button>
          <button
            type="button"
            disabled={!ready || addForm.tag.trim() === ""}
            onClick={() => void submitAddForm()}
            className="hmi-btn hmi-btn-teal h-8 px-4 text-xs"
          >
            <Plus className="h-3.5 w-3.5" />
            <span>{tr(lang, "Adicionar Tag", "Add Tag")}</span>
          </button>
        </div>
      </div>
    </div>
  ) : null;

  if (instruments.length === 0) {
    return (
      <div className="flex h-full flex-col items-center justify-center p-8 text-center">
        <div className="flex h-14 w-14 items-center justify-center rounded-2xl bg-slate-200/70 text-slate-500 dark:bg-slate-800 dark:text-slate-400">
          <FileUp className="h-6 w-6" />
        </div>
        <h2 style={{ color: "var(--hmi-text)" }} className="mt-4 text-base font-bold">
          {tr(lang, "Nenhum P&ID carregado", "No P&ID loaded")}
        </h2>
        <p style={{ color: "var(--hmi-muted)" }} className="mt-1 max-w-md text-xs">
          {tr(
            lang,
            "Arraste ou selecione um arquivo PDF, DXF, DWG, Excel (.xlsx), CSV ou JSON na aba Importar — ou adicione tags manualmente.",
            "Drag or select a PDF, DXF, DWG, Excel (.xlsx), CSV, or JSON file on the Import tab — or add tags manually."
          )}
        </p>
        <div className="mt-5 flex flex-wrap items-center justify-center gap-2.5">
          <button
            type="button"
            onClick={() => onNavigate("import")}
            className="hmi-btn hmi-btn-teal h-9 px-4 text-xs"
          >
            {tr(lang, "Abrir arquivo", "Open file")}
            <ArrowRight className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            disabled={!ready}
            onClick={openAddModal}
            className="hmi-btn h-9 px-4 text-xs"
          >
            <Plus className="h-3.5 w-3.5" />
            <span>{tr(lang, "Adicionar Tag", "Add Tag")}</span>
          </button>
        </div>
        {addModal}
      </div>
    );
  }

  const pendingFilteredIndices = filtered
    .filter(({ inst }) => inst.decision === "pending")
    .map(({ index }) => index);

  const origLL = formatAlarmLimit(activeInst?.alarms?.ll);
  const origL = formatAlarmLimit(activeInst?.alarms?.l);
  const origH = formatAlarmLimit(activeInst?.alarms?.h);
  const origHH = formatAlarmLimit(activeInst?.alarms?.hh);

  const origSafety = activeInst?.safety ?? DEFAULT_SAFETY;
  const origAttachKey = attachmentKey(activeInst?.attached_to);

  const isDirty =
    activeInst !== null &&
    (editFn.trim() !== activeInst.function ||
      editUnit.trim() !== activeInst.unit ||
      editDesc.trim() !== (activeInst.description ?? "") ||
      editLL.trim() !== origLL ||
      editL.trim() !== origL ||
      editH.trim() !== origH ||
      editHH.trim() !== origHH ||
      JSON.stringify(editSafety) !== JSON.stringify(origSafety) ||
      attachmentKey(editAttach) !== origAttachKey);

  const saveEdit = async (
    decisionOverride?: string,
    alarmsOverride?: { ll: string; l: string; h: string; hh: string },
    safetyOverride?: SafetyClassification,
    attachOverride?: AttachmentRef
  ) => {
    if (activeIdx === null || !activeInst) return;
    const al = alarmsOverride ?? { ll: editLL, l: editL, h: editH, hh: editHH };
    await onUpdateInstrument({
      index: activeIdx,
      function: editFn,
      unit: editUnit,
      description: editDesc,
      decision: decisionOverride ?? activeInst.decision,
      update_alarms: true,
      alarm_ll: al.ll,
      alarm_l: al.l,
      alarm_h: al.h,
      alarm_hh: al.hh,
      safety: safetyOverride ?? editSafety,
      attached_to: attachOverride ?? editAttach,
    });
  };

  return (
    <div className="flex h-full flex-col overflow-hidden">
      {/* Top Toolbar */}
      <div
        style={{
          backgroundColor: "var(--hmi-panel)",
          borderBottom: "1px solid var(--hmi-border)",
        }}
        className="flex flex-wrap items-center justify-between gap-3 px-5 py-2.5"
      >
        <div className="flex flex-wrap items-center gap-2.5">
          <div className="relative">
            <Search
              style={{ color: "var(--hmi-muted)" }}
              className="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2"
            />
            <input
              type="text"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder={tr(lang, "Buscar tag, função, unidade…", "Search tag, function, unit…")}
              className="hmi-input h-8 w-60 pl-8 pr-3 text-xs"
            />
          </div>

          <div className="flex flex-wrap items-center gap-1">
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
                className={`hmi-btn h-7 px-2.5 text-[11px] ${
                  filter === id ? "hmi-btn-indigo" : ""
                }`}
              >
                <span>{label}</span>
                <span className="font-mono-tech text-[10px] opacity-80">{count}</span>
              </button>
            ))}
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            disabled={!ready}
            onClick={openAddModal}
            className="hmi-btn hmi-btn-indigo h-8 px-3 text-xs"
          >
            <Plus className="h-3.5 w-3.5" />
            <span>{tr(lang, "Adicionar Tag", "Add Tag")}</span>
          </button>

          <button
            type="button"
            disabled={!ready}
            onClick={() => void onRunAutoAssign()}
            className="hmi-btn hmi-btn-teal h-8 px-3 text-xs"
          >
            <Sparkles className="h-3.5 w-3.5" />
            <span>{tr(lang, "Reexecutar ISA-5.1", "Re-run ISA-5.1")}</span>
          </button>

          {pendingFilteredIndices.length > 0 && (
            <button
              type="button"
              disabled={!ready}
              onClick={() => void onBulkDecision(pendingFilteredIndices, "accepted")}
              className="hmi-btn hmi-btn-emerald h-8 px-3 text-xs"
            >
              <CheckCheck className="h-3.5 w-3.5" />
              <span>
                {tr(
                  lang,
                  `Marcar prontos (${pendingFilteredIndices.length})`,
                  `Mark ready (${pendingFilteredIndices.length})`
                )}
              </span>
            </button>
          )}

          <button
            type="button"
            onClick={() => onNavigate("preview")}
            className="hmi-btn h-8 px-3 text-xs"
          >
            {tr(lang, "Ver desenho", "View drawing")}
          </button>
        </div>
      </div>

      {/* Split Master-Detail Body */}
      <div className="flex min-h-0 flex-1 overflow-hidden">
        {/* Left: Data Table */}
        <div className="flex-1 overflow-y-auto">
          <table className="w-full border-collapse text-left text-xs">
            <thead
              style={{
                backgroundColor: "var(--hmi-subtle)",
                borderBottom: "1px solid var(--hmi-border)",
              }}
              className="sticky top-0 z-10"
            >
              <tr
                style={{ color: "var(--hmi-muted)" }}
                className="text-[11px] font-bold uppercase tracking-wider"
              >
                <th className="px-4 py-2.5">Tag</th>
                <th className="px-3 py-2.5">{tr(lang, "Função HMI", "HMI Function")}</th>
                <th className="px-3 py-2.5">{tr(lang, "Unidade", "Unit")}</th>
                <th className="px-3 py-2.5">{tr(lang, "Origem", "Source")}</th>
                <th className="px-4 py-2.5 text-right">{tr(lang, "Status", "Status")}</th>
              </tr>
            </thead>
            <tbody>
              {filtered.map(({ inst, index }) => {
                const isSelected = index === activeIdx;
                return (
                  <tr
                    key={`${inst.tag}-${index}`}
                    onClick={() => onSelectIndex(index)}
                    style={{
                      backgroundColor: isSelected ? "var(--hmi-hover)" : undefined,
                      borderBottom: "1px solid var(--hmi-border)",
                    }}
                    className="cursor-pointer transition-colors hover:bg-[var(--hmi-subtle)]"
                  >
                    <td className="font-mono-tech px-4 py-2.5 font-semibold">{inst.tag}</td>
                    <td
                      style={{ color: inst.function ? "var(--hmi-teal)" : "var(--hmi-muted)" }}
                      className="font-mono-tech px-3 py-2.5 font-medium"
                    >
                      {inst.function || "—"}
                    </td>
                    <td className="font-mono-tech px-3 py-2.5">
                      {inst.unit || <span style={{ color: "var(--hmi-muted)" }}>—</span>}
                    </td>
                    <td className="px-3 py-2.5">
                      <span
                        style={{
                          backgroundColor: "var(--hmi-subtle)",
                          color: "var(--hmi-muted)",
                        }}
                        className="rounded px-1.5 py-0.5 text-[10px] font-semibold"
                      >
                        {sourceLabel(lang, inst.assignment_source)}
                      </span>
                    </td>
                    <td className="px-4 py-2.5 text-right">
                      <span
                        style={{
                          backgroundColor:
                            inst.decision === "accepted"
                              ? "var(--hmi-success-bg)"
                              : inst.decision === "rejected"
                                ? "var(--hmi-danger-soft)"
                                : "var(--hmi-warning-soft)",
                          color:
                            inst.decision === "accepted"
                              ? "var(--hmi-emerald)"
                              : inst.decision === "rejected"
                                ? "var(--hmi-danger)"
                                : "var(--hmi-warning)",
                        }}
                        className="inline-flex items-center rounded-full px-2 py-0.5 text-[10px] font-bold"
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
            <div style={{ color: "var(--hmi-muted)" }} className="p-10 text-center text-xs">
              {tr(lang, "Nenhum tag corresponde ao filtro atual.", "No tags match the current filter.")}
            </div>
          )}
        </div>

        {/* Right: Sticky Inspector */}
        <aside
          style={{
            backgroundColor: "var(--hmi-panel)",
            borderLeft: "1px solid var(--hmi-border)",
          }}
          className="flex w-92 shrink-0 flex-col"
        >
          {activeInst ? (
            <div className="flex h-full flex-col space-y-5 overflow-y-auto p-5">
              {/* Tag Header */}
              <div>
                <div className="flex items-center justify-between gap-2">
                  <span className="font-mono-tech text-lg font-bold tracking-tight">
                    {activeInst.tag}
                  </span>
                  <span
                    style={{
                      backgroundColor:
                        activeInst.decision === "accepted"
                          ? "var(--hmi-success-bg)"
                          : activeInst.decision === "rejected"
                            ? "var(--hmi-danger-soft)"
                            : "var(--hmi-warning-soft)",
                      color:
                        activeInst.decision === "accepted"
                          ? "var(--hmi-emerald)"
                          : activeInst.decision === "rejected"
                            ? "var(--hmi-danger)"
                            : "var(--hmi-warning)",
                    }}
                    className="rounded-full px-2.5 py-0.5 text-[11px] font-bold"
                  >
                    {decisionLabel(lang, activeInst.decision)}
                  </span>
                </div>
                <div
                  style={{ color: "var(--hmi-muted)" }}
                  className="mt-1 flex flex-wrap items-center gap-2 text-[11px]"
                >
                  <span>{activeInst.layer}</span>
                  <span>·</span>
                  <span>
                    {tr(lang, "Origem", "Source")}:{" "}
                    <strong style={{ color: "var(--hmi-text)" }}>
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
                  className={`hmi-btn h-8 text-xs ${
                    activeInst.decision === "accepted" ? "hmi-btn-emerald" : ""
                  }`}
                >
                  <Check className="h-3.5 w-3.5" />
                  <span>{tr(lang, "Aceitar", "Accept")}</span>
                </button>
                <button
                  type="button"
                  disabled={!ready}
                  onClick={() => void saveEdit("pending")}
                  className={`hmi-btn h-8 text-xs ${
                    activeInst.decision === "pending" ? "hmi-btn-indigo" : ""
                  }`}
                >
                  <Clock className="h-3.5 w-3.5" />
                  <span>{tr(lang, "Pendente", "Pending")}</span>
                </button>
                <button
                  type="button"
                  disabled={!ready}
                  onClick={() => void saveEdit("rejected")}
                  className={`hmi-btn h-8 text-xs ${
                    activeInst.decision === "rejected" ? "hmi-btn-danger" : ""
                  }`}
                >
                  <X className="h-3.5 w-3.5" />
                  <span>{tr(lang, "Rejeitar", "Reject")}</span>
                </button>
              </div>

              {/* Inline Engineering Fields */}
              <div
                style={{ borderTop: "1px solid var(--hmi-border)" }}
                className="space-y-3 pt-4"
              >
                <div>
                  <label style={{ color: "var(--hmi-muted)" }} className="block text-[11px] font-bold">
                    {tr(lang, "Função HMI (Function Tag)", "HMI Function Tag")}
                  </label>
                  <input
                    type="text"
                    value={editFn}
                    onChange={(e) => setEditFn(e.target.value)}
                    placeholder="PI-1001-08"
                    className="hmi-input font-mono-tech mt-1 w-full px-3 py-1.5 text-xs"
                  />
                </div>

                <div>
                  <label style={{ color: "var(--hmi-muted)" }} className="block text-[11px] font-bold">
                    {tr(lang, "Unidade de Engenharia", "Engineering Unit")}
                  </label>
                  <input
                    type="text"
                    list="pid2hmi-unit-catalog"
                    value={editUnit}
                    onChange={(e) => setEditUnit(e.target.value)}
                    placeholder="barg, degC, m3/h, %"
                    className="hmi-input font-mono-tech mt-1 w-full px-3 py-1.5 text-xs"
                  />
                  <datalist id="pid2hmi-unit-catalog">
                    {snapshot.catalog.units.map((u) => (
                      <option key={u.canonical} value={u.canonical} />
                    ))}
                  </datalist>
                </div>

                <div>
                  <label style={{ color: "var(--hmi-muted)" }} className="block text-[11px] font-bold">
                    {tr(lang, "Descrição", "Description")}
                  </label>
                  <textarea
                    rows={2}
                    value={editDesc}
                    onChange={(e) => setEditDesc(e.target.value)}
                    placeholder={tr(lang, "Descrição do instrumento…", "Instrument description…")}
                    className="hmi-input mt-1 w-full px-3 py-1.5 text-xs"
                  />
                </div>

                {isDirty && (
                  <button
                    type="button"
                    disabled={!ready}
                    onClick={() => void saveEdit()}
                    className="hmi-btn hmi-btn-teal h-8 w-full text-xs"
                  >
                    <Save className="h-3.5 w-3.5" />
                    <span>{tr(lang, "Salvar alterações do tag", "Save tag changes")}</span>
                  </button>
                )}
              </div>

              {/* Editable Alarm Limits (REV-06 / REV-07) */}
              <div
                style={{ borderTop: "1px solid var(--hmi-border)" }}
                className="space-y-2 pt-4"
              >
                <div className="flex items-center justify-between gap-2">
                  <div
                    style={{ color: "var(--hmi-muted)" }}
                    className="text-[11px] font-bold uppercase tracking-wider"
                  >
                    {tr(lang, "Limites de Alarme", "Alarm Limits")}
                  </div>
                  {(editLL || editL || editH || editHH) && (
                    <button
                      type="button"
                      disabled={!ready}
                      onClick={() => {
                        setEditLL("");
                        setEditL("");
                        setEditH("");
                        setEditHH("");
                        void saveEdit(undefined, { ll: "", l: "", h: "", hh: "" });
                      }}
                      style={{ color: "var(--hmi-danger)" }}
                      className="text-[10.5px] font-semibold hover:underline"
                    >
                      {tr(lang, "Limpar alarmes", "Clear alarms")}
                    </button>
                  )}
                </div>
                <div className="grid grid-cols-4 gap-1.5 text-center">
                  {(
                    [
                      ["LL", editLL, setEditLL, "var(--hmi-danger)"],
                      ["L", editL, setEditL, "var(--hmi-warning)"],
                      ["H", editH, setEditH, "var(--hmi-warning)"],
                      ["HH", editHH, setEditHH, "var(--hmi-danger)"],
                    ] as const
                  ).map(([lbl, val, setter, color]) => (
                    <div key={lbl} className="hmi-subtle px-1.5 py-2">
                      <div style={{ color }} className="text-[10px] font-bold">
                        {lbl}
                      </div>
                      <input
                        type="text"
                        value={val}
                        onChange={(e) => setter(e.target.value)}
                        placeholder="—"
                        className="hmi-input font-mono-tech mt-1 w-full px-1 py-0.5 text-center text-[11px]"
                      />
                    </div>
                  ))}
                </div>
              </div>

              {/* Typed Safety Classification (SEG-P01 / SEG-P02) & Hydraulic Attachment (TOP-P02) */}
              <div
                style={{ borderTop: "1px solid var(--hmi-border)" }}
                className="space-y-3 pt-4"
              >
                <div className="flex items-center justify-between gap-2">
                  <div
                    style={{ color: "var(--hmi-muted)" }}
                    className="text-[11px] font-bold uppercase tracking-wider"
                  >
                    {tr(lang, "Classificação de Segurança", "Safety Classification")}
                  </div>
                  <span
                    style={{
                      color:
                        editSafety.confirmation === "confirmed"
                          ? "var(--hmi-emerald)"
                          : editSafety.confirmation === "suggested_pending"
                            ? "var(--hmi-warning)"
                            : "var(--hmi-muted)",
                    }}
                    className="font-mono-tech text-[10.5px] font-bold uppercase"
                  >
                    {editSafety.confirmation}
                  </span>
                </div>

                <div className="flex flex-wrap gap-1.5">
                  {(
                    [
                      ["process_control", tr(lang, "Processo", "Process")],
                      ["alarm", tr(lang, "Alarme", "Alarm")],
                      ["psd", "PSD"],
                      ["esd", "ESD"],
                      ["fire_and_gas", "F&G"],
                    ] as Array<[SafetyFunction, string]>
                  ).map(([fnId, lbl]) => {
                    const active = editSafety.functions.includes(fnId);
                    return (
                      <button
                        key={fnId}
                        type="button"
                        disabled={!ready}
                        onClick={() => {
                          const nextFns = active
                            ? editSafety.functions.filter((f) => f !== fnId)
                            : [...editSafety.functions.filter((f) => f !== "unknown"), fnId];
                          const nextSafety: SafetyClassification = {
                            functions: nextFns,
                            provenance: "manual_review",
                            confirmation: nextFns.length > 0 ? "confirmed" : "unverified",
                            note: editSafety.note ?? null,
                          };
                          setEditSafety(nextSafety);
                          void saveEdit(undefined, undefined, nextSafety);
                        }}
                        className={`hmi-btn h-7 px-2 text-[11px] ${active ? "hmi-btn-teal" : ""}`}
                      >
                        {lbl}
                      </button>
                    );
                  })}
                  <button
                    type="button"
                    disabled={!ready}
                    onClick={() => {
                      const cleared: SafetyClassification = {
                        functions: [],
                        provenance: "manual_review",
                        confirmation: "unverified",
                        note: null,
                      };
                      setEditSafety(cleared);
                      void saveEdit(undefined, undefined, cleared);
                    }}
                    className="hmi-btn h-7 px-2 text-[11px]"
                  >
                    {tr(lang, "Limpar", "Clear")}
                  </button>
                </div>

                {editSafety.confirmation === "suggested_pending" && (
                  <div className="flex items-center gap-2">
                    <button
                      type="button"
                      disabled={!ready}
                      onClick={() => {
                        const confirmed: SafetyClassification = {
                          ...editSafety,
                          provenance: "manual_review",
                          confirmation: "confirmed",
                        };
                        setEditSafety(confirmed);
                        void saveEdit(undefined, undefined, confirmed);
                      }}
                      className="hmi-btn hmi-btn-emerald h-7 px-2.5 text-[11px]"
                    >
                      {tr(lang, "Confirmar sugestão", "Confirm suggestion")}
                    </button>
                    <button
                      type="button"
                      disabled={!ready}
                      onClick={() => {
                        const rejected: SafetyClassification = {
                          functions: [],
                          provenance: "manual_review",
                          confirmation: "rejected",
                          note: editSafety.note ?? null,
                        };
                        setEditSafety(rejected);
                        void saveEdit(undefined, undefined, rejected);
                      }}
                      className="hmi-btn hmi-btn-danger h-7 px-2.5 text-[11px]"
                    >
                      {tr(lang, "Rejeitar sugestão", "Reject suggestion")}
                    </button>
                  </div>
                )}

                {onBulkSafety && filtered.length > 1 && (
                  <div className="flex flex-wrap items-center gap-2 pt-1 text-[10.5px]">
                    <button
                      type="button"
                      disabled={!ready}
                      onClick={() =>
                        void onBulkSafety(
                          filtered.map(({ index }) => index),
                          {
                            functions: [],
                            provenance: "manual_review",
                            confirmation: "unverified",
                            note: null,
                          }
                        )
                      }
                      className="hmi-btn h-7 px-2 text-[10.5px]"
                    >
                      {tr(
                        lang,
                        `Limpar segurança nos ${filtered.length} filtrados`,
                        `Clear safety on ${filtered.length} filtered`
                      )}
                    </button>
                  </div>
                )}

                <div>
                  <label
                    style={{ color: "var(--hmi-muted)" }}
                    className="block text-[11px] font-bold"
                  >
                    {tr(lang, "Associação Hidráulica (TOP-P02)", "Hydraulic Attachment (TOP-P02)")}
                  </label>
                  <select
                    value={attachmentKey(editAttach)}
                    onChange={(e) => {
                      const next = attachmentFromKey(e.target.value);
                      setEditAttach(next);
                      void saveEdit(undefined, undefined, undefined, next);
                    }}
                    className="hmi-input mt-1 w-full px-3 py-1.5 text-xs"
                  >
                    <option value="unassigned">
                      {tr(lang, "Não associado (pendente)", "Unassigned (pending)")}
                    </option>
                    <option value="main_suction">
                      {tr(lang, "Sucção principal", "Main suction")}
                    </option>
                    <option value="main_discharge">
                      {tr(lang, "Descarga principal", "Main discharge")}
                    </option>
                    <option value="recycle_line">
                      {tr(lang, "Linha de reciclo", "Recycle line")}
                    </option>
                    <option value="flare_line">
                      {tr(lang, "Linha de alívio / flare", "Relief / flare line")}
                    </option>
                    {!["unassigned", "main_suction", "main_discharge", "recycle_line", "flare_line"].includes(
                      editAttach.kind
                    ) && (
                      <option value={attachmentKey(editAttach)}>
                        {attachmentKey(editAttach)}
                      </option>
                    )}
                  </select>
                </div>
              </div>

              {/* Spatial / PDF Traceability */}
              <div
                style={{ borderTop: "1px solid var(--hmi-border)", color: "var(--hmi-muted)" }}
                className="space-y-1.5 pt-4 text-[11px]"
              >
                <div className="font-bold uppercase tracking-wider">
                  {tr(lang, "Rastreabilidade", "Traceability")}
                </div>
                <div className="font-mono-tech">
                  X={activeInst.x !== null ? activeInst.x.toFixed(1) : "—"} · Y=
                  {activeInst.y !== null ? activeInst.y.toFixed(1) : "—"}
                  {activeInst.handle ? ` · handle ${activeInst.handle}` : ""}
                </div>
                {activeInst.pdf_sources?.map((src, i) => (
                  <div key={i} className="hmi-subtle p-2 font-mono-tech text-[10px]">
                    PDF p.{src.page} · {src.method} · {src.raw_text.replace(/\n/g, " / ")}
                  </div>
                ))}
              </div>
            </div>
          ) : (
            <div
              style={{ color: "var(--hmi-muted)" }}
              className="flex h-full items-center justify-center p-6 text-center text-xs"
            >
              {tr(
                lang,
                "Selecione um tag na lista para inspecionar e editar.",
                "Select a tag in the list to inspect and edit."
              )}
            </div>
          )}
        </aside>
      </div>
      {addModal}
    </div>
  );
}
