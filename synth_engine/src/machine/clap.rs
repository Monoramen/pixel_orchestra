//! Хлопок: несколько ладоней чуть вразнобой, потом короткий отзвук комнаты.

use super::{Model, shifted};
use crate::dsp::drive::Overdrive;
use crate::dsp::env::HitEnv;
use crate::dsp::filter::FixedSvf;
use crate::dsp::noise::Noise;
use crate::params::{ParamInfo, Unit};

/// Спад каждого всплеска.
const BURST_DECAY: f32 = 0.022;
const MAX_BURSTS: usize = 6;

pub struct Clap {
    sample_rate: f32,
    noise: Noise,
    filter: FixedSvf,
    burst: HitEnv,
    tail: HitEnv,
    tail_level: f32,
    /// Сколько всплесков уже было.
    done: usize,
    bursts: usize,
    /// Сэмплов до следующего всплеска.
    until: f32,
    spread: f32,
    air: f32,
    drive: Overdrive,
    strength: f32,
}

impl Model for Clap {
    const KNOBS: [ParamInfo; super::KNOBS] = [
        ParamInfo::exponential("Tone", Unit::Hertz, 400.0, 4_000.0, 1_150.0),
        ParamInfo::exponential("Tail", Unit::Seconds, 0.03, 2.0, 0.3),
        ParamInfo::exponential("Spread", Unit::Seconds, 0.003, 0.04, 0.0105),
        ParamInfo::linear("Bursts", Unit::Number, 1.0, MAX_BURSTS as f32, 3.0),
        ParamInfo::amount("Room", 0.55),
        ParamInfo::amount("Focus", 0.45),
        ParamInfo::amount("Air", 0.25),
        ParamInfo::amount("Drive", 0.3),
    ];

    fn new(sample_rate: f32, seed: u32) -> Self {
        let mut burst = HitEnv::new(0.0004, sample_rate);
        burst.set_decay(BURST_DECAY, sample_rate);
        Self {
            sample_rate,
            noise: Noise::new(seed),
            filter: FixedSvf::new(sample_rate),
            burst,
            tail: HitEnv::new(0.0008, sample_rate),
            tail_level: 0.0,
            done: MAX_BURSTS,
            bursts: 1,
            until: 0.0,
            spread: 0.0,
            air: 0.0,
            drive: Overdrive::default(),
            strength: 0.0,
        }
    }

    fn trigger(&mut self, strength: f32) {
        self.strength = strength;
        self.done = 0;
        self.until = 0.0;
    }

    fn update(&mut self, knobs: &[f32; super::KNOBS], semitones: f32) {
        let [tone, tail, spread, bursts, room, focus, air, drive] = *knobs;
        self.filter
            .set(shifted(tone, semitones), 1.4 * 0.1_f32.powf(focus));
        self.tail.set_decay(tail, self.sample_rate);
        self.spread = spread * self.sample_rate;
        self.bursts = bursts.round() as usize;
        self.tail_level = room;
        self.air = air;
        self.drive = Overdrive::new(drive);
    }

    #[inline]
    fn next(&mut self) -> f32 {
        if self.done < self.bursts {
            if self.until <= 0.0 {
                self.burst.trigger();
                self.done += 1;
                self.until += self.spread;
                if self.done == self.bursts {
                    self.tail.trigger();
                }
            }
            self.until -= 1.0;
        }
        let bands = self.filter.process(self.noise.next());
        let env = self.burst.next() + self.tail.next() * self.tail_level;
        let clap = 2.0 * bands.band + self.air * bands.high;
        self.drive.process(clap * env * self.strength)
    }

    fn idle(&mut self) {
        self.noise.next();
    }

    fn is_silent(&self) -> bool {
        self.done >= self.bursts && self.burst.is_silent() && self.tail.is_silent()
    }

    fn reset(&mut self) {
        self.burst.reset();
        self.tail.reset();
        self.filter.reset();
    }
}
