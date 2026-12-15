import { invoke } from "@tauri-apps/api/core";
import type {
  AddInstrumentInput,
  AppSnapshot,
  ColumnMapping,
  ExperionPreviewDto,
  ExportTarget,
  ExternalPdfPageInput,
  IsaTagValidationDto,
  PdfAugmentResult,
  PdfOcrTileInput,
  ReviewDecision,
  SafetyClassification,
  SmartImportResult,
  SourcePreviewPayload,
  StaticMetadata,
  UpdateInstrumentInput,
  UpsertTagInput,
  VlmConfigInput,
  XlsxInspectDto,
} from "./types";

declare global {
  interface Window {
    __TAURI_INTERNALS__?: unknown;
  }
}

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && Boolean(window.__TAURI_INTERNALS__);
}

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (!isTauriRuntime()) {
    throw new Error(
      "Browser preview mode: run the desktop application via Tauri (`npm run tauri dev`) for native file access and the Rust engine. / Modo prévia no navegador: execute o app desktop via Tauri."
    );
  }
  return invoke<T>(cmd, args);
}

export const api = {
  getState: () => call<AppSnapshot>("get_state"),
  saveSession: () => call<AppSnapshot>("save_session"),
  clearSession: () => call<AppSnapshot>("clear_session"),
  validateIsaTag: (raw: string) => call<IsaTagValidationDto>("validate_isa_tag", { raw }),
  getSourcePreview: () => call<SourcePreviewPayload>("get_source_preview"),
  getStaticMetadata: () => call<StaticMetadata>("get_static_metadata"),
  setProjectName: (name: string) => call<AppSnapshot>("set_project_name", { name }),
  setAutoAssignSettings: (
    autoAssignOnImport: boolean,
    allowIsaHeuristic: boolean,
    autoAcceptResolved: boolean,
    expandRegistryMultiple: boolean
  ) =>
    call<AppSnapshot>("set_auto_assign_settings", {
      autoAssignOnImport,
      allowIsaHeuristic,
      autoAcceptResolved,
      expandRegistryMultiple,
    }),
  pickAndImportAny: () => call<SmartImportResult | null>("pick_and_import_any"),
  importDroppedFile: (path: string) => call<SmartImportResult>("import_dropped_file", { path }),
  undoLastImport: () => call<AppSnapshot>("undo_last_import"),
  runAutoAssign: () => call<AppSnapshot>("run_auto_assign"),
  runRegistryMapping: () => call<AppSnapshot>("run_registry_mapping"),
  addInstrument: (input: AddInstrumentInput) =>
    call<AppSnapshot>("add_instrument", { input }),
  updateInstrument: (input: UpdateInstrumentInput) =>
    call<AppSnapshot>("update_instrument", { input }),
  bulkSetDecision: (indices: number[], decision: ReviewDecision) =>
    call<AppSnapshot>("bulk_set_decision", { indices, decision }),
  bulkSetSafety: (indices: number[], safety: SafetyClassification) =>
    call<AppSnapshot>("bulk_set_safety", { indices, safety }),
  confirmTopology: (note?: string | null) =>
    call<AppSnapshot>("confirm_topology", { note: note ?? null }),
  confirmPendingSafetySuggestions: (note?: string | null) =>
    call<AppSnapshot>("confirm_pending_safety_suggestions", { note: note ?? null }),
  pickAndLoadRegistry: () => call<AppSnapshot | null>("pick_and_load_registry"),
  pickAndLoadUnits: () => call<AppSnapshot | null>("pick_and_load_units"),
  exportProject: (target: ExportTarget, acceptedOnly: boolean) =>
    call<string | null>("export_project", { target, acceptedOnly }),
  renderExperion4kPreview: (acceptedOnly = true) =>
    call<ExperionPreviewDto>("render_experion_4k_preview", { useGoldenDemo: false, acceptedOnly }),
  loadSampleProcessDemo: () => call<AppSnapshot>("load_sample_process_demo"),
  runVlmExtractionOnSource: (
    vlmConfig: VlmConfigInput,
    vlmConsentAcknowledged: boolean,
    pdfiumDir: string | null
  ) =>
    call<SmartImportResult>("run_vlm_extraction_on_source", {
      vlmConfig,
      vlmConsentAcknowledged,
      pdfiumDir,
    }),
  exportExperionPipelineZip: (acceptedOnly: boolean) =>
    call<string | null>("export_experion_pipeline_zip", {
      acceptedOnly,
    }),
  pickAndImportXlsxSmart: (forceManualMapping = false) =>
    call<SmartImportResult | null>("pick_and_import_xlsx_smart", { forceManualMapping }),
  switchXlsxSheet: (sheetName: string) =>
    call<XlsxInspectDto>("switch_xlsx_sheet", { sheetName }),
  commitXlsxImport: (
    sheetName: string,
    mapping: ColumnMapping,
    mode: "Merge" | "Replace"
  ) => call<AppSnapshot>("commit_xlsx_import", { sheetName, mapping, mode }),
  cancelXlsxImport: () => call<void>("cancel_xlsx_import"),
  upsertTagRecord: (input: UpsertTagInput) => call<AppSnapshot>("upsert_tag_record", { input }),
  deleteTagRecord: (tag: string) => call<AppSnapshot>("delete_tag_record", { tag }),
  exportTagsXlsx: () => call<string | null>("export_tags_xlsx"),
  downloadTagsTemplate: () => call<string | null>("download_tags_template"),
  enrichProjectFromDb: () => call<AppSnapshot>("enrich_project_from_db"),
  generateScreenFromTags: (tags: string[]) =>
    call<AppSnapshot>("generate_screen_from_tags", { tags }),
  augmentPdfFromWords: (
    pages: ExternalPdfPageInput[],
    sourceLabel = "PDF.js",
    expectedSourceRevision?: number
  ) =>
    call<PdfAugmentResult>("augment_pdf_from_words", {
      pages,
      sourceLabel,
      expectedSourceRevision: expectedSourceRevision ?? null,
    }),
  ocrPdfTiles: (tiles: PdfOcrTileInput[], expectedSourceRevision?: number) =>
    call<PdfAugmentResult>("ocr_pdf_tiles", {
      tiles,
      expectedSourceRevision: expectedSourceRevision ?? null,
    }),
  forceExitApp: () => call<void>("force_exit_app"),
};
