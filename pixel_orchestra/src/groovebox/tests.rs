//! Прибор целиком: логика и путь от клавиш и мыши до картинки. Без окна и звука.

use bevy::{
    ecs::system::RunSystemOnce, input::mouse::AccumulatedMouseScroll, state::app::StatesPlugin,
    window::PrimaryWindow,
};
use bevy_seedling::prelude::Audio;
use synth_engine::TrackKit;

use super::{
    layout::{Button, Target},
    *,
};
use crate::{
    art::GameArt,
    camera::{Corner, Screen, UI_SIZE, UiCamera},
    controls::{Action, Controls},
    phrases::Phrases,
    sequencer::{LOOP_STEPS, Sequencer, SequencerPlugin},
    song::SongPlugin,
    state::StatePlugin,
    synth::{
        Scope, Source,
        bank::{BANK, find},
    },
    world::CurrentBiome,
};

fn game() -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        AssetPlugin::default(),
        StatesPlugin,
        StatePlugin,
    ))
    .init_asset::<Image>()
    .init_resource::<Time<Audio>>()
    .init_resource::<ButtonInput<KeyCode>>()
    .init_resource::<ButtonInput<MouseButton>>()
    .init_resource::<AccumulatedMouseScroll>()
    .init_resource::<Scope>()
    .insert_resource(Song::all_open())
    .insert_resource(Phrases::built_in())
    .insert_resource(Backpack::full())
    .init_resource::<CurrentBiome>()
    .insert_resource(GameArt::default())
    .add_plugins((SequencerPlugin, SongPlugin, GrooveboxPlugin));
    let world = app.world_mut();
    world.spawn((UiCamera, Transform::default(), Visibility::default()));
    world.spawn((
        PrimaryWindow,
        Window {
            resolution: UI_SIZE.into(),
            ..default()
        },
    ));
    world
        .resource_mut::<NextState<GameState>>()
        .set(GameState::Explore);
    app.update();
    app
}

fn tap(app: &mut App, key: KeyCode) {
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(key);
    app.update();
    let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    keys.clear();
    keys.release(key);
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .clear();
}

/// Ведёт мышь с зажатой кнопкой через все точки.
fn drag(app: &mut App, points: &[IVec2]) {
    for point in points {
        let mut windows = app.world_mut().query::<&mut Window>();
        let mut window = windows.single_mut(app.world_mut()).unwrap();
        window.set_physical_cursor_position(Some(point.as_dvec2() + 0.5));
        let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
        mouse.clear();
        mouse.press(MouseButton::Left);
        app.update();
    }
    let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
    mouse.clear();
    mouse.release(MouseButton::Left);
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .clear();
}

fn center(target: Target) -> IVec2 {
    target.rect().center()
}

fn state(app: &App) -> GameState {
    *app.world().resource::<State<GameState>>().get()
}

#[test]
fn device_opens_reacts_to_the_mouse_and_closes() {
    let mut app = game();
    tap(&mut app, KeyCode::KeyE);
    assert_eq!(state(&app), GameState::Groovebox);

    drag(&mut app, &[center(Target::Pad(4))]);
    drag(
        &mut app,
        &[center(Target::Step(0)), center(Target::Step(5))],
    );
    let knob = center(Target::Knob(1));
    drag(&mut app, &[knob, knob - IVec2::Y * 10]);
    drag(&mut app, &[center(Target::Button(Button::PlayStop))]);

    let groovebox = app.world().resource::<Groovebox>();
    let song = app.world().resource::<Song>();
    assert_eq!(groovebox.pad, 4);
    assert_eq!((0..LOOP_STEPS).filter(|s| song.has(4, *s)).count(), 6);
    let start = song.start_position(4, ParamId::Knob2);
    assert!(groovebox.position(song, ParamId::Knob2) > start + 0.1);
    assert!(app.world().resource::<Sequencer>().is_playing());

    let images = app.world().resource::<Assets<Image>>();
    let drawn = |image: &Image| image.data.iter().flatten().any(|byte| *byte != 0);
    assert!(images.iter().any(|(_, image)| drawn(image)));

    tap(&mut app, KeyCode::Tab);
    assert_eq!(state(&app), GameState::Sequencer);
    tap(&mut app, KeyCode::KeyE);
    tap(&mut app, KeyCode::Escape);
    assert_eq!(state(&app), GameState::Explore);
}

