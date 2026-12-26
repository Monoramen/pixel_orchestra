//! Металл как в старых драм-машинах: шесть прямоугольных генераторов, частоты которых
//! не складываются ни в какой аккорд.

use super::osc::{pulse, wrap};

/// Частоты генераторов TR-808, делённые на самую низкую.
const RATIOS: [f32; 6] = [1.0, 1.483, 1.8, 2.546, 2.63, 3.897];

pub struct Metal {
    phases: [f32; 6],
    steps: [f32; 6],
}

impl Metal {
    pub fn new() -> Self {
        Self {
            // Генераторы никогда не начинают вместе.
            phases: [0.0, 0.37, 0.71, 0.13, 0.53, 0.89],
            steps: [0.0; 6],
        }
    }

    /// `spread`: 0 — почти один тон, 0,5 — как в оригинале, 1 — вдвое шире.
    pub fn set(&mut self, hz: f32, spread: f32, sample_rate: f32) {
        for (step, ratio) in self.steps.iter_mut().zip(RATIOS) {
            *step = (hz * ratio.powf(2.0 * spread) / sample_rate).min(0.45);
        }
    }

    /// Генераторы не останавливаются и в тишине, поэтому удары не повторяются.
    #[inline]
    pub fn idle(&mut self) {
        for (phase, step) in self.phases.iter_mut().zip(self.steps) {
            *phase = wrap(*phase + step);
        }
    }

    /// От −1 до 1.
    #[inline]
    pub fn next(&mut self) -> f32 {
        self.idle();
        let mut sum = 0.0;
        for (phase, step) in self.phases.iter().zip(self.steps) {
            sum += pulse(*phase, step, 0.5);
        }
        sum / 6.0
    }
}
