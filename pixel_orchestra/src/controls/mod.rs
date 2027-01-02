//! Что какой кнопкой делается. Весь мир спрашивает [`Controls`] о действии, а не о клавише.
//! Меняют кнопки на экране настроек.

mod names;

use std::collections::BTreeMap;

use bevy::{ecs::system::SystemParam, prelude::*};
use serde::{Deserialize, Serialize};

pub use names::{key_label, pad_label};

use crate::{groovebox, minimap, sequencer, state::GameState, ui};

/// Отклонение стика, которое ещё не считается движением.
const STICK_DEAD_ZONE: f32 = 0.25;

/// Порядок — как на экране настроек.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Action {
    Up,
    Down,
    Left,
    Right,
    /// Разбудить, выкопать, срубить.
    Act,
    Jump,
    /// Присесть, пока держат.
    Crouch,
    /// Достать лютню и сыграть. Умеет только музыкант.
    Play,
    Grid,
    Groovebox,
    Map,
    /// Другой рисунок мира.
    Style,
    /// Другой герой.
    Skin,
    /// Боковая панель: трек, погода, скорость.
    Sidebar,
    /// Дорожки на прогулке: слушать все сразу и дозаписывать.
    Deck,
    /// Меню сочинителя: трек, тональность, темп, стиль.
    Studio,
}

/// Кнопка любого устройства.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    Key(KeyCode),
    Pad(GamepadButton),
}

impl Action {
    pub const COUNT: usize = 16;
    pub const ALL: [Self; Self::COUNT] = [
        Self::Up,
        Self::Down,
        Self::Left,
        Self::Right,
        Self::Act,
        Self::Jump,
        Self::Crouch,
        Self::Play,
        Self::Grid,
        Self::Groovebox,
        Self::Map,
        Self::Style,
        Self::Skin,
        Self::Sidebar,
        Self::Deck,
        Self::Studio,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Up => "Вверх",
            Self::Down => "Вниз",
            Self::Left => "Влево",
            Self::Right => "Вправо",
            Self::Act => "Действие",
            Self::Jump => "Прыжок",
            Self::Crouch => "Присесть",
            Self::Play => "Лютня",
            Self::Grid => "Сетка",
            Self::Groovebox => "Грувбокс",
            Self::Map => "Карта",
            Self::Style => "Рисунок",
            Self::Skin => "Герой",
            Self::Sidebar => "Панель",
            Self::Deck => "Дорожки",
            Self::Studio => "Сочинитель",
        }
    }

    /// Ходят на геймпаде стиком и крестовиной, их не переназначить.
    pub fn is_move(self) -> bool {
        matches!(self, Self::Up | Self::Down | Self::Left | Self::Right)
    }

    /// Клавиша, которая работает всегда, что бы ни назначили.
    fn spare_key(self) -> Option<KeyCode> {
        match self {
            Self::Up => Some(KeyCode::ArrowUp),
            Self::Down => Some(KeyCode::ArrowDown),
            Self::Left => Some(KeyCode::ArrowLeft),
            Self::Right => Some(KeyCode::ArrowRight),
            Self::Act => Some(KeyCode::Enter),
            _ => None,
        }
    }
}

/// Имена кнопок для файла настроек.
pub type Names = BTreeMap<Action, String>;

/// У каждого действия ровно одна своя клавиша, и двух одинаковых не бывает.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct Bindings {
    keys: [KeyCode; Action::COUNT],
    /// Кнопка геймпада есть не у всех действий.
    pads: [Option<GamepadButton>; Action::COUNT],
}

impl Default for Bindings {
    fn default() -> Self {
        use {GamepadButton as Pad, KeyCode as Key};
        Self {
            keys: Action::ALL.map(|action| match action {
                Action::Up => Key::KeyW,
                Action::Down => Key::KeyS,
                Action::Left => Key::KeyA,
                Action::Right => Key::KeyD,
                Action::Act => Key::KeyF,
                Action::Jump => Key::Space,
                Action::Crouch => Key::ControlLeft,
                Action::Play => Key::KeyL,
                Action::Grid => Key::Tab,
                Action::Groovebox => Key::KeyE,
                Action::Map => Key::KeyM,
                Action::Style => Key::KeyV,
                Action::Skin => Key::KeyC,
                Action::Sidebar => Key::KeyP,
                Action::Deck => Key::KeyT,
                Action::Studio => Key::KeyK,
            }),
            pads: Action::ALL.map(|action| match action {
                Action::Act => Some(Pad::South),
                Action::Jump => Some(Pad::East),
                Action::Crouch => Some(Pad::LeftThumb),
                Action::Play => Some(Pad::RightTrigger),
                Action::Grid => Some(Pad::North),
                Action::Groovebox => Some(Pad::West),
                Action::Map => Some(Pad::Select),
                _ => None,
            }),
        }
    }
}

