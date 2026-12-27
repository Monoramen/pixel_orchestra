//! Где в окошке лежат карточка локации и кнопка «назад». Начало координат — левый верхний угол.

use bevy::math::{IRect, IVec2};

use crate::{
    ui::{contains, nearest, rect},
    world::Location,
};

pub const PANEL: IRect = rect(70, 10, 180, 158);
/// Середина и верх заголовка.
pub const TITLE: IVec2 = IVec2::new(160, 18);
/// Открытка. Её размер знает и `tools/place_previews.py`.
pub const PICTURE: IRect = rect(88, 36, 144, 72);
/// Середина и верх строки под названием.
pub const ABOUT: IVec2 = IVec2::new(160, 135);

const PLANK: IVec2 = IVec2::new(144, 18);

/// Под открыткой плашка с названием, нажать можно на обе.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Go(Location),
    /// На поляну.
    Back,
}

/// Название и строка о том, что там есть.
pub fn names(location: Location) -> [&'static str; 2] {
    match location {
        Location::Ramon => ["РАМОНЬ", "ДВОРЕЦ, ПАРК И СКЛОН К ЗАВОДУ"],
    }
}

impl Button {
    pub fn all() -> impl Iterator<Item = Self> {
        let places = Location::ALL.iter().copied().map(Self::Go);
        places.chain([Self::Back])
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Go(location) => names(location)[0],
            Self::Back => "НАЗАД",
        }
    }

    /// Плашка с надписью.
    pub fn rect(self) -> IRect {
        let top = match self {
            Self::Go(_) => 112,
            Self::Back => 144,
        };
        rect(PICTURE.min.x, top, PLANK.x, PLANK.y)
    }

    fn area(self) -> IRect {
        match self {
            Self::Go(_) => self.rect().union(PICTURE),
            Self::Back => self.rect(),
        }
    }

    pub fn at(point: IVec2) -> Option<Self> {
        Self::all().find(|button| contains(button.area(), point))
    }

    /// Соседняя кнопка для стрелок и геймпада.
    pub fn neighbor(self, direction: IVec2) -> Self {
        let buttons = Self::all().map(|button| (button, button.rect()));
        nearest(self.rect(), direction, buttons).unwrap_or(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::{ICON_ROOM, big_width, font};

    #[test]
    fn buttons_fit_the_panel_and_do_not_overlap() {
        let buttons: Vec<_> = Button::all().collect();
        for (index, button) in buttons.iter().enumerate() {
            let place = button.area();
            assert!(contains(PANEL, place.min) && contains(PANEL, place.max - 1));
            assert_eq!(Button::at(place.center()), Some(*button));
            assert!(big_width(button.name()) <= PLANK.x - ICON_ROOM - 4);
            for other in &buttons[index + 1..] {
                assert!(place.intersect(other.area()).is_empty());
            }
        }
        assert_eq!(Button::at(IVec2::ZERO), None);
    }

    #[test]
    fn names_are_in_the_font_and_fit_the_panel() {
        for location in Location::ALL {
            let [name, about] = names(*location);
            assert!(name.chars().chain(about.chars()).all(font::is_known));
            assert!(font::width(about) <= PANEL.width() - 12);
        }
    }

    #[test]
    fn arrows_go_between_the_card_and_the_back_button() {
        let card = Button::Go(Location::Ramon);
        assert_eq!(card.neighbor(IVec2::Y), Button::Back);
        assert_eq!(Button::Back.neighbor(IVec2::NEG_Y), card);
        assert_eq!(Button::Back.neighbor(IVec2::Y), Button::Back);
        assert_eq!(card.neighbor(IVec2::X), card);
    }
}
