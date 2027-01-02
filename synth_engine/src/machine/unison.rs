//! До четырнадцати расстроенных копий одной волны. Какой именно — говорит [`Wave`]:
//! посчитанной ([`super::spectra`]) или из таблицы ([`super::wavetable`]).
//! Копии сами понемногу дышат (`Motion`), поэтому долгая нота не стоит на месте.

use super::{KNOBS, Model, shifted};
use crate::dsp::noise::Noise;
use crate::dsp::osc::wrap;
use crate::dsp::smooth::Smooth;
use crate::params::{ParamInfo, Unit};

/// Частота клавиши `BASE_KEY`, до первой октавы.
const MIDDLE_C: f32 = 261.625_58;
const COPIES: usize = 14;
/// Голосов бывает восемь, поэтому каждый в отдельности негромкий.
const LEVEL: f32 = 0.6;
/// Доля частоты дискретизации, выше которой гармоник быть не должно.
const TOP: f32 = 0.45;
/// Самое медленное дыхание копии, периодов в секунду. Каждая следующая чуть быстрее.
const SLOWEST: f32 = 0.07;
const FASTER: f32 = 0.19;
/// Насколько дыхание сдвигает вторую ручку.
const SWAY: f32 = 0.3;

/// Синус с фазой в периодах, от 0 до 1. Многочлен быстрее `sin`, а отличие от него меньше 0,0002.
#[inline]
pub fn sine(phase: f32) -> f32 {
    let x = crate::dsp::osc::triangle(phase);
    let square = x * x;
    x * (1.570_626_8 + square * (-0.643_229_2 + square * 0.072_710_2))
}

pub trait Wave {
    /// Первые две ручки: какая волна и насколько она изменена.
    const CHOICE: ParamInfo;
    const CHANGE: ParamInfo;

    /// `choice` — первая ручка. `room` — сколько гармоник помещается ниже предела слышимого
    /// у самой высокой копии.
    fn new(choice: usize, room: f32) -> Self;
    /// Во сколько раз второй генератор копии быстрее первого.
    fn ratio(&self) -> f32 {
        1.0
    }
    fn at(&self, copy: &Copy, change: f32) -> f32;
}

#[derive(Clone, Copy, Default)]
pub struct Copy {
    pub phase: f32,
    pub step: f32,
    /// Фаза второго генератора. Он идёт сам, потому что отношение бывает не целым.
    pub modulator: f32,
    breath: f32,
    /// Сдвиг второй ручки от дыхания.
    sway: f32,
}

pub struct Unison<W> {
    sample_rate: f32,
    wave: W,
    copies: [Copy; COPIES],
    count: usize,
    sub: Copy,
    noise: Noise,
    change: Smooth,
    /// Чем больше копий, тем каждая тише.
    share: Smooth,
    sub_level: Smooth,
    noise_level: Smooth,
    strength: Smooth,
}

impl<W: Wave> Model for Unison<W> {
    const KNOBS: [ParamInfo; KNOBS] = [
        W::CHOICE,
        W::CHANGE,
        // Одна копия или больше, счёт от нуля.
        ParamInfo::choice("Copies", COPIES, 2),
        // На сколько сотых полутона разошлись крайние копии от середины.
        ParamInfo::linear("Detune", Unit::Number, 0.0, 50.0, 12.0),
        ParamInfo::amount("Motion", 0.3),
        ParamInfo::amount("Sub", 0.0),
        ParamInfo::amount("Noise", 0.0),
        ParamInfo::linear("Glide", Unit::Seconds, 0.0, 1.0, 0.0),
    ];

    fn new(sample_rate: f32, seed: u32) -> Self {
        let mut noise = Noise::new(seed);
        // Копии начинают вразнобой, иначе первые мгновения они звучали бы как одна громкая.
        let copies = std::array::from_fn(|_| {
            let mut any = || wrap(0.5 + 0.499 * noise.next());
            Copy {
                phase: any(),
                modulator: any(),
                breath: any(),
                ..Copy::default()
            }
        });
        Self {
            sample_rate,
            wave: W::new(0, 1.0),
            copies,
            count: 1,
            sub: Copy::default(),
            noise,
            change: Smooth::new(sample_rate),
            share: Smooth::new(sample_rate),
            sub_level: Smooth::new(sample_rate),
            noise_level: Smooth::new(sample_rate),
            strength: Smooth::new(sample_rate),
        }
    }

    fn trigger(&mut self, strength: f32) {
        self.strength.set(strength);
    }

    fn update(&mut self, knobs: &[f32; KNOBS], semitones: f32) {
        let [choice, change, copies, detune, motion, sub, noise, _glide] = *knobs;
        self.count = (copies as usize + 1).min(COPIES);
        let hz = shifted(MIDDLE_C, semitones);
        let middle = (self.count - 1) as f32 / 2.0;
        let mut highest = 0.0_f32;
        for (index, copy) in self.copies[..self.count].iter_mut().enumerate() {
            let side = if middle > 0.0 {
                index as f32 / middle - 1.0
            } else {
                0.0
            };
            let step = shifted(hz, side * detune / 100.0) / self.sample_rate;
            copy.step = step.clamp(0.0, TOP);
            copy.sway = SWAY * motion * sine(copy.breath);
            highest = highest.max(copy.step);
        }
        self.wave = W::new(choice as usize, TOP / highest.max(1e-6));
        self.sub.step = (hz / 2.0 / self.sample_rate).clamp(0.0, TOP);
        self.change.set(change);
        self.share.set(1.0 / (self.count as f32).sqrt());
        self.sub_level.set(sub);
        self.noise_level.set(noise);
    }

    #[inline]
    fn next(&mut self) -> f32 {
        let change = self.change.next();
        let ratio = self.wave.ratio();
        let breath = SLOWEST / self.sample_rate;
        let mut sum = 0.0;
        for (index, copy) in self.copies[..self.count].iter_mut().enumerate() {
            copy.phase = wrap(copy.phase + copy.step);
            let modulator = copy.modulator + copy.step * ratio;
            copy.modulator = modulator - modulator as i32 as f32;
            copy.breath = wrap(copy.breath + breath * (1.0 + FASTER * index as f32));
            sum += self.wave.at(copy, (change + copy.sway).clamp(0.0, 1.0));
        }
        self.sub.phase = wrap(self.sub.phase + self.sub.step);
        let sub = sine(self.sub.phase) * self.sub_level.next();
        let noise = self.noise.next() * self.noise_level.next();
        (sum * self.share.next() + 0.8 * sub + 0.4 * noise) * self.strength.next() * LEVEL
    }

    fn is_silent(&self) -> bool {
        false
    }

    fn reset(&mut self) {
        for smooth in [
            &mut self.change,
            &mut self.share,
            &mut self.sub_level,
            &mut self.noise_level,
            &mut self.strength,
        ] {
            smooth.reset();
        }
    }
}
