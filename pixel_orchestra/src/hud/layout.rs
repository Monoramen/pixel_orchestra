//! Где на прогулке лежат кнопки. Начало координат — левый верхний угол холста.
//! Ряд внизу прижат к нижнему краю окна, столбик справа — к правому верхнему углу.

use bevy::math::{IRect, IVec2};

use crate::{
    controls::Action,
    ui::{Print, Sign, contains, font, rect},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Studio,
    Groovebox,
    Grid,
    Deck,
    /// Настроить мир: боковая панель.
    World,
    Sound,
    Pause,
}

impl Button {
    pub const ROW: [Self; 4] = [Self::Studio, Self::Groovebox, Self::Grid, Self::Deck];
    pub const COLUMN: [Self; 3] = [Self::World, Self::Sound, Self::Pause];

    /// Действие, чью клавишу показывает кнопка в ряду.
    pub fn action(self) -> Option<Action> {
        match self {
            Self::Studio => Some(Action::Studio),
            Self::Groovebox => Some(Action::Groovebox),
            Self::Grid => Some(Action::Grid),
            Self::Deck => Some(Action::Deck),
            Self::World | Self::Sound | Self::Pause => None,
        }
    }

    pub fn sign(self, is_muted: bool) -> Sign {
        match self {
            Self::Studio => Sign::Note,
            Self::Groovebox => Sign::Sliders,
            Self::Grid => Sign::Grid,
            Self::Deck => Sign::Wave,
            Self::World => Sign::Gear,
            Self::Sound if is_muted => Sign::Muted,
            Self::Sound => Sign::Sound,
            Self::Pause => Sign::Pause,
        }
    }
}

/// Картинка ряда: он бывает шире холста, если клавишам дали длинные имена.
pub const ROW_AREA: IRect = rect(-40, 161, 400, 17);
/// Картинка столбика.
pub const COLUMN_AREA: IRect = rect(299, 4, 17, 53);
/// Табличка под мини-картой: имя места, а под ним улица.
pub const PLACE: IRect = rect(198, 79, 101, 22);
/// Высота таблички, пока улицы нет.
pub const PLACE_LINE: i32 = 13;

const GAP: i32 = 2;
/// Знак слева от имени и поле справа от клавиши.
pub const SIGN_ROOM: i32 = 16;
const CAP_GAP: i32 = 4;
pub const EDGE: i32 = 3;

/// Ширина клавиши с надписью.
pub fn cap_width(key: &str) -> i32 {
    font::width(key) + 6
}

/// Кнопка ряда и её место.
#[derive(Debug, Clone, PartialEq)]
pub struct Plank {
    pub button: Button,
    pub name: &'static str,
    pub key: &'static str,
    pub area: IRect,
}

/// Ставит кнопки в ряд посередине. `key` — надпись на клавише действия.
pub fn row(
    buttons: impl Iterator<Item = Button>,
    key: impl Fn(Action) -> &'static str,
) -> Vec<Plank> {
    let mut left = 0;
    let mut planks: Vec<_> = buttons
        .filter_map(|button| {
            let action = button.action()?;
            let (name, key) = (action.name(), key(action));
            let width = SIGN_ROOM + Print::Text.width(name) + CAP_GAP + cap_width(key) + EDGE;
            let area = rect(left, ROW_AREA.min.y, width, ROW_AREA.height());
            left += width + GAP;
            Some(Plank {
                button,
                name,
                key,
                area,
            })
        })
        .collect();
    let shift = IVec2::X * (160 - (left - GAP) / 2);
    for plank in &mut planks {
        plank.area = IRect::from_corners(plank.area.min + shift, plank.area.max + shift);
    }
    planks
}

/// Кнопка столбика.
pub fn column_rect(index: usize) -> IRect {
    rect(
        COLUMN_AREA.min.x,
        COLUMN_AREA.min.y + 18 * index as i32,
        17,
        17,
    )
}

pub fn column_at(point: IVec2) -> Option<Button> {
    let mut buttons = Button::COLUMN.into_iter().enumerate();
    buttons
        .find(|(index, _)| contains(column_rect(*index), point))
        .map(|(_, button)| button)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controls::{Bindings, key_label};

    #[test]
    fn usual_row_fits_the_canvas_and_stands_in_the_middle() {
        let bindings = Bindings::default();
        let key = |action| key_label(bindings.key(action)).unwrap_or("");
        let planks = row(Button::ROW.into_iter(), key);
        assert_eq!(planks.len(), 4);
        let (first, last) = (&planks[0].area, &planks[3].area);
        assert!(first.min.x >= 0 && last.max.x <= 320, "{first:?} {last:?}");
        assert!((first.min.x + last.max.x - 320).abs() <= 1);
        for pair in planks.windows(2) {
            assert!(pair[0].area.max.x < pair[1].area.min.x);
        }
    }

    #[test]
    fn column_stands_right_of_the_map() {
        for (index, button) in Button::COLUMN.into_iter().enumerate() {
            let area = column_rect(index);
            assert_eq!(area.intersect(COLUMN_AREA), area);
            assert_eq!(column_at(area.center()), Some(button));
            assert!(area.intersect(PLACE).is_empty());
        }
    }
}
