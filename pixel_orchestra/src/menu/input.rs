//! Управление поляной: мышь, клавиатура и геймпад.

use bevy::{prelude::*, window::PrimaryWindow};

use super::{
    Menu, Sound,
    layout::{Button, Spot},
};
use crate::{
    camera::cursor_on_canvas,
    items::Backpack,
    state::GameState,
    synth::{SOURCES, Sounds},
    transition::Transition,
    ui::MenuKeys,
};

/// «Играть» — три ноты вверх: полутоны и задержка в секундах.
const FANFARE: [(u8, f64); 3] = [(0, 0.0), (4, 0.09), (7, 0.18)];

pub struct InputPlugin;

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (use_mouse, use_buttons)
                .chain()
                .run_if(in_state(GameState::Menu)),
        );
    }
}

impl Sound {
    fn play(self, sounds: &mut Sounds) {
        match self {
            Self::Bell(semitones) => sounds.ring(semitones, 0.0),
            Self::Musician(kind) => sounds.play(SOURCES[kind].sound()),
        }
    }
}

fn activate(
    button: Button,
    sounds: &mut Sounds,
    transition: &mut Transition,
    next: &mut NextState<GameState>,
    exit: &mut MessageWriter<AppExit>,
) {
    match button {
        Button::Play => {
            for (semitones, delay) in FANFARE {
                sounds.ring(semitones, delay);
            }
            transition.start(GameState::Explore);
        }
        // Поляна остаётся видна под окошком, круг света не нужен.
        Button::Settings => next.set(GameState::Settings),
        Button::Exit => {
            exit.write(AppExit::Success);
        }
    }
}

#[expect(clippy::too_many_arguments, reason = "системе нужны все эти ресурсы")]
fn use_mouse(
    mouse: Res<ButtonInput<MouseButton>>,
    window: Single<&Window, With<PrimaryWindow>>,
    backpack: Res<Backpack>,
    mut menu: ResMut<Menu>,
    mut sounds: ResMut<Sounds>,
    mut transition: ResMut<Transition>,
    mut next: ResMut<NextState<GameState>>,
    mut exit: MessageWriter<AppExit>,
    mut last_point: Local<Option<IVec2>>,
) {
    let point = cursor_on_canvas(&window);
    let moved = *last_point != point;
    *last_point = point;
    if transition.is_running() {
        return;
    }
    let spot = point.and_then(Spot::at);
    let button = match spot {
        Some(Spot::Button(button)) => Some(button),
        _ => None,
    };
    // Мышь, которую не трогают, не мешает стрелкам.
    if moved && let Some(sound) = button.and_then(|button| menu.focus_on(button)) {
        sound.play(&mut sounds);
    }
    if mouse.just_pressed(MouseButton::Left)
        && let Some(sound) = spot.and_then(|spot| menu.press(spot, &backpack))
    {
        sound.play(&mut sounds);
    }
    if mouse.just_released(MouseButton::Left)
        && let Some(button) = menu.choice.release(button)
    {
        activate(button, &mut sounds, &mut transition, &mut next, &mut exit);
    }
}

fn use_buttons(
    keys: MenuKeys,
    backpack: Res<Backpack>,
    mut menu: ResMut<Menu>,
    mut sounds: ResMut<Sounds>,
    mut transition: ResMut<Transition>,
    mut next: ResMut<NextState<GameState>>,
    mut exit: MessageWriter<AppExit>,
) {
    if transition.is_running() {
        return;
    }
    // Кнопки поляны стоят в ряд, вверх и вниз идти некуда.
    if let Some(direction) = keys.direction().filter(|direction| direction.y == 0) {
        let next = menu.choice.focus().neighbor(direction);
        if let Some(sound) = menu.focus_on(next) {
            sound.play(&mut sounds);
        }
    }

    let focus = menu.choice.focus();
    if keys.confirm_pressed()
        && let Some(sound) = menu.press(Spot::Button(focus), &backpack)
    {
        sound.play(&mut sounds);
    }
    if keys.confirm_released()
        && let Some(button) = menu.choice.release(Some(focus))
    {
        activate(button, &mut sounds, &mut transition, &mut next, &mut exit);
    }
}
