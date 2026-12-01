//! Pontuacao de confianca do reconhecimento.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Confidence(pub f64);

impl Confidence {
    pub fn new(value: f64) -> Self {
        let v = if value.is_nan() { 0.0 } else { value };
        Confidence(v.clamp(0.0, 1.0))
    }

    pub fn value(&self) -> f64 {
        self.0
    }
}
