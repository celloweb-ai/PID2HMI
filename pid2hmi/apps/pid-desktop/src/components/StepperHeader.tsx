import { Database, Layers, RotateCcw, Save } from "lucide-react";
import type { ActiveNav, AppSnapshot } from "../types";
import { tr, type Lang } from "../i18n";

interface StepperHeaderProps {
  active: ActiveNav;
  onSelect: (nav: ActiveNav) => void;
  snapshot: AppSnapshot;
  onRenameProject: (name: string) => void;
  onSaveSession: () => void;
  onClearSession: () => void;
  busy: boolean;
  lang: Lang;
  onSetLang: (lang: Lang) => void;
  dark: boolean;
  onSetDark: (dark: boolean) => void;
  onOpenHelp: () => void;
  onOpenAbout: () => void;
  showHelp: boolean;
  showAbout: boolean;
}

export function StepperHeader({
  active,
  onSelect,
  snapshot,
  onRenameProject,
  onSaveSession,
  onClearSession,
  busy,
  lang,
  onSetLang,
  dark,
  onSetDark,
  onOpenHelp,
  onOpenAbout,
  showHelp,
  showAbout,
}: StepperHeaderProps) {
  const { quality, tag_db_count } = snapshot;
  const conflicts = quality.unit_conflicts.length;
  const hasWorkspace =
    snapshot.project.instruments.length > 0 ||
    snapshot.has_experion_model ||
    snapshot.preview.has_source_preview;

  const steps: Array<{
    id: ActiveNav;
    num: number;
    label: string;
    activeClass: string;
    tip: string;
  }> = [
    {
      id: "import",
      num: 1,
      label: tr(lang, "Importar P&ID", "Import P&ID"),
      activeClass: "hmi-btn-teal",
      tip: tr(
        lang,
        "Etapa 1: abrir P&ID (PDF, DXF, DWG, imagem) ou planilha Excel de tags",
        "Step 1: open P&ID (PDF, DXF, DWG, image) or Excel tag sheet"
      ),
    },
    {
      id: "review",
      num: 2,
      label: tr(lang, "Revisar tags", "Review tags"),
      activeClass: "hmi-btn-indigo",
      tip: tr(
        lang,
        "Etapa 2: revisar tags ISA-5.1, funções HMI, unidades e decisões",
        "Step 2: review ISA-5.1 tags, HMI functions, units, and decisions"
      ),
    },
    {
      id: "preview",
      num: 3,
      label: tr(lang, "Prévia e Experion 4K", "Preview & Experion 4K"),
      activeClass: "hmi-btn-violet",
      tip: tr(
        lang,
        "Etapa 3: inspecionar documento original, OCR e tela 4K Experion PKS / PI Vision",
        "Step 3: inspect original document, OCR, and 4K Experion PKS / PI Vision layout"
      ),
    },
    {
      id: "export",
      num: 4,
      label: tr(lang, "Exportar PI Vision", "Export PI Vision"),
      activeClass: "hmi-btn-emerald",
      tip: tr(
        lang,
        "Etapa 4: exportar fundos de tela AVEVA PI Vision em SVG, PNG, JPG ou ZIP",
        "Step 4: export AVEVA PI Vision static backgrounds in SVG, PNG, JPG, or ZIP"
      ),
    },
  ];

  return (
    <header className="shrink-0">
      {/* Band 1 — Brand Top Header (exact HMI-Migration-Tool deep petrol header) */}
      <div
        style={{ backgroundColor: "var(--hmi-header-top)" }}
        className="flex flex-wrap items-center justify-between gap-4 px-5 py-2.5"
      >
        {/* Left: App Icon + Title + Subtitle */}
        <div className="flex items-center gap-3">
          <div className="flex h-9 w-9 shrink-0 items-center justify-center">
            <svg width="36" height="36" viewBox="0 0 512 512" aria-hidden="true">
              <defs>
                <linearGradient id="pid-tile" x1="0" y1="0" x2="1" y2="1">
                  <stop stopColor="#173F4D" />
                  <stop offset="1" stopColor="#091E2C" />
                </linearGradient>
                <linearGradient id="pid-screen" x1="0" y1="0" x2="0" y2="1">
                  <stop stopColor="#126875" />
                  <stop offset="1" stopColor="#0C4454" />
                </linearGradient>
                <linearGradient id="pid-rim" x1="0" y1="0" x2="1" y2="1">
                  <stop stopColor="#A8F0E2" />
                  <stop offset="1" stopColor="#4BB8B5" />
                </linearGradient>
              </defs>
              <rect x="24" y="24" width="464" height="464" rx="106" fill="url(#pid-tile)" />
              <rect
                x="30"
                y="30"
                width="452"
                height="452"
                rx="100"
                fill="none"
                stroke="#487380"
                strokeWidth="4"
              />
              <rect
                x="88"
                y="96"
                width="336"
                height="242"
                rx="32"
                fill="url(#pid-screen)"
                stroke="url(#pid-rim)"
                strokeWidth="16"
              />
              <path
                d="M132 250h65v-67h70v91h113"
                fill="none"
                stroke="#EBFBF7"
                strokeWidth="22"
                strokeLinecap="round"
                strokeLinejoin="round"
              />
              <circle cx="197" cy="183" r="15" fill="#EBFBF7" />
              <circle cx="267" cy="274" r="15" fill="#EBFBF7" />
              <circle cx="355" cy="151" r="14" fill="#F2C17A" />
              <path d="M238 344v45h36v-45" fill="#68C8C3" />
              <path d="M180 400h152" stroke="#A8DED9" strokeWidth="22" strokeLinecap="round" />
            </svg>
          </div>

          <div className="leading-tight">
            <div className="text-[17px] font-bold tracking-tight text-white">PID2HMI</div>
            <div className="text-[11.5px] font-medium text-[#A5CDD4]">
              {tr(
                lang,
                "Do P&ID ao display industrial AVEVA PI Vision",
                "From P&ID to AVEVA PI Vision industrial display"
              )}
            </div>
          </div>
        </div>

        {/* Right: Project Name Input + Session Controls + LOCAL + RUST / v0.12.0 */}
        <div className="flex flex-wrap items-center gap-3">
          <input
            type="text"
            value={snapshot.project.name}
            onChange={(e) => onRenameProject(e.target.value)}
            placeholder={tr(lang, "Nome da tela / projeto…", "Display / project name…")}
            aria-label={tr(lang, "Nome do projeto", "Project name")}
            className="w-44 rounded-md border border-[#2b4a59] bg-[#0a1d26]/80 px-2.5 py-1 text-xs font-medium text-[#E8F1F6] placeholder-[#7FA2B0] outline-none transition focus:border-[#38D9C8] focus:ring-1 focus:ring-[#38D9C8]/40"
          />

          {hasWorkspace && (
            <div className="flex items-center gap-1.5">
              {snapshot.has_unsaved_changes && (
                <span
                  title={tr(
                    lang,
                    "Há alterações pendentes de exportação/confirmação de salvamento",
                    "There are unsaved/unexported session changes"
                  )}
                  className="inline-flex items-center gap-1 rounded-full border border-amber-400/40 bg-amber-500/15 px-2 py-0.5 text-[10.5px] font-semibold text-amber-200"
                >
                  <span className="h-1.5 w-1.5 rounded-full bg-amber-300" />
                  {tr(lang, "Não salvo", "Unsaved")}
                </span>
              )}
              <button
                type="button"
                disabled={busy}
                onClick={onSaveSession}
                title={tr(
                  lang,
                  "Salvar sessão de trabalho em disco (restaurada automaticamente ao reabrir)",
                  "Save working session to disk (automatically restored on next launch)"
                )}
                className="inline-flex h-7 items-center gap-1 rounded-md border border-[#2b4a59] bg-[#0f2c38] px-2 text-[11px] font-semibold text-[#C9ECEE] transition hover:border-[#38D9C8] hover:text-white disabled:opacity-50"
              >
                <Save className="h-3 w-3" />
                <span>{tr(lang, "Salvar", "Save")}</span>
              </button>
              <button
                type="button"
                disabled={busy}
                onClick={onClearSession}
                title={tr(lang, "Limpar e iniciar nova sessão", "Clear and start a new session")}
                className="inline-flex h-7 items-center gap-1 rounded-md border border-[#2b4a59] bg-[#0f2c38] px-2 text-[11px] font-semibold text-[#A5C3D2] transition hover:border-rose-400/60 hover:text-rose-200 disabled:opacity-50"
              >
                <RotateCcw className="h-3 w-3" />
                <span>{tr(lang, "Nova", "New")}</span>
              </button>
            </div>
          )}

          <div className="flex items-center gap-3 text-xs">
            <span className="inline-flex items-center gap-1.5 font-semibold text-[#5AE8B9]">
              <span className="h-2 w-2 rounded-full bg-[#5AE8B9]" />
              LOCAL
            </span>
            <span className="font-mono-tech text-[#A5C3D2]">RUST / v0.12.0</span>
          </div>
        </div>
      </div>

      {/* Signature 3-segment tricolor accent hairline */}
      <div className="hmi-tricolor-bar" />

      {/* Band 2 — Workflow Step Pills + Auxiliary Tools + Language / Theme / Help / About */}
      <div
        style={{
          backgroundColor: "var(--hmi-panel)",
          borderBottom: "1px solid var(--hmi-border)",
        }}
        className="flex flex-wrap items-center justify-between gap-2 px-3.5 py-2"
      >
        {/* Left: 4 Numbered Workflow Pills + Data/Quality Tabs */}
        <div className="flex flex-wrap items-center gap-1.5">
          {steps.map((s) => {
            const isActive = active === s.id;
            return (
              <button
                key={s.id}
                type="button"
                title={s.tip}
                onClick={() => onSelect(s.id)}
                className={`hmi-btn h-[34px] px-3 text-[12.5px] ${isActive ? s.activeClass : ""}`}
              >
                <span className="font-mono-tech font-bold opacity-90">{s.num}</span>
                <span>{s.label}</span>
              </button>
            );
          })}

          <span
            style={{ backgroundColor: "var(--hmi-border)" }}
            className="mx-1 hidden h-5 w-px sm:inline-block"
          />

          <button
            type="button"
            title={tr(
              lang,
              "Gerenciar Base de Tags Excel (.xlsx) e enriquecer projetos",
              "Manage Excel Tag Database (.xlsx) and enrich projects"
            )}
            onClick={() => onSelect("tags")}
            className={`hmi-btn h-[34px] px-2.5 text-[12px] ${
              active === "tags" ? "hmi-btn-teal" : ""
            }`}
          >
            <Database className="h-3.5 w-3.5" />
            <span>{tr(lang, "Base Excel", "Excel DB")}</span>
            {tag_db_count > 0 && (
              <span
                className={`font-mono-tech rounded-full px-1.5 py-0.5 text-[10px] font-bold ${
                  active === "tags"
                    ? "bg-white/20 text-white"
                    : "bg-[var(--hmi-subtle)] text-[var(--hmi-teal)]"
                }`}
              >
                {tag_db_count}
              </span>
            )}
          </button>

          <button
            type="button"
            title={tr(
              lang,
              "Auditoria de qualidade, símbolos ISA-101, catálogo de unidades e log",
              "Quality audit, ISA-101 symbols, unit catalog, and session log"
            )}
            onClick={() => onSelect("tools")}
            className={`hmi-btn h-[34px] px-2.5 text-[12px] ${
              active === "tools" ? "hmi-btn-indigo" : ""
            }`}
          >
            <Layers className="h-3.5 w-3.5" />
            <span>{tr(lang, "Qualidade", "Quality")}</span>
            {conflicts > 0 && (
              <span
                className={`font-mono-tech rounded-full px-1.5 py-0.5 text-[10px] font-bold ${
                  active === "tools"
                    ? "bg-white/20 text-white"
                    : "bg-[var(--hmi-warning-soft)] text-[var(--hmi-warning)]"
                }`}
              >
                {conflicts}
              </span>
            )}
          </button>
        </div>

        {/* Right: Exact HMI-Migration-Tool Controls (pt-BR/en-US · Claro | Escuro · Ajuda · Sobre) */}
        <div className="flex flex-wrap items-center gap-1.5">
          <select
            aria-label={tr(lang, "Idioma da interface", "Interface language")}
            value={lang}
            onChange={(e) => onSetLang(e.target.value as Lang)}
            className="hmi-btn h-[34px] px-2.5 pr-6 text-[12.5px]"
          >
            <option value="pt">pt-BR</option>
            <option value="en">en-US</option>
          </select>

          <button
            type="button"
            onClick={() => onSetDark(false)}
            className={`hmi-btn h-[34px] px-3 text-[12.5px] ${!dark ? "hmi-btn-teal" : ""}`}
          >
            {tr(lang, "Claro", "Light")}
          </button>
          <button
            type="button"
            onClick={() => onSetDark(true)}
            className={`hmi-btn h-[34px] px-3 text-[12.5px] ${dark ? "hmi-btn-indigo" : ""}`}
          >
            {tr(lang, "Escuro", "Dark")}
          </button>

          <button
            type="button"
            onClick={onOpenHelp}
            title={tr(lang, "Guia passo a passo e atalhos (F1)", "Step-by-step guide & shortcuts (F1)")}
            className={`hmi-btn h-[34px] px-3 text-[12.5px] ${showHelp ? "hmi-btn-emerald" : ""}`}
          >
            {tr(lang, "Ajuda", "Help")}
          </button>

          <button
            type="button"
            onClick={onOpenAbout}
            title={tr(lang, "Versão, arquitetura e créditos", "Version, architecture & credits")}
            className={`hmi-btn h-[34px] px-3 text-[12.5px] ${showAbout ? "hmi-btn-indigo" : ""}`}
          >
            {tr(lang, "Sobre", "About")}
          </button>
        </div>
      </div>
    </header>
  );
}
