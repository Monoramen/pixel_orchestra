//! # Music Theory
//!
//! Pure mathematical music theory without IO operations.
//! Contains the implemented canonical domain rules for MIDI pitches,
//! sharp-biased pitch names, simple intervals, interval/chord/mode definition
//! keys, scale pitch generation, chord progressions, key signatures, time
//! signatures, notes, and rational rhythm arithmetic.
//!
//! ## Consumer Contract
//!
//! `music-theory` is the canonical low-level domain crate for display-neutral
//! musical rules. New shared rules for MIDI/pitch classes, intervals, chord
//! qualities, scales, modes, durations, key signatures, and input validation
//! belong here first.
//!
//! Consumer responsibilities:
//!
//! - `music-core`: owns `Melody`, `Chord`, `Score`, tracks, and sequence-level
//!   analysis. It uses `Pitch`, `Note`, `Duration`, `TimeSignature`, and `Key`,
//!   and must not duplicate chord/scale interval definitions.
//! - `midi-core`: maps MIDI events into music structures, uses shared
//!   duration/tick semantics, and maps MIDI key signature metadata into
//!   `music-theory` types instead of ad hoc numbers.
//! - `pitch-detection`: uses `Pitch::from_frequency()` and `Pitch::frequency()`
//!   as the only frequency/MIDI round-trip mechanism.
//! - `training-engine`: generates expected answers through this crate and must
//!   not duplicate interval, chord, scale, or rhythm definitions.
//! - `solfexia-core/src/api` / FRB: exposes stable facade DTOs/functions with
//!   MIDI pitches and display-neutral identifiers; it should not leak unstable
//!   internal details unless intentionally versioned.
//! - `solfexia_notescore`: owns rendering semantics: staff position,
//!   clef-specific layout, visual accidentals, localized labels, and UI state.
//!   Temporary Dart theory adapters are allowed only as renderer/fallback code
//!   and should be covered by parity tests against Rust semantics.
//! - `solfexia_ui/lib/core/models/task`: stores task parameters such as
//!   `rootPitch`, `intervalKey`, `chordKey`, and `modeName`; target pitches and
//!   answers should come from a shared service/API backed by this crate.

mod chord;
mod progression;

pub use chord::{ChordMatch, detect_chord_quality, recognize_chords};
pub use progression::{
    PROGRESSION_DEFINITIONS, ProgressionChord, ProgressionDefinition, ProgressionStyle, RomanChord,
    build_progression, build_roman_progression, progression_definition,
};

use serde::{Deserialize, Serialize};

/// Errors returned by checked music theory constructors.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MusicTheoryError {
    InvalidMidiPitch { midi: u8 },
    InvalidTimeSignature { numerator: u8, denominator: u8 },
    InvalidVelocity { velocity: f32 },
}

impl std::fmt::Display for MusicTheoryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MusicTheoryError::InvalidMidiPitch { midi } => {
                write!(f, "MIDI pitch must be in 0..=127, got {midi}")
            }
            MusicTheoryError::InvalidTimeSignature {
                numerator,
                denominator,
            } => write!(
                f,
                "time signature must have non-zero numerator and power-of-two denominator, got {numerator}/{denominator}"
            ),
            MusicTheoryError::InvalidVelocity { velocity } => {
                write!(
                    f,
                    "velocity must be finite and in 0.0..=1.0, got {velocity}"
                )
            }
        }
    }
}

impl std::error::Error for MusicTheoryError {}

/// Represents a musical pitch height.
///
/// Naming methods on `Pitch` use sharp-only spelling because this type stores
/// only MIDI height, not enharmonic note spelling. Use key/signature-aware
/// rendering code for visual accidentals and localized labels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pitch {
    /// MIDI note number (0-127, where 60 = Middle C)
    pub midi: u8,
}

impl Pitch {
    /// Create a new pitch from MIDI number
    pub fn new(midi: u8) -> Self {
        Self { midi }
    }

    /// Create a pitch after validating the MIDI note range.
    pub fn try_new(midi: u8) -> Result<Self, MusicTheoryError> {
        if midi <= 127 {
            Ok(Self::new(midi))
        } else {
            Err(MusicTheoryError::InvalidMidiPitch { midi })
        }
    }

