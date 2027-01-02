//! Дым из выхлопной трубы: клубы растут, светлеют, и ветер уносит их. Без ECS.

use bevy::math::Vec2;

use super::drive::Car;
use crate::{
    art::{palette, pixels::PixelSheet},
    nature::Dice,
    world::ramon::garage::Pose,
};

/// Клубов в секунду: на холостом ходу, на ровной дороге и при разгоне.
const IDLE: f32 = 3.5;
const ROLLING: f32 = 6.0;
const PUSHING: f32 = 15.0;
/// Сторона кадра и сколько размеров у клуба.
pub const SIDE: usize = 16;
pub const SIZES: usize = 7;
/// Оттенков дыма: лёгкий, густой от тяжёлых машин и белый пар на морозе.
pub const TONES: usize = 3;
/// Высота трубы над землёй.
const PIPE: f32 = 4.0;
/// Как быстро ветер с долей 1 несёт клуб, точек в секунду.
const WIND: f32 = 46.0;
/// После паузы кадра дым не появляется толпой.
const MOST: usize = 240;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Puff {
    /// Точка земли в мире и высота над ней.
    pub ground: Vec2,
    height: f32,
    velocity: Vec2,
    rise: f32,
    age: f32,
    life: f32,
    /// Во сколько раз больше обычного вырастет.
    swell: f32,
    tone: usize,
}

impl Puff {
    fn part(&self) -> f32 {
        (self.age / self.life).min(1.0)
    }

    /// Середина клуба на экране, по целым точкам.
    pub fn middle(&self) -> Vec2 {
        (self.ground + Vec2::Y * self.height).round()
    }

    /// Кадр в листе `sheet`.
    pub fn frame(&self) -> usize {
        let grown = self.part().sqrt() * self.swell * (SIZES - 1) as f32;
        self.tone * SIZES + (grown.round() as usize).min(SIZES - 1)
    }

    pub fn alpha(&self) -> f32 {
        let thick = if self.tone == 1 { 0.62 } else { 0.5 };
        // Ступенями, как и остальной свет в игре.
        ((1.0 - self.part()).powf(0.8) * thick * 10.0).ceil() / 10.0
    }

    fn advance(&mut self, seconds: f32, wind: Vec2) {
        self.age += seconds;
        // Клуб быстро теряет скорость машины и дальше плывёт вместе с воздухом.
        let keep = (-3.5 * seconds).exp();
        self.velocity = wind * WIND + (self.velocity - wind * WIND) * keep;
        self.rise *= (-0.8 * seconds).exp();
        self.ground += self.velocity * seconds;
        self.height += self.rise * seconds;
    }
}

#[derive(Default)]
pub struct Smoke {
    pub puffs: Vec<Puff>,
    dice: Dice,
}

impl Smoke {
    /// `cars` — машины, которые видно. `cold` — от нуля до единицы: на морозе из трубы идёт пар.
    pub fn advance<'a>(
        &mut self,
        seconds: f32,
        cars: impl Iterator<Item = (&'a Car, Pose)>,
        wind: Vec2,
        cold: f32,
    ) {
        for puff in &mut self.puffs {
            puff.advance(seconds, wind);
        }
        self.puffs.retain(|puff| puff.age < puff.life);
        for (car, pose) in cars {
            let heavy = if car.make.is_heavy() { 1.5 } else { 1.0 };
            let rate = match car.speed {
                _ if car.is_pushing => PUSHING,
                ..5.0 => IDLE,
                _ => ROLLING,
            };
            let count = rate * heavy * (1.0 + cold * 0.5) * seconds;
            if self.dice.roll() < count && self.puffs.len() < MOST {
                let puff = self.puff(car, &pose, cold);
                self.puffs.push(puff);
            }
        }
    }

