//! Настройки: кем играть и какой кнопкой что делать. Открываются с поляны и с паузы
//! и возвращают туда же. Мир под ними стоит.

mod input;
mod layout;
mod view;

use bevy::{prelude::*, state::state::PreviousState};

use crate::{
    art::skin::Skin,
    controls::{Action, Bindings, Input},
    state::GameState,
    synth::Sounds,
    ui::Choice,
};
use layout::Button;

/// Что должно прозвучать.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Sound {
    /// Полутонов вверх от «до».
    Bell(u8),
    Press,
    /// Глухой стук: эту кнопку назначить нельзя.
    Knock,
}

/// Состояние экрана. От рендера и звука не зависит.
#[derive(Resource, Debug)]
struct Settings {
    choice: Choice<Button>,
    /// Действие, для которого ждём новую кнопку.
    waiting: Option<Action>,
    /// Секунд с открытия.
    clock: f32,
    /// Куда вернуться.
    back: GameState,
}

impl Settings {
    fn new(back: GameState, skin: Skin) -> Self {
        Self {
            choice: Choice::new(Button::Hero(skin)),
            waiting: None,
            clock: 0.0,
            back,
        }
    }

    /// Выбирает кнопку. Правее — нота выше, левее — ниже. В строках то же по высоте.
    fn focus_on(&mut self, button: Button) -> Option<Sound> {
        let (from, to) = (self.choice.focus().center(), button.center());
        let is_higher = if from.x == to.x {
            to.y < from.y
        } else {
            to.x > from.x
        };
        self.choice.move_to(button, is_higher).map(Sound::Bell)
    }

    /// Новая кнопка для действия, которое её ждёт. Неподходящую не берёт и ждёт дальше.
    fn assign(&mut self, input: Input, bindings: &mut Bindings) -> Option<Sound> {
        let action = self.waiting?;
        if !bindings.bind(action, input) {
            return Some(Sound::Knock);
        }
        self.waiting = None;
        Some(Sound::Press)
    }
}

pub struct SettingsPlugin;

impl Plugin for SettingsPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Settings::new(GameState::Menu, Skin::default()))
            .init_resource::<Skin>()
            .init_resource::<Bindings>()
            .init_resource::<Sounds>()
            .add_plugins((input::InputPlugin, view::ViewPlugin))
            .add_systems(OnEnter(GameState::Settings), open)
            .add_systems(OnExit(GameState::Settings), close);
    }
}

/// Пауза, закрываясь, пускает время, поэтому здесь его надо остановить снова.
fn open(
    from: Option<Res<PreviousState<GameState>>>,
    skin: Res<Skin>,
    mut time: ResMut<Time<Virtual>>,
    mut settings: ResMut<Settings>,
) {
    let from = from.map_or(GameState::Menu, |state| *state.get());
    *settings = Settings::new(from, *skin);
    time.pause();
}

fn close(mut time: ResMut<Time<Virtual>>) {
    time.unpause();
}

#[cfg(test)]
mod tests;
