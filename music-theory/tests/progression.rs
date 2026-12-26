use music_theory::*;

const C: Pitch = Pitch { midi: 60 };

fn build(tonic: u8, key: &str) -> Vec<ProgressionChord> {
    build_progression(Pitch::new(tonic), key).unwrap_or_else(|| panic!("{key}"))
}

/// Bass pitch classes relative to the tonic.
fn bass_line(key: &str) -> Vec<u8> {
    build(60, key)
        .iter()
        .map(|chord| (chord.pitches[0].midi - 60) % 12)
        .collect()
}

/// Lead sheet names in sharp spelling, `/` marks a bar line.
fn lead_sheet(tonic: u8, key: &str) -> String {
    let mut result = String::new();
    let mut position = RationalDuration::new(0, 1).unwrap();
    for chord in build(tonic, key) {
        if position.denominator == 1 && position.numerator > 0 {
            result.push_str("/ ");
        }
        position = position.checked_add(chord.bars).unwrap();
        let root = Pitch::new(tonic + chord.chord.root_semitones).class_name();
        let quality = match chord.chord.chord_key {
            "Major Triad" => "",
            "Minor Triad" => "m",
            "Dominant 7th" => "7",
            "Minor 7th" => "m7",
            "Major 7th" => "M7",
            "Half-Diminished 7th" => "m7b5",
            "Diminished 7th" => "o7",
            other => other,
        };
        result.push_str(&format!("{root}{quality} "));
    }
    result.trim_end().to_owned()
}

#[test]
fn every_definition_builds_on_every_tonic_and_fills_whole_bars() {
    for (index, definition) in PROGRESSION_DEFINITIONS.iter().enumerate() {
        let key = definition.key;
        assert!(mode_definition(definition.mode_key).is_some(), "{key}");
        assert!(
            PROGRESSION_DEFINITIONS[..index]
                .iter()
                .all(|other| other.key != key
                    && (other.mode_key, other.numerals)
                        != (definition.mode_key, definition.numerals)),
            "duplicate {key}"
        );
        let reference = build(60, key);
        for tonic in 48..72 {
            let chords = build(tonic, key);
            let bars = chords
                .iter()
                .fold(RationalDuration::new(0, 1).unwrap(), |sum, chord| {
                    sum.checked_add(chord.bars).unwrap()
                });
            let expected = definition.numerals.split('|').count() as u32;
            assert_eq!((bars.numerator, bars.denominator), (expected, 1), "{key}");
            for (chord, original) in chords.iter().zip(&reference) {
                let bass = chord.pitches[0].midi;
                assert!(chord.pitches[1..].iter().all(|pitch| pitch.midi > bass));
                let shifted = original.pitches.iter().map(|p| p.midi - 60 + tonic);
                assert!(chord.pitches.iter().map(|p| p.midi).eq(shifted), "{key}");
            }
        }
    }
}

#[test]
fn diatonic_numerals_use_only_notes_of_their_mode() {
    for (mode, numerals) in [
        ("Ionian (Major)", "Imaj7 ii7 iii7 IVmaj7 V7 vi7 viiø7"),
        (
            "Harmonic Minor",
            "imaj7 iiø7 bIII+maj7 iv7 V7 bVImaj7 vii°7",
        ),
        ("Melodic Minor", "imaj7 ii7 bIII+maj7 IV7 V7 viø7 viiø7"),
        ("Aeolian (Minor)", "i7 iiø7 bIIImaj7 iv7 v7 bVImaj7 bVII7"),
        ("Dorian", "i7 ii7 bIIImaj7 IV7 v7 viø7 bVIImaj7"),
        ("Phrygian", "i7 bIImaj7 bIII7 iv7 vø7 bVImaj7 bvii7"),
        ("Lydian", "Imaj7 II7 iii7 #ivø7 Vmaj7 vi7 vii7"),
        ("Mixolydian", "I7 ii7 iiiø7 IVmaj7 v7 vi7 bVIImaj7"),
    ] {
        let scale: Vec<_> = scale_pitches(C, mode).unwrap()[..7]
            .iter()
            .map(|pitch| pitch.midi)
            .collect();
        let chords = build_roman_progression(C, numerals).unwrap();
        assert_eq!(chords.len(), 7);
        for (degree, chord) in chords.iter().enumerate() {
            assert_eq!(usize::from(chord.chord.root_staff_steps), degree);
            for (third, pitch) in chord.pitches.iter().enumerate() {
                let step = degree + third * 2;
                let expected = scale[step % 7] + 12 * (step / 7) as u8;
                assert_eq!(pitch.midi, expected, "{mode} {}", chord.symbol);
            }
        }
    }
}

