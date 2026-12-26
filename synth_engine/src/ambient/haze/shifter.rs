//! Сдвиг высоты: два места чтения бегут по недавнему звуку и плавно сменяют друг друга.

use std::f64::consts::TAU;

use super::lines::{DelayBank, Taps};

pub(super) struct Shifter {
    history: DelayBank<2>,
    phase: f64,
    step: f64,
    size: f64,
}

impl Shifter {
    /// `speed` — скорость чтения: 2 — на октаву выше.
    pub fn new(rate: f32, grain_ms: f32, speed: f32) -> Self {
        let size = f64::from((grain_ms * 0.001 * rate).max(4.0));
        Self {
            history: DelayBank::new(size.ceil() as usize + 4),
            phase: 0.0,
            step: (1.0 - f64::from(speed)) / size,
            size,
        }
    }

    #[inline]
    pub fn process(&mut self, input: [f32; 2]) -> [f32; 2] {
        self.history.write(input);
        let other = if self.phase < 0.5 {
            self.phase + 0.5
        } else {
            self.phase - 0.5
        };
        // Веса дают в сумме 1, а на стыке место чтения не слышно.
        let first = (0.5 - 0.5 * (TAU * self.phase).cos()) as f32;
        // Дробная часть берётся до перевода в `f32`: иначе на длинном зерне высота дрожит.
        let places = [self.phase, other].map(|phase| 3.0 + phase * self.size);
        let whole = places.map(|place| place as i32);
        let taps = Taps::split(
            whole,
            std::array::from_fn(|i| (places[i] - f64::from(whole[i])) as f32),
        );
        self.phase += self.step;
        if self.phase < 0.0 {
            self.phase += 1.0;
        } else if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        std::array::from_fn(|side| {
            self.history.read(side, &taps, 0) * first
                + self.history.read(side, &taps, 1) * (1.0 - first)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steady_level_survives_the_joints() {
        for speed in [0.5, 1.0, 2.0] {
            let mut shifter = Shifter::new(48_000.0, 10.0, speed);
            for i in 0..8000 {
                let [left, right] = shifter.process([0.5, 0.5]);
                assert_eq!(left, right);
                if i > 1000 {
                    assert!((left - 0.5).abs() < 1e-5, "{speed} {i} {left}");
                }
            }
        }
    }
}
