//! Хэт: шесть расстроенных генераторов и шум через узкую полосу и фильтр ВЧ.

use super::{Model, shifted};
use crate::dsp::drive::Overdrive;
use crate::dsp::env::HitEnv;
use crate::dsp::filter::FixedSvf;
use crate::dsp::metal::Metal;
use crate::dsp::noise::Noise;
use crate::params::{ParamInfo, Unit};

pub struct Hat {
    sample_rate: f32,
    metal: Metal,
    noise: Noise,
    noise_mix: f32,
    band: FixedSvf,
    high: FixedSvf,
    env: HitEnv,
    /// Короткий яркий удар палочкой поверх хвоста.
    stick: HitEnv,
    stick_level: f32,
    drive: Overdrive,
    strength: f32,
}

impl Model for Hat {
    const KNOBS: [ParamInfo; super::KNOBS] = [
        ParamInfo::exponential("Tune", Unit::Hertz, 80.0, 800.0, 205.0),
        // Короткий спад — закрытый хэт, длинный — открытый.
        ParamInfo::exponential("Decay", Unit::Seconds, 0.02, 2.0, 0.09),
        ParamInfo::exponential("Tone", Unit::Hertz, 2_000.0, 14_000.0, 8_000.0),
        ParamInfo::amount("Metal", 0.5),
        ParamInfo::amount("Noise", 0.25),
        ParamInfo::amount("Focus", 0.3),
        ParamInfo::amount("Stick", 0.4),
        ParamInfo::amount("Drive", 0.2),
    ];

    fn new(sample_rate: f32, seed: u32) -> Self {
        let mut stick = HitEnv::new(0.0002, sample_rate);
        stick.set_decay(0.018, sample_rate);
        Self {
            sample_rate,
            metal: Metal::new(),
            noise: Noise::new(seed),
            noise_mix: 0.0,
            band: FixedSvf::new(sample_rate),
            high: FixedSvf::new(sample_rate),
            env: HitEnv::new(0.0004, sample_rate),
            stick,
            stick_level: 0.0,
            drive: Overdrive::default(),
            strength: 0.0,
        }
    }

    fn trigger(&mut self, strength: f32) {
        self.strength = strength;
        self.env.trigger();
        self.stick.trigger();
    }

    fn update(&mut self, knobs: &[f32; super::KNOBS], semitones: f32) {
        let [tune, decay, tone, metal, noise, focus, stick, drive] = *knobs;
        self.metal
            .set(shifted(tune, semitones), metal, self.sample_rate);
        self.band.set(tone, 1.4 * 0.12_f32.powf(focus));
        self.high.set(tone * 0.8, 1.2);
        self.env.set_decay(decay, self.sample_rate);
        self.noise_mix = noise;
        self.stick_level = stick;
        self.drive = Overdrive::new(drive);
    }

    #[inline]
    fn next(&mut self) -> f32 {
        let metal = self.metal.next();
        let source = metal + (self.noise.next() - metal) * self.noise_mix;
        let band = self.band.process(source).band;
        let sound = self.high.process(band).high;
        let env = self.env.next() + self.stick.next() * self.stick_level;
        self.drive.process(4.0 * sound * env * self.strength)
    }

    fn idle(&mut self) {
        self.metal.idle();
        self.noise.next();
    }

    fn is_silent(&self) -> bool {
        self.env.is_silent() && self.stick.is_silent()
    }

    fn reset(&mut self) {
        self.env.reset();
        self.stick.reset();
        self.band.reset();
        self.high.reset();
    }
}
