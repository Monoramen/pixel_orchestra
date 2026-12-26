//! Пауза целиком, без окна и звука.

use std::time::{Duration, Instant};

use bevy::{state::app::StatesPlugin, window::PrimaryWindow};

use super::*;
use crate::{
    art::{GameArt, icons, pixels::with_silhouettes},
    camera::{UI_SIZE, UiCamera},
    state::{StatePlugin, in_world},
    transition::TransitionPlugin,
};

/// Сколько раз сработали системы мира.
#[derive(Resource, Default)]
struct WorldFrames(usize);

/// Ребёнок гуляет.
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
    .init_resource::<WorldFrames>()
    .add_systems(
        Update,
        (|mut frames: ResMut<WorldFrames>| frames.0 += 1).run_if(in_world),
    );
    let icons = with_silhouettes(icons::sheet()).into_image();
    let icons = app.world_mut().resource_mut::<Assets<Image>>().add(icons);
    app.insert_resource(GameArt { icons, ..default() })
        .add_plugins((PausePlugin, TransitionPlugin));
    let world = app.world_mut();
    world.spawn((UiCamera, Transform::default(), Visibility::default()));
    let resolution = UI_SIZE.into();
    world.spawn((
        PrimaryWindow,
        Window {
            resolution,
            ..default()
        },
    ));
    enter(&mut app, GameState::Explore);
    app
}

fn enter(app: &mut App, state: GameState) {
    app.world_mut()
        .resource_mut::<NextState<GameState>>()
        .set(state);
    app.update();
}

fn state(app: &App) -> GameState {
    *app.world().resource::<State<GameState>>().get()
}

fn tap(app: &mut App, key: KeyCode) {
    let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    keys.press(key);
    app.update();
    let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    keys.clear();
    keys.release(key);
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .clear();
    // Новое состояние вступает в следующем кадре.
    app.update();
}

fn is_playing(app: &App) -> bool {
    app.world().resource::<Sequencer>().is_playing()
}

fn level(app: &App) -> usize {
    app.world().resource::<Loudness>().level()
}

/// Ждёт, пока закроется круг.
fn wait_for(app: &mut App, wanted: GameState) {
    let start = Instant::now();
    while state(app) != wanted && start.elapsed() < Duration::from_secs(5) {
        app.update();
    }
    assert_eq!(state(app), wanted);
}

#[test]
fn escape_freezes_the_world_and_brings_it_back() {
    let mut app = game();
    app.world_mut().resource_mut::<Sequencer>().play(0.0);
    tap(&mut app, KeyCode::Escape);
    assert_eq!(state(&app), GameState::Paused);
    assert!(!is_playing(&app));
    let frames = app.world().resource::<WorldFrames>().0;
    app.update();
    app.update();
    assert_eq!(app.world().resource::<Time>().delta(), Duration::ZERO);
    assert_eq!(app.world().resource::<WorldFrames>().0, frames);

    tap(&mut app, KeyCode::Escape);
    assert_eq!(state(&app), GameState::Explore);
    assert!(is_playing(&app));
    app.update();
    assert!(app.world().resource::<Time>().delta() > Duration::ZERO);
}

#[test]
fn stopped_music_stays_stopped() {
    let mut app = game();
    tap(&mut app, KeyCode::Escape);
    tap(&mut app, KeyCode::Enter);
    assert_eq!(state(&app), GameState::Explore);
    assert!(!is_playing(&app));
}

#[test]
fn grid_is_closed_by_escape_without_a_pause() {
    let mut app = game();
    enter(&mut app, GameState::Sequencer);
    tap(&mut app, KeyCode::Escape);
    assert_eq!(
        state(&app),
        GameState::Sequencer,
        "сетку закрывает она сама"
    );
}

#[test]
fn home_leads_to_the_glade_and_music_waits_for_the_world() {
    let mut app = game();
    app.world_mut().resource_mut::<Sequencer>().play(0.0);
    tap(&mut app, KeyCode::Escape);
    tap(&mut app, KeyCode::ArrowLeft);
    tap(&mut app, KeyCode::Enter);
    wait_for(&mut app, GameState::Menu);
    assert!(!is_playing(&app));
    assert!(!app.world().resource::<Time<Virtual>>().is_paused());
    enter(&mut app, GameState::Explore);
    assert!(is_playing(&app));
}

#[test]
fn style_is_changed_by_its_button_and_by_the_key() {
    let mut app = game();
    let style = |app: &App| *app.world().resource::<Style>();
    assert_eq!(style(&app), Style::Classic);
    tap(&mut app, KeyCode::KeyV);
    assert_eq!(style(&app), Style::Painted, "на прогулке");
    tap(&mut app, KeyCode::Escape);
    tap(&mut app, KeyCode::ArrowRight);
    tap(&mut app, KeyCode::Enter);
    assert_eq!(style(&app), Style::Classic, "кнопкой на паузе");
    assert_eq!(state(&app), GameState::Paused);
    enter(&mut app, GameState::Groovebox);
    tap(&mut app, KeyCode::KeyV);
    assert_eq!(style(&app), Style::Classic, "в приборе это нота");
}

