import { invoke } from "@tauri-apps/api/core";
import type {
  AppSnapshot,
  ColumnMapping,
  ExportTarget,
  StaticMetadata,
  UpdateInstrumentInput,
  UpsertTagInput,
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
      "Modo prévia no navegador: execute o aplicativo desktop via Tauri (`npm run tauri dev`) para acesso nativo a arquivos e motor Rust."
    );
  }
  return invoke<T>(cmd, args);
}

export const api = {
  getState: () => call<AppSnapshot>("get_state"),
  getStaticMetadata: () => call<StaticMetadata>("get_static_metadata"),
  setProjectName: (name: string) => call<AppSnapshot>("set_project_name", { name }),
  setAutoAssignSettings: (
    autoAssignOnImport: boolean,
    allowIsaHeuristic: boolean,
    expandRegistryMultiple: boolean
  ) =>
    call<AppSnapshot>("set_auto_assign_settings", {
      autoAssignOnImport,
      allowIsaHeuristic,
      expandRegistryMultiple,
    }),
  pickAndImportCad: () => call<AppSnapshot | null>("pick_and_import_cad"),
  pickAndImportPdf: () => call<AppSnapshot | null>("pick_and_import_pdf"),
  pickAndImportOcr: () => call<AppSnapshot | null>("pick_and_import_ocr"),
  importDroppedFile: (path: string) => call<AppSnapshot>("import_dropped_file", { path }),
  confirmStaged: () => call<AppSnapshot>("confirm_staged"),
  cancelStaged: () => call<AppSnapshot>("cancel_staged"),
  runAutoAssign: () => call<AppSnapshot>("run_auto_assign"),
  runRegistryMapping: () => call<AppSnapshot>("run_registry_mapping"),
  updateInstrument: (input: UpdateInstrumentInput) =>
    call<AppSnapshot>("update_instrument", { input }),
  bulkSetDecision: (indices: number[], decision: string) =>
    call<AppSnapshot>("bulk_set_decision", { indices, decision }),
  pickAndLoadRegistry: () => call<AppSnapshot | null>("pick_and_load_registry"),
  pickAndLoadUnits: () => call<AppSnapshot | null>("pick_and_load_units"),
  exportProject: (target: ExportTarget, acceptedOnly: boolean, includeMetadata: boolean) =>
    call<string | null>("export_project", { target, acceptedOnly, includeMetadata }),
  pickAndInspectXlsx: () => call<XlsxInspectDto | null>("pick_and_inspect_xlsx"),
  inspectXlsxPath: (path: string) => call<XlsxInspectDto>("inspect_xlsx_path", { path }),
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
};
