//! Места в меню сочинителя. Начало координат — левый верхний угол холста, меню прижато к левому краю.

use bevy::math::{IRect, IVec2, Vec2};

use crate::{
    song::ramon::composer::Genre,
    ui::{contains, font, rect},
};

/// Под плашкой цели.
pub const PANEL: IRect = rect(0, 33, 136, 132);
/// Крестик. Открывает меню кнопка «Сочинитель», она в `hud`.
const CLOSE: IRect = rect(119, 36, 12, 11);
/// Левый край и верх заголовка.
pub const TITLE: IVec2 = IVec2::new(8, 37);
/// Полоса со схемой трека и подпись под ней.
pub const FORM: IRect = rect(8, 61, 120, 7);
pub const SECTION: i32 = 71;
/// Квинтовый круг: снаружи мажор, внутри минор.
pub const CIRCLE: IVec2 = IVec2::new(42, 113);
pub const OUTER: f32 = 30.0;
pub const INNER: f32 = 19.0;
pub const RIM: i32 = 36;
pub const DIVIDER: i32 = 24;
pub const HUB: i32 = 13;
/// Справа от круга: тональность и темп.
pub const SIDE: IRect = rect(81, 80, 48, 64);
const GENRES: IVec2 = IVec2::new(5, 150);

/// На что можно нажать.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Close,
    /// Следующий (`true`) или прошлый трек каталога.
    Track(bool),
    /// Место на квинтовом круге и минор ли это.
    Key(u8, bool),
    /// Тональность выбирает трек и место прогулки.
    AnyKey,
    Tempo(bool),
    /// Темп выбирает трек.
    AnyTempo,
    /// `None` — стиль выбирает трек.
    Genre(Option<Genre>),
    /// Просто меню: нажатие в мир не проходит.
    Panel,
}

/// Кнопки стилей слева направо.
pub const STYLES: [Option<Genre>; 5] = [
    None,
    Some(Genre::Ambient),
    Some(Genre::Idm),
    Some(Genre::Song),
    Some(Genre::Club),
];

pub fn style_name(genre: Option<Genre>) -> &'static str {
    genre.map_or("Сам", Genre::name)
}

/// Середина тональности на круге: до мажор наверху, дальше по часовой стрелке.
pub fn on_circle(fifths: u8, is_minor: bool) -> IVec2 {
    let turn = f32::from(fifths) / 12.0 * std::f32::consts::TAU;
    let radius = if is_minor { INNER } else { OUTER };
    CIRCLE
        + (Vec2::new(turn.sin(), -turn.cos()) * radius)
            .round()
            .as_ivec2()
}

impl Target {
    /// Одна геометрия для рисунка и мыши. Граница сектора проходит на полпути между нотами.
    pub fn key_at(point: IVec2) -> Option<Self> {
        Self::key_along((point - CIRCLE).as_vec2())
    }

    /// То же по расстоянию от середины круга.
    pub fn key_along(delta: Vec2) -> Option<Self> {
        let far = delta.length();
        if !(HUB as f32..=RIM as f32).contains(&far) {
            return None;
        }
        let turn = delta.x.atan2(-delta.y) / std::f32::consts::TAU;
        let fifths = ((turn * 12.0).round() as i32).rem_euclid(12) as u8;
        Some(Self::Key(fifths, far < DIVIDER as f32))
    }

    /// Всё, кроме самого меню.
    pub fn all() -> impl Iterator<Item = Self> {
        let keys = (0..12).flat_map(|at| [Self::Key(at, false), Self::Key(at, true)]);
        [Self::Close, Self::AnyKey, Self::AnyTempo]
            .into_iter()
            .chain([false, true].map(Self::Track))
            .chain([false, true].map(Self::Tempo))
            .chain(STYLES.map(Self::Genre))
            .chain(keys)
    }

    pub fn rect(self) -> IRect {
        match self {
            Self::Close => CLOSE,
            Self::Panel => PANEL,
            Self::Track(false) => rect(5, 49, 62, 11),
            Self::Track(true) => rect(67, 49, 62, 11),
            Self::Key(at, is_minor) => {
                let half = if is_minor {
                    IVec2::splat(4)
                } else {
                    IVec2::new(6, 5)
                };
                let middle = on_circle(at, is_minor);
                IRect::from_corners(middle - half, middle + half + 1)
            }
            Self::AnyKey => rect(SIDE.min.x, SIDE.min.y + 16, SIDE.width(), 11),
            Self::Tempo(false) => rect(SIDE.min.x, SIDE.min.y + 39, 24, 12),
            Self::Tempo(true) => rect(SIDE.min.x + 24, SIDE.min.y + 39, 24, 12),
            Self::AnyTempo => rect(SIDE.min.x, SIDE.min.y + 53, SIDE.width(), 11),
            Self::Genre(genre) => {
                let width = |one: Option<Genre>| font::width(style_name(one)) + 5;
                let before = STYLES.iter().take_while(|one| **one != genre);
                let left: i32 = before.map(|one| width(*one) + 1).sum();
                rect(GENRES.x + left, GENRES.y, width(genre), 11)
            }
        }
    }

    /// `slide` — на сколько точек меню сейчас сдвинуто влево.
    pub fn at(point: IVec2, slide: i32) -> Option<Self> {
        let point = point + IVec2::X * slide;
        Self::key_at(point).or_else(|| {
            Self::all()
                .filter(|target| !matches!(target, Self::Key(..)))
                .find(|target| contains(target.rect(), point))
                .or(contains(PANEL, point).then_some(Self::Panel))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_fits_and_can_be_pressed() {
        for target in Target::all() {
            let place = target.rect();
            let room = PANEL.inflate(-3);
            assert!(
                contains(room, place.min) && contains(room, place.max - 1),
                "{target:?}: {place:?}"
            );
            assert_eq!(Target::at(place.center(), 0), Some(target));
        }
        // Соседи на внешнем круге и кнопки не закрывают друг друга.
        let plain: Vec<_> = Target::all()
            .filter(|one| !matches!(one, Target::Key(_, true)))
            .collect();
        for (index, one) in plain.iter().enumerate() {
            for other in &plain[index + 1..] {
                let both = one.rect().intersect(other.rect());
                assert!(both.is_empty(), "{one:?} {other:?}");
            }
        }
    }

    #[test]
    fn circle_sectors_follow_the_two_rings_when_sliding() {
        for at in 0..12 {
            for minor in [false, true] {
                let center = on_circle(at, minor);
                for by in [IVec2::X, IVec2::Y, -IVec2::X, -IVec2::Y] {
                    let point = center + by * 3 - IVec2::X * 4;
                    assert_eq!(Target::at(point, 4), Some(Target::Key(at, minor)));
                }
            }
        }
        assert_eq!(Target::at(CIRCLE, 0), Some(Target::Panel));
    }

    #[test]
    fn closed_menu_is_not_pressed() {
        let slide = PANEL.width();
        for area in [CLOSE, PANEL] {
            assert_eq!(Target::at(area.center(), slide), None);
        }
    }
}
