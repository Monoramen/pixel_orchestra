//! Земля для обеих карт. Место на карте — в точках самого подробного рисунка, ось Y вниз. Без ECS.
//!
//! В мире с лесом и пляжем точка — это тайл из [`Atlas`]. В усадьбе рисунок готов заранее
//! (`survey`), а где герой уже был, помнит [`Fog`].

use bevy::prelude::*;

use super::atlas::Atlas;
use crate::{
    art::palette,
    world::{
        TILE_SIZE,
        survey::{self, LEVELS, SIDE, Survey},
    },
};

/// Сторона клетки тумана в точках рисунка.
pub const FOG_CELL: i32 = 8;
/// Клеток тумана в стороне карты.
pub const FOG_SIDE: i32 = SIDE / FOG_CELL;
/// На таком расстоянии от героя туман расходится. Мини-карта видит не дальше.
pub const FOG_SIGHT: f32 = 180.0;

/// Туман над усадьбой: где героя ещё не было.
#[derive(Resource)]
pub struct Fog(Vec<bool>);

impl Default for Fog {
    fn default() -> Self {
        Self(vec![false; (FOG_SIDE * FOG_SIDE) as usize])
    }
}

impl Fog {
    /// Разгоняет туман вокруг героя.
    pub fn look_around(&mut self, hero: Vec2) {
        let cell = |place: Vec2| (place / FOG_CELL as f32).floor().as_ivec2();
        let low = cell(hero - FOG_SIGHT).max(IVec2::ZERO);
        let high = cell(hero + FOG_SIGHT).min(IVec2::splat(FOG_SIDE - 1));
        for y in low.y..=high.y {
            for x in low.x..=high.x {
                let middle = (IVec2::new(x, y).as_vec2() + 0.5) * FOG_CELL as f32;
                if middle.distance(hero) <= FOG_SIGHT {
                    self.0[(y * FOG_SIDE + x) as usize] = true;
                }
            }
        }
    }

    pub fn is_open(&self, place: Vec2) -> bool {
        let cell = (place / FOG_CELL as f32).floor().as_ivec2();
        let is_here = cell.min_element() >= 0 && cell.max_element() < FOG_SIDE;
        is_here && self.0[(cell.y * FOG_SIDE + cell.x) as usize]
    }

    pub fn cells(&self) -> impl Iterator<Item = bool> {
        self.0.iter().copied()
    }
}

/// Какой рисунок взять и сколько пикселей экрана занимает его точка.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scale {
    pub level: usize,
    pub pixels: i32,
}

impl Scale {
    pub const fn new(level: usize, pixels: i32) -> Self {
        Self { level, pixels }
    }

    /// Пикселей экрана в точке самого подробного рисунка.
    pub fn zoom(self) -> f32 {
        self.pixels as f32 / (1 << self.level) as f32
    }

    /// Точка рисунка, в которой лежит место.
    pub fn dot(self, place: Vec2) -> IVec2 {
        (place / (1 << self.level) as f32).floor().as_ivec2()
    }
}

#[derive(Clone, Copy)]
pub enum Land<'a> {
    Tiles(&'a Atlas),
    /// Рисунок готовится в фоне, поначалу его нет.
    Estate(Option<&'a Survey>, &'a Fog),
}