#[test]
fn published_charts_are_reproduced() {
    for (tonic, key, chart) in [
        (60, "ii-V-I", "Dm7 / G7 / CM7"),
        (60, "Tadd Dameron Turnaround", "CM7 D#7 / G#M7 C#7"),
        (60, "Coltrane Changes", "CM7 D#7 / G#M7 B7 / EM7 G7 / CM7"),
        (
            59,
            "Giant Steps",
            "BM7 D7 / GM7 A#7 / D#M7 / Am7 D7 / GM7 A#7 / D#M7 F#7 / BM7 / Fm7 A#7 / \
             D#M7 / Am7 D7 / GM7 / C#m7 F#7 / BM7 / Fm7 A#7 / D#M7 / C#m7 F#7",
        ),
        (
            65,
            "Jazz Blues",
            "F7 / A#7 / F7 / Cm7 F7 / A#7 / A#7 / F7 / Am7 D7 / Gm7 / C7 / F7 / Gm7 C7",
        ),
        (60, "Walk-Up with #iv°7", "C / C / F F#o7 / C A7 / Dm7 G7"),
        (
            67,
            "Folia",
            "Gm / D7 / Gm / F / A# / F / Gm / D7 / Gm / D7 / Gm / F / A# / F / Gm D7 / Gm",
        ),
        (69, "Andalusian Cadence", "Am / G / F / E"),
        (69, "Tristan Resolution", "Fm7b5 / E7"),
        (60, "Hexatonic Cycle", "C Cm / G# G#m / E Em / C"),
    ] {
        assert_eq!(lead_sheet(tonic, key), chart, "{key}");
    }
}

#[test]
fn inversions_give_the_published_bass_lines() {
    for (key, bass) in [
        (
            "Rule of the Octave (Ascending)",
            &[0, 2, 4, 5, 7, 9, 11, 0][..],
        ),
        (
            "Rule of the Octave (Descending)",
            &[0, 11, 9, 7, 5, 4, 2, 0],
        ),
        ("Ascending 5-6", &[0, 0, 2, 2, 4, 4, 5, 5, 7]),
        ("Chromatic Ascending 5-6", &[0, 1, 2, 3, 4, 4, 5, 6, 7]),
        ("Galant Romanesca", &[0, 11, 9, 4]),
        ("Prinner", &[5, 4, 2, 0]),
        ("Monte", &[4, 5, 6, 7]),
        ("Fonte", &[1, 2, 11, 0]),
        ("Meyer", &[0, 2, 11, 0]),
        ("Fenaroli", &[11, 0, 2, 4]),
        ("Indugio", &[5, 5, 6, 7]),
        ("Lament Bass", &[0, 10, 8, 7]),
        ("Chromatic Lament Bass", &[0, 11, 10, 9, 8, 7]),
        ("Omnibus", &[7, 8, 9, 10, 11]),
        ("Neapolitan Cadence", &[5, 7, 7, 0]),
        ("German Sixth Cadence", &[8, 7, 7, 0]),
    ] {
        assert_eq!(bass_line(key), bass, "{key}");
    }
    // The inner voices of the omnibus hold the same two notes.
    for chord in build(60, "Omnibus") {
        for held in [2, 5] {
            assert!(chord.pitches.iter().any(|p| p.note_index() == held));
        }
    }
}

#[test]
fn chord_symbols_keep_spelling_and_quality() {
    for (symbol, semitones, staff_steps, chord_key, inversion) in [
        ("#IV", 6, 3, "Major Triad", 0),
        ("bV", 6, 4, "Major Triad", 0),
        ("bI", 11, 0, "Major Triad", 0),
        ("vii°7/V", 6, 3, "Diminished 7th", 0),
        ("ii7/bVI", 10, 6, "Minor 7th", 0),
        ("V42", 7, 4, "Dominant 7th", 3),
        ("IVmaj65", 5, 3, "Major 7th", 1),
        ("Iadd6", 0, 0, "Major 6th", 0),
        ("I6", 0, 0, "Major Triad", 1),
        ("I69", 0, 0, "Major 6/9", 0),
        ("Ger65/V", 3, 2, "German 6th", 0),
    ] {
        let expected = RomanChord {
            root_semitones: semitones,
            root_staff_steps: staff_steps,
            chord_key,
            inversion,
        };
        assert_eq!(RomanChord::parse(symbol), Some(expected), "{symbol}");
    }
    let sixth = |key| build_chord(Pitch::new(68), key).unwrap();
    let midi = |key| sixth(key).iter().map(|p| p.midi).collect::<Vec<_>>();
    assert_eq!(midi("Italian 6th"), [68, 72, 78]);
    assert_eq!(midi("French 6th"), [68, 72, 74, 78]);
    assert_eq!(midi("German 6th"), [68, 72, 75, 78]);
}

#[test]
fn invalid_symbols_and_out_of_range_chords_are_rejected() {
    for symbol in [
        "", "b", "H", "IIII", "Iv", "bbVI", "V8", "I°", "i+", "Imaj", "iø", "V/", "/V", "V/V7",
        "V/V/V", "ф",
    ] {
        assert_eq!(RomanChord::parse(symbol), None, "{symbol}");
    }
    for numerals in ["", "I |", "I || V", "I | x"] {
        assert_eq!(build_roman_progression(C, numerals), None, "{numerals}");
    }
    assert!(build_roman_progression(Pitch::new(120), "I").is_some());
    assert_eq!(build_roman_progression(Pitch::new(120), "I6"), None);
    assert_eq!(build_roman_progression(Pitch::new(120), "V"), None);
    assert_eq!(build_progression(C, "unknown"), None);
}
