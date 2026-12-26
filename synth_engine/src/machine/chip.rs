//! Звуковой чип старой приставки: простая волна, однобитный шум, аккорды перебором нот.

use super::{Model, shifted};
use crate::dsp::crush::Crush;
use crate::dsp::env::HitEnv;
use crate::dsp::noise::Noise;
use crate::dsp::osc::{pulse, triangle, wrap};
use crate::dsp::pulse::Sweep;
use crate::params::{ParamInfo, Unit};

/// Доля периода, когда волна вверху. После них идёт треугольник.
const WIDTHS: [f32; 3] = [0.125, 0.25, 0.5];
/// Наборы нот, которые чип быстро перебирает вместо аккорда.
const ARPS: [&[f32]; 5] = [
    &[0.0],
    &[0.0, 12.0],
    &[0.0, 4.0, 7.0],
    &[0.0, 3.0, 7.0],
    &[0.0, 7.0, 12.0],
];

/// Кадров в секунду у старого телевизора: раз в кадр чип меняет ноту.
const ARP_HZ: f32 = 50.0;
/// Во сколько раз шум «выше» волны.
const NOISE_RATIO: f32 = 16.0;
const ATTACK: f32 = 0.0003;

pub struct Chip {
    sample_rate: f32,
    phase: f32,
    step: f32,
    /// Номер в `WIDTHS`, а за его концом — треугольник.
    wave: usize,
    noise: Noise,
    noise_phase: f32,
    noise_value: f32,
    noise_mix: f32,
    crush: Crush,
    env: HitEnv,
    strength: f32,
    sweep: Sweep,
    /// Сэмплов с последнего удара.
    age: f32,
}

impl Model for Chip {
    const KNOBS: [ParamInfo; super::KNOBS] = [
        ParamInfo::exponential("Tune", Unit::Hertz, 40.0, 2_000.0, 220.0),
        ParamInfo::exponential("Decay", Unit::Seconds, 0.03, 2.0, 0.3),
        ParamInfo::linear("Sweep", Unit::Semitones, -36.0, 36.0, 0.0),
        ParamInfo::exponential("Sweep Time", Unit::Seconds, 0.005, 0.4, 0.06),
        ParamInfo::choice("Wave", WIDTHS.len() + 1, 2),
        ParamInfo::amount("Noise", 0.0),
        ParamInfo::choice("Arp", ARPS.len(), 0),
        ParamInfo::amount("Crush", 0.3),
    ];

    fn new(sample_rate: f32, seed: u32) -> Self {
        Self {
            sample_rate,
            phase: 0.0,
            step: 0.0,
            wave: 0,
            noise: Noise::new(seed),
            noise_phase: 0.0,
            noise_value: 1.0,
            noise_mix: 0.0,
            crush: Crush::new(),
            env: HitEnv::new(ATTACK, sample_rate),
            strength: 0.0,
            sweep: Sweep::new(),
            age: 0.0,
        }
    }

    fn trigger(&mut self, strength: f32) {
        self.strength = strength;
        self.env.trigger();
        self.sweep.trigger();
        self.age = 0.0;
    }

    fn update(&mut self, knobs: &[f32; super::KNOBS], semitones: f32) {
        let [tune, decay, sweep, sweep_time, wave, noise, arp, crush] = *knobs;

        let notes = ARPS[(arp as usize).min(ARPS.len() - 1)];
        let frame = (self.age / self.sample_rate * ARP_HZ) as usize;
        let shift = semitones + sweep * self.sweep.value + notes[frame % notes.len()];
        let hz = shifted(tune, shift).clamp(1.0, self.sample_rate * 0.45);

        self.step = hz / self.sample_rate;
        self.wave = wave as usize;
        self.noise_mix = noise;
        self.sweep.set(sweep_time, self.sample_rate);
        self.env.set_decay(decay, self.sample_rate);
        self.crush.set(crush, self.sample_rate);
    }

    #[inline]
    fn next(&mut self) -> f32 {
        self.phase = wrap(self.phase + self.step);
        self.noise_phase += (self.step * NOISE_RATIO).min(1.0);
        if self.noise_phase >= 1.0 {
            self.noise_phase -= 1.0;
            self.noise_value = self.noise.next().signum();
        }
        self.age += 1.0;
        self.sweep.next();
        let tone = match WIDTHS.get(self.wave) {
            Some(width) => pulse(self.phase, self.step, *width),
            None => triangle(self.phase),
        };
        let mixed = tone + (self.noise_value - tone) * self.noise_mix;
        self.crush.process(mixed * self.env.next() * self.strength)
    }

    fn is_silent(&self) -> bool {
        self.env.is_silent()
    }

    fn reset(&mut self) {
        self.env.reset();
        self.crush.reset();
    }
}
