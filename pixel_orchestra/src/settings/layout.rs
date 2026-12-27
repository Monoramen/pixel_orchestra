//! Где на экране настроек лежат разделы и то, что в них. Начало координат — левый верхний угол.
//! Слева список разделов, справа содержимое открытого.

use bevy::math::{IRect, IVec2};

use super::Tab;
use crate::{
    art::{skin::Skin, style::Style},
    controls::Action,
    synth::Loudness,
    ui::{contains, nearest, rect},
};

pub const PANEL: IRect = rect(6, 5, 308, 170);
/// Середина и верх заголовка.
pub const TITLE: IVec2 = IVec2::new(70, 15);
/// Черта между списком и содержимым.
pub const DIVIDER: IRect = rect(123, 12, 1, 156);

/// Список разделов: левый верхний угол, размер кнопки и шаг.
const NAV: IVec2 = IVec2::new(22, 34);
const NAV_SIZE: IVec2 = IVec2::new(96, 16);
const NAV_PITCH: i32 = 19;

/// Середина и верх двух строк подсказки.
pub const HINT: IVec2 = IVec2::new(70, 113);
pub const HINT_PITCH: i32 = 9;

/// Большой герой на сцене и имя под ним: середина и верх.
pub const HERO_STAGE: IRect = rect(131, 14, 100, 152);
pub const HERO_NAME: IVec2 = IVec2::new(181, 148);
/// Рассказ о герое: левый верхний угол, ширина и шаг строк.
pub const STORY: IVec2 = IVec2::new(236, 18);
#[cfg(test)]
pub const STORY_WIDTH: i32 = 70;
pub const STORY_PITCH: i32 = 9;

/// Левый верхний угол надписей в графике и звуке.
pub const STYLE_LABEL: IVec2 = IVec2::new(134, 20);
pub const WINDOW_LABEL: IVec2 = IVec2::new(134, 98);
pub const VOLUME_LABEL: IVec2 = IVec2::new(134, 20);
/// Пояснения мелким шрифтом под кнопками.
pub const STYLE_NOTE: IVec2 = IVec2::new(134, 79);
pub const WINDOW_NOTE: IVec2 = IVec2::new(134, 137);
/// Левый верхний угол значка громкости и пояснения под ступенями.
pub const SPEAKER: IVec2 = IVec2::new(236, 17);
pub const VOLUME_NOTE: IVec2 = IVec2::new(134, 104);
/// Кнопки на столько ниже надписи.
const UNDER_LABEL: i32 = 15;
const OPTION_SIZE: IVec2 = IVec2::new(96, 18);
const OPTION_PITCH: i32 = 21;

/// Ступени: от первой до последней вправо, у всех общий низ.
const BARS: IVec2 = IVec2::new(140, 92);
const BAR_WIDTH: i32 = 24;
const BAR_PITCH: i32 = 32;

/// Верх надписей над столбцами клавиш.
pub const HEADER: i32 = 13;
const ROWS: IVec2 = IVec2::new(132, 22);
const ROW_SIZE: IVec2 = IVec2::new(172, 11);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Tab(Tab),
    Hero(Skin),
    /// Рисунок мира.
    Style(Style),
    FullScreen,
    /// Все ступени громкости вместе: влево тише, вправо громче.
    Volume,
    /// Строка действия: нажать, потом нажать новую кнопку.
    Bind(Action),
    /// Вернуть обычные кнопки.
    Reset,
    Done,
}

impl Button {
    /// Всё, что видно, когда открыт раздел `tab`.
    pub fn shown(tab: Tab) -> Vec<Self> {
        let mut buttons: Vec<_> = Tab::ALL.map(Self::Tab).into();
        match tab {
            Tab::Hero => buttons.extend(Skin::ALL.map(Self::Hero)),
            Tab::Graphics => {
                buttons.extend(Style::ALL.map(Self::Style));
                buttons.push(Self::FullScreen);
            }
            Tab::Sound => buttons.push(Self::Volume),
            Tab::Controls => {
                buttons.extend(Action::ALL.map(Self::Bind));
                buttons.push(Self::Reset);
            }
        }
        buttons.push(Self::Done);
        buttons
    }

    pub fn rect(self) -> IRect {
        let sized = |corner: IVec2, size: IVec2| IRect::from_corners(corner, corner + size);
        match self {
            Self::Tab(tab) => sized(NAV + IVec2::Y * NAV_PITCH * tab as i32, NAV_SIZE),
            Self::Reset => sized(IVec2::new(NAV.x, 132), NAV_SIZE),
            Self::Done => sized(IVec2::new(NAV.x, 151), NAV_SIZE),
            Self::Hero(skin) => rect(236 + 36 * skin as i32, 110, 34, 56),
            Self::Style(style) => {
                let down = UNDER_LABEL + OPTION_PITCH * style as i32;
                sized(STYLE_LABEL + IVec2::Y * down, OPTION_SIZE)
            }
            Self::FullScreen => sized(WINDOW_LABEL + IVec2::Y * UNDER_LABEL, OPTION_SIZE),
            Self::Volume => {
                let width = BAR_PITCH * Loudness::COUNT as i32;
                rect(BARS.x - 4, BARS.y - 52, width, 56)
            }
            Self::Bind(action) => sized(ROWS + IVec2::Y * ROW_SIZE.y * action as i32, ROW_SIZE),
        }
    }

