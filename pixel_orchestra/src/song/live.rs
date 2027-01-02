//! Звуки партии усадьбы в приборе: он показывает то, что играет, а повёрнутое игроком ложится поверх. Без ECS.
//!
//! Партия сама крутит свои ручки каждый такт, поэтому поворот игрока хранится как сдвиг от неё.

use std::collections::HashMap;

use synth_engine::{MachineKind, ParamId, TrackKit};

use super::TRACKS;

/// Какая музыка играет: трек усадьбы, а у сочинителя ещё номер и стиль.
pub(crate) type LiveKey = (usize, u32, usize);
/// Звуки шести дорожек, последний — мелодия сочинителя.
pub(crate) type LiveKits = [Option<TrackKit>; TRACKS + 1];

/// Что игрок поменял в одном звуке.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Tweak {
    /// Звук, который игрок поставил вместо своего у партии.
    instead: Option<TrackKit>,
    /// На сколько повёрнута каждая ручка.
    turns: [f32; ParamId::COUNT],
}

const UNTOUCHED: Tweak = Tweak {
    instead: None,
    turns: [0.0; ParamId::COUNT],
};

impl Tweak {
    fn start(&self, base: &TrackKit) -> TrackKit {
        self.instead.unwrap_or(*base)
    }

    fn apply(&self, base: &TrackKit) -> TrackKit {
        let mut kit = self.start(base);
        for (place, turn) in kit.params.iter_mut().zip(self.turns) {
            if turn != 0.0 {
                *place = (*place + turn).clamp(0.0, 1.0);
            }
        }
        kit
    }
}

/// Правки одной музыки, для отмены.
#[derive(Debug, Clone, Copy)]
pub(super) struct Edits {
    key: LiveKey,
    tweaks: [Tweak; TRACKS + 1],
}

#[derive(Debug)]
pub(super) struct Live {
    edits: Edits,
    bases: LiveKits,
    /// Что звучит: звук партии с правками.
    kits: LiveKits,
    /// Правки другой музыки: вернётся она — вернутся и они.
    others: HashMap<LiveKey, [Tweak; TRACKS + 1]>,
}

impl Live {
    pub fn new(key: LiveKey) -> Self {
        Self {
            edits: Edits {
                key,
                tweaks: [UNTOUCHED; TRACKS + 1],
            },
            bases: [None; TRACKS + 1],
            kits: [None; TRACKS + 1],
            others: HashMap::new(),
        }
    }

    pub fn show(&mut self, key: LiveKey, bases: LiveKits) {
        if key != self.edits.key {
            let tweaks = self.others.remove(&key).unwrap_or([UNTOUCHED; TRACKS + 1]);
            let Edits { key, tweaks } = std::mem::replace(&mut self.edits, Edits { key, tweaks });
            self.others.insert(key, tweaks);
        } else if bases == self.bases {
            return;
        }
        self.bases = bases;
        self.mix();
    }

    fn mix(&mut self) {
        self.kits = std::array::from_fn(|track| {
            let base = self.bases[track].as_ref()?;
            Some(self.edits.tweaks[track].apply(base))
        });
    }

    pub fn kit(&self, track: usize) -> Option<&TrackKit> {
        self.kits[track].as_ref()
    }

    pub fn edits(&self) -> Edits {
        self.edits
    }

    pub fn undo(&mut self, edits: Edits) {
        if edits.key == self.edits.key {
            self.edits = edits;
            self.mix();
        } else {
            self.others.insert(edits.key, edits.tweaks);
        }
    }

    /// Положение ручки, пока её не трогали.
    pub fn start(&self, track: usize, param: ParamId) -> Option<f32> {
        let base = self.bases[track].as_ref()?;
        Some(self.edits.tweaks[track].start(base).params[param.index()])
    }

    pub fn turn(&mut self, track: usize, param: ParamId, position: f32) {
        if let Some(start) = self.start(track, param) {
            self.edits.tweaks[track].turns[param.index()] = position - start;
            self.mix();
        }
    }

    /// Ставит вместо звука партии другой.
    pub fn put(&mut self, track: usize, kit: TrackKit) {
        self.edits.tweaks[track] = Tweak {
            instead: Some(kit),
            ..UNTOUCHED
        };
        self.mix();
    }

    /// Меняет модель звука. Своя модель партии возвращается вместе с её ручками.
    pub fn set_machine(&mut self, track: usize, machine: MachineKind) {
        let (Some(base), Some(mut kit)) = (self.bases[track], self.kits[track]) else {
            return;
        };
        if base.machine == machine {
            self.edits.tweaks[track] = UNTOUCHED;
            self.mix();
        } else {
            kit.set_machine(machine);
            self.put(track, kit);
        }
    }
}

#[cfg(test)]
mod tests {
    use synth_engine::ParamId::{Cutoff, Level};

    use super::*;

    fn kits(cutoff: f32) -> LiveKits {
        [Some(TrackKit::new(MachineKind::Spectra).with(Cutoff, cutoff)); TRACKS + 1]
    }

    #[test]
    fn turned_knob_follows_the_part_and_returns_with_its_track() {
        let (first, second) = ((3, 1, 0), (3, 2, 0));
        let mut live = Live::new(first);
        live.show(first, kits(800.0));
        let place = |live: &Live| live.kit(4).unwrap().params[Cutoff.index()];
        let calm = place(&live);
        live.turn(4, Cutoff, calm + 0.1);
        assert!((place(&live) - calm - 0.1).abs() < 1e-5);
        // В дропе партия открыла фильтр: поворот игрока остался сверху.
        live.show(first, kits(1_600.0));
        assert!(place(&live) > calm + 0.15);
        // Другой трек начинается нетронутым, а прежний помнит правки.
        live.show(second, kits(800.0));
        assert_eq!(place(&live), calm);
        live.show(first, kits(800.0));
        assert!((place(&live) - calm - 0.1).abs() < 1e-5);
    }

    #[test]
    fn swapped_machine_stays_and_its_own_one_comes_back() {
        let key = (3, 1, 0);
        let mut live = Live::new(key);
        live.show(key, kits(800.0));
        let before = *live.kit(3).unwrap();
        let edits = live.edits();
        live.set_machine(3, MachineKind::Guitar);
        live.turn(3, Level, 0.5);
        live.show(key, kits(900.0));
        assert_eq!(live.kit(3).unwrap().machine, MachineKind::Guitar);
        live.set_machine(3, MachineKind::Spectra);
        live.show(key, kits(800.0));
        assert_eq!(*live.kit(3).unwrap(), before);
        live.set_machine(3, MachineKind::Chip);
        live.undo(edits);
        assert_eq!(*live.kit(3).unwrap(), before);
    }
}
