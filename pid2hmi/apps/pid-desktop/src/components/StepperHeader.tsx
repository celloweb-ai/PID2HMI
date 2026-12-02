import { ChevronRight, Globe, Moon, Sun, Undo2 } from "lucide-react";
import type { ActiveNav, AppSnapshot } from "../types";
import { tr, type Lang } from "../i18n";

interface StepperHeaderProps {
  active: ActiveNav;
  onSelect: (nav: ActiveNav) => void;
  snapshot: AppSnapshot;
  onRenameProject: (name: string) => void;
  onUndo: () => void;
  lang: Lang;
  onToggleLang: () => void;
  dark: boolean;
  onToggleTheme: () => void;
  busy: boolean;
}

export function StepperHeader({
  active,
  onSelect,
  snapshot,
  onRenameProject,
  onUndo,
  lang,
  onToggleLang,
  dark,
  onToggleTheme,
  busy,
}: StepperHeaderProps) {
  const workflow: Array<{ id: ActiveNav; num: number; label: string }> = [
    { id: "import", num: 1, label: tr(lang, "Importar", "Import") },
    { id: "review", num: 2, label: tr(lang, "Revisar", "Review") },
    { id: "preview", num: 3, label: tr(lang, "Prévia HMI", "HMI Preview") },
    { id: "export", num: 4, label: tr(lang, "Exportar", "Export") },
  ];

  return (
    <header className="flex h-14 shrink-0 items-center justify-between gap-4 border-b border-slate-200 bg-white px-5 dark:border-slate-800/80 dark:bg-[#0f1623]">
      {/* Workflow Stepper */}
      <div className="flex items-center gap-1.5 overflow-x-auto">
        {workflow.map((step, idx) => {
          const isCurrent = active === step.id;
          return (
            <div key={step.id} className="flex items-center gap-1.5">
              <button
                type="button"
                onClick={() => onSelect(step.id)}
                className={`flex items-center gap-1.5 rounded-md px-2.5 py-1 text-xs font-medium transition-colors ${
                  isCurrent
                    ? "bg-sky-500/12 text-sky-700 dark:bg-sky-500/18 dark:text-sky-300"
                    : "text-slate-500 hover:bg-slate-100 hover:text-slate-800 dark:text-slate-400 dark:hover:bg-slate-800/70 dark:hover:text-slate-200"
                }`}
              >
                <span
                  className={`flex h-4 w-4 items-center justify-center rounded-full text-[10px] font-bold ${
                    isCurrent
                      ? "bg-sky-500 text-white"
                      : "bg-slate-200 text-slate-600 dark:bg-slate-800 dark:text-slate-400"
                  }`}
                >
                  {step.num}
                </span>
                <span>{step.label}</span>
              </button>
              {idx < workflow.length - 1 && (
                <ChevronRight className="h-3.5 w-3.5 text-slate-300 dark:text-slate-700" />
              )}
            </div>
          );
        })}
      </div>

      {/* Right Controls: Undo + Busy + Project Name + Lang + Theme */}
      <div className="flex items-center gap-2">
        {snapshot.can_undo && (
          <button
            type="button"
            disabled={busy}
            onClick={onUndo}
            title={tr(lang, "Desfazer última importação", "Undo last import")}
            className="inline-flex items-center gap-1 rounded-md border border-slate-200 px-2.5 py-1 text-xs font-medium text-slate-600 transition hover:bg-slate-100 disabled:opacity-40 dark:border-slate-700/80 dark:text-slate-300 dark:hover:bg-slate-800"
          >
            <Undo2 className="h-3.5 w-3.5" />
            <span>{tr(lang, "Desfazer", "Undo")}</span>
          </button>
        )}

        {busy && (
          <div className="flex items-center gap-1.5 rounded-full bg-sky-500/12 px-2.5 py-1 text-[11px] font-medium text-sky-600 dark:text-sky-300">
            <span className="h-2 w-2 animate-pulse rounded-full bg-sky-500" />
            {tr(lang, "Processando…", "Working…")}
          </div>
        )}

        <input
          type="text"
          value={snapshot.project.name}
          onChange={(e) => onRenameProject(e.target.value)}
          placeholder={tr(lang, "Projeto sem nome", "Untitled project")}
          aria-label={tr(lang, "Nome do projeto", "Project name")}
          className="w-44 rounded-md border border-slate-200 bg-slate-50 px-2.5 py-1 text-xs font-medium text-slate-800 outline-none transition focus:border-sky-500 focus:bg-white dark:border-slate-700/80 dark:bg-slate-900/70 dark:text-slate-200 dark:focus:border-sky-500"
        />

        <button
          type="button"
          onClick={onToggleLang}
          title={tr(lang, "Alternar idioma (PT-BR / EN)", "Switch language (EN / PT-BR)")}
          className="flex items-center gap-1 rounded-md border border-slate-200 px-2 py-1 text-xs font-medium text-slate-600 transition hover:bg-slate-100 dark:border-slate-700/80 dark:text-slate-300 dark:hover:bg-slate-800"
        >
          <Globe className="h-3.5 w-3.5" />
          <span>{lang === "pt" ? "PT" : "EN"}</span>
        </button>

        <button
          type="button"
          onClick={onToggleTheme}
          title={tr(lang, "Alternar tema claro/escuro", "Toggle light/dark theme")}
          className="flex h-7 w-7 items-center justify-center rounded-md border border-slate-200 text-slate-600 transition hover:bg-slate-100 dark:border-slate-700/80 dark:text-slate-300 dark:hover:bg-slate-800"
        >
          {dark ? <Sun className="h-3.5 w-3.5" /> : <Moon className="h-3.5 w-3.5" />}
        </button>
      </div>
    </header>
  );
}
