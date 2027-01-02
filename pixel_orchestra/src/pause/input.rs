//! Управление паузой: мышь, клавиатура и геймпад.

use bevy::{ecs::system::SystemParam, prelude::*, window::PrimaryWindow};

use super::{Pause, Sound, layout::Button};
use crate::{
    art::{skin::Skin, style::Style},
    camera::cursor_on_canvas,
    controls::{Action, Controls},
    scene::Walk,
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
            Self::Press => confirm(sounds),
        }
    }
}

/// Всё, что меняет нажатие.
#[derive(SystemParam)]
struct Desk<'w> {
    pause: ResMut<'w, Pause>,
    tab: ResMut<'w, Tab>,
    sounds: ResMut<'w, Sounds>,
    transition: ResMut<'w, Transition>,
    next: ResMut<'w, NextState<GameState>>,
    exit: MessageWriter<'w, AppExit>,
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
            Some(Button::Settings) => self.open_settings(),
            Some(Button::Exit) => self.pause.ask(),
            Some(Button::Stay) => self.pause.stay(),
            Some(Button::Close) => self.back(),
            Some(Button::Leave) => {
                self.exit.write(AppExit::Success);
            }
            None => {}
        }
    }

    /// От вопроса к списку, от списка в мир.
    fn back(&mut self) {
        if self.pause.is_asking() {
            self.pause.stay();
        } else {
            self.next.set(GameState::Explore);
        }
    }

    fn open_settings(&mut self) {
        *self.tab = Tab::Graphics;
        self.next.set(GameState::Settings);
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

/// Другой герой. На главном экране он меняется сразу. В приборе `C` — клавиша пианино.
fn change_skin(controls: Controls, mut skin: ResMut<Skin>, mut sounds: ResMut<Sounds>) {
    if controls.just_pressed(Action::Skin) {
        *skin = skin.other();
        Sound::Press.play(&mut sounds);
    }
}

/// Из сетки, прибора и задания прогулки `Esc` сначала возвращает в мир.
fn open(keys: MenuKeys, scene: Option<Res<Walk>>, mut next: ResMut<NextState<GameState>>) {
    let is_busy = scene.is_some_and(|scene| scene.is_busy());
    if keys.back_pressed() && !is_busy {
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
    let page = desk.pause.page;
    let button = point.and_then(|point| page.at(point));
    // Мышь, которую не трогают, не мешает стрелкам.
    if moved && let Some(button) = button {
        desk.focus_on(button);
    }
    if mouse.just_pressed(MouseButton::Left)
        && let Some(button) = button
    {
        desk.pause.choice.press(button);
        desk.play(Sound::Press);
    }
    if mouse.just_released(MouseButton::Left) {
        desk.release(button);
    }
}

fn use_buttons(keys: MenuKeys, mut desk: Desk) {
    if keys.back_pressed() {
        desk.back();
        return;
    }
    let focus = desk.pause.choice.focus();
    if let Some(direction) = keys.direction() {
        let next = desk.pause.page.neighbor(focus, direction);
        desk.focus_on(next);
    }

    let focus = desk.pause.choice.focus();
    if keys.confirm_pressed() {
        desk.pause.choice.press(focus);
        desk.play(Sound::Press);
    }
    if keys.confirm_released() {
        desk.release(Some(focus));
    }
}
