//! Где на поляне лежат кнопки, буквы и музыканты. Начало координат — левый верхний угол.

use bevy::math::{IRect, IVec2, Vec2};

use crate::{
    camera::UI_SIZE,
    ui::{contains, nearest, rect},
};

/// Сцена с героем стоит правее середины: слева список кнопок.
pub const STAGE_SHIFT: IVec2 = IVec2::new(48, 0);

/// Левый верхний угол первой кнопки, размер и шаг вниз.
const LIST: IVec2 = IVec2::new(13, 78);
const PLANK: IVec2 = IVec2::new(104, 17);
const PLANK_PITCH: i32 = 17;

/// Умеренно меняем пропорции сцены. В сильно вытянутом окне края дорисует поляна.
pub fn scale(area: IRect) -> Vec2 {
    let ratio = area.size().as_vec2() / UI_SIZE.as_vec2();
    let fit = ratio.min_element();
    ratio.min(Vec2::splat(fit * 1.15))
}

pub fn local(point: IVec2, area: IRect) -> IVec2 {
    let center = UI_SIZE.as_vec2() * 0.5;
    ((point.as_vec2() + 0.5 - center) / scale(area) + center)
        .floor()
        .as_ivec2()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Play,
    /// Выбор героя.
    Heroes,
    Settings,
    Exit,
}

impl Button {
    /// В браузере выходить некуда, поэтому двери там нет.
    pub const ALL: &[Self] = if cfg!(target_arch = "wasm32") {
        &[Self::Play, Self::Heroes, Self::Settings]
    } else {
        &[Self::Play, Self::Heroes, Self::Settings, Self::Exit]
    };

    pub fn name(self) -> &'static str {
        match self {
            Self::Play => "ИГРАТЬ",
            Self::Heroes => "ПЕРСОНАЖИ",
            Self::Settings => "НАСТРОЙКИ",
            Self::Exit => "ВЫХОД",
        }
    }

    pub fn rect(self) -> IRect {
        let top = LIST.y + PLANK_PITCH * self as i32;
        rect(LIST.x, top, PLANK.x, PLANK.y)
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
    /// Две группы по семь звучащих букв в Pixel Orchestra.
    Letter(usize),
    /// Источник на сцене, номер в `SOURCES`.
    Musician(usize),
}

pub const LETTERS: usize = 14;
pub const TITLE: IVec2 = IVec2::new(18, 5);

/// Границы глифов в верхней строке menu.png, в пикселях исходника.
pub const EDGES: [i32; LETTERS + 1] = [
    0, 160, 211, 299, 382, 458, 665, 735, 808, 911, 993, 1065, 1125, 1193, 1290,
];

/// Середины источников, порядок как в `SOURCES`. Последнего там, второго фонаря, на поляне нет:
/// оба выглядят одинаково.
pub const MUSICIANS: [IVec2; 11] = [
    IVec2::new(158, 132),
    IVec2::new(135, 123),
    IVec2::new(282, 132),
    IVec2::new(155, 113),
    IVec2::new(298, 114),
    IVec2::new(274, 111),
    IVec2::new(179, 140),
    IVec2::new(239, 138),
    IVec2::new(250, 114),
    IVec2::new(261, 135),
    IVec2::new(177, 117),
];

impl Spot {
    fn rect(self) -> IRect {
        match self {
            Self::Button(button) => button.rect(),
            Self::Letter(note) => {
                let x = EDGES[note] / 6;
                rect(TITLE.x + x, TITLE.y + 9, EDGES[note + 1] / 6 - x, 33)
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
    use crate::{
        synth::SOURCES,
        ui::{ICON_ROOM, big_width},
    };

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
        for pair in Button::ALL.windows(2) {
            assert_eq!(pair[0].neighbor(IVec2::Y), pair[1]);
            assert_eq!(pair[1].neighbor(IVec2::NEG_Y), pair[0]);
        }
        assert_eq!(Button::Exit.neighbor(IVec2::Y), Button::Exit);
        assert_eq!(Button::Play.neighbor(IVec2::X), Button::Play);
    }

    #[test]
    fn names_fit_the_planks_next_to_the_icons() {
        for button in Button::ALL {
            let room = PLANK.x - ICON_ROOM - 4;
            assert!(big_width(button.name()) <= room, "{button:?}");
        }
    }
}
