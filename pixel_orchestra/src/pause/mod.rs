//! Пауза: мир замирает, музыка смолкает. Можно продолжить, уйти на поляну, сменить громкость,
//! вариант рисунка и героя.
//! План — в `docs/Menu.md`.

mod input;
mod layout;
mod view;

use bevy::prelude::*;
use bevy_seedling::prelude::{Audio, AudioTime};

use crate::{
    art::{skin::Skin, style::Style},
    controls::Bindings,
    sequencer::Sequencer,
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
    /// Глухой стук: дальше некуда.
    Knock,
}

/// Состояние окошка. От рендера и звука не зависит.
#[derive(Resource, Debug)]
struct Pause {
    choice: Choice<Button>,
    /// Секунд с открытия.
    clock: f32,
}

impl Default for Pause {
    fn default() -> Self {
        Self {
            choice: Choice::new(Button::Resume),
            clock: 0.0,
        }
    }
}

impl Pause {
    /// Выбирает кнопку. Правее — нота выше, левее — ниже.
    fn focus_on(&mut self, button: Button) -> Option<Sound> {
        let is_higher = button.center().x > self.choice.focus().center().x;
        self.choice.move_to(button, is_higher).map(Sound::Bell)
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

pub struct PausePlugin;

impl Plugin for PausePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Pause>()
            .init_resource::<Loudness>()
            .init_resource::<Style>()
            .init_resource::<Skin>()
            .init_resource::<Bindings>()
            .init_resource::<Sounds>()
            .init_resource::<Sequencer>()
            .add_plugins((input::InputPlugin, view::ViewPlugin))
            .add_systems(OnEnter(GameState::Paused), freeze)
            .add_systems(OnExit(GameState::Paused), unfreeze)
            // С поляны тоже возвращаются сюда: музыка ждёт, пока ребёнок не окажется в мире.
            .add_systems(OnEnter(GameState::Explore), resume_music);
    }
}

fn freeze(
    mut time: ResMut<Time<Virtual>>,
    mut pause: ResMut<Pause>,
    mut sequencer: ResMut<Sequencer>,
    mut sounds: ResMut<Sounds>,
) {
    *pause = Pause::default();
    time.pause();
    sequencer.interrupt();
    sounds.hush();
}

fn unfreeze(mut time: ResMut<Time<Virtual>>) {
    time.unpause();
}

fn resume_music(clock: Res<Time<Audio>>, mut sequencer: ResMut<Sequencer>) {
    sequencer.resume(clock.now().0);
}

#[cfg(test)]
mod tests;
