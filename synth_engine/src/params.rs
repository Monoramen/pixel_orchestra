//! Таблица параметров: имя, диапазон, кривая, единицы.
//!
//! Внутри движка, в наборах и событиях ручка хранится как положение от 0 до 1.
//! В герцы, секунды и децибелы его переводит [`ParamInfo`].

use crate::MachineKind;
use crate::lfo::{Destination, LfoMode, LfoWave};
use crate::track::FilterType;

/// Ручка дорожки. Порядок и номера постоянны: на них опираются плагин и сохранённые наборы.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum ParamId {
    /// Восемь ручек машины, их смысл зависит от [`MachineKind`].
    Knob1 = 0,
    Knob2,
    Knob3,
    Knob4,
    Knob5,
    Knob6,
    Knob7,
    Knob8,
    Level,
    Pan,
    /// Перегруз перед фильтром. В нуле сигнал не меняется.
    Drive,
    /// Насколько удары отличаются друг от друга строем, затуханием и срезом.
    Drift,
    AmpAttack,
    AmpHold,
    AmpDecay,
    AmpSustain,
    AmpRelease,
    /// Номер в [`FilterType::ALL`].
    FilterType,
    Cutoff,
    Resonance,
    FilterAttack,
    FilterDecay,
    FilterSustain,
    FilterRelease,
    /// На сколько октав огибающая сдвигает срез.
    FilterDepth,
    /// При `Speed × Mult = 128` период LFO равен такту 4/4.
    Lfo1Speed,
    Lfo1Mult,
    Lfo1Fade,
    /// Номер в [`Destination::ALL`].
    Lfo1Dest,
    Lfo1Wave,
    Lfo1Phase,
    Lfo1Mode,
    Lfo1Depth,
    Lfo2Speed,
    Lfo2Mult,
    Lfo2Fade,
    Lfo2Dest,
    Lfo2Wave,
    Lfo2Phase,
    Lfo2Mode,
    Lfo2Depth,
    Lfo3Speed,
    Lfo3Mult,
    Lfo3Fade,
    Lfo3Dest,
    Lfo3Wave,
    Lfo3Phase,
    Lfo3Mode,
    Lfo3Depth,
}

impl ParamId {
    pub const COUNT: usize = Self::ALL.len();

    pub const ALL: [Self; 49] = [
        Self::Knob1,
        Self::Knob2,
        Self::Knob3,
        Self::Knob4,
        Self::Knob5,
        Self::Knob6,
        Self::Knob7,
        Self::Knob8,
        Self::Level,
        Self::Pan,
        Self::Drive,
        Self::Drift,
        Self::AmpAttack,
        Self::AmpHold,
        Self::AmpDecay,
        Self::AmpSustain,
        Self::AmpRelease,
        Self::FilterType,
        Self::Cutoff,
        Self::Resonance,
        Self::FilterAttack,
        Self::FilterDecay,
        Self::FilterSustain,
        Self::FilterRelease,
        Self::FilterDepth,
        Self::Lfo1Speed,
        Self::Lfo1Mult,
        Self::Lfo1Fade,
        Self::Lfo1Dest,
        Self::Lfo1Wave,
        Self::Lfo1Phase,
        Self::Lfo1Mode,
        Self::Lfo1Depth,
        Self::Lfo2Speed,
        Self::Lfo2Mult,
        Self::Lfo2Fade,
        Self::Lfo2Dest,
        Self::Lfo2Wave,
        Self::Lfo2Phase,
        Self::Lfo2Mode,
        Self::Lfo2Depth,
        Self::Lfo3Speed,
        Self::Lfo3Mult,
        Self::Lfo3Fade,
        Self::Lfo3Dest,
        Self::Lfo3Wave,
        Self::Lfo3Phase,
        Self::Lfo3Mode,
        Self::Lfo3Depth,
    ];

    pub const fn index(self) -> usize {
        self as usize
    }

    /// Описание ручки. У первых восьми оно зависит от машины.
    pub fn info(self, machine: MachineKind) -> &'static ParamInfo {
        let index = self.index();
        match machine.knobs().get(index) {
            Some(info) => info,
            None => &COMMON[index - machine.knobs().len()].0,
        }
    }

    /// Номер MIDI-регулятора. Громкость, панорама, срез, резонанс и огибающая громкости
    /// стоят на своих привычных местах.
    pub const fn midi_cc(self) -> u8 {
        let index = self.index();
        if index < crate::machine::KNOBS {
            16 + index as u8
        } else {
            COMMON[index - crate::machine::KNOBS].1
        }
    }

    pub fn from_midi_cc(cc: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|param| param.midi_cc() == cc)
    }
}

