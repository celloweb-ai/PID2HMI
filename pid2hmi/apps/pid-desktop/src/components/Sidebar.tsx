import {
  CheckCircle2,
  Database,
  Download,
  Eye,
  FileUp,
  Layers,
  ListChecks,
  ShieldAlert,
} from "lucide-react";
import type { ActiveNav, AppSnapshot } from "../types";
import { tr, type Lang } from "../i18n";

interface SidebarProps {
  active: ActiveNav;
  onSelect: (nav: ActiveNav) => void;
  snapshot: AppSnapshot;
  lang: Lang;
}

export function Sidebar({ active, onSelect, snapshot, lang }: SidebarProps) {
  const { quality, tag_db_count } = snapshot;
  const hasProject = quality.total > 0;
  const conflicts = quality.unit_conflicts.length;

  const steps: Array<{
    id: ActiveNav;
    num: string;
    label: string;
    icon: typeof FileUp;
    badge?: string;
    badgeTone?: "neutral" | "amber" | "emerald";
    done?: boolean;
  }> = [
    {
      id: "import",
      num: "1",
      label: tr(lang, "Importar P&ID", "Import P&ID"),
      icon: FileUp,
      done: hasProject,
    },
    {
      id: "review",
      num: "2",
      label: tr(lang, "Revisar Tags", "Review Tags"),
      icon: ListChecks,
      badge:
        quality.pending > 0
          ? String(quality.pending)
          : hasProject
            ? String(quality.accepted)
            : undefined,
      badgeTone: quality.pending > 0 ? "amber" : "emerald",
      done: hasProject && quality.pending === 0 && quality.accepted > 0,
    },
    {
      id: "preview",
      num: "3",
      label: tr(lang, "Prévia HMI", "HMI Preview"),
      icon: Eye,
      badge: hasProject ? String(quality.total) : undefined,
      badgeTone: "neutral",
    },
    {
      id: "export",
      num: "4",
      label: tr(lang, "Exportar", "Export"),
      icon: Download,
      badge: quality.accepted > 0 ? String(quality.accepted) : undefined,
      badgeTone: "emerald",
    },
  ];

  return (
    <aside className="flex h-full w-60 shrink-0 flex-col border-r border-slate-200 bg-white dark:border-slate-800/80 dark:bg-[#0f1623]">
      {/* Brand Header */}
      <div className="flex items-center gap-3 border-b border-slate-200 px-5 py-4 dark:border-slate-800/80">
        <div className="flex h-9 w-9 items-center justify-center rounded-lg bg-slate-900 text-sky-400 ring-1 ring-slate-700/80 dark:bg-slate-950">
          <svg width="22" height="22" viewBox="0 0 24 24" fill="none">
            <circle cx="12" cy="12" r="8" stroke="currentColor" strokeWidth="2.1" />
            <line x1="4.5" y1="12" x2="19.5" y2="12" stroke="currentColor" strokeWidth="1.8" />
          </svg>
        </div>
        <div className="min-w-0">
          <div className="text-sm font-semibold tracking-tight text-slate-900 dark:text-slate-100">
            PID2HMI
          </div>
          <div className="text-[11px] font-medium text-slate-500 dark:text-slate-400">
            ISA-5.1 · ISA-101
          </div>
        </div>
      </div>

      {/* Navigation Sections */}
      <nav className="flex-1 overflow-y-auto px-3 py-4 space-y-6">
        <div>
          <div className="px-2.5 pb-2 text-[10px] font-semibold uppercase tracking-wider text-slate-400 dark:text-slate-500">
            {tr(lang, "Fluxo de Trabalho", "Workflow")}
          </div>
          <div className="space-y-1">
            {steps.map((s) => {
              const Icon = s.icon;
              const isActive = active === s.id;
              return (
                <button
                  key={s.id}
                  type="button"
                  onClick={() => onSelect(s.id)}
                  className={`group flex w-full items-center gap-2.5 rounded-lg px-2.5 py-2 text-left text-[13px] font-medium transition-colors ${
                    isActive
                      ? "bg-sky-500/12 text-sky-700 dark:bg-sky-500/15 dark:text-sky-300"
                      : "text-slate-600 hover:bg-slate-100 hover:text-slate-900 dark:text-slate-300 dark:hover:bg-slate-800/60 dark:hover:text-slate-100"
                  }`}
                >
                  <span
                    className={`flex h-5 w-5 shrink-0 items-center justify-center rounded-md text-[11px] font-semibold ${
                      s.done
                        ? "bg-emerald-500/15 text-emerald-600 dark:text-emerald-400"
                        : isActive
                          ? "bg-sky-500 text-white"
                          : "bg-slate-100 text-slate-500 dark:bg-slate-800 dark:text-slate-400"
                    }`}
                  >
                    {s.done ? <CheckCircle2 className="h-3.5 w-3.5" /> : s.num}
                  </span>
                  <Icon className="h-4 w-4 shrink-0 opacity-80" />
                  <span className="flex-1 truncate">{s.label}</span>
                  {s.badge && (
                    <span
                      className={`font-mono-tech rounded-full px-1.5 py-0.5 text-[10px] font-semibold ${
                        s.badgeTone === "amber"
                          ? "bg-amber-500/15 text-amber-700 dark:text-amber-300"
                          : s.badgeTone === "emerald"
                            ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300"
                            : "bg-slate-200/80 text-slate-600 dark:bg-slate-800 dark:text-slate-300"
                      }`}
                    >
                      {s.badge}
                    </span>
                  )}
                </button>
              );
            })}
          </div>
        </div>

        <div>
          <div className="px-2.5 pb-2 text-[10px] font-semibold uppercase tracking-wider text-slate-400 dark:text-slate-500">
            {tr(lang, "Dados & Engenharia", "Data & Engineering")}
          </div>
          <div className="space-y-1">
            <button
              type="button"
              onClick={() => onSelect("tags")}
              className={`flex w-full items-center gap-2.5 rounded-lg px-2.5 py-2 text-left text-[13px] font-medium transition-colors ${
                active === "tags"
                  ? "bg-sky-500/12 text-sky-700 dark:bg-sky-500/15 dark:text-sky-300"
                  : "text-slate-600 hover:bg-slate-100 hover:text-slate-900 dark:text-slate-300 dark:hover:bg-slate-800/60 dark:hover:text-slate-100"
              }`}
            >
              <Database className="h-4 w-4 shrink-0 opacity-80" />
              <span className="flex-1 truncate">
                {tr(lang, "Base de Tags (Excel)", "Tag Database (Excel)")}
              </span>
              <span className="font-mono-tech rounded-full bg-slate-200/80 px-1.5 py-0.5 text-[10px] font-semibold text-slate-600 dark:bg-slate-800 dark:text-slate-300">
                {tag_db_count}
              </span>
            </button>

            <button
              type="button"
              onClick={() => onSelect("tools")}
              className={`flex w-full items-center gap-2.5 rounded-lg px-2.5 py-2 text-left text-[13px] font-medium transition-colors ${
                active === "tools"
                  ? "bg-sky-500/12 text-sky-700 dark:bg-sky-500/15 dark:text-sky-300"
                  : "text-slate-600 hover:bg-slate-100 hover:text-slate-900 dark:text-slate-300 dark:hover:bg-slate-800/60 dark:hover:text-slate-100"
              }`}
            >
              <Layers className="h-4 w-4 shrink-0 opacity-80" />
              <span className="flex-1 truncate">
                {tr(lang, "Catálogos & Qualidade", "Catalogs & Quality")}
              </span>
              {conflicts > 0 && (
                <span className="font-mono-tech rounded-full bg-amber-500/15 px-1.5 py-0.5 text-[10px] font-semibold text-amber-700 dark:text-amber-300">
                  {conflicts}
                </span>
              )}
            </button>
          </div>
        </div>
      </nav>

      {/* Safety Footer */}
      <div className="border-t border-slate-200 p-3 dark:border-slate-800/80">
        <div className="flex items-start gap-2 rounded-lg bg-slate-50 px-2.5 py-2 text-[11px] leading-snug text-slate-500 dark:bg-slate-900/70 dark:text-slate-400">
          <ShieldAlert className="mt-0.5 h-3.5 w-3.5 shrink-0 text-amber-500" />
          <span>
            {tr(
              lang,
              "Revisão de engenharia. Não é sistema de controle ao vivo.",
              "Engineering review tool. Not a live control system."
            )}
          </span>
        </div>
      </div>
    </aside>
  );
}
