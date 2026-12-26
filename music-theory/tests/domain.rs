use music_theory::*;

#[test]
fn all_midi_frequencies_round_trip_and_quantize_at_half_semitones() {
    let frequency = |midi: f64| 440.0 * 2.0_f64.powf((midi - 69.0) / 12.0);
    let mut previous = 0.0;
    for midi in 0..=127 {
        let pitch = Pitch::new(midi);
        let measured = pitch.frequency();
        let expected = frequency(f64::from(midi));
        assert!(
            (f64::from(measured) / expected - 1.0).abs() < 1e-6,
            "{midi}"
        );
        assert!(measured > previous);
        assert_eq!(Pitch::from_frequency(measured), Some(pitch));
        previous = measured;
        if midi <= 115 {
            assert!((Pitch::new(midi + 12).frequency() / measured - 2.0).abs() < 2e-6);
        }
        for (semitones, nearest) in [
            (-0.499, Some(pitch)),
            (0.499, Some(pitch)),
            (-0.501, midi.checked_sub(1).map(Pitch::new)),
            (0.501, (midi < 127).then(|| Pitch::new(midi + 1))),
        ] {
            assert_eq!(
                Pitch::from_frequency(frequency(f64::from(midi) + semitones) as f32),
                nearest,
                "{midi} / {semitones}"
            );
        }
    }
    assert_eq!(Pitch::from_frequency(f32::from_bits(1)), None);
    assert_eq!(Pitch::from_frequency(f32::from_bits(0x007f_ffff)), None);
}

#[test]
fn rational_addition_uses_reduced_result_and_rejects_unrepresentable_values() {
    let fraction = |n, d| RationalDuration::new(n, d).unwrap();
    let unit = fraction(1, u32::MAX);
    assert_eq!(unit.checked_add(unit), Some(fraction(2, u32::MAX)));
    assert_eq!(unit.checked_add(fraction(0, 1)), Some(unit));
    assert_eq!(fraction(0, 1).checked_add(unit), Some(unit));
    assert_eq!(
        fraction(1, 6).checked_add(fraction(1, 15)),
        Some(fraction(7, 30))
    );
    assert_eq!(
        fraction(1, 15).checked_add(fraction(1, 6)),
        Some(fraction(7, 30))
    );
    assert_eq!(fraction(u32::MAX, 1).checked_add(fraction(1, 1)), None);
    assert_eq!(unit.checked_add(fraction(1, u32::MAX - 1)), None);
    let invalid = RationalDuration {
        numerator: 1,
        denominator: 0,
    };
    assert_eq!(unit.checked_add(invalid), None);
    assert_eq!(invalid.checked_add(unit), None);
}

#[test]
fn all_durations_follow_integer_ppq_and_empty_rhythm_is_zero() {
    let durations = [
        Duration::Whole,
        Duration::Half,
        Duration::Quarter,
        Duration::Eighth,
        Duration::Sixteenth,
        Duration::ThirtySecond,
    ];
    for (ppq, ticks) in [
        (1, [4, 2, 1, 0, 0, 0]),
        (5, [20, 10, 5, 2, 1, 0]),
        (480, [1920, 960, 480, 240, 120, 60]),
        (65535, [262140, 131070, 65535, 32767, 16383, 8191]),
    ] {
        assert_eq!(durations.map(|duration| duration.ticks(ppq)), ticks);
    }
    assert_eq!(
        Rhythm::new(vec![]).total_duration_rational(),
        RationalDuration::new(0, 1).unwrap()
    );
}

#[test]
fn builders_match_their_definitions_at_both_midi_boundaries() {
    for definition in INTERVAL_DEFINITIONS {
        let last = 127 - definition.semitones;
        assert_eq!(
            build_interval(Pitch::new(0), definition.key),
            Some(Pitch::new(definition.semitones))
        );
        assert_eq!(
            build_interval(Pitch::new(last), definition.key),
            Some(Pitch::new(127))
        );
        assert_eq!(build_interval(Pitch::new(last + 1), definition.key), None);
    }
    for definition in CHORD_DEFINITIONS {
        let intervals: Vec<_> = definition
            .interval_keys
            .iter()
            .map(|key| interval_definition(key).unwrap().semitones)
            .collect();
        let last = 127 - intervals.iter().max().unwrap();
        for root in [0, last] {
            let pitches: Vec<_> = intervals
                .iter()
                .map(|interval| Pitch::new(root + interval))
                .collect();
            assert_eq!(build_chord(Pitch::new(root), definition.key), Some(pitches));
        }
        assert_eq!(build_chord(Pitch::new(last + 1), definition.key), None);
    }
    let signatures = [0, -5, 2, -3, 4, -1, 6, 1, -4, 3, -2, 5];
    for definition in MODE_DEFINITIONS {
        for root in [0, 115] {
            let expected: Vec<_> = definition
                .intervals
                .iter()
                .chain([&12])
                .map(|step| Pitch::new(root + step))
                .collect();
            assert_eq!(
                scale_pitches(Pitch::new(root), definition.key),
                Some(expected)
            );
        }
        assert_eq!(scale_pitches(Pitch::new(116), definition.key), None);
        for tonic in 0..12 {
            let parent = (tonic + 12 - definition.parent_major_offset) % 12;
            for base in [0, 60, 108] {
                assert_eq!(
                    effective_key_signature(Pitch::new(base + tonic), definition.key),
                    Some(signatures[parent as usize])
                );
            }
        }
    }
    let c = Pitch::new(60);
    assert_eq!(
        scale_pitches(c, "Melodic Minor"),
        scale_pitches(c, "Melodic Minor (Ascending)")
    );
}

