//! Воздух: ветер и дождь. Тянется, пока держат ноту.
//!
//! Ветер — шум в узкой полосе, порывы сдвигают её и меняют громкость.
//! Дождь — случайные капли: короткие всплески шума, у каждого своя высота и сила.

use super::{Model, shifted};
use crate::dsp::filter::FixedSvf;
use crate::dsp::noise::Noise;
use crate::dsp::{decay_per_sample, flush};
use crate::params::{ParamInfo, Unit};

/// На столько полутонов порыв поднимает полосу шума.
const GUST_PITCH: f32 = 14.0;
/// Разброс высоты капель в полутонах, в обе стороны.
const DROP_SPREAD: f32 = 9.0;
/// Полоса капли: шире — суше.
const DROP_DAMPING: f32 = 0.7;
/// Средний уровень шума на выходе при любой ширине полосы.
const LOUDNESS: f32 = 0.25;
/// Во столько раз капля громче ровного шума: она короткая.
const DROP_LOUDNESS: f32 = 1.8;

pub struct Air {
    sample_rate: f32,
    noise: Noise,
    /// Когда падает капля и какая она.
    dice: Noise,
    band: FixedSvf,
    band_gain: f32,
    drop: FixedSvf,
    drop_gain: f32,
    drop_level: f32,
    drop_decay: f32,
    /// Вероятность капли на каждом сэмпле.
    drop_chance: f32,
    drop_tone: f32,
    /// Порыв плавно идёт от одного случайного уровня к другому.
    gust_from: f32,
    gust_to: f32,
    gust_phase: f32,
    gust_step: f32,
    gusts: f32,
    air: f32,
    drops: f32,
    strength: f32,
}

impl Air {
    /// Сила порыва от 0 до 1.
    fn gust(&self) -> f32 {
        let part = self.gust_phase * self.gust_phase * (3.0 - 2.0 * self.gust_phase);
        self.gust_from + (self.gust_to - self.gust_from) * part
    }

    /// Случайное число от 0 до 1.
    fn roll(&mut self) -> f32 {
        self.dice.next() * 0.5 + 0.5
    }

    /// Множитель, с которым шум в полосе звучит одинаково громко на любой высоте.
    fn makeup(&self, hz: f32, damping: f32) -> f32 {
        // Мощность белого шума от −1 до 1 — треть, полоса двухполюсного фильтра — π/2 · f / Q.
        let width = std::f32::consts::FRAC_PI_2 * hz * damping / (self.sample_rate / 2.0);
        LOUDNESS / (width / 3.0).sqrt().max(0.01)
    }

    fn fall(&mut self) {
        let force = self.roll();
        self.drop_level = self.drop_level.max(0.15 + 0.85 * force * force);
        let hz = shifted(self.drop_tone, DROP_SPREAD * self.dice.next()).min(12_000.0);
        self.drop.set(hz, DROP_DAMPING);
        self.drop_gain = self.makeup(hz, DROP_DAMPING) * DROP_LOUDNESS;
    }
}

impl Model for Air {
    const KNOBS: [ParamInfo; super::KNOBS] = [
        ParamInfo::exponential("Tone", Unit::Hertz, 80.0, 8_000.0, 500.0),
        // 0 — широкий шорох, 1 — свист.
        ParamInfo::amount("Whistle", 0.4),
        ParamInfo::amount("Gusts", 0.5),
        ParamInfo::exponential("Gust Speed", Unit::Hertz, 0.05, 8.0, 0.5),
        // Капель в секунду.
        ParamInfo::exponential("Drops", Unit::Number, 1.0, 500.0, 40.0),
        ParamInfo::exponential("Drop Tone", Unit::Hertz, 300.0, 9_000.0, 2_500.0),
        ParamInfo::exponential("Drop Decay", Unit::Seconds, 0.002, 0.2, 0.02),
        // 0 — один ветер, 1 — одни капли.
        ParamInfo::amount("Rain", 0.3),
    ];

    fn new(sample_rate: f32, seed: u32) -> Self {
        Self {
            sample_rate,
            noise: Noise::new(seed),
            dice: Noise::new(seed.rotate_left(16) ^ 0x5bd1_e995),
            band: FixedSvf::new(sample_rate),
            band_gain: 0.0,
            drop: FixedSvf::new(sample_rate),
            drop_gain: 0.0,
            drop_level: 0.0,
            drop_decay: 0.0,
            drop_chance: 0.0,
            drop_tone: 2_500.0,
            gust_from: 0.5,
            gust_to: 0.8,
            gust_phase: 0.0,
            gust_step: 0.0,
            gusts: 0.0,
            air: 1.0,
            drops: 0.0,
            strength: 0.0,
        }
    }

    /// Ветер не начинается заново: новая нота продолжает тот же порыв.
    fn trigger(&mut self, strength: f32) {
        self.strength = strength;
    }

    fn update(&mut self, knobs: &[f32; super::KNOBS], semitones: f32) {
        let [
            tone,
            whistle,
            gusts,
            speed,
            drops,
            drop_tone,
            drop_decay,
            rain,
        ] = *knobs;
        self.gusts = gusts;
        self.gust_step = speed / self.sample_rate;
        let lift = GUST_PITCH * gusts * (self.gust() - 0.5);
        let hz = shifted(tone, semitones + lift).clamp(30.0, 12_000.0);
        let damping = 1.4 * (0.1_f32 / 1.4).powf(whistle);
        self.band.set(hz, damping);
        self.band_gain = self.makeup(hz, damping);

        self.drop_chance = drops / self.sample_rate;
        self.drop_tone = shifted(drop_tone, semitones).clamp(30.0, 12_000.0);
        self.drop_decay = decay_per_sample(drop_decay, self.sample_rate);
        self.drop_level = flush(self.drop_level);
        // Равная мощность: в середине слышны оба.
        self.air = (1.0 - rain).sqrt();
        self.drops = rain.sqrt();
    }

    #[inline]
    fn next(&mut self) -> f32 {
        self.gust_phase += self.gust_step;
        if self.gust_phase >= 1.0 {
            self.gust_phase = 0.0;
            self.gust_from = self.gust_to;
            self.gust_to = self.roll();
        }
        if self.roll() < self.drop_chance {
            self.fall();
        }
        let noise = self.noise.next();
        let swell = 1.0 - self.gusts * (1.0 - self.gust());
        let wind = self.band.process(noise).band * self.band_gain * swell;
        let drop = self.drop.process(noise * self.drop_level).band * self.drop_gain;
        self.drop_level *= self.drop_decay;
        (wind * self.air + drop * self.drops) * self.strength
    }

    fn idle(&mut self) {
        self.noise.next();
    }

    /// Сам не затихает: ноту заканчивает огибающая.
    fn is_silent(&self) -> bool {
        false
    }

    fn reset(&mut self) {
        self.band.reset();
        self.drop.reset();
        self.drop_level = 0.0;
    }
}
