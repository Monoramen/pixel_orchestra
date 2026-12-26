//! Chord recognition from a set of known notes.

use crate::{CHORD_DEFINITIONS, Pitch, interval_definition};
use std::sync::OnceLock;

const PITCH_CLASSES: u8 = 12;
const PITCH_CLASS_MASK: u16 = 0x0fff;
const PERFECT_FIFTH: u16 = 1 << 7;
/// Fewer distinct notes are an interval, not a chord.
const MIN_PITCH_CLASSES: u32 = 3;

// An omitted fifth is common practice, a note outside the chord is an error.
const MISSING_FIFTH_PENALTY: f32 = 0.1;
const MISSING_NOTE_PENALTY: f32 = 0.25;
const EXTRA_NOTE_PENALTY: f32 = 0.35;
const MIN_SCORE: f32 = 0.5;

/// One interpretation of a set of notes.
///
/// `missing` and `extra` are pitch class masks: bit 0 is C, bit 11 is B.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChordMatch {
    /// Root pitch class, 0..=11.
    pub root: u8,
    /// Key from [`CHORD_DEFINITIONS`].
    pub quality: &'static str,
    /// Position of the bass in the chord: 0 for root position, 1 for the first
    /// inversion and so on. `None` when the bass does not belong to the chord.
    pub inversion: Option<u8>,
    /// Pitch class of the lowest note, 0..=11.
    pub bass: u8,
    /// Chord notes that were not played.
    pub missing: u16,
    /// Played notes that do not belong to the chord.
    pub extra: u16,
    /// 1.0 for an exact match, lower for an incomplete one.
    pub score: f32,
}

impl ChordMatch {
    pub fn is_exact(&self) -> bool {
        self.missing == 0 && self.extra == 0
    }
}

/// Interval masks relative to the root, in [`CHORD_DEFINITIONS`] order.
fn chord_masks() -> &'static [u16; CHORD_DEFINITIONS.len()] {
    static MASKS: OnceLock<[u16; CHORD_DEFINITIONS.len()]> = OnceLock::new();
    MASKS.get_or_init(|| {
        CHORD_DEFINITIONS.map(|definition| {
            definition
                .interval_keys
                .iter()
                .filter_map(|key| interval_definition(key))
                .fold(0, |mask, interval| {
                    mask | 1 << (interval.semitones % PITCH_CLASSES)
                })
        })
    })
}

fn pitch_class_mask(pitches: &[Pitch]) -> u16 {
    pitches
        .iter()
        .fold(0, |mask, pitch| mask | 1 << pitch.note_index())
}

/// Express an absolute mask relative to `root`.
fn relative_to(mask: u16, root: u8) -> u16 {
    (mask >> root | mask << (PITCH_CLASSES - root)) & PITCH_CLASS_MASK
}

/// Turn a mask relative to `root` back into an absolute one.
fn absolute_from(mask: u16, root: u8) -> u16 {
    (mask << root | mask >> (PITCH_CLASSES - root)) & PITCH_CLASS_MASK
}

/// Detect a canonical chord quality from a root and pitch collection.
///
/// The notes must form exactly that chord; only the perfect fifth of a chord
/// with four or more notes may be omitted. The result is a display-neutral key
/// such as `"Major Triad"` or `"Minor Triad"`.
pub fn detect_chord_quality(root: Pitch, pitches: &[Pitch]) -> Option<&'static str> {
    let played = relative_to(pitch_class_mask(pitches), root.note_index());
    let find = |matches: &dyn Fn(u16) -> bool| {
        CHORD_DEFINITIONS
            .iter()
            .zip(chord_masks())
            .find(|&(_, &mask)| matches(mask))
            .map(|(definition, _)| definition.key)
    };
    find(&|mask| mask == played).or_else(|| {
        find(&|mask| {
            mask.count_ones() > MIN_PITCH_CLASSES
                && mask & PERFECT_FIFTH != 0
                && mask & !PERFECT_FIFTH == played
        })
    })
}