#[test]
fn hero_is_changed_by_the_button_and_by_the_key() {
    let mut app = game();
    let skin = |app: &App| *app.world().resource::<Skin>();
    assert_eq!(skin(&app), Skin::Wizard);
    tap(&mut app, KeyCode::KeyC);
    assert_eq!(skin(&app), Skin::Minstrel, "на прогулке");
    tap(&mut app, KeyCode::Escape);
    app.world_mut()
        .resource_mut::<Pause>()
        .focus_on(Button::Skin);
    tap(&mut app, KeyCode::Enter);
    assert_eq!(skin(&app), Skin::Wizard, "кнопкой на паузе");
    enter(&mut app, GameState::Groovebox);
    tap(&mut app, KeyCode::KeyC);
    assert_eq!(skin(&app), Skin::Wizard, "в приборе это нота");
    enter(&mut app, GameState::Menu);
    tap(&mut app, KeyCode::KeyC);
    assert_eq!(skin(&app), Skin::Minstrel, "на поляне");
}

#[test]
fn gear_opens_the_settings() {
    let mut app = game();
    tap(&mut app, KeyCode::Escape);
    tap(&mut app, KeyCode::ArrowRight);
    tap(&mut app, KeyCode::ArrowDown);
    tap(&mut app, KeyCode::Enter);
    assert_eq!(state(&app), GameState::Settings);
}

#[test]
fn reassigned_key_works_and_the_old_one_does_not() {
    use crate::controls::{Action, Input};
    let mut app = game();
    let mut bindings = app.world_mut().resource_mut::<Bindings>();
    bindings.bind(Action::Skin, Input::Key(KeyCode::Space));
    let skin = |app: &App| *app.world().resource::<Skin>();
    tap(&mut app, KeyCode::KeyC);
    assert_eq!(skin(&app), Skin::Wizard);
    tap(&mut app, KeyCode::Space);
    assert_eq!(skin(&app), Skin::Minstrel);
    // На паузе пробел нажимает выбранную кнопку, и героя он там не трогает.
    tap(&mut app, KeyCode::Escape);
    tap(&mut app, KeyCode::Space);
    assert_eq!(
        (state(&app), skin(&app)),
        (GameState::Explore, Skin::Minstrel)
    );
}

#[test]
fn arrows_change_the_loudness_only_when_it_is_chosen() {
    let mut app = game();
    tap(&mut app, KeyCode::Escape);
    let usual = level(&app);
    tap(&mut app, KeyCode::ArrowLeft);
    assert_eq!(level(&app), usual);
    tap(&mut app, KeyCode::ArrowDown);
    tap(&mut app, KeyCode::ArrowLeft);
    assert_eq!(level(&app), usual - 1);
    tap(&mut app, KeyCode::ArrowRight);
    tap(&mut app, KeyCode::Enter);
    assert_eq!(level(&app), usual + 1);
    assert_eq!(state(&app), GameState::Paused);
}

#[test]
fn bars_follow_the_pressed_mouse() {
    let mut app = game();
    tap(&mut app, KeyCode::Escape);
    let point_at = |app: &mut App, point: IVec2| {
        let mut windows = app.world_mut().query::<&mut Window>();
        let mut window = windows.single_mut(app.world_mut()).unwrap();
        window.set_cursor_position(Some(point.as_vec2() + 0.5));
        app.update();
    };
    point_at(&mut app, layout::bar(1).center());
    let usual = level(&app);
    assert_ne!(usual, 1, "без нажатия громкость не меняется");
    let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
    mouse.press(MouseButton::Left);
    app.update();
    assert_eq!(level(&app), 1);
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .clear();
    point_at(&mut app, layout::bar(4).center());
    assert_eq!(level(&app), 4);
    // Палец ушёл выше, на другую кнопку: ступень всё ещё ведётся, а кнопка не нажимается.
    point_at(&mut app, Button::Resume.center());
    let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
    mouse.release(MouseButton::Left);
    app.update();
    app.update();
    assert_eq!(state(&app), GameState::Paused);
}

#[test]
fn edge_of_the_loudness_answers_with_a_knock() {
    let mut loudness = Loudness::default();
    let mut last = Sound::Press;
    for _ in 0..Loudness::COUNT {
        last = change_level(&mut loudness, true);
    }
    assert_eq!(last, Sound::Knock);
    assert_eq!(
        change_level(&mut loudness, false),
        Sound::Bell(PENTATONIC[3])
    );
}
