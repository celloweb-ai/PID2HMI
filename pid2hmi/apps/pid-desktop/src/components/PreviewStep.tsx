import { useState, type MouseEvent, type WheelEvent } from "react";
import {
  ArrowRight,
  Check,
  Edit3,
  Eye,
  Maximize2,
  X,
  ZoomIn,
  ZoomOut,
} from "lucide-react";
import type { ActiveNav, AppSnapshot, UpdateInstrumentInput } from "../types";
import { decisionLabel, tr, type Lang } from "../i18n";

interface PreviewStepProps {
  snapshot: AppSnapshot;
  selectedIndex: number | null;
  onSelectIndex: (idx: number | null) => void;
  onUpdateInstrument: (input: UpdateInstrumentInput) => Promise<void>;
  onNavigate: (nav: ActiveNav) => void;
  dark: boolean;
  lang: Lang;
}

export function PreviewStep({
  snapshot,
  selectedIndex,
  onSelectIndex,
  onUpdateInstrument,
  onNavigate,
  dark,
  lang,
}: PreviewStepProps) {
  const { preview } = snapshot;
  const [zoom, setZoom] = useState(1);
  const [pan, setPan] = useState({ x: 0, y: 0 });
  const [dragging, setDragging] = useState(false);
  const [dragOrigin, setDragOrigin] = useState({ x: 0, y: 0 });
  const [hiddenLayers, setHiddenLayers] = useState<Record<string, boolean>>({});

  const visibleItems = preview.items.filter((item) => !hiddenLayers[item.layer]);
  const selected =
    selectedIndex !== null
      ? snapshot.project.instruments[selectedIndex] ?? null
      : null;

  const toggleLayer = (layer: string) => {
    setHiddenLayers((prev) => ({ ...prev, [layer]: !prev[layer] }));
  };

  const handleWheel = (e: WheelEvent<HTMLDivElement>) => {
    e.preventDefault();
    const factor = e.deltaY < 0 ? 1.15 : 1 / 1.15;
    setZoom((z) => Math.min(5, Math.max(0.35, Number((z * factor).toFixed(3)))));
  };

  const handleMouseDown = (e: MouseEvent<HTMLDivElement>) => {
    if ((e.target as HTMLElement).closest("[data-bubble]")) return;
    setDragging(true);
    setDragOrigin({ x: e.clientX - pan.x, y: e.clientY - pan.y });
  };

  const handleMouseMove = (e: MouseEvent<HTMLDivElement>) => {
    if (!dragging) return;
    setPan({ x: e.clientX - dragOrigin.x, y: e.clientY - dragOrigin.y });
  };

  const handleMouseUp = () => setDragging(false);

  if (preview.items.length === 0) {
    return (
      <div className="flex h-full flex-col items-center justify-center p-8 text-center">
        <div className="flex h-14 w-14 items-center justify-center rounded-2xl bg-slate-200/70 text-slate-500 dark:bg-slate-800 dark:text-slate-400">
          <Eye className="h-6 w-6" />
        </div>
        <h2 className="mt-4 text-base font-semibold text-slate-900 dark:text-slate-100">
          {tr(lang, "Prévia HMI vazia", "HMI Preview is empty")}
        </h2>
        <p className="mt-1 max-w-md text-xs text-slate-500 dark:text-slate-400">
          {tr(
            lang,
            "Importe um diagrama P&ID ou gere uma tela a partir da Base de Tags para visualizar os instrumentos em layout ISA-101.",
            "Import a P&ID diagram or generate a screen from the Tag Database to preview instruments in an ISA-101 layout."
          )}
        </p>
        <button
          type="button"
          onClick={() => onNavigate("import")}
          className="mt-5 inline-flex items-center gap-1.5 rounded-lg bg-sky-600 px-4 py-2 text-xs font-semibold text-white transition hover:bg-sky-500"
        >
          {tr(lang, "Importar P&ID", "Import P&ID")}
          <ArrowRight className="h-3.5 w-3.5" />
        </button>
      </div>
    );
  }

  return (
    <div className="flex h-full flex-col overflow-hidden">
      {/* Toolbar */}
      <div className="flex flex-wrap items-center justify-between gap-3 border-b border-slate-200 bg-white px-5 py-2.5 dark:border-slate-800/80 dark:bg-[#0f1623]">
        <div className="flex flex-wrap items-center gap-2">
          <div className="inline-flex items-center rounded-lg border border-slate-200 bg-slate-50 p-0.5 dark:border-slate-700 dark:bg-slate-900">
            <button
              type="button"
              onClick={() => setZoom((z) => Math.max(0.35, Number((z / 1.25).toFixed(2))))}
              className="rounded p-1.5 text-slate-600 hover:bg-white dark:text-slate-300 dark:hover:bg-slate-800"
              title="Zoom -"
            >
              <ZoomOut className="h-3.5 w-3.5" />
            </button>
            <span className="font-mono-tech min-w-[3.2rem] text-center text-[11px] font-semibold text-slate-700 dark:text-slate-200">
              {Math.round(zoom * 100)}%
            </span>
            <button
              type="button"
              onClick={() => setZoom((z) => Math.min(5, Number((z * 1.25).toFixed(2))))}
              className="rounded p-1.5 text-slate-600 hover:bg-white dark:text-slate-300 dark:hover:bg-slate-800"
              title="Zoom +"
            >
              <ZoomIn className="h-3.5 w-3.5" />
            </button>
            <button
              type="button"
              onClick={() => {
                setZoom(1);
                setPan({ x: 0, y: 0 });
              }}
              className="rounded p-1.5 text-slate-600 hover:bg-white dark:text-slate-300 dark:hover:bg-slate-800"
              title={tr(lang, "Ajustar à tela", "Reset view")}
            >
              <Maximize2 className="h-3.5 w-3.5" />
            </button>
          </div>

          <div className="flex flex-wrap items-center gap-1.5">
            {preview.layers.map((layer) => {
              const hidden = Boolean(hiddenLayers[layer]);
              return (
                <button
                  key={layer}
                  type="button"
                  onClick={() => toggleLayer(layer)}
                  className={`rounded-md border px-2 py-1 text-[11px] font-medium transition ${
                    hidden
                      ? "border-slate-200 bg-transparent text-slate-400 line-through dark:border-slate-800"
                      : "border-slate-300 bg-slate-100 text-slate-700 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-200"
                  }`}
                >
                  {layer}
                </button>
              );
            })}
          </div>
        </div>

        <button
          type="button"
          onClick={() => onNavigate("export")}
          className="inline-flex items-center gap-1.5 rounded-lg bg-emerald-600 px-3.5 py-1.5 text-xs font-semibold text-white transition hover:bg-emerald-500"
        >
          {tr(lang, "Avançar para Exportação", "Continue to Export")}
          <ArrowRight className="h-3.5 w-3.5" />
        </button>
      </div>

      {/* Interactive SVG Canvas */}
      <div
        onWheel={handleWheel}
        onMouseDown={handleMouseDown}
        onMouseMove={handleMouseMove}
        onMouseUp={handleMouseUp}
        onMouseLeave={handleMouseUp}
        className={`relative flex-1 overflow-hidden select-none ${
          dragging ? "cursor-grabbing" : "cursor-grab"
        } ${dark ? "bg-[#0d131d]" : "bg-[#e9edf2]"}`}
      >
        <svg
          width="100%"
          height="100%"
          viewBox={`0 0 ${preview.width} ${preview.height}`}
          className="h-full w-full"
        >
          <g transform={`translate(${pan.x}, ${pan.y}) scale(${zoom})`}>
            {/* Subtle ISA-101 Canvas Frame */}
            <rect
              x="16"
              y="16"
              width={preview.width - 32}
              height={preview.height - 32}
              rx="12"
              fill={dark ? "#131b29" : "#f6f8fa"}
              stroke={dark ? "#263245" : "#cbd5e1"}
              strokeWidth="1.5"
            />

            {visibleItems.map((item) => {
              const isSelected = item.index === selectedIndex;
              const strokeColor =
                item.decision === "accepted"
                  ? "#10b981"
                  : item.decision === "rejected"
                    ? "#ef4444"
                    : "#f59e0b";
              const displayLabel = item.function || item.tag;
              const [topPart, ...rest] = displayLabel.split("-");
              const bottomPart = rest.join("-");

              return (
                <g
                  key={`${item.tag}-${item.index}`}
                  data-bubble="true"
                  transform={`translate(${item.x}, ${item.y})`}
                  onClick={(e) => {
                    e.stopPropagation();
                    onSelectIndex(item.index);
                  }}
                  className="cursor-pointer"
                >
                  {isSelected && (
                    <circle
                      r="34"
                      fill="none"
                      stroke="#38bdf8"
                      strokeWidth="2.5"
                      strokeDasharray="4 3"
                    />
                  )}
                  <circle
                    r="26"
                    fill={dark ? "#1b2638" : "#ffffff"}
                    stroke={strokeColor}
                    strokeWidth={isSelected ? "2.8" : "2"}
                  />
                  <line
                    x1="-25"
                    y1="0"
                    x2="25"
                    y2="0"
                    stroke={dark ? "#334155" : "#cbd5e1"}
                    strokeWidth="1"
                  />
                  <text
                    y="-5"
                    textAnchor="middle"
                    fontSize="10"
                    fontWeight="700"
                    fontFamily="ui-monospace, monospace"
                    fill={dark ? "#f1f5f9" : "#0f172a"}
                  >
                    {topPart.slice(0, 7)}
                  </text>
                  <text
                    y="12"
                    textAnchor="middle"
                    fontSize="8.5"
                    fontFamily="ui-monospace, monospace"
                    fill={dark ? "#94a3b8" : "#475569"}
                  >
                    {bottomPart.slice(0, 9)}
                  </text>
                  {item.unit && (
                    <g transform="translate(0, 35)">
                      <rect
                        x="-24"
                        y="-8"
                        width="48"
                        height="15"
                        rx="4"
                        fill={dark ? "#0f172a" : "#e2e8f0"}
                        stroke={dark ? "#334155" : "#cbd5e1"}
                        strokeWidth="0.8"
                      />
                      <text
                        y="3"
                        textAnchor="middle"
                        fontSize="8.5"
                        fontFamily="ui-monospace, monospace"
                        fill={dark ? "#38bdf8" : "#0369a1"}
                      >
                        {item.unit.slice(0, 8)}
                      </text>
                    </g>
                  )}
                  {item.alarms_summary && (
                    <circle cx="20" cy="-20" r="4.5" fill="#f59e0b" />
                  )}
                </g>
              );
            })}
          </g>
        </svg>

        {/* Legend Pill */}
        <div className="pointer-events-none absolute left-4 top-4 flex items-center gap-3 rounded-lg border border-slate-300/60 bg-white/90 px-3 py-1.5 text-[11px] text-slate-600 shadow-xs backdrop-blur dark:border-slate-700/80 dark:bg-slate-900/90 dark:text-slate-300">
          <span className="flex items-center gap-1.5">
            <span className="h-2.5 w-2.5 rounded-full bg-emerald-500" />
            {tr(lang, "Aceito", "Accepted")}
          </span>
          <span className="flex items-center gap-1.5">
            <span className="h-2.5 w-2.5 rounded-full bg-amber-500" />
            {tr(lang, "Pendente", "Pending")}
          </span>
          <span className="flex items-center gap-1.5">
            <span className="h-2.5 w-2.5 rounded-full bg-red-500" />
            {tr(lang, "Rejeitado", "Rejected")}
          </span>
        </div>

        {/* Floating Selection Inspector */}
        {selected && selectedIndex !== null && (
          <div className="absolute bottom-4 left-4 right-4 flex flex-wrap items-center justify-between gap-3 rounded-xl border border-slate-200 bg-white/95 px-4 py-3 shadow-lg backdrop-blur dark:border-slate-700/80 dark:bg-[#111927]/95">
            <div className="flex flex-wrap items-center gap-3 text-xs">
              <span className="font-mono-tech text-sm font-bold text-slate-900 dark:text-slate-50">
                {selected.tag}
              </span>
              {selected.function && (
                <span className="font-mono-tech rounded bg-sky-500/12 px-2 py-0.5 text-sky-700 dark:text-sky-300">
                  → {selected.function}
                </span>
              )}
              {selected.unit && (
                <span className="font-mono-tech rounded bg-emerald-500/12 px-2 py-0.5 text-emerald-700 dark:text-emerald-300">
                  {selected.unit}
                </span>
              )}
              <span className="text-slate-500 dark:text-slate-400">
                {decisionLabel(lang, selected.decision)}
              </span>
              {selected.description && (
                <span className="text-slate-600 dark:text-slate-300">
                  · {selected.description}
                </span>
              )}
            </div>

            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={() =>
                  void onUpdateInstrument({
                    index: selectedIndex,
                    function: selected.function,
                    unit: selected.unit,
                    description: selected.description ?? "",
                    decision: "accepted",
                  })
                }
                className="inline-flex items-center gap-1 rounded-lg bg-emerald-600 px-2.5 py-1.5 text-xs font-semibold text-white hover:bg-emerald-500"
              >
                <Check className="h-3.5 w-3.5" />
                {tr(lang, "Aceitar", "Accept")}
              </button>
              <button
                type="button"
                onClick={() =>
                  void onUpdateInstrument({
                    index: selectedIndex,
                    function: selected.function,
                    unit: selected.unit,
                    description: selected.description ?? "",
                    decision: "rejected",
                  })
                }
                className="inline-flex items-center gap-1 rounded-lg border border-red-500/40 bg-red-500/10 px-2.5 py-1.5 text-xs font-semibold text-red-700 hover:bg-red-500/20 dark:text-red-300"
              >
                <X className="h-3.5 w-3.5" />
                {tr(lang, "Rejeitar", "Reject")}
              </button>
              <button
                type="button"
                onClick={() => onNavigate("review")}
                className="inline-flex items-center gap-1 rounded-lg border border-slate-200 px-2.5 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-100 dark:border-slate-700 dark:text-slate-200 dark:hover:bg-slate-800"
              >
                <Edit3 className="h-3.5 w-3.5" />
                {tr(lang, "Editar", "Edit")}
              </button>
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
