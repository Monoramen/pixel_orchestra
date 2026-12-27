//! Общий кабинет гитары. Один импульс на аккорд, до панорамы и посылов.

use crate::CONTROL_INTERVAL;

// Cambridge 1×12 из 0xFX, источник и условия использования в assets/README.md.
// Фиксированный WAV: заголовок 44 байта, 743 стереокадра IEEE float, 44,1 кГц.
const FRAMES: usize = 743;
const WAV: &[u8; 44 + FRAMES * 8] = include_bytes!("../../assets/cambridge_1x12.wav");
const RATE: f32 = 44_100.0;
const GAIN: f32 = 0.34;

pub(super) struct Cabinet {
    impulse: Box<[f32]>,
    history: Box<[f32]>,
    remaining: usize,
}

impl Cabinet {
    /// Память готова даже для дорожек, которые станут гитарой уже во время игры.
    pub(super) fn new(sample_rate: f32) -> Self {
        let mono: [f32; FRAMES] = std::array::from_fn(|i| {
            let offset = 44 + i * 8;
            let channel = |n| f32::from_le_bytes(std::array::from_fn(|j| WAV[offset + n + j]));
            (channel(0) + channel(4)) * (0.5 * GAIN)
        });
        // При растяжении сохраняем площадь импульса, иначе с частотой растёт громкость.
        let step = f64::from(RATE) / f64::from(sample_rate.min(384_000.0));
        let len = (mono.len() as f64 / step).ceil() as usize;
        let mut impulse = vec![0.0; len];
        if step <= 1.0 {
            for (i, tap) in impulse.iter_mut().enumerate() {
                let pos = i as f64 * step;
                let index = pos as usize;
                let a = mono[index];
                let b = mono.get(index + 1).copied().unwrap_or(0.0);
                *tap = (a + (b - a) * pos.fract() as f32) * step as f32;
            }
        } else {
            // При сжатии распределяем каждый отсчёт между двумя ближайшими.
            for (i, value) in mono.into_iter().enumerate() {
                let pos = i as f64 / step;
                let index = pos as usize;
                impulse[index] += value * (1.0 - pos.fract() as f32);
                if let Some(next) = impulse.get_mut(index + 1) {
                    *next += value * pos.fract() as f32;
                }
            }
        }
        // Считаем от старых отсчётов к новым по непрерывному отрезку истории.
        impulse.reverse();
        Self {
            impulse: impulse.into_boxed_slice(),
            history: vec![0.0; len - 1 + CONTROL_INTERVAL].into_boxed_slice(),
            remaining: 0,
        }
    }

    pub(super) fn reset(&mut self) {
        self.history.fill(0.0);
        self.remaining = 0;
    }

    pub(super) fn is_silent(&self) -> bool {
        self.remaining == 0
    }

    /// Все сэмплы блока считаются параллельно, даже если событие разрезало блок.
    pub(super) fn process(&mut self, samples: &mut [f32]) {
        let past = self.impulse.len() - 1;
        let n = samples.len();
        self.remaining = match samples.iter().rposition(|&x| x != 0.0) {
            Some(last) => past + last + 1 - n,
            None => self.remaining.saturating_sub(n),
        };
        self.history[past..past + n].copy_from_slice(samples);
        let mut out = [0.0; CONTROL_INTERVAL];
        for (window, tap) in self.history.windows(CONTROL_INTERVAL).zip(&self.impulse) {
            for i in 0..CONTROL_INTERVAL {
                out[i] += window[i] * tap;
            }
        }
        samples.copy_from_slice(&out[..n]);
        self.history.copy_within(n..n + past, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    #[test]
    fn cabinet_keeps_its_tone_at_different_rates() {
        let response = |rate, hz: f32| {
            let mut cab = Cabinet::new(rate);
            let (mut sin, mut cos) = (0.0, 0.0);
            for i in 0..(rate * 0.02) as usize {
                let mut sample = [if i == 0 { 1.0 } else { 0.0 }];
                cab.process(&mut sample);
                let [y] = sample;
                let phase = TAU * hz * i as f32 / rate;
                sin += y * phase.sin();
                cos += y * phase.cos();
            }
            assert!(cab.is_silent());
            sin.hypot(cos)
        };
        for hz in [100.0, 190.0, 800.0, 3_000.0] {
            let reference = response(RATE, hz);
            for rate in [32_000.0, 48_000.0, 96_000.0] {
                let ratio = response(rate, hz) / reference;
                assert!((0.9..1.1).contains(&ratio), "{rate}, {hz}: {ratio}");
            }
        }
    }

    #[test]
    fn cabinet_reset_clears_pending_samples() {
        let mut cab = Cabinet::new(RATE);
        cab.process(&mut [1.0]);
        cab.reset();
        assert!(cab.is_silent());
        let mut samples = [0.0; CONTROL_INTERVAL];
        cab.process(&mut samples);
        assert_eq!(samples, [0.0; CONTROL_INTERVAL]);
    }
}
