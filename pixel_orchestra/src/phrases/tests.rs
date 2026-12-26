use std::{fs, path::Path};

use midly::{
    Format, Header, MetaMessage, MidiMessage, Smf, Timing, TrackEvent, TrackEventKind,
    num::{u4, u15, u28},
};
use synth_engine::BASE_KEY;

use super::{
    file::{FileError, Fixes, parse},
    *,
};
use crate::{
    synth::{
        MASTER_VOLUME,
        bank::{
            BANK,
            tests::{Note, render, wav},
        },
    },
    world::Biome,
};

/// Таблица из `docs/Sounds.md`, в порядке `PHRASE_FILES`.
const TABLE: [(&str, &str); 36] = [
    ("kick_walk", "X...X...X...X..."),
    ("kick_stroll", "X.......X......."),
    ("kick_heart", "X..X....X..X...."),
    ("kick_skip", "X...X...X..X..X."),
    ("kick_train", "X...X.X.X...X.X."),
    ("kick_swing", "X..X..X.X..X..X."),
    ("snare_clap", "....X.......X..."),
    ("snare_echo", "....X..o....X..o"),
    ("snare_march", "....X.......X.XX"),
    ("snare_knock", "....X.....o.X..."),
    ("snare_slow", "........X......."),
    ("snare_tag", "..o.X..o.o..X..."),
    ("hat_tick", "..X...X...X...X."),
    ("hat_chirp", "X.o.X.o.X.o.X.o."),
    ("hat_rain", "XoooXoooXoooXooo"),
    ("hat_gallop", "X.ooX.ooX.ooX.oo"),
    ("hat_rustle", "..X...X...X..oX."),
    ("hat_sparks", "..o..o..X.....o."),
    ("bass_croak", "0-..0-..0-..3-.."),
    ("bass_stomp", "0.0.0.0.3.3.4.4."),
    ("bass_breath", "0-------3-------"),
    ("bass_ladder", "0---2---3---4---"),
    ("bass_swing", "0--0--3-0--0--4-"),
    ("bass_hop", "0.5.0.5.0.5.3.5."),
    ("lead_down", "5-..4-..3-..2-.."),
    ("lead_steps", "0.2.3.4.5---3---"),
    ("lead_call", "7.6.7-..5.4.5-.."),
    ("lead_ask", "2.3.5-..4.3.6---"),
    ("lead_sparks", "5..3..5.7..5..3."),
    ("lead_echo", "4.3.2-..4.3.2-.."),
    ("pad_glow", "A---------------"),
    ("pad_evening", "A-------B-------"),
    ("pad_waves", "A-----..C-----.."),
    ("pad_beacon", "....A-......A-.."),
    ("pad_round", "A---C---B---D---"),
    ("pad_glints", "..A...A...A...A."),
];

/// Тиков в шаге у файлов, которые собирают тесты.
const STEP: u32 = 120;

/// Фраза из строки таблицы.
fn drawn(track: Track, line: &str) -> Phrase {
    let first_key = if track == Track::Bass { 36 } else { 60 };
    let degrees = |degrees: &[usize]| {
        let keys: Vec<_> = degrees.iter().map(|d| first_key + RUNGS[*d]).collect();
        chord(&keys)
    };
    let mut phrase = Phrase::default();
    for (index, symbol) in line.char_indices() {
        let keys = match symbol {
            '.' | '-' => continue,
            'X' | 'o' => chord(&[BASE_KEY]),
            'A' => degrees(&[0, 2, 3]),
            'B' => degrees(&[2, 4, 5]),
            'C' => degrees(&[1, 3, 4]),
            'D' => degrees(&[3, 5, 7]),
            digit => degrees(&[digit.to_digit(10).unwrap() as usize]),
        };
        let tail = line[index + 1..].chars().take_while(|next| *next == '-');
        phrase.steps[index] = Step {
            keys,
            length: 1 + tail.count() as u8,
            loud: symbol != 'o',
        };
    }
    phrase
}

#[test]
fn foreign_keys_are_shown_on_the_nearest_rung() {
    let shown = |key| rung(Track::Bass, key);
    assert_eq!(
        [shown(36), shown(43), shown(52)],
        [(0, true), (3, true), (7, true)]
    );
    // Чёрная клавиша, «фа» и ноты далеко за краями.
    assert_eq!([shown(37), shown(41)], [(0, false), (2, false)]);
    assert_eq!([shown(0), shown(127)], [(0, false), (7, false)]);
}