/// Сетка от мыши и клавиш до песни. Точки — из таблицы мест в `docs/Interface.md`.
#[test]
fn melody_is_written_with_the_mouse_and_the_keys() {
    let mut app = game();
    let lead = Track::Lead.index();
    let row = IVec2::new(20, 104);
    let cell = |step: i32| IVec2::new(58 + 14 * step + 2 * (step / 4), 125);
    let length = |app: &App| app.world().resource::<Song>().step(lead, 0).length;
    tap(&mut app, KeyCode::Tab);
    drag(&mut app, &[row]);
    drag(&mut app, &[cell(0), cell(3)]);
    assert_eq!(length(&app), 4);

    // Рамка стоит на первой клетке ударных и переходит на нижнюю высоту.
    tap(&mut app, KeyCode::ArrowRight);
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::ShiftLeft);
    tap(&mut app, KeyCode::ArrowRight);
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .release(KeyCode::ShiftLeft);
    assert_eq!(length(&app), 5);
    tap(&mut app, KeyCode::KeyQ);
    assert!(!app.world().resource::<Song>().step(lead, 0).loud);

    // Карточка: третье место кармана.
    drag(&mut app, &[IVec2::new(48 + 37 * 2 + 17, 153)]);
    let card = app.world().resource::<Phrases>().of(Track::Lead)[2];
    let song = app.world().resource::<Song>();
    assert!(song.has_card(song.source(lead).unwrap(), &card));

    // Первый `Esc` возвращает к дорожкам, второй — в мир.
    tap(&mut app, KeyCode::Escape);
    assert_eq!(state(&app), GameState::Sequencer);
    tap(&mut app, KeyCode::Escape);
    assert_eq!(state(&app), GameState::Explore);
}

#[test]
fn held_knob_is_turned_by_arrows() {
    let mut app = game();
    tap(&mut app, KeyCode::KeyE);
    app.world_mut().resource_mut::<input::Focus>().target = Target::Knob(0);
    let position = |app: &App| {
        let song = app.world().resource::<Song>();
        song.kit(0).params[ParamId::Knob1.index()]
    };
    let start = position(&app);
    // Первое нажатие показывает рамку, второе берёт ручку.
    tap(&mut app, KeyCode::Space);
    tap(&mut app, KeyCode::Space);
    tap(&mut app, KeyCode::ArrowUp);
    assert!((position(&app) - start - 0.05).abs() < 1e-5);
    tap(&mut app, KeyCode::Space);
    tap(&mut app, KeyCode::ArrowUp);
    assert!((position(&app) - start - 0.05).abs() < 1e-5);
}

/// Прибор и песня, в которой открыты все дорожки.
fn device() -> (Groovebox, Song) {
    (Groovebox::default(), Song::all_open())
}

#[test]
fn turning_a_knob_changes_only_the_chosen_sound_and_is_undone() {
    let (mut groovebox, mut song) = device();
    let before = [2, 3].map(|track| *song.kit(track));
    groovebox.select(&song, 3);
    groovebox.turn(&mut song, ParamId::Knob2, 2.0, true);
    assert_eq!(groovebox.position(&song, ParamId::Knob2), 1.0);
    assert_eq!(*song.kit(2), before[0]);

    groovebox.reset(&mut song, ParamId::Knob2, true);
    assert_eq!(*song.kit(3), before[1]);
    song.undo();
    assert_eq!(groovebox.position(&song, ParamId::Knob2), 1.0);
    song.undo();
    assert_eq!(*song.kit(3), before[1]);
}

#[test]
fn closed_pad_does_not_answer() {
    let (mut groovebox, mut song) = (Groovebox::default(), Song::default());
    groovebox.turn(&mut song, ParamId::Knob2, 1.0, false);
    groovebox.change_machine(&mut song, true, false);
    groovebox.change_sound(&mut song, &Backpack::full(), true, false);
    groovebox.start_stroke(&mut song, 0, true);
    groovebox.press_key(&mut song, Finger::Mouse, 0, None);
    groovebox.toggle_recording(&mut song);
    groovebox.press_model(&mut song, 4, None);
    groovebox.select(&song, 3);
    assert!(groovebox.outbox.is_empty() && !groovebox.recording);
    assert!(song.is_empty() && !song.can_undo());
    // Посмотреть на неё можно.
    assert_eq!(groovebox.pad, 3);

    song.open(find("synth").unwrap());
    groovebox.leave_closed_pad(&song);
    assert_eq!(groovebox.pad, 4);
}

