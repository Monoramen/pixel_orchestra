//! Простейший фильтр НЧ, 6 дБ на октаву.

use std::f32::consts::TAU;

use super::flush;

pub struct OnePoleLp {
    coeff: f32,
    pub state: f32,
}

impl OnePoleLp {
    pub fn new() -> Self {
        Self {
            coeff: 1.0,
            state: 0.0,
        }
    }

    pub fn set_cutoff(&mut self, hz: f32, sample_rate: f32) {
        self.state = flush(self.state);
        let hz = hz.clamp(20.0, sample_rate * 0.49);
        self.coeff = 1.0 - (-TAU * hz / sample_rate).exp();
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        self.state += self.coeff * (x - self.state);
        self.state
    }
}
