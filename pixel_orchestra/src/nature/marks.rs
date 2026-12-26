//! Следы на песке, брызги и круги на воде. Без ECS.

use bevy::math::{IVec2, Vec2, Vec3, Vec3Swizzles};

use super::Dice;
use crate::art::hero::TILT;

/// Сколько секунд держится след: на песке его заносит ветер, на снегу он лежит дольше.
const SAND_SECONDS: f32 = 40.0;
const SNOW_SECONDS: f32 = 120.0;
const MOST_PRINTS: usize = 500;
const GRAVITY: f32 = 260.0;
const MOST_DROPS: usize = 300;
pub const RING_SECONDS: f32 = 0.9;

#[derive(Debug, Clone, Copy)]
pub struct Print {
    pub at: IVec2,
    /// Куда смотрит носок, на земле. Длина 1.
    way: Vec2,
    age: f32,
    pub on_snow: bool,
}

/// Какая часть следа видна в пикселе.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tread {
    /// Дальний край вмятины: он в тени.
    Shade,
    Bottom,
    /// Выдавленный край, на него падает свет.
    Rim,
}

/// Дальше стольких пикселей от середины следа ничего нет.
pub const PRINT_REACH: i32 = 6;

impl Print {
    /// Сколько от следа осталось, от 1 до 0.
    pub fn left(&self) -> f32 {
        1.0 - self.age / self.seconds()
    }

    fn seconds(&self) -> f32 {
        if self.on_snow {
            SNOW_SECONDS
        } else {
            SAND_SECONDS
        }
    }

    /// Вдавлен ли пиксель: широкая подошва и отдельно каблук.
    fn is_deep(&self, step: IVec2) -> bool {
        let ground = step.as_vec2() / Vec2::new(1.0, TILT);
        let place = Vec2::new(ground.dot(self.way), ground.dot(self.way.perp()));
        let inside =
            |middle: f32, size: Vec2| ((place - Vec2::X * middle) / size).length_squared() <= 1.0;
        inside(1.4, Vec2::new(2.9, 2.0)) || inside(-3.0, Vec2::new(1.6, 1.7))
    }

