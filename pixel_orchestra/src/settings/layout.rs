//! Где на экране настроек лежат вкладки и то, что в них. Начало координат — левый верхний угол.

use bevy::math::{IRect, IVec2};

use super::{Tab, wish::Wish};
use crate::{
    art::{skin::Skin, style::Style},
    controls::Action,
    synth::Loudness,
    ui::{close_rect, contains, nearest, rect},
};

pub const WINDOW: IRect = rect(6, 3, 308, 174);

/// Вкладки стоят в ряд под заголовком.
const TABS: IVec2 = IVec2::new(16, 29);
const TAB_HEIGHT: i32 = 15;

/// Вкладки шириной по своим названиям, вместе от края до края.
fn tab_place(tab: Tab) -> (i32, i32) {
    match tab {
        Tab::Hero => (0, 66),
        Tab::Graphics => (66, 82),
        Tab::Composer => (148, 70),
        Tab::Controls => (218, 70),
    }
}

/// Карточки героев. Внутри: верх имени и середина героя.
const HEROES: IVec2 = IVec2::new(16, 49);
const HERO_SIZE: IVec2 = IVec2::new(92, 120);
const HERO_PITCH: i32 = 98;
pub const HERO_NAME: i32 = 4;
pub const HERO_PLACE: IVec2 = IVec2::new(46, 58);
/// Кнопка внизу карточки: «Выбрано» или «Выбрать».
pub const HERO_BUTTON: IRect = rect(6, 101, 80, 14);

/// Строки графики и звука: от черты до черты.
const LINES: IVec2 = IVec2::new(16, 50);
pub const LINE_SIZE: IVec2 = IVec2::new(288, 36);
/// Левый край того, что в строке меняют.
const VALUES: i32 = 150;
const OPTION: IVec2 = IVec2::new(74, 17);

/// Строки управления в два столбца.
const ROWS: IVec2 = IVec2::new(16, 48);
const ROW_SIZE: IVec2 = IVec2::new(140, 13);
const COLUMN_PITCH: i32 = 148;
/// Левый верхний угол подсказки внизу.
pub const HINT: IVec2 = IVec2::new(16, 159);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Tab(Tab),
    Hero(Skin),
    /// Рисунок мира.
    Style(Style),
    FullScreen,
    /// Ползунок громкости: влево тише, вправо громче.
    Volume,
    /// Строка сочинителя: влево и вправо — другое значение, посередине — пусть решает сам.
    Wish(Wish),
    /// Строка действия: нажать, потом нажать новую кнопку.
    Bind(Action),
    /// Вернуть обычные кнопки.
    Reset,
    /// Крестик.
    Close,
}

impl Button {
    /// Всё, что видно, когда открыта вкладка `tab`.
    pub fn shown(tab: Tab) -> Vec<Self> {
        let mut buttons: Vec<_> = Tab::ALL.map(Self::Tab).into();
        match tab {
            Tab::Hero => buttons.extend(Skin::ALL.map(Self::Hero)),
            Tab::Graphics => {
                buttons.extend(Style::ALL.map(Self::Style));
                buttons.extend([Self::FullScreen, Self::Volume]);
            }
            Tab::Composer => buttons.extend(Wish::ALL.map(Self::Wish)),
            Tab::Controls => {
                buttons.extend(Action::ALL.map(Self::Bind));
                buttons.push(Self::Reset);
            }
        }
        buttons.push(Self::Close);
        buttons
    }

    pub fn rect(self) -> IRect {
        let sized = |corner: IVec2, size: IVec2| IRect::from_corners(corner, corner + size);
        let value = |index: i32, x: i32| IVec2::new(VALUES + x, line(index).min.y + 9);
        match self {
            Self::Tab(tab) => {
                let (left, width) = tab_place(tab);
                sized(TABS + IVec2::X * left, IVec2::new(width, TAB_HEIGHT))
            }
            Self::Hero(skin) => {
                let along = IVec2::X * HERO_PITCH * skin as i32;
                sized(HEROES + along, HERO_SIZE)
            }
            Self::Style(style) => sized(value(0, (OPTION.x + 6) * style as i32), OPTION),
            Self::FullScreen => sized(value(1, 0), OPTION),
            Self::Volume => sized(value(2, 0), IVec2::new(154, OPTION.y)),
            Self::Wish(wish) => {
                let corner = IVec2::new(VALUES, wish_line(wish).min.y + 6);
                sized(corner, IVec2::new(154, OPTION.y))
            }
            Self::Bind(action) => {
                let index = action as i32;
                let at = IVec2::new(COLUMN_PITCH * (index % 2), ROW_SIZE.y * (index / 2));
                sized(ROWS + at, ROW_SIZE)
            }
            Self::Reset => rect(230, 155, 74, 15),
            Self::Close => close_rect(WINDOW),
        }
    }

    /// Меняют ли его стрелки влево и вправо.
    pub fn is_turned(self) -> bool {
        matches!(self, Self::Volume | Self::Wish(_))
    }

    pub fn center(self) -> IVec2 {
        self.rect().center()
    }

    pub fn at(point: IVec2, tab: Tab) -> Option<Self> {
        let mut buttons = Self::shown(tab).into_iter();
        buttons.find(|button| contains(button.rect(), point))
    }