    fn puff(&mut self, car: &Car, pose: &Pose, cold: f32) -> Puff {
        let size = car.make.size();
        let is_heavy = car.make.is_heavy();
        // Труба сзади справа, сразу за бампером.
        let pipe = pose.spot(-size.y / 2.0 - 2.0, size.x * 0.28);
        let back = pose.spot(-1.0, 0.0) - pose.spot(0.0, 0.0);
        let mut luck = |low: f32, high: f32| low + (high - low) * self.dice.roll();
        // Газ вылетает назад, а воздух за машиной тянется следом.
        let push = if car.is_pushing { 30.0 } else { 16.0 };
        let velocity = back * (push * luck(0.7, 1.2) - car.speed * 0.25);
        Puff {
            ground: pipe,
            height: PIPE,
            velocity: velocity + Vec2::new(luck(-4.0, 4.0), luck(-2.0, 2.0)),
            rise: luck(9.0, 15.0),
            age: 0.0,
            life: luck(0.9, 1.5) * (1.0 + cold * 0.5) * if is_heavy { 1.25 } else { 1.0 },
            swell: luck(0.6, 0.85) * if is_heavy { 1.2 } else { 1.0 },
            tone: match is_heavy {
                _ if luck(0.0, 1.0) < cold => 2,
                true => 1,
                false => 0,
            },
        }
    }
}

/// Лист клубов: размеры по столбцам, оттенки подряд в той же строке.
pub fn sheet() -> PixelSheet {
    // Свет сверху слева: светлый бок, сам клуб и его низ.
    const COLORS: [[char; 3]; TONES] = [['w', 'l', 'm'], ['l', 'm', 'd'], ['w', 'w', 'l']];
    let width = SIDE * SIZES * TONES;
    let mut rgba = vec![0; width * SIDE * 4];
    let middle = Vec2::splat(SIDE as f32 / 2.0);
    for frame in 0..SIZES * TONES {
        let radius = 1.2 + (frame % SIZES) as f32 * 0.95;
        // Клуб сложен из трёх шаров, а не круглый.
        let balls = [
            (Vec2::new(-0.28, 0.12), 0.74),
            (Vec2::new(0.34, 0.2), 0.62),
            (Vec2::new(0.06, -0.3), 0.68),
        ];
        for index in 0..SIDE * SIDE {
            let dot = Vec2::new((index % SIDE) as f32, (index / SIDE) as f32) + 0.5 - middle;
            let depth = balls.iter().map(|(at, part)| {
                let from = dot - *at * radius;
                (from, 1.0 - from.length() / (radius * part).max(0.9))
            });
            let Some((from, _)) = depth
                .filter(|(_, deep)| *deep > 0.0)
                .max_by(|one, other| one.1.total_cmp(&other.1))
            else {
                continue;
            };
            let light = from.dot(Vec2::new(-0.5, -0.86)) / radius;
            let tone = match light {
                0.12.. => 0,
                -0.3..0.12 => 1,
                _ => 2,
            };
            let color = palette::rgba(COLORS[frame / SIZES][tone]);
            let place = (index / SIDE * width + frame * SIDE + index % SIDE) * 4;
            rgba[place..place + 4].copy_from_slice(&color.expect("цвет дыма есть в палитре"));
        }
    }
    PixelSheet {
        width,
        height: SIDE,
        rgba,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn puff_grows_fades_and_follows_the_wind() {
        let mut puff = Puff {
            ground: Vec2::ZERO,
            height: PIPE,
            velocity: Vec2::ZERO,
            rise: 12.0,
            age: 0.0,
            life: 1.2,
            swell: 1.0,
            tone: 0,
        };
        let (mut frame, mut alpha, mut top) = (puff.frame(), puff.alpha(), puff.height);
        for _ in 0..70 {
            puff.advance(1.0 / 60.0, Vec2::X);
            assert!(puff.frame() >= frame && puff.alpha() <= alpha && puff.height > top);
            (frame, alpha, top) = (puff.frame(), puff.alpha(), puff.height);
        }
        assert!(puff.ground.x > 20.0 && puff.ground.y.abs() < 0.1);
        assert!(frame >= SIZES - 2 && alpha <= 0.1);
    }

    #[test]
    fn puffs_never_touch_the_edge_of_their_frame() {
        let sheet = sheet();
        for (index, dot) in sheet.rgba.chunks_exact(4).enumerate() {
            let (x, y) = (index % sheet.width % SIDE, index / sheet.width);
            let is_edge = x == 0 || y == 0 || x == SIDE - 1 || y == SIDE - 1;
            assert!(!is_edge || dot[3] == 0, "{index}");
        }
    }
}
