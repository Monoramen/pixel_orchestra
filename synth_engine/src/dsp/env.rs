//! Огибающая удара: заряжается и разряжается, как конденсатор.

use super::{SILENCE, decay_per_sample, flush};

pub struct HitEnv {
    pub level: f32,
    charging: bool,
    charge: f32,
    discharge: f32,
}

impl HitEnv {
    /// Конденсатор заряжают напряжением выше порога, иначе порог не достигается никогда.
    const CHARGE_TARGET: f32 = 1.2;

    /// `attack` — постоянная времени заряда в секундах.
    pub fn new(attack: f32, sample_rate: f32) -> Self {
        Self {
            level: 0.0,
            charging: false,
            charge: 1.0 - (-1.0 / (attack * sample_rate)).exp(),
            discharge: 0.0,
        }
    }

    /// Время спада на 60 дБ.
    pub fn set_decay(&mut self, seconds: f32, sample_rate: f32) {
        self.level = flush(self.level);
        self.discharge = decay_per_sample(seconds, sample_rate);
    }

    pub fn is_silent(&self) -> bool {
        !self.charging && self.level < SILENCE
    }

    /// Начинает с текущего уровня, поэтому частые удары не щёлкают.
    pub fn trigger(&mut self) {
        self.charging = true;
    }

    pub fn reset(&mut self) {
        self.level = 0.0;
        self.charging = false;
    }

    #[inline]
    pub fn next(&mut self) -> f32 {
        if self.charging {
            self.level += self.charge * (Self::CHARGE_TARGET - self.level);
            if self.level >= 1.0 {
                self.level = 1.0;
                self.charging = false;
            }
        } else {
            self.level *= self.discharge;
        }
        self.level
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retrigger_continues_from_the_current_level() {
        let mut env = HitEnv::new(0.001, 48_000.0);
        env.set_decay(0.07, 48_000.0);
        env.trigger();
        let mut previous = 0.0;
        for index in 0..2000 {
            if index == 300 {
                env.trigger();
            }
            let level = env.next();
            assert!((0.0..=1.0).contains(&level));
            assert!((level - previous).abs() < 0.03, "{index}");
            previous = level;
        }
    }
}
