//! Огибающая ноты: атака, удержание, спад до уровня, отпускание. Сегменты изогнуты,
//! как заряд конденсатора, и всегда начинаются с текущего уровня, поэтому не щёлкают.

use super::{SILENCE, decay_per_sample};

/// Конденсатор заряжают напряжением выше порога, иначе порог не достигается никогда.
const CHARGE_TARGET: f32 = 1.2;
const CHOKE_SECONDS: f32 = 0.03;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Stage {
    Idle,
    Attack,
    Hold(f32),
    Decay,
    Release,
    Choke,
}

pub struct Adsr {
    sample_rate: f32,
    level: f32,
    stage: Stage,
    charge: f32,
    hold: f32,
    decay: f32,
    sustain: f32,
    release: f32,
    choke: f32,
}

impl Adsr {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            level: 0.0,
            stage: Stage::Idle,
            charge: 1.0,
            hold: 0.0,
            decay: 0.0,
            sustain: 1.0,
            release: 0.0,
            choke: decay_per_sample(CHOKE_SECONDS, sample_rate),
        }
    }

    /// Атака — время полного подъёма, спад и отпускание — время падения на 60 дБ.
    pub fn set(&mut self, attack: f32, hold: f32, decay: f32, sustain: f32, release: f32) {
        let constant = attack * self.sample_rate / (CHARGE_TARGET / (CHARGE_TARGET - 1.0)).ln();
        self.charge = 1.0 - (-1.0 / constant).exp();
        self.hold = hold * self.sample_rate;
        self.decay = decay_per_sample(decay, self.sample_rate);
        self.sustain = sustain;
        self.release = decay_per_sample(release, self.sample_rate);
    }

    pub fn trigger(&mut self) {
        self.stage = Stage::Attack;
    }

    pub fn release(&mut self) {
        if !matches!(self.stage, Stage::Idle | Stage::Choke) {
            self.stage = Stage::Release;
        }
    }

    /// Быстро и плавно заглушить.
    pub fn choke(&mut self) {
        if self.stage != Stage::Idle {
            self.stage = Stage::Choke;
        }
    }

    pub fn reset(&mut self) {
        self.stage = Stage::Idle;
        self.level = 0.0;
    }

    pub fn is_idle(&self) -> bool {
        self.stage == Stage::Idle
    }

    pub fn level(&self) -> f32 {
        self.level
    }

    #[inline]
    pub fn next(&mut self) -> f32 {
        match self.stage {
            Stage::Idle => {}
            Stage::Attack => {
                self.level += self.charge * (CHARGE_TARGET - self.level);
                if self.level >= 1.0 {
                    self.level = 1.0;
                    self.stage = Stage::Hold(0.0);
                }
            }
            Stage::Hold(passed) if passed < self.hold => self.stage = Stage::Hold(passed + 1.0),
            Stage::Hold(_) => self.stage = Stage::Decay,
            Stage::Decay => {
                self.level = self.sustain + (self.level - self.sustain) * self.decay;
                // Спад до нуля — тоже конец ноты.
                if self.sustain == 0.0 && self.level < SILENCE {
                    self.reset();
                }
            }
            Stage::Release | Stage::Choke => {
                self.level *= if self.stage == Stage::Choke {
                    self.choke
                } else {
                    self.release
                };
                if self.level < SILENCE {
                    self.reset();
                }
            }
        }
        self.level
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segments_last_as_long_as_the_knobs_say() {
        let rate = 48_000.0;
        let samples = |seconds: f32| (seconds * rate) as usize;
        let mut env = Adsr::new(rate);
        env.set(0.1, 0.05, 0.2, 0.5, 0.3);
        env.trigger();
        let run = |env: &mut Adsr, seconds| {
            for _ in 0..samples(seconds) {
                env.next();
            }
            env.level()
        };
        assert!(run(&mut env, 0.098) < 1.0);
        assert_eq!(run(&mut env, 0.004), 1.0);
        assert_eq!(run(&mut env, 0.045), 1.0);
        assert!((run(&mut env, 0.25) - 0.5).abs() < 0.001);
        assert!(
            (run(&mut env, 5.0) - 0.5).abs() < 1e-4,
            "ступенька держится"
        );
        env.release();
        assert!((run(&mut env, 0.3) - 0.0005).abs() < 0.00005);
        run(&mut env, 0.3);
        assert!(env.is_idle());
    }

    #[test]
    fn new_note_and_choke_start_from_the_current_level() {
        let mut env = Adsr::new(48_000.0);
        env.set(0.002, 0.0, 0.05, 0.2, 0.05);
        env.trigger();
        let mut previous = 0.0;
        for index in 0..4_000 {
            match index {
                700 | 1_500 | 2_600 => env.trigger(),
                1_300 => env.release(),
                2_500 => env.choke(),
                _ => {}
            }
            let level = env.next();
            assert!((level - previous).abs() < 0.03, "{index}");
            previous = level;
        }
    }
}
