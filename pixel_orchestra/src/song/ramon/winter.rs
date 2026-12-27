//! Callimba. Одна полная MIDI-запись, включая вступление и затухание.

use super::*;
use crate::phrases::file::recording;

// В записи четверть длится 781085 мкс. Транспорт игры считает целые BPM.
pub(super) const BPM: u32 = 77;
const BARS: usize = 69;
// Зимой на месте тома звучит правый голос хора. Нижний и верхний регистры
// не пересекаются, поэтому NoteOff одного не глушит другой.
pub(super) const RIGHT: usize = TOM;

pub(super) fn right_voice(track: usize) -> Option<f32> {
    match track {
        t if t == Pad.index() => Some(1.0),
        BELL => Some(0.88),
        _ => None,
    }
}

fn score() -> Vec<Vec<score::Strike>> {
    let (ppq, notes) = recording(include_bytes!("../../../assets/ramon/callimba.mid"))
        .expect("встроенная партия Callimba");
    assert!(!notes.is_empty(), "нет нот Callimba");
    let step = ppq / crate::sequencer::STEPS_PER_BEAT as u64;
    let mut steps: Vec<Vec<_>> = (0..BARS * LOOP_STEPS).map(|_| Vec::new()).collect();
    for note in notes {
        let track = match (note.channel, note.key) {
            (0, _) => Lead.index(),
            (1, _) => PIANO,
            (2, _) => Pad.index(),
            (3, _) => BELL,
            (4, _) => Bass.index(),
            (5, _) => GUEST,
            (9, 36) => Kick.index(),
            (9, 38) => Snare.index(),
            (9, 42) => Hat.index(),
            (9, 49) => CYMBAL,
            _ => unreachable!("неизвестная партия Callimba"),
        };
        let end = note.end.expect("встроенная нота без NoteOff");
        steps[(note.start / step) as usize].push(score::Strike {
            track,
            key: if note.channel == 9 {
                BASE_KEY
            } else {
                note.key
            },
            velocity: f32::from(note.velocity) / 127.0,
            offset: (note.start % step) as f64 / step as f64,
            length: (end - note.start) as f64 / step as f64,
        });
    }
    steps
}

fn choir(detune: f32, pan: f32) -> TrackKit {
    TrackKit::new(MachineKind::DualVco)
        .with(Knob1, 3.0)
        .with(Knob2, 3.0)
        .with(Knob4, detune)
        .with(Drift, 0.68)
        .with(AmpAttack, 0.64)
        .with(AmpDecay, 2.5)
        .with(AmpSustain, 0.91)
        .with(AmpRelease, 2.95)
        .with(Cutoff, 2400.0)
        .with(Pan, pan)
        .with(Level, -14.0)
}

pub(super) fn arrangement() -> Arrangement {
    // Уровни подобраны по полному рендеру: около −19 LUFS до общей шины, как у Ami.
    let kits = Track::ALL.map(|track| match track {
        Kick => TrackKit::new(MachineKind::KickDeep)
            .with(Knob1, 56.0)
            .with(Knob2, 0.53)
            .with(Knob3, 18.0)
            .with(Knob4, 0.022)
            .with(Knob5, 0.07)
            .with(Knob6, 1800.0)
            .with(Level, -15.0),
        Snare => TrackKit::new(MachineKind::Snare)
            .with(Knob1, 275.0)
            .with(Knob2, 0.085)
            .with(Knob3, 0.24)
            .with(Knob4, 1850.0)
            .with(Knob5, 0.88)
            .with(Level, -18.0),
        Hat => TrackKit::new(MachineKind::Hat)
            .with(Knob1, 330.0)
            .with(Knob2, 0.14)
            .with(Knob3, 7100.0)
            .with(Knob4, 0.18)
            .with(Knob5, 0.7)
            .with(Pan, 0.22)
            .with(Level, -24.0),
        Bass => TrackKit::new(MachineKind::DualVco)
            .with(Knob1, 3.0)
            .with(Knob2, 2.0)
            .with(Knob3, 12.0)
            .with(Knob4, 3.0)
            .with(Knob6, 0.24)
            .with(AmpAttack, 0.026)
            .with(AmpDecay, 2.0)
            .with(AmpSustain, 0.65)
            .with(AmpRelease, 1.38)
            .with(Cutoff, 420.0)
            .with(Level, -14.0),
        Lead => TrackKit::new(MachineKind::Modal)
            .with(Knob2, 1.2)
            .with(Knob3, 1.0)
            .with(Knob4, 0.79)
            .with(Knob5, 0.29)
            .with(Knob8, 0.018)
            .with(AmpAttack, 0.006)
            .with(Cutoff, 6100.0)
            .with(Pan, -0.23)
            .with(Level, -21.5),
        Pad => choir(19.0, -0.86),
    });
    let cymbal = TrackKit::new(MachineKind::Cymbal)
        .with(Knob2, 0.64)
        .with(Knob3, 5200.0)
        .with(Pan, -0.32)
        .with(Level, -25.0);
    let tines = Preset::Felt
        .track()
        .with(Knob1, 2.4)
        .with(Knob2, 0.24)
        .with(Knob7, 0.02)
        .with(AmpAttack, 0.017)
        .with(AmpRelease, 0.86)
        .with(Cutoff, 3200.0)
        .with(Pan, 0.27)
        .with(Level, -13.0);
    let glass = choir(14.0, -0.36)
        .with(Drift, 0.48)
        .with(AmpAttack, 0.21)
        .with(AmpRelease, 1.8)
        .with(Level, -9.0);
    Arrangement {
        now: Tune::Callimba,
        next: Tune::Callimba,
        choice: None,
        own: None,
        kits,
        extra: [
            (RIGHT, choir(34.0, 0.86)),
            (CYMBAL, cymbal),
            (PIANO, tines),
            (BELL, glass),
        ],
        free: [true; TRACKS],
        last: None,
        steps: score(),
        tick: 0,
    }
}
