//! Топор в руках героя: общая форма для всех обликов и светлый след от взмаха.

use bevy::math::{Vec2, Vec3};

use super::{
    hero::{GROUND_TO_CENTER, HERO_SIZE, TILT},
    palette,
    pixels::PixelSheet,
};

/// От кисти до обуха.
const LENGTH: f32 = 8.5;
/// Сколько топорища торчит за кистью.
const TAIL: f32 = 2.0;
/// Сколько прежних мест лезвия помнит след.
pub const TRAIL_POINTS: usize = 8;
const TRAIL_ALPHA: f32 = 170.0;
/// Ширина следа в пикселях мира.
const TRAIL_WIDTH: f32 = 3.5;

#[derive(Debug, Clone, Copy)]
pub struct Axe {
    pub hand: Vec3,
    /// Вдоль топорища и туда, куда смотрит лезвие. Длина 1.
    pub way: Vec3,
    pub edge: Vec3,
    /// 0 — убран, 1 — вынут целиком.
    pub size: f32,
    /// Места лезвия и направления топорища, от нынешнего к старым.
    pub trail: Option<[(Vec3, Vec3); TRAIL_POINTS]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Material {
    Wood,
    Steel,
}

/// Кусок топора: две точки, у каждой своя толщина.
pub struct Piece {
    pub from: (Vec3, f32),
    pub to: (Vec3, f32),
    pub material: Material,
}

impl Axe {
    pub fn pieces(&self) -> [Piece; 3] {
        let place =
            |along: f32, out: f32| self.hand + (self.way * along + self.edge * out) * self.size;
        let piece = |from, to, material| Piece { from, to, material };
        [
            piece(
                (place(-TAIL, 0.0), 0.8),
                (place(LENGTH + 0.6, 0.0), 0.8),
                Material::Wood,
            ),
            // Обух, затем лезвие: к краю оно шире.
            piece(
                (place(LENGTH - 0.8, -1.2), 1.1),
                (place(LENGTH - 0.8, 1.0), 1.2),
                Material::Steel,
            ),
            piece(
                (place(LENGTH + 0.4, 3.2), 1.0),
                (place(LENGTH - 2.4, 3.2), 1.0),
                Material::Steel,
            ),
        ]
    }

    /// Топор, опущенный вместе с руками.
    pub fn lowered(self, down: f32) -> Self {
        let lower = |place: Vec3| place - Vec3::Z * down;
        Self {
            hand: lower(self.hand),
            trail: self
                .trail
                .map(|trail| trail.map(|(place, way)| (lower(place), way))),
            ..self
        }
    }

    /// Тот же топор в руках у героя, который крупнее в `zoom` раз. Сам топор не растёт:
    /// на замахе он вышел бы за край картинки.
    pub fn held_by_larger(self, zoom: f32) -> Self {
        let moved = |(place, way): (Vec3, Vec3)| {
            let hand = place - Self::blade(Vec3::ZERO, way);
            (Self::blade(hand * zoom, way), way)
        };
        Self {
            hand: self.hand * zoom,
            trail: self.trail.map(|trail| trail.map(moved)),
            ..self
        }
    }

    /// Место лезвия для следа.
    pub fn blade(hand: Vec3, way: Vec3) -> Vec3 {
        hand + way * (LENGTH + 0.5)
    }

    /// Рисует след на пустых местах готовой картинки.
    pub fn paint_trail(&self, sheet: &mut PixelSheet) {
        let Some(trail) = self.trail else {
            return;
        };
        let detail = (sheet.width / HERO_SIZE) as f32;
        let side = sheet.width as i32;
        let [red, green, blue, _] = palette::rgba('w').expect("цвет есть в палитре");
        let middle = HERO_SIZE as f32 / 2.0;
        let project = |place: Vec3| {
            let up = place.y * TILT + place.z;
            Vec2::new(middle + place.x, middle + GROUND_TO_CENTER - up) * detail
        };
        for (index, pair) in trail.windows(2).enumerate() {
            let [(a, way_a), (b, way_b)] = [pair[0], pair[1]];
            let steps = (project(a).distance(project(b)) * 2.0).ceil() as i32;
            for step in 0..steps {
                let part = step as f32 / steps as f32;
                // Старый конец следа тоньше и прозрачнее.
                let left = 1.0 - (index as f32 + part) / (TRAIL_POINTS - 1) as f32;
                let (place, way) = (a.lerp(b, part), way_a.lerp(way_b, part));
                let width = TRAIL_WIDTH * left;
                for inward in 0..=(width * detail * 2.0) as i32 {
                    let inward = inward as f32 / (detail * 2.0);
                    let at = project(place - way * inward).floor().as_ivec2();
                    if at.min_element() < 1 || at.max_element() >= side - 1 {
                        continue;
                    }
                    let start = ((at.y * side + at.x) * 4) as usize;
                    let pixel = &mut sheet.rgba[start..start + 4];
                    if pixel[3] == 0 {
                        let alpha = (TRAIL_ALPHA * left) as u8;
                        pixel.copy_from_slice(&[red, green, blue, alpha]);
                    }
                }
            }
        }
    }
}
