//! Instrumentos e tags.

use pid_isa::IsaTag;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Instrument {
    pub tag: IsaTag,
    pub x: f64,
    pub y: f64,
    pub layer: String,
}
