export type AlarmLimit = { kind: "Value"; value: number } | { kind: "Configured" };

export interface AlarmLimits {
  ll?: AlarmLimit | null;
  l?: AlarmLimit | null;
  h?: AlarmLimit | null;
  hh?: AlarmLimit | null;
}

export interface PdfSource {
  page: number;
  bbox: [number, number, number, number];
  page_size: [number, number];
  coordinates: string;
  raw_text: string;
  method: string;
}

export type SafetyFunction =
  | "unknown"
  | "process_control"
  | "alarm"
  | "psd"
  | "esd"
  | "fgs"
  | "relief";

export type SafetyProvenance =
  | "unknown"
  | "source_document"
  | "imported_explicit_field"
  | "manual_review"
  | "heuristic_suggestion_pending"
  | "legacy_boolean_migration";

export type SafetyConfirmation =
  | "unverified"
  | "confirmed"
  | "suggested_pending"
  | "rejected";

export interface SafetyClassification {
  functions: SafetyFunction[];
  suggested_function?: SafetyFunction | null;
  provenance: SafetyProvenance;
  confirmation: SafetyConfirmation;
  note?: string | null;
}

export type ZoneHint =
  | "top_left"
  | "top_mid"
  | "top_right"
  | "main_process"
  | "discharge_drains"
  | "bottom_left";

export type AttachmentRef =
  | { kind: "unassigned" }
  | { kind: "main_suction" }
  | { kind: "main_discharge" }
  | { kind: "recycle_line" }
  | { kind: "flare_line" }
  | { kind: "drain_line"; branch: number }
  | { kind: "equipment"; tag: string }
  | { kind: "valve"; tag: string }
  | { kind: "aux_zone"; zone: ZoneHint };

export type TopologyConfidence = "unverified" | "confirmed" | "partial" | "inferred";

export type TopologySource =
  | "unknown"
  | "imported_json"
  | "vlm_extraction"
  | "offline_heuristic"
  | "manual_construction"
  | "synthetic_reference";

export type ExtractionCoverage =
  | { kind: "unknown" }
  | { kind: "complete"; tiles_ok: number; tiles_expected: number }
  | { kind: "partial"; tiles_ok: number; tiles_expected: number; failed_tiles?: string[] }
  | { kind: "offline_flat" };

export interface TopologyVerification {
  source: TopologySource;
  extraction_coverage: ExtractionCoverage;
  conflict_count: number;
  conflicts?: string[];
  structural_validation_passed?: boolean | null;
  human_reviewed: boolean;
  reviewed_by?: string | null;
  invalidated_reason?: string | null;
}

export interface QaGateViolation {
  kind: string;
  subject: string;
  message: string;
}

export interface ExportValidationReport {
  passed: boolean;
  blocking_violations: QaGateViolation[];
  warnings: string[];
}

export type ReviewDecision = "accepted" | "pending" | "rejected";

export interface IsaTagValidationDto {
  valid: boolean;
  normalized: string;
  measured_variable: string;
  function_letters: string;
  suffix: string;
  kind: "instrument" | "alarm_designation" | "invalid";
  warnings: string[];
  error: string | null;
  suggested_function: string | null;
  suggested_unit: string | null;
}

export interface Instrument {
  tag: string;
  function: string;
  unit: string;
  description?: string;
  alarms?: AlarmLimits | null;
  assignment_source?: string;
  decision: ReviewDecision;
  layer: string;
  handle: string;
  x: number | null;
  y: number | null;
  pdf_sources?: PdfSource[];
  safety?: SafetyClassification;
  attached_to?: AttachmentRef;
}

export interface Project {
  name: string;
  instruments: Instrument[];
  review_initialized?: boolean;
}

export interface UnitEntry {
  canonical: string;
  aliases: string[];
}

export interface Catalog {
  units: UnitEntry[];
}

export interface MappingRow {
  tag_no_norm: string;
  function_tag_norm: string;
  unit_canonical: string;
  description: string;
  status: string;
  safety_class?: string;
  safety_provenance?: string;
}

export interface AutoAssignReport {
  total: number;
  from_tag_db: number;
  from_registry: number;
  from_isa_heuristic: number;
  unresolved: number;
  functions_assigned: number;
  units_assigned: number;
}

export type UnitConflictKind =
  | { kind: "unknown_or_non_canonical"; assigned: string; canonical: string | null }
  | { kind: "ambiguous_pressure_unit"; assigned: string }
  | { kind: "registry_ambiguity"; units: string[] }
  | { kind: "registry_mismatch"; assigned: string; registry_units: string[] }
  | { kind: "missing_unit_on_accepted" };

export interface UnitConflict {
  index: number;
  tag: string;
  function: string;
  kind: UnitConflictKind;
}

export interface OrphanTag {
  index: number;
  tag: string;
  layer: string;
  missing_in_registry: boolean;
}

