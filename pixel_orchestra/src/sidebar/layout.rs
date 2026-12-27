//! Места на боковой панели. Начало координат — левый верхний угол холста, панель прижата к правому краю окна.

use bevy::math::{IRect, IVec2};

use crate::ui::{contains, rect};

/// Панель под мини-картой и кнопками сетки и прибора.
pub const PANEL: IRect = rect(198, 58, 122, 118);
/// Язычок, за который её вытягивают. Он виден всегда.
pub const TAB: IRect = rect(184, 62, 15, 24);
/// Вся картинка: панель с язычком.
pub const AREA: IRect = rect(184, 58, 136, 118);
/// Верх заголовка.
pub const TITLE: i32 = 64;

const ROWS: IVec2 = IVec2::new(202, 74);
const ROW_SIZE: IVec2 = IVec2::new(114, 14);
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
            Self::Tune => "ТРЕК",
            Self::Tempo => "ТЕМП",
            Self::Loudness => "ГРОМКОСТЬ",
            Self::Pace => "БЕГ",
            Self::Weather => "ПОГОДА",
            Self::Season => "ВРЕМЯ ГОДА",
            Self::Hour => "СУТКИ",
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
    /// Язычок: открыть или закрыть.
    Tab,
    /// Строка и куда её крутит нажатие. Левее левой стрелки нажимать нечего.
    Row(Row, Option<bool>),
    /// Просто панель: нажатие в мир не проходит.
    Panel,
}

impl Target {
    /// `slide` — на сколько точек панель сейчас сдвинута вправо.
    pub fn at(point: IVec2, slide: i32) -> Option<Self> {
        let point = point - IVec2::X * slide;
        if contains(TAB, point) {
            return Some(Self::Tab);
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
    use super::*;
    use crate::{groovebox, sequencer, ui::font};

    #[test]
    fn rows_fit_the_panel_and_names_stay_left_of_the_arrows() {
        for row in Row::ALL {
            let place = row.rect();
            assert!(contains(PANEL, place.min) && contains(PANEL, place.max - 1));
            assert!(place.min.x + 4 + font::width(row.name()) < row.arrow(false).min.x);
            assert!(row.name().chars().all(font::is_known));
            let press = |area: IRect| Target::at(area.center(), 0);
            assert_eq!(press(row.arrow(false)), Some(Target::Row(row, Some(false))));
            assert_eq!(press(row.arrow(true)), Some(Target::Row(row, Some(true))));
            assert_eq!(press(row.value()), Some(Target::Row(row, Some(true))));
        }
        for other in [groovebox::TOGGLE, sequencer::TOGGLE] {
            assert!(AREA.intersect(other).is_empty());
        }
    }

    #[test]
    fn closed_panel_leaves_only_the_tab() {
        let slide = PANEL.width();
        let shown = TAB.center() + IVec2::X * slide;
        assert!(shown.x < 320);
        assert_eq!(Target::at(shown, slide), Some(Target::Tab));
        assert_eq!(Target::at(Row::Tune.rect().center(), slide), None);
    }
}
