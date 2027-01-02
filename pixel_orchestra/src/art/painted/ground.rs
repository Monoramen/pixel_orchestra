//! Образцы земли варианта 2. Хранится не цвет, а ступень света: по ней берётся цвет из ряда,
//! и один образец годится и для тени под обрывом, и для мелководья.

use std::sync::LazyLock;

use bevy::math::{IVec2, Vec2};

use super::Rgb;
use crate::world::noise::{self, chance};

/// Сторона образца в точках картинки. Степень двойки.
pub const SIDE: i32 = 256;

pub const GRASS: [Rgb; 7] = [
    0x1a3530, 0x234a33, 0x315f34, 0x457536, 0x618c3b, 0x8dab46, 0xc2ca62,
];
pub const GRAVEL: [Rgb; 7] = [
    0x394149, 0x545b62, 0x70777a, 0x888e91, 0xa3a6a4, 0xbfc1ba, 0xdeded1,
];
pub const PATH: [Rgb; 7] = [
    0x2f1519, 0x54271f, 0x7a3f29, 0x9a5735, 0xb67044, 0xd0915b, 0xe8bb84,
];
pub const SAND: [Rgb; 7] = [
    0x553a30, 0x80603f, 0xa9844f, 0xc7a466, 0xdcbf80, 0xecd69c, 0xf9ecc0,
];
pub const WATER: [Rgb; 8] = [
    0x083340, 0x0b4450, 0x10565e, 0x176a6b, 0x237f79, 0x379889, 0x5cb9a1, 0x98dec6,
];
pub const FOAM: Rgb = 0xc9f2df;
/// Скала: швы сливовые, свет тёплый.
pub const CLIFF: [Rgb; 7] = [
    0x1c1020, 0x3a1f2b, 0x5e3533, 0x86503c, 0xae744d, 0xd09c68, 0xecc997,
];
/// Мокрые камни брода холоднее скалы.
pub const FORD: [Rgb; 7] = [
    0x0a2c38, 0x2c3a42, 0x4b5150, 0x6f6f63, 0x958f79, 0xb8ae90, 0xddd3b0,
];

/// Ступени одного вида земли на квадрате `SIDE` × `SIDE`.
pub struct Swatch(Vec<u8>);

impl Swatch {
    /// Ступень в точке мира, ось Y вниз.
    #[inline]
    pub fn at(&self, at: IVec2) -> i32 {
        let place = at & (SIDE - 1);
        i32::from(self.0[(place.y * SIDE + place.x) as usize])
    }

    fn new(tone: impl Fn(IVec2) -> i32) -> Self {
        let square = (0..SIDE * SIDE).map(|index| IVec2::new(index % SIDE, index / SIDE));
        Self(square.map(|at| tone(at).clamp(0, 7) as u8).collect())
    }

    fn put(&mut self, at: IVec2, tone: i32) {
        let place = at & (SIDE - 1);
        self.0[(place.y * SIDE + place.x) as usize] = tone.clamp(0, 7) as u8;
    }
}

fn gravel() -> Swatch {
    let mut swatch = Swatch::new(|at| 2 + (noise(251, at, IVec2::new(12, 8)) * 3.0) as i32);
    for n in 0..1750 {
        pebble(&mut swatch, scattered(252, n), 1 + n % 5);
    }
    swatch
}

pub struct Swatches {
    pub grass: Swatch,
    pub path: Swatch,
    pub gravel: Swatch,
    pub sand: Swatch,
    /// Два кадра: блики бегут, дно стоит.
    pub water: [Swatch; 2],
}

pub static SWATCHES: LazyLock<Swatches> = LazyLock::new(|| Swatches {
    grass: grass(),
    path: path(),
    gravel: gravel(),
    sand: sand(),
    water: [water(false), water(true)],
});