    pub fn center(self) -> IVec2 {
        self.rect().center()
    }

    pub fn at(point: IVec2, tab: Tab) -> Option<Self> {
        let mut buttons = Self::shown(tab).into_iter();
        buttons.find(|button| contains(button.rect(), point))
    }

    /// Стоит в левом столбце.
    fn is_aside(self) -> bool {
        matches!(self, Self::Tab(_) | Self::Reset | Self::Done)
    }

    /// Соседняя кнопка для стрелок и геймпада. Вверх и вниз — в своей половине экрана.
    pub fn neighbor(self, direction: IVec2, tab: Tab) -> Self {
        let from = self.rect();
        let half = |is_aside: bool| {
            let buttons = Self::shown(tab).into_iter();
            let buttons = buttons.filter(move |button| button.is_aside() == is_aside);
            buttons.map(|button| (button, button.rect()))
        };
        if let Some(next) = nearest(from, direction, half(self.is_aside())) {
            return next;
        }
        if self.is_aside() && direction.x > 0 {
            // В содержимое: к тому, что ближе по высоте, а из стоящих вровень — к левому.
            let content = half(false).min_by_key(|(_, rect)| {
                let away = (rect.center().y - from.center().y).abs();
                (away, rect.min.x)
            });
            return content.map_or(self, |(button, _)| button);
        }
        // Громкость занимает стрелки вбок, поэтому от неё к разделам ведут вверх и вниз.
        if !self.is_aside() && (direction.x < 0 || self == Self::Volume) {
            return Self::Tab(tab);
        }
        self
    }
}

/// Ступень громкости вместе с контуром: чем громче, тем выше.
pub fn bar(level: usize) -> IRect {
    let level = level as i32;
    let height = 12 + 9 * level;
    let left = BARS.x + BAR_PITCH * level;
    rect(left, BARS.y - height, BAR_WIDTH, height)
}

/// Ступень над или под точкой. За краями — крайняя: палец ведут, не глядя на границы.
pub fn level_at(x: i32) -> usize {
    let left = Button::Volume.rect().min.x;
    ((x - left).max(0) / BAR_PITCH).min(Loudness::COUNT as i32 - 1) as usize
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
        for tab in Tab::ALL {
            let buttons = Button::shown(tab);
            for (index, button) in buttons.iter().enumerate() {
                let place = button.rect();
                assert!(contains(PANEL, place.min) && contains(PANEL, place.max - 1));
                assert!(place.intersect(DIVIDER).is_empty());
                assert_eq!(Button::at(button.center(), tab), Some(*button));
                for other in &buttons[index + 1..] {
                    assert!(place.intersect(other.rect()).is_empty(), "{button:?}");
                }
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
        for tab in Tab::ALL {
            for start in Button::shown(tab) {
                let mut seen = vec![start];
                let mut next = 0;
                while next < seen.len() {
                    for direction in directions {
                        // На громкости стрелки вбок меняют ступень.
                        if seen[next] == Button::Volume && direction.x != 0 {
                            continue;
                        }
                        let button = seen[next].neighbor(direction, tab);
                        if !seen.contains(&button) {
                            seen.push(button);
                        }
                    }
                    next += 1;
                }
                assert_eq!(seen.len(), Button::shown(tab).len(), "{start:?}");
            }
        }
    }

    #[test]
    fn rows_are_walked_one_by_one() {
        let tab = Tab::Controls;
        for pair in Action::ALL.windows(2) {
            let (upper, lower) = (Button::Bind(pair[0]), Button::Bind(pair[1]));
            assert_eq!(upper.neighbor(IVec2::Y, tab), lower);
            assert_eq!(lower.neighbor(IVec2::NEG_Y, tab), upper);
        }
        let last = Button::Bind(Action::Sidebar);
        assert_eq!(last.neighbor(IVec2::Y, tab), last);
        assert_eq!(last.neighbor(IVec2::NEG_X, tab), Button::Tab(tab));
    }

    #[test]
    fn every_level_is_pressed_where_it_is_drawn() {
        for level in 0..Loudness::COUNT {
            let place = bar(level);
            for x in place.min.x..place.max.x {
                assert_eq!(level_at(x), level);
            }
            let area = Button::Volume.rect();
            assert!(contains(area, place.min) && contains(area, place.max - 1));
            assert!(level == 0 || place.height() > bar(level - 1).height());
        }
        assert_eq!((level_at(-5), level_at(500)), (0, Loudness::COUNT - 1));
    }
}