/// Восемь ручек одного LFO: описание и MIDI-регулятор, начиная с `cc`.
const fn lfo_infos(cc: u8) -> [(ParamInfo, u8); 8] {
    let choice = ParamInfo::choice;
    let linear = ParamInfo::linear;
    [
        (linear("LFO Speed", Unit::Number, -64.0, 64.0, 32.0), cc),
        // Множители 1, 2, 4 … 2048.
        (choice("LFO Mult", 12, 2), cc + 1),
        (linear("LFO Fade", Unit::Amount, -1.0, 1.0, 0.0), cc + 2),
        (choice("LFO Dest", Destination::ALL.len(), 0), cc + 3),
        (choice("LFO Wave", LfoWave::ALL.len(), 1), cc + 4),
        (ParamInfo::amount("LFO Phase", 0.0), cc + 5),
        (choice("LFO Mode", LfoMode::ALL.len(), 0), cc + 6),
        (linear("LFO Depth", Unit::Amount, -1.0, 1.0, 0.0), cc + 7),
    ]
}

const LFO1: [(ParamInfo, u8); 8] = lfo_infos(102);
const LFO2: [(ParamInfo, u8); 8] = lfo_infos(110);
const LFO3: [(ParamInfo, u8); 8] = lfo_infos(80);

const fn seconds(name: &'static str, min: f32, max: f32, default: f32) -> ParamInfo {
    ParamInfo::exponential(name, Unit::Seconds, min, max, default)
}

