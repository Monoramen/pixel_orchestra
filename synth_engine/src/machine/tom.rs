//! Том: мембрана, у которой натяжение, а с ним и высота, падает после удара.

use super::{Model, shifted};
use crate::dsp::SILENCE;
use crate::dsp::drive::Overdrive;
use crate::dsp::env::HitEnv;
use crate::dsp::noise::Noise;
use crate::dsp::one_pole::OnePoleLp;
use crate::dsp::pulse::{Pulse, Sweep};
use crate::dsp::resonator::Resonator;
use crate::params::{ParamInfo, Unit};

/// Второй тон мембраны, см. малый барабан.
const SECOND_MODE: f32 = 1.593;

pub struct Tom {
    sample_rate: f32,
    body: Resonator,
    overtone: Resonator,
    skin: f32,
    pulse: Pulse,
    sweep: Sweep,
    noise: Noise,
    noise_env: HitEnv,
    noise_level: f32,
    noise_filter: OnePoleLp,
    drive: Overdrive,
    strength: f32,
}

impl Model for Tom {
    const KNOBS: [ParamInfo; super::KNOBS] = [
        ParamInfo::exponential("Tune", Unit::Hertz, 50.0, 500.0, 120.0),
        ParamInfo::exponential("Decay", Unit::Seconds, 0.05, 2.5, 0.5),
        ParamInfo::linear("Sweep", Unit::Semitones, 0.0, 24.0, 6.0),
        ParamInfo::exponential("Sweep Time", Unit::Seconds, 0.01, 0.4, 0.06),
        ParamInfo::amount("Noise", 0.2),
        ParamInfo::exponential("Noise Tone", Unit::Hertz, 200.0, 12_000.0, 2_500.0),
        ParamInfo::amount("Skin", 0.3),
        ParamInfo::amount("Drive", 0.15),
    ];

    fn new(sample_rate: f32, seed: u32) -> Self {
        let mut pulse = Pulse::new();
        pulse.set(0.0012, sample_rate);
        Self {
            sample_rate,
            body: Resonator::new(sample_rate),
            overtone: Resonator::new(sample_rate),
            skin: 0.0,
            pulse,
            sweep: Sweep::new(),
            noise: Noise::new(seed),
            noise_env: HitEnv::new(0.0006, sample_rate),
            noise_level: 0.0,
            noise_filter: OnePoleLp::new(),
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
        let [
            tune,
            decay,
            sweep,
            sweep_time,
            noise,
            noise_tone,
            skin,
            drive,
        ] = *knobs;
        let hz = shifted(tune, semitones + sweep * self.sweep.value);
        self.body.set(hz, decay, 15.0);
        self.overtone.set(hz * SECOND_MODE, decay * 0.4, 15.0);
        self.sweep.set(sweep_time, self.sample_rate);
        self.noise_env.set_decay(decay * 0.35, self.sample_rate);
        self.noise_filter.set_cutoff(noise_tone, self.sample_rate);
        self.noise_level = noise;
        self.skin = skin;
        self.drive = Overdrive::new(drive);
    }

    #[inline]
    fn next(&mut self) -> f32 {
        self.sweep.next();
        let push = self.pulse.next() * self.pulse.push();
        let body = self.body.process(push) + self.skin * self.overtone.process(push);
        let hiss = self.noise_filter.process(self.noise.next()) * self.noise_level;
        self.drive
            .process(body + hiss * self.noise_env.next() * self.strength)
    }

    fn idle(&mut self) {
        self.noise.next();
    }

    fn is_silent(&self) -> bool {
        self.pulse.is_done()
            && self.noise_env.is_silent()
            && self.body.amplitude() + self.overtone.amplitude() < SILENCE
    }

    fn reset(&mut self) {
        self.body.scale(0.0);
        self.overtone.scale(0.0);
        self.noise_env.reset();
        self.noise_filter.state = 0.0;
    }
}