/// Одна песня: что поставлено в сетке, видно и слышно в приборе, и наоборот.
/// У гостя крутятся ручки и звучат клавиши, а шагов, записи и смены модели нет.
#[test]
fn guest_has_knobs_and_keys_but_no_steps() {
    let (mut groovebox, mut song) = (Groovebox::default(), Song::default());
    groovebox.select(&song, GUEST);
    assert_eq!(groovebox.pad, 0);

    let kit = TrackKit::new(MachineKind::Rhodes).with(ParamId::Knob5, 0.6);
    song.invite(kit);
    groovebox.leave_closed_pad(&song);
    assert_eq!(groovebox.pad, GUEST);

    groovebox.start_stroke(&mut song, 0, true);
    groovebox.toggle_recording(&mut song);
    groovebox.change_machine(&mut song, true, true);
    groovebox.change_sound(&mut song, &Backpack::full(), true, true);
    groovebox.press_pad(&mut song, &Backpack::full(), GUEST, true);
    song.clear_track(GUEST);
    assert!(song.is_empty() && !song.can_undo() && !groovebox.recording);
    assert_eq!(*song.kit(GUEST), kit);

    groovebox.turn(&mut song, ParamId::Knob5, 1.0, true);
    assert_eq!(groovebox.position(&song, ParamId::Knob5), 1.0);
    groovebox.reset(&mut song, ParamId::Knob5, true);
    assert_eq!(*song.kit(GUEST), kit);
    song.undo();
    song.undo();
    assert_eq!(*song.kit(GUEST), kit);

    groovebox.outbox.clear();
    groovebox.press_key(&mut song, Finger::Mouse, 0, None);
    assert_eq!(groovebox.outbox.len(), 1);
}

/// Через весь прибор: кнопка над экраном, ручка мышью и нота на дорожке концерта.
#[test]
fn guest_is_chosen_and_turned_with_the_mouse() {
    use synth_engine::Event;

    let mut app = game();
    app.world_mut()
        .resource_mut::<Song>()
        .invite(TrackKit::new(MachineKind::Rhodes));
    tap(&mut app, KeyCode::KeyE);
    drag(&mut app, &[center(Target::Pad(GUEST))]);
    assert_eq!(app.world().resource::<Groovebox>().pad, GUEST);
    let sounds = app.world().resource::<Sounds>().events();
    let heard = |event: &Event| matches!(event, Event::NoteOn { track: CONCERT, .. });
    assert!(sounds.iter().any(|(_, event)| heard(event)));

    let knob = center(Target::Knob(4));
    drag(&mut app, &[knob, knob - IVec2::Y * 10]);
    let song = app.world().resource::<Song>();
    let start = song.start_position(GUEST, ParamId::Knob5);
    assert!(song.kit(GUEST).params[ParamId::Knob5.index()] > start + 0.1);
}

#[test]
fn grid_and_device_edit_the_same_song() {
    let mut app = game();
    let cell = |track, step| IVec2::new(58 + 14 * step + 2 * (step / 4), 36 + 17 * track);
    tap(&mut app, KeyCode::Tab);
    drag(&mut app, &[cell(0, 0), cell(0, 1)]);
    tap(&mut app, KeyCode::KeyE);
    let steps = |app: &App| -> Vec<usize> {
        let song = app.world().resource::<Song>();
        (0..LOOP_STEPS).filter(|step| song.has(0, *step)).collect()
    };
    assert_eq!(steps(&app), [0, 1]);
    drag(&mut app, &[center(Target::Step(1))]);
    drag(&mut app, &[center(Target::Step(15))]);
    let knob = center(Target::Knob(1));
    drag(&mut app, &[knob, knob - IVec2::Y * 10]);
    assert_eq!(steps(&app), [0, 15]);

    // Отмена тоже общая: в сетке она возвращает и ручку, и шаги прибора.
    tap(&mut app, KeyCode::Tab);
    let undo = IVec2::new(210, 13);
    let kit = |app: &App| *app.world().resource::<Song>().kit(0);
    let start = Track::Kick.first_sound().kit();
    assert!(kit(&app) != start);
    drag(&mut app, &[undo]);
    assert!(kit(&app) == start);
    drag(&mut app, &[undo]);
    assert_eq!(steps(&app), [0]);
    drag(&mut app, &[undo]);
    assert_eq!(steps(&app), [0, 1]);
}

#[test]
fn knob_is_heard_at_once_only_while_the_music_is_stopped() {
    let (mut groovebox, mut song) = device();
    groovebox.turn(&mut song, ParamId::Knob1, 0.1, true);
    assert!(groovebox.outbox.is_empty());
    groovebox.turn(&mut song, ParamId::Knob1, 0.2, false);
    groovebox.turn(&mut song, ParamId::Knob1, 0.3, false);
    let hits = groovebox.outbox.iter().filter(|cue| cue.on).count();
    assert_eq!(hits, 1, "звук не должен повторяться каждый кадр");
}

