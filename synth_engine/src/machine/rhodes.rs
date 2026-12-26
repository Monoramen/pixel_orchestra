//! Электропиано: молоточек бьёт по стальному камертону, а магнитный датчик превращает
//! его качания в ток. Характер звука рождает датчик: чем сильнее удар, тем больше гармоник.

use std::f32::consts::PI;

use super::{Model, shifted};
use crate::dsp::SILENCE;
use crate::dsp::env::HitEnv;
use crate::dsp::noise::Noise;
use crate::dsp::one_pole::OnePoleLp;
use crate::dsp::oversample::Oversampler;
use crate::dsp::pulse::Pulse;
use crate::dsp::resonator::Resonator;
use crate::dsp::smooth::Smooth;
use crate::params::{ParamInfo, Unit};

/// Частота клавиши `BASE_KEY`, до первой октавы.
const MIDDLE_C: f32 = 261.625_58;
/// Голосов бывает восемь, поэтому каждый в отдельности негромкий.
const LEVEL: f32 = 0.62;

/// Верхние тоны стержня, закреплённого с одного конца: корни `cos x · ch x = −1`.
const OVERTONES: [f32; 2] = [6.2669, 17.5475];
/// Во сколько раз они гаснут быстрее основного тона.
const OVERTONE_DECAY: [f32; 2] = [0.12, 0.04];
/// Их размах при полной ручке `Bell`: датчик слышит скорость, поэтому высокое усиливает сам.
const OVERTONE_LEVEL: [f32; 2] = [0.16, 0.04];

/// Насколько резонатор камертона расстроен с самим камертоном, в полутонах: отсюда медленное биение.
const BAR_DETUNE: f32 = 0.03;
/// Потери при большом размахе: частые удары по одной клавише не раскачивают камертон без конца.
const LOSS: f32 = 2.0;
/// Сдвиг от середины магнита, при котором поток меняется ровнее всего и чётных гармоник почти нет: 1/√3.
const EVEN_FIELD: f32 = 0.577_35;

pub struct Rhodes {
    sample_rate: f32,
    tine: Resonator,
    bar: Resonator,
    overtones: [Resonator; 2],
    hammer: Pulse,
    /// Короткий край того же удара: он будит обертоны.
    tip: Pulse,
    pickup: Pickup,
    noise: Noise,
    noise_env: HitEnv,
    noise_color: OnePoleLp,
    /// Сила последнего удара и она же с учётом ручки `Touch`.
    strength: f32,
    force: f32,
    /// Доля камертона в звуке: выше слышимого он молчит.
    tine_level: f32,
    bar_level: f32,
    overtone_levels: [f32; 2],
    thump: f32,
}

impl Model for Rhodes {
    const KNOBS: [ParamInfo; super::KNOBS] = [
        ParamInfo::exponential("Decay", Unit::Seconds, 0.3, 15.0, 7.0),
        ParamInfo::amount("Hardness", 0.3),
        ParamInfo::amount("Bell", 0.22),
        // 0 — камертон сбоку от датчика, тепло; 1 — точно напротив, звучит октавой выше.
        ParamInfo::amount("Pickup", 0.35),
        // Как близко датчик: чем ближе, тем сильнее «рычит» громкая нота.
        ParamInfo::amount("Bark", 0.35),
        ParamInfo::amount("Tone Bar", 0.3),
        ParamInfo::amount("Thump", 0.1),
        // 0 — все удары одинаковы, 1 — сила полностью зависит от нажатия.
        ParamInfo::amount("Touch", 0.95),
    ];

    fn new(sample_rate: f32, seed: u32) -> Self {
        let mut noise_env = HitEnv::new(0.0008, sample_rate);
        noise_env.set_decay(0.06, sample_rate);
        let mut noise_color = OnePoleLp::new();
        noise_color.set_cutoff(450.0, sample_rate);
        Self {
            sample_rate,
            tine: Resonator::new(sample_rate),
            bar: Resonator::new(sample_rate),
            overtones: std::array::from_fn(|_| Resonator::new(sample_rate)),
            hammer: Pulse::new(),
            tip: Pulse::new(),
            pickup: Pickup::new(sample_rate),
            noise: Noise::new(seed),
            noise_env,
            noise_color,
            strength: 0.0,
            force: 0.0,
            tine_level: 0.0,
            bar_level: 0.0,
            overtone_levels: [0.0; 2],
            thump: 0.0,
        }
    }

    fn trigger(&mut self, strength: f32) {
        self.strength = strength;
        self.hammer.trigger(1.0);
        self.tip.trigger(1.0);
        self.noise_env.trigger();
    }

