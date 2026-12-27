use std::{fs, path::Path};

use synth_engine::{Engine, Event, TimedEvent, ambient::Sends};

use super::*;
use crate::{
    sequencer::LOOP_STEPS,
    synth::{
        MASTER_VOLUME,
        bank::tests::{loudness, wav},
        start_kit,
    },
};

const RATE: f64 = 48_000.0;
const BPM: u32 = 90;

fn at(index: usize, bpm: u32) -> StepAt {
    StepAt {
        step: index % LOOP_STEPS,
        seconds: index as f64 * step_seconds(bpm),
        bpm,
        shift: 0,
    }
}

/// Играет столько тактов через ту же очередь, что и в игре.
fn play(bars: usize, bpm: u32) -> Vec<(f64, Event)> {
    let (mut concert, mut beats) = (Concert::default(), Beats::default());
    let mut sounds = Sounds::default();
    sounds.set_kit(CONCERT, &piano());
    for index in 0..bars * LOOP_STEPS {
        concert.play(at(index, bpm), &mut sounds, &mut beats);
    }
    let moment = |when| match when {
        When::At(seconds) => seconds,
        When::Now | When::After(_) => 0.0,
    };
    let events = sounds.events().iter();
    let mut events: Vec<_> = events
        .map(|(when, event)| (moment(*when), *event))
        .collect();
    events.sort_by(|a, b| a.0.total_cmp(&b.0));
    events
}

fn render(events: &[(f64, Event)], seconds: f64) -> [Vec<f32>; 2] {
    render_with_sends(events, seconds, None)
}

pub(crate) fn render_with_sends(
    events: &[(f64, Event)],
    seconds: f64,
    sends: Option<Sends>,
) -> [Vec<f32>; 2] {
    let events: Vec<_> = events
        .iter()
        .map(|(seconds, event)| TimedEvent {
            offset: (seconds * RATE) as u32,
            event: *event,
        })
        .collect();
    let mut engine = match sends {
        Some(sends) => Engine::with_ambience(RATE as f32, sends),
        None => Engine::new(RATE as f32),
    };
    engine.load_kit(&start_kit());
    let length = (seconds * RATE) as usize;
    let (mut left, mut right) = (vec![0.0; length], vec![0.0; length]);
    engine.process(&events, &mut left, &mut right);
    [left, right]
}

#[test]
fn next_bar_begins_with_the_round_even_after_a_pause() {
    let mut concert = Concert::default();
    let mut play = |step| {
        let (mut sounds, mut beats) = (Sounds::default(), Beats::default());
        concert.play(at(step, BPM), &mut sounds, &mut beats);
        concert.sent.unwrap()
    };
    assert_eq!(play(0), (0, 0));
    assert_eq!(play(5), (0, 5));
    // Пауза посреди такта: музыка вступает с начала круга.
    assert_eq!(play(0), (1, 0));
    // Начало такта пропало, пока игра замерла.
    assert_eq!(play(12), (1, 12));
    assert_eq!(play(3), (2, 3));
}

/// Конец одной ноты не обрывает следующую на той же клавише, и под конец ничего не висит.
#[test]
fn every_key_is_released_before_it_is_pressed_again() {
    for bpm in [60, BPM, 120] {
        let mut pressed = Vec::new();
        for (seconds, event) in play(Score::new().len(), bpm) {
            match event {
                Event::NoteOn { key, .. } => {
                    assert!(!pressed.contains(&key), "{seconds}: {key}");
                    pressed.push(key);
                }
                Event::NoteOff { key, .. } => pressed.retain(|other| *other != key),
                Event::Pedal { down: true, .. } if !pressed.is_empty() => {}
                Event::Pedal { down: true, .. } => panic!("{seconds}: педаль опоздала"),
                _ => {}
            }
        }
        assert!(pressed.is_empty(), "{pressed:?}");
    }
}

#[test]
fn caption_fits_the_panel() {
    use crate::{groovebox::note_class, ui::font};
    let score = Score::new();
    for bar in 0..score.len() {
        let chord = score.chord(bar, 0);
        let names = std::iter::once(&chord.bass).chain(&chord.voices);
        let names: Vec<_> = names.map(|key| note_class(*key)).collect();
        assert!(font::width(&names.join("  ")) <= 140, "{names:?}");
    }
}