    /// Соседняя кнопка для стрелок и геймпада.
    pub fn neighbor(self, direction: IVec2, tab: Tab) -> Self {
        // С вкладок вниз — к содержимому, а с содержимого наверх — к открытой вкладке.
        let is_content = |button: &Self| !matches!(button, Self::Tab(_) | Self::Close);
        let buttons = Self::shown(tab).into_iter();
        let buttons = buttons.map(|button| (button, button.rect()));
        match nearest(self.rect(), direction, buttons) {
            Some(Self::Tab(_)) if is_content(&self) => Self::Tab(tab),
            next => next.unwrap_or(self),
        }
    }
}

/// Строка графики и звука вместе с чертой под ней.
pub fn line(index: i32) -> IRect {
    let corner = LINES + IVec2::Y * LINE_SIZE.y * index;
    IRect::from_corners(corner, corner + LINE_SIZE)
}

/// Строка сочинителя вместе с чертой под ней: их на одну больше, поэтому они ниже.
pub fn wish_line(wish: Wish) -> IRect {
    const HEIGHT: i32 = 30;
    rect(LINES.x, LINES.y + HEIGHT * wish as i32, LINE_SIZE.x, HEIGHT)
}

/// Середина стрелки в строке сочинителя.
pub fn wish_arrow(wish: Wish, forward: bool) -> IVec2 {
    let area = Button::Wish(wish).rect();
    let x = if forward {
        area.max.x - 10
    } else {
        area.min.x + 9
    };
    IVec2::new(x, area.center().y)
}

/// Что под точкой строки: стрелка назад, вперёд или середина.
pub fn wish_way(wish: Wish, x: i32) -> Option<bool> {
    const ARROW: i32 = 36;
    let area = Button::Wish(wish).rect();
    if x < area.min.x + ARROW {
        Some(false)
    } else if x >= area.max.x - ARROW {
        Some(true)
    } else {
        None
    }
}

/// Середина ступени на ползунке.
pub fn stop(level: usize) -> IVec2 {
    let track = Button::Volume.rect();
    let pitch = (track.width() - 20) / (Loudness::COUNT as i32 - 1);
    IVec2::new(track.min.x + 10 + pitch * level as i32, track.center().y)
}

/// Ближайшая к точке ступень. За краями — крайняя: палец ведут, не глядя на границы.
pub fn level_at(x: i32) -> usize {
    let levels = 0..Loudness::COUNT;
    levels
        .min_by_key(|level| (stop(*level).x - x).abs())
        .unwrap_or(0)
}

/// Кнопка геймпада в строке действия.
pub fn pad_cap(action: Action) -> IRect {
    let row = Button::Bind(action).rect();
    rect(row.min.x + 64, row.min.y + 1, 32, 11)
}

/// Клавиша в строке действия: место, где помещается самая длинная надпись.
pub fn key_cap(action: Action) -> IRect {
    let row = Button::Bind(action).rect();
    rect(row.min.x + 99, row.min.y + 1, 40, 11)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_fit_the_window_and_do_not_overlap() {
        for tab in Tab::ALL {
            let buttons = Button::shown(tab);
            for (index, button) in buttons.iter().enumerate() {
                let place = button.rect();
                let inside = WINDOW.inflate(-4);
                assert!(contains(inside, place.min) && contains(inside, place.max - 1));
                assert_eq!(Button::at(button.center(), tab), Some(*button));
                for other in &buttons[index + 1..] {
                    assert!(place.intersect(other.rect()).is_empty(), "{button:?}");
                }
            }
        }
        for action in Action::ALL {
            let row = Button::Bind(action).rect();
            let (key, pad) = (key_cap(action), pad_cap(action));
            assert!(contains(row, pad.min) && contains(row, key.max - 1));
            assert!(pad.max.x < key.min.x && row.max.y <= HINT.y - 4);
        }
        let card = Button::Hero(Skin::Wizard).rect();
        assert!(HERO_BUTTON.max.cmplt(card.size()).all());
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
                        // В этих строках стрелки вбок меняют значение.
                        if seen[next].is_turned() && direction.x != 0 {
                            continue;
                        }
                        let button = seen[next].neighbor(direction, tab);
                        if !seen.contains(&button) {
                            seen.push(button);
                        }
                    }
                    next += 1;
                }
                assert_eq!(seen.len(), Button::shown(tab).len(), "{tab:?} {start:?}");
            }
        }
    }

    #[test]
    fn rows_are_walked_one_by_one() {
        let tab = Tab::Controls;
        for pair in Action::ALL.chunks_exact(2) {
            let (left, right) = (Button::Bind(pair[0]), Button::Bind(pair[1]));
            assert_eq!(left.neighbor(IVec2::X, tab), right);
            assert_eq!(right.neighbor(IVec2::NEG_X, tab), left);
        }
        for pair in Action::ALL.windows(3) {
            let (upper, lower) = (Button::Bind(pair[0]), Button::Bind(pair[2]));
            assert_eq!(upper.neighbor(IVec2::Y, tab), lower);
            assert_eq!(lower.neighbor(IVec2::NEG_Y, tab), upper);
        }
        let first = Button::Bind(Action::Up);
        assert_eq!(first.neighbor(IVec2::NEG_Y, tab), Button::Tab(tab));
    }

    #[test]
    fn every_level_is_pressed_where_it_is_drawn() {
        for level in 0..Loudness::COUNT {
            assert_eq!(level_at(stop(level).x), level);
            assert!(contains(Button::Volume.rect(), stop(level)));
        }
        assert_eq!((level_at(-5), level_at(500)), (0, Loudness::COUNT - 1));
    }
}