    /// Get frequency in Hz (A4 = 440 Hz)
    pub fn frequency(&self) -> f32 {
        let semitones_from_a4 = self.midi as i32 - 69;
        440.0 * 2.0_f32.powf(semitones_from_a4 as f32 / 12.0)
    }

    /// Get sharp-spelled note name with octave (e.g., "C4", "F#5").
    pub fn name(&self) -> String {
        self.name_sharp_with_octave()
    }

    /// Get sharp-spelled note name with octave (e.g., "C4", "F#5").
    pub fn name_sharp_with_octave(&self) -> String {
        let note = self.class_name();
        let octave = (self.midi / 12) as i32 - 1;
        format!("{}{}", note, octave)
    }

    /// Get pitch-class name without octave using sharp-biased spelling.
    pub fn class_name(&self) -> &'static str {
        const NOTES: [&str; 12] = [
            "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
        ];
        NOTES[(self.midi % 12) as usize]
    }

    /// Get note index within octave (0-11)
    pub fn note_index(&self) -> u8 {
        self.midi % 12
    }

    /// Get octave number
    pub fn octave(&self) -> i32 {
        (self.midi / 12) as i32 - 1
    }

    /// Create pitch from frequency in Hz (A4 = 440 Hz)
    pub fn from_frequency(freq: f32) -> Option<Self> {
        if !freq.is_finite() || freq <= 0.0 {
            return None;
        }
        let semitones_from_a4 = 12.0 * (freq / 440.0).log2();
        let midi = (69.0 + semitones_from_a4).round() as i32;
        if (0..=127).contains(&midi) {
            Some(Self { midi: midi as u8 })
        } else {
            None
        }
    }
}

/// Musical intervals
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Interval {
    Unison,
    MinorSecond,
    MajorSecond,
    MinorThird,
    MajorThird,
    PerfectFourth,
    Tritone,
    PerfectFifth,
    MinorSixth,
    MajorSixth,
    MinorSeventh,
    MajorSeventh,
    Octave,
}

impl Interval {
    /// Get semitones for this interval
    pub fn semitones(&self) -> u8 {
        match self {
            Interval::Unison => 0,
            Interval::MinorSecond => 1,
            Interval::MajorSecond => 2,
            Interval::MinorThird => 3,
            Interval::MajorThird => 4,
            Interval::PerfectFourth => 5,
            Interval::Tritone => 6,
            Interval::PerfectFifth => 7,
            Interval::MinorSixth => 8,
            Interval::MajorSixth => 9,
            Interval::MinorSeventh => 10,
            Interval::MajorSeventh => 11,
            Interval::Octave => 12,
        }
    }

    /// Get conventional short label for this simple interval.
    pub fn label(&self) -> &'static str {
        match self {
            Interval::Unison => "P1",
            Interval::MinorSecond => "m2",
            Interval::MajorSecond => "M2",
            Interval::MinorThird => "m3",
            Interval::MajorThird => "M3",
            Interval::PerfectFourth => "P4",
            Interval::Tritone => "TT",
            Interval::PerfectFifth => "P5",
            Interval::MinorSixth => "m6",
            Interval::MajorSixth => "M6",
            Interval::MinorSeventh => "m7",
            Interval::MajorSeventh => "M7",
            Interval::Octave => "P8",
        }
    }

    /// Create a simple interval from semitones.
    ///
    /// Accepts only intervals in one octave (`0..=12`). Larger pitch-class
    /// distances are not normalized.
    pub fn from_semitones(semitones: u8) -> Option<Self> {
        match semitones {
            0 => Some(Interval::Unison),
            1 => Some(Interval::MinorSecond),
            2 => Some(Interval::MajorSecond),
            3 => Some(Interval::MinorThird),
            4 => Some(Interval::MajorThird),
            5 => Some(Interval::PerfectFourth),
            6 => Some(Interval::Tritone),
            7 => Some(Interval::PerfectFifth),
            8 => Some(Interval::MinorSixth),
            9 => Some(Interval::MajorSixth),
            10 => Some(Interval::MinorSeventh),
            11 => Some(Interval::MajorSeventh),
            12 => Some(Interval::Octave),
            _ => None,
        }
    }
}

/// Major/minor tonality for compatibility-safe key construction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tonality {
    Major,
    Minor,
}

impl Tonality {
    pub fn is_major(self) -> bool {
        matches!(self, Tonality::Major)
    }

