//! Банк звуков: по четыре на каждую из шести дорожек, по одному на местность.
//!
//! Новый звук — одна запись в [`BANK`]. Ручки `Knob1`…`Knob8` у каждой машины свои,
//! их названия и единицы описаны в `KNOBS` этой машины. Не названные ручки стоят в обычном положении.

use synth_engine::{
    BASE_KEY, FilterType, LfoMode, LfoWave, MachineKind, ParamId, ParamId::*, TrackKit,
};

/// Дорожка песни, сверху вниз.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Track {
    Kick,
    Snare,
    Hat,
    Bass,
    Lead,
    Pad,
}

impl Track {
    pub const ALL: [Self; 6] = [
        Self::Kick,
        Self::Snare,
        Self::Hat,
        Self::Bass,
        Self::Lead,
        Self::Pad,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    /// Ударным высота не важна: на них не действует ни сдвиг местности, ни пентатоника.
    pub fn is_drum(self) -> bool {
        matches!(self, Self::Kick | Self::Snare | Self::Hat)
    }

    /// Клавиши, которыми дорожка звучит, пока не выбрали другие. В до мажоре, как фразы.
    pub fn home_keys(self) -> &'static [u8] {
        match self {
            Self::Kick | Self::Snare | Self::Hat => &[BASE_KEY],
            Self::Bass => &[36],
            Self::Lead => &[60],
            Self::Pad => &[60, 64, 67],
        }
    }

    /// Лесной звук дорожки: он в банке первый.
    pub fn first_sound(self) -> &'static Preset {
        &BANK[self.first_sound_index()]
    }

    pub fn first_sound_index(self) -> usize {
        let first = BANK.iter().position(|preset| preset.track == self);
        first.expect("у каждой дорожки есть звуки")
    }
}

/// Место звука в `BANK`.
pub fn find(id: &str) -> Option<usize> {
    BANK.iter().position(|preset| preset.id == id)
}

pub struct Preset {
    pub id: &'static str,
    pub track: Track,
    pub machine: MachineKind,
    /// На сколько полутонов звук играет выше записанной фразы.
    pub shift: i8,
    /// Ручки, отличные от обычных для машины, в единицах из описания ручки.
    changes: &'static [(ParamId, f32)],
}

impl Preset {
    pub fn kit(&self) -> TrackKit {
        self.changes
            .iter()
            .fold(TrackKit::new(self.machine), |kit, (param, units)| {
                kit.with(*param, *units)
            })
    }
}

/// Частота клавиши `BASE_KEY`: с такой `Tune` машина «Чип» играет по нотам.
const MIDDLE_C: f32 = 261.625_58;

// Волны машины `DualVco`.
const SAW: f32 = 0.0;
const PULSE: f32 = 1.0;
const TRIANGLE: f32 = 2.0;
const SINE: f32 = 3.0;

// Волны машины `Chip`: доля периода, когда волна вверху, и треугольник.
const CHIP_EIGHTH: f32 = 0.0;
const CHIP_QUARTER: f32 = 1.0;
const CHIP_HALF: f32 = 2.0;
const CHIP_TRIANGLE: f32 = 3.0;
const ARP_OCTAVE: f32 = 1.0;

// Материалы машины `Modal`.
const WOOD: f32 = 0.0;
const MARIMBA: f32 = 1.0;
const BELL: f32 = 2.0;
const DROP: f32 = 4.0;

const LOW24: f32 = FilterType::Low24 as usize as f32;
const HIGH: f32 = FilterType::High as usize as f32;

// Места в `Destination::ALL`.
const TO_PITCH: f32 = 1.0;
const TO_LEVEL: f32 = 10.0;
const TO_CUTOFF: f32 = 13.0;

