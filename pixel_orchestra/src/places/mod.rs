//! Выбор прогулки: открывается с главного экрана кнопкой «играть». Карточки стоят рядом:
//! свободная прогулка по усадьбе в Рамони и «Вечерние окна».
//!
//! Мир выбранной локации загружен ещё под главным экраном, поэтому круг света открывает его сразу.
//! Второй локации, кроме карточки в `layout`, понадобится и загрузка мира после выбора.

mod input;
mod layout;
mod view;

use bevy::prelude::*;

use crate::{
    scene::Walk, state::GameState, synth::Sounds, transition::Transition, ui::Choice,
    world::Location,
};
use layout::{Button, Cards};

/// Что должно прозвучать.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Sound {
    /// Полутонов вверх от «до».
    Bell(u8),
    Press,
    /// Три ноты вверх: пора в путь.
    Fanfare,
}

/// Состояние окошка. От рендера и звука не зависит.
#[derive(Resource, Debug)]
struct Places {
    choice: Choice<Button>,
    cards: Cards,
    /// Секунд с открытия.
    clock: f32,
}

impl Default for Places {
    fn default() -> Self {
        Self {
            choice: Choice::new(Button::Go(Location::ALL[0])),
            cards: Cards::default(),
            clock: 0.0,
        }
    }
}

impl Places {
    /// Выбирает кнопку. Чем выше она на экране, тем выше нота.
    fn focus_on(&mut self, button: Button) -> Option<Sound> {
        let is_higher = button.rect(self.cards).min.y < self.choice.focus().rect(self.cards).min.y;
        self.choice.move_to(button, is_higher).map(Sound::Bell)
    }
}

pub struct PlacesPlugin;

impl Plugin for PlacesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Places>()
            .init_resource::<Sounds>()
            .init_resource::<Transition>()
            .add_plugins((input::InputPlugin, view::ViewPlugin))
            .add_systems(OnEnter(GameState::Places), open);
    }
}

fn open(mut places: ResMut<Places>, walk: Option<Res<Walk>>) {
    *places = Places::default();
    if let Some(walk) = walk {
        places.cards = Cards::Walk {
            saved: walk.has_save(),
        };
    }
}

#[cfg(test)]
mod tests {
    use bevy::{state::app::StatesPlugin, window::PrimaryWindow};

    use super::*;
    use crate::{
        camera::{UI_SIZE, UiCamera},
        state::StatePlugin,
        transition::TransitionPlugin,
    };

    /// Игра без окна и звука, открыт выбор локации.
    fn opened() -> App {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin::default(),
            StatesPlugin,
            StatePlugin,
        ))
        .init_asset::<Image>()
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .add_plugins((PlacesPlugin, TransitionPlugin));
        let world = app.world_mut();
        world.spawn((UiCamera, Transform::default(), Visibility::default()));
        world.spawn((
            PrimaryWindow,
            Window {
                resolution: UI_SIZE.into(),
                ..default()
            },
        ));
        for state in [GameState::Menu, GameState::Places] {
            let mut next = app.world_mut().resource_mut::<NextState<GameState>>();
            next.set(state);
            app.update();
        }
        app
    }

    fn tap(app: &mut App, key: KeyCode) {
        for change in [ButtonInput::press, ButtonInput::release] {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.clear();
            change(&mut keys, key);
            app.update();
        }
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.clear();
    }

    fn state(app: &App) -> GameState {
        *app.world().resource::<State<GameState>>().get()
    }

    #[test]
    fn enter_leads_to_the_estate_through_the_circle() {
        let mut app = opened();
        tap(&mut app, KeyCode::Enter);
        assert!(app.world().resource::<Transition>().is_running());
        // Пока круг закрывается, назад уже нельзя.
        tap(&mut app, KeyCode::Escape);
        let start = std::time::Instant::now();
        while state(&app) == GameState::Places && start.elapsed().as_secs() < 5 {
            app.update();
        }
        assert_eq!(state(&app), GameState::Explore);
    }

    #[test]
    fn escape_and_the_cross_return_to_the_main_screen() {
        let mut app = opened();
        tap(&mut app, KeyCode::Escape);
        app.update();
        assert_eq!(state(&app), GameState::Menu);

        let mut app = opened();
        tap(&mut app, KeyCode::ArrowUp);
        tap(&mut app, KeyCode::Enter);
        app.update();
        assert_eq!(state(&app), GameState::Menu);
        assert!(!app.world().resource::<Transition>().is_running());
    }
}