#[test]
fn piano_is_as_loud_as_the_song_and_does_not_clip() {
    let bars = 8;
    let sound = render(&play(bars, BPM), bars as f64 * 16.0 * step_seconds(BPM));
    let level = loudness(&sound);
    let peak = sound
        .iter()
        .flatten()
        .fold(0.0_f32, |max, s| max.max(s.abs()));
    println!("{level:.1} LUFS, пик {peak:.2}");
    assert!((-22.0..-16.0).contains(&level), "{level}");
    assert!(peak < 0.9, "{peak}");
}

/// Вся последовательность: `cargo test save_concert -- --ignored`, звук и подпись в `target/concert/`.
#[test]
#[ignore = "пишет файлы"]
fn save_concert() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/concert");
    fs::create_dir_all(&folder).unwrap();
    let concert = Concert::default();
    let bars = concert.score.len();
    let seconds = bars as f64 * 16.0 * step_seconds(BPM);
    let mut events = play(bars, BPM);
    let up = Event::Pedal {
        track: CONCERT,
        down: false,
    };
    events.push((seconds + 1.5, up));
    let [left, right] = render(&events, seconds + 3.0);
    let volume = MASTER_VOLUME.linear();
    let samples = left.iter().zip(&right).flat_map(|(l, r)| [l, r]);
    fs::write(folder.join("rhodes.wav"), wav(samples.map(|s| s * volume))).unwrap();

    let sheet = view::draw(&concert, 1, 0).into_sheet();
    let mut file = format!("P6\n{} {}\n255\n", sheet.width, sheet.height).into_bytes();
    file.extend(sheet.rgba.chunks(4).flat_map(|dot| &dot[..3]));
    fs::write(folder.join("caption.ppm"), file).unwrap();
    println!("{bars} тактов, {seconds:.0} с");
}

/// Плагин в сборе: музыка началась, ноты ушли в звук, а фонари горят без карточек.
#[test]
fn concert_plays_in_the_world_under_lit_lanterns() {
    use bevy::state::app::StatesPlugin;

    use crate::{
        state::StatePlugin,
        synth::Source,
        world::{ItemSpot, drawn_map::parse},
    };

    let mut map = parse(&["@.."]);
    let mut chunk = map.remove(IVec2::ZERO).unwrap();
    chunk.lantern = Some(ItemSpot {
        tile: IVec2::X,
        source: Source::find("lantern").unwrap(),
        phrase: 0,
    });
    map.insert(IVec2::ZERO, chunk);

    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, StatePlugin))
        .init_resource::<Time<Audio>>()
        .init_resource::<Sequencer>()
        .init_resource::<Sounds>()
        .init_resource::<Beats>()
        .init_resource::<Wakes>()
        .init_resource::<Assets<Image>>()
        .insert_resource(map)
        .add_message::<StepDue>()
        .add_plugins(ConcertPlugin);
    app.world_mut()
        .spawn((crate::camera::UiCamera, Transform::default()));
    let enter = |app: &mut App, state| {
        let mut next = app.world_mut().resource_mut::<NextState<GameState>>();
        next.set(state);
        app.update();
    };
    enter(&mut app, GameState::Places);
    assert!(!app.world().resource::<Sequencer>().is_playing());
    enter(&mut app, GameState::Explore);
    assert!(app.world().resource::<Sequencer>().is_playing());
    let lanterns: Vec<_> = app.world().resource::<Wakes>().pins().collect();
    assert!(!lanterns.is_empty() && lanterns.iter().all(|pin| pin.is_awake));

    app.world_mut().write_message(StepDue(at(0, BPM)));
    app.update();
    let events = app.world().resource::<Sounds>().events();
    let is_note = |event: &Event| matches!(event, Event::NoteOn { track: CONCERT, .. });
    assert_eq!(events.iter().filter(|(_, event)| is_note(event)).count(), 5);
    assert_eq!(app.world().resource::<Concert>().heard, Some((0, 0)));

    // Поворот ручки доходит до движка и не затирается.
    let turned = ParamId::Knob5;
    let mut song = app.world_mut().resource_mut::<Song>();
    song.turn(GUEST, turned, 0.9);
    app.update();
    app.update();
    let events = app.world().resource::<Sounds>().events();
    let last = events.iter().rev().find_map(|(_, event)| match event {
        Event::Param {
            track: CONCERT,
            param,
            value,
        } if *param == turned => Some(*value),
        _ => None,
    });
    assert_eq!(last, Some(0.9));
}
