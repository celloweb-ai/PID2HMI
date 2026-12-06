import { useCallback, useEffect, useRef, useState } from "react";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { api, isTauriRuntime } from "./api";
import { tr, type Lang } from "./i18n";
import type {
  ActiveNav,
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
import { Sidebar } from "./components/Sidebar";
import { StepperHeader } from "./components/StepperHeader";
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
  const [dark, setDark] = useState(true);
  const [busy, setBusy] = useState(false);
  const [dragOver, setDragOver] = useState(false);
  const [snapshot, setSnapshot] = useState<AppSnapshot>(EMPTY_SNAPSHOT);
  const [sourcePreview, setSourcePreview] = useState<SourcePreviewPayload>({ kind: "none" });
  const [meta, setMeta] = useState<StaticMetadata>({
    export_targets: [],
    symbols: [],
    credits: [],
  });
  const [selectedIndex, setSelectedIndex] = useState<number | null>(null);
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
  }, [dark]);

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
        // Mostra imediatamente o preview visual do arquivo lido (DXF / PDF / Imagem)!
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

  // Initial load from Rust backend
  useEffect(() => {
    if (!isTauriRuntime()) return;
    void (async () => {
      try {
        const [s, m] = await Promise.all([api.getState(), api.getStaticMetadata()]);
        setSnapshot(s);
        setMeta(m);
      } catch (e) {
        notify("error", String(e));
      }
    })();
  }, [notify]);

  // Native Tauri v2 Drag & Drop listener (accepts ANY file directly!)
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

  return (
    <div className="flex h-screen w-screen overflow-hidden bg-[var(--surface-canvas)] text-[var(--text-primary)]">
      <Sidebar active={nav} onSelect={setNav} snapshot={snapshot} lang={lang} />

      <div className="flex min-w-0 flex-1 flex-col overflow-hidden">
        <StepperHeader
          active={nav}
          onSelect={setNav}
          snapshot={snapshot}
          onRenameProject={(name) => {
            setSnapshot((prev) => ({ ...prev, project: { ...prev.project, name } }));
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
          onUndo={() =>
            void runAction(async () => {
              const prev = await api.undoLastImport();
              setSnapshot(prev);
              setSelectedIndex(null);
              notify("info", tr(lang, "Última alteração desfeita.", "Last change undone."));
            })
          }
          lang={lang}
          onToggleLang={() => setLang((l) => (l === "pt" ? "en" : "pt"))}
          dark={dark}
          onToggleTheme={() => setDark((d) => !d)}
          busy={busy}
        />

        {/* Main Workspace Surface */}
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
              onUpdateInstrument={async (input) => {
                await runAction(async () => {
                  setSnapshot(await api.updateInstrument(input));
                });
              }}
              onSnapshotUpdated={(next, notice) => {
                setSnapshot(next);
                if (notice) notify(notice.kind, notice.text);
              }}
              onNotify={notify}
              onLoadPbeDemo={async () => {
                await runAction(async () => {
                  const next = await api.loadPbe1210bDemo();
                  setSnapshot(next);
                  const count = next.project.instruments.length;
                  notify(
                    "success",
                    tr(
                      lang,
                      `Fixture golden PBE-1210B carregada (${count} tags prontos para AVEVA PI Vision).`,
                      `Golden PBE-1210B fixture loaded (${count} tags ready for AVEVA PI Vision).`
                    )
                  );
                });
              }}
              onNavigate={setNav}
              dark={dark}
              lang={lang}
            />
          )}

          {nav === "export" && (
            <ExportStep
              snapshot={snapshot}
              targets={meta.export_targets}
              onExport={async (target: ExportTarget, acceptedOnly) => {
                await runAction(async () => {
                  const summary = await api.exportProject(target, acceptedOnly);
                  if (summary) {
                    setSnapshot(await api.getState());
                    notify("success", `${tr(lang, "Exportado", "Exported")}: ${summary}`);
                  }
                });
              }}
              onExportExperionZip={async (acceptedOnly, vlmConfig, pdfiumDir) => {
                let completed = false;
                await runAction(async () => {
                  const summary = await api.exportExperionPipelineZip(
                    acceptedOnly,
                    vlmConfig,
                    pdfiumDir
                  );
                  if (summary) {
                    completed = true;
                    setSnapshot(await api.getState());
                    notify(
                      "success",
                      `${tr(lang, "Pacote PI Vision gerado", "PI Vision bundle exported")}: ${summary}`
                    );
                  }
                });
                return completed;
              }}
              onLoadPbeDemo={async () => {
                await runAction(async () => {
                  const next = await api.loadPbe1210bDemo();
                  setSnapshot(next);
                  notify(
                    "success",
                    tr(
                      lang,
                      "Fixture golden PBE-1210B carregada para exportação AVEVA PI Vision (SVG, PNG e JPG).",
                      "Golden PBE-1210B fixture loaded for AVEVA PI Vision export (SVG, PNG & JPG)."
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
                await runAction(async () => {
                  setSnapshot(await api.upsertTagRecord(input));
                  notify("success", tr(lang, "Tag salvo na base.", "Tag saved to database."));
                });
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
      </div>

      {/* Floating Toast Notification */}
      {toast && (
        <div
          role="status"
          className={`fixed bottom-4 right-4 z-50 max-w-md rounded-xl border px-4 py-3 text-xs font-medium shadow-xl backdrop-blur ${
            toast.kind === "error"
              ? "border-red-500/40 bg-red-950/90 text-red-100"
              : toast.kind === "success"
                ? "border-emerald-500/40 bg-emerald-950/90 text-emerald-100"
                : "border-slate-700 bg-slate-900/95 text-slate-100"
          }`}
        >
          {toast.text}
        </div>
      )}
    </div>
  );
}
