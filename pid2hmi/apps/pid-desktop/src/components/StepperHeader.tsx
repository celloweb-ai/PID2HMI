import { Database, Layers, Moon, RotateCcw, Save, Sun } from "lucide-react";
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
      {/* Band 1 — Sculptural Neumorphic Brand Chassis */}
      <div
        style={{ backgroundColor: "var(--hmi-bg)" }}
        className="flex flex-wrap items-center justify-between gap-4 px-5 py-3"
      >
        {/* Left: Soft-3D Extruded Brand Emblem + Title */}
        <div className="flex items-center gap-3.5">
          <div className="neu-icon-orb h-11 w-11 shrink-0 p-1.5">
            <svg width="32" height="32" viewBox="0 0 512 512" aria-hidden="true">
              <defs>
                <linearGradient id="pid-tile" x1="0" y1="0" x2="1" y2="1">
                  <stop stopColor="#174957" />
                  <stop offset="1" stopColor="#09212E" />
                </linearGradient>
                <linearGradient id="pid-screen" x1="0" y1="0" x2="0" y2="1">
                  <stop stopColor="#157A88" />
                  <stop offset="1" stopColor="#0C4A5B" />
                </linearGradient>
                <linearGradient id="pid-rim" x1="0" y1="0" x2="1" y2="1">
                  <stop stopColor="#A8F0E2" />
                  <stop offset="1" stopColor="#4BB8B5" />
                </linearGradient>
              </defs>
              <rect x="24" y="24" width="464" height="464" rx="112" fill="url(#pid-tile)" />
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
            <div className="flex items-center gap-2">
              <span
                style={{ color: "var(--hmi-text)" }}
                className="text-[17px] font-extrabold tracking-tight"
              >
                PID2HMI
              </span>
              <span
                style={{ color: "var(--hmi-teal)" }}
                className="neu-badge font-mono-tech px-2 py-0.5 text-[10px] font-bold"
              >
                v0.14.0
              </span>
            </div>
            <div style={{ color: "var(--hmi-muted)" }} className="mt-0.5 text-[11.5px] font-medium">
              {tr(
                lang,
                "Do P&ID ao display industrial AVEVA PI Vision",
                "From P&ID to AVEVA PI Vision industrial display"
              )}
            </div>
          </div>
        </div>

        {/* Right: Carved Project Input Well + Tactile Session Controls + Luminous LOCAL Pill */}
        <div className="flex flex-wrap items-center gap-3">
          <input
            type="text"
            value={snapshot.project.name}
            onChange={(e) => onRenameProject(e.target.value)}
            placeholder={tr(lang, "Nome da tela / projeto…", "Display / project name…")}
            aria-label={tr(lang, "Nome do projeto", "Project name")}
            className="hmi-input h-8 w-48 px-3 text-xs font-medium"
          />

          {hasWorkspace && (
            <div className="flex items-center gap-2">
              {snapshot.has_unsaved_changes && (
                <span
                  style={{ color: "var(--hmi-warning)" }}
                  title={tr(
                    lang,
                    "Há alterações pendentes de exportação/confirmação de salvamento",
                    "There are unsaved/unexported session changes"
                  )}
                  className="neu-badge px-2.5 py-1 text-[10.5px] font-bold"
                >
                  <span
                    style={{ backgroundColor: "var(--hmi-warning)" }}
                    className="h-1.5 w-1.5 rounded-full"
                  />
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
                className="hmi-btn h-8 px-3 text-[11.5px]"
              >
                <Save className="h-3.5 w-3.5" style={{ color: "var(--hmi-teal)" }} />
                <span>{tr(lang, "Salvar", "Save")}</span>
              </button>
              <button
                type="button"
                disabled={busy}
                onClick={onClearSession}
                title={tr(lang, "Limpar e iniciar nova sessão", "Clear and start a new session")}
                className="hmi-btn hmi-btn-danger h-8 px-3 text-[11.5px]"
              >
                <RotateCcw className="h-3.5 w-3.5" />
                <span>{tr(lang, "Nova", "New")}</span>
              </button>
            </div>
          )}

          <div className="neu-badge px-3 py-1 text-[11px]">
            <span
              style={{
                backgroundColor: "var(--hmi-emerald)",
                boxShadow: "0 0 6px var(--hmi-emerald)",
              }}
              className="h-2 w-2 rounded-full"
            />
            <span style={{ color: "var(--hmi-emerald)" }} className="font-bold">
              LOCAL
            </span>
            <span style={{ color: "var(--hmi-muted)" }} className="font-mono-tech">
              · RUST
            </span>
          </div>
        </div>
      </div>

      {/* Subtle Tricolor Accent Groove */}
      <div className="hmi-tricolor-bar" />

      {/* Band 2 — Recessed Segmented Workflow Track + Auxiliary Tabs + Tactile Theme/Help Controls */}
      <div className="neu-bar flex flex-wrap items-center justify-between gap-3 px-4 py-2.5">
        {/* Left: Concave Workflow Rail + Excel DB / Quality Pills */}
        <div className="flex flex-wrap items-center gap-2.5">
          <div className="neu-pill-track flex-wrap">
            {steps.map((s) => {
              const isActive = active === s.id;
              return (
                <button
                  key={s.id}
                  type="button"
                  title={s.tip}
                  onClick={() => onSelect(s.id)}
                  className={
                    isActive
                      ? `hmi-btn ${s.activeClass} h-[34px] rounded-[11px] px-3.5 text-[12.5px]`
                      : "neu-pill-item h-[34px] px-3 text-[12.5px]"
                  }
                >
                  <span
                    className={`font-mono-tech flex h-5 w-5 items-center justify-center rounded-full text-[10.5px] font-bold ${
                      isActive ? "bg-white/22 text-white" : "neu-icon-orb-inset"
                    }`}
                  >
                    {s.num}
                  </span>
                  <span>{s.label}</span>
                </button>
              );
            })}
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              title={tr(
                lang,
                "Gerenciar Base de Tags Excel (.xlsx) e enriquecer projetos",
                "Manage Excel Tag Database (.xlsx) and enrich projects"
              )}
              onClick={() => onSelect("tags")}
              className={`hmi-btn h-[36px] px-3 text-[12px] ${
                active === "tags" ? "hmi-btn-teal" : ""
              }`}
            >
              <Database className="h-3.5 w-3.5" />
              <span>{tr(lang, "Base Excel", "Excel DB")}</span>
              {tag_db_count > 0 && (
                <span
                  className={`font-mono-tech rounded-full px-2 py-0.5 text-[10px] font-bold ${
                    active === "tags"
                      ? "bg-white/22 text-white"
                      : "neu-badge text-[var(--hmi-teal)]"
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
              className={`hmi-btn h-[36px] px-3 text-[12px] ${
                active === "tools" ? "hmi-btn-indigo" : ""
              }`}
            >
              <Layers className="h-3.5 w-3.5" />
              <span>{tr(lang, "Qualidade", "Quality")}</span>
              {conflicts > 0 && (
                <span
                  className={`font-mono-tech rounded-full px-2 py-0.5 text-[10px] font-bold ${
                    active === "tools"
                      ? "bg-white/22 text-white"
                      : "bg-[var(--hmi-warning-soft)] text-[var(--hmi-warning)]"
                  }`}
                >
                  {conflicts}
                </span>
              )}
            </button>
          </div>
        </div>

        {/* Right: Language Select + Concave Claro/Escuro Switch + Ajuda / Sobre */}
        <div className="flex flex-wrap items-center gap-2">
          <select
            aria-label={tr(lang, "Idioma da interface", "Interface language")}
            value={lang}
            onChange={(e) => onSetLang(e.target.value as Lang)}
            className="hmi-input h-[36px] cursor-pointer px-2.5 pr-6 text-[12px] font-semibold"
          >
            <option value="pt">pt-BR</option>
            <option value="en">en-US</option>
          </select>

          <div
            className="neu-pill-track"
            role="group"
            aria-label={tr(lang, "Tema da interface", "Interface theme")}
          >
            <button
              type="button"
              onClick={() => onSetDark(false)}
              className={`h-[28px] px-2.5 text-[12px] ${
                !dark ? "neu-pill-item neu-pill-item-active" : "neu-pill-item"
              }`}
              style={!dark ? { color: "var(--hmi-teal)" } : undefined}
            >
              <Sun className="h-3.5 w-3.5" />
              <span>{tr(lang, "Claro", "Light")}</span>
            </button>
            <button
              type="button"
              onClick={() => onSetDark(true)}
              className={`h-[28px] px-2.5 text-[12px] ${
                dark ? "neu-pill-item neu-pill-item-active" : "neu-pill-item"
              }`}
              style={dark ? { color: "var(--hmi-indigo)" } : undefined}
            >
              <Moon className="h-3.5 w-3.5" />
              <span>{tr(lang, "Escuro", "Dark")}</span>
            </button>
          </div>

          <button
            type="button"
            onClick={onOpenHelp}
            title={tr(lang, "Guia passo a passo e atalhos (F1)", "Step-by-step guide & shortcuts (F1)")}
            className={`hmi-btn h-[36px] px-3 text-[12px] ${showHelp ? "hmi-btn-emerald" : ""}`}
          >
            {tr(lang, "Ajuda", "Help")}
          </button>

          <button
            type="button"
            onClick={onOpenAbout}
            title={tr(lang, "Versão, arquitetura e créditos", "Version, architecture & credits")}
            className={`hmi-btn h-[36px] px-3 text-[12px] ${showAbout ? "hmi-btn-indigo" : ""}`}
          >
            {tr(lang, "Sobre", "About")}
          </button>
        </div>
      </div>
    </header>
  );
}