#[test]
fn chord_recognition_supports_inversions_doubles_and_specific_extensions() {
    let root = Pitch::new(60);
    for (notes, quality) in [
        (&[64, 67, 72, 84][..], Some("Major Triad")),
        (&[60, 64, 67, 70], Some("Dominant 7th")),
        (&[60, 64, 67, 70, 74], Some("Dominant 9th")),
        (&[60, 67, 72], None),
    ] {
        assert_eq!(
            detect_chord_quality(
                root,
                &notes.iter().copied().map(Pitch::new).collect::<Vec<_>>()
            ),
            quality
        );
    }
}

#[test]
fn pitch_frequency_matches_reference_notes() {
    assert_close(Pitch::new(69).frequency(), 440.0, 0.001);
    assert_close(Pitch::new(60).frequency(), 261.63, 0.01);
}

#[test]
fn pitch_from_frequency_rejects_non_finite_and_non_positive_values() {
    assert_eq!(Pitch::from_frequency(f32::NAN), None);
    assert_eq!(Pitch::from_frequency(f32::INFINITY), None);
    assert_eq!(Pitch::from_frequency(f32::NEG_INFINITY), None);
    assert_eq!(Pitch::from_frequency(0.0), None);
    assert_eq!(Pitch::from_frequency(-440.0), None);
}

#[test]
fn pitch_from_frequency_preserves_valid_rounding() {
    assert_eq!(Pitch::from_frequency(440.0), Some(Pitch::new(69)));
    assert_eq!(Pitch::from_frequency(261.63), Some(Pitch::new(60)));
}

#[test]
fn checked_pitch_constructor_validates_midi_range() {
    assert_eq!(Pitch::try_new(127), Ok(Pitch::new(127)));
    assert_eq!(
        Pitch::try_new(128),
        Err(MusicTheoryError::InvalidMidiPitch { midi: 128 })
    );
}

#[test]
fn pitch_name_index_and_octave_are_derived_from_midi() {
    let c4 = Pitch::new(60);
    assert_eq!(c4.name(), "C4");
    assert_eq!(c4.name_sharp_with_octave(), "C4");
    assert_eq!(c4.class_name(), "C");
    assert_eq!(c4.note_index(), 0);
    assert_eq!(c4.octave(), 4);

    let f_sharp5 = Pitch::new(78);
    assert_eq!(f_sharp5.name(), "F#5");
    assert_eq!(f_sharp5.name_sharp_with_octave(), "F#5");
    assert_eq!(f_sharp5.class_name(), "F#");
    assert_eq!(f_sharp5.note_index(), 6);
    assert_eq!(f_sharp5.octave(), 5);
}

#[test]
fn interval_semitones_match_simple_interval_table() {
    let intervals = [
        (Interval::Unison, 0),
        (Interval::MinorSecond, 1),
        (Interval::MajorSecond, 2),
        (Interval::MinorThird, 3),
        (Interval::MajorThird, 4),
        (Interval::PerfectFourth, 5),
        (Interval::Tritone, 6),
        (Interval::PerfectFifth, 7),
        (Interval::MinorSixth, 8),
        (Interval::MajorSixth, 9),
        (Interval::MinorSeventh, 10),
        (Interval::MajorSeventh, 11),
        (Interval::Octave, 12),
    ];

    for (interval, semitones) in intervals {
        assert_eq!(interval.semitones(), semitones);
        assert_eq!(Interval::from_semitones(semitones), Some(interval));
    }
    assert_eq!(Interval::MajorThird.label(), "M3");
    assert_eq!(Interval::PerfectFifth.label(), "P5");
}

#[test]
fn interval_from_semitones_accepts_simple_intervals_only() {
    assert_eq!(Interval::from_semitones(0), Some(Interval::Unison));
    assert_eq!(Interval::from_semitones(12), Some(Interval::Octave));
    assert_eq!(Interval::from_semitones(13), None);
}

