//! Голос: одна звучащая нота. Машина → перегруз → фильтр → усилитель.

use std::ops::Range;

use crate::dsp::SILENCE;
use crate::dsp::adsr::Adsr;
use crate::dsp::comb::Comb;
use crate::dsp::drive::Overdrive;
use crate::dsp::filter::{Ladder, LadderTuning, Svf, SvfTuning, integrator};
use crate::dsp::noise::Noise;
use crate::dsp::oversample::Oversampler;
use crate::dsp::smooth::Smooth;
use crate::dsp::vowel::Vowel;
use crate::lfo::choose;
use crate::machine::{KNOBS, Machine};
use crate::track::{FilterType, Units};
use crate::{BASE_KEY, MachineKind, ParamId};

/// Срез догоняет огибающую так быстро, чтобы и шаг расчётов не был слышен, и щипок остался резким.
const CUTOFF_SMOOTH: f32 = 0.0005;
/// Наибольший разброс от ручки `Drift`: полутоны, октавы среза, доля громкости.
const DRIFT: [f32; 3] = [0.3, 0.4, 0.15];

/// Все ручки обеих огибающих лежат между этими двумя.
const ENVELOPES: Range<usize> = ParamId::AmpAttack.index()..ParamId::FilterDepth.index();

pub(crate) struct Voice {
    kind: MachineKind,
    sample_rate: f32,
    machine: Machine,
    amp: Adsr,
    filter_env: Adsr,
    /// Положения, для которых огибающие уже рассчитаны: логарифмы и степени дорогие.
    envelopes: [f32; ENVELOPES.end - ENVELOPES.start],
    filter_type: FilterType,
    svf: Svf,
    /// Второе звено для `High24`.
    steep: Svf,
    comb: Comb,
    vowel: Vowel,
    ladder: Ladder,
    oversampler: Oversampler,
    cutoff: Smooth,
    /// Затухание у двухполюсного фильтра, обратная связь у лестницы.
    resonance: Smooth,
    drive: Smooth,
    level: Smooth,
    dice: Noise,
    drift: [f32; 3],
    key: u8,
    /// Клавиша уже отпущена.
    released: bool,
    /// Клавишу отпустили, но ноту держит педаль.
    pub on_pedal: bool,
    /// Нынешняя высота в клавишах: при `Glide` едет от прошлой ноты.
    pitch: f32,
    active: bool,
    /// Струна гитары, на которой звучит нота.
    pub string: Option<usize>,
    /// Сколько секунд назад началась нота.
    pub age: f32,
    /// Порядковый номер ноты: отбирают самый старый голос.
    pub started: u32,
}