    pub fn label(self) -> &'static str {
        match self {
            Tonality::Major => "Major",
            Tonality::Minor => "Minor",
        }
    }
}

impl From<bool> for Tonality {
    fn from(is_major: bool) -> Self {
        if is_major {
            Tonality::Major
        } else {
            Tonality::Minor
        }
    }
}

/// Musical key.
///
/// Compatibility note: `Key` still stores `is_major: bool`. Prefer
/// `Key::with_tonality()` and `Key::tonality()` in new code. A future breaking
/// change can replace the boolean field with `Tonality` once public consumers
/// are migrated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Key {
    /// Root pitch. Only pitch class is used for key naming/signatures.
    pub root: Pitch,
    /// Compatibility field: true = major, false = minor.
    pub is_major: bool,
}

impl Key {
    /// Create a new key
    pub fn new(root: Pitch, is_major: bool) -> Self {
        Self { root, is_major }
    }

    /// Create a new key with explicit tonality.
    pub fn with_tonality(root: Pitch, tonality: Tonality) -> Self {
        Self::new(root, tonality.is_major())
    }

    /// Get explicit major/minor tonality.
    pub fn tonality(&self) -> Tonality {
        self.is_major.into()
    }

    /// Choose the shortest conventional signature when spelling is unknown.
    /// MIDI imports must use their preserved original signature instead.
    pub fn signature(&self) -> i8 {
        let parent = if self.is_major {
            self.root.note_index()
        } else {
            (self.root.note_index() + 3) % 12
        };
        parent_major_signature(parent)
    }

