//! Время исходных MIDI — 96 тиков на четверть. В копии synth2.mid начальный
//! delta-time 8F FF FF FF 00 (переполнение) заменён нулём по атаке в MP3.
use super::*;
use crate::phrases::file::{RawNote, recording};

const STEP: usize = 24;
const SEVEN: usize = 14;
const EIGHT: usize = 16;
const BRIDGE: usize = 40 * SEVEN;
const RETURN: usize = BRIDGE + 9 * EIGHT;
const REPRISE: usize = RETURN + 16 * SEVEN;
const END: usize = REPRISE + 18 * SEVEN;

#[derive(PartialEq)]
pub(super) struct Strike {
    pub track: usize,
    pub key: u8,
    pub velocity: f32,
    pub offset: f64,
    pub length: f64,
}

fn clip(bytes: &[u8]) -> Vec<RawNote> {
    let (ppq, notes) = recording(bytes).expect("встроенная партия Ami");
    assert_eq!(ppq, 96);
    notes
}

pub(super) fn drum(key: u8) -> (usize, u8, f32) {
    match key {
        36 => (Kick.index(), BASE_KEY, 1.0),
        39 => (Snare.index(), BASE_KEY, 1.0),
        38 | 40 => (Snare.index(), key + 21, 0.48),
        45 | 47 | 48 | 50 => (TOM, key + 12, 0.72),
        49 | 52 | 53 => (CYMBAL, key + 9, 0.85),
        51 => (CYMBAL, BASE_KEY, 0.35),
        55 => (Hat.index(), key + 9, 0.5),
        _ => (Hat.index(), key + 9, 0.85),
    }
}

struct Score(Vec<Vec<Strike>>);

impl Score {
    fn push(&mut self, track: usize, key: u8, velocity: f32, start: usize, ticks: usize) {
        if start >= END * STEP {
            return;
        }
        // Закрываем клавишу перед повторной атакой даже при легато на границе клипов.
        let length = ticks.min(END * STEP - start) as f64 / STEP as f64;
        self.0[start / STEP].push(Strike {
            track,
            key,
            velocity,
            offset: (start % STEP) as f64 / STEP as f64,
            length: length - 0.001,
        });
    }

    fn place(
        &mut self,
        notes: &[RawNote],
        track: usize,
        from: usize,
        at: usize,
        steps: usize,
        gain: f32,
    ) {
        for note in notes {
            let Some(t) = (note.start as usize).checked_sub(from * STEP) else {
                continue;
            };
            if t >= steps * STEP {
                continue;
            }
            let start = at * STEP + t;
            let length = (note.end.expect("встроенная нота без NoteOff") - note.start) as usize;
            let velocity = note.velocity as f32 / 127.0 * gain;
            if track == Kick.index() {
                let (channel, key, level) = drum(note.key);
                self.push(channel, key, velocity * level, start, length);
            } else {
                let key = note.key + if track == Bass.index() { 12 } else { 0 };
                self.push(track, key, velocity, start, length);
                // В synth1.mid одна клавиша. В записи слышна и большая терция пресета.
                if track == GUEST {
                    self.push(track, key + 4, velocity * 0.68, start, length);
                }
                // Верхние акценты арпеджио дублирует тихий колокольчик.
                if track == Lead.index() && key >= 81 {
                    self.push(BELL, key, velocity * 0.85, start, length);
                }
            }
        }
    }
}

