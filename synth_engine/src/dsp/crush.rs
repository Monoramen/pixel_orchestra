//! Огрубление звука: меньше бит и реже сэмплы, как в старых приставках.

pub struct Crush {
    levels: f32,
    /// Доля нового сэмпла за один настоящий.
    step: f32,
    position: f32,
    held: f32,
}

impl Crush {
    pub fn new() -> Self {
        Self {
            levels: 128.0,
            step: 1.0,
            position: 0.0,
            held: 0.0,
        }
    }

    /// От 0 (8 бит, 48 кГц) до 1 (2 бита, около 3 кГц).
    pub fn set(&mut self, amount: f32, sample_rate: f32) {
        self.levels = (7.0 - 6.0 * amount).exp2();
        self.step = (48_000.0 * 0.06_f32.powf(amount) / sample_rate).min(1.0);
    }

    pub fn reset(&mut self) {
        self.held = 0.0;
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        self.position += self.step;
        if self.position >= 1.0 {
            self.position -= 1.0;
            self.held = (x * self.levels).round() / self.levels;
        }
        self.held
    }
}