impl Bindings {
    pub fn key(&self, action: Action) -> KeyCode {
        self.keys[action as usize]
    }

    pub fn pad(&self, action: Action) -> Option<GamepadButton> {
        self.pads[action as usize]
    }

    /// Назначает кнопку. Если она занята другим действием, то получает взамен прежнюю,
    /// поэтому без кнопки никто не остаётся. Возвращает `false`, если такую назначить нельзя.
    pub fn bind(&mut self, action: Action, input: Input) -> bool {
        let place = action as usize;
        match input {
            Input::Key(key) if key_label(key).is_some() => {
                if let Some(other) = self.keys.iter().position(|one| *one == key) {
                    self.keys.swap(place, other);
                }
                self.keys[place] = key;
                true
            }
            Input::Pad(button) if pad_label(button).is_some() && self.pads[place].is_some() => {
                if let Some(other) = self.pads.iter().position(|one| *one == Some(button)) {
                    self.pads.swap(place, other);
                }
                self.pads[place] = Some(button);
                true
            }
            _ => false,
        }
    }

    /// Клавиши и кнопки геймпада по именам.
    pub fn names(&self) -> (Names, Names) {
        let keys = Action::ALL.map(|action| (action, format!("{:?}", self.key(action))));
        let pads = Action::ALL
            .into_iter()
            .filter_map(|action| Some((action, format!("{:?}", self.pad(action)?))));
        (keys.into(), pads.collect())
    }

    /// Незнакомое имя пропускается, у действия остаётся обычная кнопка.
    pub fn from_names(keys: &Names, pads: &Names) -> Self {
        let mut bindings = Self::default();
        let keys = keys
            .iter()
            .filter_map(|(action, name)| Some((*action, Input::Key(names::key_from_name(name)?))));
        let pads = pads
            .iter()
            .filter_map(|(action, name)| Some((*action, Input::Pad(names::pad_from_name(name)?))));
        for (action, input) in keys.chain(pads) {
            bindings.bind(action, input);
        }
        bindings
    }
}

/// Занята ли кнопка на открытом экране своим делом. Тогда действие мира на ней молчит:
/// в приборе буква играет ноту, а не меняет героя.
fn is_busy(state: GameState, input: Input) -> bool {
    match state {
        GameState::Explore => false,
        GameState::Sequencer => ui::uses(input) || sequencer::uses(input),
        GameState::Groovebox => ui::uses(input) || groovebox::uses(input),
        // Клавишами ходьбы карту двигают.
        GameState::Map => minimap::uses(input),
        GameState::Loading
        | GameState::Menu
        | GameState::Places
        | GameState::Paused
        | GameState::Settings => ui::uses(input),
    }
}

/// Клавиатура и все геймпады вместе.
#[derive(SystemParam)]
pub struct Controls<'w, 's> {
    bindings: Res<'w, Bindings>,
    state: Res<'w, State<GameState>>,
    deck: Option<Res<'w, groovebox::Deck>>,
    keyboard: Res<'w, ButtonInput<KeyCode>>,
    gamepads: Query<'w, 's, &'static Gamepad>,
}

impl Controls<'_, '_> {
    pub fn just_pressed(&self, action: Action) -> bool {
        self.any(
            action,
            |key| self.keyboard.just_pressed(key),
            Gamepad::just_pressed,
        )
    }

    pub fn is_pressed(&self, action: Action) -> bool {
        self.any(action, |key| self.keyboard.pressed(key), Gamepad::pressed)
    }

    /// `Esc` или `Start`: закрыть то, что открыто. Не переназначается, поэтому выход есть всегда.
    pub fn back_pressed(&self) -> bool {
        let mut pads = self.gamepads.iter();
        self.keyboard.just_pressed(KeyCode::Escape)
            || pads.any(|pad| pad.just_pressed(GamepadButton::Start))
    }

    /// Куда идти, ось Y вверх. Длина не больше 1, поэтому по диагонали герой идёт не быстрее.
    pub fn direction(&self) -> Vec2 {
        let axis =
            |minus, plus| f32::from(self.is_pressed(plus)) - f32::from(self.is_pressed(minus));
        let mut direction = Vec2::new(
            axis(Action::Left, Action::Right),
            axis(Action::Down, Action::Up),
        );
        for gamepad in &self.gamepads {
            let stick = gamepad.left_stick();
            if stick.length() > STICK_DEAD_ZONE {
                direction += stick;
            }
            direction += gamepad.dpad();
        }
        direction.clamp_length_max(1.0)
    }

