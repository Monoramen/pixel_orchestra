//! Тарелка: металл в двух полосах. Верх гаснет быстро, середина поёт дольше.

use super::{Model, shifted};
use crate::dsp::drive::Overdrive;
use crate::dsp::env::HitEnv;
use crate::dsp::filter::FixedSvf;
use crate::dsp::metal::Metal;
use crate::dsp::noise::Noise;
use crate::params::{ParamInfo, Unit};

pub struct Cymbal {
    sample_rate: f32,
    metal: Metal,
    noise: Noise,
    noise_mix: f32,
    middle: FixedSvf,
    top: FixedSvf,
    long: HitEnv,
    short: HitEnv,
    shimmer: f32,
    drive: Overdrive,
    strength: f32,
}

impl Model for Cymbal {
    const KNOBS: [ParamInfo; super::KNOBS] = [
        ParamInfo::exponential("Tune", Unit::Hertz, 80.0, 900.0, 260.0),
        ParamInfo::exponential("Decay", Unit::Seconds, 0.1, 4.0, 1.6),
        ParamInfo::exponential("Tone", Unit::Hertz, 1_500.0, 8_000.0, 3_800.0),
        // Сколько верха и как долго он держится.
        ParamInfo::amount("Shimmer", 0.5),
        ParamInfo::amount("Metal", 0.55),
        ParamInfo::amount("Noise", 0.3),
        ParamInfo::amount("Focus", 0.2),
        ParamInfo::amount("Drive", 0.1),
    ];

    fn new(sample_rate: f32, seed: u32) -> Self {
        Self {
            sample_rate,
            metal: Metal::new(),
            noise: Noise::new(seed),
            noise_mix: 0.0,
            middle: FixedSvf::new(sample_rate),
            top: FixedSvf::new(sample_rate),
            long: HitEnv::new(0.001, sample_rate),
            short: HitEnv::new(0.0004, sample_rate),
            shimmer: 0.0,
            drive: Overdrive::default(),
            strength: 0.0,
        }
    }

    fn trigger(&mut self, strength: f32) {
        self.strength = strength;
        self.long.trigger();
        self.short.trigger();
    }

    fn update(&mut self, knobs: &[f32; super::KNOBS], semitones: f32) {
        let [tune, decay, tone, shimmer, metal, noise, focus, drive] = *knobs;
        self.metal
            .set(shifted(tune, semitones), metal, self.sample_rate);
        self.middle.set(tone, 1.4 * 0.12_f32.powf(focus));
        self.top.set(tone * 2.2, 1.2);
        self.long.set_decay(decay, self.sample_rate);
        self.short
            .set_decay(decay * (0.15 + 0.6 * shimmer), self.sample_rate);
        self.shimmer = shimmer;
        self.noise_mix = noise;
        self.drive = Overdrive::new(drive);
    }

    #[inline]
    fn next(&mut self) -> f32 {
        let metal = self.metal.next();
        let source = metal + (self.noise.next() - metal) * self.noise_mix;
        let middle = self.middle.process(source).band * self.long.next();
        let top = self.top.process(source).high * self.short.next();
        let sound = 1.8 * middle + (0.6 + 1.6 * self.shimmer) * top;
        self.drive.process(sound * self.strength)
    }

    fn idle(&mut self) {
        self.metal.idle();
        self.noise.next();
    }

    fn is_silent(&self) -> bool {
        self.long.is_silent() && self.short.is_silent()
    }

    fn reset(&mut self) {
        self.long.reset();
        self.short.reset();
        self.middle.reset();
        self.top.reset();
    }
}