pub(super) fn arrange() -> Vec<Vec<Strike>> {
    let first = clip(include_bytes!("../../../assets/ramon/synth1.mid"));
    let arp = clip(include_bytes!("../../../assets/ramon/synth2.mid"));
    let cloud = clip(include_bytes!("../../../assets/ramon/cloudsynth.mid"));
    let bass = clip(include_bytes!("../../../assets/ramon/bass.mid"));
    let drums = clip(include_bytes!("../../../assets/ramon/drums.mid"));
    let mut score = Score((0..END).map(|_| Vec::new()).collect());

    score.place(&first, GUEST, 0, 0, 24 * SEVEN, 0.86);
    for start in [8 * SEVEN, REPRISE] {
        score.place(&bass, Bass.index(), 0, start, 8 * SEVEN, 0.93);
    }
    // В первом проходе арпеджио отвечает через такт, затем звучит непрерывно.
    for bar in 16..40 {
        let source = (bar + 7) % 8;
        if bar >= 24 || bar % 2 == 0 {
            score.place(&arp, Lead.index(), source * SEVEN, bar * SEVEN, SEVEN, 0.92);
        }
        let root = [40, 45, 43, 45, 38, 40, 47, 33][bar % 8];
        score.push(Bass.index(), root, 0.87, bar * SEVEN * STEP, 96);
        // Электропиано отвечает арпеджио в паузе после баса.
        let chord = match root {
            40 => [55, 59, 62],
            43 => [55, 59, 66],
            38 => [54, 57, 64],
            47 => [54, 57, 62],
            _ => [55, 61, 64],
        };
        let accent = if bar % 2 == 0 { 6 } else { 8 };
        for (i, key) in chord.into_iter().enumerate() {
            score.push(
                PIANO,
                key,
                0.54,
                (bar * SEVEN + accent) * STEP + i,
                4 * STEP,
            );
        }
    }
    // В drums.mid после шестнадцати тактов 7/8 идёт четыре такта 8/8.
    for bar in 8..24 {
        let level = if bar < 16 { 0.68 } else { 0.83 };
        score.place(
            &drums,
            Kick.index(),
            (bar % 4) * SEVEN,
            bar * SEVEN,
            SEVEN,
            level,
        );
    }
    score.place(&drums, Kick.index(), 0, 24 * SEVEN, 16 * SEVEN, 1.0);
    score.place(&cloud, Pad.index(), 0, BRIDGE, 10 * EIGHT, 1.0);
    // Нижние голоса из полного микса под воздушной партией cloudsynth.
    let chords = [
        [48, 52, 55],
        [43, 50, 55],
        [45, 52, 59],
        [47, 55, 59],
        [48, 52, 55],
        [43, 50, 55],
        [47, 52, 59],
        [50, 55, 59],
        [57, 64, 74],
    ];
    for (bar, chord) in chords.into_iter().enumerate() {
        for key in chord {
            score.push(
                PIANO,
                key,
                0.63,
                (BRIDGE + bar * EIGHT) * STEP,
                EIGHT * STEP,
            );
        }
    }
    for pass in 0..2 {
        score.place(
            &drums,
            Kick.index(),
            16 * SEVEN,
            BRIDGE + pass * 4 * EIGHT,
            4 * EIGHT,
            0.85,
        );
    }
    for tick in [624, 640, 654, 656, 668, 670, 672] {
        score.push(Kick.index(), BASE_KEY, 0.87, tick * STEP, STEP);
    }

    // После перехода бас держит весь такт. Последний проход растворяется в коде.
    for bar in 0..16 {
        let at = RETURN + bar * SEVEN;
        let key = match bar {
            2 | 15 => 40,
            _ => [40, 43, 47, 45][bar % 4],
        };
        score.push(Bass.index(), key, 0.86, at * STEP, SEVEN * STEP);
        score.place(&drums, Kick.index(), (bar % 2) * 2 * SEVEN, at, SEVEN, 0.98);
    }
    for bar in 0..33 {
        let at = RETURN + bar * SEVEN;
        let gain = if bar < 30 {
            0.88
        } else {
            (33 - bar) as f32 * 0.22
        };
        score.place(&arp, Lead.index(), bar % 8 * SEVEN, at, SEVEN, gain);
        let voices = match bar {
            16.. => [69, 74, 76],
            _ if bar % 4 == 0 => [71, 74, 76],
            _ if bar % 4 == 1 => [67, 71, 74],
            _ if bar % 4 == 2 => [71, 74, 78],
            _ => [69, 74, 76],
        };
        for key in voices {
            score.push(GUEST, key, 0.52 * gain, at * STEP, SEVEN * STEP);
            if bar >= 16 {
                score.push(Pad.index(), key + 12, 0.49 * gain, at * STEP, SEVEN * STEP);
            }
        }
        if bar >= 16 && bar % 2 == 0 {
            for (i, key) in [69, 74, 76].into_iter().enumerate() {
                score.push(BELL, key, 0.47 * gain, (at + 4 * i) * STEP, 2 * STEP);
            }
        }
    }
    score.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ami_keeps_the_clip_boundaries_and_substeps() {
        let score = arrange();
        assert_eq!(score.len(), 1180);
        let has = |i: usize, track: Track, key| {
            score[i]
                .iter()
                .any(|s| s.track == track.index() && s.key == key)
        };
        assert!(has(112, Bass, 38));
        assert!(has(154, Bass, 41));
        assert!(has(560, Pad, 67));
        assert!(has(704, Bass, 40));
        assert!(has(928, Bass, 38));
        let arp = score[351]
            .iter()
            .find(|s| s.track == Lead.index() && s.key == 66)
            .unwrap();
        assert_eq!(arp.offset, 1.0 / 24.0);
        assert_eq!(arp.velocity, 121.0 / 127.0 * 0.92);
    }
}
