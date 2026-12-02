//! Relatorio de conferencia (CSV, XLSX, PDF).

pub struct ConferenceReport {
    pub total_tags: usize,
    pub mapped_tags: usize,
}

impl ConferenceReport {
    pub fn new(total: usize, mapped: usize) -> Self {
        ConferenceReport {
            total_tags: total,
            mapped_tags: mapped,
        }
    }

    /// Percentual de cobertura, limitado a 100.0.
    pub fn coverage_percent(&self) -> f64 {
        if self.total_tags == 0 {
            0.0
        } else {
            let pct = (self.mapped_tags as f64 / self.total_tags as f64) * 100.0;
            pct.min(100.0)
        }
    }
}
