//! Где на поляне лежат кнопки, буквы и музыканты. Начало координат — левый верхний угол.

use bevy::math::{IRect, IVec2};

use crate::ui::{LETTER_SIZE, contains, nearest, rect};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Settings,
    Play,
    Exit,
}

impl Button {
    /// В браузере выходить некуда, поэтому двери там нет.
    pub const ALL: &[Self] = if cfg!(target_arch = "wasm32") {
        &[Self::Settings, Self::Play]
    } else {
        &[Self::Settings, Self::Play, Self::Exit]
    };

    pub fn center(self) -> IVec2 {
        match self {
            Self::Play => IVec2::new(160, 157),
            Self::Settings => IVec2::new(56, 163),
            Self::Exit => IVec2::new(264, 163),
        }
    }

    /// Область нажатия больше самой кнопки: дети промахиваются.
    pub fn rect(self) -> IRect {
        let side = match self {
            Self::Play => 44,
            Self::Settings | Self::Exit => 32,
        };
        let corner = self.center() - side / 2;
        rect(corner.x, corner.y, side, side)
    }

    /// Соседняя кнопка для стрелок и геймпада.
    pub fn neighbor(self, direction: IVec2) -> Self {
        let buttons = Self::ALL.iter().map(|button| (*button, button.rect()));
        nearest(self.rect(), direction, buttons).unwrap_or(self)
    }
}

/// Всё, на что можно нажать мышью.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spot {
    Button(Button),
    /// Буква слова ОРКЕСТР: от «до» до «си».
    Letter(usize),
    /// Источник на сцене, номер в `SOURCES`.
    Musician(usize),
}

pub const LETTERS: usize = 7;
const LETTER_PITCH: i32 = 17;
const LETTERS_CORNER: IVec2 = IVec2::new(101, 21);

/// Середины источников, порядок как в `SOURCES`. Последнего там, второго фонаря, на поляне нет:
/// оба выглядят одинаково.
pub const MUSICIANS: [IVec2; 11] = [
    IVec2::new(98, 137),
    IVec2::new(74, 137),
    IVec2::new(222, 137),
    IVec2::new(62, 119),
    IVec2::new(258, 119),
    IVec2::new(198, 137),
    IVec2::new(122, 137),
    IVec2::new(210, 119),
    IVec2::new(86, 119),
    IVec2::new(234, 119),
    IVec2::new(110, 119),
];

pub fn letter_corner(note: usize) -> IVec2 {
    LETTERS_CORNER + IVec2::X * note as i32 * LETTER_PITCH
}

impl Spot {
    fn rect(self) -> IRect {
        match self {
            Self::Button(button) => button.rect(),
            Self::Letter(note) => {
                let corner = letter_corner(note) - 1;
                rect(corner.x, corner.y, LETTER_PITCH, LETTER_SIZE.y + 2)
            }
            Self::Musician(kind) => {
                let corner = MUSICIANS[kind] - 9;
                rect(corner.x, corner.y, 18, 18)
            }
        }
    }

    fn all() -> impl Iterator<Item = Self> {
        let buttons = Button::ALL.iter().copied().map(Self::Button);
        let letters = (0..LETTERS).map(Self::Letter);
        buttons
            .chain(letters)
            .chain((0..MUSICIANS.len()).map(Self::Musician))
    }

    pub fn at(point: IVec2) -> Option<Self> {
        Self::all().find(|spot| contains(spot.rect(), point))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth::SOURCES;

    #[test]
    fn spots_fit_the_screen_and_do_not_overlap() {
        let screen = rect(0, 0, 320, 180);
        let spots: Vec<_> = Spot::all().collect();
        for (index, spot) in spots.iter().enumerate() {
            let place = spot.rect();
            assert!(contains(screen, place.min) && contains(screen, place.max - 1));
            assert_eq!(Spot::at(place.center()), Some(*spot));
            for other in &spots[index + 1..] {
                let common = place.intersect(other.rect());
                assert!(common.is_empty(), "{spot:?} и {other:?}");
            }
        }
    }

    #[test]
    fn every_source_has_its_picture_on_the_glade() {
        let shown = &SOURCES[..MUSICIANS.len()];
        for (index, source) in shown.iter().enumerate() {
            assert!(shown[..index].iter().all(|one| one.icon != source.icon));
        }
        for source in &SOURCES {
            assert!(shown.iter().any(|one| one.icon == source.icon));
        }
    }

    #[test]
    fn arrows_go_between_buttons_and_stop_at_the_edge() {
        assert_eq!(Button::Play.neighbor(IVec2::X), Button::Exit);
        assert_eq!(Button::Exit.neighbor(IVec2::NEG_X), Button::Play);
        assert_eq!(Button::Exit.neighbor(IVec2::X), Button::Exit);
        assert_eq!(Button::Play.neighbor(IVec2::NEG_X), Button::Settings);
    }
}
