import { Fragment, useEffect, useMemo, useRef, useState } from "react";
import {
  AlertTriangle,
  ArrowRight,
  Check,
  CheckCheck,
  CheckCircle2,
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  Clock,
  FileUp,
  Layers,
  Plus,
  Save,
  Search,
  Sparkles,
  X,
} from "lucide-react";
import { api, isTauriRuntime } from "../api";
import {
  formatAlarmLimit,
  type ActiveNav,
  type AddInstrumentInput,
  type AppSnapshot,
  type AttachmentRef,
  type IsaTagValidationDto,
  type ReviewDecision,
  type SafetyClassification,
  type SafetyFunction,
  type UpdateInstrumentInput,
  type ZoneHint,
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
  if (k.startsWith("aux:")) return { kind: "aux_zone", zone: k.slice(4) as ZoneHint };
  return UNASSIGNED_ATTACH;
}

function attachmentGroupLabel(a: AttachmentRef | undefined, lang: Lang): string {
  const k = attachmentKey(a);
  switch (k) {
    case "unassigned":
      return tr(lang, "Não associado / pendente", "Unassigned / pending");
    case "main_suction":
      return tr(lang, "Sucção principal", "Main suction");
    case "main_discharge":
      return tr(lang, "Descarga principal", "Main discharge");
    case "recycle_line":
      return tr(lang, "Linha de reciclo", "Recycle line");
    case "flare_line":
      return tr(lang, "Linha de alívio / flare", "Relief / flare line");
    default:
      return k;
  }
}

function fallbackValidateIsaTag(raw: string, lang: Lang): IsaTagValidationDto {
  const trimmed = raw.trim().toUpperCase();
  // Suporta tags com prefixo de unidade/área (ex.: 10-PIT-101, M10-PIT-1211-01) além de PIT-101 (`AUD-H22`)
  const m = trimmed.match(/^(?:([A-Z]?\d{1,3})-)?([A-Z])([A-Z]{0,4})[- ]?(\d+[A-Z0-9-]*)$/);
  if (!m) {
    return {
      valid: false,
      normalized: trimmed,
      measured_variable: "",
      function_letters: "",
      suffix: "",
      kind: "invalid",
      warnings: [],
      error: tr(
        lang,
        "Formato esperado ISA-5.1: letras de função + número de malha (ex.: PIT-101 ou 10-PIT-101).",
        "Expected ISA-5.1 format: function letters + loop number (e.g., PIT-101 or 10-PIT-101)."
      ),
      suggested_function: null,
      suggested_unit: null,
    };
  }
  const unitPrefix = m[1] ? `${m[1]}-` : "";
  const letters = `${m[2]}${m[3]}`;
  const isAlarm =
    letters.length > 2 &&
    (letters.endsWith("AHH") ||
      letters.endsWith("ALL") ||
      letters.endsWith("AH") ||
      letters.endsWith("AL"));
  return {
    valid: true,
    normalized: `${unitPrefix}${letters}-${m[4]}`,
    measured_variable: m[2],
    function_letters: letters,
    suffix: m[4],
    kind: isAlarm ? "alarm_designation" : "instrument",
    warnings: [],
    error: null,
    suggested_function: null,
    suggested_unit: null,
  };
}

interface ReviewStepProps {
  snapshot: AppSnapshot;
  selectedIndex: number | null;
  inspectNonce?: number;
  onSelectIndex: (idx: number | null) => void;
  onAddInstrument: (input: AddInstrumentInput) => Promise<void>;
  onUpdateInstrument: (input: UpdateInstrumentInput) => Promise<boolean>;
  onBulkDecision: (indices: number[], decision: ReviewDecision) => Promise<void>;
  onBulkSafety?: (indices: number[], safety: SafetyClassification) => Promise<void>;
  onConfirmPendingSafety?: () => Promise<void>;
  onRunAutoAssign: () => Promise<void>;
  onNavigate: (nav: ActiveNav) => void;
  busy: boolean;
  lang: Lang;
}

type StatusFilter = "all" | "pending" | "accepted" | "rejected" | "unmapped";
type GroupMode = "none" | "layer" | "attachment";

