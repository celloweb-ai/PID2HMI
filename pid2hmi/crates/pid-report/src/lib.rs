//! Relatorio de conferencia e rastreabilidade de tags.

pub struct ConferenceReport {
    pub total_tags: usize,
    pub mapped_tags: usize,
}

pub struct TraceabilityMatrix;

impl TraceabilityMatrix {
    pub fn new() -> Self {
        TraceabilityMatrix
    }
}