    fn any(
        &self,
        action: Action,
        on_key: impl Fn(KeyCode) -> bool,
        on_pad: impl Fn(&Gamepad, GamepadButton) -> bool,
    ) -> bool {
        let state = *self.state.get();
        // Своей клавишей дорожки закрываются, даже если на неё назначили букву пианино.
        let on_deck = |input| {
            state == GameState::Explore
                && action != Action::Deck
                && self.deck.as_ref().is_some_and(|deck| deck.uses(input))
        };
        let is_free = |input| !is_busy(state, input) && !on_deck(input);
        let key = self.bindings.key(action);
        let pad = self.bindings.pad(action);
        action.spare_key().is_some_and(&on_key)
            || (is_free(Input::Key(key)) && on_key(key))
            || pad.is_some_and(|button| {
                is_free(Input::Pad(button))
                    && self.gamepads.iter().any(|gamepad| on_pad(gamepad, button))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(key: KeyCode) -> Input {
        Input::Key(key)
    }

    #[test]
    fn every_action_starts_with_its_own_button() {
        let bindings = Bindings::default();
        for (index, action) in Action::ALL.into_iter().enumerate() {
            assert_eq!(action as usize, index);
            assert!(key_label(bindings.key(action)).is_some());
            assert!(
                bindings
                    .pad(action)
                    .is_none_or(|pad| pad_label(pad).is_some())
            );
            for other in &Action::ALL[index + 1..] {
                assert_ne!(bindings.key(action), bindings.key(*other));
            }
        }
    }

    #[test]
    fn busy_button_is_swapped_and_nobody_is_left_without_one() {
        let mut bindings = Bindings::default();
        assert!(bindings.bind(Action::Jump, key(KeyCode::KeyF)));
        assert_eq!(bindings.key(Action::Jump), KeyCode::KeyF);
        assert_eq!(bindings.key(Action::Act), KeyCode::Space);
        assert!(bindings.bind(Action::Jump, key(KeyCode::KeyJ)));
        assert_eq!(bindings.key(Action::Jump), KeyCode::KeyJ);

        assert!(bindings.bind(Action::Jump, Input::Pad(GamepadButton::South)));
        assert_eq!(bindings.pad(Action::Act), Some(GamepadButton::East));
        // Та же самая кнопка ничего не портит.
        let before = bindings.clone();
        assert!(bindings.bind(Action::Jump, key(KeyCode::KeyJ)));
        assert_eq!(bindings, before);
    }

    #[test]
    fn buttons_of_menus_and_sticks_cannot_be_taken() {
        let mut bindings = Bindings::default();
        let refused = [
            (Action::Jump, key(KeyCode::Escape)),
            (Action::Jump, key(KeyCode::Enter)),
            (Action::Jump, key(KeyCode::ArrowUp)),
            (Action::Jump, Input::Pad(GamepadButton::Start)),
            (Action::Jump, Input::Pad(GamepadButton::DPadUp)),
            (Action::Up, Input::Pad(GamepadButton::South)),
            (Action::Skin, Input::Pad(GamepadButton::South)),
        ];
        for (action, input) in refused {
            assert!(!bindings.bind(action, input), "{input:?}");
        }
        assert_eq!(bindings, Bindings::default());
    }

    #[test]
    fn names_keep_everything_and_broken_ones_are_skipped() {
        let mut bindings = Bindings::default();
        // Перестановка по кругу: каждая клавиша занята чужим действием.
        bindings.bind(Action::Up, key(KeyCode::KeyS));
        bindings.bind(Action::Down, key(KeyCode::KeyA));
        bindings.bind(Action::Skin, key(KeyCode::Numpad5));
        bindings.bind(Action::Map, Input::Pad(GamepadButton::South));
        let (mut keys, pads) = bindings.names();
        assert_eq!(Bindings::from_names(&keys, &pads), bindings);

        keys.insert(Action::Skin, "Escape".into());
        let read = Bindings::from_names(&keys, &pads);
        assert_eq!(read.key(Action::Skin), KeyCode::KeyC);
        assert_eq!(read.key(Action::Up), KeyCode::KeyS);
    }

    #[test]
    fn open_screen_keeps_its_own_buttons() {
        let note = key(KeyCode::KeyC);
        assert!(is_busy(GameState::Groovebox, note));
        assert!(!is_busy(GameState::Explore, note) && !is_busy(GameState::Menu, note));
        assert!(is_busy(GameState::Paused, key(KeyCode::Space)));
        assert!(is_busy(GameState::Sequencer, key(KeyCode::KeyQ)));
        // Обычные клавиши сетки и прибора закрывают их.
        let bindings = Bindings::default();
        for state in [GameState::Sequencer, GameState::Groovebox] {
            for action in [Action::Grid, Action::Groovebox] {
                assert!(!is_busy(state, key(bindings.key(action))));
                assert!(!is_busy(state, Input::Pad(bindings.pad(action).unwrap())));
            }
        }
    }
}