/// Ручки после восьми машинных: описание и номер MIDI-регулятора.
static COMMON: [(ParamInfo, u8); ParamId::COUNT - crate::machine::KNOBS] = [
    (LEVEL, 7),
    (PAN, 10),
    (ParamInfo::amount("Drive", 0.0), 24),
    (ParamInfo::amount("Drift", 0.15), 25),
    (seconds("Attack", 0.0005, 4.0, 0.0005), 73),
    (ParamInfo::linear("Hold", Unit::Seconds, 0.0, 2.0, 0.0), 26),
    (seconds("Decay", 0.01, 8.0, 0.5), 75),
    (ParamInfo::amount("Sustain", 1.0), 70),
    (seconds("Release", 0.005, 4.0, 0.08), 72),
    (ParamInfo::choice("Filter", FilterType::ALL.len(), 0), 27),
    (
        ParamInfo::exponential("Cutoff", Unit::Hertz, 20.0, 20_000.0, 20_000.0),
        74,
    ),
    (ParamInfo::amount("Resonance", 0.0), 71),
    (seconds("F Attack", 0.0005, 4.0, 0.0005), 28),
    (seconds("F Decay", 0.01, 8.0, 0.4), 29),
    (ParamInfo::amount("F Sustain", 0.0), 30),
    (seconds("F Release", 0.005, 4.0, 0.2), 31),
    (
        ParamInfo::linear("F Depth", Unit::Octaves, -8.0, 8.0, 0.0),
        76,
    ),
    LFO1[0],
    LFO1[1],
    LFO1[2],
    LFO1[3],
    LFO1[4],
    LFO1[5],
    LFO1[6],
    LFO1[7],
    LFO2[0],
    LFO2[1],
    LFO2[2],
    LFO2[3],
    LFO2[4],
    LFO2[5],
    LFO2[6],
    LFO2[7],
    LFO3[0],
    LFO3[1],
    LFO3[2],
    LFO3[3],
    LFO3[4],
    LFO3[5],
    LFO3[6],
    LFO3[7],
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParamInfo {
    pub name: &'static str,
    pub min: f32,
    pub max: f32,
    /// Значение по умолчанию в единицах `unit`.
    pub default: f32,
    pub curve: Curve,
    pub unit: Unit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Curve {
    Linear,
    /// Равный поворот умножает значение на равное число. Подходит частотам и временам.
    Exponential,
    /// Целые числа: выбор из списка.
    Stepped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    Hertz,
    Seconds,
    Semitones,
    Decibels,
    Octaves,
    /// Просто число.
    Number,
    /// Номер в списке, от нуля.
    Choice,
    /// Доля от 0 до 1, а у ручек в обе стороны от −1.
    Amount,
    /// От −1 (слева) до 1 (справа).
    Pan,
}

/// Самое нижнее положение громкости означает полную тишину.
pub(crate) const LEVEL: ParamInfo = ParamInfo {
    name: "Level",
    min: -60.0,
    max: 6.0,
    default: -6.0,
    curve: Curve::Linear,
    unit: Unit::Decibels,
};

const PAN: ParamInfo = ParamInfo {
    name: "Pan",
    min: -1.0,
    max: 1.0,
    default: 0.0,
    curve: Curve::Linear,
    unit: Unit::Pan,
};

impl ParamInfo {
    pub(crate) const fn linear(
        name: &'static str,
        unit: Unit,
        min: f32,
        max: f32,
        default: f32,
    ) -> Self {
        Self {
            name,
            min,
            max,
            default,
            curve: Curve::Linear,
            unit,
        }
    }

    /// Выбор из `count` вариантов.
    pub(crate) const fn choice(name: &'static str, count: usize, default: usize) -> Self {
        Self {
            name,
            min: 0.0,
            max: (count - 1) as f32,
            default: default as f32,
            curve: Curve::Stepped,
            unit: Unit::Choice,
        }
    }

    /// Доля от 0 до 1, самая частая ручка.
    pub(crate) const fn amount(name: &'static str, default: f32) -> Self {
        Self {
            name,
            min: 0.0,
            max: 1.0,
            default,
            curve: Curve::Linear,
            unit: Unit::Amount,
        }
    }

    pub(crate) const fn exponential(
        name: &'static str,
        unit: Unit,
        min: f32,
        max: f32,
        default: f32,
    ) -> Self {
        Self {
            name,
            min,
            max,
            default,
            curve: Curve::Exponential,
            unit,
        }
    }

    /// Положение ручки → значение в единицах `unit`.
    pub fn to_units(&self, position: f32) -> f32 {
        let position = position.clamp(0.0, 1.0);
        match self.curve {
            Curve::Linear => self.min + (self.max - self.min) * position,
            Curve::Stepped => (self.min + (self.max - self.min) * position).round(),
            Curve::Exponential => self.min * (self.max / self.min).powf(position),
        }
    }

    /// Значение в единицах `unit` → положение ручки.
    pub fn to_position(&self, units: f32) -> f32 {
        let units = units.clamp(self.min, self.max);
        match self.curve {
            Curve::Linear | Curve::Stepped => (units - self.min) / (self.max - self.min),
            Curve::Exponential => (units / self.min).ln() / (self.max / self.min).ln(),
        }
    }

    pub fn default_position(&self) -> f32 {
        self.to_position(self.default)
    }
}

/// Положение ручки громкости → множитель.
pub(crate) fn level_gain(position: f32) -> f32 {
    if position <= 0.0 {
        0.0
    } else {
        10.0_f32.powf(LEVEL.to_units(position) / 20.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_follow_the_order_of_the_list() {
        for (index, param) in ParamId::ALL.into_iter().enumerate() {
            assert_eq!(param.index(), index);
        }
    }

    #[test]
    fn position_and_units_convert_both_ways() {
        for machine in MachineKind::ALL {
            for param in ParamId::ALL {
                let info = param.info(machine);
                assert!((info.min..=info.max).contains(&info.default), "{info:?}");
                for position in [0.0, 0.25, 0.5, 1.0] {
                    let back = info.to_position(info.to_units(position));
                    let error = match info.curve {
                        // Выбор из списка встаёт на ближайший вариант.
                        Curve::Stepped => 0.5 / info.max + 1e-5,
                        Curve::Linear | Curve::Exponential => 1e-5,
                    };
                    assert!((back - position).abs() < error, "{}: {back}", info.name);
                }
            }
        }
    }

    #[test]
    fn every_param_has_its_own_midi_cc() {
        for param in ParamId::ALL {
            assert_eq!(ParamId::from_midi_cc(param.midi_cc()), Some(param));
        }
        assert_eq!(ParamId::from_midi_cc(1), None);
    }

    #[test]
    fn lowest_level_is_silence() {
        assert_eq!(level_gain(0.0), 0.0);
        assert!((level_gain(LEVEL.to_position(0.0)) - 1.0).abs() < 1e-5);
    }
}
