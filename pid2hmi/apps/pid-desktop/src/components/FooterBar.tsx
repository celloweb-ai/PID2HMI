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
    <footer
      style={{
        backgroundColor: "var(--hmi-panel)",
        borderTop: "1px solid var(--hmi-border)",
      }}
      className="shrink-0 px-5 py-2.5"
    >
      {/* Slim animated bar when Rust worker is busy */}
      {busy && (
        <div className="mb-2 h-1 w-full overflow-hidden rounded-full bg-[var(--hmi-subtle)]">
          <div
            style={{ backgroundColor: "var(--hmi-teal-btn)" }}
            className="h-full w-2/5 animate-pulse rounded-full"
          />
        </div>
      )}

      <div className="flex flex-wrap items-center justify-between gap-3 text-xs">
        {/* Left: Teal live count + Excel DB count + Undo */}
        <div className="flex items-center gap-3">
          <span
            style={{ color: "var(--hmi-teal)" }}
            className="font-mono-tech font-bold"
          >
            {quality.accepted} {tr(lang, "aceitos", "accepted")} / {quality.total}{" "}
            {tr(lang, "tags", "tags")}
          </span>
          <span
            style={{ backgroundColor: "var(--hmi-border)" }}
            className="h-3.5 w-px"
          />
          <span style={{ color: "var(--hmi-muted)" }} className="font-mono-tech text-[11.5px]">
            {tr(lang, "Base Excel", "Excel DB")}: {tag_db_count}
          </span>
          {can_undo && (
            <>
              <span
                style={{ backgroundColor: "var(--hmi-border)" }}
                className="h-3.5 w-px"
              />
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
            </>
          )}
        </div>

        {/* Center: Live Notice / Hint */}
        <div className="min-w-0 flex-1 truncate text-center text-[11.5px]">
          {busy ? (
            <span
              style={{ color: "var(--hmi-teal)" }}
              className="inline-flex items-center gap-1.5 font-medium"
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
              className="font-medium"
            >
              {notice.text}
            </span>
          ) : (
            <span style={{ color: "var(--hmi-muted)" }}>{defaultHint}</span>
          )}
        </div>

        {/* Right: Exact HMI-Migration-Tool Wizard Navigation (← Voltar · Avançar →) */}
        <div className="flex items-center gap-2">
          {stepIdx === -1 && (
            <button
              type="button"
              onClick={() => onSelect("import")}
              className="hmi-btn h-8 px-3 text-xs"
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
              className="hmi-btn h-8 px-3 text-xs"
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
              className="hmi-btn hmi-btn-teal h-8 px-3.5 text-xs"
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
