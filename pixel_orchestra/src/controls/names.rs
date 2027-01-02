//! Клавиши и кнопки геймпада, которые можно назначить, и надписи на них. Без ECS.
//! `Esc`, `Enter`, стрелки, крестовины и `Start` здесь нет: они работают всегда и не меняются.

use bevy::prelude::{GamepadButton, KeyCode};

/// Клавиша и надпись. Буквы — по месту на клавиатуре, раскладка на них не влияет.
const KEYS: [(KeyCode, &str); 63] = {
    use KeyCode::*;
    [
        (KeyA, "A"),
        (KeyB, "B"),
        (KeyC, "C"),
        (KeyD, "D"),
        (KeyE, "E"),
        (KeyF, "F"),
        (KeyG, "G"),
        (KeyH, "H"),
        (KeyI, "I"),
        (KeyJ, "J"),
        (KeyK, "K"),
        (KeyL, "L"),
        (KeyM, "M"),
        (KeyN, "N"),
        (KeyO, "O"),
        (KeyP, "P"),
        (KeyQ, "Q"),
        (KeyR, "R"),
        (KeyS, "S"),
        (KeyT, "T"),
        (KeyU, "U"),
        (KeyV, "V"),
        (KeyW, "W"),
        (KeyX, "X"),
        (KeyY, "Y"),
        (KeyZ, "Z"),
        (Digit0, "0"),
        (Digit1, "1"),
        (Digit2, "2"),
        (Digit3, "3"),
        (Digit4, "4"),
        (Digit5, "5"),
        (Digit6, "6"),
        (Digit7, "7"),
        (Digit8, "8"),
        (Digit9, "9"),
        (Numpad0, "NUM 0"),
        (Numpad1, "NUM 1"),
        (Numpad2, "NUM 2"),
        (Numpad3, "NUM 3"),
        (Numpad4, "NUM 4"),
        (Numpad5, "NUM 5"),
        (Numpad6, "NUM 6"),
        (Numpad7, "NUM 7"),
        (Numpad8, "NUM 8"),
        (Numpad9, "NUM 9"),
        (Space, "Пробел"),
        (Tab, "TAB"),
        (ShiftLeft, "L SHIFT"),
        (ShiftRight, "R SHIFT"),
        (ControlLeft, "L CTRL"),
        (ControlRight, "R CTRL"),
        (Minus, "-"),
        (Equal, "="),
        (BracketLeft, "["),
        (BracketRight, "]"),
        (Backslash, "\\"),
        (Semicolon, ";"),
        (Quote, "'"),
        (Backquote, "`"),
        (Comma, ","),
        (Period, "."),
        (Slash, "/"),
    ]
};

const PADS: [(GamepadButton, &str); 11] = {
    use GamepadButton::*;
    [
        (South, "A"),
        (East, "B"),
        (West, "X"),
        (North, "Y"),
        (LeftTrigger, "LB"),
        (RightTrigger, "RB"),
        (LeftTrigger2, "LT"),
        (RightTrigger2, "RT"),
        (LeftThumb, "L3"),
        (RightThumb, "R3"),
        (Select, "SELECT"),
    ]
};

/// Надпись на клавише. `None`, если её нельзя назначить.
pub fn key_label(key: KeyCode) -> Option<&'static str> {
    let mut keys = KEYS.into_iter();
    keys.find(|(one, _)| *one == key).map(|(_, label)| label)
}

pub fn pad_label(button: GamepadButton) -> Option<&'static str> {
    let mut pads = PADS.into_iter();
    pads.find(|(one, _)| *one == button).map(|(_, label)| label)
}

/// Клавиша по имени из файла настроек: `KeyW`, `Space`.
pub fn key_from_name(name: &str) -> Option<KeyCode> {
    let mut keys = KEYS.into_iter().map(|(key, _)| key);
    keys.find(|key| format!("{key:?}") == name)
}

pub fn pad_from_name(name: &str) -> Option<GamepadButton> {
    let mut pads = PADS.into_iter().map(|(button, _)| button);
    pads.find(|button| format!("{button:?}") == name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::font;

    #[test]
    fn labels_are_different_and_the_font_knows_them() {
        let keys: Vec<_> = KEYS.iter().map(|(_, label)| *label).collect();
        let pads: Vec<_> = PADS.iter().map(|(_, label)| *label).collect();
        for labels in [keys, pads] {
            for (index, label) in labels.iter().enumerate() {
                assert!(label.chars().all(font::is_known), "{label}");
                assert!(!labels[index + 1..].contains(label), "{label}");
            }
        }
    }

    #[test]
    fn names_lead_back_to_the_same_buttons() {
        for (key, _) in KEYS {
            assert_eq!(key_from_name(&format!("{key:?}")), Some(key));
        }
        for (button, _) in PADS {
            assert_eq!(pad_from_name(&format!("{button:?}")), Some(button));
        }
        assert_eq!(key_from_name("Escape"), None);
    }
}
