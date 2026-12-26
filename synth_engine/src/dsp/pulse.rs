//! То, с чего начинается удар: короткий толчок и спад высоты.

use super::flush;

/// Гладкий горб, который раскачивает контур. Начинается и кончается в нуле.
pub struct Pulse {
    strength: f32,
    /// Пройденная часть, от 0 до 1.
    position: f32,
    step: f32,
}

impl Pulse {
    pub fn new() -> Self {
        Self {
            strength: 0.0,
            position: 1.0,
            step: 1.0,
        }
    }

    pub fn trigger(&mut self, strength: f32) {
        self.strength = strength;
        self.position = 0.0;
    }

    /// Длинный толчок мягче: в ударе меньше верха.
    pub fn set(&mut self, seconds: f32, sample_rate: f32) {
        self.step = 1.0 / (seconds * sample_rate);
    }

    pub fn is_done(&self) -> bool {
        self.position >= 1.0
    }

    /// Высота горба не больше силы удара.
    #[inline]
    pub fn next(&mut self) -> f32 {
        if self.is_done() {
            return 0.0;
        }
        let position = self.position;
        self.position += self.step;
        4.0 * position * (1.0 - position) * self.strength
    }

    /// Множитель, с которым горб любой длины толкает контур одинаково сильно:
    /// площадь параболы — две трети её ширины.
    pub fn push(&self) -> f32 {
        1.5 * self.step
    }
}

/// Остаток сдвига высоты: сразу после удара 1, потом спадает к нулю.
pub struct Sweep {
    pub value: f32,
    factor: f32,
}

impl Sweep {
    pub fn new() -> Self {
        Self {
            value: 0.0,
            factor: 0.0,
        }
    }

    pub fn trigger(&mut self) {
        self.value = 1.0;
    }

    /// `seconds` — постоянная времени.
    pub fn set(&mut self, seconds: f32, sample_rate: f32) {
        self.value = flush(self.value);
        self.factor = (-1.0 / (seconds * sample_rate)).exp();
    }

    #[inline]
    pub fn next(&mut self) {
        self.value *= self.factor;
    }
}