pub static BANK: [Preset; 24] = [
    // Бас-барабан.
    Preset {
        id: "kick",
        track: Track::Kick,
        machine: MachineKind::KickDeep,
        shift: 0,
        changes: &[
            (Level, 1.5),
            (Knob1, 62.0),
            (Knob2, 0.35),
            (Knob3, 20.0),
            (Knob4, 0.03),
            (Knob5, 0.45),
            (Knob6, 2500.0),
            (Knob7, 0.2),
        ],
    },
    // Напольный том.
    Preset {
        id: "tom",
        track: Track::Kick,
        machine: MachineKind::Tom,
        shift: 0,
        changes: &[
            (Level, 1.0),
            (Knob1, 78.0),
            (Knob2, 0.4),
            (Knob3, 9.0),
            (Knob4, 0.05),
            (Knob5, 0.1),
            (Knob6, 1200.0),
            (Knob7, 0.5),
        ],
    },
    // Бочка пещеры.
    Preset {
        id: "cave_kick",
        track: Track::Kick,
        machine: MachineKind::KickDeep,
        shift: 0,
        changes: &[
            (Level, -0.5),
            (Knob1, 44.0),
            (Knob2, 1.4),
            (Knob3, 12.0),
            (Knob4, 0.04),
            (Knob5, 0.15),
            (Knob6, 1200.0),
            (Knob7, 0.35),
        ],
    },
    // Бочка города.
    Preset {
        id: "robot_kick",
        track: Track::Kick,
        machine: MachineKind::Chip,
        shift: 0,
        changes: &[
            (Level, -1.0),
            (Knob1, 65.0),
            (Knob2, 0.45),
            (Knob3, 30.0),
            (Knob4, 0.025),
            (Knob5, CHIP_TRIANGLE),
            (Knob8, 0.4),
            (Drive, 0.25),
        ],
    },
    // Деревянная коробочка.
    Preset {
        id: "woodblock",
        track: Track::Snare,
        machine: MachineKind::Rim,
        shift: 0,
        changes: &[
            (Level, 0.5),
            (Knob1, 620.0),
            (Knob2, 0.06),
            (Knob3, 2.76),
            (Knob4, 0.4),
            (Knob5, 0.35),
            (Knob8, 0.3),
        ],
    },
    // Малый барабан.
    Preset {
        id: "snare",
        track: Track::Snare,
        machine: MachineKind::Snare,
        shift: 0,
        changes: &[
            (Level, -3.0),
            (Knob1, 210.0),
            (Knob2, 0.12),
            (Knob3, 0.16),
            (Knob4, 1800.0),
            (Knob5, 0.45),
            (Knob6, 14.0),
            (Knob8, 0.25),
        ],
    },
    // Малый пещеры.
    Preset {
        id: "cave_snare",
        track: Track::Snare,
        machine: MachineKind::Clap,
        shift: 0,
        changes: &[
            (Level, -3.5),
            (Knob1, 900.0),
            (Knob2, 0.6),
            (Knob3, 0.014),
            (Knob5, 0.8),
            (Knob7, 0.15),
        ],
    },
    // Малый города.
    Preset {
        id: "robot_snare",
        track: Track::Snare,
        machine: MachineKind::Chip,
        shift: 0,
        changes: &[
            (Level, -3.5),
            (Knob1, 330.0),
            (Knob2, 0.14),
            (Knob3, 12.0),
            (Knob4, 0.03),
            (Knob5, CHIP_HALF),
            (Knob6, 0.85),
            (Knob8, 0.5),
        ],
    },
    // Хай-хэт: LFO дробит удар на короткую дробь.
    Preset {
        id: "hat",
        track: Track::Hat,
        machine: MachineKind::Hat,
        shift: 0,
        changes: &[
            (Level, -11.0),
            (Knob1, 320.0),
            (Knob2, 0.06),
            (Knob3, 9500.0),
            (Knob4, 0.35),
            (Knob5, 0.15),
            (Knob6, 0.6),
            (Knob7, 0.3),
            (Lfo1Speed, 43.0),
            (Lfo1Mult, 8.0),
            (Lfo1Dest, TO_LEVEL),
            (Lfo1Wave, LfoWave::Square as usize as f32),
            (Lfo1Mode, LfoMode::Trigger as usize as f32),
            (Lfo1Depth, 0.12),
        ],
    },
    // Маракасы.
    Preset {
        id: "maracas",
        track: Track::Hat,
        machine: MachineKind::Hat,
        shift: 0,
        changes: &[
            (Level, -13.0),
            (Knob2, 0.07),
            (Knob3, 6500.0),
            (Knob4, 0.1),
            (Knob5, 0.9),
            (Knob6, 0.15),
            (Knob7, 0.1),
            (AmpAttack, 0.012),
        ],
    },
    // Хэт пещеры.
    Preset {
        id: "cave_hat",
        track: Track::Hat,
        machine: MachineKind::Modal,
        shift: 0,
        changes: &[
            (Level, -6.5),
            (Knob1, 1500.0),
            (Knob2, 0.08),
            (Knob3, DROP),
            (Knob4, 0.8),
            (Knob6, 9.0),
            (Knob7, 0.02),
            (Knob8, 0.1),
        ],
    },
    // Хэт города.
    Preset {
        id: "robot_hat",
        track: Track::Hat,
        machine: MachineKind::Chip,
        shift: 0,
        changes: &[
            (Level, -11.0),
            (Knob1, 2000.0),
            (Knob2, 0.05),
            (Knob6, 1.0),
            (Knob8, 0.3),
            (FilterType, HIGH),
            (Cutoff, 5000.0),
        ],
    },
    // Бас-гитара.
    Preset {
        id: "bass",
        track: Track::Bass,
        machine: MachineKind::DualVco,
        shift: 0,
        changes: &[
            (Level, -1.0),
            (Knob1, TRIANGLE),
            (Knob2, PULSE),
            (Knob4, 4.0),
            (Knob7, 0.4),
            (AmpRelease, 0.1),
            (Drive, 0.15),
            (FilterType, LOW24),
            (Cutoff, 220.0),
            (Resonance, 0.3),
            (FilterAttack, 0.03),
            (FilterDecay, 0.18),
            (FilterDepth, 2.5),
        ],
    },
    // Басовый синтезатор.
    Preset {
        id: "bass_synth",
        track: Track::Bass,
        machine: MachineKind::DualVco,
        shift: 0,
        changes: &[
            (Level, -1.5),
            (Knob1, SAW),
            (Knob2, TRIANGLE),
            (Knob4, 5.0),
            (Knob6, 0.4),
            (AmpAttack, 0.03),
            (AmpRelease, 0.2),
            (FilterType, LOW24),
            (Cutoff, 350.0),
            (Resonance, 0.15),
            (FilterAttack, 0.06),
            (FilterDecay, 0.5),
            (FilterSustain, 0.5),
            (FilterDepth, 1.5),
        ],
    },
    // Валун в пещере.
    Preset {
        id: "boulder",
        track: Track::Bass,
        machine: MachineKind::Modal,
        shift: 0,
        changes: &[
            (Level, -13.0),
            (Knob2, 1.8),
            (Knob3, WOOD),
            (Knob4, 0.35),
            (Knob5, 0.6),
            (Knob8, 0.02),
            (Drive, 0.3),
        ],
    },
    // Труба в городе.
    Preset {
        id: "horn",
        track: Track::Bass,
        machine: MachineKind::DualVco,
        shift: 0,
        changes: &[
            (Level, -7.0),
            (Knob2, PULSE),
            (Knob4, 6.0),
            (Knob7, 0.5),
            (Drive, 0.3),
            (FilterType, LOW24),
            (Cutoff, 180.0),
            (Resonance, 0.35),
            (FilterDepth, 3.5),
            (FilterDecay, 0.35),
            (AmpRelease, 0.12),
        ],
    },
    // Синтезатор: звонкий, как колокольчик.
    Preset {
        id: "synth",
        track: Track::Lead,
        machine: MachineKind::Modal,
        shift: 12,
        changes: &[
            (Level, -3.5),
            (Knob2, 1.4),
            (Knob3, BELL),
            (Knob4, 0.75),
            (Knob5, 0.3),
            (Knob8, 0.0),
        ],
    },
    // Клавитара: LFO медленно качает высоту, начало мягкое, хвост долгий.
    Preset {
        id: "keytar",
        track: Track::Lead,
        machine: MachineKind::DualVco,
        shift: 12,
        changes: &[
            (Level, -2.9),
            (Knob1, SINE),
            (Knob2, TRIANGLE),
            (Knob4, 3.0),
            (Knob6, 0.2),
            (AmpAttack, 0.05),
            (AmpDecay, 0.8),
            (AmpSustain, 0.7),
            (AmpRelease, 0.7),
            (Lfo1Speed, 44.0),
            (Lfo1Mult, 5.0),
            (Lfo1Dest, TO_PITCH),
            (Lfo1Depth, 0.012),
        ],
    },
    // Гриб в пещере.
    Preset {
        id: "mushroom",
        track: Track::Lead,
        machine: MachineKind::Modal,
        shift: 12,
        changes: &[
            (Level, -3.0),
            (Knob2, 0.6),
            (Knob3, MARIMBA),
            (Knob4, 0.45),
            (Knob5, 0.5),
        ],
    },
    // Мелодия города.
    Preset {
        id: "robot_lead",
        track: Track::Lead,
        machine: MachineKind::Chip,
        shift: 12,
        changes: &[
            (Level, -5.0),
            (Knob1, MIDDLE_C),
            (Knob2, 0.35),
            (Knob5, CHIP_QUARTER),
            (Knob8, 0.3),
        ],
    },
    // Лесной фонарь.
    Preset {
        id: "lantern",
        track: Track::Pad,
        machine: MachineKind::DualVco,
        shift: 0,
        changes: &[
            (Level, -12.0),
            (Knob1, TRIANGLE),
            (Knob2, SAW),
            (Knob4, 12.0),
            (Knob6, 0.35),
            (AmpAttack, 0.12),
            (AmpRelease, 0.8),
            (FilterType, LOW24),
            (Cutoff, 800.0),
            (Resonance, 0.1),
            (Lfo1Dest, TO_CUTOFF),
            (Lfo1Depth, 0.06),
        ],
    },
    // Фонарь на пляже.
    Preset {
        id: "sea_lantern",
        track: Track::Pad,
        machine: MachineKind::DualVco,
        shift: 0,
        changes: &[
            (Level, -14.0),
            (Knob1, SAW),
            (Knob2, PULSE),
            (Knob4, 16.0),
            (AmpAttack, 0.25),
            (AmpRelease, 1.2),
            (FilterType, LOW24),
            (Cutoff, 600.0),
            (Resonance, 0.2),
            (Lfo1Mult, 1.0),
            (Lfo1Dest, TO_CUTOFF),
            (Lfo1Depth, 0.15),
        ],
    },
    // Капля в пещере.
    Preset {
        id: "drop",
        track: Track::Pad,
        machine: MachineKind::Modal,
        shift: 12,
        changes: &[
            (Level, -14.5),
            (Knob2, 1.2),
            (Knob3, DROP),
            (Knob4, 0.7),
            (Knob6, -7.0),
            (Knob7, 0.03),
            (Knob8, 0.03),
        ],
    },
    // Звезда в городе.
    Preset {
        id: "star",
        track: Track::Pad,
        machine: MachineKind::Chip,
        shift: 12,
        changes: &[
            (Level, -13.5),
            (Knob1, MIDDLE_C),
            (Knob2, 0.9),
            (Knob5, CHIP_EIGHTH),
            (Knob7, ARP_OCTAVE),
            (Knob8, 0.2),
        ],
    },
];

#[cfg(test)]
pub(crate) mod tests;
