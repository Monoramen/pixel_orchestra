//! Два генератора и суб: бас, соло и аккорды. Громкостью управляет огибающая дорожки.

use super::{Model, shifted};
use crate::dsp::osc::{pulse, saw, triangle, wrap};
use crate::dsp::smooth::Smooth;
use crate::params::{ParamInfo, Unit};

/// Частота клавиши `BASE_KEY`, до первой октавы.
const MIDDLE_C: f32 = 261.625_58;
/// Голосов бывает восемь, поэтому каждый в отдельности негромкий.
const LEVEL: f32 = 0.65;

#[derive(Default)]
struct Osc {
    phase: f32,
    step: f32,
    /// Пила, прямоугольник, треугольник, синус.
    wave: usize,
}

impl Osc {
    fn set(&mut self, hz: f32, wave: f32, sample_rate: f32) {
        self.step = (hz / sample_rate).clamp(0.0, 0.45);
        self.wave = wave as usize;
    }

    #[inline]
    fn next(&mut self, width: f32) -> f32 {
        self.phase = wrap(self.phase + self.step);
        match self.wave {
            0 => saw(self.phase, self.step),
            // Среднее убирается, иначе узкий импульс сдвинул бы волну вниз.
            1 => pulse(self.phase, self.step, width) + 1.0 - 2.0 * width,
            2 => triangle(self.phase),
            _ => (std::f32::consts::TAU * self.phase).sin(),
        }
    }
}

pub struct DualVco {
    sample_rate: f32,
    first: Osc,
    second: Osc,
    sub: Osc,
    width: Smooth,
    balance: Smooth,
    sub_level: Smooth,
    strength: Smooth,
}

impl Model for DualVco {
    const KNOBS: [ParamInfo; super::KNOBS] = [
        ParamInfo::choice("Wave 1", 4, 0),
        ParamInfo::choice("Wave 2", 4, 0),
        ParamInfo::linear("Interval", Unit::Semitones, -24.0, 24.0, 0.0),
        // В сотых долях полутона.
        ParamInfo::linear("Detune", Unit::Number, 0.0, 50.0, 8.0),
        ParamInfo::linear("Width", Unit::Amount, 0.05, 0.5, 0.5),
        // 0 — только первый генератор, 1 — только второй.
        ParamInfo::amount("Balance", 0.5),
        ParamInfo::amount("Sub", 0.0),
        ParamInfo::linear("Glide", Unit::Seconds, 0.0, 1.0, 0.0),
    ];

    fn new(sample_rate: f32, _: u32) -> Self {
        Self {
            sample_rate,
            first: Osc::default(),
            second: Osc {
                phase: 0.37,
                ..Osc::default()
            },
            sub: Osc::default(),
            width: Smooth::new(sample_rate),
            balance: Smooth::new(sample_rate),
            sub_level: Smooth::new(sample_rate),
            strength: Smooth::new(sample_rate),
        }
    }

    fn trigger(&mut self, strength: f32) {
        self.strength.set(strength);
    }

    fn update(&mut self, knobs: &[f32; super::KNOBS], semitones: f32) {
        let [wave1, wave2, interval, detune, width, balance, sub, _glide] = *knobs;
        let hz = shifted(MIDDLE_C, semitones);
        let second = shifted(hz, interval.round() + detune / 100.0);
        self.first.set(hz, wave1, self.sample_rate);
        self.second.set(second, wave2, self.sample_rate);
        self.sub.set(hz / 2.0, 1.0, self.sample_rate);
        self.width.set(width);
        self.balance.set(balance);
        self.sub_level.set(sub);
    }

    #[inline]
    fn next(&mut self) -> f32 {
        let width = self.width.next();
        let balance = self.balance.next();
        let mix = self.first.next(width) * (1.0 - balance) + self.second.next(width) * balance;
        let sub = self.sub.next(0.5) * self.sub_level.next();
        (mix + 0.7 * sub) * self.strength.next() * LEVEL
    }

    fn is_silent(&self) -> bool {
        false
    }

    fn reset(&mut self) {
        self.width.reset();
        self.balance.reset();
        self.sub_level.reset();
        self.strength.reset();
    }
}
