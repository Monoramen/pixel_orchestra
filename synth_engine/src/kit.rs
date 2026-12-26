//! Набор: настройки всех дорожек и мастера. Постоянного размера, поэтому копируется без выделения памяти.

use crate::params::LEVEL;
use crate::{MachineKind, MidiSettings, ParamId, TRACKS};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Kit {
    pub tracks: [TrackKit; TRACKS],
    /// Положение ручки общей громкости.
    pub master_level: f32,
    /// Темп для LFO, ударов в минуту.
    pub tempo: f32,
    pub midi: MidiSettings,
}

impl Default for Kit {
    fn default() -> Self {
        Self {
            tracks: [TrackKit::new(MachineKind::KickDeep); TRACKS],
            master_level: LEVEL.to_position(0.0),
            tempo: 120.0,
            midi: MidiSettings::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrackKit {
    pub machine: MachineKind,
    /// Положения ручек от 0 до 1 в порядке [`ParamId::ALL`].
    pub params: [f32; ParamId::COUNT],
}

impl TrackKit {
    /// Машина с ручками по умолчанию.
    pub fn new(machine: MachineKind) -> Self {
        Self {
            machine,
            params: ParamId::ALL.map(|param| param.info(machine).default_position()),
        }
    }

    /// Меняет машину. Её ручки встают в обычное положение, остальные остаются.
    pub fn set_machine(&mut self, machine: MachineKind) {
        let fresh = Self::new(machine);
        let knobs = machine.knobs().len();
        self.machine = machine;
        self.params[..knobs].copy_from_slice(&fresh.params[..knobs]);
    }

    /// Ставит ручку в герцах, секундах, децибелах — в единицах из её описания.
    pub fn with(mut self, param: ParamId, units: f32) -> Self {
        self.params[param.index()] = param.info(self.machine).to_position(units);
        self
    }
}