    /// `step` — пиксель относительно места следа, Y вверх.
    pub fn tread(&self, step: IVec2) -> Option<Tread> {
        if self.is_deep(step) {
            let is_edge = !self.is_deep(step + IVec2::Y);
            return Some(if is_edge { Tread::Shade } else { Tread::Bottom });
        }
        let is_rim = self.is_deep(step + IVec2::Y) || self.is_deep(step + IVec2::NEG_X);
        is_rim.then_some(Tread::Rim)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Drop {
    pub place: Vec3,
    velocity: Vec3,
    pub color: char,
}

#[derive(Debug, Clone, Copy)]
pub struct Ring {
    pub center: Vec2,
    pub age: f32,
    /// Радиус в конце.
    pub size: f32,
}

#[derive(Debug, Default)]
pub struct Marks {
    pub prints: Vec<Print>,
    pub drops: Vec<Drop>,
    pub rings: Vec<Ring>,
}

impl Marks {
    pub fn step(&mut self, place: Vec2, facing: Vec2, on_snow: bool) {
        if self.prints.len() == MOST_PRINTS {
            self.prints.remove(0);
        }
        self.prints.push(Print {
            at: place.floor().as_ivec2(),
            way: (facing / Vec2::new(1.0, TILT)).normalize_or(Vec2::X),
            age: 0.0,
            on_snow,
        });
    }

    /// Снег растаял, и следов на нём больше нет.
    pub fn melt(&mut self) {
        self.prints.retain(|print| !print.on_snow);
    }

    pub fn ring(&mut self, center: Vec2, size: f32) {
        let age = 0.0;
        self.rings.push(Ring { center, age, size });
    }

    /// Подбрасывает брызги или песок. `push` — куда их сносит, `power` — скорость вверх.
    pub fn spray(
        &mut self,
        place: Vec2,
        push: Vec2,
        power: f32,
        count: usize,
        colors: &[char],
        dice: &mut Dice,
    ) {
        for _ in 0..count.min(MOST_DROPS - self.drops.len()) {
            let way = Vec2::from_angle(dice.roll() * std::f32::consts::TAU);
            let across = push + way * power * (0.15 + 0.35 * dice.roll());
            self.drops.push(Drop {
                place: (place + way * 2.0).extend(1.0),
                velocity: across.extend(power * (0.6 + 0.5 * dice.roll())),
                color: dice.pick(colors),
            });
        }
    }

    /// Щепки из-под топора: летят в сторону `push` веером.
    pub fn chip(
        &mut self,
        place: Vec3,
        push: Vec2,
        count: usize,
        colors: &[char],
        dice: &mut Dice,
    ) {
        for _ in 0..count.min(MOST_DROPS - self.drops.len()) {
            let fan = push.rotate(Vec2::from_angle((dice.roll() - 0.5) * 2.2));
            self.drops.push(Drop {
                place,
                velocity: (fan * (0.4 + 0.9 * dice.roll())).extend(20.0 + 65.0 * dice.roll()),
                color: dice.pick(colors),
            });
        }
    }

    /// `is_washed` — смыла ли след волна, `is_water` — упала ли капля в воду.
    pub fn advance(
        &mut self,
        seconds: f32,
        is_washed: impl Fn(IVec2) -> bool,
        is_water: impl Fn(IVec2) -> bool,
    ) {
        for print in &mut self.prints {
            print.age += seconds;
        }
        self.prints
            .retain(|print| print.left() > 0.0 && !is_washed(print.at));

        for ring in &mut self.rings {
            ring.age += seconds;
        }
        self.rings.retain(|ring| ring.age < RING_SECONDS);

        let rings = &mut self.rings;
        self.drops.retain_mut(|drop| {
            drop.velocity.z -= GRAVITY * seconds;
            drop.place += drop.velocity * seconds;
            let flying = drop.place.z > 0.0;
            let center = drop.place.xy();
            if !flying && is_water(center.floor().as_ivec2()) {
                let (age, size) = (0.0, 3.0);
                rings.push(Ring { center, age, size });
            }
            flying
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wave_washes_only_the_prints_it_reaches() {
        let mut marks = Marks::default();
        marks.step(Vec2::new(5.0, 0.0), Vec2::X, false);
        marks.step(Vec2::new(50.0, 0.0), Vec2::X, false);
        marks.advance(0.1, |at| at.x < 10, |_| false);
        assert_eq!(marks.prints.len(), 1);
        assert_eq!(marks.prints[0].at.x, 50);
        marks.advance(SAND_SECONDS, |_| false, |_| false);
        assert!(marks.prints.is_empty());
    }

    #[test]
    fn print_is_a_long_sole_with_a_heel_pointing_where_the_hero_looks() {
        for facing in [Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::new(1.0, 0.8)] {
            let mut marks = Marks::default();
            marks.step(Vec2::ZERO, facing, true);
            let print = marks.prints[0];
            let near = -PRINT_REACH..=PRINT_REACH;
            let dots: Vec<_> = near
                .clone()
                .flat_map(|y| near.clone().map(move |x| IVec2::new(x, y)))
                .filter_map(|step| Some((step, print.tread(step)?)))
                .collect();
            // Рисунок целиком внутри квадрата, который обходит кисть.
            assert!(
                dots.iter()
                    .all(|(step, _)| step.abs().max_element() < PRINT_REACH),
                "{facing}"
            );
            let deep = dots.into_iter().filter(|(_, tread)| *tread != Tread::Rim);
            let along = |step: &IVec2| step.as_vec2().dot(facing.normalize());
            let (toe, heel): (Vec<_>, Vec<_>) = deep.partition(|(step, _)| along(step) > -1.2);
            assert!(toe.len() > heel.len() && heel.len() >= 5, "{facing}");
            assert!(toe.len() + heel.len() >= 18, "{facing}");
        }
    }

    #[test]
    fn drops_fall_and_leave_rings_only_on_water() {
        for (is_water, expected) in [(true, 8), (false, 0)] {
            let (mut marks, mut dice) = (Marks::default(), Dice::default());
            marks.spray(Vec2::ZERO, Vec2::ZERO, 60.0, 8, &['O'], &mut dice);
            let mut rings = 0;
            for _ in 0..60 {
                marks.advance(1.0 / 60.0, |_| false, |_| is_water);
                rings = rings.max(marks.rings.len());
            }
            assert!(marks.drops.is_empty());
            assert_eq!(rings, expected);
        }
    }
}
