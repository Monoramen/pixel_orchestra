//! Пауза: мир замирает, музыка смолкает. Можно продолжить, открыть настройки,
//! уйти на поляну или выйти из игры.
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
    settings::Tab,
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
}

/// Состояние окошка. От рендера и звука не зависит.
#[derive(Resource, Debug)]
struct Pause {
    choice: Choice<Button>,
    /// Вместо списка вопрос: выйти ли из игры.
    is_asking: bool,
    /// Секунд с открытия.
    clock: f32,
}

impl Default for Pause {
    fn default() -> Self {
        Self {
            choice: Choice::new(Button::Resume),
            is_asking: false,
            clock: 0.0,
        }
    }
}

impl Pause {
    /// Выбирает кнопку. Чем выше в списке, тем выше нота.
    fn focus_on(&mut self, button: Button) -> Option<Sound> {
        let is_higher = button.rect().min.y < self.choice.focus().rect().min.y;
        self.choice.move_to(button, is_higher).map(Sound::Bell)
    }

    /// Открывает вопрос о выходе или возвращает список.
    fn ask(&mut self, is_asking: bool) {
        self.is_asking = is_asking;
        // Сначала выбран ответ, который ничего не портит.
        self.choice = Choice::new(if is_asking {
            Button::Stay
        } else {
            Button::Exit
        });
    }
}

pub struct PausePlugin;

impl Plugin for PausePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Pause>()
            .init_resource::<Style>()
            .init_resource::<Skin>()
            .init_resource::<Bindings>()
            .init_resource::<Tab>()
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
