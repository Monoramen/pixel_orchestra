//! Звуки материалов: песок шуршит, вода булькает, камень звенит.
//!
//! В банк они не входят: в песне их нет. Громкость в полную силу — как у хэта, проверяет тест.

use synth_engine::{MachineKind, ParamId::*, TrackKit};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Foley {
    Sand,
    Shells,
    Grass,
    Leaves,
    Water,
    Wood,
    Stone,
    Snow,
    /// Струна лютни.
    Lute,
}

/// Ступени пентатоники от «до»: любые из них хорошо звучат вместе.
const RUNGS: [u8; 8] = [0, 2, 4, 7, 9, 12, 14, 16];

impl Foley {
    #[cfg(test)]
    pub const ALL: [Self; 9] = [
        Self::Sand,
        Self::Shells,
        Self::Grass,
        Self::Leaves,
        Self::Water,
        Self::Wood,
        Self::Stone,
        Self::Snow,
        Self::Lute,
    ];

    pub fn kit(self) -> TrackKit {
        let noise = TrackKit::new(MachineKind::Snare)
            .with(Knob5, 1.0)
            .with(Knob8, 0.0);
        let crackle = TrackKit::new(MachineKind::Clap).with(Knob8, 0.0);
        let body = TrackKit::new(MachineKind::Modal);
        match self {
            // Мягкое начало: песок не щёлкает, а осыпается.
            Self::Sand => noise
                .with(Knob3, 0.11)
                .with(Knob4, 1_500.0)
                .with(AmpAttack, 0.02)
                .with(Level, -6.7),
            Self::Grass => noise
                .with(Knob3, 0.08)
                .with(Knob4, 4_500.0)
                .with(AmpAttack, 0.025)
                .with(Level, -2.6),
            Self::Shells => crackle
                .with(Knob1, 3_600.0)
                .with(Knob2, 0.04)
                .with(Knob3, 0.012)
                .with(Knob4, 3.0)
                .with(Knob5, 0.3)
                .with(Level, -8.5),
            Self::Leaves => crackle
                .with(Knob1, 2_400.0)
                .with(Knob2, 0.09)
                .with(Knob3, 0.024)
                .with(Knob4, 4.0)
                .with(Knob5, 0.5)
                .with(Knob7, 0.6)
                .with(Level, -12.0),
            // Низкий скрип: снег сминается под ногой.
            Self::Snow => crackle
                .with(Knob1, 900.0)
                .with(Knob2, 0.07)
                .with(Knob3, 0.016)
                .with(Knob4, 4.0)
                .with(Knob5, 0.35)
                .with(Knob7, 0.3)
                .with(Level, -4.5),
            // Высота взлетает: так лопается пузырёк.
            Self::Water => body
                .with(Knob2, 0.12)
                .with(Knob3, 4.0)
                .with(Knob4, 0.7)
                .with(Knob6, -10.0)
                .with(Knob7, 0.05)
                .with(Knob8, 0.08)
                .with(Level, -10.0),
            Self::Wood => body
                .with(Knob2, 0.16)
                .with(Knob3, 0.0)
                .with(Knob4, 0.6)
                .with(Level, -12.0),
            // Мягкий щипок: брусок маримбы, но затухает быстрее.
            Self::Lute => body
                .with(Knob2, 0.55)
                .with(Knob3, 1.0)
                .with(Knob4, 0.5)
                .with(Knob5, 0.35)
                .with(Level, -16.0),
            Self::Stone => body
                .with(Knob2, 0.9)
                .with(Knob3, 2.0)
                .with(Knob4, 0.85)
                .with(Knob5, 0.6)
                .with(Level, -22.0),
        }
    }

    /// Клавиша для ступени. У шума высоты нет, поэтому сдвиг ему не нужен.
    pub fn key(self, rung: usize, shift: i8) -> u8 {
        let base = match self {
            Self::Sand | Self::Shells | Self::Grass | Self::Leaves | Self::Snow => {
                return synth_engine::BASE_KEY;
            }
            Self::Wood | Self::Lute => 60_u8,
            Self::Water | Self::Stone => 72,
        };
        base.saturating_add_signed(shift) + RUNGS[rung % RUNGS.len()]
    }

    /// Долгий звон и лютня идут на запасные дорожки: шаг со сменой машины его бы оборвал.
    pub fn rings(self) -> bool {
        matches!(self, Self::Stone | Self::Lute)
    }
}
