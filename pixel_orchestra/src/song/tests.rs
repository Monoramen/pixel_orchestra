use synth_engine::{Engine, Event, TimedEvent};

use super::*;
use crate::{
    phrases::{PHRASES_PER_TRACK, Phrases, chord},
    synth::{bank::find, start_kit},
    world::Biome,
};

const KICK: usize = Track::Kick as usize;
const BASS: usize = Track::Bass as usize;
const LEAD: usize = Track::Lead as usize;

fn playlist() -> App {
    let mut app = App::new();
    app.insert_resource(Song::ambient())
        .insert_resource(Phrases::built_in())
        .init_resource::<Time<Audio>>()
        .init_resource::<Sequencer>()
        .init_resource::<Sounds>()
        .init_resource::<Beats>()
        .init_resource::<Delay>()
        .add_message::<StepDue>()
        .add_systems(Startup, crate::fill_song)
        .add_systems(Update, play_song);
    app
}

fn play_bar(app: &mut App, bar: usize) {
    for step in 0..PHRASE_STEPS {
        app.world_mut().write_message(StepDue(StepAt {
            seconds: (bar * PHRASE_STEPS + step) as f64 * step_seconds(60),
            bpm: 60,
            ..at(step)
        }));
    }
    app.update();
}

#[test]
fn playlist_plays_all_midi_files_then_wraps() {
    let mut app = playlist();
    for bar in 0..=PHRASES_PER_TRACK {
        play_bar(&mut app, bar);
        let song = app.world().resource::<Song>();
        let phrases = app.world().resource::<Phrases>();
        for track in Track::ALL {
            assert_eq!(
                song.tracks[track.index()].steps,
                phrases.of(track)[bar % PHRASES_PER_TRACK].steps
            );
        }
        assert!(!song.can_undo());
        assert_eq!(song.kit(LEAD).machine, MachineKind::Rhodes);
    }
}

#[test]
fn editing_pins_only_the_changed_row_and_keeps_knobs() {
    let mut app = playlist();
    play_bar(&mut app, 0);
    {
        let mut song = app.world_mut().resource_mut::<Song>();
        song.clear_track(KICK);
        song.turn(BASS, ParamId::Cutoff, 0.42);
    }
    play_bar(&mut app, 1);
    let song = app.world().resource::<Song>();
    assert!(song.is_track_empty(KICK));
    assert_eq!(song.tracks[BASS].phrase, Some(1));
    assert_eq!(song.kit(BASS).params[ParamId::Cutoff.index()], 0.42);
}

#[test]
#[ignore = "пишет файл"]
fn save_ambient_playlist() {
    let mut app = playlist();
    app.world_mut().resource_mut::<Sequencer>().slower();
    app.world_mut().resource_mut::<Sequencer>().slower();
    for bar in 0..PHRASES_PER_TRACK {
        play_bar(&mut app, bar);
    }
    let mut events = Vec::new();
    for &(when, event) in app.world().resource::<Sounds>().events() {
        let seconds = match when {
            When::Now => 0.0,
            When::At(t) | When::After(t) => t,
        };
        events.push(TimedEvent {
            offset: (seconds * 48_000.0) as u32,
            event,
        });
    }
    events.sort_by_key(|e| e.offset);
    let mut engine = Engine::new(48_000.0);
    engine.load_kit(&start_kit());
    let mut left = vec![0.0; (PHRASES_PER_TRACK * 4 + 9) * 48_000];
    let mut right = left.clone();
    engine.process(&events, &mut left, &mut right);
    synth_engine::ambient::Hall::new(48_000.0).process(&mut left, &mut right, 0.3);
    let peak = left
        .iter()
        .chain(&right)
        .fold(0.0_f32, |m, x| m.max(x.abs()));
    println!("Пик эмбиента {peak:.3}");
    assert!((0.05..1.0).contains(&peak));
    let samples = left.into_iter().zip(right).flat_map(|(l, r)| [l, r]);
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/ambient_playlist.wav");
    std::fs::write(path, crate::synth::bank::tests::wav(samples)).unwrap();
}

fn at(step: usize) -> StepAt {
    StepAt {
        step,
        seconds: 0.0,
        bpm: 90,
        shift: 0,
    }
}

fn note(keys: &[u8], length: u8) -> Step {
    Step {
        keys: chord(keys),
        length,
        loud: true,
    }
}

#[test]
fn first_find_opens_the_track_and_the_second_changes_nothing() {
    let mut song = Song::default();
    let [cowbell, snare] = ["cowbell", "snare"].map(|id| find(id).unwrap());
    assert!(!song.is_open(1));
    assert!(song.open(snare));
    assert!(!song.open(cowbell));
    assert_eq!(song.source(1), Some(snare));
    assert_eq!(*song.kit(1), BANK[snare].kit());
}