impl Voice {
    pub fn new(kind: MachineKind, sample_rate: f32, seed: u32) -> Self {
        Self {
            kind,
            sample_rate,
            machine: Machine::new(kind, sample_rate, seed),
            amp: Adsr::new(sample_rate),
            filter_env: Adsr::new(sample_rate),
            envelopes: [f32::NAN; ENVELOPES.end - ENVELOPES.start],
            filter_type: FilterType::Low12,
            svf: Svf::default(),
            steep: Svf::default(),
            comb: Comb::new(sample_rate),
            vowel: Vowel::default(),
            ladder: Ladder::default(),
            oversampler: Oversampler::new(),
            // Фильтр работает на удвоенной частоте, а срез меняется на обычной.
            cutoff: Smooth::with_time(CUTOFF_SMOOTH, sample_rate),
            resonance: Smooth::new(sample_rate),
            drive: Smooth::new(sample_rate),
            level: Smooth::new(sample_rate),
            dice: Noise::new(!seed),
            drift: [0.0; 3],
            key: BASE_KEY,
            released: true,
            on_pedal: false,
            pitch: 0.0,
            active: false,
            string: None,
            age: 0.0,
            started: 0,
        }
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn is_released(&self) -> bool {
        self.released
    }

    pub fn plays(&self, key: u8) -> bool {
        self.active && self.key == key
    }

    /// `from` — высота, с которой начинает скользить нота.
    pub fn start(&mut self, key: u8, from: f32, velocity: f32) {
        self.key = key;
        self.pitch = from;
        self.released = false;
        self.on_pedal = false;
        self.active = true;
        self.age = 0.0;
        self.drift = std::array::from_fn(|_| self.dice.next());
        // Квадрат ближе к тому, как сила удара слышится.
        self.machine.trigger(velocity * velocity);
        self.amp.trigger();
        self.filter_env.trigger();
    }

    pub fn release(&mut self) {
        self.released = true;
        self.on_pedal = false;
        self.amp.release();
        self.filter_env.release();
    }

    pub fn choke(&mut self) {
        self.released = true;
        self.on_pedal = false;
        self.amp.choke();
    }

    /// Медленные расчёты. `shift` — общий сдвиг высоты дорожки, `passed` — секунды с прошлого раза.
    pub fn update(&mut self, units: &Units, shift: f32, passed: f32) {
        if !self.active {
            return;
        }
        if self.is_finished() {
            self.stop();
            return;
        }
        self.age += passed;
        let get = |param: ParamId| units[param.index()];
        let mut knobs = [0.0; KNOBS];
        knobs.copy_from_slice(&units[..KNOBS]);

        let glide = self.kind.glide(&knobs);
        let target = f32::from(self.key);
        if glide > 0.0 {
            // За время ручки проходит 95 % пути.
            self.pitch += (target - self.pitch) * (1.0 - (-3.0 * passed / glide).exp());
        } else {
            self.pitch = target;
        }

        let drift = get(ParamId::Drift);
        let [pitch_drift, cutoff_drift, level_drift] =
            std::array::from_fn(|index| self.drift[index] * DRIFT[index] * drift);
        let semitones = self.pitch - f32::from(BASE_KEY) + shift + pitch_drift;
        self.machine.update(&knobs, semitones);
        self.level.set(1.0 + level_drift);
        self.drive.set(get(ParamId::Drive));

        let envelopes = &units[ENVELOPES];
        if self.envelopes != envelopes {
            self.envelopes.copy_from_slice(envelopes);
            self.set_envelopes(units);
        }
        let octaves = get(ParamId::FilterDepth) * self.filter_env.level() + cutoff_drift;
        let hz = (get(ParamId::Cutoff) * octaves.exp2()).clamp(20.0, 20_000.0);
        self.cutoff.set(integrator(hz, 2.0 * self.sample_rate));

        self.filter_type = choose(&FilterType::ALL, get(ParamId::FilterType));
        let resonance = get(ParamId::Resonance);
        match self.filter_type {
            FilterType::Comb => self.comb.set(hz, resonance),
            FilterType::Vowel => self.vowel.set(hz, resonance, 2.0 * self.sample_rate),
            _ => {}
        }
        self.resonance
            .set(if self.filter_type == FilterType::Low24 {
                3.6 * resonance
            } else {
                1.414 * (0.05_f32 / 1.414).powf(resonance)
            });
    }

    fn set_envelopes(&mut self, units: &Units) {
        let get = |param: ParamId| units[param.index()];
        self.amp.set(
            get(ParamId::AmpAttack),
            get(ParamId::AmpHold),
            get(ParamId::AmpDecay),
            get(ParamId::AmpSustain),
            get(ParamId::AmpRelease),
        );
        self.filter_env.set(
            get(ParamId::FilterAttack),
            0.0,
            get(ParamId::FilterDecay),
            get(ParamId::FilterSustain),
            get(ParamId::FilterRelease),
        );
    }

    fn is_finished(&self) -> bool {
        let level = self
            .svf
            .level()
            .max(self.steep.level())
            .max(self.ladder.level())
            .max(self.comb.level())
            .max(self.vowel.level());
        let faded = self.machine.is_silent() && level < SILENCE;
        self.amp.is_idle() || faded
    }

    fn stop(&mut self) {
        self.active = false;
        self.released = true;
        self.on_pedal = false;
        self.machine.reset();
        self.amp.reset();
        self.filter_env.reset();
        self.svf.reset();
        self.ladder.reset();
        self.steep.reset();
        self.comb.reset();
        self.vowel.reset();
        self.oversampler.reset();
        for smooth in [
            &mut self.cutoff,
            &mut self.resonance,
            &mut self.drive,
            &mut self.level,
        ] {
            smooth.reset();
        }
    }

    pub fn idle(&mut self) {
        self.machine.idle();
    }

    #[inline]
    pub fn next(&mut self) -> f32 {
        let sound = self.machine.next();
        let drive = Overdrive::new(self.drive.next());
        let g = self.cutoff.next();
        let resonance = self.resonance.next();
        let (oversampler, svf, ladder) = (&mut self.oversampler, &mut self.svf, &mut self.ladder);
        let (steep, vowel) = (&mut self.steep, &mut self.vowel);
        let mut bands = |x| svf.process(drive.process(x), SvfTuning::new(g, resonance));
        let filtered = match self.filter_type {
            FilterType::Low24 => {
                let tuning = LadderTuning::new(g, resonance);
                oversampler.process(sound, |x| ladder.process(drive.process(x), tuning))
            }
            FilterType::Low12 => oversampler.process(sound, |x| bands(x).low),
            FilterType::Band => oversampler.process(sound, |x| bands(x).band),
            FilterType::High => oversampler.process(sound, |x| bands(x).high),
            FilterType::Notch => oversampler.process(sound, |x| {
                let bands = bands(x);
                bands.low + bands.high
            }),
            FilterType::High24 => {
                let flat = SvfTuning::new(g, std::f32::consts::SQRT_2);
                oversampler.process(sound, |x| steep.process(bands(x).high, flat).high)
            }
            // Гребёнке хватает обычной частоты: новых гармоник она не рождает.
            FilterType::Comb => {
                let driven = oversampler.process(sound, |x| drive.process(x));
                self.comb.process(driven)
            }
            FilterType::Vowel => oversampler.process(sound, |x| vowel.process(drive.process(x))),
        };
        self.filter_env.next();
        filtered * self.amp.next() * self.level.next()
    }
}
