//! Chord progressions written as Roman numerals.
//!
//! Notation:
//!
//! - Degrees are always counted from the major scale of the tonic, in minor
//!   too: in C minor `bVI` is Ab and `vii°` is built on B.
//! - Case gives the third: `V` is major, `v` is minor. `°`, `ø` and `+` mark
//!   diminished, half-diminished and augmented chords.
//! - `6`, `64`, `65`, `43` and `42` are figured bass inversions. The added sixth
//!   is written `add6`, the six-nine chord `69`.
//! - `V7/V` is an applied chord: the part before `/` is counted from the degree
//!   after it.
//! - `It6`, `Fr43` and `Ger65` are the augmented sixth chords.
//! - `|` separates bars, chords inside a bar have equal length.

use crate::{Pitch, RationalDuration, build_chord};
use ProgressionStyle::{Blues, Classical, Jazz, Modal, Popular};

/// Semitones of the major scale degrees above the tonic.
const DEGREE_SEMITONES: [i8; 7] = [0, 2, 4, 5, 7, 9, 11];
const DEGREE_NUMERALS: [&str; 7] = ["I", "II", "III", "IV", "V", "VI", "VII"];
const SEMITONES_PER_OCTAVE: i8 = 12;

/// A chord relative to a tonic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RomanChord {
    /// Semitones from the tonic up to the chord root, 0..=11.
    pub root_semitones: u8,
    /// Staff steps from the tonic up to the chord root, 0..=6. Tells `#IV` from
    /// `bV` when the chord is spelled.
    pub root_staff_steps: u8,
    /// Key for [`crate::chord_definition`].
    pub chord_key: &'static str,
    /// 0 for root position, 1 for the first inversion and so on.
    pub inversion: u8,
}

impl RomanChord {
    /// Parse one chord symbol, for example `bVII7` or `vii°7/V`.
    pub fn parse(symbol: &str) -> Option<Self> {
        let (chord, target) = match symbol.split_once('/') {
            Some((chord, target)) => (chord, Some(target)),
            None => (symbol, None),
        };
        let (mut semitones, mut staff_steps, chord_key, inversion) = match chord {
            "It6" => (8, 5, "Italian 6th", 0),
            "Fr43" => (8, 5, "French 6th", 0),
            "Ger65" => (8, 5, "German 6th", 0),
            _ => {
                let degree = parse_degree(chord)?;
                let (chord_key, inversion) = parse_quality(degree.is_minor, degree.suffix)?;
                (degree.semitones, degree.staff_steps, chord_key, inversion)
            }
        };
        if let Some(target) = target {
            let target = parse_degree(target).filter(|degree| degree.suffix.is_empty())?;
            semitones += target.semitones;
            staff_steps += target.staff_steps;
        }
        Some(Self {
            root_semitones: semitones.rem_euclid(SEMITONES_PER_OCTAVE) as u8,
            root_staff_steps: staff_steps % DEGREE_NUMERALS.len() as u8,
            chord_key,
            inversion,
        })
    }

    /// Build the chord in close position with its root less than an octave above
    /// `tonic`. The first pitch is the bass.
    pub fn pitches(&self, tonic: Pitch) -> Option<Vec<Pitch>> {
        let root = Pitch::try_new(tonic.midi.checked_add(self.root_semitones)?).ok()?;
        let mut pitches = build_chord(root, self.chord_key)?;
        let inversion = usize::from(self.inversion);
        for pitch in pitches.get_mut(..inversion)? {
            *pitch = Pitch::try_new(pitch.midi + SEMITONES_PER_OCTAVE as u8).ok()?;
        }
        pitches.rotate_left(inversion);
        Some(pitches)
    }
}

struct Degree<'a> {
    semitones: i8,
    staff_steps: u8,
    is_minor: bool,
    suffix: &'a str,
}

/// Read an accidental and a numeral, leave the rest of the symbol in `suffix`.
fn parse_degree(symbol: &str) -> Option<Degree<'_>> {
    let (alteration, symbol) = match symbol.as_bytes().first()? {
        b'b' => (-1, &symbol[1..]),
        b'#' => (1, &symbol[1..]),
        _ => (0, symbol),
    };
    let is_minor = symbol.starts_with(['i', 'v']);
    let letters = if is_minor { ['i', 'v'] } else { ['I', 'V'] };
    let suffix = symbol.trim_start_matches(letters);
    let numeral = symbol[..symbol.len() - suffix.len()].to_ascii_uppercase();
    let degree = DEGREE_NUMERALS.iter().position(|name| *name == numeral)?;
    Some(Degree {
        semitones: DEGREE_SEMITONES[degree] + alteration,
        staff_steps: degree as u8,
        is_minor,
        suffix,
    })
}

