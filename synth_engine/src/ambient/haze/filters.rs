//! Фильтры шиммера, все на два канала.

use std::f32::consts::{PI, TAU};

use crate::dsp::{flush, one_pole::OnePoleLp};

/// Срезает низ и верх отражений.
pub(super) struct Band {
    low: OnePoleLp,
    high: OnePoleLp,
}

impl Band {
    pub fn new(rate: f32, hpf: f32, lpf: f32) -> Self {
        let lowpass = |hz| {
            let mut filter = OnePoleLp::new();
            filter.set_cutoff(hz, rate);
            filter
        };
        Self {
            low: lowpass(hpf),
            high: lowpass(lpf),
        }
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let x = self.high.process(x);
        let y = x - self.low.process(x);
        self.high.state = flush(self.high.state);
        self.low.state = flush(self.low.state);
        y
    }
}

/// Убирает постоянную составляющую: в обратной связи она бы копилась.
pub(super) struct DcBlocker {
    input: f32,
    output: f32,
    keep: f32,
}

impl DcBlocker {
    const CUTOFF: f32 = 38.3;

    pub fn new(rate: f32) -> Self {
        Self {
            input: 0.0,
            output: 0.0,
            keep: (-TAU * Self::CUTOFF / rate).exp(),
        }
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        self.output = flush(x - self.input + self.keep * self.output);
        self.input = x;
        self.output
    }
}

/// Убирает верх, который после ускоренного чтения отразился бы вниз посторонним звоном.
/// Баттерворт четвёртого порядка из двух звеньев.
pub(super) struct AntiAlias {
    stages: [[f32; 3]; 2],
    state: [[[f32; 2]; 2]; 2],
}

impl AntiAlias {
    /// `speed` — во сколько раз быстрее будут читать.
    pub fn new(rate: f32, speed: f32) -> Self {
        let cutoff = rate * (0.42 / speed).min(0.45);
        let g = (PI * cutoff / rate).tan();
        Self {
            // Числа — 1/Q двух звеньев.
            stages: [1.847_759, 0.765_367].map(|k| {
                let a = 1.0 / (1.0 + g * (g + k));
                [a, g * a, g * g * a]
            }),
            state: [[[0.0; 2]; 2]; 2],
        }
    }

    #[inline]
    pub fn process(&mut self, mut x: [f32; 2]) -> [f32; 2] {
        for ([a, b, c], [first, second]) in self.stages.iter().zip(&mut self.state) {
            for ((x, first), second) in x.iter_mut().zip(first).zip(second) {
                let rest = *x - *second;
                let band = a * *first + b * rest;
                let low = *second + b * *first + c * rest;
                *first = flush(2.0 * band - *first);
                *second = flush(2.0 * low - *second);
                *x = low;
            }
        }
        x
    }
}

/// Мягкое ограничение: выход всегда внутри ±1.
#[inline]
pub(super) fn soft_clip(x: f32) -> f32 {
    x / (1.0 + x.abs())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anti_alias_keeps_the_sound_and_removes_what_would_fold() {
        let gain = |speed, hz: f32| {
            let mut filter = AntiAlias::new(48_000.0, speed);
            (0..9600)
                .map(|i| filter.process([(TAU * hz * i as f32 / 48_000.0).sin(), 0.0])[0])
                .skip(4800)
                .fold(0.0_f32, |peak, x| peak.max(x.abs()))
        };
        assert!(gain(1.0, 10_000.0) > 0.98);
        assert!(gain(2.0, 5000.0) > 0.98);
        assert!(gain(2.0, 18_000.0) < 0.12);
    }
}
