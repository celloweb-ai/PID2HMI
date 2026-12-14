import { useCallback, useEffect, useRef, useState } from "react";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { api, isTauriRuntime } from "./api";
import { tr, type Lang } from "./i18n";
import type {
  ActiveNav,
  AddInstrumentInput,
  AppSnapshot,
  ColumnMapping,
  ExportTarget,
  SmartImportResult,
  SourcePreviewPayload,
  StaticMetadata,
  UpdateInstrumentInput,
  UpsertTagInput,
  XlsxInspectDto,
} from "./types";
import { StepperHeader } from "./components/StepperHeader";
import { FooterBar } from "./components/FooterBar";
import { GlobalTooltipLayer } from "./components/GlobalTooltipLayer";
import { HelpModal, AboutModal } from "./components/HelpAboutModals";
import { ImportStep } from "./components/ImportStep";
import { ReviewStep } from "./components/ReviewStep";
import { PreviewStep } from "./components/PreviewStep";
import { ExportStep } from "./components/ExportStep";
import { TagDatabaseView } from "./components/TagDatabaseView";
import { ToolsView } from "./components/ToolsView";

const EMPTY_SNAPSHOT: AppSnapshot = {
  project: { name: "", instruments: [] },
  can_undo: false,
  has_experion_model: false,
  has_unsaved_changes: false,
  session_restored: false,
  topology_confidence: "unverified",
  topology_verification: {
    source: "unknown",
    extraction_coverage: "unknown",
    conflicts_count: 0,
    structural_validation_passed: false,
    human_reviewed: false,
    review_note: null,
    invalidated_reason: null,
  },
  resolved_export_stem: "PID2HMI",
  source_revision: 0,
  last_auto_assign: null,
  registry: [],
  catalog: {
    units: [
      { canonical: "barg", aliases: ["bar g"] },
      { canonical: "bar", aliases: [] },
      { canonical: "m3/h", aliases: ["m3/hr", "m³/h"] },
      { canonical: "degC", aliases: ["°C"] },
      { canonical: "%", aliases: [] },
    ],
  },
  auto_assign_on_import: true,
  allow_isa_heuristic: true,
  auto_accept_resolved: true,
  expand_registry_multiple: false,
  quality: {
    total: 0,
    accepted: 0,
    rejected: 0,
    pending: 0,
    mapped: 0,
    structural_pending_count: 0,
    registry_loaded: false,
    orphans: [],
    orphans_missing_in_registry: 0,
    unit_conflicts: [],
  },
  preview: {
    width: 1200,
    height: 720,
    layers: [],
    items: [],
    has_source_preview: false,
    source_kind: "none",
  },
  tag_records: [],
  tag_db_count: 0,
  last_tag_import: null,
  audit_log: [],
  last_import_report: null,
  events: [],
  ocr_enabled: false,
};