impl Land<'_> {
    /// Где на карте точка мира.
    pub fn place(self, world: Vec2) -> Vec2 {
        match self {
            Self::Tiles(_) => world * Vec2::new(1.0, -1.0) / TILE_SIZE,
            Self::Estate(..) => survey::place(world),
        }
    }

    pub fn place_of_tile(self, tile: IVec2) -> Vec2 {
        self.place((tile.as_vec2() + 0.5) * TILE_SIZE)
    }

    /// Направление на экране — направление на карте. Обе оси Y вверх.
    pub fn way(self, screen: Vec2) -> Vec2 {
        match self {
            Self::Tiles(_) => screen,
            Self::Estate(..) => survey::way(screen),
        }
    }

    /// Был ли здесь герой.
    pub fn is_open(self, place: Vec2) -> bool {
        match self {
            Self::Tiles(atlas) => atlas.at(tile_of(place.floor().as_ivec2())).is_some(),
            Self::Estate(_, fog) => fog.is_open(place),
        }
    }

    /// Цвет точки рисунка. `None` — здесь ничего не известно.
    pub fn color(self, level: usize, dot: IVec2) -> Option<[u8; 4]> {
        match self {
            Self::Tiles(atlas) => palette::rgba(atlas.at(tile_of(dot))?),
            Self::Estate(survey, _) => {
                let sheet = survey?.level(level);
                let side = sheet.width as i32;
                let is_here = dot.min_element() >= 0 && dot.max_element() < side;
                let start = ((dot.y * side + dot.x) * 4) as usize;
                is_here.then(|| std::array::from_fn(|part| sheet.rgba[start + part]))
            }
        }
    }

    /// Масштаб мини-карты, если в точке интерфейса `point` пикселей экрана.
    pub fn small_scale(self, point: i32) -> Scale {
        match self {
            // В точке интерфейса не больше 2×2 тайлов: дальше герой не видел.
            Self::Tiles(_) => Scale::new(0, (point + 1) / 2),
            Self::Estate(..) => match point {
                ..=2 => Scale::new(2, 1),
                3..=4 => Scale::new(1, 1),
                5..=8 => Scale::new(0, 1),
                _ => Scale::new(0, 2),
            },
        }
    }

    /// Три масштаба большой карты в окне такого размера: первый показывает как можно больше.
    pub fn scales(self, window: UVec2) -> [Scale; 3] {
        match self {
            Self::Tiles(_) => {
                let pixels = (window.y as i32 / 360).max(2);
                [1, 2, 4].map(|times| Scale::new(0, pixels * times))
            }
            Self::Estate(..) => {
                const ALL: [Scale; LEVELS + 2] = [
                    Scale::new(2, 1),
                    Scale::new(1, 1),
                    Scale::new(0, 1),
                    Scale::new(0, 2),
                    Scale::new(0, 4),
                ];
                let is_whole = |scale: &Scale| SIDE as f32 * scale.zoom() <= window.y as f32;
                let first = ALL[..3].iter().rposition(is_whole).unwrap_or(0);
                [ALL[first], ALL[first + 1], ALL[first + 2]]
            }
        }
    }
}

/// Тайл под точкой карты: у мира ось Y вверх.
fn tile_of(dot: IVec2) -> IVec2 {
    IVec2::new(dot.x, -dot.y - 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fog_clears_around_the_hero_and_stays_clear() {
        let mut fog = Fog::default();
        let hero = Vec2::new(600.0, 700.0);
        assert!(!fog.is_open(hero));
        fog.look_around(hero);
        assert!(fog.is_open(hero + Vec2::X * (FOG_SIGHT - 10.0)));
        assert!(!fog.is_open(hero + Vec2::X * (FOG_SIGHT + 10.0)));
        // У края карты клеток меньше, но ничего не ломается.
        fog.look_around(Vec2::splat(SIDE as f32 + 50.0));
        assert!(fog.is_open(hero) && fog.is_open(Vec2::splat(SIDE as f32 - 1.0)));
        assert!(!fog.is_open(Vec2::splat(SIDE as f32 + 1.0)));
    }

    #[test]
    fn whole_estate_fits_the_window_and_every_next_scale_is_twice_closer() {
        let fog = Fog::default();
        for (width, height) in [(1280, 720), (1920, 1080), (2560, 1440), (3840, 2160)] {
            for land in [Land::Estate(None, &fog), Land::Tiles(&Atlas::default())] {
                let zooms = land.scales(UVec2::new(width, height)).map(Scale::zoom);
                assert!(zooms[1] == 2.0 * zooms[0] && zooms[2] == 2.0 * zooms[1]);
                if matches!(land, Land::Estate(..)) {
                    let side = SIDE as f32 * zooms[0];
                    assert!(side <= height as f32 && side * 2.5 > height as f32);
                }
            }
        }
    }
}
