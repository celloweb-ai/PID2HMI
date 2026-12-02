import { useState } from "react";
import {
  Activity,
  AlertTriangle,
  BookOpen,
  CheckCircle2,
  FileSpreadsheet,
  Info,
  Ruler,
  Shapes,
  Upload,
} from "lucide-react";
import type {
  ActiveNav,
  AppSnapshot,
  CreditDto,
  SymbolItemDto,
} from "../types";
import { tr, type Lang } from "../i18n";

interface ToolsViewProps {
  snapshot: AppSnapshot;
  symbols: SymbolItemDto[];
  credits: CreditDto[];
  onLoadRegistry: () => Promise<void>;
  onLoadUnits: () => Promise<void>;
  onRunRegistryMapping: () => Promise<void>;
  onInspectTag: (index: number) => void;
  onNavigate: (nav: ActiveNav) => void;
  busy: boolean;
  lang: Lang;
}

type ToolTab = "quality" | "registry" | "units" | "symbols" | "activity";

export function ToolsView({
  snapshot,
  symbols,
  credits,
  onLoadRegistry,
  onLoadUnits,
  onRunRegistryMapping,
  onInspectTag,
  busy,
  lang,
}: ToolsViewProps) {
  const [tab, setTab] = useState<ToolTab>("quality");
  const [symbolFilter, setSymbolFilter] = useState("all");

  const tabs: Array<{ id: ToolTab; label: string; icon: typeof Activity; count?: number }> = [
    {
      id: "quality",
      label: tr(lang, "Qualidade", "Quality"),
      icon: AlertTriangle,
      count: snapshot.quality.unit_conflicts.length,
    },
    {
      id: "symbols",
      label: tr(lang, "Símbolos", "Symbols"),
      icon: Shapes,
      count: symbols.length,
    },
    {
      id: "units",
      label: tr(lang, "Unidades (embutido)", "Units (built-in)"),
      icon: Ruler,
      count: snapshot.catalog.units.length,
    },
    {
      id: "registry",
      label: tr(lang, "Registro CSV (opcional)", "CSV Registry (optional)"),
      icon: FileSpreadsheet,
      count: snapshot.registry.length,
    },
    {
      id: "activity",
      label: tr(lang, "Atividade & Sobre", "Activity & About"),
      icon: Info,
    },
  ];

  const filteredSymbols = symbols.filter((s) => {
    if (symbolFilter === "fuxa") return s.license === "MIT";
    if (symbolFilter === "hmi") return s.license !== "MIT";
    return true;
  });

  return (
    <div className="flex h-full flex-col overflow-hidden">
      {/* Sub-Tabs Header */}
      <div className="flex flex-wrap items-center gap-1.5 border-b border-slate-200 bg-white px-5 py-2.5 dark:border-slate-800/80 dark:bg-[#0f1623]">
        {tabs.map((t) => {
          const Icon = t.icon;
          const isActive = tab === t.id;
          return (
            <button
              key={t.id}
              type="button"
              onClick={() => setTab(t.id)}
              className={`inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium transition ${
                isActive
                  ? "bg-sky-500/12 text-sky-700 dark:bg-sky-500/18 dark:text-sky-300"
                  : "text-slate-500 hover:bg-slate-100 hover:text-slate-800 dark:text-slate-400 dark:hover:bg-slate-800/60"
              }`}
            >
              <Icon className="h-3.5 w-3.5" />
              <span>{t.label}</span>
              {t.count !== undefined && (
                <span className="font-mono-tech rounded-full bg-slate-200/80 px-1.5 py-0.2 text-[10px] dark:bg-slate-800">
                  {t.count}
                </span>
              )}
            </button>
          );
        })}
      </div>

      {/* Tab Content */}
      <div className="flex-1 overflow-y-auto p-6">
        {tab === "quality" && (
          <div className="mx-auto max-w-4xl space-y-5">
            <div className="grid grid-cols-2 gap-3 sm:grid-cols-4">
              {[
                [tr(lang, "Total", "Total"), snapshot.quality.total, "text-slate-900 dark:text-slate-100"],
                [tr(lang, "Aceitos", "Accepted"), snapshot.quality.accepted, "text-emerald-600 dark:text-emerald-400"],
                [tr(lang, "Pendentes", "Pending"), snapshot.quality.pending, "text-amber-600 dark:text-amber-400"],
                [tr(lang, "Órfãos (sem função)", "Orphans"), snapshot.quality.orphans.length, "text-sky-600 dark:text-sky-400"],
              ].map(([label, value, tone]) => (
                <div
                  key={String(label)}
                  className="rounded-xl border border-slate-200 bg-white p-4 dark:border-slate-800 dark:bg-[#141c2b]"
                >
                  <div className="text-[11px] text-slate-500 dark:text-slate-400">{label}</div>
                  <div className={`font-mono-tech mt-1 text-2xl font-bold ${tone}`}>{value}</div>
                </div>
              ))}
            </div>

            <div className="rounded-xl border border-slate-200 bg-white p-5 dark:border-slate-800 dark:bg-[#141c2b]">
              <h2 className="text-sm font-semibold text-slate-900 dark:text-slate-100">
                {tr(lang, "Conflitos e Pendências de Unidade", "Unit Conflicts & Warnings")}
              </h2>
              {snapshot.quality.unit_conflicts.length === 0 ? (
                <div className="mt-3 flex items-center gap-2 text-xs text-emerald-600 dark:text-emerald-400">
                  <CheckCircle2 className="h-4 w-4" />
                  {tr(lang, "Nenhum conflito de unidade detectado.", "No unit conflicts detected.")}
                </div>
              ) : (
                <div className="mt-3 space-y-2">
                  {snapshot.quality.unit_conflicts.map((c, idx) => (
                    <div
                      key={idx}
                      className="flex items-center justify-between rounded-lg border border-amber-500/25 bg-amber-500/[0.06] px-3 py-2 text-xs"
                    >
                      <div>
                        <span className="font-mono-tech font-semibold">{c.tag}</span>
                        <span className="mx-2 text-slate-400">·</span>
                        <span className="text-slate-600 dark:text-slate-300">
                          {c.kind.kind === "missing_unit_on_accepted"
                            ? tr(lang, "Tag aceito sem unidade", "Accepted tag missing unit")
                            : c.kind.kind === "registry_ambiguity"
                              ? `${tr(lang, "Ambiguidade no registro", "Registry ambiguity")}: ${c.kind.units.join(", ")}`
                              : c.kind.kind === "registry_mismatch"
                                ? `${tr(lang, "Divergência com registro", "Registry mismatch")}: ${c.kind.assigned} ≠ ${c.kind.registry_units.join(", ")}`
                                : `${tr(lang, "Unidade fora do catálogo", "Non-canonical unit")}: ${c.kind.assigned}`}
                        </span>
                      </div>
                      <button
                        type="button"
                        onClick={() => onInspectTag(c.index)}
                        className="font-semibold text-sky-600 hover:underline dark:text-sky-400"
                      >
                        {tr(lang, "Revisar", "Inspect")}
                      </button>
                    </div>
                  ))}
                </div>
              )}
            </div>
          </div>
        )}

        {tab === "registry" && (
          <div className="mx-auto max-w-4xl space-y-4">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div>
                <h2 className="text-sm font-semibold">
                  {tr(lang, "Registro HMI (CSV)", "HMI Registry (CSV)")}
                </h2>
                <p className="font-mono-tech text-[11px] text-slate-500">
                  tag_no_norm,function_tag_norm,unit_canonical,description,status
                </p>
              </div>
              <div className="flex gap-2">
                <button
                  type="button"
                  disabled={busy}
                  onClick={() => void onLoadRegistry()}
                  className="inline-flex items-center gap-1.5 rounded-lg bg-sky-600 px-3 py-1.5 text-xs font-semibold text-white hover:bg-sky-500"
                >
                  <Upload className="h-3.5 w-3.5" />
                  {tr(lang, "Carregar CSV", "Load CSV")}
                </button>
                {snapshot.registry.length > 0 && snapshot.project.instruments.length > 0 && (
                  <button
                    type="button"
                    disabled={busy}
                    onClick={() => void onRunRegistryMapping()}
                    className="rounded-lg border border-slate-200 px-3 py-1.5 text-xs font-semibold dark:border-slate-700"
                  >
                    {tr(lang, "Aplicar somente Registro", "Apply Registry only")}
                  </button>
                )}
              </div>
            </div>

            <div className="overflow-hidden rounded-xl border border-slate-200 bg-white dark:border-slate-800 dark:bg-[#141c2b]">
              {snapshot.registry.length === 0 ? (
                <div className="p-8 text-center text-xs text-slate-500">
                  {tr(lang, "Nenhum CSV de registro carregado.", "No registry CSV loaded.")}
                </div>
              ) : (
                <table className="w-full text-left text-xs">
                  <thead className="border-b border-slate-200 bg-slate-50 text-[11px] uppercase text-slate-500 dark:border-slate-800 dark:bg-slate-900">
                    <tr>
                      <th className="px-4 py-2">Tag</th>
                      <th className="px-3 py-2">Function Tag</th>
                      <th className="px-3 py-2">{tr(lang, "Unidade", "Unit")}</th>
                      <th className="px-3 py-2">Status</th>
                      <th className="px-4 py-2">{tr(lang, "Descrição", "Description")}</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-200/70 dark:divide-slate-800">
                    {snapshot.registry.slice(0, 200).map((m, i) => (
                      <tr key={i}>
                        <td className="font-mono-tech px-4 py-2 font-semibold">{m.tag_no_norm}</td>
                        <td className="font-mono-tech px-3 py-2 text-sky-600 dark:text-sky-400">
                          {m.function_tag_norm}
                        </td>
                        <td className="font-mono-tech px-3 py-2">{m.unit_canonical}</td>
                        <td className="px-3 py-2">{m.status}</td>
                        <td className="px-4 py-2 text-slate-500">{m.description}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              )}
            </div>
          </div>
        )}

        {tab === "units" && (
          <div className="mx-auto max-w-3xl space-y-4">
            <div className="flex items-center justify-between">
              <div>
                <h2 className="text-sm font-semibold">
                  {tr(lang, "Catálogo Canônico de Unidades", "Canonical Unit Catalog")}
                </h2>
                <p className="text-xs text-slate-500">
                  {tr(
                    lang,
                    "Apenas normalização de grafia (aliases). Sem conversão numérica. bar ≠ barg.",
                    "Spelling aliases only. No numerical conversion. bar ≠ barg."
                  )}
                </p>
              </div>
              <button
                type="button"
                disabled={busy}
                onClick={() => void onLoadUnits()}
                className="inline-flex items-center gap-1.5 rounded-lg border border-slate-200 bg-white px-3 py-1.5 text-xs font-semibold hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-900"
              >
                <Upload className="h-3.5 w-3.5" />
                {tr(lang, "Substituir JSON", "Replace JSON")}
              </button>
            </div>

            <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
              {snapshot.catalog.units.map((u) => (
                <div
                  key={u.canonical}
                  className="flex items-center justify-between rounded-xl border border-slate-200 bg-white px-4 py-3 text-xs dark:border-slate-800 dark:bg-[#141c2b]"
                >
                  <span className="font-mono-tech font-bold text-sky-600 dark:text-sky-400">
                    {u.canonical}
                  </span>
                  <span className="font-mono-tech text-slate-500">
                    {u.aliases.length > 0 ? `← ${u.aliases.join(", ")}` : "—"}
                  </span>
                </div>
              ))}
            </div>
          </div>
        )}

        {tab === "symbols" && (
          <div className="mx-auto max-w-5xl space-y-4">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex gap-1.5">
                {[
                  ["all", tr(lang, "Todos", "All")],
                  ["fuxa", "FUXA Shapes (MIT)"],
                  ["hmi", "HMI Library (CC BY 4.0)"],
                ].map(([id, label]) => (
                  <button
                    key={id}
                    type="button"
                    onClick={() => setSymbolFilter(id)}
                    className={`rounded-lg px-3 py-1.5 text-xs font-medium ${
                      symbolFilter === id
                        ? "bg-sky-600 text-white"
                        : "border border-slate-200 bg-white text-slate-600 dark:border-slate-700 dark:bg-slate-900 dark:text-slate-300"
                    }`}
                  >
                    {label}
                  </button>
                ))}
              </div>
            </div>

            <div className="grid grid-cols-2 gap-3 sm:grid-cols-3 md:grid-cols-4">
              {filteredSymbols.map((sym) => (
                <div
                  key={sym.id}
                  className="flex flex-col items-center rounded-xl border border-slate-200 bg-white p-4 text-center dark:border-slate-800 dark:bg-[#141c2b]"
                >
                  <div
                    className="flex h-24 w-24 items-center justify-center"
                    dangerouslySetInnerHTML={{ __html: sym.svg }}
                  />
                  <div className="mt-2 text-xs font-semibold text-slate-900 dark:text-slate-100">
                    {lang === "pt" ? sym.name_pt : sym.name_en}
                  </div>
                  <div className="mt-0.5 text-[10px] text-slate-500">
                    {sym.category} · {sym.license}
                  </div>
                </div>
              ))}
            </div>
          </div>
        )}

        {tab === "activity" && (
          <div className="mx-auto max-w-4xl space-y-6">
            <div className="rounded-xl border border-slate-200 bg-white p-5 dark:border-slate-800 dark:bg-[#141c2b]">
              <h2 className="flex items-center gap-2 text-sm font-semibold">
                <Activity className="h-4 w-4 text-sky-500" />
                {tr(lang, "Registro de Atividade da Sessão", "Session Activity Log")}
              </h2>
              <div className="mt-3 max-h-56 space-y-1.5 overflow-y-auto font-mono-tech text-[11px] text-slate-600 dark:text-slate-300">
                {[...snapshot.events].reverse().map((ev, i) => (
                  <div
                    key={i}
                    className="rounded bg-slate-50 px-2.5 py-1.5 dark:bg-slate-900/60"
                  >
                    {ev}
                  </div>
                ))}
              </div>
            </div>

            <div className="rounded-xl border border-slate-200 bg-white p-5 dark:border-slate-800 dark:bg-[#141c2b]">
              <h2 className="flex items-center gap-2 text-sm font-semibold">
                <BookOpen className="h-4 w-4 text-emerald-500" />
                {tr(lang, "Sobre o PID2HMI & Créditos de Terceiros", "About PID2HMI & Third-Party Credits")}
              </h2>
              <div className="mt-3 space-y-2 text-xs">
                {credits.map((c) => (
                  <div
                    key={c.name}
                    className="rounded-lg bg-slate-50 px-3 py-2 dark:bg-slate-900/60"
                  >
                    <span className="font-semibold text-slate-900 dark:text-slate-100">
                      {c.name}
                    </span>{" "}
                    <span className="rounded bg-slate-200/80 px-1.5 py-0.5 font-mono-tech text-[10px] dark:bg-slate-800">
                      {c.license}
                    </span>
                    <p className="mt-0.5 text-[11px] text-slate-500 dark:text-slate-400">
                      {c.description}
                    </p>
                  </div>
                ))}
              </div>
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
