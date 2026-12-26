//! Набор для эмбиента. MIDI-каналы 1–12 идут в порядке [`Preset::ALL`].
//! Для длинного послезвучия пропустите оба канала через [`Hall::process`] после синтеза.

mod hall;
mod haze;
pub use hall::Hall;
pub(crate) use haze::{Haze, PingPong};

/// Какие дорожки идут через шиммер-реверберацию. Остальные остаются сухими.
#[derive(Clone, Copy, Default)]
pub struct Sends {
    pub reverb: &'static [u8],
    /// Эти дорожки сначала получают повторы в темп, потом вместе с ними идут в реверберацию.
    pub delay: &'static [u8],
}

use crate::{
    Destination, Kit, MIDI_TRACKS, MachineKind, MidiMode, MidiSettings, ParamId, ParamId::*,
    TrackKit,
};

/// Медленные слои рассчитаны на ноты длиной от одного такта при 64 BPM.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    /// Низкий гул с тихой октавой сверху.
    Drone,
    /// Тёплый аккордовый пэд.
    Dusk,
    /// Светлый пэд с медленно проступающей октавой.
    Halo,
    /// Тёмные струнные.
    Strings,
    /// Почти чистый тон с квинтой.
    Fifth,
    /// Мягкое электропиано.
    Felt,
    /// Мерцающее электропиано с тремоло.
    Shimmer,
    /// Дальний колокол.
    Bell,
    /// Приглушённая маримба.
    Wood,
    /// Капля с коротким подъёмом высоты.
    Drop,
    /// Ветер без дождя.
    Wind,
    /// Мелкий дождь.
    Rain,
}

impl Preset {
    pub const ALL: [Self; MIDI_TRACKS] = [
        Self::Drone,
        Self::Dusk,
        Self::Halo,
        Self::Strings,
        Self::Fifth,
        Self::Felt,
        Self::Shimmer,
        Self::Bell,
        Self::Wood,
        Self::Drop,
        Self::Wind,
        Self::Rain,
    ];