/// Файл из событий «тик, клавиша, сила». Нулевая сила — отпускание.
fn midi(timing: Timing, format: Format, tracks: &[&[(u32, u8, u8)]]) -> Vec<u8> {
    let mut smf = Smf::new(Header::new(format, timing));
    for events in tracks {
        let mut now = 0;
        let mut track = Vec::new();
        for &(tick, key, velocity) in *events {
            track.push(TrackEvent {
                delta: u28::new(tick - now),
                kind: TrackEventKind::Midi {
                    channel: u4::new(0),
                    message: MidiMessage::NoteOn {
                        key: key.into(),
                        vel: velocity.into(),
                    },
                },
            });
            now = tick;
        }
        track.push(TrackEvent {
            delta: u28::new(0),
            kind: TrackEventKind::Meta(MetaMessage::EndOfTrack),
        });
        smf.tracks.push(track);
    }
    let mut bytes = Vec::new();
    smf.write(&mut bytes).unwrap();
    bytes
}

fn beats() -> Timing {
    Timing::Metrical(u15::new(STEP as u16 * 4))
}

fn lead(events: &[(u32, u8, u8)]) -> Result<(Phrase, Fixes), FileError> {
    parse(&midi(beats(), Format::SingleTrack, &[events]), Track::Lead)
}

fn step(keys: &[u8], length: u8, loud: bool) -> Step {
    Step {
        keys: chord(keys),
        length,
        loud,
    }
}

#[test]
fn built_in_files_match_the_table() {
    for (file, (id, line)) in PHRASE_FILES.iter().zip(TABLE) {
        assert_eq!((file.id, line.len()), (id, PHRASE_STEPS));
        let expected = (drawn(file.track, line), Fixes::default());
        assert_eq!(parse(file.bytes, file.track), Ok(expected), "{id}");
    }
}

#[test]
fn every_track_has_its_own_six_phrases() {
    let phrases = Phrases::built_in();
    for (index, track) in Track::ALL.into_iter().enumerate() {
        let start = index * PHRASES_PER_TRACK;
        for (place, phrase) in phrases.of(track).iter().enumerate() {
            assert_eq!(PHRASE_FILES[start + place].track, track);
            assert_eq!(*phrase, drawn(track, TABLE[start + place].1));
        }
    }
}

#[test]
fn uneven_notes_land_on_the_nearest_step() {
    let shift = STEP / 2 - 1;
    let (phrase, _) = lead(&[
        (shift, 60, 100),
        (2 * STEP, 60, 0),
        (4 * STEP - shift, 62, 100),
        (5 * STEP + shift, 62, 0),
        (8 * STEP, 64, 100),
        (8 * STEP + 5, 64, 0),
    ])
    .unwrap();
    assert_eq!(phrase.steps[0], step(&[60], 2, true));
    assert_eq!(phrase.steps[4], step(&[62], 2, true));
    // Очень короткая нота всё равно занимает шаг.
    assert_eq!(phrase.steps[8], step(&[64], 1, true));
}

#[test]
fn release_closes_the_oldest_note_of_the_key() {
    let (phrase, _) = lead(&[
        (0, 60, 100),
        (4 * STEP, 60, 100),
        // Первую ноту отпустили чуть позже, чем началась вторая.
        (4 * STEP + 20, 60, 0),
        (8 * STEP, 60, 0),
    ])
    .unwrap();
    assert_eq!(phrase.steps[0], step(&[60], 4, true));
    assert_eq!(phrase.steps[4], step(&[60], 4, true));
}

#[test]
fn chords_keep_the_longest_and_loudest_note() {
    let events: [&[_]; 2] = [
        &[(0, 60, 79), (STEP, 60, 0), (4 * STEP, 60, 79)],
        &[(0, 64, 80), (3 * STEP, 64, 0)],
    ];
    let bytes = midi(beats(), Format::Parallel, &events);
    let (phrase, _) = parse(&bytes, Track::Lead).unwrap();
    assert_eq!(phrase.steps[0], step(&[60, 64], 3, true));
    // Эту ноту не отпустили: она тянется до конца такта.
    assert_eq!(phrase.steps[4], step(&[60], 12, false));
}

#[test]
fn only_the_first_bar_is_taken() {
    let (phrase, fixes) = lead(&[
        (0, 60, 100),
        (16 * STEP - 1, 62, 100),
        (16 * STEP, 64, 100),
        (40 * STEP, 60, 0),
        (40 * STEP, 62, 0),
        (40 * STEP, 64, 0),
    ])
    .unwrap();
    assert_eq!(fixes, Fixes { late: 2, moved: 0 });
    assert_eq!(phrase.steps[0], step(&[60], 16, true));
    assert_eq!(phrase.steps[1..], [Step::default(); 15]);
}