/// Name a chord from its notes, best interpretation first.
///
/// Several exact answers are normal: C6 and Am7 contain the same notes, as do
/// all roots of an augmented or diminished seventh chord. The interpretation
/// whose root is in the bass goes first. The root itself must be played.
pub fn recognize_chords(pitches: &[Pitch]) -> Vec<ChordMatch> {
    let played = pitch_class_mask(pitches);
    let Some(bass) = pitches.iter().min_by_key(|pitch| pitch.midi) else {
        return Vec::new();
    };
    if played.count_ones() < MIN_PITCH_CLASSES {
        return Vec::new();
    }
    let bass = bass.note_index();

    let mut matches = Vec::new();
    for root in (0..PITCH_CLASSES).filter(|root| played & 1 << root != 0) {
        let relative = relative_to(played, root);
        let bass_interval = (bass + PITCH_CLASSES - root) % PITCH_CLASSES;
        for (definition, &mask) in CHORD_DEFINITIONS.iter().zip(chord_masks()) {
            let missing = mask & !relative;
            let extra = relative & !mask;
            let score = 1.0
                - (missing & PERFECT_FIFTH).count_ones() as f32 * MISSING_FIFTH_PENALTY
                - (missing & !PERFECT_FIFTH).count_ones() as f32 * MISSING_NOTE_PENALTY
                - extra.count_ones() as f32 * EXTRA_NOTE_PENALTY;
            if score < MIN_SCORE {
                continue;
            }
            matches.push(ChordMatch {
                root,
                quality: definition.key,
                inversion: definition
                    .interval_keys
                    .iter()
                    .filter_map(|key| interval_definition(key))
                    .position(|interval| interval.semitones % PITCH_CLASSES == bass_interval)
                    .map(|position| position as u8),
                bass,
                missing: absolute_from(missing, root),
                extra: absolute_from(extra, root),
                score,
            });
        }
    }
    // The sort is stable, so equal candidates keep the definition order.
    matches.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| (a.root != bass).cmp(&(b.root != bass)))
    });
    matches
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build_chord;

    fn pitches(midis: &[u8]) -> Vec<Pitch> {
        midis.iter().copied().map(Pitch::new).collect()
    }

    #[test]
    fn quality_rejects_extra_notes_and_allows_an_omitted_fifth() {
        let root = Pitch::new(60);
        for (notes, expected) in [
            (vec![60, 64, 67], Some("Major Triad")),
            (vec![60, 64, 67, 66], None),
            ((60..72).collect(), None),
            (vec![60, 64, 70], Some("Dominant 7th")),
            (vec![60, 63, 70], Some("Minor 7th")),
            (vec![60, 64], None),
            (vec![60, 67], None),
            (vec![], None),
        ] {
            assert_eq!(
                detect_chord_quality(root, &pitches(&notes)),
                expected,
                "{notes:?}"
            );
        }
    }

    #[test]
    fn every_chord_root_and_inversion_is_recognized() {
        for definition in CHORD_DEFINITIONS {
            for root in 48..60 {
                let mut notes = build_chord(Pitch::new(root), definition.key).unwrap();
                // Close position, so each rotation really changes the bass.
                for note in &mut notes {
                    note.midi = root + (note.midi - root) % 12;
                }
                for inversion in 0..notes.len() {
                    let matches = recognize_chords(&notes);
                    let found = matches
                        .iter()
                        .find(|found| found.quality == definition.key && found.root == root % 12)
                        .unwrap_or_else(|| panic!("{} on {root}", definition.key));
                    assert!(found.is_exact() && found.score == 1.0);
                    assert!(matches[0].is_exact());
                    let bass = notes.iter().min_by_key(|note| note.midi).unwrap();
                    assert_eq!(found.bass, bass.note_index());
                    let position = usize::from(found.inversion.unwrap());
                    assert_eq!(notes[position].note_index(), bass.note_index());
                    if inversion == 0 {
                        assert_eq!(matches[0].root, root % 12, "{}", definition.key);
                        assert_eq!(found.inversion, Some(0));
                    }
                    let lowest = notes.iter_mut().min_by_key(|note| note.midi).unwrap();
                    lowest.midi += 12;
                }
            }
        }
    }

    #[test]
    fn bass_orders_chords_with_the_same_notes() {
        for (notes, first, second) in [
            ([60, 64, 67, 69], (0, "Major 6th"), (9, "Minor 7th")),
            ([57, 60, 64, 67], (9, "Minor 7th"), (0, "Major 6th")),
        ] {
            let matches = recognize_chords(&pitches(&notes));
            assert_eq!((matches[0].root, matches[0].quality), first);
            assert_eq!((matches[1].root, matches[1].quality), second);
            assert!(matches[..2].iter().all(ChordMatch::is_exact));
            assert!(!matches[2].is_exact());
        }
        let sus = recognize_chords(&pitches(&[60, 62, 67]));
        assert_eq!((sus[0].root, sus[0].quality), (0, "Sus2"));
        assert_eq!((sus[1].root, sus[1].quality), (7, "Sus4"));
    }

    #[test]
    fn missing_and_extra_notes_are_reported_as_pitch_classes() {
        let seventh = recognize_chords(&pitches(&[62, 66, 72]))[0];
        assert_eq!((seventh.root, seventh.quality), (2, "Dominant 7th"));
        assert_eq!((seventh.missing, seventh.extra), (1 << 9, 0));

        let found = recognize_chords(&pitches(&[62, 66, 69, 68]));
        let triad = found
            .iter()
            .find(|found| found.root == 2 && found.quality == "Major Triad")
            .unwrap();
        assert_eq!((triad.missing, triad.extra), (0, 1 << 8));
        assert!(triad.score < seventh.score);
    }

    #[test]
    fn fewer_than_three_pitch_classes_or_a_cluster_is_not_a_chord() {
        for notes in [vec![], vec![60], vec![60, 67, 72, 79], (60..72).collect()] {
            assert_eq!(recognize_chords(&pitches(&notes)), [], "{notes:?}");
        }
    }
}