#[test]
fn key_name_uses_pitch_class_without_octave() {
    assert_eq!(Key::new(Pitch::new(60), true).name(), "C Major");
    assert_eq!(Key::new(Pitch::new(69), false).name(), "A Minor");
}

#[test]
fn key_supports_explicit_tonality_during_bool_migration() {
    let c_major = Key::with_tonality(Pitch::new(60), Tonality::Major);
    let a_minor = Key::with_tonality(Pitch::new(69), Tonality::Minor);

    assert!(c_major.is_major);
    assert_eq!(c_major.tonality(), Tonality::Major);
    assert_eq!(c_major.name(), "C Major");
    assert!(!a_minor.is_major);
    assert_eq!(a_minor.tonality(), Tonality::Minor);
    assert_eq!(a_minor.name(), "A Minor");
}

#[test]
fn key_signature_matches_supported_major_and_minor_keys() {
    assert_eq!(Key::new(Pitch::new(60), true).signature(), 0);
    assert_eq!(Key::new(Pitch::new(67), true).signature(), 1);
    assert_eq!(Key::new(Pitch::new(65), true).signature(), -1);
    assert_eq!(Key::new(Pitch::new(69), false).signature(), 0);
    assert_eq!(Key::new(Pitch::new(64), false).signature(), 1);
    assert_eq!(Key::new(Pitch::new(62), false).signature(), -1);
}

#[test]
fn pitch_class_signature_policy_matches_modes() {
    for pitch in 0..12 {
        let tonic = Pitch::new(pitch);
        assert_eq!(
            Some(Key::new(tonic, true).signature()),
            effective_key_signature(tonic, "Ionian (Major)")
        );
        assert_eq!(
            Some(Key::new(tonic, false).signature()),
            effective_key_signature(tonic, "Aeolian (Minor)")
        );
    }
}

#[test]
fn key_signature_stays_within_valid_signature_range() {
    for note_index in 0..12 {
        for is_major in [true, false] {
            let signature = Key::new(Pitch::new(note_index), is_major).signature();
            assert!(
                (-7..=7).contains(&signature),
                "invalid signature {signature} for note index {note_index}"
            );
        }
    }
}

#[test]
fn canonical_interval_builder_matches_dart_cases() {
    let c4 = Pitch::new(60);

    assert_eq!(build_interval(c4, "M3"), Some(Pitch::new(64)));
    assert_eq!(build_interval(c4, "p5"), Some(Pitch::new(67)));
    assert_eq!(build_interval(c4, "m2"), Some(Pitch::new(61)));
    assert_eq!(build_interval(c4, "unknown"), None);
}

#[test]
fn canonical_chord_builder_matches_dart_definitions() {
    let c4 = Pitch::new(60);
    let pitches = build_chord(c4, "Dominant 7th").unwrap();
    let midi: Vec<u8> = pitches.iter().map(|pitch| pitch.midi).collect();

    assert_eq!(midi, vec![60, 64, 67, 70]);
    assert_eq!(build_chord(c4, "unknown"), None);
}

#[test]
fn canonical_chord_quality_detection_names_common_chords() {
    let c4 = Pitch::new(60);
    assert_eq!(
        detect_chord_quality(c4, &[Pitch::new(60), Pitch::new(64), Pitch::new(67)]),
        Some("Major Triad")
    );
    assert_eq!(
        detect_chord_quality(c4, &[Pitch::new(60), Pitch::new(63), Pitch::new(67)]),
        Some("Minor Triad")
    );
    assert_eq!(
        detect_chord_quality(c4, &[Pitch::new(60), Pitch::new(62), Pitch::new(66)]),
        None
    );
}

#[test]
fn canonical_scale_builder_matches_dart_cases() {
    let c_major = scale_pitches(Pitch::new(60), "Ionian (Major)").unwrap();
    let a_minor = scale_pitches(Pitch::new(57), "Aeolian (Minor)").unwrap();
    let d_dorian = scale_pitches(Pitch::new(62), "Dorian").unwrap();
    let c_lydian = scale_pitches(Pitch::new(60), "Lydian").unwrap();

    assert_eq!(midi_numbers(&c_major), vec![60, 62, 64, 65, 67, 69, 71, 72]);
    assert_eq!(midi_numbers(&a_minor), vec![57, 59, 60, 62, 64, 65, 67, 69]);
    assert_eq!(
        midi_numbers(&d_dorian),
        vec![62, 64, 65, 67, 69, 71, 72, 74]
    );
    assert_eq!(
        midi_numbers(&c_lydian),
        vec![60, 62, 64, 66, 67, 69, 71, 72]
    );
}

