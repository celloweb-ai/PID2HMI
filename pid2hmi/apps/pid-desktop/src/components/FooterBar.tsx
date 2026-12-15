import { useEffect, useRef, useState } from "react";
import { ArrowLeft, ArrowRight, Check, Copy, Loader2, Undo2, X } from "lucide-react";
import type { ActiveNav, AppSnapshot } from "../types";
import { tr, type Lang } from "../i18n";

interface FooterBarProps {
  active: ActiveNav;
  onSelect: (nav: ActiveNav) => void;
  snapshot: AppSnapshot;
  busy: boolean;
  notice: { kind: "info" | "success" | "error"; text: string } | null;
  onDismissNotice?: () => void;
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
  onDismissNotice,
  onUndo,
  lang,
}: FooterBarProps) {
  const { quality, tag_db_count, can_undo } = snapshot;
  const [expandedNotice, setExpandedNotice] = useState(false);
  const [copiedNotice, setCopiedNotice] = useState(false);
  const copyTimerRef = useRef<number | null>(null);

  useEffect(() => {
    setExpandedNotice(false);
    setCopiedNotice(false);
  }, [notice?.text]);

  useEffect(() => {
    return () => {
      if (copyTimerRef.current !== null) {
        window.clearTimeout(copyTimerRef.current);
        copyTimerRef.current = null;
      }
    };
  }, []);

  const stepIdx = WORKFLOW_ORDER.indexOf(active);
  const canGoBack = stepIdx > 0;
  const canGoNext = stepIdx >= 0 && stepIdx < WORKFLOW_ORDER.length - 1;
  const isLongNotice = Boolean(notice && (notice.text.length > 90 || notice.kind === "error"));

  const handleCopyNotice = () => {
    if (!notice || !navigator.clipboard?.writeText) return;
    void navigator.clipboard
      .writeText(notice.text)
      .then(() => {
        setCopiedNotice(true);
        if (copyTimerRef.current !== null) {
          window.clearTimeout(copyTimerRef.current);
        }
        copyTimerRef.current = window.setTimeout(() => {
          copyTimerRef.current = null;
          setCopiedNotice(false);
        }, 1800);
      })
      .catch(() => {});
  };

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

      {/* Expanded full error/long notice banner so long messages are never lost to truncation */}
      {!busy && notice && expandedNotice && (
        <div
          style={{
            borderColor:
              notice.kind === "error"
                ? "var(--hmi-danger)"
                : notice.kind === "success"
                  ? "var(--hmi-teal)"
                  : "var(--hmi-divider)",
            backgroundColor: "var(--hmi-subtle)",
            color:
              notice.kind === "error"
                ? "var(--hmi-danger)"
                : notice.kind === "success"
                  ? "var(--hmi-teal)"
                  : "var(--hmi-text)",
          }}
          className="mb-2 flex items-start justify-between gap-3 rounded-xl border px-3 py-2 text-[11.5px]"
        >
          <span className="min-w-0 flex-1 whitespace-pre-wrap break-words font-medium select-text">
            {notice.text}
          </span>
          <div className="flex shrink-0 items-center gap-1.5">
            <button
              type="button"
              onClick={handleCopyNotice}
              title={tr(lang, "Copiar mensagem completa", "Copy full message")}
              className="hmi-btn h-6 px-2 text-[10.5px]"
            >
              {copiedNotice ? <Check className="h-3 w-3" /> : <Copy className="h-3 w-3" />}
              <span>{copiedNotice ? tr(lang, "Copiado", "Copied") : tr(lang, "Copiar", "Copy")}</span>
            </button>
            <button
              type="button"
              onClick={() => setExpandedNotice(false)}
              title={tr(lang, "Recolher mensagem", "Collapse message")}
              className="hmi-btn h-6 px-2 text-[10.5px]"
            >
              {tr(lang, "Recolher", "Collapse")}
            </button>
            {onDismissNotice && (
              <button
                type="button"
                onClick={onDismissNotice}
                aria-label={tr(lang, "Dispensar aviso", "Dismiss notice")}
                title={tr(lang, "Dispensar aviso", "Dismiss notice")}
                className="hmi-btn h-6 w-6 p-0"
              >
                <X className="h-3 w-3" />
              </button>
            )}
          </div>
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
        <div className="flex min-w-0 flex-1 items-center justify-center gap-1.5 text-center text-[11.5px]">
          {busy ? (
            <span
              style={{ color: "var(--hmi-teal)" }}
              className="inline-flex items-center gap-1.5 font-semibold"
            >
              <Loader2 className="h-3.5 w-3.5 animate-spin" />
              {tr(lang, "Processando no motor Rust…", "Processing in Rust engine…")}
            </span>
          ) : notice ? (
            <>
              <span
                style={{
                  color:
                    notice.kind === "error"
                      ? "var(--hmi-danger)"
                      : notice.kind === "success"
                        ? "var(--hmi-teal)"
                        : "var(--hmi-muted)",
                }}
                title={notice.text}
                onClick={isLongNotice ? () => setExpandedNotice((v) => !v) : undefined}
                className={`min-w-0 truncate font-semibold ${isLongNotice ? "cursor-pointer underline decoration-dotted" : ""}`}
              >
                {notice.text}
              </span>
              {isLongNotice && !expandedNotice && (
                <button
                  type="button"
                  onClick={() => setExpandedNotice(true)}
                  title={tr(lang, "Expandir mensagem completa", "Expand full message")}
                  className="hmi-btn h-6 shrink-0 px-2 text-[10px]"
                >
                  {tr(lang, "Ver", "View")}
                </button>
              )}
              {onDismissNotice && (
                <button
                  type="button"
                  onClick={onDismissNotice}
                  aria-label={tr(lang, "Dispensar aviso", "Dismiss notice")}
                  title={tr(lang, "Dispensar aviso", "Dismiss notice")}
                  className="hmi-btn h-6 w-6 shrink-0 p-0"
                >
                  <X className="h-3 w-3" />
                </button>
              )}
            </>
          ) : (
            <span style={{ color: "var(--hmi-muted)" }} className="truncate">
              {defaultHint}
            </span>
          )}
        </div>

        {/* Right: Tactile Wizard Navigation (← Voltar · Avançar →) */}
        <div className="flex items-center gap-2">
          {stepIdx === -1 && (
            <button
              type="button"
              disabled={busy}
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
