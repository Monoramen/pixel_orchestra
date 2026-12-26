//! Плавный переход к новому значению, чтобы поворот ручки не щёлкал.

const SECONDS: f32 = 0.002;

pub struct Smooth {
    value: f32,
    target: f32,
    coeff: f32,
    /// Следующее значение встанет сразу, без перехода.
    fresh: bool,
}

impl Smooth {
    pub fn new(sample_rate: f32) -> Self {
        Self::with_time(SECONDS, sample_rate)
    }

    pub fn with_time(seconds: f32, sample_rate: f32) -> Self {
        Self {
            value: 0.0,
            target: 0.0,
            coeff: 1.0 - (-1.0 / (seconds * sample_rate)).exp(),
            fresh: true,
        }
    }

    pub fn set(&mut self, target: f32) {
        self.target = target;
        if self.fresh {
            self.fresh = false;
            self.value = target;
        }
    }

    /// Звука сейчас нет, поэтому следующее значение можно поставить без перехода.
    pub fn reset(&mut self) {
        self.fresh = true;
    }

    #[inline]
    pub fn next(&mut self) -> f32 {
        let distance = self.target - self.value;
        if distance.abs() < 1e-6 {
            self.value = self.target;
        } else {
            self.value += self.coeff * distance;
        }
        self.value
    }
}
