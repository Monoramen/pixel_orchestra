//! Поза героя, общая для всех обликов. Рисует её `folk`.
//!
//! Оси позы: X вправо, Y от зрителя, Z вверх; ноль — земля под героем.

use bevy::math::{Vec2, Vec3};

use super::axe::Axe;

/// Сторона картинки. Вокруг героя есть место для хвоста, шарфа и топора.
pub const HERO_SIZE: usize = 48;
/// Рост вместе с головным убором.
pub const HERO_HEIGHT: f32 = 32.0;
/// Насколько середина картинки выше земли под ногами.
pub const GROUND_TO_CENTER: f32 = 16.0;
/// Во сколько раз земля на экране сжата по вертикали: мы смотрим сверху наискось.
pub const TILT: f32 = 0.8;

pub const CAPE_ROWS: usize = 6;
pub const CAPE_COLUMNS: usize = 5;

/// Дело, которое видно по всей фигуре. Показывают его герои с готовыми кадрами.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deed {
    Crouch,
    /// Тянется к предмету и берёт его.
    Reach,
    Fall,
}

/// Поза героя. У ног и рук сначала левая, потом правая.
#[derive(Debug, Clone, Copy)]
pub struct Figure {
    pub hips: Vec3,
    pub chest: Vec3,
    pub head: Vec3,
    /// Куда повёрнуты таз и голова, длина 1.
    pub forward: Vec2,
    pub look: Vec2,
    /// Бедро, колено, щиколотка.
    pub legs: [[Vec3; 3]; 2],
    pub toes: [Vec3; 2],
    /// Плечо, локоть, кисть.
    pub arms: [[Vec3; 3]; 2],
    /// Ряды от плеч к подолу.
    pub cape: [[Vec3; CAPE_COLUMNS]; CAPE_ROWS],
    pub eyes_closed: bool,
    /// Секунд с начала: по ним покачивается то, что живёт само, например шарф.
    pub clock: f32,
    /// Место в цикле из двух шагов, от 0 до 1.
    pub phase: f32,
    /// 0 — стоит, 1 — идёт.
    pub going: f32,
    /// 0 — шаг, 1 — бег.
    pub run: f32,
    /// Скорость по высоте в прыжке, вверх — больше нуля.
    pub climb: f32,
    /// Ветер: направление на экране, длина от 0 до 1.
    pub breeze: Vec2,
    /// Топор в правой руке, если он вынут.
    pub axe: Option<Axe>,
    /// Чем занят и какая доля движения прошла, от 0 до 1.
    pub deed: Option<(Deed, f32)>,
    /// В прыжке тень рисуется отдельно: она остаётся на земле.
    pub airborne: bool,
}