export interface HmiComplianceReport {
  profile_id: string;
  document_number: string;
  revision: string;
  data_bound_objects: number;
  max_data_bound_objects: number;
  estimated_total_objects: number;
  max_total_objects: number;
  estimated_groups: number;
  max_groups_and_embedded_shapes: number;
  tagnames_over_max: string[];
  tagnames_over_recommended: string[];
  non_whitelisted_units: string[];
  missing_eu_count: number;
  safety_actuators_neutralized: number;
  detected_areas: string[];
  display_name_valid: boolean;
  compliant: boolean;
}

export interface QualityReport {
  total: number;
  accepted: number;
  rejected: number;
  pending: number;
  mapped: number;
  structural_pending_count: number;
  registry_loaded: boolean;
  orphans: OrphanTag[];
  orphans_missing_in_registry: number;
  unit_conflicts: UnitConflict[];
  hmi_compliance?: HmiComplianceReport;
}

export interface CadTextItem {
  x: number;
  y: number;
  text: string;
}

export type SourcePreviewPayload =
  | { kind: "none" }
  | {
      kind: "cad_vector";
      file_name: string;
      width: number;
      height: number;
      entity_count: number;
      lines_path: string;
      circles: [number, number, number][];
      texts: CadTextItem[];
      truncated?: boolean;
    }
  | {
      kind: "pdf_document";
      file_name: string;
      page_count: number;
      pages: [number, number][];
      pdf_base64: string;
    }
  | {
      kind: "raster_image";
      file_name: string;
      mime: string;
      width: number;
      height: number;
      data_base64: string;
    };

export interface PreviewOccurrence {
  page: number;
  bbox: [number, number, number, number];
}

export interface PdfDiagnostics {
  page_count: number;
  text_words: number;
  annotation_words: number;
  total_paths: number;
  short_paths: number;
  hybrid_outlined_pages: number[];
  outlined_pages: number[];
  scanned_pages: number[];
}

export interface PreviewItem {
  index: number;
  tag: string;
  function: string;
  unit: string;
  description: string;
  alarms_summary: string;
  assignment_source: string;
  decision: ReviewDecision;
  layer: string;
  x: number;
  y: number;
  page: number | null;
  bbox: [number, number, number, number] | null;
  occurrences?: PreviewOccurrence[];
}

export interface PreviewData {
  width: number;
  height: number;
  layers: string[];
  items: PreviewItem[];
  has_source_preview: boolean;
  source_kind: string;
  pdf_diagnostics?: PdfDiagnostics | null;
}

export type TagStatus = "Active" | "Inactive" | "Struck" | "Future" | { Custom: string };

export interface TagRecord {
  tag: string;
  description: string;
  engineering_unit: string;
  alarms: AlarmLimits;
  updated_at: string;
  origin: string;
  status: TagStatus;
  extra_columns: Record<string, string>;
}

export interface RowError {
  row_number: number;
  tag: string;
  column: string;
  message: string;
}

export interface AuditEntry {
  timestamp: string;
  user: string;
  file_name: string;
  sheet_name: string;
  mode: "Merge" | "Replace";
  inserted: number;
  updated: number;
  rejected: number;
  errors: RowError[];
}

export interface ImportReport {
  file_name: string;
  sheet_name: string;
  mode: "Merge" | "Replace";
  inserted: number;
  updated: number;
  rejected: number;
  total_tags_after: number;
  errors: RowError[];
}

export interface AppSnapshot {
  project: Project;
  can_undo: boolean;
  has_experion_model: boolean;
  has_unsaved_changes: boolean;
  session_restored: boolean;
  topology_confidence: TopologyConfidence;
  topology_verification: TopologyVerification;
  resolved_export_stem: string;
  source_revision: number;
  last_auto_assign: AutoAssignReport | null;
  registry: MappingRow[];
  catalog: Catalog;
  auto_assign_on_import: boolean;
  allow_isa_heuristic: boolean;
  auto_accept_resolved: boolean;
  expand_registry_multiple: boolean;
  quality: QualityReport;
  preview: PreviewData;
  tag_records: TagRecord[];
  tag_db_count: number;
  last_tag_import: string | null;
  audit_log: AuditEntry[];
  last_import_report: ImportReport | null;
  events: string[];
  ocr_enabled: boolean;
}

export type SmartImportResult =
  | { kind: "project_loaded"; snapshot: AppSnapshot; summary_pt: string; summary_en: string }
  | { kind: "xlsx_auto_imported"; snapshot: AppSnapshot; summary_pt: string; summary_en: string }
  | { kind: "xlsx_needs_mapping"; inspect: XlsxInspectDto }
  | { kind: "reference_loaded"; snapshot: AppSnapshot; summary_pt: string; summary_en: string };

export type ExportTarget =
  | "experion_4k_pivision_zip"
  | "experion_4k_svg"
  | "pi_vision_3072_png"
  | "experion_4k_png"
  | "pi_vision_3072_jpg"
  | "experion_4k_jpg";