#[test]
fn foreign_notes_move_to_the_nearest_degree() {
    let scale: Vec<_> = (0..12)
        .flat_map(|i| {
            [
                (i * STEP, 60 + i as u8, 100),
                ((i + 1) * STEP, 60 + i as u8, 0),
            ]
        })
        .collect();
    let (phrase, fixes) = lead(&scale).unwrap();
    let keys = phrase.steps[..12]
        .iter()
        .flat_map(|step| keys_of(step.keys));
    assert_eq!(
        keys.collect::<Vec<_>>(),
        [60, 60, 62, 62, 64, 64, 67, 67, 67, 69, 69, 72]
    );
    assert_eq!(fixes, Fixes { late: 0, moved: 7 });

    let bytes = midi(beats(), Format::SingleTrack, &[&scale]);
    let (drums, fixes) = parse(&bytes, Track::Hat).unwrap();
    assert!(
        drums.steps[..12]
            .iter()
            .all(|s| s.keys == chord(&[BASE_KEY]))
    );
    assert_eq!(fixes, Fixes::default());
}

#[test]
fn unsuitable_files_are_refused() {
    let note: &[_] = &[(0, 60, 100), (STEP, 60, 0)];
    let refused = |bytes: &[u8]| parse(bytes, Track::Lead).unwrap_err();
    assert!(matches!(refused(&[]), FileError::NotMidi(_)));
    assert!(matches!(refused(b"RIFF, not midi"), FileError::NotMidi(_)));
    let zero = Timing::Metrical(u15::new(0));
    let zero = midi(zero, Format::SingleTrack, &[note]);
    assert!(matches!(refused(&zero), FileError::NotMidi(_)));
    let frames = Timing::Timecode(midly::Fps::Fps25, 40);
    let frames = midi(frames, Format::SingleTrack, &[note]);
    assert_eq!(refused(&frames), FileError::Smpte);
    let many = midi(beats(), Format::Sequential, &[note, note]);
    assert_eq!(refused(&many), FileError::ManySongs);
    assert_eq!(lead(&[]), Err(FileError::NoNotes));
    assert_eq!(lead(&[(20 * STEP, 60, 100)]), Err(FileError::NoNotes));
}

/// Обрезанный файл или испорченный байт может дать ошибку или другую фразу, но не панику.
#[test]
fn damaged_file_never_panics() {
    let good = PHRASE_FILES.iter().find(|file| file.id == "pad_round");
    let good = good.unwrap().bytes;
    for index in 0..good.len() {
        let _ = parse(&good[..index], Track::Pad);
        for value in 0..=255 {
            let mut bytes = good.to_vec();
            bytes[index] = value;
            let _ = parse(&bytes, Track::Pad);
        }
    }
}

#[test]
fn own_file_replaces_the_built_in_one_unless_it_is_broken() {
    let file = &PHRASE_FILES[0];
    let built_in = drawn(file.track, TABLE[0].1);
    let own = midi(
        beats(),
        Format::SingleTrack,
        &[&[(STEP, 36, 100), (2 * STEP, 36, 0)]],
    );
    assert_eq!(
        read(file, Some(&own)),
        drawn(file.track, ".X..............")
    );
    assert_eq!(read(file, Some(b"broken")), built_in);
    assert_eq!(read(file, Some(&[])), built_in);

    let broken = PhraseFile {
        bytes: b"broken",
        ..PHRASE_FILES[0]
    };
    assert_eq!(read(&broken, None), Phrase::default());
}

/// Все фразы для прослушивания: `cargo test save_phrase_sounds -- --ignored`, файлы в `target/phrases/`.
/// Каждая звучит дважды подряд, первым звуком своей дорожки. Свои файлы из `assets/midi/` тоже слышны.
#[test]
#[ignore = "пишет файлы"]
fn save_phrase_sounds() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/phrases");
    fs::create_dir_all(&folder).unwrap();
    let step_seconds = 15.0 / f64::from(Biome::Forest.bpm());
    let phrases = Phrases::load();
    for (file, phrase) in PHRASE_FILES.iter().zip(&phrases.0) {
        let sound = BANK.iter().find(|sound| sound.track == file.track).unwrap();
        let steps = phrase.steps.iter().chain(&phrase.steps).enumerate();
        let played: Vec<_> = steps
            .filter(|(_, step)| step.keys != 0)
            .map(|(index, step)| (index, step, keys_of(step.keys).collect::<Vec<_>>()))
            .collect();
        let notes: Vec<_> = played
            .iter()
            .map(|(index, step, keys)| Note {
                keys,
                start: *index as f64 * step_seconds,
                // Зазор отделяет ноту от следующей такой же.
                length: (f64::from(step.length) - 0.1) * step_seconds,
                velocity: if step.loud { 1.0 } else { 0.6 },
            })
            .collect();
        let seconds = 2.0 * PHRASE_STEPS as f64 * step_seconds + 2.0;
        let [left, right] = render(sound.kit(), sound.shift, &notes, seconds);
        // Громкость такая же, как в игре.
        let volume = MASTER_VOLUME.linear();
        let samples = left.iter().zip(&right).flat_map(|(l, r)| [l, r]);
        let path = folder.join(format!("{}.wav", file.id));
        fs::write(path, wav(samples.map(|sample| sample * volume))).unwrap();
    }
}
