import { ArrowLeft, ArrowRight, Loader2, Undo2 } from "lucide-react";
import type { ActiveNav, AppSnapshot } from "../types";
import { tr, type Lang } from "../i18n";

interface FooterBarProps {
  active: ActiveNav;
  onSelect: (nav: ActiveNav) => void;
  snapshot: AppSnapshot;
  busy: boolean;
  notice: { kind: "info" | "success" | "error"; text: string } | null;
  onUndo: () => void;
  lang: Lang;
}

const WORKFLOW_ORDER: ActiveNav[] = ["import", "review", "preview", "export"];

export function FooterBar({
  active,
  onSelect,
  snapshot,
  busy,
  notice,
  onUndo,
  lang,
}: FooterBarProps) {
  const { quality, tag_db_count, can_undo } = snapshot;
  const stepIdx = WORKFLOW_ORDER.indexOf(active);
  const canGoBack = stepIdx > 0;
  const canGoNext = stepIdx >= 0 && stepIdx < WORKFLOW_ORDER.length - 1;

  const defaultHint = tr(
    lang,
    "Arraste PDF, DXF, DWG, Excel (.xlsx) ou imagem P&ID para esta janela.",
    "Drag PDF, DXF, DWG, Excel (.xlsx), or a P&ID image onto this window."
  );

  return (
    <footer className="neu-footer shrink-0 px-5 py-2.5">
      {/* Recessed Neumorphic Activity Track when Rust worker is busy */}
      {busy && (
        <div className="neu-progress-track mb-2 h-1.5 w-full">
          <div className="neu-progress-fill h-full w-2/5 animate-pulse" />
        </div>
      )}

      <div className="flex flex-wrap items-center justify-between gap-3 text-xs">
        {/* Left: Recessed Telemetry Capsules + Tactile Undo */}
        <div className="flex items-center gap-2.5">
          <span
            style={{ color: "var(--hmi-teal)" }}
            title={tr(
              lang,
              "Quantidade de tags aceitos na revisão em relação ao total extraído do projeto",
              "Number of accepted tags in review out of total extracted project tags"
            )}
            className="neu-badge font-mono-tech px-3 py-1 font-bold"
          >
            {quality.accepted} {tr(lang, "aceitos", "accepted")} / {quality.total}{" "}
            {tr(lang, "tags", "tags")}
          </span>
          <span
            style={{ color: "var(--hmi-muted)" }}
            title={tr(
              lang,
              "Total de tags cadastrados atualmente na Base Excel persistida",
              "Total tags currently registered in the persisted Excel Tag Database"
            )}
            className="neu-badge font-mono-tech px-3 py-1 text-[11px] font-semibold"
          >
            {tr(lang, "Base Excel", "Excel DB")}: {tag_db_count}
          </span>
          {can_undo && (
            <button
              type="button"
              disabled={busy}
              onClick={onUndo}
              className="hmi-btn h-7 px-2.5 text-[11.5px]"
              title={tr(lang, "Desfazer última alteração do projeto", "Undo last project change")}
            >
              <Undo2 className="h-3 w-3" />
              <span>{tr(lang, "Desfazer", "Undo")}</span>
            </button>
          )}
        </div>

        {/* Center: Live Notice / Hint */}
        <div className="min-w-0 flex-1 truncate text-center text-[11.5px]">
          {busy ? (
            <span
              style={{ color: "var(--hmi-teal)" }}
              className="inline-flex items-center gap-1.5 font-semibold"
            >
              <Loader2 className="h-3.5 w-3.5 animate-spin" />
              {tr(lang, "Processando no motor Rust…", "Processing in Rust engine…")}
            </span>
          ) : notice ? (
            <span
              style={{
                color:
                  notice.kind === "error"
                    ? "var(--hmi-danger)"
                    : notice.kind === "success"
                      ? "var(--hmi-teal)"
                      : "var(--hmi-muted)",
              }}
              className="font-semibold"
            >
              {notice.text}
            </span>
          ) : (
            <span style={{ color: "var(--hmi-muted)" }}>{defaultHint}</span>
          )}
        </div>

        {/* Right: Tactile Wizard Navigation (← Voltar · Avançar →) */}
        <div className="flex items-center gap-2">
          {stepIdx === -1 && (
            <button
              type="button"
              onClick={() => onSelect("import")}
              title={tr(lang, "Retornar para a Etapa 1 (Importar P&ID) do fluxo principal", "Return to Step 1 (Import P&ID) of the main workflow")}
              className="hmi-btn h-8 px-3.5 text-xs"
            >
              <ArrowLeft className="h-3.5 w-3.5" />
              <span>{tr(lang, "Voltar ao fluxo", "Back to workflow")}</span>
            </button>
          )}
          {canGoBack && (
            <button
              type="button"
              disabled={busy}
              onClick={() => onSelect(WORKFLOW_ORDER[stepIdx - 1])}
              title={tr(lang, "Voltar para a etapa anterior do fluxo", "Go back to the previous workflow step")}
              className="hmi-btn h-8 px-3.5 text-xs"
            >
              <ArrowLeft className="h-3.5 w-3.5" />
              <span>{tr(lang, "Voltar", "Back")}</span>
            </button>
          )}
          {canGoNext && (
            <button
              type="button"
              disabled={busy}
              onClick={() => onSelect(WORKFLOW_ORDER[stepIdx + 1])}
              title={tr(lang, "Avançar para a próxima etapa do fluxo", "Advance to the next workflow step")}
              className="hmi-btn hmi-btn-teal h-8 px-4 text-xs"
            >
              <span>{tr(lang, "Avançar", "Next")}</span>
              <ArrowRight className="h-3.5 w-3.5" />
            </button>
          )}
        </div>
      </div>
    </footer>
  );
}
