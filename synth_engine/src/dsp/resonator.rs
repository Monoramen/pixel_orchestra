//! Колебательный контур: качается на своей частоте и затухает.
//!
//! Состояние — точка, которая вращается по сжимающейся спирали. Высоту можно менять прямо
//! во время звука: точка остаётся на месте, меняется только скорость, поэтому щелчков нет.

use std::f32::consts::TAU;

use super::{decay_per_sample, flush};

pub struct Resonator {
    sample_rate: f32,
    x: f32,
    y: f32,
    cos: f32,
    sin: f32,
    loss: f32,
}

impl Resonator {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            x: 0.0,
            y: 0.0,
            cos: 0.0,
            sin: 0.0,
            loss: 0.0,
        }
    }

    /// `decay` — время спада на 60 дБ. `loss_per_second` — насыщение в петле:
    /// чем сильнее размах, тем больше потерь, поэтому громкий удар сжимается сам.
    pub fn set(&mut self, hz: f32, decay: f32, loss_per_second: f32) {
        self.x = flush(self.x);
        self.y = flush(self.y);
        let hz = hz.clamp(1.0, self.sample_rate * 0.45);
        let radius = decay_per_sample(decay, self.sample_rate);
        let (sin, cos) = (TAU * hz / self.sample_rate).sin_cos();
        self.cos = cos * radius;
        self.sin = sin * radius;
        self.loss = loss_per_second / self.sample_rate;
    }

    /// Толкает контур. Единичный толчок покоящегося контура даёт размах около 1.
    #[inline]
    pub fn process(&mut self, push: f32) -> f32 {
        let x = self.x + push;
        self.x = self.cos * x - self.sin * self.y;
        let y = self.sin * x + self.cos * self.y;
        self.y = y / (1.0 + self.loss * y * y);
        self.y
    }

    pub fn scale(&mut self, factor: f32) {
        self.x *= factor;
        self.y *= factor;
    }

    /// Размах колебаний.
    pub fn amplitude(&self) -> f32 {
        self.x.hypot(self.y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decays_by_60_db_in_the_given_time() {
        for sample_rate in [44_100.0, 96_000.0] {
            let mut resonator = Resonator::new(sample_rate);
            resonator.set(50.0, 0.5, 0.0);
            resonator.process(1.0);
            for _ in 0..(sample_rate * 0.5) as usize {
                resonator.process(0.0);
            }
            let level = resonator.amplitude();
            assert!((level - 0.001).abs() < 0.00002, "{sample_rate}: {level}");
        }
    }

    #[test]
    fn loss_does_not_depend_on_the_sample_rate() {
        let level = |sample_rate: f32| {
            let mut resonator = Resonator::new(sample_rate);
            resonator.set(50.0, 1.0, 100.0);
            resonator.process(1.0);
            for _ in 0..(sample_rate * 0.1) as usize {
                resonator.process(0.0);
            }
            resonator.amplitude()
        };
        let (low, high) = (level(44_100.0), level(96_000.0));
        assert!((low / high - 1.0).abs() < 0.01, "{low} {high}");
        assert!(low < 0.4, "{low}");
    }
}