    /// Get key name (e.g., "C Major", "A Minor")
    pub fn name(&self) -> String {
        format!("{} {}", self.root.class_name(), self.tonality().label())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IntervalDefinition {
    pub key: &'static str,
    pub semitones: u8,
    pub staff_steps: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChordDefinition {
    pub key: &'static str,
    pub interval_keys: &'static [&'static str],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModeDefinition {
    pub key: &'static str,
    pub intervals: &'static [u8; 7],
    pub parent_major_offset: u8,
}

pub const INTERVAL_DEFINITIONS: [IntervalDefinition; 24] = [
    IntervalDefinition {
        key: "p1",
        semitones: 0,
        staff_steps: 0,
    },
    IntervalDefinition {
        key: "m2",
        semitones: 1,
        staff_steps: 1,
    },
    IntervalDefinition {
        key: "M2",
        semitones: 2,
        staff_steps: 1,
    },
    IntervalDefinition {
        key: "m3",
        semitones: 3,
        staff_steps: 2,
    },
    IntervalDefinition {
        key: "M3",
        semitones: 4,
        staff_steps: 2,
    },
    IntervalDefinition {
        key: "p4",
        semitones: 5,
        staff_steps: 3,
    },
    IntervalDefinition {
        key: "aug4",
        semitones: 6,
        staff_steps: 3,
    },
    IntervalDefinition {
        key: "dim5",
        semitones: 6,
        staff_steps: 4,
    },
    IntervalDefinition {
        key: "p5",
        semitones: 7,
        staff_steps: 4,
    },
    IntervalDefinition {
        key: "aug5",
        semitones: 8,
        staff_steps: 4,
    },
    IntervalDefinition {
        key: "m6",
        semitones: 8,
        staff_steps: 5,
    },
    IntervalDefinition {
        key: "M6",
        semitones: 9,
        staff_steps: 5,
    },
    IntervalDefinition {
        key: "dim7",
        semitones: 9,
        staff_steps: 6,
    },
    IntervalDefinition {
        key: "aug6",
        semitones: 10,
        staff_steps: 5,
    },
    IntervalDefinition {
        key: "m7",
        semitones: 10,
        staff_steps: 6,
    },
    IntervalDefinition {
        key: "M7",
        semitones: 11,
        staff_steps: 6,
    },
    IntervalDefinition {
        key: "p8",
        semitones: 12,
        staff_steps: 7,
    },
    IntervalDefinition {
        key: "m9",
        semitones: 13,
        staff_steps: 8,
    },
    IntervalDefinition {
        key: "M9",
        semitones: 14,
        staff_steps: 8,
    },
    IntervalDefinition {
        key: "aug9",
        semitones: 15,
        staff_steps: 8,
    },
    IntervalDefinition {
        key: "p11",
        semitones: 17,
        staff_steps: 10,
    },
    IntervalDefinition {
        key: "aug11",
        semitones: 18,
        staff_steps: 10,
    },
    IntervalDefinition {
        key: "m13",
        semitones: 20,
        staff_steps: 12,
    },
    IntervalDefinition {
        key: "M13",
        semitones: 21,
        staff_steps: 12,
    },
];

pub const CHORD_DEFINITIONS: [ChordDefinition; 34] = [
    ChordDefinition {
        key: "Major Triad",
        interval_keys: &["p1", "M3", "p5"],
    },
    ChordDefinition {
        key: "Minor Triad",
        interval_keys: &["p1", "m3", "p5"],
    },
    ChordDefinition {
        key: "Diminished Triad",
        interval_keys: &["p1", "m3", "dim5"],
    },
    ChordDefinition {
        key: "Augmented Triad",
        interval_keys: &["p1", "M3", "aug5"],
    },
    ChordDefinition {
        key: "Sus2",
        interval_keys: &["p1", "M2", "p5"],
    },
    ChordDefinition {
        key: "Sus4",
        interval_keys: &["p1", "p4", "p5"],
    },
    ChordDefinition {
        key: "Major 6th",
        interval_keys: &["p1", "M3", "p5", "M6"],
    },
    ChordDefinition {
        key: "Minor 6th",
        interval_keys: &["p1", "m3", "p5", "M6"],
    },
    ChordDefinition {
        key: "Major 7th",
        interval_keys: &["p1", "M3", "p5", "M7"],
    },
    ChordDefinition {
        key: "Dominant 7th",
        interval_keys: &["p1", "M3", "p5", "m7"],
    },
    ChordDefinition {
        key: "Minor 7th",
        interval_keys: &["p1", "m3", "p5", "m7"],
    },
    ChordDefinition {
        key: "Half-Diminished 7th",
        interval_keys: &["p1", "m3", "dim5", "m7"],
    },
    ChordDefinition {
        key: "Diminished 7th",
        interval_keys: &["p1", "m3", "dim5", "dim7"],
    },
    ChordDefinition {
        key: "Minor-Major 7th",
        interval_keys: &["p1", "m3", "p5", "M7"],
    },
    ChordDefinition {
        key: "Augmented 7th",
        interval_keys: &["p1", "M3", "aug5", "m7"],
    },
    ChordDefinition {
        key: "Major 9th",
        interval_keys: &["p1", "M3", "p5", "M7", "M9"],
    },
    ChordDefinition {
        key: "Dominant 9th",
        interval_keys: &["p1", "M3", "p5", "m7", "M9"],
    },
    ChordDefinition {
        key: "Minor 9th",
        interval_keys: &["p1", "m3", "p5", "m7", "M9"],
    },
    ChordDefinition {
        key: "Dominant 11th",
        interval_keys: &["p1", "M3", "p5", "m7", "M9", "p11"],
    },
    ChordDefinition {
        key: "Dominant 13th",
        interval_keys: &["p1", "M3", "p5", "m7", "M9", "p11", "M13"],
    },
    ChordDefinition {
        key: "Augmented Major 7th",
        interval_keys: &["p1", "M3", "aug5", "M7"],
    },
    ChordDefinition {
        key: "Major 7th #11",
        interval_keys: &["p1", "M3", "p5", "M7", "aug11"],
    },
    ChordDefinition {
        key: "Major 6/9",
        interval_keys: &["p1", "M3", "p5", "M6", "M9"],
    },
    ChordDefinition {
        key: "Minor 6/9",
        interval_keys: &["p1", "m3", "p5", "M6", "M9"],
    },
    ChordDefinition {
        key: "Minor 11th",
        interval_keys: &["p1", "m3", "p5", "m7", "M9", "p11"],
    },
    ChordDefinition {
        key: "Dominant 7th Sus4",
        interval_keys: &["p1", "p4", "p5", "m7"],
    },
    ChordDefinition {
        key: "Dominant 9th Sus4",
        interval_keys: &["p1", "p4", "p5", "m7", "M9"],
    },
    ChordDefinition {
        key: "Dominant 7th b5",
        interval_keys: &["p1", "M3", "dim5", "m7"],
    },
    ChordDefinition {
        key: "Dominant 7th b9",
        interval_keys: &["p1", "M3", "p5", "m7", "m9"],
    },
    ChordDefinition {
        key: "Dominant 7th #9",
        interval_keys: &["p1", "M3", "p5", "m7", "aug9"],
    },
    ChordDefinition {
        key: "Dominant 7th #11",
        interval_keys: &["p1", "M3", "p5", "m7", "aug11"],
    },
    ChordDefinition {
        key: "Dominant 7th b13",
        interval_keys: &["p1", "M3", "p5", "m7", "m13"],
    },
    ChordDefinition {
        key: "Dominant 7th #5b9",
        interval_keys: &["p1", "M3", "aug5", "m7", "m9"],
    },
    ChordDefinition {
        key: "Dominant 7th #5#9",
        interval_keys: &["p1", "M3", "aug5", "m7", "aug9"],
    },
];

/// Augmented sixth chords, built on the lowered sixth degree.
///
/// They sound like dominant chords on the same root and differ only in
/// spelling, so chord recognition does not look at them.
pub const AUGMENTED_SIXTH_DEFINITIONS: [ChordDefinition; 3] = [
    ChordDefinition {
        key: "Italian 6th",
        interval_keys: &["p1", "M3", "aug6"],
    },
    ChordDefinition {
        key: "French 6th",
        interval_keys: &["p1", "M3", "aug4", "aug6"],
    },
    ChordDefinition {
        key: "German 6th",
        interval_keys: &["p1", "M3", "p5", "aug6"],
    },
];

pub const MODE_DEFINITIONS: [ModeDefinition; 10] = [
    ModeDefinition {
        key: "Ionian (Major)",
        intervals: &[0, 2, 4, 5, 7, 9, 11],
        parent_major_offset: 0,
    },
    ModeDefinition {
        key: "Dorian",
        intervals: &[0, 2, 3, 5, 7, 9, 10],
        parent_major_offset: 2,
    },
    ModeDefinition {
        key: "Phrygian",
        intervals: &[0, 1, 3, 5, 7, 8, 10],
        parent_major_offset: 4,
    },
    ModeDefinition {
        key: "Lydian",
        intervals: &[0, 2, 4, 6, 7, 9, 11],
        parent_major_offset: 5,
    },
    ModeDefinition {
        key: "Mixolydian",
        intervals: &[0, 2, 4, 5, 7, 9, 10],
        parent_major_offset: 7,
    },
    ModeDefinition {
        key: "Aeolian (Minor)",
        intervals: &[0, 2, 3, 5, 7, 8, 10],
        parent_major_offset: 9,
    },
    ModeDefinition {
        key: "Locrian",
        intervals: &[0, 1, 3, 5, 6, 8, 10],
        parent_major_offset: 11,
    },
    ModeDefinition {
        key: "Harmonic Minor",
        intervals: &[0, 2, 3, 5, 7, 8, 11],
        parent_major_offset: 9,
    },
    ModeDefinition {
        key: "Melodic Minor (Ascending)",
        intervals: &[0, 2, 3, 5, 7, 9, 11],
        parent_major_offset: 9,
    },
    ModeDefinition {
        key: "Melodic Minor (Descending)",
        intervals: &[0, 2, 3, 5, 7, 8, 10],
        parent_major_offset: 9,
    },
];

/// Build an interval from a MIDI root using Dart-compatible interval keys.
pub fn build_interval(root: Pitch, interval_key: &str) -> Option<Pitch> {
    let definition = interval_definition(interval_key)?;
    root.midi
        .checked_add(definition.semitones)
        .and_then(|midi| (midi <= 127).then(|| Pitch::new(midi)))
}

/// Build a chord from a MIDI root using Dart-compatible chord keys.
pub fn build_chord(root: Pitch, chord_key: &str) -> Option<Vec<Pitch>> {
    let definition = chord_definition(chord_key)?;
    definition
        .interval_keys
        .iter()
        .map(|interval_key| build_interval(root, interval_key))
        .collect()
}

#[cfg(test)]
mod chord_tests {
    use super::*;

    #[test]
    fn detects_the_most_specific_matching_chord() {
        let root = Pitch::new(60);
        let dominant_seventh = build_chord(root, "Dominant 7th").unwrap();

        assert_eq!(
            detect_chord_quality(root, &dominant_seventh),
            Some("Dominant 7th")
        );
    }

    #[test]
    fn detects_every_defined_chord_from_its_builder_output() {
        let root = Pitch::new(60);
        for definition in CHORD_DEFINITIONS {
            let pitches = build_chord(root, definition.key).unwrap();
            assert_eq!(
                detect_chord_quality(root, &pitches),
                Some(definition.key),
                "{}",
                definition.key
            );
        }
    }
}

/// Build a seven-note scale plus octave using Dart-compatible mode keys.
pub fn scale_pitches(root: Pitch, mode_key: &str) -> Option<Vec<Pitch>> {
    let definition = mode_definition(mode_key)?;
    let mut pitches = Vec::with_capacity(8);
    for semitones in definition.intervals {
        let midi = root.midi.checked_add(*semitones)?;
        pitches.push((midi <= 127).then(|| Pitch::new(midi))?);
    }
    let octave = root.midi.checked_add(12)?;
    pitches.push((octave <= 127).then(|| Pitch::new(octave))?);
    Some(pitches)
}

/// Return the shortest conventional signature for a tonic and mode when its
/// original spelling is unknown. Six accidentals prefer sharps.
pub fn effective_key_signature(tonic: Pitch, mode_key: &str) -> Option<i8> {
    let definition = mode_definition(mode_key)?;
    let parent_major_tonic_pc = (tonic.note_index() + 12 - definition.parent_major_offset) % 12;
    Some(parent_major_signature(parent_major_tonic_pc))
}

pub fn interval_definition(interval_key: &str) -> Option<IntervalDefinition> {
    INTERVAL_DEFINITIONS
        .iter()
        .copied()
        .find(|definition| definition.key == interval_key)
}

pub fn chord_definition(chord_key: &str) -> Option<ChordDefinition> {
    CHORD_DEFINITIONS
        .iter()
        .chain(&AUGMENTED_SIXTH_DEFINITIONS)
        .copied()
        .find(|definition| definition.key == chord_key)
}

pub fn mode_definition(mode_key: &str) -> Option<ModeDefinition> {
    let mode_key = if mode_key == "Melodic Minor" {
        "Melodic Minor (Ascending)"
    } else {
        mode_key
    };

    MODE_DEFINITIONS
        .iter()
        .copied()
        .find(|definition| definition.key == mode_key)
}

fn parent_major_signature(pitch_class: u8) -> i8 {
    match pitch_class {
        0 => 0,
        7 => 1,
        2 => 2,
        9 => 3,
        4 => 4,
        11 => 5,
        6 => 6,
        1 => -5,
        8 => -4,
        3 => -3,
        10 => -2,
        5 => -1,
        _ => 0,
    }
}

/// Time signatures
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimeSignature {
    /// Numerator (beats per measure)
    pub numerator: u8,
    /// Denominator (beat unit)
    pub denominator: u8,
}

impl TimeSignature {
    /// Create a new time signature
    pub fn new(numerator: u8, denominator: u8) -> Self {
        Self {
            numerator,
            denominator,
        }
    }

    /// Create a time signature after validating basic notation invariants.
    pub fn try_new(numerator: u8, denominator: u8) -> Result<Self, MusicTheoryError> {
        if numerator > 0 && denominator.is_power_of_two() {
            Ok(Self::new(numerator, denominator))
        } else {
            Err(MusicTheoryError::InvalidTimeSignature {
                numerator,
                denominator,
            })
        }
    }

    /// Common time (4/4)
    pub fn common() -> Self {
        Self::new(4, 4)
    }

    /// Cut time (2/2)
    pub fn cut() -> Self {
        Self::new(2, 2)
    }

    /// Waltz time (3/4)
    pub fn waltz() -> Self {
        Self::new(3, 4)
    }
}

/// Rational musical duration in whole-note units.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RationalDuration {
    pub numerator: u32,
    pub denominator: u32,
}

impl RationalDuration {
    /// Create a reduced rational duration.
    pub fn new(numerator: u32, denominator: u32) -> Option<Self> {
        if denominator == 0 {
            return None;
        }

        Some(Self::reduced(numerator, denominator))
    }

    fn reduced(numerator: u32, denominator: u32) -> Self {
        let divisor = gcd(u128::from(numerator), u128::from(denominator)) as u32;
        Self {
            numerator: numerator / divisor,
            denominator: denominator / divisor,
        }
    }

    /// Add two durations, returning the reduced sum if it fits in the public fields.
    /// A zero denominator is invalid, including in values created through public fields.
    pub fn checked_add(self, rhs: Self) -> Option<Self> {
        if self.denominator == 0 || rhs.denominator == 0 {
            return None;
        }
        let left_denominator = u128::from(self.denominator);
        let right_denominator = u128::from(rhs.denominator);
        let numerator = u128::from(self.numerator) * right_denominator
            + u128::from(rhs.numerator) * left_denominator;
        let denominator = left_denominator * right_denominator;
        let divisor = gcd(numerator, denominator);
        Some(Self {
            numerator: u32::try_from(numerator / divisor).ok()?,
            denominator: u32::try_from(denominator / divisor).ok()?,
        })
    }

    /// Convert to a display/helper floating-point value.
    pub fn as_f32(self) -> f32 {
        self.numerator as f32 / self.denominator as f32
    }
}

fn gcd(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let remainder = a % b;
        a = b;
        b = remainder;
    }

    a.max(1)
}

/// Rhythm patterns (sequence of durations)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rhythm {
    /// Sequence of durations
    pub pattern: Vec<Duration>,
}