#[test]
fn card_fills_only_an_empty_track() {
    let phrases = Phrases::built_in();
    let [walk, stroll] = [0, 1].map(|index| &phrases.of(Track::Kick)[index]);
    let [kick, crash] = ["kick", "crash"].map(|id| find(id).unwrap());
    let has = |song: &Song, phrase: &Phrase| song.tracks[KICK].steps == phrase.steps;
    let mut song = Song::default();
    assert!(song.take_card(kick, walk));
    assert!(has(&song, walk) && !song.can_undo());
    assert!(!song.take_card(crash, stroll));
    assert!(has(&song, walk) && song.source(KICK) == Some(kick));

    // На опустевшую дорожку новая карточка ложится со своим звуком, и это можно отменить.
    song.clear_track(KICK);
    assert!(song.take_card(crash, stroll));
    assert!(has(&song, stroll) && song.source(KICK) == Some(crash));
    assert_eq!(*song.kit(KICK), BANK[crash].kit());
    song.undo();
    assert!(song.is_empty() && song.source(KICK) == Some(kick));
}

#[test]
fn card_of_the_same_source_keeps_turned_knobs() {
    let phrases = Phrases::built_in();
    let mut song = Song::default();
    song.open(0);
    song.turn(KICK, ParamId::Cutoff, 0.3);
    assert!(song.take_card(0, &phrases.of(Track::Kick)[0]));
    assert_eq!(song.kit(KICK).params[ParamId::Cutoff.index()], 0.3);
}

#[test]
fn closed_track_is_silent() {
    let mut song = Song::default();
    song.set_step(KICK, 0, note(&[60], 1));
    assert_eq!(song.take_step(at(0)), []);
    song.open(0);
    assert_eq!(song.take_step(at(0)).len(), 1);
}

#[test]
fn undo_returns_notes_and_sound_but_keeps_finds() {
    let mut song = Song::default();
    song.open(0);
    let start = *song.kit(KICK);
    song.remember();
    song.set_step(KICK, 0, note(&[60], 1));
    song.open(find("bass").unwrap());
    for position in [0.2, 0.3, 0.4] {
        song.turn(KICK, ParamId::Cutoff, position);
    }
    song.finish_turn();
    song.turn(KICK, ParamId::Cutoff, 0.5);
    song.set_machine(KICK, MachineKind::Chip);

    song.undo();
    assert_eq!(song.kit(KICK).machine, start.machine);
    song.undo();
    assert_eq!(song.kit(KICK).params[ParamId::Cutoff.index()], 0.4);
    song.undo();
    assert!(*song.kit(KICK) == start && song.has(KICK, 0));
    song.undo();
    assert!(song.is_empty() && song.is_open(BASS));
    assert!(!song.can_undo());
}

#[test]
fn sound_and_place_shift_melody_but_not_drums() {
    let mut song = Song::all_open();
    for track in [KICK, BASS, LEAD] {
        song.set_step(track, 0, note(&[60], 1));
    }
    let pitches = |song: &mut Song, shift| {
        let notes = song.take_step(StepAt { shift, ..at(0) });
        notes.iter().map(|note| note.pitch).collect::<Vec<_>>()
    };
    assert_eq!(pitches(&mut song, 0), [60, 60, 72]);
    let beach = Biome::Beach.shift();
    assert_eq!(pitches(&mut song, beach), [60, 55, 67]);
}

#[test]
fn note_lasts_as_written_but_not_over_the_same_key() {
    let mut song = Song::all_open();
    song.set_step(BASS, 14, note(&[36, 40], 6));
    song.set_step(BASS, 1, note(&[36], 1));
    let notes = song.take_step(at(14));
    let steps = |index: usize| notes[index].seconds / step_seconds(90) + GAP;
    // «До» повторяется через три шага, уже в следующем круге, а «ми» тянется целиком.
    assert!((steps(0) - 3.0).abs() < 1e-9);
    assert!((steps(1) - 6.0).abs() < 1e-9);
}

#[test]
fn recording_goes_to_the_nearest_step_and_does_not_double_the_note() {
    let mut song = Song::all_open();
    let pitches = |song: &mut Song, step| {
        let notes = song.take_step(at(step));
        notes.iter().map(|note| note.pitch).collect::<Vec<_>>()
    };
    // Шаг 5 уже отправлен, шаг 6 ещё нет.
    song.take_step(at(5));
    song.record(BASS, 48, 5, 0.2);
    song.record(BASS, 49, 5, 0.8);
    let doubled = pitches(&mut song, 6);
    assert!(doubled.is_empty(), "нота прозвучала бы дважды");
    assert_eq!(pitches(&mut song, 6), [49]);
    assert_eq!(pitches(&mut song, 5), [48]);

    // Последний шаг переходит на первый.
    song.record(BASS, 50, PHRASE_STEPS - 1, 0.9);
    song.take_step(at(0));
    assert_eq!(pitches(&mut song, 0), [50]);
}

