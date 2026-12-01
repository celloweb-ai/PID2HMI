//! Pontuacao de confianca do reconhecimento.

pub struct Confidence(pub f64);

impl Confidence {
    pub fn new(value: f64) -> Self {
        Confidence(value.clamp(0.0, 1.0))
    }

    pub fn value(&self) -> f64 {
        self.0
    }
}
