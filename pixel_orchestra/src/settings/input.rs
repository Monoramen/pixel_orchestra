//! Управление настройками: мышь, клавиатура и геймпад.

use bevy::{ecs::system::SystemParam, prelude::*, window::PrimaryWindow};

use super::{
    Settings, Sound, Tab, change_level,
    layout::{Button, level_at, wish_way},
    set_level,
    wish::Wish,
};
use crate::{
    art::{skin::Skin, style::Style},
    camera::{FullScreen, cursor_on_canvas},
    controls::Bindings,
    song::ramon::{Arrangement, Tune, composer::Wishes},
    state::GameState,
    synth::{Foley, Loudness, Sounds, When},
    ui::{MenuKeys, confirm},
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
    tab: ResMut<'w, Tab>,
    skin: ResMut<'w, Skin>,
    style: ResMut<'w, Style>,
    full_screen: ResMut<'w, FullScreen>,
    loudness: ResMut<'w, Loudness>,
    wishes: ResMut<'w, Wishes>,
    score: Option<ResMut<'w, Arrangement>>,
    sounds: ResMut<'w, Sounds>,
    next: ResMut<'w, NextState<GameState>>,
}

impl Desk<'_> {
    fn play(&mut self, sound: impl Into<Option<Sound>>) {
        match sound.into() {
            Some(Sound::Bell(semitones)) => self.sounds.ring(semitones, 0.0),
            Some(Sound::Press) => confirm(&mut self.sounds),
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
        if !button.is_turned() {
            self.play(Sound::Press);
        }
    }

    fn release(&mut self, over: Option<Button>) {
        match self.settings.choice.release(over) {
            Some(Button::Tab(tab)) => *self.tab = tab,
            Some(Button::Hero(skin)) => {
                self.skin.set_if_neq(skin);
            }
            Some(Button::Style(style)) => {
                self.style.set_if_neq(style);
            }
            Some(Button::FullScreen) => self.full_screen.0 = !self.full_screen.0,
            Some(Button::Bind(action)) => self.settings.waiting = Some(action),
            Some(Button::Reset) => {
                self.bindings.set_if_neq(Bindings::default());
            }
            Some(Button::Close) => self.leave(),
            Some(Button::Volume | Button::Wish(_)) | None => {}
        }
    }

    /// Без направления решает сочинитель.
    fn change(&mut self, wish: Wish, way: Option<bool>) {
        match way {
            Some(forward) => wish.change(&mut self.wishes, forward),
            None => wish.leave_to_composer(&mut self.wishes),
        }
        // Меняют сочинителя — значит, хотят услышать его. На прогулке-сценарии музыка своя.
        if let Some(score) = self.score.as_mut().filter(|score| !score.is_silent()) {
            score.choose(Some(Tune::Composer));
        }
        self.play(Sound::Press);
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
    let tab = *desk.tab;
    let button = point.and_then(|point| Button::at(point, tab));
    // Мышь, которую не трогают, не мешает стрелкам.
    if moved && let Some(button) = button {
        desk.focus_on(button);
    }
    if mouse.just_pressed(MouseButton::Left)
        && let Some(button) = button
    {
        desk.press(button);
        if let (Button::Wish(wish), Some(point)) = (button, point) {
            desk.change(wish, wish_way(wish, point.x));
        }
    }
    // Громкость меняется сразу, и её можно вести с зажатой кнопкой.
    if mouse.pressed(MouseButton::Left)
        && desk.settings.choice.pressed() == Some(Button::Volume)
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
        let focus = desk.settings.choice.focus();
        if focus == Button::Volume && direction.x != 0 {
            let sound = change_level(&mut desk.loudness, direction.x > 0);
            desk.play(sound);
        } else if let Button::Wish(wish) = focus
            && direction.x != 0
        {
            desk.change(wish, Some(direction.x > 0));
        } else {
            desk.focus_on(focus.neighbor(direction, *desk.tab));
        }
    }
    let focus = desk.settings.choice.focus();
    if keys.confirm_pressed() {
        desk.press(focus);
        if focus == Button::Volume {
            let sound = change_level(&mut desk.loudness, true);
            desk.play(sound);
        }
        if let Button::Wish(wish) = focus {
            desk.change(wish, None);
        }
    }
    if keys.confirm_released() {
        desk.release(Some(focus));
    }
}
