//! Малый барабан: мембрана из двух контуров и шум пружин через фильтр ВЧ.

use super::{Model, shifted};
use crate::dsp::SILENCE;
use crate::dsp::drive::Overdrive;
use crate::dsp::env::HitEnv;
use crate::dsp::filter::FixedSvf;
use crate::dsp::noise::Noise;
use crate::dsp::pulse::{Pulse, Sweep};
use crate::dsp::resonator::Resonator;
use crate::params::{ParamInfo, Unit};

/// Второй тон круглой мембраны, закреплённой по краю: отношение нулей функций Бесселя.
const SECOND_MODE: f32 = 1.593;
const SWEEP_SECONDS: f32 = 0.012;

pub struct Snare {
    sample_rate: f32,
    low: Resonator,
    high: Resonator,
    pulse: Pulse,
    sweep: Sweep,
    noise: Noise,
    noise_env: HitEnv,
    filter: FixedSvf,
    balance: f32,
    drive: Overdrive,
    strength: f32,
}

impl Model for Snare {
    const KNOBS: [ParamInfo; super::KNOBS] = [
        ParamInfo::exponential("Tune", Unit::Hertz, 90.0, 450.0, 185.0),
        ParamInfo::exponential("Decay", Unit::Seconds, 0.03, 1.0, 0.16),
        ParamInfo::exponential("Snap", Unit::Seconds, 0.03, 1.5, 0.26),
        ParamInfo::exponential("Noise Tone", Unit::Hertz, 300.0, 8_000.0, 1_400.0),
        // 0 — одна мембрана, 1 — один шум.
        ParamInfo::amount("Balance", 0.5),
        ParamInfo::linear("Sweep", Unit::Semitones, 0.0, 24.0, 7.0),
        ParamInfo::exponential("Pulse", Unit::Seconds, 0.0002, 0.002, 0.0007),
        ParamInfo::amount("Drive", 0.2),
    ];

    fn new(sample_rate: f32, seed: u32) -> Self {
        let mut sweep = Sweep::new();
        sweep.set(SWEEP_SECONDS, sample_rate);
        Self {
            sample_rate,
            low: Resonator::new(sample_rate),
            high: Resonator::new(sample_rate),
            pulse: Pulse::new(),
            sweep,
            noise: Noise::new(seed),
            noise_env: HitEnv::new(0.0005, sample_rate),
            filter: FixedSvf::new(sample_rate),
            balance: 0.5,
            drive: Overdrive::default(),
            strength: 0.0,
        }
    }

    fn trigger(&mut self, strength: f32) {
        self.strength = strength;
        self.pulse.trigger(strength);
        self.sweep.trigger();
        self.noise_env.trigger();
    }

    fn update(&mut self, knobs: &[f32; super::KNOBS], semitones: f32) {
        let [tune, decay, snap, tone, balance, sweep, pulse, drive] = *knobs;
        let hz = shifted(tune, semitones + sweep * self.sweep.value);
        self.low.set(hz, decay, 20.0);
        self.high.set(hz * SECOND_MODE, decay * 0.7, 20.0);
        self.noise_env.set_decay(snap, self.sample_rate);
        self.filter.set(tone, 1.2);
        self.pulse.set(pulse, self.sample_rate);
        self.balance = balance;
        self.drive = Overdrive::new(drive);
    }

    #[inline]
    fn next(&mut self) -> f32 {
        self.sweep.next();
        let push = self.pulse.next() * self.pulse.push();
        let body = self.low.process(push) + 0.6 * self.high.process(push);
        let rattle = self.filter.process(self.noise.next()).high;
        let noise = rattle * self.noise_env.next() * self.strength;
        // Равная мощность: в середине слышны оба.
        let body = body * (1.0 - self.balance).sqrt();
        self.drive.process(body + noise * self.balance.sqrt())
    }

    fn idle(&mut self) {
        self.noise.next();
    }

    fn is_silent(&self) -> bool {
        self.pulse.is_done()
            && self.noise_env.is_silent()
            && self.low.amplitude() + self.high.amplitude() < SILENCE
    }

    fn reset(&mut self) {
        self.low.scale(0.0);
        self.high.scale(0.0);
        self.noise_env.reset();
        self.filter.reset();
    }
}
