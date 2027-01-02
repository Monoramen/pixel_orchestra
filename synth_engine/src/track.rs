//! Дорожка: ручки, LFO, голоса, громкость и панорама.

mod cabinet;
mod guitar_fx;

use cabinet::Cabinet;
use std::array::from_fn;
use std::f32::consts::FRAC_PI_4;

use crate::dsp::drive::saturate_at;
use crate::dsp::smooth::Smooth;
use crate::lfo::{Destination, Lfo, LfoSettings, choose};
use crate::machine::{VOICES, string_of};
use crate::params::level_gain;
use crate::voice::Voice;
use crate::{BASE_KEY, CONTROL_INTERVAL, MachineKind, ParamId, TrackKit};

/// Значения всех ручек в единицах из описания.
pub(crate) type Units = [f32; ParamId::COUNT];

/// Потолок суммы голосов: аккорд плавно сжимается, а не хрипит.
const HEADROOM: f32 = 2.0;
/// Ноты, взятые за это время, — один аккорд: они ложатся на разные струны.
const ONE_STRUM: f32 = 0.09;
/// Полутонов при полной глубине LFO.
const LFO_PITCH: f32 = 12.0;
/// За столько секунд присевшая дорожка проходит почти две трети пути назад.
const DUCK_SECONDS: f32 = 0.14;
/// Первая ручка каждого LFO.
const LFO_KNOBS: [usize; 3] = [
    ParamId::Lfo1Speed.index(),
    ParamId::Lfo2Speed.index(),
    ParamId::Lfo3Speed.index(),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterType {
    /// НЧ, 12 дБ на октаву.
    Low12,
    /// НЧ, 24 дБ на октаву: лестница, гуще и мягче.
    Low24,
    Band,
    High,
    Notch,
    /// ВЧ, 24 дБ на октаву.
    High24,
    /// Гребёнка: звук отзывается на самого себя, срез задаёт высоту отзвука.
    Comb,
    /// Голос: срез ведёт от У через О, А и Э к И.
    Vowel,
}

impl FilterType {
    /// Новые фильтры дописывать в конец: номера лежат в сохранённых песнях.
    pub const ALL: [Self; 8] = [
        Self::Low12,
        Self::Low24,
        Self::Band,
        Self::High,
        Self::Notch,
        Self::High24,
        Self::Comb,
        Self::Vowel,
    ];
}

pub(crate) struct Track {
    sample_rate: f32,
    seed: u32,
    kind: MachineKind,
    voices: [Voice; VOICES],
    cabinet: Cabinet,
    fx: guitar_fx::GuitarFx,
    lfos: [Lfo; 3],
    /// Положения ручек от 0 до 1.
    params: [f32; ParamId::COUNT],
    /// Значения, которые действуют до следующей ноты.
    locks: [Option<f32>; ParamId::COUNT],
    /// То же, что `params` и `locks`, но уже в герцах и секундах.
    units: Units,
    last_key: u8,
    notes: u32,
    bend: f32,
    /// Насколько дорожка сейчас присела, от 0 до 1.
    duck: f32,
    /// Педаль нажата.
    pedal: bool,
    left: Smooth,
    right: Smooth,
    /// Что-то изменилось, пересчитать до следующего сэмпла.
    changed: bool,
}

impl Track {
    pub fn new(kit: &TrackKit, sample_rate: f32, seed: u32) -> Self {
        Self {
            sample_rate,
            seed,
            kind: kit.machine,
            voices: voices(kit.machine, sample_rate, seed),
            cabinet: Cabinet::new(sample_rate),
            fx: guitar_fx::GuitarFx::new(sample_rate),
            lfos: [
                Lfo::new(seed),
                Lfo::new(!seed),
                Lfo::new(seed.rotate_left(13)),
            ],
            params: kit.params,
            locks: [None; ParamId::COUNT],
            units: [0.0; ParamId::COUNT],
            last_key: BASE_KEY,
            notes: 0,
            bend: 0.0,
            duck: 0.0,
            pedal: false,
            left: Smooth::new(sample_rate),
            right: Smooth::new(sample_rate),
            changed: true,
        }
    }

    pub fn load(&mut self, kit: &TrackKit) {
        self.set_kind(kit.machine);
        self.params = kit.params;
        self.locks = [None; ParamId::COUNT];
        self.changed = true;
    }

    /// Меняет машину. Её ручки встают в обычное положение, остальные остаются.
    pub fn set_machine(&mut self, kind: MachineKind) {
        let mut kit = TrackKit {
            machine: self.kind,
            params: self.params,
        };
        kit.set_machine(kind);
        self.load(&kit);
    }

    fn set_kind(&mut self, kind: MachineKind) {
        if self.kind != kind {
            if self.kind == MachineKind::Guitar {
                self.cabinet.reset();
                self.fx.reset();
            }
            self.kind = kind;
            self.voices = voices(kind, self.sample_rate, self.seed);
        }
    }

    pub fn set_guitar_fx(&mut self, chorus: f32, reverb: f32) {
        self.fx.set(chorus, reverb);
        self.changed = true;
    }

    pub fn active_voices(&self) -> usize {
        self.voices.iter().filter(|voice| voice.is_active()).count()
    }

    /// `crowded` — во всём движке звучит слишком много: новый голос занимать нельзя.
    pub fn note_on(&mut self, key: u8, velocity: f32, crowded: bool) {
        if self.active_voices() == 0 && self.cabinet.is_silent() && self.fx.is_silent() {
            self.left.reset();
            self.right.reset();
        }
        let from = if self.notes == 0 { key } else { self.last_key };
        self.last_key = key;
        self.notes = self.notes.wrapping_add(1);
        self.locks = [None; ParamId::COUNT];
        self.lfos.iter_mut().for_each(Lfo::note);

        let (string, taken) = self.free_string(key);
        let index = taken.unwrap_or_else(|| self.free_voice(key, crowded));
        let voice = &mut self.voices[index];
        voice.string = string;
        voice.started = self.notes;
        voice.start(key, f32::from(from), velocity);
        self.changed = true;
    }

    /// На какой струне гитары взять ноту и голос, который на ней ещё звенит: одна струна — одна нота.
    /// Если эту струну только что ударили в том же аккорде, нота берётся на соседней, толще.
    fn free_string(&self, key: u8) -> (Option<usize>, Option<usize>) {
        if self.kind != MachineKind::Guitar {
            return (None, None);
        }
        let voices = &self.voices;
        if let Some(same) = voices.iter().position(|voice| voice.plays(key)) {
            return (voices[same].string, Some(same));
        }
        for string in (0..=string_of(f32::from(key))).rev() {
            let ringing = voices
                .iter()
                .position(|voice| voice.is_active() && voice.string == Some(string));
            match ringing {
                Some(voice) if voices[voice].age < ONE_STRUM => {}
                _ => return (Some(string), ringing),
            }
        }
        (None, None)
    }

    /// Тот же звук повторяет свой голос, иначе берётся молчащий, потом отпущенный, потом старый.
    fn free_voice(&self, key: u8, crowded: bool) -> usize {
        let voices = &self.voices[..self.kind.voices()];
        if let Some(same) = voices.iter().position(|voice| voice.plays(key)) {
            return same;
        }
        let steal = crowded && voices.iter().any(Voice::is_active);
        let order = |voice: &Voice| {
            let rank = match (voice.is_active(), voice.is_released()) {
                (false, _) => {
                    if steal {
                        3
                    } else {
                        0
                    }
                }
                (true, true) => 1,
                (true, false) => 2,
            };
            (rank, voice.started)
        };
        (0..voices.len())
            .min_by_key(|index| order(&voices[*index]))
            .unwrap_or(0)
    }

    /// Замечают только машины с `is_held`. При нажатой педали нота ждёт, пока её отпустят.
    pub fn note_off(&mut self, key: u8) {
        if self.kind.is_held() {
            for voice in self.voices.iter_mut().filter(|voice| voice.plays(key)) {
                if self.pedal {
                    voice.on_pedal = true;
                } else {
                    voice.release();
                }
            }
        }
    }

    pub fn set_pedal(&mut self, down: bool) {
        self.pedal = down;
        if !down {
            for voice in self.voices.iter_mut().filter(|voice| voice.on_pedal) {
                voice.release();
            }
        }
    }

    pub fn bend(&mut self, semitones: f32) {
        self.bend = semitones;
        self.changed = true;
    }

    pub fn duck(&mut self, depth: f32) {
        self.duck = self.duck.max(depth);
        self.changed = true;
    }

    pub fn set_param(&mut self, param: ParamId, value: f32) {
        self.params[param.index()] = value;
        self.changed = true;
    }

    pub fn lock_param(&mut self, param: ParamId, value: f32) {
        self.locks[param.index()] = Some(value);
        self.changed = true;
    }

    pub fn choke(&mut self) {
        self.pedal = false;
        self.voices.iter_mut().for_each(Voice::choke);
    }

    /// Медленные расчёты: ручки и LFO → коэффициенты. `passed` — секунды с прошлого срока,
    /// ноль, если пересчёт вызвало событие между сроками.
    fn update(&mut self, tempo: f32, passed: f64) {
        let positions: [f32; ParamId::COUNT] =
            from_fn(|index| self.locks[index].unwrap_or(self.params[index]));
        let to_units =
            |index: usize, position| ParamId::ALL[index].info(self.kind).to_units(position);
        if self.changed {
            self.changed = false;
            self.units = from_fn(|index| to_units(index, positions[index]));
        }

        let mut moved = positions;
        let mut units = self.units;
        let mut semitones = self.bend;
        // Старший LFO считается раньше: он умеет управлять младшими.
        for index in [2, 1, 0] {
            let knobs = &units[LFO_KNOBS[index]..LFO_KNOBS[index] + 8];
            let (destination, depth) = (choose(&Destination::ALL, knobs[3]), knobs[7]);
            let settings = LfoSettings::new(knobs);
            let amount = self.lfos[index].advance(&settings, tempo, passed) * depth;
            match destination {
                Destination::None => {}
                Destination::Pitch => semitones += amount * LFO_PITCH,
                Destination::Param(param) if amount != 0.0 => {
                    let place = param.index();
                    moved[place] += amount;
                    units[place] = to_units(place, moved[place]);
                }
                Destination::Param(_) => {}
            }
        }

        for voice in &mut self.voices {
            voice.update(&units, semitones, passed as f32);
        }
        self.duck *= (-passed as f32 / DUCK_SECONDS).exp();
        let gain = level_gain(moved[ParamId::Level.index()]) * (1.0 - self.duck);
        if self.kind == MachineKind::Guitar {
            self.fx.update(units[ParamId::Knob6.index()]);
        }
        // Равная мощность: в центре оба канала тише на 3 дБ.
        let (right, left) = ((units[ParamId::Pan.index()] + 1.0) * FRAC_PI_4).sin_cos();
        self.left.set(left * gain);
        self.right.set(right * gain);
    }

    /// Прибавляет звук дорожки к каналам. `tick` — подошёл срок медленных расчётов.
    pub fn add_to(&mut self, left: &mut [f32], right: &mut [f32], tick: bool, tempo: f32) {
        if self.changed || tick {
            let passed = if tick {
                CONTROL_INTERVAL as f64 / f64::from(self.sample_rate)
            } else {
                0.0
            };
            self.update(tempo, passed);
        }
        let silent = self.active_voices() == 0 && self.cabinet.is_silent();
        if silent && self.fx.is_silent() {
            // У одноголосых машин шум и генераторы не останавливаются никогда.
            if self.kind.voices() == 1 {
                left.iter().for_each(|_| self.voices[0].idle());
            }
            return;
        }
        // Блок не длиннее промежутка между расчётами. Голоса считаются по очереди: так быстрее.
        let mut buffer = [0.0; CONTROL_INTERVAL];
        let sum = &mut buffer[..left.len()];
        for voice in self.voices.iter_mut().filter(|voice| voice.is_active()) {
            for sample in sum.iter_mut() {
                *sample += voice.next();
            }
        }
        if self.kind == MachineKind::Guitar && !silent {
            self.cabinet.process(sum);
        }
        for ((left, right), sample) in left.iter_mut().zip(right).zip(sum) {
            let sample = saturate_at(*sample, HEADROOM);
            let (l, r) = if self.kind == MachineKind::Guitar {
                self.fx.process(sample)
            } else {
                (sample, sample)
            };
            *left += l * self.left.next();
            *right += r * self.right.next();
        }
    }
}

fn voices(kind: MachineKind, sample_rate: f32, seed: u32) -> [Voice; VOICES] {
    from_fn(|index| {
        Voice::new(
            kind,
            sample_rate,
            seed.wrapping_add((index as u32).wrapping_mul(0x6d2b_79f5)),
        )
    })
}