    pub fn track(self) -> TrackKit {
        use MachineKind::{Air, DualVco, Modal, Rhodes};
        const SAW: f32 = 0.0;
        const TRIANGLE: f32 = 2.0;
        const SINE: f32 = 3.0;

        let sound = match self {
            Self::Drone => TrackKit::new(DualVco)
                .with(Knob1, SINE)
                .with(Knob2, TRIANGLE)
                .with(Knob3, 12.0)
                .with(Knob4, 3.0)
                .with(Knob6, 0.24)
                .with(Cutoff, 260.0)
                .with(AmpAttack, 2.6)
                .with(AmpRelease, 4.0)
                .with(Level, -10.0),
            Self::Dusk => TrackKit::new(DualVco)
                .with(Knob1, TRIANGLE)
                .with(Knob2, SAW)
                .with(Knob4, 6.0)
                .with(Knob6, 0.35)
                .with(Cutoff, 820.0)
                .with(FilterDepth, 1.1)
                .with(FilterAttack, 2.7)
                .with(FilterDecay, 5.0)
                .with(AmpAttack, 1.4)
                .with(AmpRelease, 4.0)
                .with(Level, -12.0),
            Self::Halo => TrackKit::new(DualVco)
                .with(Knob1, SINE)
                .with(Knob2, TRIANGLE)
                .with(Knob3, 12.0)
                .with(Knob4, 9.0)
                .with(Knob6, 0.42)
                .with(Cutoff, 3200.0)
                .with(AmpAttack, 3.5)
                .with(AmpRelease, 4.0)
                .with(Level, -17.0),
            Self::Strings => TrackKit::new(DualVco)
                .with(Knob4, 11.0)
                .with(FilterType, crate::FilterType::Low24 as u8 as f32)
                .with(Cutoff, 1150.0)
                .with(Resonance, 0.14)
                .with(AmpAttack, 0.85)
                .with(AmpRelease, 3.5)
                .with(Level, -13.0),
            Self::Fifth => TrackKit::new(DualVco)
                .with(Knob1, TRIANGLE)
                .with(Knob2, SINE)
                .with(Knob3, 7.0)
                .with(Knob4, 2.0)
                .with(Knob6, 0.28)
                .with(Cutoff, 1300.0)
                .with(AmpAttack, 2.0)
                .with(AmpRelease, 3.8)
                .with(Level, -14.0),
            Self::Felt => TrackKit::new(Rhodes)
                .with(Knob1, 10.0)
                .with(Knob2, 0.12)
                .with(Knob3, 0.06)
                .with(Knob5, 0.05)
                .with(Knob7, 0.025)
                .with(Cutoff, 1700.0)
                .with(AmpAttack, 0.018)
                .with(AmpRelease, 2.4)
                .with(Level, -7.0),
            Self::Shimmer => TrackKit::new(Rhodes)
                .with(Knob1, 13.0)
                .with(Knob3, 0.58)
                .with(Knob7, 0.0)
                .with(Cutoff, 4400.0)
                .with(AmpAttack, 0.15)
                .with(AmpRelease, 3.7)
                .with(Level, -9.0),
            Self::Bell => TrackKit::new(Modal)
                .with(Knob2, 4.0)
                .with(Knob3, 2.0)
                .with(Knob4, 0.25)
                .with(Knob5, 0.32)
                .with(Knob8, 0.0)
                .with(Cutoff, 3700.0)
                .with(Level, -13.0),
            Self::Wood => TrackKit::new(Modal)
                .with(Knob2, 2.2)
                .with(Knob3, 1.0)
                .with(Knob4, 0.18)
                .with(Knob5, 0.24)
                .with(Cutoff, 2400.0)
                .with(Level, -11.0),
            Self::Drop => TrackKit::new(Modal)
                .with(Knob2, 1.6)
                .with(Knob3, 4.0)
                .with(Knob6, -5.0)
                .with(Knob7, 0.045)
                .with(Cutoff, 4200.0)
                .with(Level, -15.0),
            Self::Wind => TrackKit::new(Air)
                .with(Knob1, 440.0)
                .with(Knob2, 0.17)
                .with(Knob3, 0.67)
                .with(Knob4, 0.09)
                .with(Knob8, 0.0)
                .with(Cutoff, 1500.0)
                .with(AmpAttack, 4.0)
                .with(AmpRelease, 4.0)
                .with(Level, -16.0),
            Self::Rain => TrackKit::new(Air)
                .with(Knob5, 190.0)
                .with(Knob6, 3250.0)
                .with(Knob7, 0.035)
                .with(Knob8, 0.92)
                .with(Cutoff, 5500.0)
                .with(AmpAttack, 2.0)
                .with(AmpRelease, 3.5)
                .with(Level, -18.0),
        };

        // Первый LFO меняет тембр, второй независимо ведёт звук по панораме.
        // Глубина задаётся в долях полного хода ручки.
        let (target, speed, depth, pan_speed, width) = match self {
            Self::Drone => (Knob6, 2.5, 0.12, 1.5, 0.025),
            Self::Dusk => (Cutoff, 4.0, 0.09, 2.7, 0.12),
            Self::Halo => (Knob6, 3.1, 0.21, -4.5, 0.23),
            Self::Strings => (Cutoff, 5.0, 0.11, -2.1, 0.15),
            Self::Fifth => (Knob6, 1.9, 0.14, 3.6, 0.17),
            Self::Felt => (Cutoff, 6.0, 0.04, 3.5, 0.07),
            Self::Shimmer => (Level, 48.0, 0.035, -9.0, 0.21),
            Self::Bell => (Cutoff, 5.7, 0.06, 6.0, 0.25),
            Self::Wood => (Cutoff, 3.2, 0.07, -5.3, 0.19),
            Self::Drop => (Cutoff, 4.2, 0.05, 13.0, 0.32),
            Self::Wind => (Knob1, 2.3, 0.13, -3.2, 0.28),
            Self::Rain => (Cutoff, 3.7, 0.06, 1.8, 0.16),
        };
        sound
            .with(Lfo1Dest, destination(target))
            .with(Lfo1Speed, speed)
            .with(Lfo1Depth, depth)
            .with(Lfo2Dest, destination(Pan))
            .with(Lfo2Speed, pan_speed)
            .with(Lfo2Depth, width)
    }
}

fn destination(param: ParamId) -> f32 {
    Destination::ALL
        .iter()
        .position(|&d| d == Destination::Param(param))
        .expect("ручка доступна для LFO") as f32
}

/// Готовый набор для игры с MIDI-клавиатуры.
pub fn kit() -> Kit {
    let mut kit = Kit {
        tempo: 64.0,
        midi: MidiSettings {
            mode: MidiMode::Channels,
            ..MidiSettings::default()
        },
        ..Kit::default()
    };
    kit.tracks[..MIDI_TRACKS].copy_from_slice(&Preset::ALL.map(Preset::track));
    kit
}
