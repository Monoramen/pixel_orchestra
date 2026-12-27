//! Главный экран: вечерняя поляна, волшебник-дирижёр, звучащие буквы и кнопки.
//! План и другие экраны — в `docs/Menu.md`.

mod input;
mod layout;
mod scene;
mod view;

use bevy::prelude::*;

use crate::{
    items::Backpack,
    synth::{SOURCES, Sounds},
    ui::Choice,
};
pub use layout::STAGE_SHIFT;
use layout::{Button, LETTERS, MUSICIANS, Spot};

/// Ноты гаммы до мажор: на них звучат буквы.
const SCALE: [u8; 7] = [0, 2, 4, 5, 7, 9, 11];

/// Что должно прозвучать.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Sound {
    /// Полутонов вверх от «до».
    Bell(u8),
    /// Номер в `SOURCES`.
    Musician(usize),
    /// Нажали кнопку.
    Press,
}

/// Состояние поляны. От рендера и звука не зависит.
#[derive(Resource, Debug)]
struct Menu {
    choice: Choice<Button>,
    clock: f32,
    /// Сколько секунд назад тронули букву и музыканта.
    since_letter: [f32; LETTERS],
    since_musician: [f32; MUSICIANS.len()],
}

impl Default for Menu {
    fn default() -> Self {
        Self {
            choice: Choice::new(Button::Play),
            clock: 0.0,
            since_letter: [f32::INFINITY; LETTERS],
            since_musician: [f32::INFINITY; MUSICIANS.len()],
        }
    }
}

impl Menu {
    fn advance(&mut self, seconds: f32) {
        self.clock += seconds;
        let timers = self.since_letter.iter_mut();
        for timer in timers.chain(&mut self.since_musician) {
            *timer += seconds;
        }
    }

    /// Выбирает кнопку. Чем выше в списке, тем выше нота.
    fn focus_on(&mut self, button: Button) -> Option<Sound> {
        let is_higher = button.rect().min.y < self.choice.focus().rect().min.y;
        self.choice.move_to(button, is_higher).map(Sound::Bell)
    }

    fn press(&mut self, spot: Spot, backpack: &Backpack) -> Option<Sound> {
        match spot {
            Spot::Button(button) => {
                self.choice.press(button);
                Some(Sound::Press)
            }
            Spot::Letter(note) => {
                self.since_letter[note] = 0.0;
                Some(Sound::Bell(SCALE[note % SCALE.len()]))
            }
            // Силуэт молчит: источник ещё не найден.
            Spot::Musician(kind) => is_found(kind, backpack).then(|| {
                self.since_musician[kind] = 0.0;
                Sound::Musician(kind)
            }),
        }
    }
}

/// Нашли ли музыканта. Фонарь на поляне один за обе местности.
fn is_found(kind: usize, backpack: &Backpack) -> bool {
    let mut sources = SOURCES.iter().enumerate();
    sources.any(|(index, source)| source.icon == SOURCES[kind].icon && backpack.has_any(index))
}

