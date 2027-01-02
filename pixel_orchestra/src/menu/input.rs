//! Управление главным экраном: мышь, клавиатура и геймпад.

use bevy::{prelude::*, window::PrimaryWindow};

use super::{
    Menu, Sound,
    layout::{Button, Spot, Word},
};
use crate::{
    camera::{Screen, cursor_on_canvas},
    settings::Tab,
    state::GameState,
    synth::Sounds,
    transition::Transition,
    ui::{MenuKeys, confirm},
};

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
            Self::Press => confirm(sounds),
        }
    }
}

fn activate(
    button: Button,
    menu: &mut Menu,
    next: &mut NextState<GameState>,
    tab: &mut Tab,
    exit: &mut MessageWriter<AppExit>,
) {
    match button {
        // Картинка остаётся видна под окошком, круг света не нужен.
        Button::Play => next.set(GameState::Places),
        Button::Heroes | Button::Settings => {
            *tab = if button == Button::Heroes {
                Tab::Hero
            } else {
                Tab::Graphics
            };
            next.set(GameState::Settings);
        }
        Button::View => menu.scene = menu.scene.other(),
        Button::Exit => {
            exit.write(AppExit::Success);
        }
    }
}

#[expect(clippy::too_many_arguments, reason = "системе нужны все эти ресурсы")]
fn use_mouse(
    mouse: Res<ButtonInput<MouseButton>>,
    window: Single<&Window, With<PrimaryWindow>>,
    screen: Res<Screen>,
    mut menu: ResMut<Menu>,
    mut sounds: ResMut<Sounds>,
    transition: Res<Transition>,
    mut next: ResMut<NextState<GameState>>,
    mut tab: ResMut<Tab>,
    mut exit: MessageWriter<AppExit>,
    mut last_point: Local<Option<IVec2>>,
) {
    let point = cursor_on_canvas(&window);
    let moved = *last_point != point;
    *last_point = point;
    if transition.is_running() {
        return;
    }
    let spot = point.and_then(|point| Spot::at(point, Word::new(&screen)));
    let button = match spot {
        Some(Spot::Button(button)) => Some(button),
        _ => None,
    };
    // Мышь, которую не трогают, не мешает стрелкам.
    if moved && let Some(sound) = button.and_then(|button| menu.focus_on(button)) {
        sound.play(&mut sounds);
    }
    if mouse.just_pressed(MouseButton::Left)
        && let Some(spot) = spot
    {
        menu.press(spot).play(&mut sounds);
    }
    if mouse.just_released(MouseButton::Left)
        && let Some(button) = menu.choice.release(button)
    {
        activate(button, &mut menu, &mut next, &mut tab, &mut exit);
    }
}

fn use_buttons(
    keys: MenuKeys,
    mut menu: ResMut<Menu>,
    mut sounds: ResMut<Sounds>,
    transition: Res<Transition>,
    mut next: ResMut<NextState<GameState>>,
    mut tab: ResMut<Tab>,
    mut exit: MessageWriter<AppExit>,
) {
    if transition.is_running() {
        return;
    }
    if let Some(direction) = keys.direction() {
        let next = menu.choice.focus().neighbor(direction);
        if let Some(sound) = menu.focus_on(next) {
            sound.play(&mut sounds);
        }
    }

    let focus = menu.choice.focus();
    if keys.confirm_pressed() {
        menu.press(Spot::Button(focus)).play(&mut sounds);
    }
    if keys.confirm_released()
        && let Some(button) = menu.choice.release(Some(focus))
    {
        activate(button, &mut menu, &mut next, &mut tab, &mut exit);
    }
}