#[test]
fn choice_knob_moves_by_one_option() {
    let (mut groovebox, mut song) = device();
    // У чипа пятая ручка выбирает волну.
    song.set_machine(0, MachineKind::Chip);
    song.turn(0, ParamId::Knob5, 0.0);
    let wave = |g: &Groovebox, song: &Song| {
        let position = g.position(song, ParamId::Knob5);
        g.info(song, ParamId::Knob5).to_units(position)
    };
    groovebox.nudge(&mut song, ParamId::Knob5, 2.0, true);
    assert_eq!(wave(&groovebox, &song), 2.0);
    groovebox.turn(&mut song, ParamId::Knob5, 0.75, true);
    for (direction, expected) in [(1.0, 3.0), (1.0, 3.0), (-1.0, 2.0)] {
        groovebox.nudge(&mut song, ParamId::Knob5, direction, true);
        assert_eq!(wave(&groovebox, &song), expected);
    }
}

#[test]
fn stroke_paints_steps_and_is_undone_at_once() {
    let (mut groovebox, mut song) = device();
    groovebox.start_stroke(&mut song, 0, true);
    groovebox.paint(&mut song, 1);
    groovebox.stroke = None;
    groovebox.paint(&mut song, 2);
    assert_eq!(song.step(0, 0).keys, chord(&[60]));
    assert!(song.has(0, 1) && !song.has(0, 2));

    song.clear_track(0);
    assert!(!song.has(0, 0));
    song.undo();
    assert!(song.has(0, 0) && song.has(0, 1));
    song.undo();
    assert!(song.is_empty());
}

/// Клавиши нот, которые начались и кончились.
fn sounded(groovebox: &mut Groovebox) -> (Vec<u8>, Vec<u8>) {
    let (mut on, mut off) = (Vec::new(), Vec::new());
    for cue in groovebox.outbox.drain(..) {
        if cue.on { &mut on } else { &mut off }.push(cue.pitch);
    }
    (on, off)
}

#[test]
fn computer_keys_play_notes_while_held() {
    let mut app = game();
    tap(&mut app, KeyCode::KeyE);
    tap(&mut app, KeyCode::Digit5);
    let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    keys.press(KeyCode::KeyZ);
    keys.press(KeyCode::KeyS);
    app.update();
    let held = |app: &App| -> Vec<u8> {
        let groovebox = app.world().resource::<Groovebox>();
        groovebox.held.iter().map(|held| held.key).collect()
    };
    assert_eq!(held(&app), [48, 49]);
    // Буква «S» играла ноту, а не двигала рамку.
    assert!(!app.world().resource::<input::Focus>().visible);

    let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    keys.clear();
    keys.release(KeyCode::KeyZ);
    app.update();
    assert_eq!(held(&app), [49]);
    tap(&mut app, KeyCode::Escape);
    assert!(held(&app).is_empty(), "нота осталась висеть");
}

#[test]
fn mouse_slides_over_the_piano() {
    let mut app = game();
    tap(&mut app, KeyCode::KeyE);
    drag(&mut app, &[center(Target::Family(Family::Synths))]);
    let low = |key| {
        let rect = Target::Key(key).rect();
        IVec2::new(rect.center().x, rect.max.y - 3)
    };
    drag(&mut app, &[low(0), low(2), low(4)]);
    let groovebox = app.world().resource::<Groovebox>();
    assert!(groovebox.held.is_empty());
    assert_eq!(groovebox.shown_note, Some(52));
    assert_eq!(groovebox.chords[4], chord(&[52]), "скольжение не аккорд");
}

#[test]
fn played_chord_is_placed_on_steps() {
    let (mut groovebox, mut song) = device();
    groovebox.select(&song, 5);
    groovebox.outbox.clear();
    let fingers = [KeyCode::KeyZ, KeyCode::KeyC, KeyCode::KeyB].map(Finger::Keyboard);
    for (finger, index) in fingers.into_iter().zip([0, 4, 7]) {
        groovebox.press_key(&mut song, finger, index, None);
    }
    groovebox.release_all();
    let heard = (vec![48, 52, 55], vec![48, 52, 55]);
    assert_eq!(sounded(&mut groovebox), heard);

    groovebox.start_stroke(&mut song, 3, true);
    assert_eq!(song.step(5, 3).keys, chord(&[48, 52, 55]));
    groovebox.select(&song, 5);
    let (on, off) = sounded(&mut groovebox);
    assert_eq!((on, off), heard);
}

