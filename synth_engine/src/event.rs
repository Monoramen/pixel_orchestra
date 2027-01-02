//! События, которыми управляется движок.

use crate::{MachineKind, ParamId};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Event {
    /// Сила удара от 0 до 1. Ноль — тоже удар, просто неслышный.
    NoteOn { track: u8, key: u8, velocity: f32 },
    /// Действует только на машины, которые слушают клавишу ([`MachineKind::is_held`]).
    NoteOff { track: u8, key: u8 },
    /// Педаль: пока она нажата, отпущенные клавиши продолжают звучать.
    Pedal { track: u8, down: bool },
    /// Сдвиг высоты всей дорожки.
    Bend { track: u8, semitones: f32 },
    /// Повернуть ручку. Положение от 0 до 1, единицы и шкала описаны в [`crate::ParamInfo`].
    Param {
        track: u8,
        param: ParamId,
        value: f32,
    },
    /// То же, но только до следующей ноты этой дорожки.
    /// Чтобы изменить один удар, событие ставят сразу после его `NoteOn` с тем же смещением.
    Lock {
        track: u8,
        param: ParamId,
        value: f32,
    },
    /// Сменить модель звука. Её восемь ручек встают в обычное положение, остальные не меняются.
    Machine { track: u8, machine: MachineKind },
    /// Дорожка приседает: становится тише на долю `depth` и за долю секунды возвращается.
    /// Ставят вместе с ударом бочки, чтобы её было слышно сквозь аккорды.
    Duck { track: u8, depth: f32 },
    /// Темп для LFO, ударов в минуту.
    Tempo { bpm: f32 },
    /// Быстро и без щелчка заглушить все дорожки. Педали отпускаются.
    AllOff,
}

/// Событие и его место в блоке, в сэмплах от начала.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimedEvent {
    pub offset: u32,
    pub event: Event,
}
