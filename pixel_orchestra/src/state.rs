use bevy::prelude::*;

/// Экран, на котором находится игра.
#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GameState {
    /// Готовим спрайты. Мир создаётся при выходе из этого состояния.
    #[default]
    Loading,
    /// Поляна с кнопками. Мир под ней уже загружен, но закрыт картинкой.
    Menu,
    /// Ребёнок гуляет по миру.
    Explore,
    /// Открыта музыкальная сетка, мир виден на фоне.
    Sequencer,
    /// Открыт прибор с ручками, мир виден на фоне.
    Groovebox,
    /// Мир замер под окошком паузы.
    Paused,
    /// Выбор героя и кнопок, поверх поляны или замершего мира.
    Settings,
}

/// Ребёнок в мире: гуляет или открыл сетку либо прибор. На паузе мир стоит.
pub fn in_world(state: Res<State<GameState>>) -> bool {
    !matches!(
        state.get(),
        GameState::Loading | GameState::Menu | GameState::Paused | GameState::Settings
    )
}

pub struct StatePlugin;

impl Plugin for StatePlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<GameState>();
    }
}