export function ReviewStep({
  snapshot,
  selectedIndex,
  inspectNonce = 0,
  onSelectIndex,
  onAddInstrument,
  onUpdateInstrument,
  onBulkDecision,
  onBulkSafety,
  onConfirmPendingSafety,
  onRunAutoAssign,
  onNavigate,
  busy,
  lang,
}: ReviewStepProps) {
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState<StatusFilter>("all");
  const [groupBy, setGroupBy] = useState<GroupMode>("none");
  const [collapsedGroups, setCollapsedGroups] = useState<Record<string, boolean>>({});
  const [pageSize, setPageSize] = useState<number>(50);
  const [page, setPage] = useState<number>(1);
  const [addOpen, setAddOpen] = useState(false);
  const [addErr, setAddErr] = useState<string | null>(null);
  const [addTagValidation, setAddTagValidation] = useState<IsaTagValidationDto | null>(null);
  const [editFnValidation, setEditFnValidation] = useState<IsaTagValidationDto | null>(null);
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

  // Debounced live ISA-5.1 validation in Add Tag modal (P3 #10)
  useEffect(() => {
    if (!addOpen) {
      setAddTagValidation(null);
      return;
    }
    const raw = addForm.tag.trim();
    if (!raw) {
      setAddTagValidation(null);
      return;
    }
    let cancelled = false;
    const timer = setTimeout(() => {
      if (isTauriRuntime()) {
        void api
          .validateIsaTag(raw)
          .then((res) => {
            if (!cancelled) setAddTagValidation(res);
          })
          .catch(() => {
            if (!cancelled) setAddTagValidation(fallbackValidateIsaTag(raw, lang));
          });
      } else {
        setAddTagValidation(fallbackValidateIsaTag(raw, lang));
      }
    }, 180);
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, [addOpen, addForm.tag, lang]);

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
        return `${inst.tag} ${inst.function} ${inst.unit} ${inst.description ?? ""} ${inst.assignment_source ?? ""} ${inst.layer}`
          .toLowerCase()
          .includes(q);
      });
  }, [instruments, query, filter]);

  // Reset pagination to page 1 when filters/grouping/pageSize change (P3 #8)
  useEffect(() => {
    setPage(1);
  }, [query, filter, groupBy, pageSize]);

  const lastHandledInspectNonceRef = useRef<number>(0);

  // When navigating via ToolsView "Inspect Tag", clear filters and jump to the exact page (`V157-H13`)
  useEffect(() => {
    if (
      inspectNonce <= 0 ||
      inspectNonce === lastHandledInspectNonceRef.current ||
      selectedIndex === null
    ) {
      return;
    }
    lastHandledInspectNonceRef.current = inspectNonce;
    setQuery("");
    setFilter("all");
    if (pageSize > 0) {
      setPage(Math.floor(selectedIndex / pageSize) + 1);
    }
  }, [inspectNonce, selectedIndex, pageSize]);

  const totalPages = pageSize === 0 ? 1 : Math.max(1, Math.ceil(filtered.length / pageSize));
  const safePage = Math.min(page, totalPages);
  const pageStart = pageSize === 0 ? 0 : (safePage - 1) * pageSize;
  const pagedRows = useMemo(
    () => (pageSize === 0 ? filtered : filtered.slice(pageStart, pageStart + pageSize)),
    [filtered, pageStart, pageSize]
  );

  const groupedRows = useMemo(() => {
    if (groupBy === "none") {
      return [{ key: "__all__", label: "", rows: pagedRows }];
    }
    const buckets = new Map<string, typeof pagedRows>();
    for (const row of pagedRows) {
      const label =
        groupBy === "layer"
          ? row.inst.layer?.trim() || "DEFAULT"
          : attachmentGroupLabel(row.inst.attached_to, lang);
      const list = buckets.get(label);
      if (list) list.push(row);
      else buckets.set(label, [row]);
    }
    return Array.from(buckets.entries())
      .sort(([a], [b]) => a.localeCompare(b))
      .map(([label, rows]) => ({ key: label, label, rows }));
  }, [pagedRows, groupBy, lang]);

  const activeIdx =
    selectedIndex !== null && filtered.some(({ index }) => index === selectedIndex)
      ? selectedIndex
      : pagedRows.length > 0
        ? pagedRows[0].index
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

  const activeInstFingerprint = activeInst
    ? [
        activeInst.tag,
        activeInst.function,
        activeInst.unit,
        activeInst.description ?? "",
        formatAlarmLimit(activeInst.alarms?.ll),
        formatAlarmLimit(activeInst.alarms?.l),
        formatAlarmLimit(activeInst.alarms?.h),
        formatAlarmLimit(activeInst.alarms?.hh),
        JSON.stringify(activeInst.safety ?? DEFAULT_SAFETY),
        attachmentKey(activeInst.attached_to),
      ].join("\u001f")
    : "";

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
    // Sync only on primitive backend fingerprint or revision change, never unstable object refs (`AUD-H22`)
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [activeIdx, activeInstFingerprint, snapshot.source_revision]);

  // Debounced live ISA-5.1 validation on edited Function Tag in inspector (P3 #10)
  useEffect(() => {
    const raw = editFn.trim();
    if (!raw || raw.toUpperCase() === "VALVE") {
      setEditFnValidation(null);
      return;
    }
    let cancelled = false;
    const timer = setTimeout(() => {
      if (isTauriRuntime()) {
        void api
          .validateIsaTag(raw)
          .then((res) => {
            if (!cancelled) setEditFnValidation(res);
          })
          .catch(() => {
            if (!cancelled) setEditFnValidation(fallbackValidateIsaTag(raw, lang));
          });
      } else {
        setEditFnValidation(fallbackValidateIsaTag(raw, lang));
      }
    }, 200);
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, [editFn, lang]);

  const openAddModal = () => {
    setAddErr(null);
    setAddTagValidation(null);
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
      className="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/50 p-4 backdrop-blur-sm"
      onClick={() => setAddOpen(false)}
    >
      <div
        role="dialog"
        aria-modal="true"
        className="hmi-panel w-full max-w-md rounded-3xl"
        onClick={(e) => e.stopPropagation()}
      >
        <div
          style={{ borderColor: "var(--hmi-divider)" }}
          className="flex items-center justify-between border-b px-5 py-4"
        >
          <h2 className="text-sm font-bold">
            {tr(lang, "Adicionar Tag Manualmente", "Add Tag Manually")}
          </h2>
          <button
            type="button"
            onClick={() => setAddOpen(false)}
            title={tr(lang, "Fechar janela sem adicionar (Esc)", "Close window without adding (Esc)")}
            className="hmi-btn h-8 w-8 justify-center rounded-full p-0"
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
              className="rounded-xl border px-3 py-2 font-medium"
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

          {/* Inline ISA-5.1 Validation Feedback (P3 #10) */}
          {addTagValidation && (
            <div
              style={{
                backgroundColor: !addTagValidation.valid
                  ? "var(--hmi-danger-soft)"
                  : addTagValidation.warnings.length > 0
                    ? "var(--hmi-warning-soft)"
                    : "var(--hmi-success-bg)",
                borderColor: !addTagValidation.valid
                  ? "var(--hmi-danger)"
                  : addTagValidation.warnings.length > 0
                    ? "var(--hmi-warning)"
                    : "var(--hmi-emerald)",
                color: !addTagValidation.valid
                  ? "var(--hmi-danger)"
                  : addTagValidation.warnings.length > 0
                    ? "var(--hmi-warning)"
                    : "var(--hmi-emerald)",
              }}
              className="space-y-1 rounded-xl border px-3 py-2 text-[11px]"
            >
              <div className="flex items-center gap-1.5 font-semibold">
                {addTagValidation.valid ? (
                  <CheckCircle2 className="h-3.5 w-3.5 shrink-0" />
                ) : (
                  <AlertTriangle className="h-3.5 w-3.5 shrink-0" />
                )}
                <span>
                  {addTagValidation.valid
                    ? tr(
                        lang,
                        `ISA-5.1 OK · ${addTagValidation.normalized} (${addTagValidation.kind === "alarm_designation" ? "Designação de Alarme" : "Instrumento"})`,
                        `ISA-5.1 OK · ${addTagValidation.normalized} (${addTagValidation.kind === "alarm_designation" ? "Alarm Designation" : "Instrument"})`
                      )
                    : addTagValidation.error ||
                      tr(lang, "Tag fora do padrão ISA-5.1", "Tag does not match ISA-5.1 syntax")}
                </span>
              </div>
              {addTagValidation.warnings.map((w, i) => (
                <div key={i} className="text-[10.5px] opacity-90">
                  • {w}
                </div>
              ))}
              {addTagValidation.valid &&
                (addTagValidation.suggested_function || addTagValidation.suggested_unit) && (
                  <div className="flex flex-wrap items-center gap-1.5 pt-0.5">
                    {addTagValidation.suggested_function && !addForm.function.trim() && (
                      <button
                        type="button"
                        onClick={() =>
                          setAddForm((f) => ({
                            ...f,
                            function: addTagValidation.suggested_function ?? "",
                          }))
                        }
                        className="rounded border border-current/35 px-1.5 py-0.5 font-mono-tech text-[10px] font-bold hover:bg-black/10"
                      >
                        + {tr(lang, "Usar função", "Use function")}:{" "}
                        {addTagValidation.suggested_function}
                      </button>
                    )}
                    {addTagValidation.suggested_unit && !addForm.unit.trim() && (
                      <button
                        type="button"
                        onClick={() =>
                          setAddForm((f) => ({
                            ...f,
                            unit: addTagValidation.suggested_unit ?? "",
                          }))
                        }
                        className="rounded border border-current/35 px-1.5 py-0.5 font-mono-tech text-[10px] font-bold hover:bg-black/10"
                      >
                        + {tr(lang, "Usar unidade", "Use unit")}:{" "}
                        {addTagValidation.suggested_unit}
                      </button>
                    )}
                  </div>
                )}
            </div>
          )}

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
          style={{ borderColor: "var(--hmi-divider)" }}
          className="flex items-center justify-end gap-2 border-t px-5 py-3.5"
        >
          <button
            type="button"
            onClick={() => setAddOpen(false)}
            title={tr(lang, "Cancelar inclusão manual de tag", "Cancel manual tag creation")}
            className="hmi-btn h-8 px-3.5 text-xs"
          >
            {tr(lang, "Cancelar", "Cancel")}
          </button>
          <button
            type="button"
            disabled={!ready || addForm.tag.trim() === ""}
            onClick={() => void submitAddForm()}
            title={tr(lang, "Inserir este novo tag no projeto atual", "Insert this new tag into the current project")}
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
        <div
          style={{ color: "var(--hmi-teal)" }}
          className="neu-icon-orb h-16 w-16"
        >
          <FileUp className="h-7 w-7" />
        </div>
        <h2 style={{ color: "var(--hmi-text)" }} className="mt-5 text-base font-bold">
          {tr(lang, "Nenhum P&ID carregado", "No P&ID loaded")}
        </h2>
        <p style={{ color: "var(--hmi-muted)" }} className="mt-1.5 max-w-md text-xs leading-relaxed">
          {tr(
            lang,
            "Arraste ou selecione um arquivo PDF, DXF, DWG, Excel (.xlsx), CSV ou JSON na aba Importar — ou adicione tags manualmente.",
            "Drag or select a PDF, DXF, DWG, Excel (.xlsx), CSV, or JSON file on the Import tab — or add tags manually."
          )}
        </p>
        <div className="mt-6 flex flex-wrap items-center justify-center gap-3">
          <button
            type="button"
            onClick={() => onNavigate("import")}
            title={tr(lang, "Ir para Etapa 1 para importar um P&ID ou planilha", "Go to Step 1 to import a P&ID or spreadsheet")}
            className="hmi-btn hmi-btn-teal h-9 px-4 text-xs"
          >
            {tr(lang, "Abrir arquivo", "Open file")}
            <ArrowRight className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            disabled={!ready}
            onClick={openAddModal}
            title={tr(lang, "Cadastrar um tag manualmente neste projeto", "Manually add a tag to this project")}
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
    decisionOverride?: ReviewDecision,
    alarmsOverride?: { ll: string; l: string; h: string; hh: string },
    safetyOverride?: SafetyClassification,
    attachOverride?: AttachmentRef
  ): Promise<boolean> => {
    if (activeIdx === null || !activeInst) return false;
    const al = alarmsOverride ?? { ll: editLL, l: editL, h: editH, hh: editHH };
    const ok = await onUpdateInstrument({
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
    if (!ok) {
      // Revert optimistic local overrides if backend rejected the edit (`AUD-H22`)
      setEditLL(formatAlarmLimit(activeInst.alarms?.ll));
      setEditL(formatAlarmLimit(activeInst.alarms?.l));
      setEditH(formatAlarmLimit(activeInst.alarms?.h));
      setEditHH(formatAlarmLimit(activeInst.alarms?.hh));
      setEditSafety(activeInst.safety ?? DEFAULT_SAFETY);
      setEditAttach(activeInst.attached_to ?? UNASSIGNED_ATTACH);
    }
    return ok;
  };

  const toggleGroupCollapse = (key: string) => {
    setCollapsedGroups((prev) => ({ ...prev, [key]: !prev[key] }));
  };

  return (
    <div className="flex h-full flex-col overflow-hidden">
      {/* Top Toolbar */}
      <div className="neu-bar flex flex-wrap items-center justify-between gap-3 px-5 py-2.5">
        <div className="flex flex-wrap items-center gap-2.5">
          <div className="relative">
            <Search
              style={{ color: "var(--hmi-muted)" }}
              className="pointer-events-none absolute left-3 top-1/2 h-3.5 w-3.5 -translate-y-1/2"
            />
            <input
              type="text"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder={tr(lang, "Buscar tag, função, unidade…", "Search tag, function, unit…")}
              title={tr(lang, "Filtrar a lista de tags por código, função HMI, unidade, descrição, origem ou camada", "Filter tag list by code, HMI function, unit, description, source, or layer")}
              className="hmi-input h-8.5 w-56 pl-8.5 pr-3 text-xs"
            />
          </div>

          <div className="neu-pill-track flex-wrap">
            {(
              [
                ["all", tr(lang, "Todos", "All"), snapshot.quality.total, tr(lang, "Exibir todos os tags do projeto", "Show all project tags")],
                ["pending", tr(lang, "Para revisar", "To review"), snapshot.quality.pending, tr(lang, "Filtrar tags pendentes de revisão", "Filter tags pending review")],
                ["accepted", tr(lang, "Prontos", "Ready"), snapshot.quality.accepted, tr(lang, "Filtrar tags já aceitos para exportação", "Filter tags already accepted for export")],
                ["rejected", tr(lang, "Rejeitados", "Rejected"), snapshot.quality.rejected, tr(lang, "Filtrar tags rejeitados (excluídos da tela)", "Filter rejected tags (excluded from display)")],
                ["unmapped", tr(lang, "Sem função", "Unmapped"), snapshot.quality.orphans.length, tr(lang, "Filtrar tags órfãos sem função HMI atribuída", "Filter orphan tags without an assigned HMI function")],
              ] as Array<[StatusFilter, string, number, string]>
            ).map(([id, label, count, tip]) => (
              <button
                key={id}
                type="button"
                title={tip}
                onClick={() => setFilter(id)}
                className={
                  filter === id
                    ? "hmi-btn hmi-btn-indigo h-7 px-2.5 text-[11px]"
                    : "neu-pill-item h-7 px-2.5 text-[11px]"
                }
              >
                <span>{label}</span>
                <span className="font-mono-tech text-[10px] opacity-80">{count}</span>
              </button>
            ))}
          </div>

          {/* Grouping Mode Selector (P3 #8) */}
          <label
            className="inline-flex items-center gap-1.5 text-[11px]"
            title={tr(lang, "Escolher como organizar a tabela de tags (plana, por camada ou por vínculo hidráulico)", "Choose how to group the tag table (flat, by layer, or by hydraulic attachment)")}
          >
            <Layers style={{ color: "var(--hmi-muted)" }} className="h-3.5 w-3.5" />
            <select
              aria-label={tr(lang, "Agrupar tags por", "Group tags by")}
              title={tr(lang, "Alterar o modo de agrupamento dos tags na tabela", "Change table grouping mode")}
              value={groupBy}
              onChange={(e) => setGroupBy(e.target.value as GroupMode)}
              className="hmi-btn h-7.5 px-2.5 pr-6 text-[11px]"
            >
              <option value="none">{tr(lang, "Lista plana", "Flat list")}</option>
              <option value="layer">{tr(lang, "Agrupar por Camada", "Group by Layer")}</option>
              <option value="attachment">
                {tr(lang, "Agrupar por Vínculo", "Group by Attachment")}
              </option>
            </select>
          </label>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            disabled={!ready}
            onClick={openAddModal}
            title={tr(lang, "Adicionar um novo tag manualmente ao projeto atual", "Manually add a new tag to the current project")}
            className="hmi-btn hmi-btn-indigo h-8 px-3 text-xs"
          >
            <Plus className="h-3.5 w-3.5" />
            <span>{tr(lang, "Adicionar Tag", "Add Tag")}</span>
          </button>

          <button
            type="button"
            disabled={!ready}
            onClick={() => void onRunAutoAssign()}
            title={tr(lang, "Reexecutar a atribuição automática usando Base Excel, Registro CSV e heurística ISA-5.1", "Re-run automatic assignment using Excel DB, CSV Registry, and ISA-5.1 heuristics")}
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
              title={tr(lang, "Aprovar em lote todos os tags pendentes atualmente visíveis no filtro", "Bulk-accept all pending tags matching the current filter")}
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
            title={tr(lang, "Ir para Etapa 3 para visualizar o P&ID original e a prévia Experion 4K", "Go to Step 3 to view the original P&ID and Experion 4K preview")}
            className="hmi-btn h-8 px-3 text-xs"
          >
            {tr(lang, "Ver desenho", "View drawing")}
          </button>
        </div>
      </div>

      {/* Split Master-Detail Body */}
      <div className="flex min-h-0 flex-1 overflow-hidden">
        {/* Left: Paginated & Groupable Data Table (P3 #8) */}
        <div className="flex min-w-0 flex-1 flex-col overflow-hidden">
          <div className="flex-1 overflow-y-auto">
            <table className="w-full border-collapse text-left text-xs">
              <thead
                style={{
                  backgroundColor: "var(--hmi-subtle)",
                  borderBottom: "1px solid var(--hmi-divider)",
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
                {groupedRows.map((group) => {
                  const isCollapsed = groupBy !== "none" && Boolean(collapsedGroups[group.key]);
                  return (
                    <Fragment key={group.key}>
                      {groupBy !== "none" && (
                        <tr
                          style={{
                            backgroundColor: "var(--hmi-subtle)",
                            borderBottom: "1px solid var(--hmi-divider)",
                          }}
                        >
                          <td colSpan={5} className="p-0">
                            <button
                              type="button"
                              aria-expanded={!isCollapsed}
                              onClick={() => toggleGroupCollapse(group.key)}
                              className="flex w-full cursor-pointer items-center justify-between px-4 py-1.5 text-left text-[11px] font-bold select-none focus:outline-none focus-visible:ring-2 focus-visible:ring-[var(--hmi-teal)]"
                            >
                              <span className="inline-flex items-center gap-1.5">
                                {isCollapsed ? (
                                  <ChevronRight className="h-3.5 w-3.5" />
                                ) : (
                                  <ChevronDown className="h-3.5 w-3.5" />
                                )}
                                <span style={{ color: "var(--hmi-text)" }}>{group.label}</span>
                              </span>
                              <span
                                style={{ color: "var(--hmi-muted)" }}
                                className="font-mono-tech text-[10px]"
                              >
                                {group.rows.length} {tr(lang, "tag(s)", "tag(s)")}
                              </span>
                            </button>
                          </td>
                        </tr>
                      )}
                      {!isCollapsed &&
                        group.rows.map(({ inst, index }) => {
                          const isSelected = index === activeIdx;
                          return (
                            <tr
                              key={`${inst.tag}-${index}`}
                              onClick={() => onSelectIndex(index)}
                              style={{
                                backgroundColor: isSelected ? "var(--hmi-hover)" : undefined,
                                borderBottom: "1px solid var(--hmi-divider)",
                                boxShadow: isSelected
                                  ? "inset 3px 0 0 var(--hmi-teal)"
                                  : undefined,
                              }}
                              className="cursor-pointer transition-colors hover:bg-[var(--hmi-hover)]"
                            >
                              <td className="font-mono-tech px-4 py-2.5 font-semibold">
                                {inst.tag}
                              </td>
                              <td
                                style={{
                                  color: inst.function ? "var(--hmi-teal)" : "var(--hmi-muted)",
                                }}
                                className="font-mono-tech px-3 py-2.5 font-medium"
                              >
                                {inst.function || "—"}
                              </td>
                              <td className="font-mono-tech px-3 py-2.5">
                                {inst.unit || <span style={{ color: "var(--hmi-muted)" }}>—</span>}
                              </td>
                              <td className="px-3 py-2.5">
                                <span
                                  style={{ color: "var(--hmi-muted)" }}
                                  className="neu-badge px-2 py-0.5 text-[10px] font-semibold"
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
                                  className="inline-flex items-center rounded-full px-2.5 py-0.5 text-[10px] font-bold"
                                >
                                  {decisionLabel(lang, inst.decision)}
                                </span>
                              </td>
                            </tr>
                          );
                        })}
                    </Fragment>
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

          {/* Pagination Bar (P3 #8) */}
          {filtered.length > 0 && (
            <div className="neu-footer flex flex-wrap items-center justify-between gap-2 px-4 py-2 text-[11px]">
              <span style={{ color: "var(--hmi-muted)" }} className="font-mono-tech">
                {tr(
                  lang,
                  `Exibindo ${pageStart + 1}–${pageStart + pagedRows.length} de ${filtered.length} tag(s)`,
                  `Showing ${pageStart + 1}–${pageStart + pagedRows.length} of ${filtered.length} tag(s)`
                )}
              </span>

              <div className="flex items-center gap-2.5">
                <label className="inline-flex items-center gap-1.5">
                  <span style={{ color: "var(--hmi-muted)" }}>
                    {tr(lang, "Por página:", "Per page:")}
                  </span>
                  <select
                    aria-label={tr(lang, "Tags por página", "Tags per page")}
                    value={pageSize}
                    onChange={(e) => setPageSize(Number(e.target.value))}
                    className="hmi-btn h-6.5 px-2 pr-5 text-[11px]"
                  >
                    <option value={25}>25</option>
                    <option value={50}>50</option>
                    <option value={100}>100</option>
                    <option value={0}>{tr(lang, "Todos", "All")}</option>
                  </select>
                </label>

                {totalPages > 1 && (
                  <div className="inline-flex items-center gap-1.5">
                    <button
                      type="button"
                      disabled={safePage <= 1}
                      onClick={() => setPage((p) => Math.max(1, p - 1))}
                      className="hmi-btn h-6.5 w-6.5 justify-center rounded-full p-0 disabled:opacity-40"
                      title={tr(lang, "Página anterior", "Previous page")}
                    >
                      <ChevronLeft className="h-3.5 w-3.5" />
                    </button>
                    <span className="neu-badge font-mono-tech px-2 py-0.5 font-semibold">
                      {safePage} / {totalPages}
                    </span>
                    <button
                      type="button"
                      disabled={safePage >= totalPages}
                      onClick={() => setPage((p) => Math.min(totalPages, p + 1))}
                      className="hmi-btn h-6.5 w-6.5 justify-center rounded-full p-0 disabled:opacity-40"
                      title={tr(lang, "Próxima página", "Next page")}
                    >
                      <ChevronRight className="h-3.5 w-3.5" />
                    </button>
                  </div>
                )}
              </div>
            </div>
          )}
        </div>

        {/* Right: Sticky Inspector */}
        <aside
          style={{
            backgroundColor: "var(--hmi-bg)",
            borderLeft: "1px solid var(--hmi-divider)",
          }}
          className="flex w-96 shrink-0 flex-col"
        >
          {activeInst ? (
            <div className="flex h-full flex-col space-y-5 overflow-y-auto p-5">
              {/* Tag Header */}
              <div className="hmi-panel p-4">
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
                  className="mt-1.5 flex flex-wrap items-center gap-2 text-[11px]"
                >
                  <span className="neu-badge px-2 py-0.5 font-mono-tech text-[10px]">
                    {activeInst.layer}
                  </span>
                  <span>
                    {tr(lang, "Origem", "Source")}:{" "}
                    <strong style={{ color: "var(--hmi-text)" }}>
                      {sourceLabel(lang, activeInst.assignment_source)}
                    </strong>
                  </span>
                </div>

                {/* Decision Action Buttons (Tactile 3-way Neumorphic Rail) */}
                <div className="neu-pill-track mt-3.5 grid w-full grid-cols-3">
                  <button
                    type="button"
                    disabled={!ready}
                    onClick={() => void saveEdit("accepted")}
                    title={tr(lang, "Aprovar este tag e incluí-lo na exportação final para PI Vision", "Approve this tag and include it in the final PI Vision export")}
                    className={
                      activeInst.decision === "accepted"
                        ? "hmi-btn hmi-btn-emerald h-8 text-xs"
                        : "neu-pill-item h-8 text-xs"
                    }
                  >
                    <Check className="h-3.5 w-3.5" />
                    <span>{tr(lang, "Aceitar", "Accept")}</span>
                  </button>
                  <button
                    type="button"
                    disabled={!ready}
                    onClick={() => void saveEdit("pending")}
                    title={tr(lang, "Manter este tag marcado como pendente de revisão", "Keep this tag marked as pending review")}
                    className={
                      activeInst.decision === "pending"
                        ? "hmi-btn hmi-btn-indigo h-8 text-xs"
                        : "neu-pill-item h-8 text-xs"
                    }
                  >
                    <Clock className="h-3.5 w-3.5" />
                    <span>{tr(lang, "Pendente", "Pending")}</span>
                  </button>
                  <button
                    type="button"
                    disabled={!ready}
                    onClick={() => void saveEdit("rejected")}
                    title={tr(lang, "Rejeitar este tag para excluí-lo da tela HMI gerada", "Reject this tag to exclude it from the generated HMI display")}
                    className={
                      activeInst.decision === "rejected"
                        ? "hmi-btn hmi-btn-danger h-8 text-xs"
                        : "neu-pill-item h-8 text-xs"
                    }
                  >
                    <X className="h-3.5 w-3.5" />
                    <span>{tr(lang, "Rejeitar", "Reject")}</span>
                  </button>
                </div>
              </div>

              {/* Inline Engineering Fields */}
              <div
                style={{ borderTop: "1px solid var(--hmi-divider)" }}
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
                  {/* Live Inline ISA-5.1 Function Tag Validation (P3 #10) */}
                  {editFnValidation && (
                    <div
                      style={{
                        color: !editFnValidation.valid
                          ? "var(--hmi-danger)"
                          : editFnValidation.warnings.length > 0
                            ? "var(--hmi-warning)"
                            : "var(--hmi-emerald)",
                      }}
                      className="mt-1 space-y-0.5 text-[10.5px]"
                    >
                      <div className="flex items-center gap-1 font-semibold">
                        {editFnValidation.valid ? (
                          <CheckCircle2 className="h-3 w-3 shrink-0" />
                        ) : (
                          <AlertTriangle className="h-3 w-3 shrink-0" />
                        )}
                        <span>
                          {editFnValidation.valid
                            ? `ISA-5.1 OK · ${editFnValidation.normalized}`
                            : editFnValidation.error ||
                              tr(lang, "Sintaxe ISA-5.1 inválida", "Invalid ISA-5.1 syntax")}
                        </span>
                      </div>
                      {editFnValidation.warnings.map((w, i) => (
                        <div key={i} className="pl-4 opacity-90">
                          • {w}
                        </div>
                      ))}
                    </div>
                  )}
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
                    title={tr(lang, "Salvar alterações de função, unidade, descrição, alarmes, segurança e vínculo", "Save edits to function, unit, description, alarms, safety, and attachment")}
                    className="hmi-btn hmi-btn-teal h-8.5 w-full text-xs"
                  >
                    <Save className="h-3.5 w-3.5" />
                    <span>{tr(lang, "Salvar alterações do tag", "Save tag changes")}</span>
                  </button>
                )}
              </div>

              {/* Editable Alarm Limits (REV-06 / REV-07) */}
              <div
                style={{ borderTop: "1px solid var(--hmi-divider)" }}
                className="space-y-2.5 pt-4"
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
                      title={tr(lang, "Remover todos os limites LL, L, H e HH deste tag", "Clear all LL, L, H, and HH alarm limits for this tag")}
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
                <div className="grid grid-cols-4 gap-2 text-center">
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
                style={{ borderTop: "1px solid var(--hmi-divider)" }}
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
                    className="neu-badge font-mono-tech px-2 py-0.5 text-[10px] font-bold uppercase"
                  >
                    {editSafety.confirmation === "suggested_pending" && editSafety.suggested_function
                      ? `${tr(lang, "sugestão", "suggested")}: ${editSafety.suggested_function.toUpperCase()}`
                      : editSafety.confirmation === "confirmed"
                        ? tr(lang, "confirmado", "confirmed")
                        : editSafety.confirmation === "rejected"
                          ? tr(lang, "rejeitado", "rejected")
                          : editSafety.confirmation === "suggested_pending"
                            ? tr(lang, "sugestão pendente", "suggested pending")
                            : tr(lang, "não verificado", "unverified")}
                  </span>
                </div>

                <div className="flex flex-wrap gap-1.5">
                  {(
                    [
                      ["process_control", tr(lang, "Processo", "Process")],
                      ["alarm", tr(lang, "Alarme", "Alarm")],
                      ["psd", "PSD"],
                      ["esd", "ESD"],
                      ["fgs", "F&G"],
                      ["relief", tr(lang, "Alívio", "Relief")],
                    ] as Array<[SafetyFunction, string]>
                  ).map(([fnId, lbl]) => {
                    const active = editSafety.functions.includes(fnId);
                    return (
                      <button
                        key={fnId}
                        type="button"
                        disabled={!ready}
                        title={tr(
                          lang,
                          `Ativar ou desativar a classificação de segurança '${lbl}' (confirmação manual explícita)`,
                          `Toggle '${lbl}' safety classification (explicit manual confirmation)`
                        )}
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
                        className={`hmi-btn h-7 px-2.5 text-[11px] ${active ? "hmi-btn-teal" : ""}`}
                      >
                        {lbl}
                      </button>
                    );
                  })}
                  <button
                    type="button"
                    disabled={!ready}
                    title={tr(lang, "Remover a classificação de segurança deste tag (volta para não verificado)", "Clear safety classification for this tag (resets to unverified)")}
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
                    className="hmi-btn h-7 px-2.5 text-[11px]"
                  >
                    {tr(lang, "Limpar", "Clear")}
                  </button>
                </div>

                {editSafety.confirmation === "suggested_pending" && (
                  <div className="flex items-center gap-2">
                    <button
                      type="button"
                      disabled={!ready}
                      title={tr(lang, "Confirmar manualmente a classificação de segurança sugerida", "Manually confirm the suggested safety classification")}
                      onClick={() => {
                        const nextFns = [...editSafety.functions.filter((f) => f !== "unknown")];
                        if (
                          editSafety.suggested_function &&
                          editSafety.suggested_function !== "unknown" &&
                          !nextFns.includes(editSafety.suggested_function)
                        ) {
                          nextFns.push(editSafety.suggested_function);
                        }
                        const confirmed: SafetyClassification = {
                          ...editSafety,
                          functions: nextFns,
                          suggested_function: null,
                          provenance: "manual_review",
                          confirmation: "confirmed",
                        };
                        setEditSafety(confirmed);
                        void saveEdit(undefined, undefined, confirmed);
                      }}
                      className="hmi-btn hmi-btn-emerald h-7 px-2.5 text-[11px]"
                    >
                      {editSafety.suggested_function
                        ? `${tr(lang, "Confirmar sugestão", "Confirm suggestion")} (${editSafety.suggested_function.toUpperCase()})`
                        : tr(lang, "Confirmar sugestão", "Confirm suggestion")}
                    </button>
                    <button
                      type="button"
                      disabled={!ready}
                      title={tr(lang, "Rejeitar a sugestão de segurança (não renderizar badge PSD/ESD)", "Reject safety suggestion (do not render PSD/ESD badge)")}
                      onClick={() => {
                        const rejected: SafetyClassification = {
                          functions: [],
                          suggested_function: null,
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

                {(onBulkSafety || onConfirmPendingSafety) && filtered.length > 1 && (() => {
                  const pendingSuggestedCount = snapshot.project.instruments.filter(
                    (inst) =>
                      inst.decision !== "rejected" &&
                      inst.safety?.confirmation === "suggested_pending" &&
                      Boolean(inst.safety?.suggested_function)
                  ).length;
                  return (
                    <div className="flex flex-wrap items-center gap-2 pt-1 text-[10.5px]">
                      {onConfirmPendingSafety && pendingSuggestedCount > 0 && (
                        <button
                          type="button"
                          disabled={!ready}
                          title={tr(
                            lang,
                            "Confirmar em lote todas as sugestões PSD/ESD/F&G preservando a função sugerida de cada tag",
                            "Bulk-confirm all PSD/ESD/F&G suggestions while preserving each tag's suggested function"
                          )}
                          onClick={() => void onConfirmPendingSafety()}
                          className="hmi-btn hmi-btn-emerald h-7 px-2.5 text-[10.5px]"
                        >
                          {tr(
                            lang,
                            `Confirmar PSD/ESD sugeridos (${pendingSuggestedCount})`,
                            `Confirm suggested PSD/ESD (${pendingSuggestedCount})`
                          )}
                        </button>
                      )}
                      {onBulkSafety && (
                        <button
                          type="button"
                          disabled={!ready}
                          title={tr(lang, "Remover a classificação de segurança em lote de todos os tags filtrados", "Bulk-clear safety classification on all filtered tags")}
                          onClick={() =>
                            void onBulkSafety(
                              filtered.map(({ index }) => index),
                              {
                                functions: [],
                                suggested_function: null,
                                provenance: "manual_review",
                                confirmation: "unverified",
                                note: null,
                              }
                            )
                          }
                          className="hmi-btn h-7 px-2.5 text-[10.5px]"
                        >
                          {tr(
                            lang,
                            `Limpar segurança nos ${filtered.length} filtrados`,
                            `Clear safety on ${filtered.length} filtered`
                          )}
                        </button>
                      )}
                    </div>
                  );
                })()}

                <div>
                  <label
                    style={{ color: "var(--hmi-muted)" }}
                    className="block text-[11px] font-bold"
                  >
                    {tr(lang, "Associação Hidráulica", "Hydraulic Attachment")}
                  </label>
                  <select
                    value={attachmentKey(editAttach)}
                    title={tr(lang, "Definir o trecho ou equipamento ao qual este instrumento está conectado hidraulicamente", "Set the process line or equipment to which this instrument is hydraulically attached")}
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
                style={{ borderTop: "1px solid var(--hmi-divider)", color: "var(--hmi-muted)" }}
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
                  <div key={i} className="hmi-subtle p-2.5 font-mono-tech text-[10px]">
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
