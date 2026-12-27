//! Своя музыка: `assets/midi/guitar.mid` рядом с программой играют гитары, бас и ударные игры.

use std::collections::BTreeMap;

use super::{
    score::{Strike, drum},
    *,
};
use crate::phrases::file::{FileError, RawNote, recording, tempo};

const FILE: &str = "guitar";
/// Канал ударных в MIDI, если считать от нуля.
const DRUMS: u8 = 9;
/// Канал, который в среднем ниже этой клавиши, играет бас.
const BASS_BELOW: f32 = 45.0;
/// Темп, если в файле его нет.
const USUAL_BPM: u32 = 120;
/// Длиннее не бывает: испорченный файл не займёт всю память.
const MAX_STEPS: usize = 1000 * LOOP_STEPS;

/// Прочитанный файл. Партии из него строятся заново при каждом включении.
pub(super) struct Own {
    pub(super) bpm: u32,
    ticks_per_beat: u64,
    notes: Vec<RawNote>,
}

impl Own {
    /// `None`, если файла нет или он не подходит.
    pub(super) fn load() -> Option<Self> {
        let bytes = crate::phrases::own_file(FILE)?;
        Self::read(&bytes)
            .inspect_err(|error| warn!("{FILE}.mid не подходит: {error}"))
            .ok()
    }

    fn read(bytes: &[u8]) -> Result<Self, FileError> {
        let (ticks_per_beat, notes) = recording(bytes)?;
        if notes.is_empty() {
            return Err(FileError::NoNotes);
        }
        Ok(Self {
            bpm: tempo(bytes).unwrap_or(USUAL_BPM).clamp(40, 240),
            ticks_per_beat,
            notes,
        })
    }

    pub(super) fn arrangement(&self) -> Arrangement {
        let to_steps = |ticks: u64| {
            ticks as f64 * crate::sequencer::STEPS_PER_BEAT as f64 / self.ticks_per_beat as f64
        };
        let parts = self.parts();
        let mut steps: Vec<Vec<Strike>> = Vec::new();
        for note in &self.notes {
            let start = to_steps(note.start);
            let index = start as usize;
            if index >= MAX_STEPS {
                continue;
            }
            if index >= steps.len() {
                let bars = index / LOOP_STEPS + 1;
                steps.resize_with(bars * LOOP_STEPS, Vec::new);
            }
            let force = f32::from(note.velocity) / 127.0;
            let (track, key, velocity) = if note.channel == DRUMS {
                // У бочки в General MIDI два номера.
                let (track, key, level) = drum(note.key.max(36));
                (track, key, force * level)
            } else {
                (parts[&note.channel], note.key, force)
            };
            steps[index].push(Strike {
                track,
                key,
                velocity,
                offset: start.fract(),
                // Неотпущенная нота тянется такт.
                length: note
                    .end
                    .map_or(LOOP_STEPS as f64, |end| to_steps(end - note.start).max(0.1)),
            });
        }
        road::with_guitars(steps)
    }

    /// Кто играет каждый канал: низкий — бас, остальные по очереди две гитары.
    fn parts(&self) -> BTreeMap<u8, usize> {
        let mut heights: BTreeMap<u8, (f32, f32)> = BTreeMap::new();
        for note in self.notes.iter().filter(|note| note.channel != DRUMS) {
            let (sum, count) = heights.entry(note.channel).or_default();
            *sum += f32::from(note.key);
            *count += 1.0;
        }
        let mut guitars = [PIANO, Lead.index()].into_iter().cycle();
        let part = |(channel, (sum, count))| {
            let track = if sum / count < BASS_BELOW {
                Bass.index()
            } else {
                guitars.next().expect("гитары идут по кругу")
            };
            (channel, track)
        };
        heights.into_iter().map(part).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn midi_file_is_shared_between_bass_drums_and_guitars() {
        let own = Own::read(include_bytes!("../../../assets/ramon/callimba.mid")).unwrap();
        assert_eq!(own.bpm, winter::BPM);
        let parts = own.parts();
        let has = |track| parts.values().any(|part| *part == track);
        assert!(has(PIANO) && has(Lead.index()), "{parts:?}");
        let score = own.arrangement();
        assert_eq!(score.steps.len() % LOOP_STEPS, 0);
        assert!(
            score
                .steps
                .iter()
                .flatten()
                .any(|s| s.track == Kick.index())
        );
        assert!(Own::read(b"not midi").is_err());
    }
}