/// Turn the part after the numeral into a chord key and an inversion.
fn parse_quality(is_minor: bool, suffix: &str) -> Option<(&'static str, u8)> {
    let (mark, figure) = ["maj", "°", "ø", "+"]
        .into_iter()
        .find_map(|mark| Some((mark, suffix.strip_prefix(mark)?)))
        .unwrap_or(("", suffix));
    let (has_seventh, inversion) = match figure {
        "" => (false, 0),
        "6" => (false, 1),
        "64" => (false, 2),
        "7" => (true, 0),
        "65" => (true, 1),
        "43" => (true, 2),
        "42" => (true, 3),
        _ => return Some((extended_chord_key(is_minor, suffix)?, 0)),
    };
    let chord_key = match (is_minor, mark, has_seventh) {
        (false, "", false) => "Major Triad",
        (false, "", true) => "Dominant 7th",
        (false, "maj", true) => "Major 7th",
        (false, "+", false) => "Augmented Triad",
        (false, "+", true) => "Augmented 7th",
        (true, "", false) => "Minor Triad",
        (true, "", true) => "Minor 7th",
        (true, "maj", true) => "Minor-Major 7th",
        (true, "°", false) => "Diminished Triad",
        (true, "°", true) => "Diminished 7th",
        (true, "ø", true) => "Half-Diminished 7th",
        _ => return None,
    };
    Some((chord_key, inversion))
}