    fn update(&mut self, knobs: &[f32; super::KNOBS], semitones: f32) {
        let [decay, hardness, bell, position, bark, bar, thump, touch] = *knobs;
        let rate = self.sample_rate;
        self.force = 1.0 - touch * (1.0 - self.strength);

        let hz = shifted(MIDDLE_C, semitones);
        // Короткие камертоны верхних нот гаснут быстрее и качаются меньше.
        let height = hz / MIDDLE_C;
        let decay = (decay * height.powf(-0.4)).clamp(0.1, 20.0);
        let is_audible = |hz: f32| hz < rate * 0.45;
        self.tine.set(hz, decay, LOSS);
        self.bar.set(shifted(hz, BAR_DETUNE), decay, LOSS);
        self.tine_level = if is_audible(hz) { 1.0 } else { 0.0 };
        self.bar_level = 0.5 * bar * self.tine_level;

        // Твёрдый молоточек и сильный удар звонче: обертоны растут быстрее самой ноты.
        let brightness = bell * (0.3 + 1.4 * hardness) * (0.2 + 0.8 * self.force);
        for (index, overtone) in self.overtones.iter_mut().enumerate() {
            let hz = hz * OVERTONES[index];
            overtone.set(hz, decay * OVERTONE_DECAY[index], 0.0);
            self.overtone_levels[index] = if is_audible(hz) {
                OVERTONE_LEVEL[index] * brightness
            } else {
                0.0
            };
        }
        // Мягкий молоточек касается дольше, и нота начинается без щелчка. Но касание короче
        // периода, иначе толчок гасил бы сам себя, а короче четырёх сэмплов горб теряет форму.
        let softness = 0.55 - 0.35 * hardness;
        let contact = |hz: f32| (softness / hz).clamp(4.0 / rate, 0.004);
        self.hammer.set(contact(hz), rate);
        self.tip.set(contact(hz * OVERTONES[0]), rate);

        self.pickup
            .set(hz.min(rate * 0.45), position, bark, height.powf(-0.2));
        self.thump = thump * (0.5 + hardness);
    }

    #[inline]
    fn next(&mut self) -> f32 {
        let hit = self.hammer.next() * self.hammer.push() * self.force;
        let tip = self.tip.next() * self.tip.push() * self.force;
        let mut swing =
            self.tine.process(hit) * self.tine_level + self.bar.process(hit) * self.bar_level;
        for (overtone, level) in self.overtones.iter_mut().zip(self.overtone_levels) {
            swing += overtone.process(tip) * level;
        }
        let thump = self.noise_color.process(self.noise.next()) * self.noise_env.next();
        (self.pickup.process(swing) + thump * self.thump * self.force) * LEVEL
    }

    fn is_silent(&self) -> bool {
        self.hammer.is_done()
            && self.noise_env.is_silent()
            && self.tine.amplitude() < SILENCE
            && self.bar.amplitude() < SILENCE
            && self.overtones.iter().all(|tone| tone.amplitude() < SILENCE)
    }

    fn reset(&mut self) {
        self.tine.scale(0.0);
        self.bar.scale(0.0);
        self.overtones.iter_mut().for_each(|tone| tone.scale(0.0));
        self.noise_env.reset();
        self.pickup.reset();
    }
}

/// Магнитный датчик. Поток через катушку зависит от места камертона как `1 / (1 + u²)`,
/// а ток — это скорость, с которой поток меняется.
struct Pickup {
    sample_rate: f32,
    oversampler: Oversampler,
    /// Сдвиг камертона от середины магнита.
    offset: Smooth,
    /// Размах камертона, измеренный в ширинах магнита.
    reach: Smooth,
    gain: Smooth,
    flux: f32,
}

impl Pickup {
    fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            oversampler: Oversampler::new(),
            offset: Smooth::new(sample_rate),
            reach: Smooth::new(sample_rate),
            gain: Smooth::new(sample_rate),
            flux: 0.0,
        }
    }

    fn set(&mut self, hz: f32, position: f32, bark: f32, size: f32) {
        let offset = EVEN_FIELD * (1.0 - position);
        let reach = 0.12 * 12.0_f32.powf(bark);
        self.offset.set(offset);
        self.reach.set(reach * size.min(1.5));
        // Близкий датчик громче. Ручки меняют окраску, а не громкость, поэтому усиление
        // делится на размах первой и второй гармоник.
        let slope = 2.0 * offset / (1.0 + offset * offset).powi(2);
        let loudness = reach * slope.hypot(reach) / (1.0 + reach * reach);
        // Разность соседних сэмплов растёт с частотой, деление возвращает основной тон к единице.
        let speed = 2.0 * (PI * hz.max(20.0) / self.sample_rate).sin();
        self.gain.set(1.0 / (loudness * speed));
    }

    #[inline]
    fn process(&mut self, swing: f32) -> f32 {
        let offset = self.offset.next();
        let x = swing * self.reach.next();
        let rest = 1.0 + offset * offset;
        // Отличие потока от покоя. Записано без вычитания близких чисел: тихий хвост не шумит.
        let flux = self.oversampler.process(x, |x| {
            let place = offset + x;
            x * (offset + place) / (rest * (1.0 + place * place))
        });
        let speed = flux - self.flux;
        self.flux = flux;
        speed * self.gain.next()
    }

    fn reset(&mut self) {
        self.oversampler.reset();
        self.offset.reset();
        self.reach.reset();
        self.gain.reset();
        self.flux = 0.0;
    }
}
