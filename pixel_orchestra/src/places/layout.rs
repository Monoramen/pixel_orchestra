//! Где в окошке лежат карточки прогулок и их кнопки. Начало координат — левый верхний угол.

use bevy::math::{IRect, IVec2};

use crate::{
    ui::{HEAD, close_rect, contains, nearest, rect},
    world::Location,
};

pub const TITLE: &str = "Куда пойдём?";

/// Карточка: открытка, имя, строка о месте и кнопки.
pub const CARD: IVec2 = IVec2::new(130, 118);
const GAP: i32 = 8;
const TOP: i32 = 14;
/// Открытка внутри карточки.
pub const PICTURE: IRect = rect(5, 5, 120, 48);
/// Верх имени и строки о месте внутри карточки.
pub const NAME_Y: i32 = 58;
pub const ABOUT_Y: i32 = 73;
const PLANK: IVec2 = IVec2::new(108, 15);

/// Куда можно пойти.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// Погулять по локации свободно.
    Free(Location),
    /// Прогулка-сценарий «Вечерние окна».
    Windows,
}

/// Какие карточки сейчас в окошке.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Cards {
    /// Прогулки-сценария нет.
    #[default]
    Free,
    /// Прогулка есть. `saved` — её уже начинали.
    Walk { saved: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Go(Location),
    /// Начать прогулку или продолжить её с того же места.
    Continue,
    New,
    /// Крестик: назад, на главный экран.
    Close,
}

impl Place {
    /// Название и строка о том, что там есть.
    pub fn names(self) -> [&'static str; 2] {
        match self {
            Self::Free(Location::Ramon) => ["Рамонь", "Дворец, парк и завод"],
            Self::Windows => ["Вечерние окна", "Кто играет в окнах?"],
        }
    }
}

impl Cards {
    pub fn all(self) -> &'static [Place] {
        const PLACES: [Place; 2] = [Place::Free(Location::ALL[0]), Place::Windows];
        match self {
            Self::Free => &PLACES[..1],
            Self::Walk { .. } => &PLACES,
        }
    }

    /// Окошко по числу карточек, стоит посередине холста.
    pub fn window(self) -> IRect {
        let count = self.all().len() as i32;
        let width = count * CARD.x + (count - 1) * GAP + 20;
        rect(160 - width / 2, TOP, width, HEAD + CARD.y + 12)
    }

    pub fn card(self, place: Place) -> IRect {
        let index = self.all().iter().position(|one| *one == place);
        let left = self.window().min.x + 10 + index.unwrap_or(0) as i32 * (CARD.x + GAP);
        rect(left, TOP + HEAD + 4, CARD.x, CARD.y)
    }

    pub fn buttons(self) -> impl Iterator<Item = Button> {
        let buttons: &[Button] = match self {
            Self::Free => &[Button::Close],
            Self::Walk { saved: false } => &[Button::Continue, Button::Close],
            Self::Walk { saved: true } => &[Button::Continue, Button::New, Button::Close],
        };
        [Button::Go(Location::ALL[0])]
            .into_iter()
            .chain(buttons.iter().copied())
    }

    pub fn at(self, point: IVec2) -> Option<Button> {
        let mut buttons = self.buttons();
        let hit = buttons.find(|button| contains(button.rect(self), point));
        // Нажать можно и на саму открытку.
        hit.or_else(|| {
            let places = self.all().iter();
            let mut pictures = places.map(|place| (*place, moved(PICTURE, self.card(*place).min)));
            let (place, _) = pictures.find(|(_, area)| contains(*area, point))?;
            Some(match place {
                Place::Free(location) => Button::Go(location),
                Place::Windows => Button::Continue,
            })
        })
    }
}

/// Место внутри карточки — в точках холста.
pub fn moved(area: IRect, by: IVec2) -> IRect {
    IRect::from_corners(area.min + by, area.max + by)
}

impl Button {
    pub fn name(self, cards: Cards) -> &'static str {
        match self {
            Self::Go(_) => "Гулять свободно",
            Self::Continue if cards == (Cards::Walk { saved: true }) => "Продолжить",
            Self::Continue => "Начать прогулку",
            Self::New => "Заново",
            Self::Close => "Закрыть",
        }
    }

    pub fn rect(self, cards: Cards) -> IRect {
        let (place, top) = match self {
            Self::Close => return close_rect(cards.window()),
            Self::Go(location) => (Place::Free(location), 84),
            Self::Continue => (Place::Windows, 84),
            Self::New => (Place::Windows, 101),
        };
        let card = cards.card(place);
        let left = card.min.x + (CARD.x - PLANK.x) / 2;
        rect(left, card.min.y + top, PLANK.x, PLANK.y)
    }

    /// Соседняя кнопка для стрелок и геймпада.
    pub fn neighbor(self, direction: IVec2, cards: Cards) -> Self {
        let buttons = cards.buttons().map(|button| (button, button.rect(cards)));
        nearest(self.rect(cards), direction, buttons).unwrap_or(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::Print;

    const CARDS: [Cards; 3] = [
        Cards::Free,
        Cards::Walk { saved: false },
        Cards::Walk { saved: true },
    ];

    #[test]
    fn buttons_fit_the_window_and_do_not_overlap() {
        for cards in CARDS {
            let window = cards.window();
            assert!(contains(rect(0, 0, 320, 180), window.min));
            assert!(contains(rect(0, 0, 320, 180), window.max - 1));
            let buttons: Vec<_> = cards.buttons().collect();
            for (index, button) in buttons.iter().enumerate() {
                let place = button.rect(cards);
                assert!(contains(window, place.min) && contains(window, place.max - 1));
                assert_eq!(cards.at(place.center()), Some(*button));
                if *button != Button::Close {
                    let width = Print::Text.width(button.name(cards));
                    assert!(width <= PLANK.x - 6, "{button:?}: {width}");
                }
                for other in &buttons[index + 1..] {
                    assert!(place.intersect(other.rect(cards)).is_empty());
                }
            }
            assert_eq!(cards.at(IVec2::ZERO), None);
        }
    }

    #[test]
    fn postcard_is_a_button_too() {
        for cards in CARDS {
            for place in cards.all() {
                let point = moved(PICTURE, cards.card(*place).min).center();
                let button = match place {
                    Place::Free(location) => Button::Go(*location),
                    Place::Windows => Button::Continue,
                };
                assert_eq!(cards.at(point), Some(button));
            }
        }
    }

    #[test]
    fn names_are_in_the_font_and_fit_the_card() {
        for place in (Cards::Walk { saved: true }).all() {
            let [name, about] = place.names();
            assert!(Print::Title.knows(name) && Print::Text.knows(about));
            assert!(Print::Title.width(name) <= CARD.x - 8, "{name}");
            assert!(Print::Text.width(about) <= CARD.x - 6, "{about}");
        }
    }

    #[test]
    fn arrows_reach_every_button() {
        for cards in CARDS {
            let mut reached = vec![Button::Go(Location::Ramon)];
            let mut next = 0;
            while next < reached.len() {
                for way in [IVec2::X, IVec2::Y, IVec2::NEG_X, IVec2::NEG_Y] {
                    let button = reached[next].neighbor(way, cards);
                    if !reached.contains(&button) {
                        reached.push(button);
                    }
                }
                next += 1;
            }
            assert_eq!(reached.len(), cards.buttons().count(), "{cards:?}");
        }
    }
}
