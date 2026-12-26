//! Реверберация: ранние отражения, размытие входа и поздний хвост.

use super::Settings;
use super::filters::Band;
use super::lines::{DelayBank, Taps};
use super::network::{Network, REFERENCE_MS};
use crate::dsp::flush;

const EARLY: usize = 8;
/// Правая стена чуть дальше левой.
const EARLY_MS: [[f32; EARLY]; 2] = [
    [5.0, 11.3, 18.7, 27.4, 36.1, 47.8, 61.2, 76.5],
    [8.1, 14.6, 22.0, 31.3, 40.7, 52.4, 65.9, 81.2],
];
const EARLY_GAINS: [f32; EARLY] = [0.835, 0.698, 0.583, 0.487, 0.407, 0.340, 0.284, 0.237];
/// Дальше ранние отражения не растягиваются, растёт только хвост.
const EARLY_STRETCH: f32 = 4.0;

/// Каналы размываются по-разному, поэтому и моно раскрывается в стерео.
const SMEAR_MS: [[f32; 4]; 2] = [[2.3, 3.7, 5.9, 9.1], [2.9, 3.3, 6.7, 8.3]];

/// Все частоты проходят с прежней громкостью, но щелчок размазывается по времени.
struct Allpass {
    line: DelayBank<1>,
    delay: usize,
    gain: f32,
}

impl Allpass {
    fn new(ms: f32, rate: f32, gain: f32) -> Self {
        let delay = ((0.001 * ms * rate).round() as usize).max(1);
        Self {
            line: DelayBank::new(delay),
            delay,
            gain,
        }
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let delayed = self.line.read_whole(0, self.delay);
        let v = flush(x + delayed * self.gain);
        self.line.write([v]);
        delayed - v * self.gain
    }
}

pub(super) struct Reverb {
    early: DelayBank<2>,
    early_taps: [Taps<EARLY>; 2],
    /// Чуть сдвигает правый канал относительно левого.
    decorrelate: Allpass,
    smear: [[Allpass; 4]; 2],
    network: Network,
    tone: [Band; 2],
}

impl Reverb {
    pub fn new(rate: f32, settings: &Settings) -> Self {
        let stretch = (settings.tail_ms / REFERENCE_MS).clamp(0.1, EARLY_STRETCH);
        let early_ms = EARLY_MS.map(|side| side.map(|ms| ms * stretch * 0.001 * rate));
        let gain = 0.7 * settings.diffusion;
        Self {
            early: DelayBank::new(early_ms[1][EARLY - 1].ceil() as usize),
            early_taps: early_ms.map(Taps::new),
            decorrelate: Allpass::new(0.5, rate, 0.5),
            smear: SMEAR_MS.map(|side| side.map(|ms| Allpass::new(ms, rate, gain))),
            network: Network::new(rate, settings),
            tone: std::array::from_fn(|_| Band::new(rate, settings.tail_hpf, settings.tail_lpf)),
        }
    }

    /// Возвращает поздний хвост и ранние отражения.
    #[inline]
    pub fn process(&mut self, input: [f32; 2]) -> ([f32; 2], [f32; 2]) {
        self.early.write(input);
        let early = std::array::from_fn(|side| {
            (0..EARLY)
                .map(|i| self.early.read(side, &self.early_taps[side], i) * EARLY_GAINS[i])
                .sum()
        });
        let [left, right] = input;
        let mut smeared = [left, self.decorrelate.process(right)];
        for (x, chain) in smeared.iter_mut().zip(&mut self.smear) {
            *x = chain.iter_mut().fold(*x, |x, stage| stage.process(x));
        }
        let mut tail = self.network.process(smeared);
        for (x, tone) in tail.iter_mut().zip(&mut self.tone) {
            *x = tone.process(*x);
        }
        (tail, early)
    }
}