#[test]
fn piano_sounds_like_the_song_and_records_as_written() {
    let (mut groovebox, mut song) = device();
    // Колокольчик звучит на октаву выше записанного.
    groovebox.select(&song, 4);
    groovebox.outbox.clear();
    groovebox.toggle_recording(&mut song);
    let step = StepAt {
        step: 5,
        seconds: 0.0,
        bpm: 90,
        shift: 0,
    };
    groovebox.press_key(&mut song, Finger::Mouse, 12, Some((step, 0.2)));
    groovebox.release_all();
    assert_eq!(sounded(&mut groovebox), (vec![72], vec![72]));
    assert_eq!(song.step(4, 5).keys, chord(&[60]));
    song.undo();
    assert!(song.is_empty());
}

#[test]
fn machine_goes_around_and_resets_to_its_own_knobs() {
    let (mut groovebox, mut song) = device();
    groovebox.turn(&mut song, ParamId::Cutoff, 0.3, true);
    groovebox.change_machine(&mut song, false, true);
    let last = MachineKind::ALL[MachineKind::ALL.len() - 1];
    assert_eq!(machine(&song, 0), last);
    assert_eq!(groovebox.position(&song, ParamId::Cutoff), 0.3);
    let start = groovebox.position(&song, ParamId::Knob1);
    groovebox.turn(&mut song, ParamId::Knob1, 0.9, true);
    groovebox.reset(&mut song, ParamId::Knob1, true);
    assert_eq!(groovebox.position(&song, ParamId::Knob1), start);
    groovebox.change_machine(&mut song, true, true);
    assert_eq!(machine(&song, 0), MachineKind::KickDeep);
}

#[test]
fn bank_changes_the_whole_sound_but_not_the_notes_and_is_undone() {
    let (mut groovebox, mut song) = device();
    let [synth, guitar] = ["synth", "electric_guitar"].map(|id| find(id).unwrap());
    groovebox.select(&song, 4);
    groovebox.start_stroke(&mut song, 3, true);
    groovebox.outbox.clear();
    groovebox.turn(&mut song, ParamId::Cutoff, 0.3, true);
    let (steps, turned) = (*song.step(4, 3), *song.kit(4));

    let backpack = Backpack::full();
    groovebox.change_sound(&mut song, &backpack, true, false);
    assert_eq!(song.source(4), Some(guitar));
    assert_eq!(*song.kit(4), BANK[guitar].kit());
    assert_eq!(*song.step(4, 3), steps);
    // Струна звенит, пока её не заглушат.
    assert_eq!(sounded(&mut groovebox), (vec![song.pitch(4, 60)], vec![]));

    song.undo();
    assert_eq!((song.source(4), *song.kit(4)), (Some(synth), turned));
    // По кругу в обе стороны, а под музыку новый звук и так слышно.
    for forward in [true, true, false, false] {
        groovebox.change_sound(&mut song, &backpack, forward, true);
    }
    assert_eq!(song.source(4), Some(synth));
    assert!(groovebox.outbox.iter().all(|cue| !cue.on));
}

#[test]
fn bank_offers_only_found_sounds() {
    let (mut groovebox, mut song) = device();
    let mut backpack = Backpack::default();
    groovebox.change_sound(&mut song, &backpack, true, false);
    assert_eq!(song.source(0), find("kick"));
    assert!(!song.can_undo() && groovebox.outbox.is_empty());

    let crash = Source::find("crash").unwrap();
    backpack.add(crash, 2);
    groovebox.change_sound(&mut song, &backpack, true, false);
    assert_eq!(song.source(0), find("crash"));
}

#[test]
fn bank_window_is_clicked_with_the_mouse_and_reached_with_the_keys() {
    let mut app = game();
    let source = |app: &App| app.world().resource::<Song>().source(0);
    tap(&mut app, KeyCode::KeyE);
    drag(&mut app, &[center(Target::Sound(true))]);
    assert_eq!(source(&app), find("crash"));
    app.world_mut().resource_mut::<input::Focus>().target = Target::Sound(false);
    tap(&mut app, KeyCode::Space);
    tap(&mut app, KeyCode::Space);
    assert_eq!(source(&app), find("kick"));
}