/// Плавный шум от 0 до 1, бесшовный на образце. `spots` — размер пятен.
pub fn noise(salt: u32, at: IVec2, spots: IVec2) -> f32 {
    noise::tiled(salt, at, spots, IVec2::splat(SIDE))
}

/// Случайное место номера `number`.
fn scattered(salt: u32, number: i32) -> IVec2 {
    let axis = |axis| (chance(0, salt, IVec2::new(number, axis)) * SIDE as f32) as i32;
    IVec2::new(axis(0), axis(1))
}

fn random(salt: u32, number: i32) -> f32 {
    chance(0, salt, IVec2::new(number, 7))
}

/// Пятна разного тона с рваным краем, по ним короткие травинки: у каждой светлый кончик.
fn grass() -> Swatch {
    let patch = |at: IVec2| {
        let torn = IVec2::new(0, (6.0 * chance(0, 200, IVec2::new(at.x & 255, 0))) as i32);
        let large = noise(201, at + torn, IVec2::new(64, 32));
        let small = noise(202, at + torn, IVec2::new(32, 16));
        match 0.65 * large + 0.35 * small {
            tone if tone < 0.36 => 2,
            tone if tone < 0.62 => 3,
            _ => 4,
        }
    };
    let mut swatch = Swatch::new(patch);
    let count = 2300;
    for number in 0..count {
        // Сверху вниз: нижние травинки ближе.
        let at = IVec2::new(scattered(203, number).x, number * SIDE / count);
        // Травинки растут пучками, между ними ровный дёрн.
        if noise(204, at, IVec2::splat(16)) < 0.42 {
            continue;
        }
        let tall = 2 + (3.4 * random(205, number)) as i32;
        let lean = (3.0 * random(206, number)) as i32 - 1;
        let base = patch(at);
        swatch.put(at + IVec2::Y, base - 1);
        for up in 0..tall {
            let bend = if up * 2 >= tall { lean } else { 0 };
            let light = i32::from(up + 1 >= tall) + i32::from(random(207, number) < 0.12);
            swatch.put(at + IVec2::new(bend, -up), base + light);
        }
    }
    // Низкие пучки в тех же точках плана, что и в первом варианте.
    for number in 0..22 {
        let axis = |axis| (chance(0, 20, IVec2::new(number, axis)) * SIDE as f32) as i32;
        let center = IVec2::new(axis(0), axis(1));
        for (y, row) in crate::art::models::grass(false).iter().enumerate() {
            for (x, dot) in row.iter().enumerate() {
                let Some(tone) = dot.to_digit(10) else {
                    continue;
                };
                let at = center + IVec2::new(x as i32 - 8, y as i32 - 8) * 2;
                for offset in [IVec2::ZERO, IVec2::X, IVec2::Y, IVec2::ONE] {
                    swatch.put(at + offset, tone as i32 + 1);
                }
            }
        }
    }
    swatch
}

/// Утоптанная земля: гладкие пятна, трещинки и камешки с тенью.
fn path() -> Swatch {
    let mut swatch = Swatch::new(|at| {
        let tone =
            0.6 * noise(210, at, IVec2::new(64, 16)) + 0.4 * noise(211, at, IVec2::new(32, 8));
        match tone {
            tone if tone < 0.33 => 2,
            tone if tone < 0.64 => 3,
            _ => 4,
        }
    });
    for number in 0..150 {
        let at = scattered(212, number);
        let long = 3 + (6.0 * random(213, number)) as i32;
        for x in 0..long {
            let tone = swatch.at(at + IVec2::X * x);
            swatch.put(at + IVec2::new(x, 0), tone + 1);
        }
    }
    for number in 0..70 {
        pebble(&mut swatch, scattered(214, number), 1 + number % 3);
    }
    swatch
}

