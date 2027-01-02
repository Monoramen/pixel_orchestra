//! Где в окошке паузы лежат кнопки. Начало координат — левый верхний угол.

use bevy::math::{IRect, IVec2};

use crate::ui::{HEAD, close_rect, contains, nearest, rect};

const WIDTH: i32 = 148;
const PLANK: IVec2 = IVec2::new(WIDTH - 20, 17);
const PLANK_PITCH: i32 = 20;
/// Ответы на вопрос стоят рядом.
const ANSWER: IVec2 = IVec2::new(76, 17);
/// Окошко с вопросом шире: его заголовок длиннее.
const ASKING_WIDTH: i32 = 178;
/// Верх двух строк под вопросом, от верха окошка.
pub const NOTE: i32 = HEAD + 7;
pub const NOTE_PITCH: i32 = 11;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Resume,
    Settings,
    /// На главный экран.
    Home,
    Exit,
    /// Ответы на вопрос, выйти ли из игры.
    Stay,
    Leave,
    /// Крестик в углу окошка.
    Close,
}

/// Что сейчас в окошке.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    /// Список.
    Menu,
    /// Вопрос, выйти ли из игры.
    Asking,
}

impl Page {
    /// Кнопки списка сверху вниз или ответы слева направо.
    fn planks(self) -> Vec<Button> {
        if self == Self::Asking {
            return vec![Button::Stay, Button::Leave];
        }
        let mut planks = vec![Button::Resume, Button::Settings, Button::Home];
        // В браузере выходить некуда.
        if !cfg!(target_arch = "wasm32") {
            planks.push(Button::Exit);
        }
        planks
    }

    pub fn shown(self) -> Vec<Button> {
        let mut buttons = self.planks();
        buttons.push(Button::Close);
        buttons
    }

    pub fn window(self) -> IRect {
        let (width, inside) = match self {
            Self::Asking => (ASKING_WIDTH, 54),
            Self::Menu => (WIDTH, 4 + PLANK_PITCH * self.planks().len() as i32),
        };
        let height = HEAD + inside + 8;
        rect(160 - width / 2, 90 - height / 2, width, height)
    }

    pub fn rect(self, button: Button) -> IRect {
        let window = self.window();
        if button == Button::Close {
            return close_rect(window);
        }
        let planks = self.planks();
        let index = planks.iter().position(|one| *one == button).unwrap_or(0) as i32;
        let (at, size) = match self {
            Self::Asking => (IVec2::new((ANSWER.x + 6) * index, 32), ANSWER),
            Self::Menu => (IVec2::new(0, 4 + PLANK_PITCH * index), PLANK),
        };
        let corner = window.min + IVec2::new(10, HEAD) + at;
        IRect::from_corners(corner, corner + size)
    }

    pub fn at(self, point: IVec2) -> Option<Button> {
        let mut buttons = self.shown().into_iter();
        buttons.find(|button| contains(self.rect(*button), point))
    }

    /// Соседняя кнопка для стрелок и геймпада.
    pub fn neighbor(self, from: Button, direction: IVec2) -> Button {
        let buttons = self.shown().into_iter();
        let buttons = buttons.map(|button| (button, self.rect(button)));
        nearest(self.rect(from), direction, buttons).unwrap_or(from)
    }
}

impl Button {
    pub fn name(self) -> &'static str {
        match self {
            Self::Resume => "Продолжить",
            Self::Settings => "Настройки",
            Self::Home => "В главное меню",
            Self::Exit => "Выйти из игры",
            Self::Stay => "Остаться",
            Self::Leave => "Выйти",
            Self::Close => "Закрыть",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::big_width;

    const PAGES: [Page; 2] = [Page::Menu, Page::Asking];

    #[test]
    fn buttons_fit_the_window_and_do_not_overlap() {
        for page in PAGES {
            let (window, screen) = (page.window(), rect(0, 0, 320, 180));
            assert!(contains(screen, window.min) && contains(screen, window.max - 1));
            let buttons = page.shown();
            for (index, button) in buttons.iter().enumerate() {
                let place = page.rect(*button);
                assert!(contains(window, place.min) && contains(window, place.max - 4));
                assert_eq!(page.at(place.center()), Some(*button));
                if *button != Button::Close {
                    assert!(big_width(button.name()) <= place.width() - 4, "{button:?}");
                }
                for other in &buttons[index + 1..] {
                    assert!(place.intersect(page.rect(*other)).is_empty());
                }
            }
        }
    }

    #[test]
    fn arrows_walk_the_buttons_and_stop_at_the_ends() {
        for page in PAGES {
            let planks = page.planks();
            let way = if page == Page::Asking {
                IVec2::X
            } else {
                IVec2::Y
            };
            for pair in planks.windows(2) {
                assert_eq!(page.neighbor(pair[0], way), pair[1]);
                assert_eq!(page.neighbor(pair[1], -way), pair[0]);
            }
            let last = planks[planks.len() - 1];
            assert_eq!(page.neighbor(last, IVec2::Y), last);
            assert_eq!(page.neighbor(planks[0], IVec2::NEG_Y), Button::Close);
            assert!(planks.contains(&page.neighbor(Button::Close, IVec2::Y)));
        }
    }
}