#[test]
fn clicking_the_instrument_itself_changes_it() {
    let mut app = game();
    let bass = Track::Bass.index();
    let source = |app: &App| app.world().resource::<Song>().source(bass);
    tap(&mut app, KeyCode::KeyE);
    // Первый щелчок только выбирает дорожку, второй меняет инструмент.
    for expected in ["bass", "bass_synth", "bass"] {
        drag(&mut app, &[center(Target::Pad(bass))]);
        assert_eq!(source(&app), find(expected));
    }
    drag(&mut app, &[center(Target::Sound(true))]);
    assert_eq!(source(&app), find("bass_synth"));
    // Цифра только играет: по ней стучат в ритм.
    tap(&mut app, KeyCode::Digit4);
    assert_eq!(source(&app), find("bass_synth"));
}

#[test]
fn pencil_in_the_grid_opens_the_device_on_the_chosen_track() {
    let mut app = game();
    let pencil = IVec2::new(170, 13);
    tap(&mut app, KeyCode::Tab);
    // Строка баса открывает его высоты, оттуда — к его звуку.
    drag(&mut app, &[IVec2::new(20, 87)]);
    drag(&mut app, &[pencil]);
    assert_eq!(state(&app), GameState::Groovebox);
    let bass = Track::Bass.index();
    assert_eq!(app.world().resource::<Groovebox>().pad, bass);
    // Без карандаша прибор помнит свой выбор.
    drag(&mut app, &[center(Target::Pad(0))]);
    tap(&mut app, KeyCode::Tab);
    tap(&mut app, KeyCode::KeyE);
    assert_eq!(app.world().resource::<Groovebox>().pad, 0);
}

#[test]
fn two_way_knob_snaps_to_zero() {
    let (mut groovebox, mut song) = device();
    let depth = ParamId::Lfo1Depth;
    groovebox.turn(&mut song, depth, 0.8, true);
    groovebox.turn(&mut song, depth, 0.51, true);
    let position = groovebox.position(&song, depth);
    assert_eq!(groovebox.info(&song, depth).to_units(position), 0.0);
}

#[test]
fn pad_puts_its_model_on_the_track_and_is_recorded() {
    let (mut groovebox, mut song) = device();
    let own = *song.kit(0);
    let clap = layout::PADS
        .iter()
        .position(|kind| *kind == MachineKind::Clap)
        .unwrap();
    groovebox.toggle_recording(&mut song);
    let step = StepAt {
        step: 4,
        seconds: 0.0,
        bpm: 90,
        shift: 0,
    };
    groovebox.press_model(&mut song, clap, Some((step, 0.1)));
    assert_eq!(machine(&song, 0), MachineKind::Clap);
    assert!(song.has(0, 4) && groovebox.outbox.iter().any(|cue| cue.on));
    // Своя модель возвращается со своими ручками.
    groovebox.press_model(&mut song, 0, None);
    assert_eq!(*song.kit(0), own);
}

#[test]
fn tabs_remember_their_tracks() {
    let (mut groovebox, mut song) = device();
    groovebox.select(&song, 2);
    groovebox.select(&song, 5);
    groovebox.open_family(&song, Family::Drums);
    assert_eq!(groovebox.pad, 2);
    groovebox.open_family(&song, Family::Synths);
    assert_eq!(groovebox.pad, 5);

    // Гитары ещё нет: вкладка ничего не меняет сама, а только предлагает.
    let synth = song.source(4);
    groovebox.open_family(&song, Family::Guitar);
    assert!(groovebox.panel(&song).no_guitar);
    assert_eq!(song.source(4), synth);
    groovebox.put_guitar(&mut song, true);
    let panel = groovebox.panel(&song);
    assert_eq!((panel.family, panel.no_guitar), (Family::Guitar, false));
    assert_eq!(machine(&song, 4), MachineKind::Guitar);

    groovebox.open_family(&song, Family::Synths);
    assert_eq!(groovebox.pad, 5);
    groovebox.open_family(&song, Family::Guitar);
    assert_eq!(groovebox.pad, 4);
    song.undo();
    assert_eq!(song.source(4), synth);
}

/// Гитару можно взять, даже если мелодию в мире ещё не нашли.
#[test]
fn guitar_opens_a_closed_track() {
    let (mut groovebox, mut song) = (Groovebox::default(), Song::ambient());
    groovebox.open_family(&song, Family::Guitar);
    groovebox.put_guitar(&mut song, false);
    assert!(song.is_guitar(4) && groovebox.has_steps(&song));
}

