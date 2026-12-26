//! Управление паузой: мышь, клавиатура и геймпад.

use bevy::{ecs::system::SystemParam, prelude::*, window::PrimaryWindow};

use super::{
    Pause, Sound, change_level,
    layout::{Button, level_at},
    set_level,
};
use crate::{
    art::{skin::Skin, style::Style},
    camera::cursor_on_canvas,
    controls::{Action, Controls},
    state::GameState,
    synth::{Foley, Loudness, Sounds, When, bank},
    transition::Transition,
    ui::MenuKeys,
};

pub struct InputPlugin;

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                open.run_if(in_state(GameState::Explore)),
                // В приборе `V` — клавиша пианино.
                change_style
                    .run_if(in_state(GameState::Explore).or_else(in_state(GameState::Paused))),
                change_skin.run_if(
                    in_state(GameState::Explore)
                        .or_else(in_state(GameState::Paused))
                        .or_else(in_state(GameState::Menu)),
                ),
                (use_mouse, use_buttons)
                    .chain()
                    .run_if(in_state(GameState::Paused).and_then(not(is_leaving))),
            ),
        );
    }
}

impl Sound {
    fn play(self, sounds: &mut Sounds) {
        match self {
            Self::Bell(semitones) => sounds.ring(semitones, 0.0),
            Self::Press => {
                sounds.play(bank::find("woodblock").expect("коробочка есть в банке"));
            }
            Self::Knock => sounds.touch(Foley::Wood, 0, -12, 0.6, When::Now),
        }
    }
}

/// Всё, что меняет нажатие.
#[derive(SystemParam)]
struct Desk<'w> {
    pause: ResMut<'w, Pause>,
    loudness: ResMut<'w, Loudness>,
    style: ResMut<'w, Style>,
    skin: ResMut<'w, Skin>,
    sounds: ResMut<'w, Sounds>,
    transition: ResMut<'w, Transition>,
    next: ResMut<'w, NextState<GameState>>,
}

impl Desk<'_> {
    fn play(&mut self, sound: impl Into<Option<Sound>>) {
        if let Some(sound) = sound.into() {
            sound.play(&mut self.sounds);
        }
    }

    fn focus_on(&mut self, button: Button) {
        let sound = self.pause.focus_on(button);
        self.play(sound);
    }

    fn release(&mut self, over: Option<Button>) {
        match self.pause.choice.release(over) {
            Some(Button::Home) => self.transition.start(GameState::Menu),
            Some(Button::Resume) => self.next.set(GameState::Explore),
            Some(Button::Style) => *self.style = self.style.other(),
            Some(Button::Skin) => *self.skin = self.skin.other(),
            Some(Button::Settings) => self.next.set(GameState::Settings),
            Some(Button::Volume) | None => {}
        }
    }
}

/// Уже закрывается круг: кнопки больше не отвечают.
fn is_leaving(transition: Res<Transition>) -> bool {
    transition.is_running()
}

/// Другой рисунок мира, не открывая паузу.
fn change_style(controls: Controls, mut style: ResMut<Style>, mut sounds: ResMut<Sounds>) {
    if controls.just_pressed(Action::Style) {
        *style = style.other();
        Sound::Press.play(&mut sounds);
    }
}

/// Другой герой. На поляне он сразу меняется на пне. В приборе `C` — клавиша пианино.
fn change_skin(controls: Controls, mut skin: ResMut<Skin>, mut sounds: ResMut<Sounds>) {
    if controls.just_pressed(Action::Skin) {
        *skin = skin.other();
        Sound::Press.play(&mut sounds);
    }
}

/// Из сетки и прибора `Esc` сначала возвращает в мир.
fn open(keys: MenuKeys, mut next: ResMut<NextState<GameState>>) {
    if keys.back_pressed() {
        next.set(GameState::Paused);
    }
}

fn use_mouse(
    mouse: Res<ButtonInput<MouseButton>>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut desk: Desk,
    mut last_point: Local<Option<IVec2>>,
) {
    let point = cursor_on_canvas(&window);
    let moved = *last_point != point;
    *last_point = point;
    let button = point.and_then(Button::at);
    // Мышь, которую не трогают, не мешает стрелкам.
    if moved && let Some(button) = button {
        desk.focus_on(button);
    }
    if mouse.just_pressed(MouseButton::Left)
        && let Some(button) = button
    {
        desk.pause.choice.press(button);
        if button != Button::Volume {
            desk.play(Sound::Press);
        }
    }
    // Громкость меняется сразу, и её можно вести с зажатой кнопкой.
    if mouse.pressed(MouseButton::Left)
        && desk.pause.choice.pressed() == Some(Button::Volume)
        && let Some(point) = point
    {
        let sound = set_level(&mut desk.loudness, level_at(point.x));
        desk.play(sound);
    }
    if mouse.just_released(MouseButton::Left) {
        desk.release(button);
    }
}

fn use_buttons(keys: MenuKeys, mut desk: Desk) {
    if keys.back_pressed() {
        desk.next.set(GameState::Explore);
        return;
    }
    let focus = desk.pause.choice.focus();
    if let Some(direction) = keys.direction() {
        if focus == Button::Volume && direction.x != 0 {
            let sound = change_level(&mut desk.loudness, direction.x > 0);
            desk.play(sound);
        } else {
            desk.focus_on(focus.neighbor(direction));
        }
    }

    let focus = desk.pause.choice.focus();
    if keys.confirm_pressed() {
        desk.pause.choice.press(focus);
        let sound = if focus == Button::Volume {
            change_level(&mut desk.loudness, true)
        } else {
            Sound::Press
        };
        desk.play(sound);
    }
    if keys.confirm_released() {
        desk.release(Some(focus));
    }
}
