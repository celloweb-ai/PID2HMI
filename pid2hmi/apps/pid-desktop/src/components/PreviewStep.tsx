import { useCallback, useEffect, useMemo, useRef, useState, type MouseEvent } from "react";
import * as pdfjsLib from "pdfjs-dist";
import pdfWorkerUrl from "pdfjs-dist/build/pdf.worker.min.mjs?url";
import {
  AlertTriangle,
  ArrowRight,
  Check,
  ChevronLeft,
  ChevronRight,
  Crosshair,
  Edit3,
  Eye,
  FileCode2,
  FileImage,
  FileText,
  Layers,
  Loader2,
  Maximize2,
  ScanText,
  Sparkles,
  X,
  ZoomIn,
  ZoomOut,
} from "lucide-react";
import { api, isTauriRuntime } from "../api";
import { extractPdfJsPages, renderPdfPagesToOcrTiles } from "../pdfExtract";
import type {
  ActiveNav,
  AppSnapshot,
  ExperionPreviewDto,
  SourcePreviewPayload,
  UpdateInstrumentInput,
} from "../types";
import { decisionLabel, tr, type Lang } from "../i18n";

pdfjsLib.GlobalWorkerOptions.workerSrc = pdfWorkerUrl;

interface PreviewStepProps {
  snapshot: AppSnapshot;
  sourcePreview: SourcePreviewPayload;
  selectedIndex: number | null;
  onSelectIndex: (idx: number | null) => void;
  onUpdateInstrument: (input: UpdateInstrumentInput) => Promise<void>;
  onSnapshotUpdated: (
    snapshot: AppSnapshot,
    notice?: { kind: "info" | "success" | "error"; text: string }
  ) => void;
  onNotify: (kind: "info" | "success" | "error", text: string) => void;
  onLoadPbeDemo: () => Promise<void>;
  onNavigate: (nav: ActiveNav) => void;
  dark: boolean;
  lang: Lang;
}

type ViewMode = "overlay" | "source" | "experion4k";

function base64ToUint8Array(b64: string): Uint8Array {
  const binary = atob(b64);
  const len = binary.length;
  const bytes = new Uint8Array(len);
  for (let i = 0; i < len; i++) {
    bytes[i] = binary.charCodeAt(i);
  }
  return bytes;
}

