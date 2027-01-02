//! Настройки по вкладкам: персонажи, графика и звук, сочинитель, управление. Открываются с главного экрана и с паузы
//! и возвращают туда же. Мир под ними стоит.

mod input;
mod layout;
mod view;
mod wish;

use bevy::{prelude::*, state::state::PreviousState};

use crate::{
    art::{skin::Skin, style::Style},
    camera::FullScreen,
    controls::{Action, Bindings, Input},
    song::ramon::composer::Wishes,
    state::GameState,
    synth::{Loudness, Sounds},
    ui::{Choice, PENTATONIC},
};
use layout::Button;

/// Что должно прозвучать.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Sound {
    /// Полутонов вверх от «до».
    Bell(u8),
    Press,
    /// Глухой стук: эту кнопку назначить нельзя или громче уже некуда.
    Knock,
}

/// Открытая вкладка. Кто открывает настройки, выбирает её заранее.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    Hero,
    #[default]
    Graphics,
    Composer,
    Controls,
}

impl Tab {
    const ALL: [Self; 4] = [Self::Hero, Self::Graphics, Self::Composer, Self::Controls];

    fn name(self) -> &'static str {
        match self {
            Self::Hero => "Персонажи",
            Self::Graphics => "Графика и звук",
            Self::Composer => "Сочинитель",
            Self::Controls => "Управление",
        }
    }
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
    fn new(back: GameState, tab: Tab, skin: Skin) -> Self {
        let focus = match tab {
            Tab::Hero => Button::Hero(skin),
            tab => Button::Tab(tab),
        };
        Self {
            choice: Choice::new(focus),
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

/// Ставит ступень громкости. Чем громче, тем выше нота, и слышна уже новая громкость.
fn set_level(loudness: &mut Loudness, level: usize) -> Option<Sound> {
    loudness
        .set(level)
        .then(|| Sound::Bell(PENTATONIC[loudness.level()]))
}

/// Громче или тише на ступень.
fn change_level(loudness: &mut Loudness, louder: bool) -> Sound {
    let level = loudness.level();
    let wanted = if louder {
        level + 1
    } else {
        level.saturating_sub(1)
    };
    set_level(loudness, wanted).unwrap_or(Sound::Knock)
}

pub struct SettingsPlugin;

impl Plugin for SettingsPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Settings::new(
            GameState::Menu,
            Tab::default(),
            Skin::default(),
        ))
        .init_resource::<Tab>()
        .init_resource::<Skin>()
        .init_resource::<Style>()
        .init_resource::<Loudness>()
        .init_resource::<FullScreen>()
        .init_resource::<Bindings>()
        .init_resource::<Wishes>()
        .init_resource::<Sounds>()
        .add_plugins((input::InputPlugin, view::ViewPlugin))
        .add_systems(OnEnter(GameState::Settings), open)
        .add_systems(OnExit(GameState::Settings), close);
    }
}

/// Пауза, закрываясь, пускает время, поэтому здесь его надо остановить снова.
fn open(
    from: Option<Res<PreviousState<GameState>>>,
    tab: Res<Tab>,
    skin: Res<Skin>,
    mut time: ResMut<Time<Virtual>>,
    mut settings: ResMut<Settings>,
) {
    let from = from.map_or(GameState::Menu, |state| *state.get());
    *settings = Settings::new(from, *tab, *skin);
    time.pause();
}

fn close(mut time: ResMut<Time<Virtual>>) {
    time.unpause();
}

#[cfg(test)]
mod tests;
