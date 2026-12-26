//! Предмет, по которому ударили: несколько контуров, каждый со своей высотой и затуханием.

use super::{Model, shifted};
use crate::dsp::SILENCE;
use crate::dsp::env::HitEnv;
use crate::dsp::noise::Noise;
use crate::dsp::pulse::{Pulse, Sweep};
use crate::dsp::resonator::Resonator;
use crate::params::{ParamInfo, Unit};

const MODES: usize = 5;

struct Material {
    ratios: [f32; MODES],
    levels: [f32; MODES],
    /// Насколько быстрее гаснут верхние тоны.
    damping: f32,
}

/// Собственные частоты посчитаны в Wolfram: брусок — корни `cos x · ch x = 1`,
/// мембрана — нули функций Бесселя.
const MATERIALS: [Material; 5] = [
    // Свободный деревянный брусок.
    Material {
        ratios: [1.0, 2.7565, 5.4039, 8.933, 13.3443],
        levels: [1.0, 0.45, 0.25, 0.12, 0.06],
        damping: 1.1,
    },
    // Маримба: брусок подпилен, и второй тон ровно на две октавы выше.
    Material {
        ratios: [1.0, 4.0, 9.2, 16.0, 24.0],
        levels: [1.0, 0.3, 0.12, 0.05, 0.02],
        damping: 0.9,
    },
    // Колокол: гул, основной тон, малая терция, квинта и октава.
    Material {
        ratios: [0.5, 1.0, 1.2, 1.5, 2.0],
        levels: [0.35, 0.7, 0.45, 0.3, 0.5],
        damping: 0.35,
    },
    // Кожа барабана.
    Material {
        ratios: [1.0, 1.5933, 2.1355, 2.2954, 2.6531],
        levels: [1.0, 0.5, 0.35, 0.3, 0.2],
        damping: 0.8,
    },
    // Капля: один чистый тон, остальное сделает ручка `Sweep`.
    Material {
        ratios: [1.0; MODES],
        levels: [1.0, 0.0, 0.0, 0.0, 0.0],
        damping: 0.0,
    },
];

pub struct Modal {
    sample_rate: f32,
    modes: [Resonator; MODES],
    levels: [f32; MODES],
    pulse: Pulse,
    sweep: Sweep,
    noise: Noise,
    noise_env: HitEnv,
    noise_level: f32,
    strength: f32,
}

impl Model for Modal {
    const KNOBS: [ParamInfo; super::KNOBS] = [
        ParamInfo::exponential("Tune", Unit::Hertz, 55.0, 1_760.0, 261.625_58),
        ParamInfo::exponential("Decay", Unit::Seconds, 0.05, 4.0, 0.9),
        ParamInfo::choice("Material", MATERIALS.len(), 1),
        ParamInfo::amount("Hardness", 0.6),
        ParamInfo::amount("Bright", 0.5),
        ParamInfo::linear("Sweep", Unit::Semitones, -24.0, 24.0, 0.0),
        ParamInfo::exponential("Sweep Time", Unit::Seconds, 0.005, 0.4, 0.04),
        ParamInfo::amount("Noise", 0.05),
    ];

    fn new(sample_rate: f32, seed: u32) -> Self {
        let mut noise_env = HitEnv::new(0.0004, sample_rate);
        noise_env.set_decay(0.03, sample_rate);
        Self {
            sample_rate,
            modes: std::array::from_fn(|_| Resonator::new(sample_rate)),
            levels: [0.0; MODES],
            pulse: Pulse::new(),
            sweep: Sweep::new(),
            noise: Noise::new(seed),
            noise_env,
            noise_level: 0.0,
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
            material,
            hardness,
            bright,
            sweep,
            sweep_time,
            noise,
        ] = *knobs;
        let material = &MATERIALS[(material as usize).min(MATERIALS.len() - 1)];
        let hz = shifted(tune, semitones + sweep * self.sweep.value);
        for (index, mode) in self.modes.iter_mut().enumerate() {
            let ratio = material.ratios[index];
            mode.set(
                hz * ratio,
                decay / ratio.max(1.0).powf(material.damping),
                0.0,
            );
            // Тон выше слышимого не звучит совсем, иначе он встал бы не на своё место.
            let audible = hz * ratio < self.sample_rate * 0.45;
            let color = (2.0 * bright).powi(index as i32).min(2.0);
            self.levels[index] = if audible {
                material.levels[index] * color
            } else {
                0.0
            };
        }
        // Мягкая колотушка касается дольше и не будит верхние тоны.
        self.pulse
            .set(0.004 * 0.04_f32.powf(hardness), self.sample_rate);
        self.sweep.set(sweep_time, self.sample_rate);
        self.noise_level = noise;
    }

    #[inline]
    fn next(&mut self) -> f32 {
        self.sweep.next();
        let push = self.pulse.next() * self.pulse.push();
        let mut sum = 0.0;
        for (mode, level) in self.modes.iter_mut().zip(self.levels) {
            sum += mode.process(push) * level;
        }
        sum + self.noise.next() * self.noise_env.next() * self.noise_level * self.strength
    }

    fn is_silent(&self) -> bool {
        self.pulse.is_done()
            && self.noise_env.is_silent()
            && self.modes.iter().all(|mode| mode.amplitude() < SILENCE)
    }

    fn reset(&mut self) {
        self.modes.iter_mut().for_each(|mode| mode.scale(0.0));
        self.noise_env.reset();
    }
}