export function PreviewStep({
  snapshot,
  sourcePreview,
  selectedIndex,
  onSelectIndex,
  onUpdateInstrument,
  onSnapshotUpdated,
  onNotify,
  onLoadPbeDemo,
  onNavigate,
  dark,
  lang,
}: PreviewStepProps) {
  const { preview } = snapshot;
  const hasSource = sourcePreview.kind !== "none";
  const [zoom, setZoom] = useState(1);
  const [pan, setPan] = useState({ x: 0, y: 0 });
  const [dragging, setDragging] = useState(false);
  const [dragOrigin, setDragOrigin] = useState({ x: 0, y: 0 });
  const [hiddenLayers, setHiddenLayers] = useState<Record<string, boolean>>({});
  const [viewMode, setViewMode] = useState<ViewMode>(() =>
    sourcePreview.kind !== "none" ? "overlay" : "experion4k"
  );
  const [backdropOpacity, setBackdropOpacity] = useState(0.88);
  const [pdfPage, setPdfPage] = useState(1);
  const [pdfRendering, setPdfRendering] = useState(false);
  const [pdfError, setPdfError] = useState<string | null>(null);
  const [pdfPageDims, setPdfPageDims] = useState<[number, number] | null>(null);
  const [dismissDiagBanner, setDismissDiagBanner] = useState(false);
  const [experionPreview, setExperionPreview] = useState<ExperionPreviewDto | null>(null);
  const [experionLoading, setExperionLoading] = useState(false);
  const [experionError, setExperionError] = useState<string | null>(null);
  const [experionAcceptedOnly, setExperionAcceptedOnly] = useState(true);
  const [showOverlayGuides, setShowOverlayGuides] = useState(false);
  const [showOverlapDetails, setShowOverlapDetails] = useState(false);
  const [ocrBusy, setOcrBusy] = useState(false);
  const [ocrProgress, setOcrProgress] = useState<string | null>(null);

  const [pdfDoc, setPdfDoc] = useState<pdfjsLib.PDFDocumentProxy | null>(null);
  const pdfCanvasRef = useRef<HTMLCanvasElement | null>(null);
  const viewportRef = useRef<HTMLDivElement | null>(null);
  const augmentedRevisionRef = useRef<number>(-1);
  const previewItemsRef = useRef(preview.items);
  previewItemsRef.current = preview.items;

  // Normalize viewMode when source document appears/disappears
  useEffect(() => {
    if (!hasSource && viewMode !== "experion4k") {
      setViewMode("experion4k");
    }
  }, [hasSource, viewMode]);

  // Reset pan/zoom whenever switching view modes so stage stays centered
  useEffect(() => {
    setZoom(1);
    setPan({ x: 0, y: 0 });
  }, [viewMode]);

  // Reset pan/zoom/page/banner when source file changes
  useEffect(() => {
    setZoom(1);
    setPan({ x: 0, y: 0 });
    setPdfPage(1);
    setPdfError(null);
    setDismissDiagBanner(false);
    setOcrProgress(null);
    setShowOverlapDetails(false);
  }, [snapshot.source_revision]);

  // Non-passive wheel listener so preventDefault works cleanly without browser warnings
  useEffect(() => {
    const el = viewportRef.current;
    if (!el) return;
    const onWheel = (e: globalThis.WheelEvent) => {
      e.preventDefault();
      const factor = e.deltaY < 0 ? 1.15 : 1 / 1.15;
      setZoom((z) => Math.min(8, Math.max(0.25, Number((z * factor).toFixed(3)))));
    };
    el.addEventListener("wheel", onWheel, { passive: false });
    return () => el.removeEventListener("wheel", onWheel);
  }, []);

  // Fetch live 4K Honeywell Experion PKS SVG when Experion 4K mode is active (debounced)
  useEffect(() => {
    if (viewMode !== "experion4k" || !isTauriRuntime()) return;
    let cancelled = false;
    setExperionLoading(true);
    setExperionError(null);
    const timer = setTimeout(() => {
      void api
        .renderExperion4kPreview(false, experionAcceptedOnly)
        .then((dto) => {
          if (!cancelled) setExperionPreview(dto);
        })
        .catch((err) => {
          if (!cancelled) {
            setExperionPreview(null);
            setExperionError(String(err));
          }
        })
        .finally(() => {
          if (!cancelled) setExperionLoading(false);
        });
    }, 180);
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, [
    viewMode,
    experionAcceptedOnly,
    snapshot.source_revision,
    snapshot.project.instruments,
    snapshot.project.name,
  ]);

  // Memoize SVG data URL so zoom/pan never re-encodes a multi-hundred-KB SVG string per frame
  const experionSvgDataUrl = useMemo(() => {
    if (!experionPreview) return null;
    return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(experionPreview.svg)}`;
  }, [experionPreview]);

  // Only jump PDF page when selectedIndex itself changes (never snap back during OCR/PDF.js augmentation)
  useEffect(() => {
    if (sourcePreview.kind !== "pdf_document" || selectedIndex === null) return;
    const item = previewItemsRef.current.find((i) => i.index === selectedIndex);
    if (item?.page && item.page >= 1 && item.page <= sourcePreview.page_count) {
      setPdfPage(item.page);
    }
  }, [selectedIndex, sourcePreview]);

  // Load PDF document via offline bundled pdfjs-dist whenever a PDF is opened
  useEffect(() => {
    if (sourcePreview.kind !== "pdf_document") {
      setPdfDoc((prev) => {
        if (prev) void prev.destroy();
        return null;
      });
      setPdfPageDims(null);
      return;
    }

    let cancelled = false;
    setPdfRendering(true);
    setPdfError(null);

    const loadingTask = pdfjsLib.getDocument({
      data: base64ToUint8Array(sourcePreview.pdf_base64),
    });

    loadingTask.promise
      .then((doc) => {
        if (cancelled) {
          void doc.destroy();
          return;
        }
        setPdfDoc((prev) => {
          if (prev) void prev.destroy();
          return doc;
        });
        setPdfPage(1);
      })
      .catch((err: unknown) => {
        if (!cancelled) {
          setPdfError(String(err));
          setPdfRendering(false);
        }
      });

    return () => {
      cancelled = true;
      void loadingTask.destroy();
    };
  }, [sourcePreview]);

  // Render active PDF page onto HiDPI canvas
  useEffect(() => {
    if (sourcePreview.kind !== "pdf_document" || viewMode === "experion4k") return;
    const canvas = pdfCanvasRef.current;
    if (!pdfDoc || !canvas) return;

    let cancelled = false;
    let renderTask: pdfjsLib.RenderTask | null = null;
    setPdfRendering(true);

    void pdfDoc
      .getPage(Math.min(Math.max(1, pdfPage), pdfDoc.numPages))
      .then((page) => {
        if (cancelled) return;
        const baseViewport = page.getViewport({ scale: 1 });
        setPdfPageDims([baseViewport.width, baseViewport.height]);
        const maxDim = Math.max(baseViewport.width, baseViewport.height);
        const renderScale = Math.min(2.5, Math.max(1.25, 2200 / maxDim));
        const hiViewport = page.getViewport({ scale: renderScale });

        canvas.width = Math.round(hiViewport.width);
        canvas.height = Math.round(hiViewport.height);
        const ctx = canvas.getContext("2d");
        if (!ctx) return;
        ctx.fillStyle = "#ffffff";
        ctx.fillRect(0, 0, canvas.width, canvas.height);

        renderTask = page.render({
          canvasContext: ctx,
          viewport: hiViewport,
          canvas,
        });
        return renderTask.promise;
      })
      .then(() => {
        if (!cancelled) setPdfRendering(false);
      })
      .catch((err: unknown) => {
        if (!cancelled && String(err).indexOf("RenderingCancelledException") === -1) {
          setPdfError(String(err));
          setPdfRendering(false);
        }
      });

    return () => {
      cancelled = true;
      if (renderTask) renderTask.cancel();
    };
  }, [sourcePreview.kind, pdfDoc, pdfPage, viewMode]);

  // Compute exact document dimensions for the unified coordinate container
  const docSize = useMemo<[number, number]>(() => {
    if (sourcePreview.kind === "pdf_document") {
      if (pdfPageDims) return pdfPageDims;
      return sourcePreview.pages[pdfPage - 1] ?? [842, 595];
    }
    if (sourcePreview.kind === "raster_image") {
      return [sourcePreview.width, sourcePreview.height];
    }
    if (sourcePreview.kind === "cad_vector") {
      return [sourcePreview.width, sourcePreview.height];
    }
    return [preview.width || 1200, preview.height || 720];
  }, [sourcePreview, pdfPage, pdfPageDims, preview.width, preview.height]);

  const [docW, docH] = docSize;

  const visibleItems = useMemo(() => {
    return preview.items.filter((item) => {
      if (hiddenLayers[item.layer]) return false;
      if (sourcePreview.kind === "pdf_document") {
        if (item.occurrences && item.occurrences.length > 0) {
          return item.occurrences.some((occ) => occ.page === pdfPage);
        }
        if (item.page !== null) {
          return item.page === pdfPage;
        }
      }
      return true;
    });
  }, [preview.items, hiddenLayers, sourcePreview.kind, pdfPage]);

  const pdfDiag = preview.pdf_diagnostics ?? null;
  const hasPdfDiagWarning =
    Boolean(pdfDiag) &&
    ((pdfDiag?.hybrid_outlined_pages.length ?? 0) > 0 ||
      (pdfDiag?.outlined_pages.length ?? 0) > 0 ||
      (pdfDiag?.scanned_pages.length ?? 0) > 0);

  const runTiledOcr = useCallback(
    async (
      docOverride?: pdfjsLib.PDFDocumentProxy | null,
      targetPages?: number[],
      silentIfZero = false
    ) => {
      const activeDoc = docOverride ?? pdfDoc;
      if (!activeDoc || !isTauriRuntime()) return;
      setOcrBusy(true);
      setOcrProgress(tr(lang, "Preparando tiles HD para OCR…", "Preparing HD tiles for OCR…"));
      try {
        const pages =
          targetPages && targetPages.length > 0
            ? targetPages
            : [Math.min(Math.max(1, pdfPage), activeDoc.numPages)];
        const tiles = await renderPdfPagesToOcrTiles(activeDoc, pages, (done, total) => {
          setOcrProgress(
            tr(
              lang,
              `Renderizando recorte OCR ${done}/${total}…`,
              `Rendering OCR tile ${done}/${total}…`
            )
          );
        });
        if (tiles.length === 0) return;
        setOcrProgress(
          tr(
            lang,
            `Reconhecendo texto em ${tiles.length} recortes…`,
            `Recognizing text across ${tiles.length} tiles…`
          )
        );
        const res = await api.ocrPdfTiles(tiles);
        if (res.added_tags > 0) {
          onSnapshotUpdated(res.snapshot, {
            kind: "success",
            text: tr(
              lang,
              `OCR (${res.engine}): +${res.added_tags} tag(s) identificado(s) (${res.total_tags} no total).`,
              `OCR (${res.engine}): +${res.added_tags} tag(s) detected (${res.total_tags} total).`
            ),
          });
        } else if (!silentIfZero) {
          onSnapshotUpdated(res.snapshot, {
            kind: "info",
            text: tr(
              lang,
              `OCR (${res.engine}) concluído (${res.source_words} palavras lidas, nenhum novo tag adicional).`,
              `OCR (${res.engine}) completed (${res.source_words} words read, no additional new tags).`
            ),
          });
        }
      } catch (err) {
        if (!silentIfZero) {
          onNotify("error", String(err));
        }
      } finally {
        setOcrBusy(false);
        setOcrProgress(null);
      }
    },
    [pdfDoc, pdfPage, lang, onSnapshotUpdated, onNotify]
  );

  // Keep latest callbacks/metadata in a ref so calling onSnapshotUpdated after Stage 1 (PDF.js)
  // does not re-trigger and cancel Stage 2 (automatic tiled OCR) for the same source revision.
  const autoAugmentCtxRef = useRef({
    snapshot,
    hasPdfDiagWarning,
    pdfDiag,
    lang,
    onSnapshotUpdated,
    runTiledOcr,
  });
  autoAugmentCtxRef.current = {
    snapshot,
    hasPdfDiagWarning,
    pdfDiag,
    lang,
    onSnapshotUpdated,
    runTiledOcr,
  };

  // Automatic 2-stage augmentation when a PDF opens:
  // 1) PDF.js text + annotation layer (catches Form XObjects, CID/ToUnicode, indirect /Annots)
  // 2) Automatic offline tiled OCR on Windows 10/11 when outlined SHX / scanned / sparse tags detected
  useEffect(() => {
    if (
      sourcePreview.kind !== "pdf_document" ||
      !pdfDoc ||
      !isTauriRuntime() ||
      augmentedRevisionRef.current === snapshot.source_revision
    ) {
      return;
    }
    augmentedRevisionRef.current = snapshot.source_revision;
    let cancelled = false;

    void (async () => {
      let totalTagsAfterVector = autoAugmentCtxRef.current.snapshot.project.instruments.length;
      try {
        const pages = await extractPdfJsPages(pdfDoc);
        if (cancelled) return;
        const wordCount = pages.reduce((acc, p) => acc + p.words.length, 0);
        if (wordCount > 0) {
          const res = await api.augmentPdfFromWords(pages, "PDF.js");
          if (cancelled) return;
          totalTagsAfterVector = res.total_tags;
          if (res.added_tags > 0) {
            const { lang: curLang, onSnapshotUpdated: emitSnapshot } = autoAugmentCtxRef.current;
            emitSnapshot(res.snapshot, {
              kind: "success",
              text: tr(
                curLang,
                `Camada vetorial PDF.js: +${res.added_tags} tag(s) recuperado(s) (${res.total_tags} no total).`,
                `PDF.js vector layer: +${res.added_tags} tag(s) recovered (${res.total_tags} total).`
              ),
            });
          }
        }
      } catch {
        // Proceed to OCR evaluation even if PDF.js extraction fails
      }

      if (cancelled) return;
      const {
        snapshot: curSnapshot,
        hasPdfDiagWarning: curHasWarn,
        pdfDiag: curDiag,
        runTiledOcr: runOcr,
      } = autoAugmentCtxRef.current;
      const needsAutoOcr = curSnapshot.ocr_enabled && (curHasWarn || totalTagsAfterVector < 5);
      if (needsAutoOcr) {
        const diagPages = [
          ...(curDiag?.hybrid_outlined_pages ?? []),
          ...(curDiag?.outlined_pages ?? []),
          ...(curDiag?.scanned_pages ?? []),
        ];
        const uniquePages = Array.from(new Set(diagPages)).slice(0, 3);
        const targetPages =
          uniquePages.length > 0
            ? uniquePages
            : Array.from({ length: Math.min(2, pdfDoc.numPages) }, (_, i) => i + 1);
        await runOcr(pdfDoc, targetPages, true);
      }
    })();

    return () => {
      cancelled = true;
    };
  }, [sourcePreview.kind, pdfDoc, snapshot.source_revision]);

  const selected =
    selectedIndex !== null ? snapshot.project.instruments[selectedIndex] ?? null : null;

  const hasAnything = hasSource || preview.items.length > 0 || snapshot.has_experion_model;

  const toggleLayer = (layer: string) => {
    setHiddenLayers((prev) => ({ ...prev, [layer]: !prev[layer] }));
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

  if (!hasAnything && viewMode !== "experion4k") {
    return (
      <div className="flex h-full flex-col items-center justify-center p-8 text-center">
        <div className="flex h-14 w-14 items-center justify-center rounded-2xl bg-slate-200/70 text-slate-500 dark:bg-slate-800 dark:text-slate-400">
          <Eye className="h-6 w-6" />
        </div>
        <h2 className="mt-4 text-base font-semibold text-slate-900 dark:text-slate-100">
          {tr(lang, "Nenhum arquivo aberto na prévia", "No file loaded in preview")}
        </h2>
        <p className="mt-1 max-w-md text-xs text-slate-500 dark:text-slate-400">
          {tr(
            lang,
            "Arraste ou selecione um PDF, DXF, DWG ou imagem P&ID para visualizar o arquivo original com os tags sobrepostos, ou carregue a fixture golden PBE-1210B.",
            "Drag or choose a PDF, DXF, DWG, or P&ID image to view the original document with overlaid tags, or load the golden PBE-1210B fixture."
          )}
        </p>
        <div className="mt-5 flex flex-wrap items-center justify-center gap-2.5">
          <button
            type="button"
            onClick={() => onNavigate("import")}
            className="inline-flex items-center gap-1.5 rounded-lg bg-sky-600 px-4 py-2 text-xs font-semibold text-white transition hover:bg-sky-500"
          >
            {tr(lang, "Abrir arquivo", "Open file")}
            <ArrowRight className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            onClick={() => {
              void onLoadPbeDemo().then(() => setViewMode("experion4k"));
            }}
            className="inline-flex items-center gap-1.5 rounded-lg border border-slate-300 bg-white px-4 py-2 text-xs font-semibold text-slate-700 transition hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-900 dark:text-slate-200 dark:hover:bg-slate-800"
          >
            <Sparkles className="h-3.5 w-3.5 text-amber-500" />
            {tr(lang, "Preview Experion 4K (PBE-1210B)", "Experion 4K Preview (PBE-1210B)")}
          </button>
        </div>
      </div>
    );
  }

  // Scale marker size proportionally to document size so markers stay readable on A0 PDFs & 4K scans
  const markerScale = Math.max(0.55, Math.min(2.4, Math.max(docW, docH) / 1100));
  const isExperionMode = viewMode === "experion4k";
  const showSourceLayer = hasSource && !isExperionMode;
  const showOverlayLayer = viewMode === "overlay" && hasSource;

  const residualOverlaps = experionPreview?.layout_audit.residual_overlaps ?? [];
  const hasOverlaps = residualOverlaps.length > 0;

  const sourceBadge =
    sourcePreview.kind === "pdf_document"
      ? { icon: FileText, label: `PDF · ${sourcePreview.file_name}` }
      : sourcePreview.kind === "cad_vector"
        ? {
            icon: FileCode2,
            label: `CAD · ${sourcePreview.file_name} (${sourcePreview.entity_count} ${tr(lang, "entidades", "entities")})`,
          }
        : sourcePreview.kind === "raster_image"
          ? {
              icon: FileImage,
              label: `${sourcePreview.file_name} (${sourcePreview.width}×${sourcePreview.height})`,
            }
          : null;

  return (
    <div className="flex h-full flex-col overflow-hidden">
      {/* Toolbar */}
      <div className="flex flex-wrap items-center justify-between gap-2.5 border-b border-slate-200 bg-white px-4 py-2.5 dark:border-slate-800/80 dark:bg-[#0f1623]">
        <div className="flex flex-wrap items-center gap-2">
          {/* Zoom Controls */}
          <div className="inline-flex items-center rounded-lg border border-slate-200 bg-slate-50 p-0.5 dark:border-slate-700 dark:bg-slate-900">
            <button
              type="button"
              onClick={() => setZoom((z) => Math.max(0.25, Number((z / 1.25).toFixed(2))))}
              className="rounded p-1.5 text-slate-600 hover:bg-white dark:text-slate-300 dark:hover:bg-slate-800"
              title="Zoom -"
            >
              <ZoomOut className="h-3.5 w-3.5" />
            </button>
            <span className="font-mono-tech min-w-[3rem] text-center text-[11px] font-semibold text-slate-700 dark:text-slate-200">
              {Math.round(zoom * 100)}%
            </span>
            <button
              type="button"
              onClick={() => setZoom((z) => Math.min(8, Number((z * 1.25).toFixed(2))))}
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

          {/* View Mode Switcher (Original + Tags / Original Only / Experion 4K PI Vision) */}
          <div className="inline-flex items-center rounded-lg bg-slate-100 p-0.5 text-[11px] dark:bg-slate-900">
            {(
              [
                ...(hasSource
                  ? ([
                      ["overlay", tr(lang, "Original + Tags", "Original + Tags")],
                      ["source", tr(lang, "Somente Original", "Original Only")],
                    ] as Array<[ViewMode, string]>)
                  : []),
                ["experion4k", tr(lang, "Experion 4K (PI Vision)", "Experion 4K (PI Vision)")],
              ] as Array<[ViewMode, string]>
            ).map(([mode, label]) => (
              <button
                key={mode}
                type="button"
                onClick={() => setViewMode(mode)}
                className={`rounded-md px-2.5 py-1 font-medium transition ${
                  viewMode === mode
                    ? "bg-white text-slate-900 shadow-xs dark:bg-slate-800 dark:text-slate-100"
                    : "text-slate-500 hover:text-slate-800 dark:text-slate-400"
                }`}
              >
                {label}
              </button>
            ))}
          </div>

          {/* Experion 4K PI Vision Audit & Overlay Controls */}
          {isExperionMode && (
            <>
              <label className="inline-flex cursor-pointer items-center gap-1.5 rounded-md border border-slate-200 bg-slate-50 px-2 py-1 text-[11px] font-medium text-slate-700 dark:border-slate-700 dark:bg-slate-900 dark:text-slate-200">
                <input
                  type="checkbox"
                  checked={experionAcceptedOnly}
                  onChange={(e) => setExperionAcceptedOnly(e.target.checked)}
                  className="h-3.5 w-3.5 rounded accent-sky-500"
                />
                {tr(lang, "Somente aceitos", "Accepted only")}
              </label>

              {experionPreview && (
                <>
                  <button
                    type="button"
                    onClick={() => setShowOverlayGuides((v) => !v)}
                    className={`inline-flex items-center gap-1.5 rounded-md border px-2.5 py-1 text-[11px] font-semibold transition ${
                      showOverlayGuides
                        ? "border-sky-500 bg-sky-500/15 text-sky-700 dark:text-sky-300"
                        : "border-slate-200 bg-slate-50 text-slate-600 hover:bg-slate-100 dark:border-slate-700 dark:bg-slate-900 dark:text-slate-300"
                    }`}
                    title={tr(
                      lang,
                      "Destacar caixas vazias onde o AVEVA PI Vision posicionará os valores dinâmicos",
                      "Highlight empty PV/status slots where AVEVA PI Vision places live dynamic symbols"
                    )}
                  >
                    <Crosshair className="h-3.5 w-3.5" />
                    {tr(lang, "Guias PI Vision", "PI Vision Guides")}
                  </button>

                  <button
                    type="button"
                    onClick={() => {
                      if (hasOverlaps) setShowOverlapDetails((v) => !v);
                    }}
                    className={`inline-flex items-center gap-1.5 rounded-md px-2.5 py-1 font-mono-tech text-[11px] font-semibold ${
                      hasOverlaps
                        ? "cursor-pointer bg-amber-500/20 text-amber-800 hover:bg-amber-500/30 dark:text-amber-300"
                        : "cursor-default bg-emerald-500/15 text-emerald-700 dark:text-emerald-300"
                    }`}
                  >
                    {experionPreview.overlay_manifest.canvas_width}×
                    {experionPreview.overlay_manifest.canvas_height} ·{" "}
                    {experionPreview.overlay_manifest.overlays.length} overlays ·{" "}
                    {residualOverlaps.length} {tr(lang, "colisões", "overlaps")}
                  </button>
                </>
              )}
            </>
          )}

          {/* Opacity Slider when Original is visible */}
          {showSourceLayer && (
            <label className="hidden items-center gap-1.5 text-[11px] text-slate-500 xl:inline-flex dark:text-slate-400">
              <span>{tr(lang, "Fundo", "Backdrop")}</span>
              <input
                type="range"
                min={15}
                max={100}
                value={Math.round(backdropOpacity * 100)}
                onChange={(e) => setBackdropOpacity(Number(e.target.value) / 100)}
                className="w-20 accent-sky-500"
              />
            </label>
          )}

          {/* Multi-Page PDF Navigator (hidden in Experion 4K mode) */}
          {!isExperionMode &&
            sourcePreview.kind === "pdf_document" &&
            sourcePreview.page_count > 1 && (
              <div className="inline-flex items-center gap-1 rounded-lg border border-slate-200 bg-slate-50 px-1.5 py-0.5 text-[11px] dark:border-slate-700 dark:bg-slate-900">
                <button
                  type="button"
                  disabled={pdfPage <= 1}
                  onClick={() => setPdfPage((p) => Math.max(1, p - 1))}
                  className="rounded p-1 hover:bg-white disabled:opacity-35 dark:hover:bg-slate-800"
                >
                  <ChevronLeft className="h-3.5 w-3.5" />
                </button>
                <span className="font-mono-tech px-1 font-semibold">
                  {tr(lang, "Pág.", "Page")} {pdfPage}/{sourcePreview.page_count}
                </span>
                <button
                  type="button"
                  disabled={pdfPage >= sourcePreview.page_count}
                  onClick={() => setPdfPage((p) => Math.min(sourcePreview.page_count, p + 1))}
                  className="rounded p-1 hover:bg-white disabled:opacity-35 dark:hover:bg-slate-800"
                >
                  <ChevronRight className="h-3.5 w-3.5" />
                </button>
              </div>
            )}
        </div>

        <div className="flex items-center gap-2">
          {!isExperionMode && sourcePreview.kind === "pdf_document" && pdfDoc && (
            <button
              type="button"
              disabled={ocrBusy}
              onClick={() => void runTiledOcr(pdfDoc, [pdfPage], false)}
              className="inline-flex items-center gap-1.5 rounded-lg border border-sky-500/40 bg-sky-500/10 px-2.5 py-1.5 text-xs font-semibold text-sky-700 transition hover:bg-sky-500/20 disabled:opacity-60 dark:text-sky-300"
              title={tr(
                lang,
                "Executa OCR nativo em alta resolução (recortes sobrepostos) na página atual para ler texto CAD SHX traçado ou escaneado",
                "Run high-resolution tiled native OCR on the current page to read outlined CAD SHX or scanned text"
              )}
            >
              {ocrBusy ? (
                <Loader2 className="h-3.5 w-3.5 animate-spin" />
              ) : (
                <ScanText className="h-3.5 w-3.5" />
              )}
              <span>
                {ocrBusy && ocrProgress ? ocrProgress : tr(lang, "Ler via OCR", "Run OCR")}
              </span>
            </button>
          )}

          {!isExperionMode && sourceBadge && (
            <span className="hidden items-center gap-1.5 rounded-md bg-slate-100 px-2.5 py-1 font-mono-tech text-[11px] text-slate-600 lg:inline-flex dark:bg-slate-800/80 dark:text-slate-300">
              <sourceBadge.icon className="h-3.5 w-3.5 text-sky-500" />
              <span className="max-w-52 truncate">{sourceBadge.label}</span>
            </span>
          )}

          <button
            type="button"
            onClick={() => onNavigate("export")}
            className="inline-flex items-center gap-1.5 rounded-lg bg-emerald-600 px-3 py-1.5 text-xs font-semibold text-white transition hover:bg-emerald-500"
          >
            {tr(lang, "Exportar", "Export")}
            <ArrowRight className="h-3.5 w-3.5" />
          </button>
        </div>
      </div>

      {/* Golden Demo Banner in Experion 4K Mode */}
      {isExperionMode && experionPreview?.is_golden_demo && !snapshot.has_experion_model && (
        <div className="flex items-center justify-between gap-3 border-b border-sky-500/30 bg-sky-500/10 px-4 py-1.5 text-xs text-sky-900 dark:text-sky-200">
          <div className="flex items-center gap-2">
            <Sparkles className="h-3.5 w-3.5 shrink-0 text-amber-500" />
            <span>
              {tr(
                lang,
                "Exibindo demonstração de referência Honeywell Experion PKS (PBE-1210B). Importe seu próprio P&ID para gerar sua tela.",
                "Showing Honeywell Experion PKS reference demonstration (PBE-1210B). Import your own P&ID to generate your screen."
              )}
            </span>
          </div>
          <button
            type="button"
            onClick={() => onNavigate("import")}
            className="shrink-0 font-semibold text-sky-700 hover:underline dark:text-sky-300"
          >
            {tr(lang, "Importar P&ID", "Import P&ID")}
          </button>
        </div>
      )}

      {/* Expandable Residual Overlap Auditor Drawer */}
      {isExperionMode && showOverlapDetails && hasOverlaps && (
        <div className="border-b border-amber-500/30 bg-amber-500/10 px-4 py-2 text-xs text-amber-900 dark:text-amber-200">
          <div className="flex items-center justify-between">
            <span className="font-semibold">
              {tr(
                lang,
                `Auditoria de colisões residuais (${residualOverlaps.length}):`,
                `Residual overlap audit (${residualOverlaps.length}):`
              )}
            </span>
            <button
              type="button"
              onClick={() => setShowOverlapDetails(false)}
              className="rounded p-0.5 hover:bg-amber-500/20"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
          <div className="mt-1.5 flex max-h-24 flex-wrap gap-1.5 overflow-y-auto font-mono-tech text-[11px]">
            {residualOverlaps.map((ov, idx) => (
              <span
                key={idx}
                className="rounded border border-amber-500/30 bg-white/70 px-2 py-0.5 dark:bg-slate-900/70"
              >
                {ov.a_id} ∩ {ov.b_id} ({Math.round(ov.area_px2)} px²)
              </span>
            ))}
          </div>
        </div>
      )}

      {/* Layer Chips Strip (only when multiple layers exist in Original + Tags view) */}
      {preview.layers.length > 1 && showOverlayLayer && (
        <div className="flex flex-wrap items-center gap-1.5 border-b border-slate-200 bg-slate-50/80 px-4 py-1.5 text-[11px] dark:border-slate-800/80 dark:bg-[#0d1420]">
          <Layers className="h-3.5 w-3.5 text-slate-400" />
          {preview.layers.map((layer) => {
            const hidden = Boolean(hiddenLayers[layer]);
            return (
              <button
                key={layer}
                type="button"
                onClick={() => toggleLayer(layer)}
                className={`rounded border px-2 py-0.5 font-medium transition ${
                  hidden
                    ? "border-slate-200 text-slate-400 line-through dark:border-slate-800"
                    : "border-slate-300 bg-white text-slate-700 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-200"
                }`}
              >
                {layer}
              </button>
            );
          })}
        </div>
      )}

      {/* Hybrid SHX / Outlined / Scanned PDF Diagnostic Banner */}
      {!isExperionMode && hasPdfDiagWarning && pdfDiag && !dismissDiagBanner && (
        <div className="flex items-start justify-between gap-3 border-b border-amber-500/30 bg-amber-500/10 px-4 py-2 text-xs text-amber-900 dark:text-amber-200">
          <div className="flex items-start gap-2.5">
            <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-amber-500" />
            <div>
              <p className="font-semibold">
                {pdfDiag.hybrid_outlined_pages.length > 0
                  ? tr(
                      lang,
                      `PDF híbrido CAD detectado (${pdfDiag.text_words + pdfDiag.annotation_words} palavras textuais · ${pdfDiag.short_paths.toLocaleString()} traços vetoriais curtos)`,
                      `Hybrid CAD PDF detected (${pdfDiag.text_words + pdfDiag.annotation_words} text words · ${pdfDiag.short_paths.toLocaleString()} short vector strokes)`
                    )
                  : pdfDiag.outlined_pages.length > 0
                    ? tr(
                        lang,
                        `Texto traçado em curvas detectado (${pdfDiag.short_paths.toLocaleString()} traços vetoriais curtos)`,
                        `Outlined vector text detected (${pdfDiag.short_paths.toLocaleString()} short vector strokes)`
                      )
                    : tr(
                        lang,
                        "Página escaneada / imagem detectada neste PDF",
                        "Scanned / image page detected in this PDF"
                      )}
              </p>
              <p className="mt-0.5 text-[11px] opacity-90">
                {tr(
                  lang,
                  "Parte dos instrumentos foi desenhada em fonte CAD SHX convertida em curvas (sem camada de texto pesquisável). Clique em «Ler via OCR» para extrair automaticamente os tags em alta resolução, ou importe o DXF/DWG original.",
                  "Part of the instrument text was plotted as outlined CAD SHX vector strokes without searchable text. Click 'Run OCR' to extract tags in high resolution, or import the original DXF/DWG."
                )}
              </p>
            </div>
          </div>
          <div className="flex shrink-0 items-center gap-1.5">
            {pdfDoc && (
              <button
                type="button"
                disabled={ocrBusy}
                onClick={() => void runTiledOcr(pdfDoc, [pdfPage], false)}
                className="inline-flex items-center gap-1.5 rounded-md bg-amber-600 px-2.5 py-1 text-[11px] font-semibold text-white transition hover:bg-amber-500 disabled:opacity-60"
              >
                {ocrBusy ? (
                  <Loader2 className="h-3 w-3 animate-spin" />
                ) : (
                  <ScanText className="h-3 w-3" />
                )}
                {ocrBusy
                  ? tr(lang, "Processando OCR…", "Running OCR…")
                  : tr(lang, "Ler via OCR", "Run OCR")}
              </button>
            )}
            <button
              type="button"
              onClick={() => setDismissDiagBanner(true)}
              className="rounded p-1 text-amber-700 hover:bg-amber-500/20 dark:text-amber-300"
              title={tr(lang, "Fechar aviso", "Dismiss notice")}
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
        </div>
      )}

      {/* Interactive Document + Overlay Viewport */}
      <div
        ref={viewportRef}
        onMouseDown={handleMouseDown}
        onMouseMove={handleMouseMove}
        onMouseUp={handleMouseUp}
        onMouseLeave={handleMouseUp}
        className={`relative flex flex-1 items-center justify-center overflow-hidden select-none ${
          dragging ? "cursor-grabbing" : "cursor-grab"
        } ${dark ? "bg-[#0a0f18]" : "bg-[#dde3ea]"}`}
      >
        {/* Unified Zoom/Pan Stage preserving exact aspect ratio of the document */}
        <div
          style={{
            transform: `translate(${pan.x}px, ${pan.y}px) scale(${zoom})`,
            transformOrigin: "center center",
            aspectRatio: isExperionMode ? "16 / 9" : `${docW} / ${docH}`,
          }}
          className={`relative shadow-2xl ${
            isExperionMode ? "h-full max-h-[92%] w-full max-w-[94%]" : "max-h-[92%] max-w-[94%]"
          }`}
        >
          {/* 0. Native 4K Honeywell Experion PKS / ISA-101 Static PI Vision SVG */}
          {isExperionMode && (
            <div className="relative flex h-full w-full items-center justify-center rounded bg-[#C0C0C0]">
              {experionLoading ? (
                <div className="rounded-lg bg-slate-900/80 px-4 py-2 text-xs font-semibold text-white">
                  {tr(lang, "Gerando SVG 4K Experion PKS...", "Generating Experion PKS 4K SVG...")}
                </div>
              ) : experionPreview && experionSvgDataUrl ? (
                <>
                  <img
                    src={experionSvgDataUrl}
                    alt="Experion PKS 4K HMI"
                    draggable={false}
                    className="block h-full w-full rounded object-contain"
                  />
                  {/* Optional PI Vision Overlay Guide Boxes */}
                  {showOverlayGuides && (
                    <svg
                      viewBox={`0 0 ${experionPreview.overlay_manifest.canvas_width} ${experionPreview.overlay_manifest.canvas_height}`}
                      className="pointer-events-none absolute inset-0 h-full w-full"
                    >
                      {experionPreview.overlay_manifest.overlays.map((ov, idx) => (
                        <g key={`${ov.tag}-${idx}`}>
                          <rect
                            x={ov.x}
                            y={ov.y}
                            width={ov.width}
                            height={ov.height}
                            fill="#0284c7"
                            fillOpacity={0.14}
                            stroke="#0284c7"
                            strokeWidth={3}
                            strokeDasharray="10 6"
                          />
                          <text
                            x={ov.x + 6}
                            y={ov.y + ov.height - 6}
                            fontSize={16}
                            fontWeight="700"
                            fontFamily="ui-monospace, monospace"
                            fill="#0369a1"
                          >
                            PI ({ov.pi_vision_x},{ov.pi_vision_y})
                          </text>
                        </g>
                      ))}
                    </svg>
                  )}
                </>
              ) : experionError ? (
                <div className="max-w-lg rounded-lg bg-red-950/90 px-4 py-2 text-xs text-red-100">
                  {tr(lang, "Erro ao gerar SVG 4K: ", "Failed to generate 4K SVG: ")}
                  {experionError}
                </div>
              ) : (
                <div className="rounded-lg bg-slate-900/80 px-4 py-2 text-xs text-slate-200">
                  {tr(
                    lang,
                    "Execute no app desktop Tauri para visualizar o SVG 4K gerado pelo motor Rust.",
                    "Run inside the Tauri desktop app to preview the Rust-generated 4K SVG."
                  )}
                </div>
              )}
            </div>
          )}

          {/* 1. PDF Original Backdrop (offline pdfjs-dist HiDPI Canvas) */}
          {sourcePreview.kind === "pdf_document" && showSourceLayer && (
            <canvas
              ref={pdfCanvasRef}
              style={{ opacity: backdropOpacity }}
              className="block h-full w-full rounded bg-white"
            />
          )}

          {/* 2. Raster Image Original Backdrop (PNG / JPG / WebP / converted TIFF & BMP) */}
          {sourcePreview.kind === "raster_image" && showSourceLayer && (
            <img
              src={`data:${sourcePreview.mime};base64,${sourcePreview.data_base64}`}
              alt={sourcePreview.file_name}
              draggable={false}
              style={{ opacity: backdropOpacity }}
              className="block h-full w-full rounded bg-white object-contain"
            />
          )}

          {/* 3. Unified SVG Layer: CAD Vector Backdrop + Interactive Instrument Overlay */}
          {!isExperionMode && (
            <svg
              viewBox={`0 0 ${docW} ${docH}`}
              className={`${
                (sourcePreview.kind === "pdf_document" || sourcePreview.kind === "raster_image") &&
                showSourceLayer
                  ? "absolute inset-0 h-full w-full"
                  : "block h-full w-full rounded"
              }`}
            >
              {/* Neutral backdrop for CAD Vector */}
              {sourcePreview.kind === "cad_vector" && (
                <rect
                  x="0"
                  y="0"
                  width={docW}
                  height={docH}
                  fill={dark ? "#111927" : "#f8fafc"}
                  stroke={dark ? "#263245" : "#cbd5e1"}
                  strokeWidth={Math.max(1, markerScale)}
                />
              )}

              {/* Real CAD Vector Geometry (DXF / DWG lines, polylines, circles, labels) */}
              {sourcePreview.kind === "cad_vector" && showSourceLayer && (
                <g opacity={backdropOpacity}>
                  {sourcePreview.lines_path && (
                    <path
                      d={sourcePreview.lines_path}
                      fill="none"
                      stroke={dark ? "#7dd3fc" : "#1e293b"}
                      strokeWidth={0.9 * markerScale}
                      strokeLinecap="round"
                      strokeLinejoin="round"
                      opacity={dark ? 0.72 : 0.85}
                    />
                  )}
                  {sourcePreview.circles.map(([cx, cy, r], idx) => (
                    <circle
                      key={idx}
                      cx={cx}
                      cy={cy}
                      r={r}
                      fill="none"
                      stroke={dark ? "#94a3b8" : "#334155"}
                      strokeWidth={0.85 * markerScale}
                      opacity={0.8}
                    />
                  ))}
                  {sourcePreview.texts.map((t, idx) => (
                    <text
                      key={idx}
                      x={t.x}
                      y={t.y}
                      fontSize={7 * markerScale}
                      fontFamily="ui-monospace, monospace"
                      fill={dark ? "#94a3b8" : "#475569"}
                      opacity={0.75}
                    >
                      {t.text}
                    </text>
                  ))}
                </g>
              )}

              {/* Interactive Detected Instrument Overlay */}
              {showOverlayLayer &&
                visibleItems.map((item) => {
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

                  const pageBoxes: [number, number, number, number][] =
                    item.occurrences && item.occurrences.length > 0
                      ? item.occurrences
                          .filter(
                            (occ) => sourcePreview.kind !== "pdf_document" || occ.page === pdfPage
                          )
                          .map((occ) => occ.bbox)
                      : item.bbox
                        ? [item.bbox]
                        : [];

                  if (
                    pageBoxes.length > 0 &&
                    (sourcePreview.kind === "pdf_document" || sourcePreview.kind === "raster_image")
                  ) {
                    const pad = 2.5 * markerScale;
                    return (
                      <g
                        key={`${item.tag}-${item.index}`}
                        data-bubble="true"
                        onClick={(e) => {
                          e.stopPropagation();
                          onSelectIndex(item.index);
                        }}
                        className="cursor-pointer"
                      >
                        {pageBoxes.map(([x0, y0, x1, y1], occIdx) => {
                          const bw = Math.max(12, x1 - x0);
                          const bh = Math.max(10, y1 - y0);
                          return (
                            <g key={occIdx}>
                              <rect
                                x={x0 - pad}
                                y={y0 - pad}
                                width={bw + pad * 2}
                                height={bh + pad * 2}
                                rx={3 * markerScale}
                                fill={strokeColor}
                                fillOpacity={isSelected ? 0.3 : 0.16}
                                stroke={isSelected ? "#38bdf8" : strokeColor}
                                strokeWidth={(isSelected ? 2.4 : 1.3) * markerScale}
                              />
                              <g
                                transform={`translate(${x0 - pad}, ${Math.max(12, y0 - pad - 11 * markerScale)})`}
                              >
                                <rect
                                  x="0"
                                  y="0"
                                  width={
                                    Math.max(
                                      44,
                                      (displayLabel.length +
                                        (item.unit ? item.unit.length + 3 : 0)) *
                                        5.2
                                    ) * markerScale
                                  }
                                  height={10.5 * markerScale}
                                  rx={2.5 * markerScale}
                                  fill="#0f172a"
                                  fillOpacity={occIdx === 0 ? "0.88" : "0.74"}
                                  stroke={strokeColor}
                                  strokeWidth={0.7 * markerScale}
                                />
                                <text
                                  x={3 * markerScale}
                                  y={7.6 * markerScale}
                                  fontSize={6.8 * markerScale}
                                  fontWeight="700"
                                  fontFamily="ui-monospace, monospace"
                                  fill="#f8fafc"
                                >
                                  {displayLabel}
                                  {item.unit ? ` [${item.unit}]` : ""}
                                </text>
                              </g>
                            </g>
                          );
                        })}
                      </g>
                    );
                  }

                  // CAD Vector Marker Overlay
                  const r = 19 * markerScale;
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
                          r={r * 1.32}
                          fill="none"
                          stroke="#0284c7"
                          strokeWidth={1.6 * markerScale}
                          strokeDasharray={`${4 * markerScale} ${3 * markerScale}`}
                        />
                      )}
                      <circle
                        r={r}
                        fill={dark ? "#162033" : "#ffffff"}
                        fillOpacity={0.94}
                        stroke={isSelected ? "#0284c7" : strokeColor}
                        strokeWidth={(isSelected ? 2.2 : 1.5) * markerScale}
                      />
                      <line
                        x1={-r * 0.94}
                        y1="0"
                        x2={r * 0.94}
                        y2="0"
                        stroke={dark ? "#334155" : "#cbd5e1"}
                        strokeWidth={0.9 * markerScale}
                      />
                      <text
                        y={-3.5 * markerScale}
                        textAnchor="middle"
                        fontSize={7.8 * markerScale}
                        fontWeight="700"
                        fontFamily="ui-monospace, monospace"
                        fill={dark ? "#f1f5f9" : "#0f172a"}
                      >
                        {topPart.slice(0, 7)}
                      </text>
                      <text
                        y={9.2 * markerScale}
                        textAnchor="middle"
                        fontSize={6.8 * markerScale}
                        fontFamily="ui-monospace, monospace"
                        fill={dark ? "#94a3b8" : "#475569"}
                      >
                        {bottomPart.slice(0, 9)}
                      </text>
                      {item.unit && (
                        <g transform={`translate(0, ${r + 8 * markerScale})`}>
                          <rect
                            x={-22 * markerScale}
                            y={-6 * markerScale}
                            width={44 * markerScale}
                            height={11.5 * markerScale}
                            rx={3 * markerScale}
                            fill={dark ? "#0f172a" : "#e2e8f0"}
                            stroke={dark ? "#334155" : "#cbd5e1"}
                            strokeWidth={0.75 * markerScale}
                          />
                          <text
                            y={2.5 * markerScale}
                            textAnchor="middle"
                            fontSize={6.8 * markerScale}
                            fontFamily="ui-monospace, monospace"
                            fill={dark ? "#38bdf8" : "#0369a1"}
                          >
                            {item.unit.slice(0, 8)}
                          </text>
                        </g>
                      )}
                      {item.alarms_summary && (
                        <circle
                          cx={r * 0.78}
                          cy={-r * 0.78}
                          r={3.5 * markerScale}
                          fill="#f59e0b"
                        />
                      )}
                    </g>
                  );
                })}
            </svg>
          )}
        </div>

        {/* PDF Loading / Error Status */}
        {!isExperionMode && pdfRendering && (
          <div className="pointer-events-none absolute top-4 right-4 rounded-lg bg-slate-900/90 px-3 py-1.5 text-xs font-medium text-sky-300 shadow">
            {tr(lang, "Renderizando PDF…", "Rendering PDF…")}
          </div>
        )}
        {!isExperionMode && pdfError && (
          <div className="absolute top-4 right-4 max-w-sm rounded-lg border border-red-500/40 bg-red-950/90 px-3 py-2 text-xs text-red-100 shadow">
            {pdfError}
          </div>
        )}

        {/* Legend Pill */}
        {showOverlayLayer && preview.items.length > 0 && (
          <div className="pointer-events-none absolute left-4 top-4 flex items-center gap-3 rounded-lg border border-slate-300/60 bg-white/90 px-3 py-1.5 text-[11px] text-slate-600 shadow-xs backdrop-blur dark:border-slate-700/80 dark:bg-slate-900/90 dark:text-slate-300">
            <span className="flex items-center gap-1.5">
              <span className="h-2.5 w-2.5 rounded-full bg-emerald-500" />
              {tr(lang, "Pronto", "Ready")}
            </span>
            <span className="flex items-center gap-1.5">
              <span className="h-2.5 w-2.5 rounded-full bg-amber-500" />
              {tr(lang, "Revisar", "Review")}
            </span>
            <span className="flex items-center gap-1.5">
              <span className="h-2.5 w-2.5 rounded-full bg-red-500" />
              {tr(lang, "Rejeitado", "Rejected")}
            </span>
          </div>
        )}

        {/* Floating Selection Inspector (only in Original + Tags / Source view) */}
        {!isExperionMode && selected && selectedIndex !== null && (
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
                <span className="text-slate-600 dark:text-slate-300">· {selected.description}</span>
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