impl Rhythm {
    /// Create a new rhythm pattern
    pub fn new(pattern: Vec<Duration>) -> Self {
        Self { pattern }
    }

    /// Common rhythm patterns
    pub fn quarter_notes(count: usize) -> Self {
        Self::new(vec![Duration::Quarter; count])
    }

    pub fn eighth_notes(count: usize) -> Self {
        Self::new(vec![Duration::Eighth; count])
    }

    /// Get total duration
    pub fn total_duration(&self) -> f32 {
        self.total_duration_rational().as_f32()
    }

    /// Get total duration as an exact rational value in whole-note units.
    pub fn total_duration_rational(&self) -> RationalDuration {
        self.pattern.iter().map(Duration::rational_value).fold(
            RationalDuration::reduced(0, 1),
            |total, duration| {
                total
                    .checked_add(duration)
                    .expect("duration total overflowed u32")
            },
        )
    }
}

/// Note durations (rhythm)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Duration {
    Whole,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
}

impl Duration {
    /// Get exact relative duration in whole-note units.
    pub fn rational_value(&self) -> RationalDuration {
        match self {
            Duration::Whole => RationalDuration::reduced(1, 1),
            Duration::Half => RationalDuration::reduced(1, 2),
            Duration::Quarter => RationalDuration::reduced(1, 4),
            Duration::Eighth => RationalDuration::reduced(1, 8),
            Duration::Sixteenth => RationalDuration::reduced(1, 16),
            Duration::ThirtySecond => RationalDuration::reduced(1, 32),
        }
    }

