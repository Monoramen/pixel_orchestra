//! Поздний хвост: 16 линий задержки, которые смешиваются по кругу.

use std::f32::consts::TAU;

use super::Settings;
use super::lines::{DelayBank, Taps};
use crate::dsp::flush;

const N: usize = 16;

/// Разные длины не дают отражениям сходиться в один ритм.
const LENGTHS_MS: [f32; N] = [
    15.1, 18.7, 22.3, 27.4, 31.9, 36.1, 39.7, 43.3, 47.9, 53.1, 58.7, 63.2, 68.5, 74.1, 80.3, 86.9,
];
/// Время хвоста, при котором линии имеют длины из таблицы.
pub(super) const REFERENCE_MS: f32 = 480.0;
/// Раз в столько сэмплов считаются синусы, между ними прямая.
const LFO_INTERVAL: usize = 128;
const LFO_HZ: [f32; 2] = [0.09, 0.31];

pub(super) struct Network {
    lines: DelayBank<N>,
    length: [f32; N],
    travel: [f32; N],
    gain: f32,
    damping: f32,
    dark: [f32; N],
    phase: [f32; N],
    phase_step: [f32; N],
    lfo: [f32; N],
    lfo_step: [f32; N],
    until_lfo: usize,
}

impl Network {
    pub fn new(rate: f32, settings: &Settings) -> Self {
        let per_ms = 0.001 * rate;
        let length = LENGTHS_MS.map(|ms| (ms * per_ms * settings.tail_ms / REFERENCE_MS).max(2.0));
        // Короткую линию далеко не увести: поплыл бы строй.
        let travel = length.map(|length| (settings.modulation_ms * per_ms).min(0.25 * length));
        let phase = std::array::from_fn(|i| (i as f32 * 0.618_034).fract());
        // Чем сильнее диффузия, тем темнее каждый следующий круг.
        let cutoff = (18_000.0 * (1.0 - settings.diffusion * 0.956)).min(0.49 * rate);
        Self {
            lines: DelayBank::new((length[N - 1] + travel[N - 1]).ceil() as usize),
            length,
            travel,
            // Четверть выравнивает сумму после `mix`. При возврате меньше 1 хвост всегда гаснет.
            gain: 0.25 * settings.tail_feedback.min(0.985),
            damping: 1.0 - (-TAU * cutoff / rate).exp(),
            dark: [0.0; N],
            phase,
            // У соседних линий скорости непохожие, вместе они не качаются.
            phase_step: std::array::from_fn(|i| {
                let spread = (i * 7 % N) as f32 / (N - 1) as f32;
                (LFO_HZ[0] + (LFO_HZ[1] - LFO_HZ[0]) * spread) * LFO_INTERVAL as f32 / rate
            }),
            lfo: phase.map(|phase| (phase * TAU).sin()),
            lfo_step: [0.0; N],
            until_lfo: 0,
        }
    }

    #[inline]
    pub fn process(&mut self, input: [f32; 2]) -> [f32; 2] {
        if self.until_lfo == 0 {
            self.until_lfo = LFO_INTERVAL;
            self.aim_lfo();
        }
        self.until_lfo -= 1;
        for (lfo, step) in self.lfo.iter_mut().zip(self.lfo_step) {
            *lfo += step;
        }
        let taps = Taps::<N>::new(std::array::from_fn(|i| {
            self.length[i] + self.travel[i] * self.lfo[i]
        }));
        let mut v: [f32; N] = std::array::from_fn(|i| self.lines.read(i, &taps, i));
        mix(&mut v);
        // Чётные линии — левый канал, нечётные — правый.
        let mut out = [0.0; 2];
        for i in 0..N {
            self.dark[i] = flush(self.dark[i] + self.damping * (v[i] - self.dark[i]));
            v[i] = self.dark[i] * self.gain + input[i % 2];
            out[i % 2] += v[i];
        }
        self.lines.write(v);
        out.map(|sum| sum * 2.0 / N as f32)
    }

    fn aim_lfo(&mut self) {
        for i in 0..N {
            self.phase[i] += self.phase_step[i];
            if self.phase[i] >= 1.0 {
                self.phase[i] -= 1.0;
            }
            let target = (self.phase[i] * TAU).sin();
            self.lfo_step[i] = (target - self.lfo[i]) / LFO_INTERVAL as f32;
        }
    }
}

/// Преобразование Адамара: каждая линия попадает в каждую, нужны только сложения.
#[inline]
fn mix(v: &mut [f32; N]) {
    for half in [1, 2, 4, 8] {
        for pair in v.chunks_exact_mut(2 * half) {
            let (a, b) = pair.split_at_mut(half);
            for (a, b) in a.iter_mut().zip(b) {
                (*a, *b) = (*a + *b, *a - *b);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixing_twice_returns_the_same_lines() {
        for i in 0..N {
            let mut v = [0.0; N];
            v[i] = 1.0;
            mix(&mut v);
            assert!(v.iter().all(|x| x.abs() == 1.0));
            mix(&mut v);
            assert!((0..N).all(|j| v[j] == if i == j { N as f32 } else { 0.0 }));
        }
    }
}