pub struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Menu>()
            .init_resource::<Sounds>()
            .init_resource::<crate::art::skin::Skin>()
            .init_resource::<crate::camera::Screen>()
            .init_resource::<crate::settings::Tab>()
            .add_plugins((input::InputPlugin, view::ViewPlugin));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        art::{icons, pixels::with_silhouettes},
        settings::Tab,
        synth::Source,
        transition::Transition,
    };

    use crate::{
        art::GameArt,
        camera::{Screen, UI_SIZE, UiCamera},
        state::{GameState, StatePlugin},
        transition::TransitionPlugin,
        world::CurrentBiome,
    };
    use bevy::{state::app::StatesPlugin, window::PrimaryWindow};
    use bevy_seedling::prelude::Audio;

    /// Игра без окна и звука, открыта поляна.
    fn glade() -> App {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin::default(),
            StatesPlugin,
            StatePlugin,
        ))
        .init_asset::<Image>()
        .init_resource::<Time<Audio>>()
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<Backpack>()
        .init_resource::<CurrentBiome>();
        let icons = with_silhouettes(icons::sheet()).into_image();
        let icons = app.world_mut().resource_mut::<Assets<Image>>().add(icons);
        app.insert_resource(GameArt { icons, ..default() })
            .add_plugins((MenuPlugin, TransitionPlugin));
        let world = app.world_mut();
        world.spawn((UiCamera, Transform::default(), Visibility::default()));
        let resolution = UI_SIZE.into();
        world.spawn((
            PrimaryWindow,
            Window {
                resolution,
                ..default()
            },
        ));
        world
            .resource_mut::<NextState<GameState>>()
            .set(GameState::Menu);
        app.update();
        app
    }

    fn tap(app: &mut App, key: KeyCode) {
        let keys = |app: &mut App, change: fn(&mut ButtonInput<KeyCode>, KeyCode)| {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.clear();
            change(&mut keys, key);
            app.update();
        };
        keys(app, ButtonInput::press);
        keys(app, ButtonInput::release);
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.clear();
    }

    #[test]
    fn enter_opens_the_places_over_the_glade_and_escape_does_nothing() {
        let mut app = glade();
        let state = |app: &App| *app.world().resource::<State<GameState>>().get();
        tap(&mut app, KeyCode::Escape);
        assert!(!app.world().resource::<Transition>().is_running());
        assert_eq!(app.should_exit(), None);
        tap(&mut app, KeyCode::Enter);
        app.update();
        assert_eq!(state(&app), GameState::Places);
        let mut glade = app.world_mut().query::<&Visibility>();
        let is_shown = |visibility: &Visibility| *visibility == Visibility::Inherited;
        assert!(glade.iter(app.world()).any(is_shown));
    }

    #[test]
    fn heroes_and_settings_open_their_tabs_and_the_glade_stays_under_them() {
        let mut app = glade();
        tap(&mut app, KeyCode::ArrowDown);
        tap(&mut app, KeyCode::Enter);
        assert_eq!(*app.world().resource::<Tab>(), Tab::Hero);
        let mut app = glade();
        tap(&mut app, KeyCode::ArrowDown);
        tap(&mut app, KeyCode::ArrowDown);
        tap(&mut app, KeyCode::Enter);
        assert_eq!(*app.world().resource::<Tab>(), Tab::Graphics);
        app.update();
        let state = app.world().resource::<State<GameState>>();
        assert_eq!(*state.get(), GameState::Settings);
        let mut shown = app.world_mut().query::<(&Sprite, &Visibility)>();
        let is_shown =
            |(_, visibility): (&Sprite, &Visibility)| *visibility == Visibility::Inherited;
        assert!(shown.iter(app.world()).any(is_shown));
    }

    #[test]
    fn glade_fills_the_window_even_when_it_is_stretched_under_the_settings() {
        let mut app = glade();
        let resize = |app: &mut App, width, height| {
            let screen = Screen::new(UVec2::new(width, height), GameState::Menu);
            app.insert_resource(screen);
            app.update();
            let images = app.world().resource::<Assets<Image>>();
            let size = screen.area().size().as_uvec2();
            images.iter().any(|(_, image)| image.size() == size)
        };
        assert!(resize(&mut app, 1920, 1080));
        tap(&mut app, KeyCode::ArrowDown);
        tap(&mut app, KeyCode::Enter);
        app.update();
        let state = app.world().resource::<State<GameState>>();
        assert_eq!(*state.get(), GameState::Settings);
        assert!(resize(&mut app, 3440, 1440));
    }

    #[test]
    fn exit_closes_the_game() {
        let mut app = glade();
        for _ in 1..Button::ALL.len() {
            tap(&mut app, KeyCode::ArrowDown);
        }
        tap(&mut app, KeyCode::Enter);
        assert_eq!(app.should_exit(), Some(AppExit::Success));
    }

    const PLAY: Spot = Spot::Button(Button::Play);

    #[test]
    fn button_works_only_when_released_over_itself() {
        let mut menu = Menu::default();
        menu.press(PLAY, &Backpack::default());
        assert_eq!(menu.choice.release(None), None);
        menu.press(PLAY, &Backpack::default());
        assert_eq!(menu.choice.release(Some(Button::Exit)), None);
        menu.press(PLAY, &Backpack::default());
        assert_eq!(menu.choice.release(Some(Button::Play)), Some(Button::Play));
        assert_eq!(menu.choice.release(Some(Button::Play)), None);
    }

    #[test]
    fn moving_down_sounds_lower_than_moving_back() {
        let mut menu = Menu::default();
        let Some(Sound::Bell(down)) = menu.focus_on(Button::Exit) else {
            panic!("переход должен звучать");
        };
        assert_eq!(menu.focus_on(Button::Exit), None);
        let Some(Sound::Bell(up)) = menu.focus_on(Button::Play) else {
            panic!("переход должен звучать");
        };
        assert!(up > down);
    }

    #[test]
    fn letters_play_the_scale_and_only_found_musicians_answer() {
        let mut menu = Menu::default();
        let mut backpack = Backpack::default();
        let last = Spot::Letter(LETTERS - 1);
        assert_eq!(menu.press(last, &backpack), Some(Sound::Bell(11)));
        assert_eq!(menu.press(Spot::Musician(1), &backpack), None);
        backpack.add(1, 0);
        let answer = menu.press(Spot::Musician(1), &backpack);
        assert_eq!(answer, Some(Sound::Musician(1)));

        // Фонарь с пляжа зажигает общий фонарь поляны.
        let lantern = Source::find("lantern").unwrap();
        assert!(!is_found(lantern, &backpack));
        backpack.add(Source::find("sea_lantern").unwrap(), 0);
        assert!(is_found(lantern, &backpack));
    }
}