#[test]
fn guitar_chord_is_strummed_and_placed_on_a_step() {
    let (mut groovebox, mut song) = device();
    groovebox.put_guitar(&mut song, true);
    groovebox.outbox.clear();
    // «Ля минор» снизу вверх по высоте, каждая струна чуть позже прошлой.
    groovebox.quality = Quality::Minor;
    groovebox.choose_chord(&song, 5, false);
    let struck: Vec<_> = groovebox.outbox.iter().filter(|cue| cue.on).collect();
    let pitches: Vec<_> = struck.iter().map(|cue| cue.pitch).collect();
    assert_eq!(pitches, [45, 52, 57, 60, 64]);
    assert_eq!(struck[0].when, When::Now);
    assert!(struck[1..].iter().all(|cue| cue.when != When::Now));
    groovebox.outbox.clear();
    // Новый удар глушит прежний аккорд, ни одна струна не остаётся висеть.
    groovebox.strum(&song, 4, true);
    groovebox.release_all();
    let (on, off) = sounded(&mut groovebox);
    assert_eq!(on, [64, 60, 57, 52, 45]);
    assert_eq!(off.len(), 10);

    groovebox.start_stroke(&mut song, 0, true);
    assert_eq!(song.step(4, 0).keys, chord(&[45, 52, 57, 60, 64]));
    // Другая нота заменяет аккорд, такая же убирает шаг.
    groovebox.press_fret(&mut song, 5, 3, None);
    groovebox.start_stroke(&mut song, 0, true);
    assert_eq!(song.step(4, 0).keys, chord(&[67]));
    groovebox.start_stroke(&mut song, 0, true);
    assert!(!song.has(4, 0));
}

#[test]
fn guitar_is_played_with_the_mouse() {
    let mut app = game();
    tap(&mut app, KeyCode::KeyE);
    drag(&mut app, &[center(Target::Family(Family::Guitar))]);
    drag(&mut app, &[center(Target::PutGuitar)]);
    // Мышь проводит по струнам, каждая звучит.
    drag(
        &mut app,
        &[center(Target::Fret(5, 0)), center(Target::Fret(4, 1))],
    );
    let groovebox = app.world().resource::<Groovebox>();
    assert!(groovebox.held.is_empty() && groovebox.ringing.is_empty());
    assert_eq!(groovebox.shape, [None, None, None, None, Some(1), None]);
    drag(&mut app, &[center(Target::Chord(2))]);
    drag(&mut app, &[center(Target::Step(3))]);
    let song = app.world().resource::<Song>();
    assert_eq!(song.step(4, 3).keys, chord(&[40, 47, 52, 56, 59, 64]));
}

#[test]
fn volume_follows_the_mouse_along_the_slider() {
    let mut app = game();
    tap(&mut app, KeyCode::KeyE);
    let place = |x: i32| IVec2::new(x, layout::SLIDER.center().y);
    let (left, right) = (layout::SLIDER.min.x, layout::SLIDER.max.x - 1);
    drag(&mut app, &[place(right - 9), place(left), place(right)]);
    let song = app.world().resource::<Song>();
    assert_eq!(song.kit(0).params[ParamId::Level.index()], 1.0);
}

/// Картинки всех вкладок для просмотра глазами: `cargo test save_pictures -- --ignored`.
#[test]
#[ignore = "пишет файлы"]
fn save_pictures() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/groovebox");
    std::fs::create_dir_all(&folder).unwrap();
    println!("{}", folder.canonicalize().unwrap().display());
    let backpack = Backpack::full();
    let icons = crate::art::pixels::with_silhouettes(crate::art::icons::sheet());
    let views = [
        ("drums", 0, Page::Sound, Some(Target::Model(0))),
        ("synth", 5, Page::Filter, Some(Target::Knob(1))),
        ("bass_lfo", 3, Page::Lfo1, None),
        ("no_guitar", 4, Page::Sound, None),
        ("guitar", 4, Page::Sound, Some(Target::Fret(1, 3))),
        ("guitar_amp", 4, Page::Amp, Some(Target::Quality)),
        ("closed", 1, Page::Sound, None),
        ("guest", GUEST, Page::Sound, None),
    ];
    for (name, pad, page, hover) in views {
        let (mut groovebox, mut song) = device();
        match name {
            "closed" => song = Song::default(),
            "guest" => song.invite(TrackKit::new(MachineKind::Rhodes)),
            _ => {}
        }
        groovebox.select(&song, pad);
        if name == "no_guitar" {
            groovebox.open_family(&song, Family::Guitar);
        }
        if name.starts_with("guitar") {
            groovebox.put_guitar(&mut song, true);
        }
        groovebox.open_page(page);
        for (index, step) in [0, 3, 6, 10].into_iter().enumerate() {
            if name.starts_with("guitar") {
                groovebox.choose_chord(&song, index, true);
            }
            groovebox.start_stroke(&mut song, step, true);
        }
        let focus = input::Focus {
            target: Target::Pad(0),
            visible: false,
            holding: false,
            hover,
        };
        let scene = draw::Scene {
            backpack: &backpack,
            song: &song,
            score: None,
            wave: std::array::from_fn(|x| (x as f32 / 6.0).sin() * 0.4),
            playing: true,
            bpm: 90,
            step: Some(3),
            flash: false,
            focus: &focus,
            icons: &icons,
        };
        for scale in [1, 2, 3, 4] {
            let canvas = draw::draw(&groovebox, &scene, scale);
            let size = canvas.area().size();
            assert_eq!(size, layout::DEVICE.size() * scale as i32);
            let mut file = format!("P6\n{} {}\n255\n", size.x, size.y).into_bytes();
            for dot in canvas.rgba.chunks(4) {
                file.extend(&dot[..3]);
            }
            let suffix = if scale == 2 {
                String::new()
            } else {
                format!("-{scale}")
            };
            std::fs::write(folder.join(format!("{name}{suffix}.ppm")), file).unwrap();
        }
    }
}

