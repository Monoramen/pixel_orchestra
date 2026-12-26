//! Управление настройками: мышь, клавиатура и геймпад.

use bevy::{ecs::system::SystemParam, prelude::*, window::PrimaryWindow};

use super::{Settings, Sound, layout::Button};
use crate::{
    art::skin::Skin,
    camera::cursor_on_canvas,
    controls::Bindings,
    state::GameState,
    synth::{Foley, Sounds, When, bank},
    ui::MenuKeys,
};

pub struct InputPlugin;

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (use_mouse, use_buttons)
                .chain()
                .run_if(in_state(GameState::Settings)),
        );
    }
}

/// Всё, что меняет нажатие.
#[derive(SystemParam)]
struct Desk<'w> {
    settings: ResMut<'w, Settings>,
    bindings: ResMut<'w, Bindings>,
    skin: ResMut<'w, Skin>,
    sounds: ResMut<'w, Sounds>,
    next: ResMut<'w, NextState<GameState>>,
}

impl Desk<'_> {
    fn play(&mut self, sound: impl Into<Option<Sound>>) {
        match sound.into() {
            Some(Sound::Bell(semitones)) => self.sounds.ring(semitones, 0.0),
            Some(Sound::Press) => {
                let sound = bank::find("woodblock").expect("коробочка есть в банке");
                self.sounds.play(sound);
            }
            Some(Sound::Knock) => {
                self.sounds.touch(Foley::Wood, 0, -12, 0.6, When::Now);
            }
            None => {}
        }
    }

    fn focus_on(&mut self, button: Button) {
        let sound = self.settings.focus_on(button);
        self.play(sound);
    }

    fn press(&mut self, button: Button) {
        self.settings.choice.press(button);
        self.play(Sound::Press);
    }

    fn release(&mut self, over: Option<Button>) {
        match self.settings.choice.release(over) {
            Some(Button::Hero(skin)) => {
                self.skin.set_if_neq(skin);
            }
            Some(Button::Bind(action)) => self.settings.waiting = Some(action),
            Some(Button::Reset) => {
                self.bindings.set_if_neq(Bindings::default());
            }
            Some(Button::Done) => self.leave(),
            None => {}
        }
    }

    fn leave(&mut self) {
        let back = self.settings.back;
        self.next.set(back);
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
    if desk.settings.waiting.is_some() {
        // Щелчок куда угодно — передумали.
        if mouse.just_pressed(MouseButton::Left) {
            desk.settings.waiting = None;
        }
        return;
    }
    let button = point.and_then(Button::at);
    // Мышь, которую не трогают, не мешает стрелкам.
    if moved && let Some(button) = button {
        desk.focus_on(button);
    }
    if mouse.just_pressed(MouseButton::Left)
        && let Some(button) = button
    {
        desk.press(button);
    }
    if mouse.just_released(MouseButton::Left) {
        desk.release(button);
    }
}

fn use_buttons(keys: MenuKeys, mut desk: Desk) {
    let is_back = keys.back_pressed();
    if desk.settings.waiting.is_some() {
        if is_back {
            desk.settings.waiting = None;
        } else if let Some(input) = keys.any_just_pressed() {
            // Лишний раз не помечаем кнопки изменёнными.
            let mut bindings = desk.bindings.clone();
            let sound = desk.settings.assign(input, &mut bindings);
            desk.bindings.set_if_neq(bindings);
            desk.play(sound);
        }
        return;
    }
    if is_back {
        desk.leave();
        return;
    }
    if let Some(direction) = keys.direction() {
        let next = desk.settings.choice.focus().neighbor(direction);
        desk.focus_on(next);
    }
    let focus = desk.settings.choice.focus();
    if keys.confirm_pressed() {
        desk.press(focus);
    }
    if keys.confirm_released() {
        desk.release(Some(focus));
    }
}