#[test]
fn recording_under_late_sound_does_not_lose_the_next_round() {
    let mut song = Song::all_open();
    // Слышен шаг 5, а отправлены уже 6 и 7: в наушниках звук отстаёт.
    for step in 5..=7 {
        song.take_step(at(step));
    }
    assert_eq!(song.record(BASS, 48, 5, 0.8), 6);
    assert_eq!(song.take_step(at(6)).len(), 1);
}

#[test]
fn recorded_note_lasts_as_long_as_the_key_was_held() {
    let mut song = Song::all_open();
    let step = song.record(LEAD, 60, 3, 0.1);
    song.record(LEAD, 64, 3, 0.1);
    song.stretch(LEAD, step, 3.2 * step_seconds(90), 90);
    // Вторую клавишу аккорда отпустили раньше.
    song.stretch(LEAD, step, 0.4 * step_seconds(90), 90);
    assert_eq!(song.step(LEAD, step).length, 3);
    song.stretch(LEAD, step, 60.0, 90);
    assert_eq!(usize::from(song.step(LEAD, step).length), PHRASE_STEPS);
}

#[test]
fn card_replaces_the_estate_part_and_clearing_returns_it() {
    let phrases = Phrases::built_in();
    let mut song = Song::all_open();
    song.record(KICK, 60, 0, 0.0);
    assert!(song.has_estate_part(KICK), "запись ложится поверх");
    song.put_card(find("crash").unwrap(), &phrases.of(Track::Kick)[0]);
    assert!(!song.has_estate_part(KICK));
    song.clear_track(KICK);
    assert!(song.has_estate_part(KICK));
}

#[test]
fn quiet_note_is_weaker() {
    let mut song = Song::all_open();
    let quiet = Step {
        loud: false,
        ..note(&[60], 1)
    };
    song.set_step(KICK, 0, quiet);
    assert_eq!(song.take_step(at(0))[0].velocity, QUIET);
}

/// Любые шесть фраз вместе не должны упираться в лимитер.
#[test]
fn full_song_is_not_too_loud() {
    const RATE: f64 = 48_000.0;
    let phrases = Phrases::built_in();
    for biome in [Biome::Forest, Biome::Beach] {
        let place = usize::from(biome == Biome::Beach);
        for phrase in 0..PHRASES_PER_TRACK {
            let mut song = Song::default();
            for track in Track::ALL {
                song.open(track.first_sound_index() + place);
                for (index, step) in phrases.of(track)[phrase].steps.iter().enumerate() {
                    song.set_step(track.index(), index, *step);
                }
            }
            let mut kit = start_kit();
            kit.tempo = biome.bpm() as f32;
            for track in 0..TRACKS {
                kit.tracks[track] = *song.kit(track);
            }
            let step_length = step_seconds(biome.bpm());
            let mut events = Vec::new();
            for index in 0..2 * PHRASE_STEPS {
                let start = index as f64 * step_length;
                let (bpm, shift) = (biome.bpm(), biome.shift());
                let step = StepAt {
                    bpm,
                    shift,
                    ..at(index % PHRASE_STEPS)
                };
                for note in song.take_step(step) {
                    let (track, key) = (note.track as u8, note.pitch);
                    let velocity = note.velocity;
                    let on = Event::NoteOn {
                        track,
                        key,
                        velocity,
                    };
                    let off = Event::NoteOff { track, key };
                    for (seconds, event) in [(start, on), (start + note.seconds, off)] {
                        let offset = (seconds * RATE) as u32;
                        events.push(TimedEvent { offset, event });
                    }
                }
            }
            events.sort_by_key(|event| event.offset);
            let length = (2.0 * PHRASE_STEPS as f64 * step_length * RATE) as usize;
            let (mut left, mut right) = (vec![0.0; length], vec![0.0; length]);
            let mut engine = Engine::new(RATE as f32);
            engine.load_kit(&kit);
            engine.process(&events, &mut left, &mut right);
            let peak = left
                .iter()
                .chain(&right)
                .fold(0.0_f32, |m, s| m.max(s.abs()));
            println!("{biome:?}, фраза {phrase}: пик {peak:.2}");
            assert!((0.3..=1.6).contains(&peak), "{biome:?} {phrase}: {peak}");
        }
    }
}

#[test]
fn step_gives_one_beat_per_open_track_with_its_longest_note() {
    let mut song = Song::default();
    let quiet = Step {
        loud: false,
        ..note(&[60, 64], 3)
    };
    song.set_step(LEAD, 2, quiet);
    // Нота на той же клавише обрывает одну из двух.
    song.set_step(LEAD, 3, note(&[60], 1));
    song.set_step(BASS, 2, note(&[36], 1));
    song.open(Track::Lead.first_sound_index());
    let beats: Vec<_> = song.beats(at(2)).collect();
    let step = step_seconds(90);
    let expected = Beat {
        track: LEAD,
        start: 0.0,
        step,
        length: 3.0 * step,
        loud: false,
    };
    assert_eq!(beats, [expected]);
    assert_eq!(song.beats(at(5)).count(), 0);
}
