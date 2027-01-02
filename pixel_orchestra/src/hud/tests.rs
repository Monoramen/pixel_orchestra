use bevy::{math::DVec2, state::app::StatesPlugin};

use super::*;
use crate::{camera::WINDOW_SIZE, state::StatePlugin};

fn game() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, StatePlugin, HudPlugin))
        .init_resource::<Assets<Image>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<Arrangement>();
    let window = Window {
        resolution: WINDOW_SIZE.into(),
        ..default()
    };
    app.world_mut().spawn((window, PrimaryWindow));
    app.world_mut()
        .resource_mut::<NextState<GameState>>()
        .set(GameState::Explore);
    app.update();
    app
}

/// Щёлкает по точке интерфейса, прижатой к краю `corner`. В окне 1280×720 точка — два пикселя.
fn click(app: &mut App, corner: Corner, point: IVec2) {
    let screen = crate::camera::Screen::new(WINDOW_SIZE, GameState::Explore);
    let pixel = (point + screen.shift(corner) - IVec2::new(160, 90)) * screen.ui() as i32;
    let pixel = pixel + (WINDOW_SIZE / 2).as_ivec2();
    let mut windows = app.world_mut().query::<&mut Window>();
    let mut window = windows.single_mut(app.world_mut()).unwrap();
    window.set_physical_cursor_position(Some(DVec2::new(pixel.x as f64, pixel.y as f64) + 0.5));
    let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
    mouse.press(MouseButton::Left);
    app.update();
    app.update();
}

fn click_in_row(app: &mut App, button: Button) {
    let bindings = Bindings::default();
    let key = |action| key_label(bindings.key(action)).unwrap_or("-");
    let planks = row(Button::ROW.into_iter(), key);
    let plank = planks.iter().find(|plank| plank.button == button).unwrap();
    click(app, Corner::Bottom, plank.area.center());
}

fn state(app: &App) -> GameState {
    *app.world().resource::<State<GameState>>().get()
}

#[test]
fn row_opens_the_instruments() {
    for (button, wanted) in [
        (Button::Groovebox, GameState::Groovebox),
        (Button::Grid, GameState::Sequencer),
    ] {
        let mut app = game();
        click_in_row(&mut app, button);
        assert_eq!(state(&app), wanted);
    }
    let mut app = game();
    click_in_row(&mut app, Button::Studio);
    assert!(app.world().resource::<Studio>().is_open());
    assert_eq!(state(&app), GameState::Explore);
}

#[test]
fn column_opens_the_world_panel_mutes_and_pauses() {
    let center = |button| {
        let index = Button::COLUMN.iter().position(|one| *one == button);
        layout::column_rect(index.unwrap()).center()
    };
    let mut app = game();
    click(&mut app, Corner::TopRight, center(Button::World));
    assert!(app.world().resource::<Sidebar>().is_open());
    let mut app = game();
    click(&mut app, Corner::TopRight, center(Button::Sound));
    assert!(app.world().resource::<Mute>().0);
    // Нажатие по кнопке до мира не доходит.
    let mouse = app.world().resource::<ButtonInput<MouseButton>>();
    assert!(!mouse.pressed(MouseButton::Left));
    let mut app = game();
    click(&mut app, Corner::TopRight, center(Button::Pause));
    assert_eq!(state(&app), GameState::Paused);
}
