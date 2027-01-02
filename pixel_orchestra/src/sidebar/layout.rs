//! Места на боковой панели. Начало координат — левый верхний угол холста, панель прижата к правому краю окна.

use bevy::math::{IRect, IVec2};

use crate::{
    camera::{Corner, Screen, UI_SIZE},
    ui::{contains, rect},
};

/// Панель под мини-картой и столбиком кнопок.
pub const PANEL: IRect = rect(198, 103, 122, 118);
/// Крестик. Открывает панель кнопка с шестерёнкой, она в `hud`.
pub const CLOSE: IRect = rect(302, 106, 13, 13);
/// Левый край и верх заголовка.
pub const TITLE: IVec2 = IVec2::new(206, 108);

/// На сколько точек поднять панель: в совсем маленьком окне под картой она не поместится.
pub fn lift(screen: &Screen) -> i32 {
    let bottom = UI_SIZE.y as i32 - 2 * screen.shift(Corner::TopRight).y;
    (PANEL.max.y + 4 - bottom).max(0)
}

const ROWS: IVec2 = IVec2::new(202, 122);
const ROW_SIZE: IVec2 = IVec2::new(114, 13);
const ARROW: i32 = 11;
/// Место стрелки «меньше» в строке, левее неё название.
const VALUE: i32 = 47;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    Tune,
    Tempo,
    Loudness,
    Pace,
    Weather,
    Season,
    Hour,
}

impl Row {
    pub const ALL: [Self; 7] = [
        Self::Tune,
        Self::Tempo,
        Self::Loudness,
        Self::Pace,
        Self::Weather,
        Self::Season,
        Self::Hour,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Tune => "Трек",
            Self::Tempo => "Темп",
            Self::Loudness => "Громкость",
            Self::Pace => "Бег",
            Self::Weather => "Погода",
            Self::Season => "Время года",
            Self::Hour => "Сутки",
        }
    }

    pub fn rect(self) -> IRect {
        let corner = ROWS + IVec2::Y * ROW_SIZE.y * self as i32;
        IRect::from_corners(corner, corner + ROW_SIZE)
    }

    /// Стрелка: влево — прежнее или меньше, вправо — следующее или больше.
    pub fn arrow(self, forward: bool) -> IRect {
        let row = self.rect();
        let x = if forward {
            row.max.x - ARROW
        } else {
            row.min.x + VALUE
        };
        rect(x, row.min.y + 1, ARROW, ROW_SIZE.y - 2)
    }

    /// Место значения между стрелками.
    pub fn value(self) -> IRect {
        let (left, right) = (self.arrow(false), self.arrow(true));
        IRect::from_corners(
            IVec2::new(left.max.x, left.min.y),
            right.min.with_y(right.max.y),
        )
    }
}

/// Что под курсором.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Close,
    /// Строка и куда её крутит нажатие. Левее левой стрелки нажимать нечего.
    Row(Row, Option<bool>),
    /// Просто панель: нажатие в мир не проходит.
    Panel,
}

impl Target {
    /// `shift` — на сколько точек панель сейчас сдвинута, ось Y вниз.
    pub fn at(point: IVec2, shift: IVec2) -> Option<Self> {
        let point = point - shift;
        if contains(CLOSE, point) {
            return Some(Self::Close);
        }
        if let Some(row) = Row::ALL.into_iter().find(|row| contains(row.rect(), point)) {
            let way = if contains(row.arrow(false), point) {
                Some(false)
            } else {
                (point.x >= row.value().min.x).then_some(true)
            };
            return Some(Self::Row(row, way));
        }
        contains(PANEL, point).then_some(Self::Panel)
    }
}

#[cfg(test)]
mod tests {
    use bevy::math::UVec2;

    use super::*;
    use crate::ui::font;

    #[test]
    fn rows_fit_the_panel_and_names_stay_left_of_the_arrows() {
        for row in Row::ALL {
            let place = row.rect();
            assert!(contains(PANEL, place.min) && contains(PANEL, place.max - 1));
            assert!(place.min.x + 4 + font::width(row.name()) < row.arrow(false).min.x);
            assert!(row.name().chars().all(font::is_known));
            let press = |area: IRect| Target::at(area.center(), IVec2::ZERO);
            assert_eq!(press(row.arrow(false)), Some(Target::Row(row, Some(false))));
            assert_eq!(press(row.arrow(true)), Some(Target::Row(row, Some(true))));
            assert_eq!(press(row.value()), Some(Target::Row(row, Some(true))));
        }
        assert_eq!(CLOSE.intersect(PANEL.inflate(-3)), CLOSE);
    }

    #[test]
    fn panel_lies_under_the_map_and_inside_any_window() {
        use crate::{camera::MIN_WINDOW_SIZE, minimap, state::GameState};
        const { assert!(PANEL.min.y > minimap::AREA.max.y) };
        for (window, is_lifted) in [
            (MIN_WINDOW_SIZE, true),
            (UVec2::new(1280, 720), false),
            (UVec2::new(1920, 1080), false),
            (UVec2::new(2560, 1440), false),
        ] {
            let screen = Screen::new(window, GameState::Explore);
            let lift = lift(&screen);
            assert_eq!(lift > 0, is_lifted, "{window}");
            let corner = screen.shift(Corner::TopRight);
            let area = screen.area();
            assert!(PANEL.max.y - lift + corner.y <= area.max.y, "{window}");
            assert!(PANEL.min.y - lift + corner.y >= area.min.y, "{window}");
        }
    }

    #[test]
    fn closed_panel_is_not_pressed() {
        let slide = IVec2::X * PANEL.width();
        for area in [CLOSE, Row::Tune.rect(), PANEL] {
            assert!(Target::at(area.center(), IVec2::ZERO).is_some());
            assert_eq!(Target::at(area.center(), slide), None);
        }
    }
}