#[test]
fn canonical_effective_key_signature_matches_dart_modes() {
    assert_eq!(
        effective_key_signature(Pitch::new(60), "Ionian (Major)"),
        Some(0)
    );
    assert_eq!(effective_key_signature(Pitch::new(60), "Dorian"), Some(-2));
    assert_eq!(effective_key_signature(Pitch::new(60), "Lydian"), Some(1));
    assert_eq!(
        effective_key_signature(Pitch::new(60), "Melodic Minor"),
        Some(-3)
    );
    assert_eq!(effective_key_signature(Pitch::new(60), "unknown"), None);
}

#[test]
fn checked_time_signature_constructor_validates_notation_shape() {
    assert_eq!(TimeSignature::try_new(4, 4), Ok(TimeSignature::new(4, 4)));
    assert_eq!(
        TimeSignature::try_new(0, 4),
        Err(MusicTheoryError::InvalidTimeSignature {
            numerator: 0,
            denominator: 4,
        })
    );
    assert_eq!(
        TimeSignature::try_new(4, 3),
        Err(MusicTheoryError::InvalidTimeSignature {
            numerator: 4,
            denominator: 3,
        })
    );
}

#[test]
fn duration_rational_value_is_authoritative_for_rhythm_arithmetic() {
    assert_eq!(
        Duration::Whole.rational_value(),
        RationalDuration::new(1, 1).unwrap()
    );
    assert_eq!(
        Duration::Quarter.rational_value(),
        RationalDuration::new(1, 4).unwrap()
    );
    assert_eq!(
        Duration::ThirtySecond.rational_value(),
        RationalDuration::new(1, 32).unwrap()
    );
}

#[test]
fn duration_ticks_use_quarter_note_as_unit() {
    assert_eq!(Duration::Whole.ticks(96), 384);
    assert_eq!(Duration::Half.ticks(96), 192);
    assert_eq!(Duration::Quarter.ticks(96), 96);
    assert_eq!(Duration::Eighth.ticks(96), 48);
    assert_eq!(Duration::Sixteenth.ticks(96), 24);
    assert_eq!(Duration::ThirtySecond.ticks(96), 12);
}

#[test]
fn sub_quarter_duration_ticks_round_down_for_indivisible_ppq() {
    assert_eq!(Duration::Eighth.ticks(97), 48);
    assert_eq!(Duration::Sixteenth.ticks(97), 24);
    assert_eq!(Duration::ThirtySecond.ticks(97), 12);
}

#[test]
fn rhythm_total_duration_has_exact_rational_semantics() {
    let rhythm = Rhythm::new(vec![
        Duration::Quarter,
        Duration::Eighth,
        Duration::Sixteenth,
        Duration::Sixteenth,
    ]);

    assert_eq!(
        rhythm.total_duration_rational(),
        RationalDuration::new(1, 2).unwrap()
    );
    assert_eq!(rhythm.total_duration(), 0.5);
}

#[test]
fn rational_duration_reduces_and_rejects_zero_denominator() {
    assert_eq!(RationalDuration::new(2, 4), RationalDuration::new(1, 2));
    assert_eq!(RationalDuration::new(1, 0), None);
}

#[test]
fn checked_note_constructor_validates_velocity() {
    let pitch = Pitch::new(60);
    assert_eq!(
        Note::try_new(pitch, Duration::Quarter, 0.0),
        Ok(Note::new(pitch, Duration::Quarter, 0.0))
    );
    assert_eq!(
        Note::try_new(pitch, Duration::Quarter, 1.0),
        Ok(Note::new(pitch, Duration::Quarter, 1.0))
    );
    assert!(matches!(
        Note::try_new(pitch, Duration::Quarter, f32::NAN),
        Err(MusicTheoryError::InvalidVelocity { velocity }) if velocity.is_nan()
    ));
    assert_eq!(
        Note::try_new(pitch, Duration::Quarter, f32::INFINITY),
        Err(MusicTheoryError::InvalidVelocity {
            velocity: f32::INFINITY
        })
    );
    assert_eq!(
        Note::try_new(pitch, Duration::Quarter, -0.1),
        Err(MusicTheoryError::InvalidVelocity { velocity: -0.1 })
    );
    assert_eq!(
        Note::try_new(pitch, Duration::Quarter, 1.5),
        Err(MusicTheoryError::InvalidVelocity { velocity: 1.5 })
    );
}

fn assert_close(actual: f32, expected: f32, tolerance: f32) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "expected {actual} to be within {tolerance} of {expected}"
    );
}

fn midi_numbers(pitches: &[Pitch]) -> Vec<u8> {
    pitches.iter().map(|pitch| pitch.midi).collect()
}