/// Камешек: светлый верх и тень под ним.
fn pebble(swatch: &mut Swatch, at: IVec2, wide: i32) {
    for x in 0..=wide {
        swatch.put(at + IVec2::new(x, 2), 1);
        swatch.put(at + IVec2::new(x, 1), 4);
        swatch.put(at + IVec2::new(x, 0), if x < wide { 6 } else { 5 });
    }
}

/// Песок: пологие барханчики с тонкой тёмной подошвой и песчинки.
fn sand() -> Swatch {
    let mut swatch = Swatch::new(|at| {
        let tone =
            0.6 * noise(220, at, IVec2::new(64, 16)) + 0.4 * noise(221, at, IVec2::new(32, 8));
        match tone {
            tone if tone < 0.3 => 3,
            tone if tone < 0.72 => 4,
            _ => 5,
        }
    });
    for number in 0..95 {
        let at = scattered(222, number);
        let long = 8 + (14.0 * random(223, number)) as i32;
        for x in 0..long {
            // Дуга: середина ряби выше краёв.
            let part = x as f32 / long as f32;
            let bend = (-3.0 * 4.0 * part * (1.0 - part)) as i32;
            let place = at + IVec2::new(x, bend);
            swatch.put(place, 5);
            swatch.put(place + IVec2::Y, 3);
        }
    }
    for number in 0..420 {
        let light = if number % 3 == 0 { 2 } else { 6 };
        swatch.put(scattered(224, number), light);
    }
    swatch
}

/// Тёмная глубина: на дне крупные пятна, кольца кораллов и водоросли, сверху блики чёрточками.
fn water(second_frame: bool) -> Swatch {
    let mut swatch = Swatch::new(|at| {
        let bend = IVec2::new((12.0 * noise(230, at, IVec2::splat(32))) as i32, 0);
        let tone = 0.62 * noise(231, at + bend, IVec2::new(64, 32))
            + 0.38 * noise(232, at + bend, IVec2::new(32, 16));
        match tone {
            tone if tone < 0.4 => 1,
            tone if tone < 0.66 => 2,
            _ => 3,
        }
    });
    for number in 0..26 {
        let center = scattered(233, number).as_vec2() + 0.5;
        let radius = 3.0 + 6.0 * random(234, number);
        for y in -10..=10 {
            for x in -14..=14 {
                let out = Vec2::new(x as f32, y as f32 * 1.6).length();
                let at = center.as_ivec2() + IVec2::new(x, y);
                let gap = chance(0, 235, IVec2::new(number * 40 + x / 3, y / 2)) < 0.3;
                if (out - radius).abs() < 0.8 && !gap {
                    let tone = swatch.at(at);
                    swatch.put(at, if y > 0 { tone - 1 } else { tone + 1 });
                }
            }
        }
    }
    for number in 0..46 {
        // Блики длиннее к середине, рядом с каждым короткий спутник.
        let place = scattered(236, number);
        let long = 4 + (9.0 * random(237, number)) as i32;
        let (shift, long) = if second_frame {
            (IVec2::new(2, 1), long - 3)
        } else {
            (IVec2::ZERO, long)
        };
        let light = if number % 4 == 0 { 7 } else { 5 };
        for x in 0..long {
            swatch.put(place + shift + IVec2::X * x, light);
        }
        for x in 0..long / 3 {
            swatch.put(place + shift + IVec2::new(long + 1 + x, -1), light - 1);
        }
    }
    swatch
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swatches_have_no_seam_and_stay_inside_their_ramps() {
        let swatches = &*SWATCHES;
        for (swatch, ramp) in [
            (&swatches.grass, GRASS.len()),
            (&swatches.path, PATH.len()),
            (&swatches.sand, SAND.len()),
            (&swatches.water[0], WATER.len()),
            (&swatches.water[1], WATER.len()),
        ] {
            assert!(swatch.0.iter().all(|tone| usize::from(*tone) < ramp));
            assert_eq!(swatch.at(IVec2::new(-1, 3)), swatch.at(IVec2::new(255, 3)));
        }
    }
}
