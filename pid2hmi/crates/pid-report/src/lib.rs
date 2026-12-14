//! Relatorio de conferencia e rastreabilidade de tags.

pub mod report;
pub mod traceability;

pub use report::ConferenceReport;
pub use traceability::{csv_escape, TraceabilityMatrix};
