//! Плащ: лёгкие точки, которые отстают от героя и качаются. Без ECS.
//! Сам плащ не рисуется: его подол шевелит листья.
//!
//! Точки хранятся относительно героя, а их скорости — относительно земли, поэтому
//! на ходу ткань сама уносится назад. Оси: X вправо, Y от зрителя, Z вверх.

use bevy::math::{Vec2, Vec3};

use crate::art::hero::{CAPE_COLUMNS, CAPE_ROWS};

/// Ткань падает медленнее камня: иначе плащ висит, как доска.
const GRAVITY: f32 = 330.0;
/// Сопротивление воздуха, в секунду.
const AIR: f32 = 4.6;
/// Длина плаща и его ширина у плеч и у подола.
const CAPE_LENGTH: f32 = 14.0;
const TOP_WIDTH: f32 = 8.5;
const HEM_WIDTH: f32 = 16.0;
/// С какой силой края плаща обнимают тело.
const WRAP: f32 = 45.0;
/// С какой силой самый сильный ветер тянет подол.
const CAPE_GALE: f32 = 260.0;
const LINK_PASSES: usize = 4;
/// Ближе к спине ткань не подходит.
const BACK: f32 = 2.6;

/// Тело, за которым летит ткань.
#[derive(Debug, Clone, Copy)]
pub struct Wearer {
    pub hips: Vec3,
    pub chest: Vec3,
    /// Куда повёрнуты плечи, длина 1.
    pub shoulders: Vec2,
}

/// Чем дышит воздух вокруг.
#[derive(Debug, Clone, Copy)]
pub struct Air {
    /// На сколько герой сдвинулся за этот шаг.
    pub shift: Vec3,
    /// Сила трепета от 0 до 1.
    pub flutter: f32,
    pub clock: f32,
    /// Ветер, длина от 0 до 1.
    pub wind: Vec3,
}

#[derive(Debug, Clone, Copy, Default)]
struct Point {
    place: Vec3,
    velocity: Vec3,
}

#[derive(Debug, Clone)]
pub struct Cape([[Point; CAPE_COLUMNS]; CAPE_ROWS]);

impl Cape {
    /// Плащ спокойно висит за спиной.
    pub fn new(wearer: &Wearer) -> Self {
        let link = CAPE_LENGTH / (CAPE_ROWS - 1) as f32;
        Self(std::array::from_fn(|row| {
            std::array::from_fn(|column| Point {
                place: pin(wearer, column) - Vec3::Z * link * row as f32,
                velocity: Vec3::ZERO,
            })
        }))
    }

    /// Место и скорость нижнего ряда точек.
    pub fn hem(&self) -> [(Vec3, Vec3); CAPE_COLUMNS] {
        self.0[CAPE_ROWS - 1].map(|point| (point.place, point.velocity))
    }

    pub fn places(&self) -> [[Vec3; CAPE_COLUMNS]; CAPE_ROWS] {
        self.0.map(|row| row.map(|point| point.place))
    }

    pub fn step(&mut self, wearer: &Wearer, air: Air, seconds: f32) {
        let old = self.places();
        let slow = (-AIR * seconds).exp();
        let forward = wearer.shoulders.extend(0.0);
        for (row, points) in self.0.iter_mut().enumerate().skip(1) {
            let loose = row as f32 / (CAPE_ROWS - 1) as f32;
            for (column, point) in points.iter_mut().enumerate() {
                // Волна бежит от плеч к подолу.
                let wave = air.clock * 11.0 - row as f32 * 1.1 + column as f32 * 0.8;
                let side = column as f32 / (CAPE_COLUMNS - 1) as f32 * 2.0 - 1.0;
                let wind = wave.sin() * loose * (18.0 + 230.0 * air.flutter);
                let push = forward * (wind + WRAP * side * side) + air.wind * CAPE_GALE * loose;
                point.velocity += (push - Vec3::Z * GRAVITY) * seconds;
                point.velocity *= slow;
                point.place += point.velocity * seconds - air.shift;
            }
        }

        for (column, point) in self.0[0].iter_mut().enumerate() {
            point.place = pin(wearer, column);
        }
        let link = CAPE_LENGTH / (CAPE_ROWS - 1) as f32;
        for _ in 0..LINK_PASSES {
            for row in 1..CAPE_ROWS {
                let part = row as f32 / (CAPE_ROWS - 1) as f32;
                let gap = (TOP_WIDTH + (HEM_WIDTH - TOP_WIDTH) * part) / (CAPE_COLUMNS - 1) as f32;
                for column in 0..CAPE_COLUMNS {
                    self.pull((row - 1, column), (row, column), link);
                    if column > 0 {
                        self.pull((row, column - 1), (row, column), gap);
                    }
                }
            }
            for point in self.0.iter_mut().skip(1).flatten() {
                keep_behind(wearer, &mut point.place);
            }
        }

        for (points, old) in self.0.iter_mut().zip(old) {
            for (point, old) in points.iter_mut().zip(old) {
                point.velocity = (point.place - old + air.shift) / seconds;
            }
        }
    }

