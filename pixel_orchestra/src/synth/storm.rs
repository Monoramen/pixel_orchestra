//! Звуки погоды: ветер и дождь тянутся, пока не стихнут. Громкость в полную силу проверяет тест.

use synth_engine::{MachineKind, ParamId::*, TrackKit};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Storm {
    Wind,
    Rain,
}

/// На столько децибел самая слабая слышная погода тише самой сильной.
const RANGE: f32 = 26.0;

impl Storm {
    pub const COUNT: usize = 2;

    #[cfg(test)]
    pub const ALL: [Self; Self::COUNT] = [Self::Wind, Self::Rain];

    pub fn index(self) -> usize {
        self as usize
    }

    pub(super) fn ambient_kit(self, strength: f32) -> TrackKit {
        use synth_engine::ambient::Preset;
        let kit = match self {
            Self::Wind => Preset::Wind.track(),
            Self::Rain => Preset::Rain.track(),
        };
        let quieter = (strength.clamp(0.0, 1.0) * RANGE).round() - RANGE;
        let level = Level.info(kit.machine).to_units(kit.params[Level.index()]);
        kit.with(Level, level + quieter)
    }

    /// Звук для силы от 0 до 1. Сильный ветер выше и свистит, в сильном дожде больше капель.
    pub fn kit(self, strength: f32) -> TrackKit {
        // Целые ступени: ручки не дёргаются каждый кадр.
        let strength = (strength.clamp(0.0, 1.0) * RANGE).round() / RANGE;
        let quieter = RANGE * (strength - 1.0);
        let air = TrackKit::new(MachineKind::Air)
            .with(AmpAttack, 0.8)
            .with(AmpRelease, 2.0)
            .with(Drift, 0.0);
        match self {
            Self::Wind => air
                .with(Knob1, 260.0 + 340.0 * strength)
                .with(Knob2, 0.35 + 0.25 * strength)
                .with(Knob3, 0.45)
                .with(Knob4, 0.6)
                .with(Knob8, 0.0)
                .with(Level, -21.0 + quieter),
            Self::Rain => air
                .with(Knob1, 2_600.0)
                .with(Knob2, 0.0)
                .with(Knob3, 0.15)
                .with(Knob4, 0.3)
                .with(Knob5, 25.0 + 330.0 * strength * strength)
                .with(Knob6, 3_000.0)
                .with(Knob7, 0.012)
                .with(Knob8, 0.7)
                .with(Level, -22.0 + quieter),
        }
    }
}
