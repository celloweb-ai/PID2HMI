import { useCallback, useEffect, useMemo, useRef, useState, type MouseEvent, type MutableRefObject } from "react";
import * as pdfjsLib from "pdfjs-dist";
import pdfWorkerUrl from "pdfjs-dist/build/pdf.worker.min.mjs?url";
import {
  AlertTriangle,
  ArrowRight,
  Check,
  ChevronLeft,
  ChevronRight,
  Columns2,
  Copy,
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
  Table2,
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
  augmentedRevisionsRef: MutableRefObject<Set<number>>;
  acceptedOnly: boolean;
  onSetAcceptedOnly: (v: boolean) => void;
  onUpdateInstrument: (input: UpdateInstrumentInput) => Promise<void>;
  onSnapshotUpdated: (
    snapshot: AppSnapshot,
    notice?: { kind: "info" | "success" | "error"; text: string }
  ) => void;
  onConfirmTopology?: () => Promise<void>;
  onConfirmPendingSafety?: () => Promise<void>;
  onNotify: (kind: "info" | "success" | "error", text: string) => void;
  onLoadSampleDemo: () => Promise<void>;
  onNavigate: (nav: ActiveNav) => void;
  dark: boolean;
  lang: Lang;
}

type ViewMode = "overlay" | "source" | "experion4k" | "side_by_side";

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
  augmentedRevisionsRef,
  acceptedOnly,
  onSetAcceptedOnly,
  onUpdateInstrument,
  onSnapshotUpdated,
  onConfirmTopology,
  onConfirmPendingSafety,
  onNotify,
  onLoadSampleDemo,
  onNavigate,
  dark,
  lang,
}: PreviewStepProps) {
  const { preview } = snapshot;
  const hasSource = sourcePreview.kind !== "none";
  const hasAnything = hasSource || preview.items.length > 0 || snapshot.has_experion_model;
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
  const [showOverlayGuides, setShowOverlayGuides] = useState(false);
  const [showOverlayTable, setShowOverlayTable] = useState(false);
  const [showOverlapDetails, setShowOverlapDetails] = useState(false);
  const [showQaDetails, setShowQaDetails] = useState(false);
  const [ocrBusy, setOcrBusy] = useState(false);
  const [ocrProgress, setOcrProgress] = useState<string | null>(null);

  const [pdfDoc, setPdfDoc] = useState<pdfjsLib.PDFDocumentProxy | null>(null);
  const pdfCanvasRef = useRef<HTMLCanvasElement | null>(null);
  const viewportRef = useRef<HTMLDivElement | null>(null);
  const previewItemsRef = useRef(preview.items);
  previewItemsRef.current = preview.items;
  const selectedIndexRef = useRef(selectedIndex);
  selectedIndexRef.current = selectedIndex;
  const sourceRevisionRef = useRef(snapshot.source_revision);
  sourceRevisionRef.current = snapshot.source_revision;
  const unmountedRef = useRef(false);
  const inFlightAugmentRevRef = useRef<number | null>(null);

  useEffect(() => {
    unmountedRef.current = false;
    return () => {
      unmountedRef.current = true;
    };
  }, []);

  // Normalize viewMode when source document disappears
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

  // Reset pan/zoom/page/banner and prefer overlay mode whenever a new source file arrives
  useEffect(() => {
    setZoom(1);
    setPan({ x: 0, y: 0 });
    setPdfPage(1);
    setPdfError(null);
    setDismissDiagBanner(false);
    setOcrProgress(null);
    setShowOverlapDetails(false);
    if (sourcePreview.kind !== "none") {
      setViewMode("overlay");
    }
  }, [snapshot.source_revision, sourcePreview.kind]);

  // Non-passive wheel listener so preventDefault works cleanly without browser warnings (AUD-H21)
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
  }, [hasAnything]);

  // Fetch live 4K Honeywell Experion PKS SVG when Experion 4K or Side-by-Side mode is active
  useEffect(() => {
    if ((viewMode !== "experion4k" && viewMode !== "side_by_side") || !isTauriRuntime()) return;
    if (!hasAnything) {
      setExperionPreview(null);
      setExperionError(null);
      setExperionLoading(false);
      return;
    }
    let cancelled = false;
    setExperionLoading(true);
    setExperionError(null);
    const timer = setTimeout(() => {
      void api
        .renderExperion4kPreview(acceptedOnly)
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
    hasAnything,
    acceptedOnly,
    snapshot.source_revision,
    snapshot.topology_confidence,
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
        if (prev) void prev.loadingTask.destroy().catch(() => {});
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
          void doc.loadingTask.destroy().catch(() => {});
          return;
        }
        setPdfDoc((prev) => {
          if (prev) void prev.loadingTask.destroy().catch(() => {});
          return doc;
        });
        const selIdx = selectedIndexRef.current;
        const selItem =
          selIdx !== null ? previewItemsRef.current.find((i) => i.index === selIdx) : null;
        if (selItem?.page && selItem.page >= 1 && selItem.page <= doc.numPages) {
          setPdfPage(selItem.page);
        } else {
          setPdfPage(1);
        }
      })
      .catch((err: unknown) => {
        if (!cancelled) {
          setPdfError(String(err));
          setPdfRendering(false);
        }
      });

    return () => {
      cancelled = true;
      void loadingTask.destroy().catch(() => {});
    };
  }, [sourcePreview]);

  // Render active PDF page onto HiDPI canvas
  useEffect(() => {
    if (sourcePreview.kind !== "pdf_document" || viewMode === "experion4k") {
      setPdfRendering(false);
      return;
    }
    const canvas = pdfCanvasRef.current;
    if (!pdfDoc || !canvas) {
      setPdfRendering(false);
      return;
    }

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
        // Manual/unlocated tags without PDF source coordinates are reviewed in Step 2 & Experion 4K (AUD-H21)
        return false;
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
      silentIfZero = false,
      shouldCancel?: () => boolean,
      expectedRev?: number
    ) => {
      const activeDoc = docOverride ?? pdfDoc;
      if (!activeDoc || !isTauriRuntime()) return;
      const rev = expectedRev ?? sourceRevisionRef.current;
      const isCancelled = () =>
        unmountedRef.current || Boolean(shouldCancel?.()) || sourceRevisionRef.current !== rev;
      if (isCancelled()) return;
      setOcrBusy(true);
      setOcrProgress(tr(lang, "Preparando tiles HD para OCR…", "Preparing HD tiles for OCR…"));
      try {
        const pages =
          targetPages && targetPages.length > 0
            ? targetPages
            : [Math.min(Math.max(1, pdfPage), activeDoc.numPages)];
        let totalAdded = 0;
        let totalWords = 0;
        let lastSnapshot: AppSnapshot | null = null;
        let lastEngine = "OCR";
        let totalTags = snapshot.project.instruments.length;

        // Envia tiles página a página para não estourar o limite IPC de 128 MiB e validar revisão (`AUD-C10`/`AUD-H24`)
        await renderPdfPagesToOcrTiles(
          activeDoc,
          pages,
          (done, total) => {
            if (!isCancelled()) {
              setOcrProgress(
                tr(
                  lang,
                  `Renderizando recorte OCR ${done}/${total}…`,
                  `Rendering OCR tile ${done}/${total}…`
                )
              );
            }
          },
          isCancelled,
          async (pageNo, pageTiles) => {
            if (isCancelled()) return;
            setOcrProgress(
              tr(
                lang,
                `Reconhecendo texto na página ${pageNo} (${pageTiles.length} recortes)…`,
                `Recognizing text on page ${pageNo} (${pageTiles.length} tiles)…`
              )
            );
            const res = await api.ocrPdfTiles(pageTiles, rev);
            if (isCancelled()) return;
            totalAdded += res.added_tags;
            totalWords += res.source_words;
            totalTags = res.total_tags;
            lastEngine = res.engine;
            lastSnapshot = res.snapshot;
            if (res.added_tags > 0) {
              onSnapshotUpdated(res.snapshot);
            }
          }
        );

        if (isCancelled() || !lastSnapshot) return;
        if (totalAdded > 0) {
          onSnapshotUpdated(lastSnapshot, {
            kind: "success",
            text: tr(
              lang,
              `OCR (${lastEngine}): +${totalAdded} tag(s) identificado(s) (${totalTags} no total).`,
              `OCR (${lastEngine}): +${totalAdded} tag(s) detected (${totalTags} total).`
            ),
          });
        } else if (!silentIfZero) {
          onSnapshotUpdated(lastSnapshot, {
            kind: "info",
            text: tr(
              lang,
              `OCR (${lastEngine}) concluído (${totalWords} palavras lidas, nenhum novo tag adicional).`,
              `OCR (${lastEngine}) completed (${totalWords} words read, no additional new tags).`
            ),
          });
        }
      } catch (err) {
        const msg = String(err);
        if (!unmountedRef.current && !silentIfZero && !msg.includes("stale_source_revision")) {
          onNotify("error", msg);
        }
      } finally {
        if (!unmountedRef.current) {
          setOcrBusy(false);
          setOcrProgress(null);
        }
      }
    },
    [pdfDoc, pdfPage, lang, snapshot.project.instruments.length, onSnapshotUpdated, onNotify]
  );

  // Keep latest callbacks/metadata in a ref so calling onSnapshotUpdated after Stage 1 (PDF.js)
  // does not re-trigger and cancel Stage 2 (automatic tiled OCR) for the same source revision.
  const autoAugmentCtxRef = useRef({
    snapshot,
    hasPdfDiagWarning,
    pdfDiag,
    lang,
    onSnapshotUpdated,
    onNotify,
    runTiledOcr,
  });
  autoAugmentCtxRef.current = {
    snapshot,
    hasPdfDiagWarning,
    pdfDiag,
    lang,
    onSnapshotUpdated,
    onNotify,
    runTiledOcr,
  };

  // Automatic 2-stage augmentation when a PDF opens:
  // 1) PDF.js text + annotation layer (catches Form XObjects, CID/ToUnicode, indirect /Annots)
  // 2) Automatic offline tiled OCR on Windows 10/11 when outlined SHX / scanned / sparse tags detected
  useEffect(() => {
    const rev = snapshot.source_revision;
    if (
      sourcePreview.kind !== "pdf_document" ||
      !pdfDoc ||
      !isTauriRuntime() ||
      augmentedRevisionsRef.current.has(rev) ||
      inFlightAugmentRevRef.current === rev
    ) {
      return;
    }
    inFlightAugmentRevRef.current = rev;
    let cancelled = false;
    const isStale = () => cancelled || unmountedRef.current || sourceRevisionRef.current !== rev;

    void (async () => {
      try {
        let totalTagsAfterVector = autoAugmentCtxRef.current.snapshot.project.instruments.length;
        try {
          const extracted = await extractPdfJsPages(pdfDoc, 30, isStale);
          if (isStale()) return;
          if (extracted.truncatedPages > 0) {
            const { lang: curLang, onNotify: emitNotice } = autoAugmentCtxRef.current;
            emitNotice(
              "info",
              tr(
                curLang,
                `PDF com ${extracted.totalPages} páginas: extração automática limitada às primeiras ${extracted.pages.length} páginas.`,
                `PDF has ${extracted.totalPages} pages: automatic extraction limited to the first ${extracted.pages.length} pages.`
              )
            );
          }
          const wordCount = extracted.pages.reduce((acc, p) => acc + p.words.length, 0);
          if (wordCount > 0) {
            const res = await api.augmentPdfFromWords(extracted.pages, "PDF.js", rev);
            if (isStale()) return;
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

        if (isStale()) return;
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
          await runOcr(pdfDoc, targetPages, true, isStale, rev);
        }
        if (!isStale()) {
          augmentedRevisionsRef.current.add(rev);
        }
      } finally {
        if (inFlightAugmentRevRef.current === rev) {
          inFlightAugmentRevRef.current = null;
        }
      }
    })();

    return () => {
      cancelled = true;
      if (inFlightAugmentRevRef.current === rev) {
        inFlightAugmentRevRef.current = null;
      }
    };
  }, [sourcePreview.kind, pdfDoc, snapshot.source_revision, augmentedRevisionsRef]);

  const selected =
    selectedIndex !== null ? snapshot.project.instruments[selectedIndex] ?? null : null;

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

  if (!hasAnything) {
    return (
      <div className="flex h-full flex-col items-center justify-center p-8 text-center">
        <div style={{ color: "var(--hmi-teal)" }} className="neu-icon-orb h-16 w-16">
          <Eye className="h-7 w-7" />
        </div>
        <h2 style={{ color: "var(--hmi-text)" }} className="mt-5 text-base font-bold">
          {tr(lang, "Nenhum arquivo aberto na prévia", "No file loaded in preview")}
        </h2>
        <p style={{ color: "var(--hmi-muted)" }} className="mt-1.5 max-w-md text-xs leading-relaxed">
          {tr(
            lang,
            "Arraste ou selecione um PDF, DXF, DWG, imagem P&ID, Excel, CSV ou JSON para visualizar o documento com os tags sobrepostos, ou carregue a demonstração P-101A.",
            "Drag or choose a PDF, DXF, DWG, P&ID image, Excel, CSV, or JSON to view the document with overlaid tags, or load the P-101A demo."
          )}
        </p>
        <div className="mt-6 flex flex-wrap items-center justify-center gap-3">
          <button
            type="button"
            onClick={() => onNavigate("import")}
            className="hmi-btn hmi-btn-teal h-9 px-4 text-xs"
          >
            {tr(lang, "Abrir arquivo", "Open file")}
            <ArrowRight className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            onClick={() => {
              void onLoadSampleDemo().then(() => setViewMode("experion4k"));
            }}
            className="hmi-btn h-9 px-4 text-xs"
          >
            <Sparkles style={{ color: "var(--hmi-violet)" }} className="h-3.5 w-3.5" />
            {tr(lang, "Preview Experion 4K (Demo P-101A)", "Experion 4K Preview (P-101A Demo)")}
          </button>
        </div>
      </div>
    );
  }

  // Scale marker size proportionally to document size so markers stay readable on A0 PDFs & 4K scans
  const markerScale = Math.max(0.55, Math.min(2.4, Math.max(docW, docH) / 1100));
  const isSideBySide = viewMode === "side_by_side" && hasSource;
  const isExperionMode = viewMode === "experion4k" || isSideBySide;
  const showSourceLayer = hasSource && viewMode !== "experion4k";
  const showOverlayLayer = (viewMode === "overlay" || isSideBySide) && hasSource;

  const residualOverlaps = experionPreview?.layout_audit.residual_overlaps ?? [];
  const hasOverlaps = residualOverlaps.length > 0;

  const csvEscape = (value: string) => {
    if (/[",\r\n]/.test(value)) {
      return `"${value.replace(/"/g, '""')}"`;
    }
    return value;
  };

  const copyOverlayMap = (format: "csv" | "json") => {
    if (!experionPreview) return;
    const manifest = experionPreview.overlay_manifest;
    const payload =
      format === "json"
        ? JSON.stringify(manifest, null, 2)
        : [
            "tag,kind,unit,pi_vision_x,pi_vision_y,pi_vision_width,pi_vision_height,alarms",
            ...manifest.overlays.map((ov) =>
              [
                csvEscape(ov.tag),
                csvEscape(ov.kind),
                csvEscape(ov.unit),
                ov.pi_vision_x.toFixed(1),
                ov.pi_vision_y.toFixed(1),
                ov.pi_vision_width.toFixed(1),
                ov.pi_vision_height.toFixed(1),
                csvEscape(ov.alarms.join(" ")),
              ].join(",")
            ),
          ].join("\n");
    if (navigator.clipboard?.writeText) {
      void navigator.clipboard
        .writeText(payload)
        .then(() => {
          onNotify(
            "success",
            tr(
              lang,
              `Mapa de coordenadas PI Vision copiado (${format.toUpperCase()}).`,
              `PI Vision overlay coordinates copied (${format.toUpperCase()}).`
            )
          );
        })
        .catch(() => {
          onNotify(
            "error",
            tr(
              lang,
              "Não foi possível copiar para a área de transferência.",
              "Could not copy to the clipboard."
            )
          );
        });
    }
  };

  const sourceBadge =
    sourcePreview.kind === "pdf_document"
      ? { icon: FileText, label: `PDF · ${sourcePreview.file_name}` }
      : sourcePreview.kind === "cad_vector"
        ? {
            icon: FileCode2,
            label: `CAD · ${sourcePreview.file_name} (${sourcePreview.entity_count} ${tr(lang, "entidades", "entities")}${
              sourcePreview.truncated ? tr(lang, " · prévia simplificada", " · simplified preview") : ""
            })`,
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
      <div className="neu-bar flex flex-wrap items-center justify-between gap-2.5 px-4 py-2.5">
        <div className="flex flex-wrap items-center gap-2.5">
          {/* Zoom Controls (- 100% + Ajustar) */}
          <div className="inline-flex items-center gap-1.5">
            <button
              type="button"
              onClick={() => setZoom((z) => Math.max(0.25, Number((z / 1.25).toFixed(2))))}
              className="hmi-btn h-7 w-7 rounded-full p-0"
              title={tr(lang, "Reduzir zoom da visualização (-)", "Zoom out (-)")}
            >
              <ZoomOut className="h-3.5 w-3.5" />
            </button>
            <span
              style={{ color: "var(--hmi-text)" }}
              title={tr(lang, "Nível atual de zoom do canvas", "Current canvas zoom level")}
              className="neu-badge font-mono-tech min-w-[3.4rem] justify-center px-2 py-1 text-[11px] font-bold"
            >
              {Math.round(zoom * 100)}%
            </span>
            <button
              type="button"
              onClick={() => setZoom((z) => Math.min(8, Number((z * 1.25).toFixed(2))))}
              className="hmi-btn h-7 w-7 rounded-full p-0"
              title={tr(lang, "Ampliar zoom da visualização (+)", "Zoom in (+)")}
            >
              <ZoomIn className="h-3.5 w-3.5" />
            </button>
            <button
              type="button"
              onClick={() => {
                setZoom(1);
                setPan({ x: 0, y: 0 });
              }}
              className="hmi-btn h-7 px-2.5 text-[11px]"
              title={tr(lang, "Centralizar e ajustar o desenho ao tamanho da janela (100%)", "Center and fit drawing to window (100%)")}
            >
              <Maximize2 className="h-3 w-3" />
              <span>{tr(lang, "Ajustar", "Fit")}</span>
            </button>
          </div>

          <span style={{ backgroundColor: "var(--hmi-divider)" }} className="h-5 w-px" />

          {/* View Mode Switcher (Concave Neumorphic Pill Track) */}
          <div className="neu-pill-track text-[11.5px]">
            {(
              [
                ...(hasSource
                  ? ([
                      [
                        "overlay",
                        tr(lang, "Original + Tags", "Original + Tags"),
                        tr(lang, "Exibir o P&ID original com os marcadores interativos de tags sobrepostos", "Show the original P&ID with interactive tag overlays"),
                      ],
                      [
                        "source",
                        tr(lang, "Somente Original", "Original Only"),
                        tr(lang, "Exibir apenas o documento P&ID original sem marcadores", "Show only the original P&ID document without overlays"),
                      ],
                    ] as Array<[ViewMode, string, string]>)
                  : []),
                [
                  "experion4k",
                  tr(lang, "Experion 4K (PI Vision)", "Experion 4K (PI Vision)"),
                  tr(lang, "Visualizar a tela HMI 4K gerada no padrão Honeywell Experion PKS / ISA-101", "Preview the generated 4K Honeywell Experion PKS / ISA-101 HMI display"),
                ],
                ...(hasSource
                  ? ([
                      [
                        "side_by_side",
                        tr(lang, "Lado a Lado", "Side-by-Side"),
                        tr(lang, "Comparar o P&ID original à esquerda e a tela Experion 4K à direita simultaneamente", "Compare the original P&ID on the left with the Experion 4K screen on the right"),
                      ],
                    ] as Array<[ViewMode, string, string]>)
                  : []),
              ] as Array<[ViewMode, string, string]>
            ).map(([mode, label, tip]) => {
              const active = viewMode === mode;
              return (
                <button
                  key={mode}
                  type="button"
                  title={tip}
                  onClick={() => setViewMode(mode)}
                  className={
                    active
                      ? `hmi-btn h-7 px-2.5 text-[11.5px] ${
                          mode === "experion4k" || mode === "side_by_side"
                            ? "hmi-btn-violet"
                            : "hmi-btn-teal"
                        }`
                      : "neu-pill-item h-7 px-2.5 text-[11.5px]"
                  }
                >
                  {mode === "side_by_side" && <Columns2 className="h-3.5 w-3.5" />}
                  <span>{label}</span>
                </button>
              );
            })}
          </div>

          {/* Experion 4K PI Vision Audit & Overlay Controls */}
          {isExperionMode && (
            <>
              <label
                className="neu-badge cursor-pointer px-2.5 py-1 text-[11px] font-semibold"
                title={tr(
                  lang,
                  "Quando ativado, renderiza apenas tags aceitos na revisão (+ equipamentos estruturais pendentes)",
                  "When enabled, renders only accepted tags (+ pending structural equipment)"
                )}
              >
                <input
                  type="checkbox"
                  checked={acceptedOnly}
                  onChange={(e) => onSetAcceptedOnly(e.target.checked)}
                  className="neu-switch scale-75"
                />
                <span>{tr(lang, "Somente aceitos", "Accepted only")}</span>
              </label>

              {experionPreview && (
                <>
                  <button
                    type="button"
                    onClick={() => setShowOverlayGuides((v) => !v)}
                    className={`hmi-btn h-7 px-2.5 text-[11px] ${
                      showOverlayGuides ? "hmi-btn-teal" : ""
                    }`}
                    title={tr(
                      lang,
                      "Destacar caixas vazias onde o AVEVA PI Vision posicionará os valores dinâmicos",
                      "Highlight empty PV/status slots where AVEVA PI Vision places live dynamic symbols"
                    )}
                  >
                    <Crosshair className="h-3.5 w-3.5" />
                    <span>{tr(lang, "Guias PI Vision", "PI Vision Guides")}</span>
                  </button>

                  <button
                    type="button"
                    onClick={() => setShowOverlayTable((v) => !v)}
                    className={`hmi-btn h-7 px-2.5 text-[11px] ${
                      showOverlayTable ? "hmi-btn-indigo" : ""
                    }`}
                    title={tr(
                      lang,
                      "Listar coordenadas (X, Y, L×A) de cada caixa vazia de PV/status para posicionar manualmente no AVEVA PI Vision",
                      "List exact (X, Y, W×H) coordinates of every empty PV/status box for manual placement in AVEVA PI Vision"
                    )}
                  >
                    <Table2 className="h-3.5 w-3.5" />
                    <span>
                      {tr(lang, "Boxes PI Vision", "PI Vision Boxes")} (
                      {experionPreview.overlay_manifest.overlays.length})
                    </span>
                  </button>

                  <button
                    type="button"
                    onClick={() => {
                      if (hasOverlaps) setShowOverlapDetails((v) => !v);
                    }}
                    title={
                      hasOverlaps
                        ? tr(
                            lang,
                            "Clique para listar todas as colisões residuais detectadas no layout 4K",
                            "Click to list all residual collisions detected in the 4K layout"
                          )
                        : tr(
                            lang,
                            "Resolução da tela 4K sem colisões geométricas residuais",
                            "4K display resolution with zero residual geometric collisions"
                          )
                    }
                    style={{
                      backgroundColor: hasOverlaps
                        ? "var(--hmi-warning-soft)"
                        : "var(--hmi-success-bg)",
                      color: hasOverlaps ? "var(--hmi-warning)" : "var(--hmi-emerald)",
                      borderColor: hasOverlaps ? "var(--hmi-warning)" : "var(--hmi-emerald)",
                    }}
                    className={`inline-flex h-7 items-center gap-1.5 rounded-full border px-2.5 font-mono-tech text-[11px] font-bold ${
                      hasOverlaps ? "cursor-pointer" : "cursor-default"
                    }`}
                  >
                    {experionPreview.overlay_manifest.canvas_width}×
                    {experionPreview.overlay_manifest.canvas_height} ·{" "}
                    {residualOverlaps.length} {tr(lang, "colisões", "overlaps")}
                  </button>

                  <button
                    type="button"
                    onClick={() => {
                      if (!experionPreview.qa_report.passed || experionPreview.qa_report.warnings.length > 0) {
                        setShowQaDetails((v) => !v);
                      }
                    }}
                    style={{
                      backgroundColor: experionPreview.qa_report.passed
                        ? "var(--hmi-success-bg)"
                        : "var(--hmi-danger-soft)",
                      color: experionPreview.qa_report.passed
                        ? "var(--hmi-emerald)"
                        : "var(--hmi-danger)",
                      borderColor: experionPreview.qa_report.passed
                        ? "var(--hmi-emerald)"
                        : "var(--hmi-danger)",
                    }}
                    title={
                      experionPreview.qa_report.passed
                        ? experionPreview.qa_report.warnings.join(" | ") ||
                          tr(lang, "QA Gate aprovado", "QA Gate passed")
                        : tr(
                            lang,
                            "Clique para inspecionar as violações bloqueantes do QA Gate",
                            "Click to inspect blocking QA Gate violations"
                          )
                    }
                    className={`inline-flex h-7 items-center gap-1 rounded-full border px-2.5 font-mono-tech text-[11px] font-bold ${
                      !experionPreview.qa_report.passed || experionPreview.qa_report.warnings.length > 0
                        ? "cursor-pointer"
                        : "cursor-default"
                    }`}
                  >
                    {experionPreview.qa_report.passed
                      ? tr(
                          lang,
                          `QA OK (${experionPreview.qa_report.warnings.length} aviso(s))`,
                          `QA OK (${experionPreview.qa_report.warnings.length} warn)`
                        )
                      : tr(
                          lang,
                          `QA BLOQUEADO (${experionPreview.qa_report.blocking_violations.length})`,
                          `QA BLOCKED (${experionPreview.qa_report.blocking_violations.length})`
                        )}
                  </button>

                  {snapshot.topology_confidence !== "confirmed" && onConfirmTopology && (
                    <button
                      type="button"
                      onClick={() => void onConfirmTopology()}
                      className="hmi-btn hmi-btn-teal h-7 px-2.5 text-[11px]"
                      title={tr(
                        lang,
                        "Confirmar explicitamente a topologia após revisão visual de engenharia",
                        "Explicitly confirm process topology after engineering visual review"
                      )}
                    >
                      <Check className="h-3.5 w-3.5" />
                      <span>{tr(lang, "Confirmar Topologia", "Confirm Topology")}</span>
                    </button>
                  )}

                  {onConfirmPendingSafety && (() => {
                    const pendingSafety = snapshot.project.instruments.filter(
                      (i) =>
                        i.decision !== "rejected" &&
                        i.safety?.confirmation === "suggested_pending" &&
                        Boolean(i.safety?.suggested_function)
                    ).length;
                    if (pendingSafety === 0) return null;
                    return (
                      <button
                        type="button"
                        onClick={() => void onConfirmPendingSafety()}
                        className="hmi-btn hmi-btn-emerald h-7 px-2.5 text-[11px]"
                        title={tr(
                          lang,
                          "Confirmar manualmente as classificações de segurança PSD/ESD/F&G sugeridas no P&ID para exibir badges e intertravamentos na tela Experion 4K",
                          "Manually confirm suggested PSD/ESD/F&G safety classifications from the P&ID to render badges and interlocks on the Experion 4K display"
                        )}
                      >
                        <Check className="h-3.5 w-3.5" />
                        <span>
                          {tr(
                            lang,
                            `Confirmar PSD/ESD (${pendingSafety})`,
                            `Confirm PSD/ESD (${pendingSafety})`
                          )}
                        </span>
                      </button>
                    );
                  })()}
                </>
              )}
            </>
          )}

          {/* Opacity Slider when Original is visible */}
          {showSourceLayer && (
            <label
              style={{ color: "var(--hmi-muted)" }}
              title={tr(lang, "Ajustar a opacidade do desenho P&ID original ao fundo (15% a 100%)", "Adjust background opacity of the original P&ID drawing (15% to 100%)")}
              className="hidden items-center gap-2 text-[11px] font-semibold xl:inline-flex"
            >
              <span>{tr(lang, "Fundo", "Backdrop")}</span>
              <input
                type="range"
                min={15}
                max={100}
                value={Math.round(backdropOpacity * 100)}
                onChange={(e) => setBackdropOpacity(Number(e.target.value) / 100)}
                className="neu-range w-24"
              />
            </label>
          )}

          {/* Multi-Page PDF Navigator (visible whenever source document is shown) */}
          {showSourceLayer &&
            sourcePreview.kind === "pdf_document" &&
            sourcePreview.page_count > 1 && (
              <div className="inline-flex items-center gap-1.5 text-[11px]">
                <button
                  type="button"
                  disabled={pdfPage <= 1}
                  onClick={() => setPdfPage((p) => Math.max(1, p - 1))}
                  title={tr(lang, "Ir para a página anterior do PDF", "Go to previous PDF page")}
                  className="hmi-btn h-7 w-7 rounded-full p-0"
                >
                  <ChevronLeft className="h-3.5 w-3.5" />
                </button>
                <span className="neu-badge font-mono-tech px-2.5 py-0.5 font-semibold">
                  {tr(lang, "Pág.", "Page")} {pdfPage}/{sourcePreview.page_count}
                </span>
                <button
                  type="button"
                  disabled={pdfPage >= sourcePreview.page_count}
                  onClick={() => setPdfPage((p) => Math.min(sourcePreview.page_count, p + 1))}
                  title={tr(lang, "Ir para a próxima página do PDF", "Go to next PDF page")}
                  className="hmi-btn h-7 w-7 rounded-full p-0"
                >
                  <ChevronRight className="h-3.5 w-3.5" />
                </button>
              </div>
            )}
        </div>

        <div className="flex items-center gap-2">
          {showSourceLayer && sourcePreview.kind === "pdf_document" && pdfDoc && (
            <button
              type="button"
              disabled={ocrBusy}
              onClick={() => void runTiledOcr(pdfDoc, [pdfPage], false)}
              className="hmi-btn hmi-btn-teal h-7 px-3 text-[11.5px]"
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

          {showSourceLayer && sourceBadge && (
            <span
              style={{ color: "var(--hmi-muted)" }}
              className="neu-badge hidden px-3 py-1 font-mono-tech text-[11px] lg:inline-flex"
            >
              <sourceBadge.icon style={{ color: "var(--hmi-teal)" }} className="h-3.5 w-3.5" />
              <span className="max-w-52 truncate">{sourceBadge.label}</span>
            </span>
          )}
        </div>
      </div>

      {/* Expandable PI Vision Empty Box Coordinates Drawer */}
      {isExperionMode && showOverlayTable && experionPreview && (
        <div
          style={{
            backgroundColor: "var(--hmi-bg)",
            borderBottom: "1px solid var(--hmi-divider)",
          }}
          className="px-4 py-3 text-xs"
        >
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <span style={{ color: "var(--hmi-teal)" }} className="font-bold">
                {tr(
                  lang,
                  `Caixas vazias para valores manuais no AVEVA PI Vision (${experionPreview.overlay_manifest.overlays.length} boxes · tela ${experionPreview.overlay_manifest.pi_vision_width}×${experionPreview.overlay_manifest.pi_vision_height})`,
                  `Empty boxes for manual AVEVA PI Vision values (${experionPreview.overlay_manifest.overlays.length} boxes · ${experionPreview.overlay_manifest.pi_vision_width}×${experionPreview.overlay_manifest.pi_vision_height} canvas)`
                )}
              </span>
            </div>
            <div className="flex items-center gap-1.5">
              <button
                type="button"
                onClick={() => copyOverlayMap("csv")}
                title={tr(lang, "Copiar tabela de coordenadas das caixas PI Vision em formato CSV", "Copy PI Vision box coordinates table in CSV format")}
                className="hmi-btn h-6.5 px-2.5 text-[10.5px]"
              >
                <Copy className="h-3 w-3" />
                <span>CSV</span>
              </button>
              <button
                type="button"
                onClick={() => copyOverlayMap("json")}
                title={tr(lang, "Copiar manifesto de coordenadas das caixas PI Vision em formato JSON", "Copy PI Vision box coordinates manifest in JSON format")}
                className="hmi-btn h-6.5 px-2.5 text-[10.5px]"
              >
                <Copy className="h-3 w-3" />
                <span>JSON</span>
              </button>
              <button
                type="button"
                onClick={() => setShowOverlayTable(false)}
                title={tr(lang, "Fechar tabela de caixas PI Vision", "Close PI Vision boxes table")}
                className="hmi-btn h-6.5 w-6.5 justify-center rounded-full p-0"
              >
                <X className="h-3.5 w-3.5" />
              </button>
            </div>
          </div>
          <div className="hmi-subtle mt-2 max-h-40 overflow-y-auto">
            <table className="w-full border-collapse text-left font-mono-tech text-[11px]">
              <thead style={{ backgroundColor: "var(--hmi-subtle)", color: "var(--hmi-muted)" }}>
                <tr>
                  <th className="px-2.5 py-1.5">Tag</th>
                  <th className="px-2 py-1.5">{tr(lang, "Tipo", "Kind")}</th>
                  <th className="px-2 py-1.5">{tr(lang, "Unidade", "Unit")}</th>
                  <th className="px-2 py-1.5">PI Vision X, Y (px)</th>
                  <th className="px-2 py-1.5">W × H (px)</th>
                  <th className="px-2 py-1.5">{tr(lang, "Alarmes", "Alarms")}</th>
                </tr>
              </thead>
              <tbody>
                {experionPreview.overlay_manifest.overlays.map((ov, idx) => (
                  <tr
                    key={`${ov.tag}-${ov.kind}-${idx}`}
                    style={{ borderTop: "1px solid var(--hmi-divider)" }}
                  >
                    <td className="px-2.5 py-1 font-semibold">{ov.tag}</td>
                    <td style={{ color: "var(--hmi-muted)" }} className="px-2 py-1">
                      {ov.kind === "instrument_value"
                        ? tr(lang, "Valor de instrumento", "Instrument value")
                        : ov.kind === "valve_status_chip"
                          ? tr(lang, "Status de válvula", "Valve status")
                          : ov.kind === "valve_position_chip"
                            ? tr(lang, "Posição de válvula", "Valve position")
                            : ov.kind === "package_status_chip"
                              ? tr(lang, "Status de pacote", "Package status")
                              : ov.kind}
                    </td>
                    <td style={{ color: "var(--hmi-teal)" }} className="px-2 py-1">
                      {ov.unit || "—"}
                    </td>
                    <td className="px-2 py-1">
                      {Math.round(ov.pi_vision_x)}, {Math.round(ov.pi_vision_y)}
                    </td>
                    <td className="px-2 py-1">
                      {Math.round(ov.pi_vision_width)} × {Math.round(ov.pi_vision_height)}
                    </td>
                    <td style={{ color: "var(--hmi-muted)" }} className="px-2 py-1">
                      {ov.alarms.join(" ") || "—"}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      )}

      {/* Expandable Residual Overlap Auditor Drawer */}
      {isExperionMode && showOverlapDetails && hasOverlaps && (
        <div
          style={{
            backgroundColor: "var(--hmi-warning-soft)",
            borderBottom: "1px solid var(--hmi-warning)",
            color: "var(--hmi-warning)",
          }}
          className="px-4 py-2 text-xs"
        >
          <div className="flex items-center justify-between">
            <span className="font-bold">
              {tr(
                lang,
                `Auditoria de colisões residuais (${residualOverlaps.length}):`,
                `Residual overlap audit (${residualOverlaps.length}):`
              )}
            </span>
            <button
              type="button"
              onClick={() => setShowOverlapDetails(false)}
              title={tr(lang, "Fechar painel de colisões residuais", "Close residual overlaps panel")}
              className="rounded-full p-0.5 hover:bg-black/10"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
          <div className="mt-1.5 flex max-h-24 flex-wrap gap-1.5 overflow-y-auto font-mono-tech text-[11px]">
            {residualOverlaps.map((ov, idx) => (
              <span
                key={idx}
                style={{
                  backgroundColor: "var(--hmi-panel)",
                  borderColor: "var(--hmi-warning)",
                }}
                className="rounded-full border px-2.5 py-0.5"
              >
                {ov.a_id} ∩ {ov.b_id} ({Math.round(ov.area_px2)} px²)
              </span>
            ))}
          </div>
        </div>
      )}

      {/* Expandable QA Gate Blocking Violations & Warnings Drawer */}
      {isExperionMode && showQaDetails && experionPreview && (
        <div
          style={{
            backgroundColor: experionPreview.qa_report.passed
              ? "var(--hmi-warning-soft)"
              : "var(--hmi-danger-soft)",
            borderBottom: `1px solid ${experionPreview.qa_report.passed ? "var(--hmi-warning)" : "var(--hmi-danger)"}`,
            color: experionPreview.qa_report.passed ? "var(--hmi-warning)" : "var(--hmi-danger)",
          }}
          className="px-4 py-2.5 text-xs"
        >
          <div className="flex items-center justify-between gap-2">
            <span className="font-bold">
              {experionPreview.qa_report.passed
                ? tr(
                    lang,
                    `Avisos do QA Gate (${experionPreview.qa_report.warnings.length}):`,
                    `QA Gate warnings (${experionPreview.qa_report.warnings.length}):`
                  )
                : tr(
                    lang,
                    `Violações bloqueantes do QA Gate (${experionPreview.qa_report.blocking_violations.length}):`,
                    `Blocking QA Gate violations (${experionPreview.qa_report.blocking_violations.length}):`
                  )}
            </span>
            <button
              type="button"
              onClick={() => setShowQaDetails(false)}
              title={tr(lang, "Fechar painel de detalhes do QA Gate", "Close QA Gate details panel")}
              className="rounded-full p-0.5 hover:bg-black/10"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>

          {experionPreview.qa_report.blocking_violations.length > 0 && (() => {
            const byKind = new Map<string, number>();
            for (const v of experionPreview.qa_report.blocking_violations) {
              byKind.set(v.kind, (byKind.get(v.kind) ?? 0) + 1);
            }
            return (
              <div className="mt-1.5 space-y-1.5">
                <div className="flex flex-wrap gap-1.5 font-mono-tech text-[11px]">
                  {Array.from(byKind.entries()).map(([kind, count]) => (
                    <span
                      key={kind}
                      style={{
                        backgroundColor: "var(--hmi-panel)",
                        borderColor: "var(--hmi-danger)",
                      }}
                      className="rounded-full border px-2.5 py-0.5 font-bold"
                    >
                      {kind}: {count}
                    </span>
                  ))}
                </div>
                <div className="max-h-24 space-y-0.5 overflow-y-auto font-mono-tech text-[10.5px] opacity-95">
                  {experionPreview.qa_report.blocking_violations.slice(0, 12).map((v, idx) => (
                    <div key={idx}>
                      • [{v.kind}] {v.subject}: {v.message}
                    </div>
                  ))}
                  {experionPreview.qa_report.blocking_violations.length > 12 && (
                    <div className="opacity-75">
                      … +{experionPreview.qa_report.blocking_violations.length - 12}{" "}
                      {tr(lang, "demais violações", "more violations")}
                    </div>
                  )}
                </div>
              </div>
            );
          })()}

          {experionPreview.qa_report.warnings.length > 0 && (
            <div className="mt-1.5 max-h-20 space-y-0.5 overflow-y-auto text-[11px]">
              {experionPreview.qa_report.warnings.map((w, idx) => (
                <div key={idx}>• {w}</div>
              ))}
            </div>
          )}
        </div>
      )}

      {/* Layer Chips Strip (only when multiple layers exist in Original + Tags view) */}
      {preview.layers.length > 1 && showOverlayLayer && (
        <div
          style={{
            backgroundColor: "var(--hmi-subtle)",
            borderBottom: "1px solid var(--hmi-divider)",
          }}
          className="flex flex-wrap items-center gap-1.5 px-4 py-1.5 text-[11px]"
        >
          <Layers style={{ color: "var(--hmi-muted)" }} className="h-3.5 w-3.5" />
          {preview.layers.map((layer) => {
            const hidden = Boolean(hiddenLayers[layer]);
            return (
              <button
                key={layer}
                type="button"
                onClick={() => toggleLayer(layer)}
                className={`hmi-btn h-6 px-2.5 text-[11px] ${hidden ? "line-through opacity-55" : ""}`}
              >
                {layer}
              </button>
            );
          })}
        </div>
      )}

      {/* Hybrid SHX / Outlined / Scanned PDF Diagnostic Banner */}
      {!isExperionMode && hasPdfDiagWarning && pdfDiag && !dismissDiagBanner && (
        <div
          style={{
            backgroundColor: "var(--hmi-warning-soft)",
            borderBottom: "1px solid var(--hmi-warning)",
          }}
          className="flex items-start justify-between gap-3 px-4 py-2 text-xs"
        >
          <div className="flex items-start gap-2.5">
            <AlertTriangle style={{ color: "var(--hmi-warning)" }} className="mt-0.5 h-4 w-4 shrink-0" />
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
              <p style={{ color: "var(--hmi-muted)" }} className="mt-0.5 text-[11px]">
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
                className="hmi-btn hmi-btn-teal h-7 px-2.5 text-[11px]"
              >
                {ocrBusy ? (
                  <Loader2 className="h-3 w-3 animate-spin" />
                ) : (
                  <ScanText className="h-3 w-3" />
                )}
                <span>
                  {ocrBusy
                    ? tr(lang, "Processando OCR…", "Running OCR…")
                    : tr(lang, "Ler via OCR", "Run OCR")}
                </span>
              </button>
            )}
            <button
              type="button"
              onClick={() => setDismissDiagBanner(true)}
              className="rounded-full p-1 hover:bg-black/10"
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
        style={{ backgroundColor: "var(--hmi-canvas)" }}
        className={`relative flex flex-1 items-center justify-center overflow-hidden select-none ${
          isSideBySide ? "grid grid-cols-1 gap-4 p-4 lg:grid-cols-2" : ""
        } ${dragging ? "cursor-grabbing" : "cursor-grab"}`}
      >
        {/* Left/Single Pane: Original P&ID Source + Interactive Instrument Overlay */}
        {showSourceLayer && (
          <div
            className={
              isSideBySide
                ? "hmi-panel relative flex h-full w-full flex-col overflow-hidden"
                : "contents"
            }
          >
            {isSideBySide && (
              <div
                style={{
                  borderBottom: "1px solid var(--hmi-divider)",
                }}
                className="z-10 flex shrink-0 items-center justify-between px-4 py-2 text-[11px] font-bold"
              >
                <span style={{ color: "var(--hmi-teal)" }}>
                  {tr(lang, "P&ID Original", "Original P&ID")}
                  {sourceBadge ? ` · ${sourceBadge.label}` : ""}
                </span>
                <span style={{ color: "var(--hmi-muted)" }} className="neu-badge font-mono-tech px-2 py-0.5 text-[10px]">
                  {visibleItems.length} {tr(lang, "tag(s)", "tag(s)")}
                </span>
              </div>
            )}
            <div
              className={
                isSideBySide
                  ? "relative flex flex-1 items-center justify-center overflow-hidden p-2.5"
                  : "contents"
              }
            >
              <div
                style={{
                  transform: `translate(${pan.x}px, ${pan.y}px) scale(${zoom})`,
                  transformOrigin: "center center",
                  aspectRatio: `${docW} / ${docH}`,
                }}
                className="relative max-h-[92%] max-w-[94%] shadow-2xl"
              >
                {/* 1. PDF Original Backdrop (offline pdfjs-dist HiDPI Canvas) */}
                {sourcePreview.kind === "pdf_document" && (
                  <canvas
                    ref={pdfCanvasRef}
                    style={{ opacity: backdropOpacity }}
                    className="block h-full w-full rounded bg-white"
                  />
                )}

                {/* 2. Raster Image Original Backdrop (PNG / JPG / WebP / converted TIFF & BMP) */}
                {sourcePreview.kind === "raster_image" && (
                  <img
                    src={`data:${sourcePreview.mime};base64,${sourcePreview.data_base64}`}
                    alt={sourcePreview.file_name}
                    draggable={false}
                    style={{ opacity: backdropOpacity }}
                    className="block h-full w-full rounded bg-white object-contain"
                  />
                )}

                {/* 3. Unified SVG Layer: CAD Vector Backdrop + Interactive Instrument Overlay */}
                <svg
                  viewBox={`0 0 ${docW} ${docH}`}
                  className={`${
                    sourcePreview.kind === "pdf_document" || sourcePreview.kind === "raster_image"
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
              </div>
            </div>
          </div>
        )}

        {/* Right/Single Pane: Native 4K Honeywell Experion PKS / ISA-101 Static PI Vision SVG */}
        {isExperionMode && (
          <div
            className={
              isSideBySide
                ? "hmi-panel relative flex h-full w-full flex-col overflow-hidden"
                : "contents"
            }
          >
            {isSideBySide && (
              <div
                style={{
                  borderBottom: "1px solid var(--hmi-divider)",
                }}
                className="z-10 flex shrink-0 items-center justify-between px-4 py-2 text-[11px] font-bold"
              >
                <span style={{ color: "var(--hmi-violet)" }}>
                  {tr(lang, "Experion PKS 4K / PI Vision", "Experion PKS 4K / PI Vision")}
                </span>
                {experionPreview && (
                  <span style={{ color: "var(--hmi-muted)" }} className="neu-badge font-mono-tech px-2 py-0.5 text-[10px]">
                    {experionPreview.overlay_manifest.overlays.length}{" "}
                    {tr(lang, "boxes", "boxes")}
                  </span>
                )}
              </div>
            )}
            <div
              className={
                isSideBySide
                  ? "relative flex flex-1 items-center justify-center overflow-hidden p-2.5"
                  : "contents"
              }
            >
              <div
                style={{
                  transform: `translate(${pan.x}px, ${pan.y}px) scale(${zoom})`,
                  transformOrigin: "center center",
                  aspectRatio: "16 / 9",
                }}
                className="relative max-h-[92%] w-full max-w-[94%] shadow-2xl"
              >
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
                                PI ({Math.round(ov.pi_vision_x)},{Math.round(ov.pi_vision_y)})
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
              </div>
            </div>
          </div>
        )}

        {/* PDF Loading / Error Status */}
        {showSourceLayer && pdfRendering && (
          <div
            style={{ color: "var(--hmi-teal)" }}
            className="hmi-panel pointer-events-none absolute top-4 right-4 px-3.5 py-1.5 text-xs font-semibold"
          >
            {tr(lang, "Renderizando PDF…", "Rendering PDF…")}
          </div>
        )}
        {showSourceLayer && pdfError && (
          <div className="absolute top-4 right-4 max-w-sm rounded-xl border border-red-500/40 bg-red-950/90 px-3 py-2 text-xs text-red-100 shadow">
            {pdfError}
          </div>
        )}

        {/* Legend Pill */}
        {showOverlayLayer && !isSideBySide && preview.items.length > 0 && (
          <div className="hmi-panel pointer-events-none absolute left-4 top-4 flex items-center gap-3 px-3.5 py-1.5 text-[11px] font-semibold">
            <span className="flex items-center gap-1.5">
              <span
                style={{ backgroundColor: "var(--hmi-emerald)" }}
                className="h-2.5 w-2.5 rounded-full"
              />
              {tr(lang, "Pronto", "Ready")}
            </span>
            <span className="flex items-center gap-1.5">
              <span
                style={{ backgroundColor: "var(--hmi-warning)" }}
                className="h-2.5 w-2.5 rounded-full"
              />
              {tr(lang, "Revisar", "Review")}
            </span>
            <span className="flex items-center gap-1.5">
              <span
                style={{ backgroundColor: "var(--hmi-danger)" }}
                className="h-2.5 w-2.5 rounded-full"
              />
              {tr(lang, "Rejeitado", "Rejected")}
            </span>
          </div>
        )}

        {/* Floating Selection Inspector (only in Original + Tags / Source view) */}
        {!isExperionMode && selected && selectedIndex !== null && (
          <div className="hmi-panel absolute bottom-4 left-4 right-4 flex flex-wrap items-center justify-between gap-3 px-4 py-3">
            <div className="flex flex-wrap items-center gap-2.5 text-xs">
              <span className="font-mono-tech text-sm font-bold">{selected.tag}</span>
              {selected.function && (
                <span
                  style={{ backgroundColor: "var(--hmi-teal-soft)", color: "var(--hmi-teal)" }}
                  className="font-mono-tech rounded-full px-2.5 py-0.5 font-semibold"
                >
                  → {selected.function}
                </span>
              )}
              {selected.unit && (
                <span
                  style={{ backgroundColor: "var(--hmi-success-bg)", color: "var(--hmi-emerald)" }}
                  className="font-mono-tech rounded-full px-2.5 py-0.5 font-semibold"
                >
                  {selected.unit}
                </span>
              )}
              <span style={{ color: "var(--hmi-muted)" }}>
                {decisionLabel(lang, selected.decision)}
              </span>
              {selected.description && (
                <span style={{ color: "var(--hmi-muted)" }}>· {selected.description}</span>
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
                title={tr(lang, "Aprovar o tag selecionado para a tela HMI", "Approve the selected tag for the HMI display")}
                className="hmi-btn hmi-btn-emerald h-7 px-2.5 text-xs"
              >
                <Check className="h-3.5 w-3.5" />
                <span>{tr(lang, "Aceitar", "Accept")}</span>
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
                title={tr(lang, "Rejeitar e excluir o tag selecionado da tela HMI", "Reject and exclude the selected tag from the HMI display")}
                className="hmi-btn hmi-btn-danger h-7 px-2.5 text-xs"
              >
                <X className="h-3.5 w-3.5" />
                <span>{tr(lang, "Rejeitar", "Reject")}</span>
              </button>
              <button
                type="button"
                onClick={() => onNavigate("review")}
                title={tr(lang, "Abrir este tag na Etapa 2 (Revisar tags) para edição completa", "Open this tag in Step 2 (Review tags) for full editing")}
                className="hmi-btn h-7 px-2.5 text-xs"
              >
                <Edit3 className="h-3.5 w-3.5" />
                <span>{tr(lang, "Editar", "Edit")}</span>
              </button>
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
