//! Глубокая бочка: короткий импульс толкает контур, высота быстро падает, контур долго гудит.

use super::{Model, shifted};
use crate::dsp::SILENCE;
use crate::dsp::drive::saturate;
use crate::dsp::env::HitEnv;
use crate::dsp::noise::Noise;
use crate::dsp::one_pole::OnePoleLp;
use crate::dsp::pulse::{Pulse, Sweep};
use crate::dsp::resonator::Resonator;
use crate::dsp::smooth::Smooth;
use crate::params::{ParamInfo, Unit};

const CLICK_ATTACK: f32 = 0.0003;
/// Спад щелчка на 60 дБ.
const CLICK_DECAY: f32 = 0.014;

pub struct KickDeep {
    sample_rate: f32,
    noise: Noise,
    body: Resonator,
    tone: OnePoleLp,
    drive: Smooth,
    pulse: Pulse,
    sweep: Sweep,
    /// Громкость щелчка. Поднимается от текущего уровня, как и всё остальное.
    click_env: HitEnv,
    click: f32,
    strength: f32,
}

impl Model for KickDeep {
    const KNOBS: [ParamInfo; super::KNOBS] = [
        ParamInfo::exponential("Tune", Unit::Hertz, 30.0, 120.0, 48.0),
        ParamInfo::exponential("Decay", Unit::Seconds, 0.05, 4.0, 0.9),
        ParamInfo::linear("Sweep", Unit::Semitones, 0.0, 36.0, 16.0),
        ParamInfo::exponential("Sweep Time", Unit::Seconds, 0.005, 0.12, 0.025),
        ParamInfo::amount("Click", 0.3),
        ParamInfo::exponential("Tone", Unit::Hertz, 200.0, 16_000.0, 4_000.0),
        ParamInfo::amount("Drive", 0.25),
        // Длинный импульс толкает мягче: в ударе меньше верха.
        ParamInfo::exponential("Pulse", Unit::Seconds, 0.0002, 0.002, 0.0008),
    ];

    fn new(sample_rate: f32, seed: u32) -> Self {
        let mut click_env = HitEnv::new(CLICK_ATTACK, sample_rate);
        click_env.set_decay(CLICK_DECAY, sample_rate);
        Self {
            sample_rate,
            noise: Noise::new(seed),
            body: Resonator::new(sample_rate),
            tone: OnePoleLp::new(),
            drive: Smooth::new(sample_rate),
            pulse: Pulse::new(),
            sweep: Sweep::new(),
            click_env,
            click: 0.0,
            strength: 0.0,
        }
    }

    /// Контур не обнуляется: новый толчок складывается с прежним гулом.
    fn trigger(&mut self, strength: f32) {
        self.strength = strength;
        self.pulse.trigger(strength);
        self.sweep.trigger();
        self.click_env.trigger();
    }

    fn update(&mut self, knobs: &[f32; super::KNOBS], semitones: f32) {
        let [tune, decay, sweep, sweep_time, click, tone, drive, pulse] = *knobs;
        let hz = shifted(tune, semitones + sweep * self.sweep.value);
        self.body.set(hz, decay, 10.0 + 200.0 * drive);
        self.sweep.set(sweep_time, self.sample_rate);
        self.click = click;
        self.tone.set_cutoff(tone, self.sample_rate);
        self.drive.set(drive);
        self.pulse.set(pulse, self.sample_rate);
    }

    #[inline]
    fn next(&mut self) -> f32 {
        let pulse = self.pulse.next();
        let body = self.body.process(pulse * self.pulse.push());
        self.sweep.next();

        let burst = self.noise.next() * self.click_env.next() * self.strength;
        let click = self.click * (0.4 * pulse + 0.6 * burst);

        let gain = 0.6 + 4.0 * self.drive.next();
        let makeup = (1.0 + gain * gain).sqrt() / gain;
        self.tone.process(saturate((body + click) * gain) * makeup)
    }

    fn idle(&mut self) {
        self.noise.next();
    }

    fn is_silent(&self) -> bool {
        self.pulse.is_done()
            && self.click_env.is_silent()
            && self.body.amplitude() < SILENCE
            && self.tone.state.abs() < SILENCE
    }

    fn reset(&mut self) {
        self.body.scale(0.0);
        self.tone.state = 0.0;
        self.click_env.reset();
        self.drive.reset();
    }
}