    /// Возвращает двум соседним точкам их расстояние. Верхний ряд пришит к плечам.
    fn pull(&mut self, a: (usize, usize), b: (usize, usize), length: f32) {
        let gap = self.0[b.0][b.1].place - self.0[a.0][a.1].place;
        let fix = gap - gap.normalize_or(Vec3::NEG_Z) * length;
        if a.0 == 0 {
            self.0[b.0][b.1].place -= fix;
        } else {
            self.0[a.0][a.1].place += fix * 0.5;
            self.0[b.0][b.1].place -= fix * 0.5;
        }
    }
}

/// Где столбец плаща пришит к плечам: дугой вокруг шеи.
fn pin(wearer: &Wearer, column: usize) -> Vec3 {
    let side = column as f32 / (CAPE_COLUMNS - 1) as f32 * 2.0 - 1.0;
    let across = right_of(wearer.shoulders) * side * TOP_WIDTH / 2.0;
    let back = -wearer.shoulders * (BACK - 2.6 * side * side);
    wearer.chest + (across + back).extend(1.4 - 0.8 * side * side)
}

/// Не даёт ткани пройти сквозь спину и землю.
fn keep_behind(wearer: &Wearer, place: &mut Vec3) {
    place.z = place.z.max(0.6);
    let height = wearer.chest.z - wearer.hips.z;
    let up = ((place.z - wearer.hips.z) / height).clamp(0.0, 1.0);
    let from_spine = (*place - wearer.hips.lerp(wearer.chest, up)).truncate();
    let side = from_spine.dot(right_of(wearer.shoulders));
    let limit = -BACK + (side.abs() * 0.6).min(3.0);
    let ahead = from_spine.dot(wearer.shoulders) - limit;
    if ahead > 0.0 {
        *place -= (wearer.shoulders * ahead).extend(0.0);
    }
}

/// Направление вправо от взгляда.
pub fn right_of(forward: Vec2) -> Vec2 {
    -forward.perp()
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP: f32 = 1.0 / 120.0;

    fn wearer() -> Wearer {
        Wearer {
            hips: Vec3::Z * 9.0,
            chest: Vec3::Z * 16.0,
            shoulders: Vec2::X,
        }
    }

    /// Насколько подол позади героя после двух секунд хода вправо.
    fn hem_behind(speed: f32) -> f32 {
        let wearer = wearer();
        let mut cape = Cape::new(&wearer);
        for step in 0..240 {
            let air = Air {
                shift: Vec3::X * speed * STEP,
                flutter: 0.0,
                clock: step as f32 * STEP,
                wind: Vec3::ZERO,
            };
            cape.step(&wearer, air, STEP);
            assert!(cape.places().iter().flatten().all(|place| {
                place.is_finite() && place.z > 0.0 && place.distance(wearer.chest) < 25.0
            }));
        }
        -cape.places()[CAPE_ROWS - 1][CAPE_COLUMNS / 2].x
    }

    #[test]
    fn cape_hangs_at_rest_and_streams_behind_on_the_run() {
        let (rest, run) = (hem_behind(0.0), hem_behind(76.0));
        assert!(rest < 6.0, "{rest}");
        assert!(run > rest + 4.0, "{run}");
    }
}
