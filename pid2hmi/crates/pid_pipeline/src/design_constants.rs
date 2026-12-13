//! Centralized Design, Layout, Typography, and Scaling Constants (`design_constants.rs`).
//!
//! Single source of truth for Stage 3 (`stage3_layout`, `stage3_topology_layout`), Stage 4
//! (`stage4_collision`), Stage 5 (`stage5_svg`), Stage 6 (`stage6_export`), SCADA exporters
//! (`scada_export`), and the pre-export QA Gate (`qa_gate`).
//!
//! Typography alignment (Audit P1 #3): both the generated SVG (`FONT_STACK`) and the pure-Rust
//! `resvg`/`usvg` rasterizer (`PRIMARY_FONT_FAMILY`, backed by embedded `DejaVu Sans` regular +
//! bold bytes) use **`DejaVu Sans`** as primary font family so vector SVG and raster PNG/JPG
//! text metrics remain consistent across Linux and Windows.

/// 4K master canvas dimensions (Experion PKS / ISA-101 16:9).
pub const CANVAS_W: f64 = 3840.0;
pub const CANVAS_H: f64 = 2160.0;

pub const PNG_4K_WIDTH: u32 = 3840;
pub const PNG_4K_HEIGHT: u32 = 2160;

/// AVEVA PI Vision display target (`0.8` uniform scale of 4K = `3072 × 1728` anchored at `y=0`,
/// leaving a continuous `78 px` `#C0C0C0` bottom margin).
pub const PNG_PIVISION_WIDTH: u32 = 3072;
pub const PNG_PIVISION_HEIGHT: u32 = 1806;
pub const PI_VISION_SCALE: f64 = 0.8;

pub const DEFAULT_JPG_QUALITY: u8 = 96;

/// AVEVA PI Vision recommends keeping imported static SVG backgrounds strictly under 2 MB.
pub const MAX_PI_VISION_SVG_BYTES: usize = 2 * 1024 * 1024;

/// Unified typography stack shared identically by SVG rendering and `resvg`/`usvg` rasterization.
pub const PRIMARY_FONT_FAMILY: &str = "DejaVu Sans";
pub const FONT_STACK: &str = "DejaVu Sans, Segoe UI, Arial, Helvetica, sans-serif";

/// ASM Consortium / ISA-101 neutral canvas and empty PI Vision slot fills.
pub const ASM_SILVER_HEX: &str = "#C0C0C0";
pub const ASM_SILVER_R: u8 = 0xC0;
pub const ASM_SILVER_G: u8 = 0xC0;
pub const ASM_SILVER_B: u8 = 0xC0;
pub const EMPTY_SLOT_FILL_HEX: &str = "#F2F4F6";

/// ISA-101 / ASM low-saturation neutral palette for confirmed process safety differentiation.
/// Strictly avoids active alarm colours (`#EE3124`, `#FF0000`, `#00FF00`) on static backgrounds.
pub const CARD_HEADER_NORMAL_HEX: &str = "#555F69";
pub const CARD_HEADER_FGS_HEX: &str = "#535E66";
pub const CARD_HEADER_PSD_HEX: &str = "#6A5A5A";
pub const CARD_HEADER_ESD_HEX: &str = "#4E3E40";
pub const SAFETY_BADGE_PSD_HEX: &str = "#463C3C";
pub const SAFETY_BADGE_ESD_HEX: &str = "#352B2D";
pub const SIGNAL_STROKE_NORMAL_HEX: &str = "#4A525A";
pub const SIGNAL_STROKE_FGS_HEX: &str = "#4B5860";
pub const SIGNAL_STROKE_PSD_HEX: &str = "#5A4B4B";
pub const SIGNAL_STROKE_ESD_HEX: &str = "#3D2F31";

/// Global frame geometry (header, margins, zone gutters, routing clearance).
pub const HEADER_H: f64 = 104.0;
pub const OUTER_MARGIN: f64 = 40.0;
pub const ZONE_GUTTER: f64 = 30.0;

/// Minimum orthogonal clearance (px) enforced between utility/signal routing corridors
/// and zone borders, zone header title bars, and non-target instrument faceplates.
pub const ROUTE_CLEARANCE_PX: f64 = 16.0;

/// Topology-driven vertical band & feed column allocations.
pub const RELIEF_BAND_TOP_OFFSET: f64 = 22.0;
pub const RELIEF_BAND_H: f64 = 118.0;
pub const RELIEF_LINE_OFFSET: f64 = 72.0;
pub const RELIEF_TO_PROCESS_GAP: f64 = 18.0;
pub const PROCESS_TOP_NO_RELIEF_OFFSET: f64 = 24.0;
pub const SPECS_TO_PROCESS_GAP: f64 = 18.0;
pub const FEED_COL_COMMON_W: f64 = 360.0;
pub const FEED_COL_UTILITY_W: f64 = 310.0;
pub const FEED_COL_GAP: f64 = 34.0;

/// Canonical horizontal Y-lanes for single-train / flat-model spatial normalization.
pub const Y_FLARE: f64 = 215.0;
pub const Y_RECYCLE: f64 = 570.0;
pub const Y_MAIN: f64 = 1120.0;
pub const Y_EQUIP: f64 = 1365.0;
pub const Y_DRAIN_1: f64 = 1520.0;
pub const Y_DRAIN_2: f64 = 1790.0;
pub const Y_DRAIN_3: f64 = 1960.0;

/// Fixed off-page connector horizontal anchors.
pub const X_IN_START: f64 = 40.0;
pub const W_IN_CONN: f64 = 425.0;
pub const X_IN_END: f64 = X_IN_START + W_IN_CONN; // 465.0

pub const X_OUT_START: f64 = 3340.0;
pub const W_OUT_CONN: f64 = 460.0; // ends at 3800.0

/// Minimum component spacing and faceplate dimensions.
pub const MIN_ACTUATED_VALVE_GAP: f64 = 170.0;
pub const MIN_MANUAL_VALVE_GAP: f64 = 95.0;
pub const DATA_BOX_W: f64 = 220.0;
pub const DATA_BOX_H: f64 = 124.0;
pub const MIN_DATA_BOX_GAP: f64 = 18.0;
pub const MIN_MOTOR_LATERAL_GAP: f64 = 35.0;