fn extended_chord_key(is_minor: bool, suffix: &str) -> Option<&'static str> {
    Some(match (is_minor, suffix) {
        (false, "sus2") => "Sus2",
        (false, "sus4") => "Sus4",
        (false, "add6") => "Major 6th",
        (false, "69") => "Major 6/9",
        (false, "maj9") => "Major 9th",
        (false, "maj7#11") => "Major 7th #11",
        (false, "+maj7") => "Augmented Major 7th",
        (false, "9") => "Dominant 9th",
        (false, "11") => "Dominant 11th",
        (false, "13") => "Dominant 13th",
        (false, "7sus4") => "Dominant 7th Sus4",
        (false, "9sus4") => "Dominant 9th Sus4",
        (false, "7b5") => "Dominant 7th b5",
        (false, "7b9") => "Dominant 7th b9",
        (false, "7#9") => "Dominant 7th #9",
        (false, "7#11") => "Dominant 7th #11",
        (false, "7b13") => "Dominant 7th b13",
        (false, "7#5b9") => "Dominant 7th #5b9",
        (false, "7#5#9") => "Dominant 7th #5#9",
        (true, "add6") => "Minor 6th",
        (true, "69") => "Minor 6/9",
        (true, "9") => "Minor 9th",
        (true, "11") => "Minor 11th",
        _ => return None,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProgressionStyle {
    Classical,
    Modal,
    Popular,
    Blues,
    Jazz,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProgressionDefinition {
    pub key: &'static str,
    pub style: ProgressionStyle,
    /// Key for [`crate::mode_definition`]. Gives the key signature.
    pub mode_key: &'static str,
    /// Chords in the notation described at the top of this module.
    pub numerals: &'static str,
}

/// One chord of a built progression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgressionChord {
    /// Chord symbol as written in the progression.
    pub symbol: String,
    pub chord: RomanChord,
    /// Close position, the bass goes first.
    pub pitches: Vec<Pitch>,
    /// Length as a part of a bar.
    pub bars: RationalDuration,
}

/// Build a progression from [`PROGRESSION_DEFINITIONS`] on a tonic.
pub fn build_progression(tonic: Pitch, progression_key: &str) -> Option<Vec<ProgressionChord>> {
    build_roman_progression(tonic, progression_definition(progression_key)?.numerals)
}

/// Build any progression written as Roman numerals.
///
/// Returns `None` for an unknown symbol, an empty bar or a pitch outside MIDI.
pub fn build_roman_progression(tonic: Pitch, numerals: &str) -> Option<Vec<ProgressionChord>> {
    let mut chords = Vec::new();
    for bar in numerals.split('|') {
        let symbols: Vec<_> = bar.split_whitespace().collect();
        let bars = RationalDuration::new(1, u32::try_from(symbols.len()).ok()?)?;
        for symbol in symbols {
            let chord = RomanChord::parse(symbol)?;
            chords.push(ProgressionChord {
                symbol: symbol.to_owned(),
                chord,
                pitches: chord.pitches(tonic)?,
                bars,
            });
        }
    }
    Some(chords)
}

pub fn progression_definition(progression_key: &str) -> Option<ProgressionDefinition> {
    PROGRESSION_DEFINITIONS
        .iter()
        .copied()
        .find(|definition| definition.key == progression_key)
}

const fn progression(
    key: &'static str,
    style: ProgressionStyle,
    mode_key: &'static str,
    numerals: &'static str,
) -> ProgressionDefinition {
    ProgressionDefinition {
        key,
        style,
        mode_key,
        numerals,
    }
}

/// Named progressions. Sources: `docs/chord-progressions.md` in the root repo.
pub const PROGRESSION_DEFINITIONS: [ProgressionDefinition; 129] = [
    // Cadences.
    progression("Authentic Cadence", Classical, "Ionian (Major)", "V7 | I"),
    progression(
        "Authentic Cadence (Minor)",
        Classical,
        "Aeolian (Minor)",
        "V7 | i",
    ),
    progression(
        "Inverted Authentic Cadence",
        Classical,
        "Ionian (Major)",
        "V65 | I",
    ),
    progression(
        "Leading-Tone Cadence",
        Classical,
        "Ionian (Major)",
        "vii°6 | I",
    ),
    progression("Evaded Cadence", Classical, "Ionian (Major)", "V42 | I6"),
    progression(
        "Cadential Six-Four",
        Classical,
        "Ionian (Major)",
        "ii6 | I64 V7 | I",
    ),
    progression("Half Cadence", Classical, "Ionian (Major)", "I | ii6 | V"),
    progression(
        "Phrygian Half Cadence",
        Classical,
        "Aeolian (Minor)",
        "iv6 | V",
    ),
    progression("Plagal Cadence", Classical, "Ionian (Major)", "IV | I"),
    progression(
        "Minor Plagal Cadence",
        Classical,
        "Ionian (Major)",
        "iv | I",
    ),
    progression("Deceptive Cadence", Classical, "Ionian (Major)", "V7 | vi"),
    progression(
        "Deceptive Cadence (Minor)",
        Classical,
        "Aeolian (Minor)",
        "V7 | bVI",
    ),
    progression(
        "Chromatic Deceptive Cadence",
        Classical,
        "Ionian (Major)",
        "V7 | bVI",
    ),
    progression("Picardy Third", Classical, "Aeolian (Minor)", "iv | V7 | I"),
    progression(
        "Neapolitan Cadence",
        Classical,
        "Aeolian (Minor)",
        "bII6 | i64 V7 | i",
    ),
    progression(
        "Italian Sixth Cadence",
        Classical,
        "Aeolian (Minor)",
        "It6 | V | i",
    ),
    progression(
        "French Sixth Cadence",
        Classical,
        "Aeolian (Minor)",
        "Fr43 | V | i",
    ),
    progression(
        "German Sixth Cadence",
        Classical,
        "Aeolian (Minor)",
        "Ger65 | i64 V | i",
    ),
    // Functional progressions and applied chords.
    progression(
        "Tonic-Dominant-Tonic",
        Classical,
        "Ionian (Major)",
        "I | V | I",
    ),
    progression("I-IV-V-I", Classical, "Ionian (Major)", "I | IV | V | I"),
    progression("I-ii-V-I", Classical, "Ionian (Major)", "I | ii6 | V7 | I"),
    progression("i-iv-V-i", Classical, "Aeolian (Minor)", "i | iv | V7 | i"),
    progression(
        "i-ii°-V-i",
        Classical,
        "Aeolian (Minor)",
        "i | ii°6 | V7 | i",
    ),
    progression(
        "Applied Dominant",
        Classical,
        "Ionian (Major)",
        "I | V7/V | V7 | I",
    ),
    progression(
        "Applied Leading-Tone Chord",
        Classical,
        "Ionian (Major)",
        "I | vii°7/V | V7 | I",
    ),
    progression(
        "Common-Tone Diminished",
        Classical,
        "Ionian (Major)",
        "I | #ii°7 | I",
    ),
    progression(
        "Rule of the Octave (Ascending)",
        Classical,
        "Ionian (Major)",
        "I | V43 | I6 | ii65 | V | IV6 | V65 | I",
    ),
    progression(
        "Rule of the Octave (Descending)",
        Classical,
        "Ionian (Major)",
        "I | V6 | V43/V | V | V42 | I6 | V43 | I",
    ),
    // Sequences.
    progression(
        "Descending Fifths",
        Classical,
        "Ionian (Major)",
        "I | IV | vii° | iii | vi | ii | V | I",
    ),
    progression(
        "Descending Fifths (Minor)",
        Classical,
        "Aeolian (Minor)",
        "i | iv | bVII | bIII | bVI | ii° | V | i",
    ),
    progression(
        "Applied Dominant Chain",
        Classical,
        "Ionian (Major)",
        "I | V7/vi | V7/ii | V7/V | V7 | I",
    ),
    progression(
        "Ascending Fifths",
        Classical,
        "Ionian (Major)",
        "I | V | ii | vi | iii",
    ),
    progression(
        "Ascending 5-6",
        Classical,
        "Ionian (Major)",
        "I vi6 | ii vii°6 | iii I6 | IV ii6 | V",
    ),
    progression(
        "Chromatic Ascending 5-6",
        Classical,
        "Ionian (Major)",
        "I V65/ii | ii V65/iii | iii V65/IV | IV V65/V | V",
    ),
    progression(
        "Descending 5-6",
        Classical,
        "Ionian (Major)",
        "I V6 | vi iii6 | IV I6 | ii V | I",
    ),
    progression(
        "Chromatic Descending 5-6",
        Classical,
        "Ionian (Major)",
        "I | V6 | bVII | IV6",
    ),
    progression(
        "Pachelbel's Canon",
        Classical,
        "Ionian (Major)",
        "I | V | vi | iii | IV | I | IV | V",
    ),
    progression(
        "Rosalia",
        Classical,
        "Ionian (Major)",
        "I IV | ii V | iii vi",
    ),
    // Galant schemata.
    progression(
        "Galant Romanesca",
        Classical,
        "Ionian (Major)",
        "I V6 | vi I6",
    ),
    progression("Prinner", Classical, "Ionian (Major)", "IV I6 | vii°6 I"),
    progression("Monte", Classical, "Ionian (Major)", "V65/IV IV | V65/V V"),
    progression("Fonte", Classical, "Ionian (Major)", "V65/ii ii | V65 I"),
    progression("Do-Re-Mi", Classical, "Ionian (Major)", "I | V6 | I"),
    progression("Meyer", Classical, "Ionian (Major)", "I V43 | V65 I"),
    progression("Fenaroli", Classical, "Ionian (Major)", "V6 I | V43 I6"),
    progression(
        "Indugio",
        Classical,
        "Ionian (Major)",
        "ii65 | ii65 vii°7/V | V",
    ),
    // Ground basses.
    progression(
        "Passamezzo Antico",
        Classical,
        "Aeolian (Minor)",
        "i | bVII | i | V | bIII | bVII | i V | i",
    ),
    progression(
        "Passamezzo Moderno",
        Classical,
        "Ionian (Major)",
        "I | IV | I | V | I | IV | I V | I",
    ),
    progression(
        "Romanesca",
        Classical,
        "Aeolian (Minor)",
        "bIII | bVII | i | V | bIII | bVII | i V | i",
    ),
    progression(
        "Folia",
        Classical,
        "Aeolian (Minor)",
        "i | V7 | i | bVII | bIII | bVII | i | V7 | i | V7 | i | bVII | bIII | bVII | i V7 | i",
    ),
    progression(
        "Lament Bass",
        Classical,
        "Aeolian (Minor)",
        "i | v6 | iv6 | V",
    ),
    progression(
        "Chromatic Lament Bass",
        Classical,
        "Aeolian (Minor)",
        "i V6 | v6 IV6 | iv6 V",
    ),
    progression(
        "Andalusian Cadence",
        Classical,
        "Aeolian (Minor)",
        "i | bVII | bVI | V",
    ),
    // Chromatic harmony of the 19th century.
    progression(
        "Omnibus",
        Classical,
        "Ionian (Major)",
        "V7 | bVII42 | ii64 | bVII7 | V65",
    ),
    progression(
        "Hexatonic Cycle",
        Classical,
        "Ionian (Major)",
        "I i | bVI bvi | III iii | I",
    ),
    progression(
        "Octatonic Cycle",
        Classical,
        "Ionian (Major)",
        "I i | bIII biii | #IV #iv | VI vi | I",
    ),
    progression(
        "Chromatic Mediants",
        Classical,
        "Ionian (Major)",
        "I | III | I | bIII | I | VI | I | bVI | I",
    ),
    progression(
        "Tristan Resolution",
        Classical,
        "Aeolian (Minor)",
        "bviø7 | V7",
    ),
    // Modal progressions.
    progression("Dorian Vamp", Modal, "Dorian", "i7 | IV7"),
    progression(
        "So What",
        Modal,
        "Dorian",
        "i7 | i7 | i7 | i7 | i7 | i7 | i7 | i7 | i7 | i7 | i7 | i7 | i7 | i7 | i7 | i7 | bii7 | bii7 | bii7 | bii7 | bii7 | bii7 | bii7 | bii7 | i7 | i7 | i7 | i7 | i7 | i7 | i7 | i7",
    ),
    progression("Phrygian Vamp", Modal, "Phrygian", "i | bII"),
    progression("Phrygian Descent", Modal, "Phrygian", "iv | bIII | bII | I"),
    progression("Lydian Vamp", Modal, "Lydian", "I | II"),
    progression("Mixolydian Vamp", Modal, "Mixolydian", "I | bVII"),
    progression("Mixolydian Loop", Modal, "Mixolydian", "I | IV | bVII | IV"),
    progression(
        "Aeolian Loop",
        Modal,
        "Aeolian (Minor)",
        "i | bVII | bVI | bVII",
    ),
    // Popular music.
    progression(
        "50s Progression",
        Popular,
        "Ionian (Major)",
        "I | vi | IV | V",
    ),
    progression("I-vi-ii-V", Popular, "Ionian (Major)", "I | vi | ii | V"),
    progression("I-V-vi-IV", Popular, "Ionian (Major)", "I | V | vi | IV"),
    progression("vi-IV-I-V", Popular, "Ionian (Major)", "vi | IV | I | V"),
    progression("IV-V-I-vi", Popular, "Ionian (Major)", "IV | V | I | vi"),
    progression(
        "I-III-IV-iv",
        Popular,
        "Ionian (Major)",
        "I | III | IV | iv",
    ),
    progression(
        "Royal Road",
        Popular,
        "Ionian (Major)",
        "IVmaj7 | V7 | iii7 | vi",
    ),
    progression(
        "Royal Road (Extended)",
        Popular,
        "Ionian (Major)",
        "IVmaj7 | V7 | iii7 | vi | ii7 | V7 | I",
    ),
    progression(
        "Royal Road (Minor)",
        Popular,
        "Aeolian (Minor)",
        "bVImaj7 | bVII7 | v7 | i",
    ),
    progression("bVI-bVII-I", Popular, "Ionian (Major)", "bVI | bVII | I"),
    progression("bVII-V7-I", Popular, "Ionian (Major)", "bVII | V7 | I"),
    progression(
        "Major Line Cliche",
        Popular,
        "Ionian (Major)",
        "I | I+ | vi6 | I+",
    ),
    progression(
        "Minor Line Cliche",
        Popular,
        "Aeolian (Minor)",
        "i | imaj7 | i7 | iadd6",
    ),
    // Blues.
    progression(
        "12-Bar Blues",
        Blues,
        "Ionian (Major)",
        "I | I | I | I | IV | IV | I | I | V | IV | I | V",
    ),
    progression(
        "Shuffle Blues",
        Blues,
        "Ionian (Major)",
        "I | I | I | I | IV | IV | I | I | V | IV | I | I",
    ),
    progression(
        "Quick-Change Blues",
        Blues,
        "Ionian (Major)",
        "I | IV | I | I | IV | IV | I | I | V | IV | I | I",
    ),
    progression(
        "Dominant 7th Blues",
        Blues,
        "Ionian (Major)",
        "I7 | IV7 | I7 | I7 | IV7 | IV7 | I7 | I7 | V7 | IV7 | I7 | V7",
    ),
    progression(
        "Tritone Substitution Blues",
        Blues,
        "Ionian (Major)",
        "I7 | IV7 | I7 | bV7 | IV7 | IV7 | I7 | I7 | V7 | IV7 | I7 | I7",
    ),
    progression(
        "Minor Blues",
        Blues,
        "Aeolian (Minor)",
        "i7 | i7 | i7 | i7 | iv7 | iv7 | i7 | i7 | bVI7 | V7 | i7 | i7",
    ),
    progression(
        "Jazz Blues",
        Blues,
        "Ionian (Major)",
        "I7 | IV7 | I7 | v7 I7 | IV7 | IV7 | I7 | iii7 VI7 | ii7 | V7 | I7 | ii7 V7",
    ),
    progression(
        "Bebop Blues",
        Blues,
        "Ionian (Major)",
        "I7 | IV7 | I7 | v7 I7 | IV7 | #iv°7 | I7 | VI7b9 | ii7 | V7 | I7 VI7b9 | ii7 V7",
    ),
    progression(
        "Bird Blues",
        Blues,
        "Ionian (Major)",
        "Imaj7 | viiø7 III7 | vi7 II7 | v7 I7 | IV7 | iv7 bVII7 | iii7 VI7 | biii7 bVI7 | ii7 | V7 | Imaj7 VI7 | ii7 V7",
    ),
    progression(
        "8-Bar Blues",
        Blues,
        "Ionian (Major)",
        "I | V7 | IV7 | IV7 | I | V7 IV7 | I | V7",
    ),
    progression(
        "Worried Life Blues",
        Blues,
        "Ionian (Major)",
        "I | I | IV | IV | I | V | I IV | I V",
    ),
    progression(
        "Key to the Highway",
        Blues,
        "Ionian (Major)",
        "I7 | V7 | IV7 | IV7 | I7 | V7 | I7 | V7",
    ),
    progression(
        "Ain't Nobody's Business",
        Blues,
        "Ionian (Major)",
        "I | III | IV | iv | I | vi | ii | V7",
    ),
    progression(
        "16-Bar Blues",
        Blues,
        "Ionian (Major)",
        "I | I | I | I | I | I | I | I | IV | IV | I | I | V | IV | I | I",
    ),
    progression("V-IV-I Turnaround", Blues, "Ionian (Major)", "V | IV | I"),
    progression(
        "Stomp Progression",
        Blues,
        "Ionian (Major)",
        "IV7 | #iv°7 | I43 | I7 | IV7 | #iv°7 | I43 | I7 | IV7 | #iv°7 | I43 | V7/ii | V7/V | V7 | I7",
    ),
    // Jazz cadences.
    progression("ii-V-I", Jazz, "Ionian (Major)", "ii7 | V7 | Imaj7"),
    progression(
        "ii-V-I (Extended)",
        Jazz,
        "Ionian (Major)",
        "ii9 | V13 | Imaj9",
    ),
    progression("ii-V-i (Minor)", Jazz, "Aeolian (Minor)", "iiø7 | V7 | i"),
    progression(
        "ii-V-i (Altered)",
        Jazz,
        "Aeolian (Minor)",
        "iiø7 | V7#5#9 | i69",
    ),
    progression(
        "ii-V-I (Tritone Substitution)",
        Jazz,
        "Ionian (Major)",
        "ii7 | bII7 | Imaj7",
    ),
    progression(
        "ii-V-i (Tritone Substitution)",
        Jazz,
        "Aeolian (Minor)",
        "ii7 | bII7 | i",
    ),
    progression("ii-bIII+-I", Jazz, "Ionian (Major)", "ii | bIII+ | I"),
    progression(
        "Backdoor Progression",
        Jazz,
        "Ionian (Major)",
        "iv7 | bVII7 | Imaj7",
    ),
    progression(
        "Backdoor Progression (IV)",
        Jazz,
        "Ionian (Major)",
        "IV | iv7 | bVII7 | I",
    ),
    progression(
        "Dixieland Diminished",
        Jazz,
        "Ionian (Major)",
        "IV | #iv°7 | V7 | I",
    ),
    // Jazz turnarounds.
    progression("Turnaround", Jazz, "Ionian (Major)", "I vi7 | ii7 V7"),
    progression("Turnaround (VI7)", Jazz, "Ionian (Major)", "I VI7 | ii7 V7"),
    progression("Turnaround (II7)", Jazz, "Ionian (Major)", "I VI7 | II7 V7"),
    progression(
        "Turnaround (iii)",
        Jazz,
        "Ionian (Major)",
        "iii7 VI7 | ii7 V7",
    ),
    progression(
        "Turnaround (#i°7)",
        Jazz,
        "Ionian (Major)",
        "I #i°7 | ii7 V7",
    ),
    progression(
        "Turnaround (biii°7)",
        Jazz,
        "Ionian (Major)",
        "I biii°7 | ii7 V7",
    ),
    progression(
        "Turnaround (bVI7)",
        Jazz,
        "Ionian (Major)",
        "I vi7 | bVI7#11 V7",
    ),
    progression(
        "Turnaround (Minor)",
        Jazz,
        "Aeolian (Minor)",
        "i viø7 | iiø7 V7",
    ),
    progression(
        "Turnaround (Tritone Substitution)",
        Jazz,
        "Ionian (Major)",
        "I bIII7 | II7 bII7",
    ),
    progression(
        "Ragtime Progression",
        Jazz,
        "Ionian (Major)",
        "III7 VI7 | II7 V7",
    ),
    progression(
        "Chromatic Dominants",
        Jazz,
        "Ionian (Major)",
        "III7 bIII7 | II7 bII7",
    ),
    progression(
        "Chromatic Descent to I",
        Jazz,
        "Ionian (Major)",
        "iii7 bIII7 | ii7 bII7 | Imaj7",
    ),
    progression(
        "Tadd Dameron Turnaround",
        Jazz,
        "Ionian (Major)",
        "Imaj7 bIII7 | bVImaj7 bII7",
    ),
    progression(
        "Walk-Up with #iv°7",
        Jazz,
        "Ionian (Major)",
        "I | I6 | IV #iv°7 | I64 VI7 | ii7 V7",
    ),
    // Jazz cycles, bridges and complete forms.
    progression(
        "Circle of Fifths (7ths)",
        Jazz,
        "Ionian (Major)",
        "Imaj7 | IVmaj7 | viiø7 | iii7 | vi7 | ii7 | V7 | Imaj7",
    ),
    progression(
        "Autumn Leaves",
        Jazz,
        "Aeolian (Minor)",
        "iv7 | bVII7 | bIIImaj7 | bVImaj7 | iiø7 | V7 | i",
    ),
    progression(
        "Rhythm Changes (A)",
        Jazz,
        "Ionian (Major)",
        "I vi | ii V | I vi | ii V | I I7 | IV iv | I V | I",
    ),
    progression(
        "Rhythm Changes (Bridge)",
        Jazz,
        "Ionian (Major)",
        "III7 | III7 | VI7 | VI7 | II7 | II7 | V7 | V7",
    ),
    progression(
        "Rhythm Changes",
        Jazz,
        "Ionian (Major)",
        "I vi | ii V | I vi | ii V | I I7 | IV iv | I V | I | I vi | ii V | I vi | ii V | I I7 | IV iv | I V | I | III7 | III7 | VI7 | VI7 | II7 | II7 | V7 | V7 | I vi | ii V | I vi | ii V | I I7 | IV iv | I V | I",
    ),
    progression(
        "Montgomery-Ward Bridge",
        Jazz,
        "Ionian (Major)",
        "v7 | I7 | IV | IV | vi7 | II7 | ii7 | V7",
    ),
    progression(
        "Coltrane Changes",
        Jazz,
        "Ionian (Major)",
        "Imaj7 bIII7 | bVImaj7 VII7 | IIImaj7 V7 | Imaj7",
    ),
    progression(
        "Coltrane Changes (ii-V-I)",
        Jazz,
        "Ionian (Major)",
        "ii7 bIII7 | bVImaj7 VII7 | IIImaj7 V7 | Imaj7",
    ),
    progression(
        "Giant Steps",
        Jazz,
        "Ionian (Major)",
        "Imaj7 bIII7 | bVImaj7 VII7 | IIImaj7 | bvii7 bIII7 | bVImaj7 VII7 | IIImaj7 V7 | Imaj7 | #iv7 VII7 | IIImaj7 | bvii7 bIII7 | bVImaj7 | ii7 V7 | Imaj7 | #iv7 VII7 | IIImaj7 | ii7 V7",
    ),
    progression(
        "Lady Bird",
        Jazz,
        "Ionian (Major)",
        "Imaj7 | Imaj7 | ii7/bIII | V7/bIII | Imaj7 | Imaj7 | ii7/bVI | V7/bVI | bVImaj7 | bVImaj7 | ii7/V | V7/V | ii7 | V7 | Imaj7 bIII7 | bVImaj7 bII7",
    ),
];
