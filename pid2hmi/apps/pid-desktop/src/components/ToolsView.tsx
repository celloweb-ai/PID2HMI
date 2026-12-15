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

  const tabs: Array<{ id: ToolTab; label: string; tip: string; icon: typeof Activity; count?: number }> = [
    {
      id: "quality",
      label: tr(lang, "Qualidade", "Quality"),
      tip: tr(lang, "Auditoria de qualidade: conflitos de unidade, órfãos e perfil HMI/ISA-101", "Quality audit: unit conflicts, orphans, and HMI/ISA-101 profile"),
      icon: AlertTriangle,
      count: snapshot.quality.unit_conflicts.length,
    },
    {
      id: "symbols",
      label: tr(lang, "Símbolos", "Symbols"),
      tip: tr(lang, "Visualizar biblioteca de símbolos vetoriais ISA-101 / Honeywell Experion PKS", "Browse ISA-101 / Honeywell Experion PKS vector symbol library"),
      icon: Shapes,
      count: symbols.length,
    },
    {
      id: "units",
      label: tr(lang, "Unidades (embutido)", "Units (built-in)"),
      tip: tr(lang, "Consultar ou substituir o catálogo canônico de unidades de engenharia e aliases", "Inspect or replace the canonical engineering unit catalog and aliases"),
      icon: Ruler,
      count: snapshot.catalog.units.length,
    },
    {
      id: "registry",
      label: tr(lang, "Registro CSV (opcional)", "CSV Registry (optional)"),
      tip: tr(lang, "Carregar e aplicar registro externo de mapeamento Tag -> Função HMI em CSV", "Load and apply external CSV Tag -> HMI Function mapping registry"),
      icon: FileSpreadsheet,
      count: snapshot.registry.length,
    },
    {
      id: "activity",
      label: tr(lang, "Atividade & Sobre", "Activity & About"),
      tip: tr(lang, "Consultar log de eventos da sessão atual e créditos das bibliotecas", "View current session activity log and library credits"),
      icon: Info,
    },
  ];

  return (
    <div className="flex h-full flex-col overflow-hidden">
      {/* Sub-Tabs Header */}
      <div className="neu-bar flex flex-wrap items-center gap-2 px-5 py-2.5">
        <div className="neu-pill-track flex-wrap">
          {tabs.map((t) => {
            const Icon = t.icon;
            const isActive = tab === t.id;
            return (
              <button
                key={t.id}
                type="button"
                title={t.tip}
                onClick={() => setTab(t.id)}
                className={
                  isActive
                    ? "hmi-btn hmi-btn-teal h-8 px-3 text-xs"
                    : "neu-pill-item h-8 px-3 text-xs"
                }
              >
                <Icon className="h-3.5 w-3.5" />
                <span>{t.label}</span>
                {t.count !== undefined && (
                  <span
                    className={`font-mono-tech rounded-full px-1.5 py-0.5 text-[10px] ${
                      isActive
                        ? "bg-white/20 text-white"
                        : "bg-[var(--hmi-bg)] text-[var(--hmi-muted)]"
                    }`}
                  >
                    {t.count}
                  </span>
                )}
              </button>
            );
          })}
        </div>
      </div>

      {/* Tab Content */}
      <div className="flex-1 overflow-y-auto p-6">
        {tab === "quality" && (
          <div className="mx-auto max-w-4xl space-y-5">
            <div className="grid grid-cols-2 gap-3.5 sm:grid-cols-4">
              {[
                [tr(lang, "Total", "Total"), snapshot.quality.total, "var(--hmi-text)"],
                [tr(lang, "Aceitos", "Accepted"), snapshot.quality.accepted, "var(--hmi-emerald)"],
                [tr(lang, "Pendentes", "Pending"), snapshot.quality.pending, "var(--hmi-warning)"],
                [tr(lang, "Órfãos (sem função)", "Orphans"), snapshot.quality.orphans.length, "var(--hmi-teal)"],
              ].map(([label, value, tone]) => (
                <div key={String(label)} className="hmi-panel p-4">
                  <div
                    style={{ color: "var(--hmi-muted)" }}
                    className="text-[10.5px] font-bold uppercase tracking-wider"
                  >
                    {label}
                  </div>
                  <div
                    style={{ color: String(tone) }}
                    className="font-mono-tech mt-1 text-2xl font-bold"
                  >
                    {value}
                  </div>
                </div>
              ))}
            </div>

            <div className="hmi-panel p-5">
              <h2 className="text-sm font-bold">
                {tr(lang, "Conflitos e Pendências de Unidade", "Unit Conflicts & Warnings")}
              </h2>
              {snapshot.quality.unit_conflicts.length === 0 ? (
                <div
                  style={{ color: "var(--hmi-emerald)" }}
                  className="mt-3 flex items-center gap-2 text-xs font-medium"
                >
                  <CheckCircle2 className="h-4 w-4" />
                  {tr(lang, "Nenhum conflito de unidade detectado.", "No unit conflicts detected.")}
                </div>
              ) : (
                <div className="mt-3 space-y-2">
                  {snapshot.quality.unit_conflicts.map((c, idx) => (
                    <div
                      key={idx}
                      style={{
                        backgroundColor: "var(--hmi-warning-soft)",
                        borderColor: "var(--hmi-warning)",
                      }}
                      className="flex items-center justify-between rounded-xl border px-3 py-2 text-xs"
                    >
                      <div>
                        <span className="font-mono-tech font-bold">{c.tag}</span>
                        <span style={{ color: "var(--hmi-muted)" }} className="mx-2">
                          ·
                        </span>
                        <span>
                          {c.kind.kind === "missing_unit_on_accepted"
                            ? tr(lang, "Tag aceito sem unidade", "Accepted tag missing unit")
                            : c.kind.kind === "ambiguous_pressure_unit"
                              ? `${tr(lang, "Unidade de pressão ambígua (use barg ou bara)", "Ambiguous pressure unit (use barg or bara)")}: ${c.kind.assigned}`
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
                        title={tr(lang, "Abrir este tag diretamente na Etapa 2 (Revisar tags) para correção", "Open this tag directly in Step 2 (Review tags) to fix it")}
                        style={{ color: "var(--hmi-teal)" }}
                        className="font-bold hover:underline"
                      >
                        {tr(lang, "Revisar", "Inspect")}
                      </button>
                    </div>
                  ))}
                </div>
              )}
            </div>
            {snapshot.quality.hmi_compliance && (() => {
              const hc = snapshot.quality.hmi_compliance;
              const hasData = hc.data_bound_objects > 0;
              const profileClean =
                hasData &&
                hc.compliant &&
                hc.missing_eu_count === 0 &&
                snapshot.quality.unit_conflicts.length === 0;
              const badgeColor = !hasData
                ? "var(--hmi-muted)"
                : profileClean
                  ? "var(--hmi-emerald)"
                  : "var(--hmi-warning)";
              const badgeText = !hasData
                ? tr(lang, "SEM TAGS AVALIADOS", "NO TAGS EVALUATED")
                : profileClean
                  ? tr(lang, "PERFIL VERIFICADO (AUTOMÁTICO)", "PROFILE CHECKS PASSED (AUTO)")
                  : tr(lang, "PENDÊNCIAS NO PERFIL QA", "QA PROFILE ATTENTION");
              return (
                <div className="hmi-panel p-5">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div>
                      <h2 className="text-sm font-bold">
                        {tr(
                          lang,
                          "Checagem do Perfil HMI / ISA-101 (Automática)",
                          "HMI / ISA-101 Profile Check (Automated)"
                        )}
                      </h2>
                      <p style={{ color: "var(--hmi-muted)" }} className="mt-0.5 text-[11px]">
                        {tr(
                          lang,
                          "Verifica limites configurados do perfil do projeto (não substitui revisão de engenharia nem certificação ISA-101).",
                          "Checks configured project profile limits (does not replace engineering review or formal ISA-101 certification)."
                        )}
                      </p>
                    </div>
                    <span
                      style={{ color: badgeColor }}
                      className="neu-badge font-mono-tech px-3 py-1 text-[11px] font-bold"
                    >
                      {badgeText}
                    </span>
                  </div>
                  <div className="mt-3.5 grid grid-cols-2 gap-3 text-xs sm:grid-cols-4">
                    <div className="hmi-subtle p-3">
                      <div style={{ color: "var(--hmi-muted)" }} className="text-[10px] font-bold uppercase">
                        {tr(lang, "Objetos Dinâmicos", "Data-Bound Objects")}
                      </div>
                      <div className="font-mono-tech mt-1 text-sm font-bold">
                        {hc.data_bound_objects} / {hc.max_data_bound_objects}
                      </div>
                    </div>
                    <div className="hmi-subtle p-3">
                      <div style={{ color: "var(--hmi-muted)" }} className="text-[10px] font-bold uppercase">
                        {tr(lang, "Objetos Totais Est.", "Est. Total Objects")}
                      </div>
                      <div className="font-mono-tech mt-1 text-sm font-bold">
                        {hc.estimated_total_objects} / {hc.max_total_objects}
                      </div>
                    </div>
                    <div className="hmi-subtle p-3">
                      <div style={{ color: "var(--hmi-muted)" }} className="text-[10px] font-bold uppercase">
                        {tr(lang, "Sem Unidade (EU)", "Missing EU")}
                      </div>
                      <div className="font-mono-tech mt-1 text-sm font-bold">
                        {hc.missing_eu_count}
                      </div>
                    </div>
                    <div className="hmi-subtle p-3">
                      <div style={{ color: "var(--hmi-muted)" }} className="text-[10px] font-bold uppercase">
                        {tr(lang, "Tags > 16 chars (máx.)", "Tags > 16 chars (max)")}
                      </div>
                      <div className="font-mono-tech mt-1 text-sm font-bold">
                        {hc.tagnames_over_max.length}
                      </div>
                    </div>
                  </div>
                  {(hc.non_whitelisted_units.length > 0 || hc.tagnames_over_recommended.length > 0) && (
                    <div className="mt-3 space-y-1.5 text-[11px]">
                      {hc.non_whitelisted_units.length > 0 && (
                        <div className="hmi-subtle px-3 py-2">
                          <span style={{ color: "var(--hmi-warning)" }} className="font-bold">
                            {tr(lang, "Unidades fora da whitelist HMI:", "Units outside HMI whitelist:")}
                          </span>{" "}
                          <span className="font-mono-tech">{hc.non_whitelisted_units.join(", ")}</span>
                        </div>
                      )}
                      {hc.tagnames_over_recommended.length > 0 && (
                        <div className="hmi-subtle px-3 py-2">
                          <span style={{ color: "var(--hmi-muted)" }} className="font-bold">
                            {tr(lang, "Tags acima do recomendado (>12 chars):", "Tags above recommended (>12 chars):")}
                          </span>{" "}
                          <span className="font-mono-tech">
                            {hc.tagnames_over_recommended.slice(0, 12).join(", ")}
                            {hc.tagnames_over_recommended.length > 12
                              ? ` (+${hc.tagnames_over_recommended.length - 12})`
                              : ""}
                          </span>
                        </div>
                      )}
                    </div>
                  )}
                </div>
              );
            })()}
            {/* Topology Verification Summary */}
            {(() => {
              const tv = snapshot.topology_verification;
              const cov = tv.extraction_coverage;
              const covLabel =
                cov.kind === "complete"
                  ? tr(lang, `Completa (${cov.tiles_ok}/${cov.tiles_expected} blocos)`, `Complete (${cov.tiles_ok}/${cov.tiles_expected} tiles)`)
                  : cov.kind === "partial"
                    ? tr(lang, `Parcial (${cov.tiles_ok}/${cov.tiles_expected} blocos)`, `Partial (${cov.tiles_ok}/${cov.tiles_expected} tiles)`)
                    : cov.kind === "offline_flat"
                      ? tr(lang, "Heurística offline", "Offline heuristic")
                      : tr(lang, "Desconhecida", "Unknown");
              return (
                <div className="hmi-panel p-5">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <h2 className="text-sm font-bold">
                      {tr(lang, "Verificação de Topologia", "Topology Verification")}
                    </h2>
                    <span
                      style={{
                        color: tv.human_reviewed ? "var(--hmi-emerald)" : "var(--hmi-warning)",
                      }}
                      className="neu-badge font-mono-tech px-3 py-1 text-[11px] font-bold"
                    >
                      {tv.human_reviewed
                        ? tr(lang, "REVISADA POR ENGENHEIRO", "HUMAN REVIEWED")
                        : tr(lang, "PENDENTE DE CONFIRMAÇÃO", "CONFIRMATION PENDING")}
                    </span>
                  </div>
                  <div className="mt-3 grid grid-cols-2 gap-3 text-xs sm:grid-cols-4">
                    <div className="hmi-subtle p-3">
                      <div style={{ color: "var(--hmi-muted)" }} className="text-[10px] font-bold uppercase">
                        {tr(lang, "Origem", "Source")}
                      </div>
                      <div className="font-mono-tech mt-1 text-xs font-bold">
                        {tv.source === "vlm_extraction"
                          ? tr(lang, "Extração VLM", "VLM extraction")
                          : tv.source === "offline_heuristic"
                            ? tr(lang, "Heurística offline", "Offline heuristic")
                            : tv.source === "imported_json"
                              ? tr(lang, "JSON importado", "Imported JSON")
                              : tv.source === "manual_construction"
                                ? tr(lang, "Construção manual", "Manual construction")
                                : tv.source === "synthetic_reference"
                                  ? tr(lang, "Demo de referência", "Reference demo")
                                  : tr(lang, "Desconhecida", "Unknown")}
                      </div>
                    </div>
                    <div className="hmi-subtle p-3">
                      <div style={{ color: "var(--hmi-muted)" }} className="text-[10px] font-bold uppercase">
                        {tr(lang, "Cobertura", "Coverage")}
                      </div>
                      <div className="font-mono-tech mt-1 text-xs font-bold">{covLabel}</div>
                    </div>
                    <div className="hmi-subtle p-3">
                      <div style={{ color: "var(--hmi-muted)" }} className="text-[10px] font-bold uppercase">
                        {tr(lang, "Conflitos", "Conflicts")}
                      </div>
                      <div
                        style={{
                          color: tv.conflict_count > 0 ? "var(--hmi-warning)" : "var(--hmi-emerald)",
                        }}
                        className="font-mono-tech mt-1 text-xs font-bold"
                      >
                        {tv.conflict_count}
                      </div>
                    </div>
                    <div className="hmi-subtle p-3">
                      <div style={{ color: "var(--hmi-muted)" }} className="text-[10px] font-bold uppercase">
                        {tr(lang, "Revisor", "Reviewer")}
                      </div>
                      <div className="font-mono-tech mt-1 truncate text-xs font-bold">
                        {tv.reviewed_by || "—"}
                      </div>
                    </div>
                  </div>
                  {tv.invalidated_reason && (
                    <div
                      style={{
                        backgroundColor: "var(--hmi-warning-soft)",
                        borderColor: "var(--hmi-warning)",
                      }}
                      className="mt-3 rounded-xl border px-3 py-2 text-[11px]"
                    >
                      <span className="font-bold">
                        {tr(lang, "Motivo da invalidação:", "Invalidation reason:")}
                      </span>{" "}
                      {tv.invalidated_reason}
                    </div>
                  )}
                  {tv.conflicts && tv.conflicts.length > 0 && (
                    <div className="mt-3 space-y-1 text-[11px]">
                      {tv.conflicts.slice(0, 8).map((cf, i) => (
                        <div key={i} className="hmi-subtle px-3 py-1.5 font-mono-tech">
                          {cf}
                        </div>
                      ))}
                    </div>
                  )}
                </div>
              );
            })()}
          </div>
        )}

        {tab === "registry" && (
          <div className="mx-auto max-w-4xl space-y-4">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div>
                <h2 className="text-sm font-bold">
                  {tr(lang, "Registro HMI (CSV)", "HMI Registry (CSV)")}
                </h2>
                <p style={{ color: "var(--hmi-muted)" }} className="font-mono-tech text-[11px]">
                  tag_no_norm,function_tag_norm,unit_canonical,description,status
                </p>
              </div>
              <div className="flex gap-2">
                <button
                  type="button"
                  disabled={busy}
                  onClick={() => void onLoadRegistry()}
                  title={tr(lang, "Carregar arquivo CSV de registro HMI (tag_no_norm, function_tag_norm, unit_canonical)", "Load HMI registry CSV file (tag_no_norm, function_tag_norm, unit_canonical)")}
                  className="hmi-btn hmi-btn-teal h-8 px-3 text-xs"
                >
                  <Upload className="h-3.5 w-3.5" />
                  <span>{tr(lang, "Carregar CSV", "Load CSV")}</span>
                </button>
                {snapshot.registry.length > 0 && snapshot.project.instruments.length > 0 && (
                  <button
                    type="button"
                    disabled={busy}
                    onClick={() => void onRunRegistryMapping()}
                    title={tr(lang, "Aplicar somente os mapeamentos do Registro CSV aos tags do projeto aberto", "Apply only the CSV Registry mappings to tags in the open project")}
                    className="hmi-btn h-8 px-3 text-xs"
                  >
                    {tr(lang, "Aplicar somente Registro", "Apply Registry only")}
                  </button>
                )}
              </div>
            </div>

            <div className="hmi-panel overflow-hidden">
              {snapshot.registry.length === 0 ? (
                <div style={{ color: "var(--hmi-muted)" }} className="p-8 text-center text-xs">
                  {tr(lang, "Nenhum CSV de registro carregado.", "No registry CSV loaded.")}
                </div>
              ) : (
                <table className="w-full text-left text-xs">
                  <thead
                    style={{
                      backgroundColor: "var(--hmi-subtle)",
                      borderBottom: "1px solid var(--hmi-divider)",
                      color: "var(--hmi-muted)",
                    }}
                    className="text-[11px] uppercase"
                  >
                    <tr>
                      <th className="px-4 py-2.5">Tag</th>
                      <th className="px-3 py-2.5">{tr(lang, "Tag de Função", "Function Tag")}</th>
                      <th className="px-3 py-2.5">{tr(lang, "Unidade", "Unit")}</th>
                      <th className="px-3 py-2.5">Status</th>
                      <th className="px-4 py-2.5">{tr(lang, "Descrição", "Description")}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {snapshot.registry.slice(0, 200).map((m, i) => (
                      <tr key={i} style={{ borderBottom: "1px solid var(--hmi-divider)" }}>
                        <td className="font-mono-tech px-4 py-2 font-semibold">{m.tag_no_norm}</td>
                        <td
                          style={{ color: "var(--hmi-teal)" }}
                          className="font-mono-tech px-3 py-2 font-medium"
                        >
                          {m.function_tag_norm}
                        </td>
                        <td className="font-mono-tech px-3 py-2">{m.unit_canonical}</td>
                        <td className="px-3 py-2">{m.status}</td>
                        <td style={{ color: "var(--hmi-muted)" }} className="px-4 py-2">
                          {m.description}
                        </td>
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
                <h2 className="text-sm font-bold">
                  {tr(lang, "Catálogo Canônico de Unidades", "Canonical Unit Catalog")}
                </h2>
                <p style={{ color: "var(--hmi-muted)" }} className="text-xs">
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
                title={tr(lang, "Carregar arquivo JSON personalizado para substituir o catálogo de unidades canônicas", "Load custom JSON file to replace the canonical unit catalog")}
                className="hmi-btn h-8 px-3 text-xs"
              >
                <Upload className="h-3.5 w-3.5" />
                <span>{tr(lang, "Substituir JSON", "Replace JSON")}</span>
              </button>
            </div>

            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
              {snapshot.catalog.units.map((u) => (
                <div
                  key={u.canonical}
                  className="hmi-panel flex items-center justify-between px-4 py-3 text-xs"
                >
                  <span style={{ color: "var(--hmi-teal)" }} className="font-mono-tech font-bold">
                    {u.canonical}
                  </span>
                  <span style={{ color: "var(--hmi-muted)" }} className="font-mono-tech">
                    {u.aliases.length > 0 ? `← ${u.aliases.join(", ")}` : "—"}
                  </span>
                </div>
              ))}
            </div>
          </div>
        )}

        {tab === "symbols" && (
          <div className="mx-auto max-w-5xl space-y-4">
            <div style={{ color: "var(--hmi-muted)" }} className="text-xs font-medium">
              {tr(
                lang,
                "Biblioteca ISA-101 / Honeywell Experion PKS (CC BY 4.0 — paleta neutra para AVEVA PI Vision)",
                "ISA-101 / Honeywell Experion PKS Symbol Library (CC BY 4.0 — neutral palette for AVEVA PI Vision)"
              )}
            </div>

            <div className="grid grid-cols-2 gap-4 sm:grid-cols-3 md:grid-cols-4">
              {symbols.map((sym) => (
                <div
                  key={sym.id}
                  className="hmi-panel flex flex-col items-center p-4 text-center"
                >
                  <div className="hmi-subtle flex h-24 w-24 items-center justify-center p-2">
                    <img
                      src={`data:image/svg+xml;charset=utf-8,${encodeURIComponent(sym.svg)}`}
                      alt={lang === "pt" ? sym.name_pt : sym.name_en}
                      draggable={false}
                      className="h-full w-full object-contain"
                    />
                  </div>
                  <div className="mt-3 text-xs font-bold">
                    {lang === "pt" ? sym.name_pt : sym.name_en}
                  </div>
                  <div style={{ color: "var(--hmi-muted)" }} className="mt-0.5 text-[10px]">
                    {sym.category === "Indicators"
                      ? tr(lang, "Indicadores", "Indicators")
                      : sym.category === "Valves"
                        ? tr(lang, "Válvulas", "Valves")
                        : sym.category === "Equipment"
                          ? tr(lang, "Equipamentos", "Equipment")
                          : sym.category === "Instruments"
                            ? tr(lang, "Instrumentos", "Instruments")
                            : sym.category}{" "}
                    · {sym.license}
                  </div>
                  {sym.source_label && (
                    <div style={{ color: "var(--hmi-teal)" }} className="mt-0.5 text-[10px] font-medium">
                      {sym.source_label}
                    </div>
                  )}
                  {sym.attribution && (
                    <div
                      style={{ color: "var(--hmi-muted)" }}
                      className="mt-1 line-clamp-2 text-[9.5px] leading-snug"
                      title={sym.attribution}
                    >
                      {sym.attribution}
                    </div>
                  )}
                </div>
              ))}
            </div>
          </div>
        )}

        {tab === "activity" && (
          <div className="mx-auto max-w-4xl space-y-6">
            <div className="hmi-panel p-5">
              <h2 className="flex items-center gap-2 text-sm font-bold">
                <Activity style={{ color: "var(--hmi-teal)" }} className="h-4 w-4" />
                {tr(lang, "Registro de Atividade da Sessão", "Session Activity Log")}
              </h2>
              <div className="mt-3 max-h-56 space-y-1.5 overflow-y-auto font-mono-tech text-[11px]">
                {[...snapshot.events].reverse().map((ev, i) => (
                  <div key={i} className="hmi-subtle px-3 py-1.5">
                    {ev}
                  </div>
                ))}
              </div>
            </div>

            {snapshot.audit_log.length > 0 && (
              <div className="hmi-panel p-5">
                <h2 className="flex items-center gap-2 text-sm font-bold">
                  <FileSpreadsheet style={{ color: "var(--hmi-indigo)" }} className="h-4 w-4" />
                  {tr(lang, "Histórico de Importações da Base Excel", "Excel Tag DB Import Audit Log")}
                </h2>
                <div className="mt-3 max-h-56 space-y-2 overflow-y-auto text-[11px]">
                  {[...snapshot.audit_log].reverse().map((a, i) => (
                    <div key={i} className="hmi-subtle flex flex-wrap items-center justify-between gap-2 px-3 py-2">
                      <div className="min-w-0">
                        <span className="font-mono-tech font-bold">{a.file_name}</span>
                        <span style={{ color: "var(--hmi-muted)" }} className="mx-1.5">
                          · {a.sheet_name} (
                          {a.mode === "Merge"
                            ? tr(lang, "Mesclar", "Merge")
                            : tr(lang, "Substituir", "Replace")}
                          )
                        </span>
                        <span style={{ color: "var(--hmi-muted)" }} className="font-mono-tech text-[10px]">
                          {a.timestamp}
                        </span>
                      </div>
                      <div className="font-mono-tech flex items-center gap-2 text-[10.5px] font-semibold">
                        <span style={{ color: "var(--hmi-emerald)" }}>+{a.inserted}</span>
                        <span style={{ color: "var(--hmi-teal)" }}>~{a.updated}</span>
                        {a.rejected > 0 && (
                          <span style={{ color: "var(--hmi-warning)" }}>!{a.rejected}</span>
                        )}
                      </div>
                    </div>
                  ))}
                </div>
              </div>
            )}

            <div className="hmi-panel p-5">
              <h2 className="flex items-center gap-2 text-sm font-bold">
                <BookOpen style={{ color: "var(--hmi-emerald)" }} className="h-4 w-4" />
                {tr(lang, "Sobre o PID2HMI & Créditos de Terceiros", "About PID2HMI & Third-Party Credits")}
              </h2>
              <div className="mt-3 space-y-2 text-xs">
                {credits.map((c) => (
                  <div key={c.name} className="hmi-subtle px-3.5 py-2.5">
                    <span className="font-bold">{c.name}</span>{" "}
                    <span
                      style={{ color: "var(--hmi-teal)" }}
                      className="font-mono-tech text-[10.5px] font-semibold"
                    >
                      ({c.license})
                    </span>
                    <p style={{ color: "var(--hmi-muted)" }} className="mt-0.5 text-[11px]">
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