export function App() {
  const [nav, setNav] = useState<ActiveNav>("import");
  const [lang, setLang] = useState<Lang>("pt");
  const [dark, setDark] = useState<boolean>(() => {
    try {
      return window.localStorage.getItem("pid2hmi-theme") === "dark";
    } catch {
      return false;
    }
  });
  const [busy, setBusy] = useState(false);
  const [dragOver, setDragOver] = useState(false);
  const [showHelp, setShowHelp] = useState(false);
  const [showAbout, setShowAbout] = useState(false);
  const [showExitConfirm, setShowExitConfirm] = useState(false);
  const [exiting, setExiting] = useState(false);
  const allowExitRef = useRef(false);
  const [snapshot, setSnapshot] = useState<AppSnapshot>(EMPTY_SNAPSHOT);
  const [sourcePreview, setSourcePreview] = useState<SourcePreviewPayload>({ kind: "none" });
  const [meta, setMeta] = useState<StaticMetadata>({
    export_targets: [],
    symbols: [],
    credits: [],
  });
  const [selectedIndex, setSelectedIndex] = useState<number | null>(null);
  const [acceptedOnly, setAcceptedOnly] = useState(true);
  const [pendingXlsx, setPendingXlsx] = useState<XlsxInspectDto | null>(null);
  const [toast, setToast] = useState<{ kind: "info" | "success" | "error"; text: string } | null>(
    null
  );

  const notify = useCallback((kind: "info" | "success" | "error", text: string) => {
    setToast({ kind, text });
  }, []);

  useEffect(() => {
    if (!toast) return;
    const t = setTimeout(() => setToast(null), 5500);
    return () => clearTimeout(t);
  }, [toast]);

  useEffect(() => {
    document.documentElement.classList.toggle("dark", dark);
    try {
      window.localStorage.setItem("pid2hmi-theme", dark ? "dark" : "light");
    } catch {
      // ignore storage restrictions
    }
  }, [dark]);

  // F1 shortcut opens Help modal (matching HMI-Migration-Tool)
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "F1") {
        e.preventDefault();
        setShowHelp((v) => !v);
      } else if (e.key === "Escape") {
        setShowHelp(false);
        setShowAbout(false);
        setShowExitConfirm(false);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  // Fetch original CAD/PDF/Image source preview whenever a new file is loaded or undone
  useEffect(() => {
    if (!isTauriRuntime()) return;
    let cancelled = false;
    void api
      .getSourcePreview()
      .then((payload) => {
        if (!cancelled) setSourcePreview(payload);
      })
      .catch(() => {
        if (!cancelled) setSourcePreview({ kind: "none" });
      });
    return () => {
      cancelled = true;
    };
  }, [snapshot.source_revision]);

  const handleSmartImport = useCallback(
    (res: SmartImportResult) => {
      if (res.kind === "project_loaded") {
        setSnapshot(res.snapshot);
        setSelectedIndex(res.snapshot.project.instruments.length > 0 ? 0 : null);
        setNav(res.snapshot.preview.has_source_preview ? "preview" : "review");
        notify("success", lang === "pt" ? res.summary_pt : res.summary_en);
      } else if (res.kind === "xlsx_auto_imported") {
        setSnapshot(res.snapshot);
        setPendingXlsx(null);
        notify("success", lang === "pt" ? res.summary_pt : res.summary_en);
      } else if (res.kind === "xlsx_needs_mapping") {
        setPendingXlsx(res.inspect);
        setNav("tags");
      } else if (res.kind === "reference_loaded") {
        setSnapshot(res.snapshot);
        notify("info", lang === "pt" ? res.summary_pt : res.summary_en);
      }
    },
    [lang, notify]
  );

  // Keep latest dirty state and language in refs for native close-confirmation hook (P2 #4)
  const hasUnsavedRef = useRef(false);
  hasUnsavedRef.current = snapshot.has_unsaved_changes;
  const langRef = useRef<Lang>(lang);
  langRef.current = lang;

  // Initial load from Rust backend (including automatic session restore P2 #5)
  useEffect(() => {
    if (!isTauriRuntime()) return;
    void (async () => {
      try {
        const [s, m] = await Promise.all([api.getState(), api.getStaticMetadata()]);
        setSnapshot(s);
        setMeta(m);
        if (s.session_restored) {
          const count = s.project.instruments.length;
          notify(
            "info",
            tr(
              langRef.current,
              `Sessão anterior restaurada automaticamente (${count} tags).`,
              `Previous session automatically restored (${count} tags).`
            )
          );
          if (count > 0) {
            setSelectedIndex(0);
          }
        }
      } catch (e) {
        notify("error", String(e));
      }
    })();
  }, [notify]);

  const performAppExit = useCallback(async (saveFirst: boolean) => {
    setExiting(true);
    try {
      if (saveFirst && isTauriRuntime()) {
        try {
          await api.saveSession();
        } catch {
          // Do not trap the user if session save fails on exit
        }
      }
      allowExitRef.current = true;
      hasUnsavedRef.current = false;
      setShowExitConfirm(false);
      if (isTauriRuntime()) {
        try {
          await getCurrentWindow().destroy();
        } catch {
          // Fallback to native Rust app.exit(0)
        }
        try {
          await api.forceExitApp();
        } catch {
          // App already exiting
        }
      } else {
        window.close();
      }
    } finally {
      setExiting(false);
    }
  }, []);

  // Exit confirmation when there are unsaved/unexported changes (P2 #4)
  useEffect(() => {
    const onBeforeUnload = (e: BeforeUnloadEvent) => {
      if (allowExitRef.current || !hasUnsavedRef.current) return;
      e.preventDefault();
      e.returnValue = "";
    };
    window.addEventListener("beforeunload", onBeforeUnload);

    let unlistenClose: (() => void) | undefined;
    if (isTauriRuntime()) {
      void getCurrentWindow()
        .onCloseRequested((event) => {
          if (allowExitRef.current || !hasUnsavedRef.current) {
            return;
          }
          event.preventDefault();
          setShowExitConfirm(true);
        })
        .then((fn) => {
          unlistenClose = fn;
        })
        .catch(() => {
          // Fallback to beforeunload if window event listener is unavailable
        });
    }

    return () => {
      window.removeEventListener("beforeunload", onBeforeUnload);
      if (unlistenClose) unlistenClose();
    };
  }, []);

  // Native Tauri v2 Drag & Drop listener (accepts ANY file directly)
  useEffect(() => {
    if (!isTauriRuntime()) return;
    let unlisten: (() => void) | undefined;
    void getCurrentWebview()
      .onDragDropEvent(async (event) => {
        if (event.payload.type === "over") {
          setDragOver(true);
        } else if (event.payload.type === "leave") {
          setDragOver(false);
        } else if (event.payload.type === "drop") {
          setDragOver(false);
          const first = event.payload.paths[0];
          if (!first) return;
          setBusy(true);
          try {
            const res = await api.importDroppedFile(first);
            handleSmartImport(res);
          } catch (e) {
            notify("error", String(e));
          } finally {
            setBusy(false);
          }
        }
      })
      .then((fn) => {
        unlisten = fn;
      });
    return () => {
      if (unlisten) unlisten();
    };
  }, [handleSmartImport, notify]);

  const renameTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  useEffect(() => {
    return () => {
      if (renameTimerRef.current) clearTimeout(renameTimerRef.current);
    };
  }, []);

  const runAction = async (fn: () => Promise<void>) => {
    setBusy(true);
    try {
      await fn();
    } catch (e) {
      notify("error", String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleSaveSession = () =>
    void runAction(async () => {
      const next = await api.saveSession();
      setSnapshot(next);
      notify(
        "success",
        tr(
          lang,
          "Sessão salva em disco (será restaurada automaticamente ao reabrir).",
          "Session saved to disk (will restore automatically on next launch)."
        )
      );
    });

  const handleClearSession = () => {
    const confirmMsg = tr(
      lang,
      "Limpar a sessão atual e iniciar um projeto em branco? (A Base de Tags Excel não será apagada.)",
      "Clear the current session and start a blank project? (The Excel Tag Database will remain intact.)"
    );
    if (!window.confirm(confirmMsg)) return;
    void runAction(async () => {
      const next = await api.clearSession();
      setSnapshot(next);
      setSourcePreview({ kind: "none" });
      setSelectedIndex(null);
      setNav("import");
      notify("info", tr(lang, "Nova sessão iniciada.", "New session started."));
    });
  };

  const handleUndo = () =>
    void runAction(async () => {
      const prev = await api.undoLastImport();
      setSnapshot(prev);
      setSelectedIndex(null);
      notify("info", tr(lang, "Última alteração desfeita.", "Last change undone."));
    });

  const handleLoadSampleDemo = async () => {
    await runAction(async () => {
      const next = await api.loadSampleProcessDemo();
      setSnapshot(next);
      setSelectedIndex(next.project.instruments.length > 0 ? 0 : null);
      const count = next.project.instruments.length;
      notify(
        "success",
        tr(
          lang,
          `Demonstração P-101A carregada (${count} tags prontos para AVEVA PI Vision).`,
          `Sample P-101A demo loaded (${count} tags ready for AVEVA PI Vision).`
        )
      );
    });
  };

  const handleAddInstrument = async (input: AddInstrumentInput) => {
    setBusy(true);
    try {
      const next = await api.addInstrument(input);
      setSnapshot(next);
      setSelectedIndex(next.project.instruments.length > 0 ? next.project.instruments.length - 1 : null);
      notify(
        "success",
        tr(lang, `Tag ${input.tag.trim()} adicionado ao projeto.`, `Tag ${input.tag.trim()} added to project.`)
      );
    } catch (e) {
      notify("error", String(e));
      throw e;
    } finally {
      setBusy(false);
    }
  };

  return (
    <div
      style={{ backgroundColor: "var(--hmi-bg)", color: "var(--hmi-text)" }}
      className="flex h-screen w-screen flex-col overflow-hidden"
    >
      {/* Top 2-Band HMI-Migration-Tool Header */}
      <StepperHeader
        active={nav}
        onSelect={setNav}
        snapshot={snapshot}
        onRenameProject={(name) => {
          setSnapshot((prev) => ({
            ...prev,
            has_unsaved_changes: true,
            project: { ...prev.project, name },
          }));
          if (isTauriRuntime()) {
            if (renameTimerRef.current) clearTimeout(renameTimerRef.current);
            renameTimerRef.current = setTimeout(() => {
              void api
                .setProjectName(name)
                .then((updated) => {
                  setSnapshot((prev) =>
                    prev.source_revision === updated.source_revision
                      ? {
                          ...prev,
                          has_unsaved_changes: updated.has_unsaved_changes,
                          quality: updated.quality,
                          events: updated.events,
                        }
                      : prev
                  );
                })
                .catch((e) => notify("error", String(e)));
            }, 350);
          }
        }}
        onSaveSession={handleSaveSession}
        onClearSession={handleClearSession}
        busy={busy}
        lang={lang}
        onSetLang={setLang}
        dark={dark}
        onSetDark={setDark}
        onOpenHelp={() => setShowHelp(true)}
        onOpenAbout={() => setShowAbout(true)}
        showHelp={showHelp}
        showAbout={showAbout}
      />

      {/* Full-Width Main Workspace Surface */}
      <main className="min-h-0 flex-1 overflow-y-auto">
        {nav === "import" && (
          <ImportStep
            snapshot={snapshot}
            busy={busy}
            dragOver={dragOver}
            lang={lang}
            onPickAny={() =>
              void runAction(async () => {
                const res = await api.pickAndImportAny();
                if (res) handleSmartImport(res);
              })
            }
            onLoadSampleDemo={handleLoadSampleDemo}
            onUndo={handleUndo}
            onToggleSettings={(autoAssign, isaHeuristic, autoAccept, expandMultiple) => {
              setSnapshot((prev) => ({
                ...prev,
                auto_assign_on_import: autoAssign,
                allow_isa_heuristic: isaHeuristic,
                auto_accept_resolved: autoAccept,
                expand_registry_multiple: expandMultiple,
              }));
              if (isTauriRuntime()) {
                void api
                  .setAutoAssignSettings(autoAssign, isaHeuristic, autoAccept, expandMultiple)
                  .then(setSnapshot)
                  .catch((e) => notify("error", String(e)));
              }
            }}
            onNavigate={setNav}
          />
        )}

        {nav === "review" && (
          <ReviewStep
            snapshot={snapshot}
            selectedIndex={selectedIndex}
            onSelectIndex={setSelectedIndex}
            onAddInstrument={handleAddInstrument}
            onUpdateInstrument={async (input: UpdateInstrumentInput) => {
              await runAction(async () => {
                setSnapshot(await api.updateInstrument(input));
              });
            }}
            onBulkDecision={async (indices, decision) => {
              await runAction(async () => {
                setSnapshot(await api.bulkSetDecision(indices, decision));
                notify(
                  "success",
                  tr(
                    lang,
                    `${indices.length} tag(s) atualizados.`,
                    `${indices.length} tag(s) updated.`
                  )
                );
              });
            }}
            onBulkSafety={async (indices, safety) => {
              await runAction(async () => {
                setSnapshot(await api.bulkSetSafety(indices, safety));
                notify(
                  "success",
                  tr(
                    lang,
                    `Classificação de segurança aplicada a ${indices.length} tag(s).`,
                    `Safety classification applied to ${indices.length} tag(s).`
                  )
                );
              });
            }}
            onRunAutoAssign={async () => {
              await runAction(async () => {
                const next = await api.runAutoAssign();
                setSnapshot(next);
                notify(
                  "success",
                  tr(
                    lang,
                    `Atribuição ISA-5.1 aplicada: ${next.quality.accepted} prontos, ${next.quality.pending} para revisar.`,
                    `ISA-5.1 assignment applied: ${next.quality.accepted} ready, ${next.quality.pending} to review.`
                  )
                );
              });
            }}
            onNavigate={setNav}
            busy={busy}
            lang={lang}
          />
        )}

        {nav === "preview" && (
          <PreviewStep
            snapshot={snapshot}
            sourcePreview={sourcePreview}
            selectedIndex={selectedIndex}
            onSelectIndex={setSelectedIndex}
            acceptedOnly={acceptedOnly}
            onSetAcceptedOnly={setAcceptedOnly}
            onUpdateInstrument={async (input) => {
              await runAction(async () => {
                setSnapshot(await api.updateInstrument(input));
              });
            }}
            onSnapshotUpdated={(next, notice) => {
              setSnapshot(next);
              if (notice) notify(notice.kind, notice.text);
            }}
            onConfirmTopology={async () => {
              await runAction(async () => {
                setSnapshot(await api.confirmTopology("Revisado na prévia Experion 4K"));
                notify(
                  "success",
                  tr(
                    lang,
                    "Topologia confirmada manualmente pelo revisor.",
                    "Topology explicitly confirmed by reviewer."
                  )
                );
              });
            }}
            onConfirmPendingSafety={async () => {
              await runAction(async () => {
                setSnapshot(
                  await api.confirmPendingSafetySuggestions("Revisado na prévia Experion 4K")
                );
                notify(
                  "success",
                  tr(
                    lang,
                    "Sinais de segurança PSD/ESD/F&G confirmados manualmente.",
                    "PSD/ESD/F&G safety signals explicitly confirmed."
                  )
                );
              });
            }}
            onNotify={notify}
            onLoadSampleDemo={handleLoadSampleDemo}
            onNavigate={setNav}
            dark={dark}
            lang={lang}
          />
        )}

        {nav === "export" && (
          <ExportStep
            snapshot={snapshot}
            targets={meta.export_targets}
            acceptedOnly={acceptedOnly}
            onSetAcceptedOnly={setAcceptedOnly}
            onExport={async (target: ExportTarget, onlyAccepted) => {
              await runAction(async () => {
                const summary = await api.exportProject(target, onlyAccepted);
                if (summary) {
                  setSnapshot(await api.getState());
                  const hasWarning = summary.includes("ATENÇÃO");
                  notify(
                    hasWarning ? "info" : "success",
                    `${tr(lang, "Exportado", "Exported")}: ${summary}`
                  );
                }
              });
            }}
            onExportExperionZip={async (
              onlyAccepted,
              vlmConfig,
              vlmConsentAcknowledged,
              pdfiumDir
            ) => {
              let completed = false;
              await runAction(async () => {
                const summary = await api.exportExperionPipelineZip(
                  onlyAccepted,
                  vlmConfig,
                  vlmConsentAcknowledged,
                  pdfiumDir
                );
                if (summary) {
                  completed = true;
                  setSnapshot(await api.getState());
                  const hasWarning = summary.includes("ATENÇÃO");
                  notify(
                    hasWarning ? "info" : "success",
                    `${tr(lang, "Pacote PI Vision gerado", "PI Vision bundle exported")}: ${summary}`
                  );
                }
              });
              return completed;
            }}
            onLoadSampleDemo={handleLoadSampleDemo}
            onConfirmTopology={async () => {
              await runAction(async () => {
                setSnapshot(await api.confirmTopology("Revisado antes da exportação"));
                notify(
                  "success",
                  tr(
                    lang,
                    "Topologia confirmada manualmente pelo revisor.",
                    "Topology explicitly confirmed by reviewer."
                  )
                );
              });
            }}
            onConfirmPendingSafety={async () => {
              await runAction(async () => {
                setSnapshot(
                  await api.confirmPendingSafetySuggestions("Revisado antes da exportação")
                );
                notify(
                  "success",
                  tr(
                    lang,
                    "Sinais de segurança PSD/ESD/F&G confirmados manualmente.",
                    "PSD/ESD/F&G safety signals explicitly confirmed."
                  )
                );
              });
            }}
            onNavigate={setNav}
            busy={busy}
            lang={lang}
          />
        )}

        {nav === "tags" && (
          <TagDatabaseView
            snapshot={snapshot}
            pendingXlsx={pendingXlsx}
            onPickXlsx={async (forceManual) => {
              await runAction(async () => {
                const res = await api.pickAndImportXlsxSmart(forceManual);
                if (res) handleSmartImport(res);
              });
            }}
            onSwitchSheet={async (sheetName) => {
              await runAction(async () => {
                setPendingXlsx(await api.switchXlsxSheet(sheetName));
              });
            }}
            onCommitXlsx={async (sheetName, mapping: ColumnMapping, mode) => {
              await runAction(async () => {
                const next = await api.commitXlsxImport(sheetName, mapping, mode);
                setSnapshot(next);
                setPendingXlsx(null);
                notify(
                  "success",
                  tr(
                    lang,
                    "Planilha importada e aplicada ao projeto.",
                    "Workbook imported and applied to project."
                  )
                );
              });
            }}
            onCancelXlsx={async () => {
              setPendingXlsx(null);
              if (isTauriRuntime()) {
                try {
                  await api.cancelXlsxImport();
                } catch (e) {
                  notify("error", String(e));
                }
              }
            }}
            onUpsertTag={async (input: UpsertTagInput) => {
              setBusy(true);
              try {
                setSnapshot(await api.upsertTagRecord(input));
                notify("success", tr(lang, "Tag salvo na base.", "Tag saved to database."));
              } catch (e) {
                notify("error", String(e));
                throw e;
              } finally {
                setBusy(false);
              }
            }}
            onDeleteTag={async (tag) => {
              await runAction(async () => {
                setSnapshot(await api.deleteTagRecord(tag));
                notify("info", tr(lang, `Tag ${tag} removido.`, `Tag ${tag} deleted.`));
              });
            }}
            onExportXlsx={async () => {
              await runAction(async () => {
                const path = await api.exportTagsXlsx();
                if (path) {
                  setSnapshot(await api.getState());
                  notify("success", `${tr(lang, "Exportado", "Exported")}: ${path}`);
                }
              });
            }}
            onDownloadTemplate={async () => {
              await runAction(async () => {
                const path = await api.downloadTagsTemplate();
                if (path)
                  notify(
                    "success",
                    `${tr(lang, "Modelo salvo em", "Template saved to")}: ${path}`
                  );
              });
            }}
            onEnrichProject={async () => {
              await runAction(async () => {
                setSnapshot(await api.enrichProjectFromDb());
                notify(
                  "success",
                  tr(
                    lang,
                    "Projeto enriquecido com a Base de Tags.",
                    "Project enriched from Tag Database."
                  )
                );
              });
            }}
            onGenerateScreen={async (tags) => {
              await runAction(async () => {
                const next = await api.generateScreenFromTags(tags);
                setSnapshot(next);
                setNav("preview");
                notify(
                  "success",
                  tr(
                    lang,
                    "Tela Experion PKS gerada a partir da Base de Tags.",
                    "Experion PKS screen generated from Tag Database."
                  )
                );
              });
            }}
            busy={busy}
            lang={lang}
          />
        )}

        {nav === "tools" && (
          <ToolsView
            snapshot={snapshot}
            symbols={meta.symbols}
            credits={meta.credits}
            onLoadRegistry={async () => {
              await runAction(async () => {
                const next = await api.pickAndLoadRegistry();
                if (next) {
                  setSnapshot(next);
                  notify("success", tr(lang, "Registro HMI carregado.", "HMI Registry loaded."));
                }
              });
            }}
            onLoadUnits={async () => {
              await runAction(async () => {
                const next = await api.pickAndLoadUnits();
                if (next) {
                  setSnapshot(next);
                  notify(
                    "success",
                    tr(lang, "Catálogo de unidades atualizado.", "Unit catalog updated.")
                  );
                }
              });
            }}
            onRunRegistryMapping={async () => {
              await runAction(async () => {
                const next = await api.runRegistryMapping();
                setSnapshot(next);
                notify(
                  "success",
                  tr(lang, "Registro HMI aplicado ao projeto.", "HMI Registry applied.")
                );
              });
            }}
            onInspectTag={(idx) => {
              setSelectedIndex(idx);
              setNav("review");
            }}
            busy={busy}
            lang={lang}
          />
        )}
      </main>

      {/* Persistent HMI-Migration-Tool Footer Bar */}
      <FooterBar
        active={nav}
        onSelect={setNav}
        snapshot={snapshot}
        busy={busy}
        notice={toast}
        onUndo={handleUndo}
        lang={lang}
      />

      {/* Help & About Modals (F1 / Ajuda / Sobre) */}
      <HelpModal open={showHelp} onClose={() => setShowHelp(false)} lang={lang} />
      <AboutModal
        open={showAbout}
        onClose={() => setShowAbout(false)}
        credits={meta.credits}
        lang={lang}
      />

      {/* Non-blocking Exit Confirmation Modal (replaces synchronous window.confirm in WebView2) */}
      {showExitConfirm && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/55 p-4 backdrop-blur-sm"
          onClick={() => !exiting && setShowExitConfirm(false)}
        >
          <div
            className="hmi-panel w-full max-w-md space-y-4 rounded-3xl p-6 shadow-2xl"
            onClick={(e) => e.stopPropagation()}
          >
            <div>
              <h2 style={{ color: "var(--hmi-text)" }} className="text-base font-extrabold">
                {tr(lang, "Encerrar PID2HMI?", "Exit PID2HMI?")}
              </h2>
              <p style={{ color: "var(--hmi-muted)" }} className="mt-1.5 text-xs leading-relaxed">
                {tr(
                  lang,
                  "Há alterações não salvas/exportadas na sessão atual. Deseja salvar a sessão antes de encerrar?",
                  "There are unsaved/unexported changes in the current session. Would you like to save the session before exiting?"
                )}
              </p>
            </div>
            <div className="flex flex-wrap items-center justify-end gap-2 pt-1">
              <button
                type="button"
                disabled={exiting}
                onClick={() => setShowExitConfirm(false)}
                title={tr(lang, "Cancelar encerramento e continuar trabalhando", "Cancel exit and keep working")}
                className="hmi-btn h-8 px-3.5 text-xs"
              >
                {tr(lang, "Cancelar", "Cancel")}
              </button>
              <button
                type="button"
                disabled={exiting}
                onClick={() => void performAppExit(false)}
                title={tr(lang, "Encerrar o aplicativo imediatamente sem salvar alterações pendentes", "Close the application immediately without saving pending changes")}
                className="hmi-btn hmi-btn-danger h-8 px-3.5 text-xs"
              >
                {tr(lang, "Sair sem salvar", "Exit without saving")}
              </button>
              <button
                type="button"
                disabled={exiting}
                onClick={() => void performAppExit(true)}
                title={tr(lang, "Salvar a sessão atual em disco e encerrar o aplicativo", "Save the current session to disk and close the application")}
                className="hmi-btn hmi-btn-teal h-8 px-4 text-xs"
              >
                {tr(lang, "Salvar e Sair", "Save & Exit")}
              </button>
            </div>
          </div>
        </div>
      )}
      {/* Global WebView2-safe Tooltip Layer */}
      <GlobalTooltipLayer />
    </div>
  );
}
