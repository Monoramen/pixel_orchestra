//! Где в окошке паузы лежат кнопки и ступени громкости. Начало координат — левый верхний угол.

use bevy::math::{IRect, IVec2};

use crate::{
    synth::Loudness,
    ui::{contains, nearest, rect},
};

pub const PANEL: IRect = rect(66, 38, 188, 104);
/// Середина верхнего края ленты и половина её длины.
pub const RIBBON: IVec2 = IVec2::new(160, 33);
pub const RIBBON_HALF: i32 = 33;
/// Левый верхний угол значка громкости.
pub const SPEAKER: IVec2 = IVec2::new(82, 114);

/// Подпись под кнопкой стиля: середина и верх.
pub const STYLE_NAME: IVec2 = IVec2::new(220, 97);

/// Ступени: от первой до последней вправо, у всех общий низ.
const BARS: IVec2 = IVec2::new(104, 131);
const BAR_WIDTH: i32 = 9;
const BAR_PITCH: i32 = 13;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    /// На поляну.
    Home,
    Resume,
    /// Все ступени громкости вместе: влево тише, вправо громче.
    Volume,
    /// Вариант рисунка: 1 или 2.
    Style,
    /// Кем играть: волшебницей или музыкантом.
    Skin,
    /// Герой и кнопки.
    Settings,
}

impl Button {
    pub const ALL: [Self; 6] = [
        Self::Home,
        Self::Resume,
        Self::Volume,
        Self::Style,
        Self::Skin,
        Self::Settings,
    ];

    /// Область нажатия больше самой кнопки: дети промахиваются.
    pub fn rect(self) -> IRect {
        let around = |center: IVec2, side: i32| {
            let corner = center - side / 2;
            rect(corner.x, corner.y, side, side)
        };
        match self {
            Self::Home => around(IVec2::new(100, 76), 32),
            Self::Resume => around(IVec2::new(160, 76), 44),
            Self::Style => around(IVec2::new(220, 76), 32),
            Self::Skin => around(IVec2::new(190, 121), 32),
            Self::Settings => around(IVec2::new(228, 121), 32),
            Self::Volume => {
                let width = BAR_PITCH * Loudness::COUNT as i32;
                rect(BARS.x - 2, BARS.y - 23, width, 26)
            }
        }
    }

    pub fn center(self) -> IVec2 {
        self.rect().center()
    }

    pub fn at(point: IVec2) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|button| contains(button.rect(), point))
    }

    /// Соседняя кнопка для стрелок и геймпада.
    pub fn neighbor(self, direction: IVec2) -> Self {
        let buttons = Self::ALL.map(|button| (button, button.rect()));
        nearest(self.rect(), direction, buttons.into_iter()).unwrap_or(self)
    }
}

/// Ступень громкости вместе с контуром: чем громче, тем выше.
pub fn bar(level: usize) -> IRect {
    let level = level as i32;
    let height = 7 + 3 * level;
    let left = BARS.x + BAR_PITCH * level;
    rect(left, BARS.y - height, BAR_WIDTH, height)
}

/// Ступень над или под точкой. За краями — крайняя: палец ведут, не глядя на границы.
pub fn level_at(x: i32) -> usize {
    let left = Button::Volume.rect().min.x;
    ((x - left).max(0) / BAR_PITCH).min(Loudness::COUNT as i32 - 1) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_fit_the_panel_and_do_not_overlap() {
        for (index, button) in Button::ALL.into_iter().enumerate() {
            let place = button.rect();
            assert!(contains(PANEL, place.min) && contains(PANEL, place.max - 1));
            assert_eq!(Button::at(button.center()), Some(button));
            for other in &Button::ALL[index + 1..] {
                assert!(place.intersect(other.rect()).is_empty());
            }
        }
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

    #[test]
    fn arrows_reach_every_button() {
        use Button::{Home, Resume, Settings, Skin, Style, Volume};
        assert_eq!(Resume.neighbor(IVec2::NEG_X), Home);
        assert_eq!(Home.neighbor(IVec2::X), Resume);
        assert_eq!(Home.neighbor(IVec2::Y), Volume);
        assert_eq!(Resume.neighbor(IVec2::Y), Volume);
        assert_eq!(Volume.neighbor(IVec2::NEG_Y), Resume);
        assert_eq!(Resume.neighbor(IVec2::X), Style);
        assert_eq!(Style.neighbor(IVec2::NEG_X), Resume);
        assert_eq!(Style.neighbor(IVec2::Y), Settings);
        assert_eq!(Settings.neighbor(IVec2::NEG_Y), Style);
        assert_eq!(Volume.neighbor(IVec2::X), Skin);
        assert_eq!(Skin.neighbor(IVec2::X), Settings);
        assert_eq!(Skin.neighbor(IVec2::NEG_X), Volume);
        assert_eq!(Style.neighbor(IVec2::X), Style);
    }
}
