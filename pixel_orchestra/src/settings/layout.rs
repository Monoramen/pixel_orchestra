//! Где на экране настроек лежат герои, строки с кнопками и медальоны. Начало координат — левый верхний угол.

use bevy::math::{IRect, IVec2};

use crate::{
    art::skin::Skin,
    controls::Action,
    ui::{contains, nearest, rect},
};

pub const PANEL: IRect = rect(8, 17, 304, 160);
/// Середина верхнего края ленты и половина её длины.
pub const RIBBON: IVec2 = IVec2::new(160, 12);
pub const RIBBON_HALF: i32 = 44;

/// Середина и верх двух строк подсказки.
pub const HINT: IVec2 = IVec2::new(69, 150);
pub const HINT_PITCH: i32 = 9;
/// Верх надписей над столбцами.
pub const HEADER: i32 = 29;

const ROWS: IVec2 = IVec2::new(126, 38);
const ROW_SIZE: IVec2 = IVec2::new(172, 11);

/// Середина имени героя под карточками.
pub const NAME: IVec2 = IVec2::new(69, 94);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Hero(Skin),
    /// Строка действия: нажать, потом нажать новую кнопку.
    Bind(Action),
    /// Вернуть обычные кнопки.
    Reset,
    Done,
}

impl Button {
    pub fn all() -> impl Iterator<Item = Self> {
        let heroes = Skin::ALL.into_iter().map(Self::Hero);
        heroes
            .chain(Action::ALL.into_iter().map(Self::Bind))
            .chain([Self::Reset, Self::Done])
    }

    pub fn rect(self) -> IRect {
        let around = |center: IVec2, side: i32| {
            let corner = center - side / 2;
            rect(corner.x, corner.y, side, side)
        };
        match self {
            Self::Hero(skin) => rect(33 + 37 * skin as i32, 34, 34, 56),
            Self::Bind(action) => {
                let top = ROWS.y + ROW_SIZE.y * action as i32;
                rect(ROWS.x, top, ROW_SIZE.x, ROW_SIZE.y)
            }
            Self::Reset => around(IVec2::new(43, 123), 32),
            Self::Done => around(IVec2::new(95, 123), 44),
        }
    }

    pub fn center(self) -> IVec2 {
        self.rect().center()
    }

    pub fn at(point: IVec2) -> Option<Self> {
        Self::all().find(|button| contains(button.rect(), point))
    }

    fn is_row(self) -> bool {
        matches!(self, Self::Bind(_))
    }

    /// Соседняя кнопка для стрелок и геймпада. Вверх и вниз — в своей половине экрана.
    pub fn neighbor(self, direction: IVec2) -> Self {
        let buttons = Self::all()
            .filter(|button| direction.y == 0 || button.is_row() == self.is_row())
            .map(|button| (button, button.rect()));
        nearest(self.rect(), direction, buttons).unwrap_or_else(|| {
            // Нижние строки ниже медальонов, но влево из них тоже есть куда.
            if self.is_row() && direction.x < 0 {
                Self::Done
            } else {
                self
            }
        })
    }
}

/// Клавиша в строке действия: место, где помещается самая длинная надпись.
pub fn key_cap(action: Action) -> IRect {
    let row = Button::Bind(action).rect();
    rect(row.min.x + 82, row.min.y + 1, 38, 10)
}

/// Кнопка геймпада в строке действия.
pub fn pad_cap(action: Action) -> IRect {
    let row = Button::Bind(action).rect();
    rect(row.min.x + 131, row.min.y + 1, 32, 10)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_fit_the_panel_and_do_not_overlap() {
        let buttons: Vec<_> = Button::all().collect();
        for (index, button) in buttons.iter().enumerate() {
            let place = button.rect();
            assert!(contains(PANEL, place.min) && contains(PANEL, place.max - 1));
            assert_eq!(Button::at(button.center()), Some(*button));
            for other in &buttons[index + 1..] {
                assert!(place.intersect(other.rect()).is_empty(), "{button:?}");
            }
        }
        for action in Action::ALL {
            let row = Button::Bind(action).rect();
            let (key, pad) = (key_cap(action), pad_cap(action));
            assert!(contains(row, key.min) && contains(row, pad.max - 1));
            assert!(key.max.x < pad.min.x);
        }
    }

    #[test]
    fn arrows_reach_every_button_from_any_other() {
        let directions = [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y];
        for start in Button::all() {
            let mut seen = vec![start];
            let mut next = 0;
            while next < seen.len() {
                for direction in directions {
                    let button = seen[next].neighbor(direction);
                    if !seen.contains(&button) {
                        seen.push(button);
                    }
                }
                next += 1;
            }
            assert_eq!(seen.len(), Button::all().count(), "{start:?}");
        }
    }

    #[test]
    fn rows_are_walked_one_by_one() {
        for pair in Action::ALL.windows(2) {
            let (upper, lower) = (Button::Bind(pair[0]), Button::Bind(pair[1]));
            assert_eq!(upper.neighbor(IVec2::Y), lower);
            assert_eq!(lower.neighbor(IVec2::NEG_Y), upper);
        }
        let last = Button::Bind(Action::Skin);
        assert_eq!(last.neighbor(IVec2::Y), last);
        assert_eq!(last.neighbor(IVec2::NEG_X), Button::Done);
    }
}