/// На обычном мониторе прибор меньше окна: мышь попадает в ту же ручку и крутит её, даже выйдя за край прибора.
#[test]
fn mouse_finds_the_knobs_in_a_big_window() {
    let mut app = game();
    tap(&mut app, KeyCode::KeyE);
    assert_eq!(state(&app), GameState::Groovebox);
    let window = UVec2::new(1920, 1080);
    let mut windows = app.world_mut().query::<&mut Window>();
    let mut shown = windows.single_mut(app.world_mut()).unwrap();
    shown.resolution.set_physical_resolution(window.x, window.y);

    let screen = Screen::new(window, GameState::Groovebox);
    let on_window = |point: IVec2| {
        let from_corner = point + screen.shift(Corner::Panel) - screen.area().min;
        from_corner * screen.ui() as i32
    };
    let slot = 1;
    let param = Page::Sound.params()[slot];
    let position = |app: &App| {
        let world = app.world();
        world
            .resource::<Groovebox>()
            .position(world.resource::<Song>(), param)
    };
    let knob = center(Target::Knob(slot));
    let before = position(&app);
    drag(
        &mut app,
        &[on_window(knob), on_window(knob - IVec2::Y * 60)],
    );
    assert!(position(&app) > before, "{before} → {}", position(&app));
}

fn hears(app: &mut App, action: Action) -> bool {
    app.world_mut()
        .run_system_once(move |controls: Controls| controls.is_pressed(action))
        .unwrap()
}

#[test]
fn part_is_played_and_recorded_without_leaving_the_walk() {
    let mut app = game();
    tap(&mut app, KeyCode::KeyT);
    tap(&mut app, KeyCode::Digit5);
    tap(&mut app, KeyCode::KeyR);
    assert_eq!(state(&app), GameState::Explore);
    let groovebox = app.world().resource::<Groovebox>();
    assert!(groovebox.recording && groovebox.pad == 4);
    assert!(app.world().resource::<Sequencer>().is_playing());

    // Нота играется, а мир на тех же клавишах молчит. Стрелки по-прежнему ведут героя.
    let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    keys.press(KeyCode::KeyC);
    keys.press(KeyCode::ArrowUp);
    app.update();
    let held = |app: &App| app.world().resource::<Groovebox>().held.len();
    assert_eq!(held(&app), 1);
    assert!(!hears(&mut app, Action::Skin));
    assert!(hears(&mut app, Action::Up));

    tap(&mut app, KeyCode::KeyT);
    assert_eq!(held(&app), 0, "нота осталась висеть");
    assert!(!app.world().resource::<Groovebox>().recording);
    assert!(hears(&mut app, Action::Skin), "клавиши вернулись миру");
}

#[test]
fn leaving_the_walk_lets_the_notes_go() {
    let mut app = game();
    tap(&mut app, KeyCode::KeyT);
    tap(&mut app, KeyCode::KeyR);
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::KeyZ);
    app.update();
    app.world_mut()
        .resource_mut::<NextState<GameState>>()
        .set(GameState::Paused);
    app.update();
    let groovebox = app.world().resource::<Groovebox>();
    assert!(groovebox.held.is_empty() && !groovebox.recording);
}
