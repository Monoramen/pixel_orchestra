//! Ковбелл: два прямоугольных генератора через полосовой фильтр, громкий удар и тихий хвост.

use super::{Model, shifted};
use crate::dsp::drive::Overdrive;
use crate::dsp::env::HitEnv;
use crate::dsp::filter::FixedSvf;
use crate::dsp::osc::{pulse, wrap};
use crate::params::{ParamInfo, Unit};

pub struct Cowbell {
    sample_rate: f32,
    phases: [f32; 2],
    steps: [f32; 2],
    width: f32,
    filter: FixedSvf,
    strike: HitEnv,
    tail: HitEnv,
    tail_level: f32,
    drive: Overdrive,
    strength: f32,
}

impl Model for Cowbell {
    const KNOBS: [ParamInfo; super::KNOBS] = [
        // Высоты TR-808: 540 и 800 Гц, то есть 6,8 полутона.
        ParamInfo::exponential("Tune", Unit::Hertz, 200.0, 1_600.0, 540.0),
        ParamInfo::exponential("Decay", Unit::Seconds, 0.03, 2.0, 0.4),
        ParamInfo::linear("Detune", Unit::Semitones, 0.0, 12.0, 6.8),
        ParamInfo::exponential("Tone", Unit::Hertz, 400.0, 6_000.0, 1_700.0),
        ParamInfo::amount("Focus", 0.3),
        ParamInfo::linear("Width", Unit::Amount, 0.05, 0.5, 0.5),
        ParamInfo::amount("Tail", 0.4),
        ParamInfo::amount("Drive", 0.25),
    ];

    fn new(sample_rate: f32, _: u32) -> Self {
        let mut strike = HitEnv::new(0.0004, sample_rate);
        strike.set_decay(0.04, sample_rate);
        Self {
            sample_rate,
            phases: [0.0, 0.4],
            steps: [0.0; 2],
            width: 0.5,
            filter: FixedSvf::new(sample_rate),
            strike,
            tail: HitEnv::new(0.0004, sample_rate),
            tail_level: 0.0,
            drive: Overdrive::default(),
            strength: 0.0,
        }
    }

    fn trigger(&mut self, strength: f32) {
        self.strength = strength;
        self.strike.trigger();
        self.tail.trigger();
    }

    fn update(&mut self, knobs: &[f32; super::KNOBS], semitones: f32) {
        let [tune, decay, detune, tone, focus, width, tail, drive] = *knobs;
        let hz = shifted(tune, semitones);
        self.steps = [hz, shifted(hz, detune)].map(|hz| (hz / self.sample_rate).min(0.45));
        self.width = width;
        self.filter.set(tone, 1.4 * 0.12_f32.powf(focus));
        self.tail.set_decay(decay, self.sample_rate);
        self.tail_level = tail;
        self.drive = Overdrive::new(drive);
    }

    #[inline]
    fn next(&mut self) -> f32 {
        self.idle();
        let source = pulse(self.phases[0], self.steps[0], self.width)
            + pulse(self.phases[1], self.steps[1], self.width);
        let env = self.strike.next() * (1.0 - self.tail_level) + self.tail.next() * self.tail_level;
        let sound = self.filter.process(source).band;
        self.drive.process(1.3 * sound * env * self.strength)
    }

    fn idle(&mut self) {
        for (phase, step) in self.phases.iter_mut().zip(self.steps) {
            *phase = wrap(*phase + step);
        }
    }

    fn is_silent(&self) -> bool {
        self.strike.is_silent() && self.tail.is_silent()
    }

    fn reset(&mut self) {
        self.strike.reset();
        self.tail.reset();
        self.filter.reset();
    }
}
