//! Удар по ободу: два коротких контура сразу упираются в насыщение.

use super::{Model, shifted};
use crate::dsp::SILENCE;
use crate::dsp::drive::Overdrive;
use crate::dsp::env::HitEnv;
use crate::dsp::noise::Noise;
use crate::dsp::pulse::Pulse;
use crate::dsp::resonator::Resonator;
use crate::params::{ParamInfo, Unit};

pub struct Rim {
    sample_rate: f32,
    low: Resonator,
    high: Resonator,
    pulse: Pulse,
    noise: Noise,
    click_env: HitEnv,
    click: f32,
    balance: f32,
    drive: Overdrive,
    strength: f32,
}

impl Model for Rim {
    const KNOBS: [ParamInfo; super::KNOBS] = [
        ParamInfo::exponential("Tune", Unit::Hertz, 150.0, 1_500.0, 480.0),
        ParamInfo::exponential("Decay", Unit::Seconds, 0.01, 0.5, 0.055),
        ParamInfo::exponential("Ratio", Unit::Number, 1.0, 6.0, 3.55),
        ParamInfo::amount("Balance", 0.5),
        ParamInfo::amount("Click", 0.25),
        ParamInfo::exponential("Click Time", Unit::Seconds, 0.002, 0.05, 0.006),
        ParamInfo::exponential("Pulse", Unit::Seconds, 0.0001, 0.001, 0.0002),
        ParamInfo::amount("Drive", 0.5),
    ];

    fn new(sample_rate: f32, seed: u32) -> Self {
        Self {
            sample_rate,
            low: Resonator::new(sample_rate),
            high: Resonator::new(sample_rate),
            pulse: Pulse::new(),
            noise: Noise::new(seed),
            click_env: HitEnv::new(0.0002, sample_rate),
            click: 0.0,
            balance: 0.5,
            drive: Overdrive::default(),
            strength: 0.0,
        }
    }

    fn trigger(&mut self, strength: f32) {
        self.strength = strength;
        self.pulse.trigger(strength);
        self.click_env.trigger();
    }

    fn update(&mut self, knobs: &[f32; super::KNOBS], semitones: f32) {
        let [tune, decay, ratio, balance, click, click_time, pulse, drive] = *knobs;
        let hz = shifted(tune, semitones);
        self.low.set(hz, decay, 60.0);
        self.high.set(hz * ratio, decay * 0.8, 60.0);
        self.click_env.set_decay(click_time, self.sample_rate);
        self.pulse.set(pulse, self.sample_rate);
        self.click = click;
        self.balance = balance;
        self.drive = Overdrive::new(drive);
    }

    #[inline]
    fn next(&mut self) -> f32 {
        let push = self.pulse.next() * self.pulse.push();
        let low = self.low.process(push) * (1.0 - self.balance).sqrt();
        let high = self.high.process(push) * self.balance.sqrt();
        let click = self.noise.next() * self.click_env.next() * self.click * self.strength;
        self.drive.process(low + high + click)
    }

    fn idle(&mut self) {
        self.noise.next();
    }

    fn is_silent(&self) -> bool {
        self.pulse.is_done()
            && self.click_env.is_silent()
            && self.low.amplitude() + self.high.amplitude() < SILENCE
    }

    fn reset(&mut self) {
        self.low.scale(0.0);
        self.high.scale(0.0);
        self.click_env.reset();
    }
}