export interface OverlapWarning {
  a_id: string;
  b_id: string;
  area_px2: number;
}

export interface LayoutAudit {
  iterations: number;
  resolved_count: number;
  residual_overlaps: OverlapWarning[];
}

export type OverlayKind =
  | "instrument_value"
  | "valve_status_chip"
  | "valve_position_chip"
  | "package_status_chip";

export interface OverlayBox {
  tag: string;
  kind: OverlayKind;
  x: number;
  y: number;
  width: number;
  height: number;
  pi_vision_x: number;
  pi_vision_y: number;
  pi_vision_width: number;
  pi_vision_height: number;
  unit: string;
  alarms: string[];
  alarm_limits?: (AlarmLimits & { unit?: string | null; origin?: string | null }) | null;
  is_psd: boolean;
  safety?: SafetyClassification;
}

export interface OverlayManifest {
  doc_number: string;
  revision: string;
  title: string;
  primary_tag: string;
  canvas_width: number;
  canvas_height: number;
  pi_vision_width: number;
  pi_vision_height: number;
  pi_vision_scale: number;
  topology_confidence?: TopologyConfidence;
  topology_verification?: TopologyVerification;
  overlays: OverlayBox[];
}

export interface ExperionPreviewDto {
  svg: string;
  layout_audit: LayoutAudit;
  overlay_manifest: OverlayManifest;
  qa_report: ExportValidationReport;
}

export interface PipelineProgress {
  stage: "ingest" | "extract" | "layout" | "collision_check" | "render_svg" | "export_png_zip";
  percent: number;
  message: string;
}

export interface VlmConfigInput {
  endpoint_url: string;
  api_key: string;
  model: string;
  timeout_secs?: number;
  require_complete_tiles?: boolean;
}

export interface ExportTargetInfo {
  id: ExportTarget;
  label_en: string;
  label_pt: string;
  note_en: string;
  note_pt: string;
}

export interface SymbolItemDto {
  id: string;
  name_en: string;
  name_pt: string;
  category: string;
  source_label: string;
  license: string;
  attribution: string;
  svg: string;
}

export interface CreditDto {
  name: string;
  license: string;
  description: string;
}

export interface StaticMetadata {
  export_targets: ExportTargetInfo[];
  symbols: SymbolItemDto[];
  credits: CreditDto[];
}

export interface ColumnMapping {
  tag: string | null;
  description: string | null;
  unit: string | null;
  ll: string | null;
  l: string | null;
  h: string | null;
  hh: string | null;
  status: string | null;
  origin: string | null;
  updated_at: string | null;
}

export interface SheetPreview {
  sheet_names: string[];
  selected_sheet: string;
  header_row_number: number;
  headers: string[];
  sample_rows: string[][];
  total_rows: number;
  suggested_mapping: ColumnMapping;
  needs_manual_mapping: boolean;
}

export interface XlsxInspectDto {
  file_name: string;
  preview: SheetPreview;
}

export interface UpsertTagInput {
  original_tag: string | null;
  tag: string;
  description: string;
  engineering_unit: string;
  function_tag: string | null;
  ll: string;
  l: string;
  h: string;
  hh: string;
  status: string;
  extra_columns: Record<string, string>;
}

export interface AddInstrumentInput {
  tag: string;
  function: string;
  unit: string;
  description: string;
  layer: string;
  safety?: SafetyClassification;
  attached_to?: AttachmentRef;
}

export interface UpdateInstrumentInput {
  index: number;
  function: string;
  unit: string;
  description: string;
  decision: ReviewDecision;
  update_alarms?: boolean;
  alarm_ll?: string;
  alarm_l?: string;
  alarm_h?: string;
  alarm_hh?: string;
  safety?: SafetyClassification;
  attached_to?: AttachmentRef;
}

export interface ExternalPdfWordInput {
  text: string;
  bbox: [number, number, number, number];
  rotated?: boolean;
}

export interface ExternalPdfPageInput {
  page: number;
  width: number;
  height: number;
  words: ExternalPdfWordInput[];
}

export interface PdfOcrTileInput {
  page: number;
  page_width: number;
  page_height: number;
  rect_pt: [number, number, number, number];
  png_base64: string;
}

export interface PdfAugmentResult {
  snapshot: AppSnapshot;
  added_tags: number;
  total_tags: number;
  source_words: number;
  engine: string;
}

export type ActiveNav = "import" | "review" | "preview" | "export" | "tags" | "tools";

export function formatAlarmLimit(limit: AlarmLimit | null | undefined): string {
  if (!limit) return "";
  if (limit.kind === "Value") return String(limit.value);
  return "X";
}

export function formatTagStatus(status: TagStatus): string {
  if (typeof status === "string") return status;
  return status.Custom;
}