    /// Get relative duration for display/helper use (whole note = 1.0).
    ///
    /// This is not authoritative for tick conversion. Use `rational_value()`
    /// or `ticks()` for deterministic rhythm arithmetic.
    pub fn relative_value(&self) -> f32 {
        self.rational_value().as_f32()
    }

    /// Get duration in ticks.
    ///
    /// Uses integer MIDI-style PPQ semantics: one quarter note is
    /// `ticks_per_quarter`. Sub-quarter durations round down when PPQ is not
    /// divisible by their denominator.
    pub fn ticks(&self, ticks_per_quarter: u16) -> u32 {
        let duration = self.rational_value();
        (duration.numerator * 4 * ticks_per_quarter as u32) / duration.denominator
    }
}

/// A musical note with pitch and duration
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Note {
    pub pitch: Pitch,
    pub duration: Duration,
    /// Velocity (0.0-1.0)
    pub velocity: f32,
}

impl Note {
    /// Create a new note
    pub fn new(pitch: Pitch, duration: Duration, velocity: f32) -> Self {
        Self {
            pitch,
            duration,
            velocity,
        }
    }

    /// Create a note after validating velocity.
    pub fn try_new(
        pitch: Pitch,
        duration: Duration,
        velocity: f32,
    ) -> Result<Self, MusicTheoryError> {
        if velocity.is_finite() && (0.0..=1.0).contains(&velocity) {
            Ok(Self::new(pitch, duration, velocity))
        } else {
            Err(MusicTheoryError::InvalidVelocity { velocity })
        }
    }

    /// Create a quarter note
    pub fn quarter(pitch: Pitch, velocity: f32) -> Self {
        Self::new(pitch, Duration::Quarter, velocity)
    }
}
