//! Жёсткая бочка: треугольник, скруглённый в синус, резкий спад высоты и щелчок шума.

use super::{Model, shifted};
use crate::dsp::drive::Overdrive;
use crate::dsp::env::HitEnv;
use crate::dsp::noise::Noise;
use crate::dsp::osc::{triangle, wrap};
use crate::dsp::pulse::Sweep;
use crate::params::{ParamInfo, Unit};

const ATTACK: f32 = 0.0004;

pub struct KickHard {
    sample_rate: f32,
    phase: f32,
    step: f32,
    env: HitEnv,
    click_env: HitEnv,
    click: f32,
    noise: Noise,
    sweep: Sweep,
    shape: f32,
    drive: Overdrive,
    strength: f32,
}

impl Model for KickHard {
    const KNOBS: [ParamInfo; super::KNOBS] = [
        ParamInfo::exponential("Tune", Unit::Hertz, 30.0, 160.0, 52.0),
        ParamInfo::exponential("Decay", Unit::Seconds, 0.05, 3.0, 0.45),
        ParamInfo::linear("Punch", Unit::Semitones, 0.0, 60.0, 34.0),
        ParamInfo::exponential("Sweep Time", Unit::Seconds, 0.003, 0.1, 0.014),
        ParamInfo::amount("Noise", 0.2),
        ParamInfo::exponential("Click Time", Unit::Seconds, 0.004, 0.1, 0.012),
        ParamInfo::amount("Drive", 0.3),
        ParamInfo::amount("Shape", 0.2),
    ];

    fn new(sample_rate: f32, seed: u32) -> Self {
        Self {
            sample_rate,
            phase: 0.0,
            step: 0.0,
            env: HitEnv::new(ATTACK, sample_rate),
            click_env: HitEnv::new(ATTACK, sample_rate),
            click: 0.0,
            noise: Noise::new(seed),
            sweep: Sweep::new(),
            shape: 0.0,
            drive: Overdrive::default(),
            strength: 0.0,
        }
    }

    fn trigger(&mut self, strength: f32) {
        self.strength = strength;
        self.env.trigger();
        self.click_env.trigger();
        self.sweep.trigger();
    }

    fn update(&mut self, knobs: &[f32; super::KNOBS], semitones: f32) {
        let [
            tune,
            decay,
            punch,
            sweep_time,
            noise,
            click_time,
            drive,
            shape,
        ] = *knobs;
        let hz = shifted(tune, semitones + punch * self.sweep.value);
        self.step = (hz / self.sample_rate).min(0.45);
        self.sweep.set(sweep_time, self.sample_rate);
        self.env.set_decay(decay, self.sample_rate);
        self.click_env.set_decay(click_time, self.sample_rate);
        self.click = noise;
        self.drive = Overdrive::new(drive);
        self.shape = shape;
    }

    #[inline]
    fn next(&mut self) -> f32 {
        self.phase = wrap(self.phase + self.step);
        self.sweep.next();
        let sharp = triangle(self.phase);
        // Кубическая парабола скругляет вершины треугольника почти в точный синус.
        let round = sharp * (1.5 - 0.5 * sharp * sharp);
        let tone = (round + (sharp - round) * self.shape) * self.env.next();
        let click = self.noise.next() * self.click_env.next() * self.click;
        self.drive.process((tone + click) * self.strength)
    }

    fn idle(&mut self) {
        self.noise.next();
    }

    fn is_silent(&self) -> bool {
        self.env.is_silent() && self.click_env.is_silent()
    }

    /// После тишины волна всегда начинается с нуля, и удар получается плотным.
    fn reset(&mut self) {
        self.phase = 0.0;
        self.env.reset();
        self.click_env.reset();
    }
}
