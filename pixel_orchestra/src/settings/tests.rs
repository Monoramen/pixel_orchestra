//! Настройки целиком, без окна и звука.

use bevy::{state::app::StatesPlugin, window::PrimaryWindow};

use super::*;
use crate::{
    art::{GameArt, icons, pixels::with_silhouettes},
    camera::{UI_SIZE, UiCamera},
    state::StatePlugin,
};

/// Настройки, открытые из `from`.
fn settings(from: GameState) -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        AssetPlugin::default(),
        StatesPlugin,
        StatePlugin,
    ))
    .init_asset::<Image>()
    .init_resource::<ButtonInput<KeyCode>>()
    .init_resource::<ButtonInput<MouseButton>>();
    let icons = with_silhouettes(icons::sheet()).into_image();
    let icons = app.world_mut().resource_mut::<Assets<Image>>().add(icons);
    app.insert_resource(GameArt { icons, ..default() })
        .add_plugins(SettingsPlugin);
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
    for state in [from, GameState::Settings] {
        app.world_mut()
            .resource_mut::<NextState<GameState>>()
            .set(state);
        app.update();
    }
    app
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

fn focus_on(app: &mut App, button: Button) {
    app.world_mut().resource_mut::<Settings>().focus_on(button);
}

fn key(app: &App, action: Action) -> KeyCode {
    app.world().resource::<Bindings>().key(action)
}

fn waiting(app: &App) -> Option<Action> {
    app.world().resource::<Settings>().waiting
}

#[test]
fn escape_and_the_button_lead_back_where_the_player_came_from() {
    for from in [GameState::Menu, GameState::Paused] {
        let mut app = settings(from);
        assert_eq!(state(&app), GameState::Settings);
        assert!(app.world().resource::<Time<Virtual>>().is_paused());
        tap(&mut app, KeyCode::Escape);
        assert_eq!(state(&app), from);
        assert!(!app.world().resource::<Time<Virtual>>().is_paused());

        let mut app = settings(from);
        focus_on(&mut app, Button::Done);
        tap(&mut app, KeyCode::Enter);
        assert_eq!(state(&app), from);
    }
}

#[test]
fn hero_is_chosen_by_arrows_and_enter() {
    let mut app = settings(GameState::Menu);
    tap(&mut app, KeyCode::ArrowRight);
    assert_eq!(
        *app.world().resource::<Skin>(),
        Skin::Wizard,
        "ещё не нажали"
    );
    tap(&mut app, KeyCode::Enter);
    assert_eq!(*app.world().resource::<Skin>(), Skin::Minstrel);
}

#[test]
fn next_pressed_key_becomes_the_key_of_the_action() {
    let mut app = settings(GameState::Menu);
    focus_on(&mut app, Button::Bind(Action::Act));
    tap(&mut app, KeyCode::Enter);
    assert_eq!(waiting(&app), Some(Action::Act));
    // Пробел заодно подтверждает выбор, но сейчас он только назначается.
    tap(&mut app, KeyCode::Space);
    assert_eq!(waiting(&app), None);
    assert_eq!(key(&app, Action::Act), KeyCode::Space);
    assert_eq!(key(&app, Action::Jump), KeyCode::KeyF, "поменялись");

    focus_on(&mut app, Button::Reset);
    tap(&mut app, KeyCode::Enter);
    assert_eq!(*app.world().resource::<Bindings>(), Bindings::default());
}

#[test]
fn wrong_key_is_not_taken_and_escape_only_cancels() {
    let mut app = settings(GameState::Menu);
    focus_on(&mut app, Button::Bind(Action::Map));
    tap(&mut app, KeyCode::Enter);
    tap(&mut app, KeyCode::ArrowUp);
    assert_eq!(waiting(&app), Some(Action::Map), "ждём подходящую");
    tap(&mut app, KeyCode::Escape);
    assert_eq!(waiting(&app), None);
    assert_eq!(state(&app), GameState::Settings);
    assert_eq!(key(&app, Action::Map), KeyCode::KeyM);
}

#[test]
fn gamepad_button_is_assigned_too() {
    let mut app = settings(GameState::Menu);
    let pad = app.world_mut().spawn(Gamepad::default()).id();
    focus_on(&mut app, Button::Bind(Action::Jump));
    tap(&mut app, KeyCode::Enter);
    let mut gamepad = app.world_mut().get_mut::<Gamepad>(pad).unwrap();
    gamepad.digital_mut().press(GamepadButton::South);
    app.update();
    let bindings = app.world().resource::<Bindings>();
    assert_eq!(bindings.pad(Action::Jump), Some(GamepadButton::South));
    assert_eq!(bindings.pad(Action::Act), Some(GamepadButton::East));
    assert_eq!(waiting(&app), None);
}
