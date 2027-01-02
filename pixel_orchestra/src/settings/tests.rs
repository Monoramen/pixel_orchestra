//! Настройки целиком, без окна и звука.

use bevy::{state::app::StatesPlugin, window::PrimaryWindow};

use super::*;
use crate::{
    camera::{UI_SIZE, UiCamera},
    state::StatePlugin,
};

/// Настройки, открытые из `from`.
fn settings(from: GameState, tab: Tab) -> App {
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
    app.insert_resource(tab).add_plugins(SettingsPlugin);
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
        let mut app = settings(from, Tab::default());
        assert_eq!(state(&app), GameState::Settings);
        assert!(app.world().resource::<Time<Virtual>>().is_paused());
        tap(&mut app, KeyCode::Escape);
        assert_eq!(state(&app), from);
        assert!(!app.world().resource::<Time<Virtual>>().is_paused());

        let mut app = settings(from, Tab::default());
        focus_on(&mut app, Button::Close);
        tap(&mut app, KeyCode::Enter);
        assert_eq!(state(&app), from);
    }
}

#[test]
fn hero_is_chosen_by_arrows_and_enter() {
    let mut app = settings(GameState::Menu, Tab::Hero);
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
    let mut app = settings(GameState::Menu, Tab::Controls);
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
    let mut app = settings(GameState::Menu, Tab::Controls);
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
    let mut app = settings(GameState::Menu, Tab::Controls);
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

#[test]
fn tabs_are_opened_by_enter_and_show_their_buttons() {
    let mut app = settings(GameState::Menu, Tab::Graphics);
    tap(&mut app, KeyCode::ArrowRight);
    assert_eq!(*app.world().resource::<Tab>(), Tab::Graphics, "не нажали");
    tap(&mut app, KeyCode::Enter);
    assert_eq!(*app.world().resource::<Tab>(), Tab::Composer);
    tap(&mut app, KeyCode::ArrowDown);
    let focus = app.world().resource::<Settings>().choice.focus();
    assert!(matches!(focus, Button::Wish(_)), "{focus:?}");
}

#[test]
fn graphics_change_the_drawing_and_the_window() {
    let mut app = settings(GameState::Menu, Tab::Graphics);
    focus_on(&mut app, Button::Style(Style::Painted));
    tap(&mut app, KeyCode::Enter);
    assert_eq!(*app.world().resource::<Style>(), Style::Painted);
    let before = *app.world().resource::<FullScreen>();
    focus_on(&mut app, Button::FullScreen);
    tap(&mut app, KeyCode::Enter);
    assert_ne!(*app.world().resource::<FullScreen>(), before);
}

fn level(app: &App) -> usize {
    app.world().resource::<Loudness>().level()
}

#[test]
fn arrows_change_the_loudness_only_when_it_is_chosen() {
    let mut app = settings(GameState::Paused, Tab::Graphics);
    let usual = level(&app);
    tap(&mut app, KeyCode::ArrowLeft);
    assert_eq!(level(&app), usual);
    focus_on(&mut app, Button::Volume);
    tap(&mut app, KeyCode::ArrowLeft);
    assert_eq!(level(&app), usual - 1);
    tap(&mut app, KeyCode::ArrowRight);
    tap(&mut app, KeyCode::Enter);
    assert_eq!(level(&app), usual + 1);
    assert_eq!(state(&app), GameState::Settings);
    // Вбок стрелки заняты громкостью, дальше ведут вверх и вниз.
    tap(&mut app, KeyCode::ArrowUp);
    let focus = app.world().resource::<Settings>().choice.focus();
    assert_eq!(focus, Button::FullScreen);
}

#[test]
fn slider_follows_the_pressed_mouse() {
    let mut app = settings(GameState::Paused, Tab::Graphics);
    let point_at = |app: &mut App, point: IVec2| {
        let mut windows = app.world_mut().query::<&mut Window>();
        let mut window = windows.single_mut(app.world_mut()).unwrap();
        window.set_cursor_position(Some(point.as_vec2() + 0.5));
        app.update();
    };
    point_at(&mut app, layout::stop(1));
    let usual = level(&app);
    assert_ne!(usual, 1, "без нажатия громкость не меняется");
    let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
    mouse.press(MouseButton::Left);
    app.update();
    assert_eq!(level(&app), 1);
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .clear();
    point_at(&mut app, layout::stop(4));
    assert_eq!(level(&app), 4);
    // Палец ушёл выше, на другую кнопку: ступень всё ещё ведётся, а кнопка не нажимается.
    point_at(&mut app, Button::Close.center());
    let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
    mouse.release(MouseButton::Left);
    app.update();
    app.update();
    assert_eq!(state(&app), GameState::Settings);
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

#[test]
fn composer_is_changed_by_arrows_and_left_alone_by_enter() {
    use wish::Wish;
    let mut app = settings(GameState::Paused, Tab::Composer);
    let wishes = |app: &App| *app.world().resource::<Wishes>();
    focus_on(&mut app, Button::Wish(Wish::Genre));
    tap(&mut app, KeyCode::ArrowRight);
    assert!(wishes(&app).genre.is_some());
    tap(&mut app, KeyCode::ArrowDown);
    tap(&mut app, KeyCode::ArrowLeft);
    assert_ne!(wishes(&app).track, 1);
    focus_on(&mut app, Button::Wish(Wish::Genre));
    tap(&mut app, KeyCode::Enter);
    assert_eq!(wishes(&app).genre, None);
}
