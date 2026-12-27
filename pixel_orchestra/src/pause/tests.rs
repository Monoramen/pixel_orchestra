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

fn focus_on(app: &mut App, button: Button) {
    app.world_mut().resource_mut::<Pause>().focus_on(button);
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
    focus_on(&mut app, Button::Home);
    tap(&mut app, KeyCode::Enter);
    wait_for(&mut app, GameState::Menu);
    assert!(!is_playing(&app));
    assert!(!app.world().resource::<Time<Virtual>>().is_paused());
    enter(&mut app, GameState::Explore);
    assert!(is_playing(&app));
}

#[test]
fn style_is_changed_by_the_key_in_the_world_and_on_the_pause() {
    let mut app = game();
    let style = |app: &App| *app.world().resource::<Style>();
    assert_eq!(style(&app), Style::Classic);
    tap(&mut app, KeyCode::KeyV);
    assert_eq!(style(&app), Style::Painted, "на прогулке");
    tap(&mut app, KeyCode::Escape);
    tap(&mut app, KeyCode::KeyV);
    assert_eq!(style(&app), Style::Classic, "на паузе");
    assert_eq!(state(&app), GameState::Paused);
    enter(&mut app, GameState::Groovebox);
    tap(&mut app, KeyCode::KeyV);
    assert_eq!(style(&app), Style::Classic, "в приборе это нота");
}

#[test]
fn hero_is_changed_by_the_key_in_the_world_and_in_the_menus() {
    let mut app = game();
    let skin = |app: &App| *app.world().resource::<Skin>();
    assert_eq!(skin(&app), Skin::Wizard);
    tap(&mut app, KeyCode::KeyC);
    assert_eq!(skin(&app), Skin::Minstrel, "на прогулке");
    tap(&mut app, KeyCode::Escape);
    tap(&mut app, KeyCode::KeyC);
    assert_eq!(skin(&app), Skin::Wizard, "на паузе");
    enter(&mut app, GameState::Groovebox);
    tap(&mut app, KeyCode::KeyC);
    assert_eq!(skin(&app), Skin::Wizard, "в приборе это нота");
    enter(&mut app, GameState::Menu);
    tap(&mut app, KeyCode::KeyC);
    assert_eq!(skin(&app), Skin::Minstrel, "на поляне");
}

#[test]
fn settings_and_controls_open_their_tabs() {
    let buttons = [
        (Button::Settings, Tab::Graphics),
        (Button::Controls, Tab::Controls),
    ];
    for (button, tab) in buttons {
        let mut app = game();
        tap(&mut app, KeyCode::Escape);
        focus_on(&mut app, button);
        tap(&mut app, KeyCode::Enter);
        assert_eq!(state(&app), GameState::Settings);
        assert_eq!(*app.world().resource::<Tab>(), tab);
    }
}

#[test]
fn game_asks_before_it_closes() {
    let mut app = game();
    tap(&mut app, KeyCode::Escape);
    for answer in [KeyCode::Escape, KeyCode::Enter] {
        focus_on(&mut app, Button::Exit);
        tap(&mut app, KeyCode::Enter);
        assert!(app.world().resource::<Pause>().is_asking);
        // Выбран безопасный ответ, а `Esc` возвращает к списку, не в мир.
        tap(&mut app, answer);
        assert!(!app.world().resource::<Pause>().is_asking);
        assert_eq!(state(&app), GameState::Paused);
        assert_eq!(app.should_exit(), None);
    }
    tap(&mut app, KeyCode::Enter);
    let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    keys.press(KeyCode::ArrowDown);
    app.update();
    let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    keys.clear();
    keys.press(KeyCode::Enter);
    app.update();
    let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    keys.clear();
    keys.release(KeyCode::Enter);
    app.update();
    assert_eq!(app.should_exit(), Some(AppExit::Success));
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
