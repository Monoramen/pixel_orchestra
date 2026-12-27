//! Выбор и нажатие кнопок: одинаковы на поляне и на паузе.

use bevy::{ecs::system::SystemParam, prelude::*};

use super::Look;
use crate::{controls::Input, synth::Sounds};

/// Полутоны вверх от «до». По пентатонике ходит выбор кнопок, поэтому любая последовательность складная.
pub const PENTATONIC: [u8; 10] = [0, 2, 4, 7, 9, 12, 14, 16, 19, 21];
/// Нажатие звучит созвучием: полутоны вверх от «до» и задержка в секундах.
const CONFIRM: [(u8, f64); 2] = [(0, 0.0), (7, 0.05)];
const FIRST_NOTE: usize = 2;
const CONFIRM_KEYS: [KeyCode; 2] = [KeyCode::Space, KeyCode::Enter];
const CONFIRM_PAD: GamepadButton = GamepadButton::South;

/// Кнопки, которыми ходят по экранам и нажимают. Действия мира на них там молчат.
pub fn uses(input: Input) -> bool {
    use {GamepadButton as Pad, KeyCode as Key};
    match input {
        Input::Key(key) => {
            CONFIRM_KEYS.contains(&key)
                || matches!(key, Key::KeyW | Key::KeyA | Key::KeyS | Key::KeyD)
        }
        Input::Pad(button) => button == CONFIRM_PAD || button == Pad::Start,
    }
}

/// Кнопку нажали: до и соль почти вместе.
pub fn confirm(sounds: &mut Sounds) {
    for (semitones, delay) in CONFIRM {
        sounds.ring(semitones, delay);
    }
}

/// Какая кнопка выбрана и какая нажата. От рендера и звука не зависит.
#[derive(Debug)]
pub struct Choice<B> {
    focus: B,
    pressed: Option<B>,
    /// Место в пентатонике.
    note: usize,
}

impl<B: Copy + PartialEq> Choice<B> {
    pub fn new(focus: B) -> Self {
        Self {
            focus,
            pressed: None,
            note: FIRST_NOTE,
        }
    }

    pub fn focus(&self) -> B {
        self.focus
    }

    pub fn pressed(&self) -> Option<B> {
        self.pressed
    }

    /// Выбирает кнопку. Возвращает ноту, если выбор сменился: на шаг выше прежней или ниже.
    pub fn move_to(&mut self, button: B, is_higher: bool) -> Option<u8> {
        if button == self.focus || self.pressed.is_some() {
            return None;
        }
        self.note = if is_higher {
            (self.note + 1).min(PENTATONIC.len() - 1)
        } else {
            self.note.saturating_sub(1)
        };
        self.focus = button;
        Some(PENTATONIC[self.note])
    }

    pub fn press(&mut self, button: B) {
        self.focus = button;
        self.pressed = Some(button);
    }

    /// Отпустили кнопку. Срабатывает, только если палец остался на ней же.
    pub fn release(&mut self, over: Option<B>) -> Option<B> {
        self.pressed.take().filter(|button| over == Some(*button))
    }

    /// `clock` — секунды: от них поворачивается кольцо выбранной кнопки.
    pub fn look(&self, button: B, clock: f32) -> Look {
        if self.pressed == Some(button) {
            Look::Pressed
        } else if self.focus == button {
            Look::Selected { turn: clock * 0.4 }
        } else {
            Look::Rest
        }
    }
}

/// Клавиатура и геймпад для экранов с кнопками.
#[derive(SystemParam)]
pub struct MenuKeys<'w, 's> {
    keyboard: Res<'w, ButtonInput<KeyCode>>,
    gamepads: Query<'w, 's, &'static Gamepad>,
}

impl MenuKeys<'_, '_> {
    /// Куда перейти: вправо и вниз со знаком плюс.
    pub fn direction(&self) -> Option<IVec2> {
        use {GamepadButton as Pad, KeyCode as Key};
        let moves = [
            ([Key::ArrowLeft, Key::KeyA], Pad::DPadLeft, IVec2::NEG_X),
            ([Key::ArrowRight, Key::KeyD], Pad::DPadRight, IVec2::X),
            ([Key::ArrowUp, Key::KeyW], Pad::DPadUp, IVec2::NEG_Y),
            ([Key::ArrowDown, Key::KeyS], Pad::DPadDown, IVec2::Y),
        ];
        let mut moves = moves.into_iter();
        moves
            .find(|(keys, button, _)| self.just_pressed(*keys, *button))
            .map(|(.., direction)| direction)
    }

    pub fn just_pressed<const N: usize>(&self, keys: [KeyCode; N], button: GamepadButton) -> bool {
        self.keyboard.any_just_pressed(keys)
            || self.gamepads.iter().any(|pad| pad.just_pressed(button))
    }

    /// `Esc` или `Start`: на шаг назад.
    pub fn back_pressed(&self) -> bool {
        self.just_pressed([KeyCode::Escape], GamepadButton::Start)
    }

    /// Что нажали только что, на любом устройстве.
    pub fn any_just_pressed(&self) -> Option<Input> {
        let mut keys = self.keyboard.get_just_pressed();
        let on_pad = |pad: &Gamepad| pad.get_just_pressed().next().copied();
        keys.next()
            .map(|key| Input::Key(*key))
            .or_else(|| self.gamepads.iter().find_map(on_pad).map(Input::Pad))
    }

    pub fn confirm_pressed(&self) -> bool {
        self.just_pressed(CONFIRM_KEYS, CONFIRM_PAD)
    }

    pub fn confirm_released(&self) -> bool {
        let mut pads = self.gamepads.iter();
        self.keyboard.any_just_released(CONFIRM_KEYS)
            || pads.any(|pad| pad.just_released(CONFIRM_PAD))
    }
}
