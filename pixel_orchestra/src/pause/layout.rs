//! Где в окошке паузы лежат кнопки. Начало координат — левый верхний угол.

use bevy::math::{IRect, IVec2};

use crate::ui::{contains, nearest, rect};

pub const PANEL: IRect = rect(70, 16, 180, 138);
/// Середина и верх заголовка.
pub const TITLE: IVec2 = IVec2::new(160, 26);
/// Середина и верх двух строк под вопросом.
pub const NOTE: IVec2 = IVec2::new(160, 58);
pub const NOTE_PITCH: i32 = 10;

const LIST: IVec2 = IVec2::new(88, 44);
const PLANK: IVec2 = IVec2::new(144, 18);
const PLANK_PITCH: i32 = 21;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Resume,
    Settings,
    Controls,
    /// На поляну.
    Home,
    Exit,
    /// Ответы на вопрос, выйти ли из игры.
    Stay,
    Leave,
}

impl Button {
    /// В браузере выходить некуда.
    const MENU: &[Self] = if cfg!(target_arch = "wasm32") {
        &[Self::Resume, Self::Settings, Self::Controls, Self::Home]
    } else {
        &[
            Self::Resume,
            Self::Settings,
            Self::Controls,
            Self::Home,
            Self::Exit,
        ]
    };

    /// Кнопки на экране. `is_asking` — вместо списка вопрос.
    pub fn shown(is_asking: bool) -> &'static [Self] {
        if is_asking {
            &[Self::Stay, Self::Leave]
        } else {
            Self::MENU
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Resume => "ПРОДОЛЖИТЬ",
            Self::Settings => "НАСТРОЙКИ",
            Self::Controls => "УПРАВЛЕНИЕ",
            Self::Home => "В ГЛАВНОЕ МЕНЮ",
            Self::Exit => "ВЫЙТИ ИЗ ИГРЫ",
            Self::Stay => "ОСТАТЬСЯ",
            Self::Leave => "ВЫЙТИ",
        }
    }

    pub fn rect(self) -> IRect {
        let row = match self {
            Self::Resume => 0,
            Self::Settings => 1,
            Self::Controls | Self::Stay => 2,
            Self::Home | Self::Leave => 3,
            Self::Exit => 4,
        };
        rect(LIST.x, LIST.y + PLANK_PITCH * row, PLANK.x, PLANK.y)
    }

    pub fn at(point: IVec2, is_asking: bool) -> Option<Self> {
        let mut buttons = Self::shown(is_asking).iter().copied();
        buttons.find(|button| contains(button.rect(), point))
    }

    /// Соседняя кнопка для стрелок и геймпада.
    pub fn neighbor(self, direction: IVec2, is_asking: bool) -> Self {
        let buttons = Self::shown(is_asking).iter();
        let buttons = buttons.map(|button| (*button, button.rect()));
        nearest(self.rect(), direction, buttons).unwrap_or(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::{ICON_ROOM, big_width};

    #[test]
    fn buttons_fit_the_panel_and_do_not_overlap() {
        for is_asking in [false, true] {
            let buttons = Button::shown(is_asking);
            for (index, button) in buttons.iter().enumerate() {
                let place = button.rect();
                assert!(contains(PANEL, place.min) && contains(PANEL, place.max - 1));
                assert_eq!(Button::at(place.center(), is_asking), Some(*button));
                assert!(big_width(button.name()) <= PLANK.x - ICON_ROOM - 4);
                for other in &buttons[index + 1..] {
                    assert!(place.intersect(other.rect()).is_empty());
                }
            }
        }
    }

    #[test]
    fn arrows_walk_the_list_and_stop_at_its_ends() {
        for is_asking in [false, true] {
            let buttons = Button::shown(is_asking);
            for pair in buttons.windows(2) {
                assert_eq!(pair[0].neighbor(IVec2::Y, is_asking), pair[1]);
                assert_eq!(pair[1].neighbor(IVec2::NEG_Y, is_asking), pair[0]);
            }
            let last = buttons[buttons.len() - 1];
            assert_eq!(last.neighbor(IVec2::Y, is_asking), last);
            assert_eq!(last.neighbor(IVec2::X, is_asking), last);
        }
    }
}
