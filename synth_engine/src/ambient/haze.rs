//! Шиммер-реверберация, перенесённая из плагина Haze (`shimmer-vst`).
//!
//! Вход → реверберация → октава вверх → обратно в реверберацию. Из режимов здесь только `Smooth`.
//! Дилей плагина вынесен отдельно: [`PingPong`] стоит до реверберации и повторяет сами ноты.

mod delay;
mod filters;
mod lines;
mod network;
mod reverb;
mod shifter;

pub(crate) use delay::PingPong;
use filters::{AntiAlias, DcBlocker, soft_clip};
use reverb::Reverb;
use shifter::Shifter;

/// Ручки плагина, названия те же. За основу взят пресет Silk Aurora.
struct Settings {
    /// Хвост: 2400 мс при возврате 0,76 — это около 6 секунд затухания.
    tail_ms: f32,
    tail_feedback: f32,
    diffusion: f32,
    modulation_ms: f32,
    tail_hpf: f32,
    tail_lpf: f32,
    semitones: f32,
    grain_ms: f32,
    /// Сколько сдвинутого звука возвращается в реверберацию. Меньше 1.
    regen: f32,
    /// 0 — в отражениях один хвост, 1 — один шиммер.
    tail_mix: f32,
    /// Уровень отражений: 1 — как при Dry/Wet 50 %. Прямой звук остаётся как был.
    wet: f32,
}

const SETTINGS: Settings = Settings {
    tail_ms: 2400.0,
    tail_feedback: 0.76,
    diffusion: 0.8,
    modulation_ms: 3.5,
    tail_hpf: 120.0,
    tail_lpf: 6000.0,
    semitones: 12.0,
    grain_ms: 285.0,
    regen: 0.42,
    tail_mix: 0.48,
    wet: 1.0,
};

pub(crate) struct Haze {
    reverb: Reverb,
    anti_alias: AntiAlias,
    shifter: Shifter,
    dc: [DcBlocker; 2],
    /// Сдвинутый звук, который вернётся в реверберацию.
    back: [f32; 2],
}

impl Haze {
    /// Выделяет всю память сразу, поэтому создавать вне звукового потока.
    ///
    /// # Panics
    /// Если частота вне 8–384 кГц.
    pub(crate) fn new(rate: f32) -> Self {
        assert!((8000.0..=384_000.0).contains(&rate));
        let speed = 2.0_f32.powf(SETTINGS.semitones / 12.0);
        Self {
            reverb: Reverb::new(rate, &SETTINGS),
            anti_alias: AntiAlias::new(rate, speed),
            shifter: Shifter::new(rate, SETTINGS.grain_ms, speed),
            dc: [DcBlocker::new(rate), DcBlocker::new(rate)],
            back: [0.0; 2],
        }
    }

    /// Добавляет отражения к прямому звуку.
    pub(crate) fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        for (l, r) in left.iter_mut().zip(right) {
            let [wet_l, wet_r] = self.reflect([*l, *r]);
            *l += SETTINGS.wet * wet_l;
            *r += SETTINGS.wet * wet_r;
        }
    }

    fn reflect(&mut self, input: [f32; 2]) -> [f32; 2] {
        // Одно испорченное число осталось бы в обратной связи навсегда.
        let input = input.map(|x| if x.is_finite() { x } else { 0.0 });
        let (tail, early) = self
            .reverb
            .process(std::array::from_fn(|i| input[i] + self.back[i]));
        let shimmer = self.shifter.process(self.anti_alias.process(tail));
        self.back =
            std::array::from_fn(|i| soft_clip(self.dc[i].process(shimmer[i] * SETTINGS.regen)));
        std::array::from_fn(|i| {
            0.3 * early[i]
                + 0.7 * (tail[i] * (1.0 - SETTINGS.tail_mix) + shimmer[i] * SETTINGS.tail_mix)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    const RATE: f32 = 48_000.0;

    /// Звук `hz` длиной `sound` секунд, потом тишина. Возвращает только отражения.
    fn reflections(hz: f32, sound: f32, seconds: f32) -> Vec<[f32; 2]> {
        let mut haze = Haze::new(RATE);
        (0..(seconds * RATE) as usize)
            .map(|i| {
                let t = i as f32 / RATE;
                let x = if t < sound {
                    0.5 * (TAU * hz * t).sin()
                } else {
                    0.0
                };
                haze.reflect([x, x])
            })
            .collect()
    }

    /// Громкость одной частоты.
    fn level(samples: &[[f32; 2]], hz: f32) -> f32 {
        let (mut re, mut im) = (0.0, 0.0);
        for (i, [l, _]) in samples.iter().enumerate() {
            let phase = f64::from(TAU * hz / RATE) * i as f64;
            re += f64::from(*l) * phase.cos();
            im += f64::from(*l) * phase.sin();
        }
        (2.0 * re.hypot(im) / samples.len() as f64) as f32
    }

    #[test]
    fn tail_rises_by_an_octave() {
        let wet = reflections(440.0, 3.0, 4.0);
        let second = &wet[RATE as usize * 2..RATE as usize * 3];
        let [octave, stranger] = [880.0, 740.0].map(|hz| level(second, hz));
        assert!(octave > 0.005, "{octave}");
        assert!(octave > 5.0 * stranger, "{octave} {stranger}");
    }

    #[test]
    fn tail_is_stereo_and_dies_out() {
        let wet = reflections(440.0, 0.5, 40.0);
        let peak = |from: usize, to: usize| {
            wet[from * RATE as usize..to * RATE as usize]
                .iter()
                .flatten()
                .fold(0.0_f32, |p, x| p.max(x.abs()))
        };
        assert!(wet.iter().any(|[l, r]| (l - r).abs() > 1e-3));
        assert!(peak(2, 3) > 1e-3, "{}", peak(2, 3));
        assert!(peak(38, 40) < 1e-4, "{}", peak(38, 40));
    }

    #[test]
    fn loud_or_broken_input_cannot_run_away() {
        for rate in [8000.0, 44_100.0, 96_000.0] {
            let mut haze = Haze::new(rate);
            let mut last = 0.0_f32;
            for i in 0..(20.0 * rate) as usize {
                let x = match i % 1000 {
                    0 => f32::NAN,
                    n if n < 500 => 2.0,
                    _ => -2.0,
                };
                let [l, r] = haze.reflect([x, -x]);
                last = last.max(l.abs()).max(r.abs());
            }
            assert!(last.is_finite() && last < 30.0, "{rate}: {last}");
        }
    }
}
