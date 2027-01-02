//! Управление выбором прогулки: мышь, клавиатура и геймпад.

use bevy::{ecs::system::SystemParam, prelude::*, window::PrimaryWindow};

use super::{Places, Sound, layout::Button};
use crate::{
    camera::cursor_on_canvas,
    scene::{Start, Walk},
    state::GameState,
    synth::Sounds,
    transition::Transition,
    ui::{MenuKeys, confirm},
};

/// Полутоны и задержка в секундах.
const FANFARE: [(u8, f64); 3] = [(0, 0.0), (4, 0.09), (7, 0.18)];

pub struct InputPlugin;

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (use_mouse, use_buttons)
                .chain()
                .run_if(in_state(GameState::Places).and_then(not(is_leaving))),
        );
    }
}

/// Уже закрывается круг: кнопки больше не отвечают.
fn is_leaving(transition: Res<Transition>, walk: Option<Res<Walk>>) -> bool {
    transition.is_running() || walk.is_some_and(|walk| walk.is_starting())
}

impl Sound {
    fn play(self, sounds: &mut Sounds) {
        match self {
            Self::Bell(semitones) => sounds.ring(semitones, 0.0),
            Self::Press => confirm(sounds),
            Self::Fanfare => {
                for (semitones, delay) in FANFARE {
                    sounds.ring(semitones, delay);
                }
            }
        }
    }
}

/// Всё, что меняет нажатие.
#[derive(SystemParam)]
struct Desk<'w> {
    places: ResMut<'w, Places>,
    sounds: ResMut<'w, Sounds>,
    transition: ResMut<'w, Transition>,
    next: ResMut<'w, NextState<GameState>>,
    walk: Option<ResMut<'w, Walk>>,
}

impl Desk<'_> {
    fn focus_on(&mut self, button: Button) {
        if let Some(sound) = self.places.focus_on(button) {
            sound.play(&mut self.sounds);
        }
    }

    fn press(&mut self, button: Button) {
        self.places.choice.press(button);
        Sound::Press.play(&mut self.sounds);
    }

    fn release(&mut self, over: Option<Button>) {
        match self.places.choice.release(over) {
            Some(Button::Go(_)) => self.go(Start::Free),
            Some(Button::Continue) => {
                let has_save = self.walk.as_ref().is_some_and(|walk| walk.has_save());
                self.go(if has_save {
                    Start::Continue
                } else {
                    Start::New
                });
            }
            Some(Button::New) => self.go(Start::New),
            Some(Button::Close) => self.back(),
            None => {}
        }
    }

    fn back(&mut self) {
        self.next.set(GameState::Menu);
    }

    /// С прогулкой-сценарием круг закроет `scene`, когда будет готова земля под героем.
    fn go(&mut self, start: Start) {
        Sound::Fanfare.play(&mut self.sounds);
        match &mut self.walk {
            Some(walk) => walk.ask(start),
            None => self.transition.start(GameState::Explore),
        }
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
    let cards = desk.places.cards;
    let button = point.and_then(|point| cards.at(point));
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
    if desk.transition.is_running() {
        return;
    }
    if keys.back_pressed() {
        desk.back();
        return;
    }
    if let Some(direction) = keys.direction() {
        let places = &desk.places;
        let next = places.choice.focus().neighbor(direction, places.cards);
        desk.focus_on(next);
    }
    let focus = desk.places.choice.focus();
    if keys.confirm_pressed() {
        desk.press(focus);
    }
    if keys.confirm_released() {
        desk.release(Some(focus));
    }
}
