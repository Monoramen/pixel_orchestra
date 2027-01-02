//! Движок синтезатора: 12 дорожек, управление событиями и MIDI.
//!
//! Не зависит ни от игры, ни от плагина. [`Engine::process`] можно вызывать в звуковом потоке:
//! он не выделяет память, не ждёт блокировок и не паникует.

#![forbid(unsafe_code)]

pub mod ambient;
mod dsp;
mod engine;
mod event;
mod kit;
mod lfo;
mod machine;
mod midi;
mod params;
mod track;
mod voice;

pub use engine::Engine;
pub use event::{Event, TimedEvent};
pub use kit::{Kit, TrackKit};
pub use lfo::{Destination, LfoMode, LfoWave};
pub use machine::MachineKind;
pub use midi::{MidiMode, MidiSettings};
pub use params::{Curve, ParamId, ParamInfo, Unit};
pub use track::FilterType;

/// Первые 12 дорожек управляются через MIDI.
const MIDI_TRACKS: usize = 12;

/// Дополнительные дорожки управляются событиями движка напрямую.
pub const TRACKS: usize = MIDI_TRACKS
    + if cfg!(feature = "extra-tracks") {
        10
    } else {
        0
    };

/// Номер дорожки для ручек мастера. Сейчас у неё одна ручка: [`ParamId::Level`].
pub const FX_TRACK: u8 = TRACKS as u8;

/// Раз в столько сэмплов пересчитываются коэффициенты и LFO.
pub(crate) const CONTROL_INTERVAL: usize = 16;

/// Клавиша, на которой ударные звучат ровно так, как настроена ручка `Tune`.
pub const BASE_KEY: u8 = 60;
