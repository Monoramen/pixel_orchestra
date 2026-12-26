//! Подлесок и берег варианта 2.

use bevy::math::{IVec2, Vec2};

use super::{
    AUTUMN, LEAVES, LIGHT, MOSS, Paint, ROCK, Ramp, Rgb, WOOD, enlarge, ground,
    plants::{FLOOR, Foliage, MIDDLE, at, berry, boulder, dome, feet, frame},
    recolor, tone,
};
use crate::{
    art::{flora as classic, pixels::Symbols, pixels::build_sheet},
    world::noise::chance,
};

const PETALS: [Rgb; 4] = [0x9c7f9a, 0xd9c4cf, 0xfbeff0, 0xffffff];

fn random(seed: u32, x: i32, y: i32) -> f32 {
    chance(seed, 350, IVec2::new(x, y))
}

/// Кадр варианта 1, увеличенный и перекрашенный, с тёмным краем: для мелочи этого хватает.
fn redrawn(symbols: Symbols, edge: Rgb) -> Paint {
    let mut large = enlarge(&build_sheet(&[symbols], 1));
    recolor(&mut large.rgba);
    let mut paint = frame();
    for (index, dot) in large.rgba.as_chunks::<4>().0.iter().enumerate() {
        if dot[3] > 0 {
            let color = Rgb::from_be_bytes([0, dot[0], dot[1], dot[2]]);
            let (x, y) = (index % large.width, index / large.width);
            // Нижний ряд варианта 1 на точку ниже нашего.
            paint.put(x as i32, y as i32, color);
        }
    }
    paint.outlined(edge, edge)
}

/// Листья дугами из одной точки, по бокам каждого — перья.
pub fn fern(seed: u32) -> Paint {
    let mut paint = frame();
    let fronds = [
        (0.1, 32.0, 0.95, 3.0),
        (-0.62, 29.0, 1.15, 4.3),
        (0.68, 27.0, 1.2, 3.9),
        (-1.0, 17.0, 1.5, 4.9),
        (1.0, 15.0, 1.5, 4.4),
    ];
    for (index, (side, tall, droop, light)) in fronds.into_iter().enumerate() {
        let tall = tall + 4.0 * random(seed, index as i32, 0) - 2.0;
        let along = |part: f32| {
            at(
                side * 27.0 * part,
                tall * (2.0 * part - droop * part * part),
            )
        };
        for step in 1..11 {
            let part = step as f32 / 11.0;
            let root = along(part);
            let way = (along(part + 0.04) - root).normalize();
            let long = 9.0 * (1.0 - part).powf(0.6) * (part * 5.0).min(1.0) + 2.0;
            for turn in [-1.0, 1.0] {
                let out = way.rotate(Vec2::from_angle(turn * 1.05));
                let light = light + 1.2 * out.dot(LIGHT);
                paint.leaf(root, out, Vec2::new(long + 1.0, 4.2), light, &LEAVES);
            }
        }
        for step in 0..30 {
            let place = along(step as f32 / 30.0);
            paint.put(place.x as i32, place.y as i32, LEAVES[2]);
        }
    }
    paint.ellipse(at(0.0, 0.0), Vec2::new(5.0, 2.0), |_| Some(LEAVES[0]));
    paint
}

/// Древесина: кольца на спиле, середина в `center`.
fn rings(paint: &mut Paint, center: Vec2, half: Vec2) {
    paint.ellipse(center, half, |part| {
        let far = part.length() * half.max_element();
        Some(match far {
            _ if part.length() > 0.9 => WOOD[1],
            _ if part.length() > 0.76 => WOOD[3],
            _ if (far + 0.6 * part.x).rem_euclid(3.2) < 1.0 => WOOD[4],
            _ if part.dot(LIGHT) > 0.1 => WOOD[6],
            _ => WOOD[5],
        })
    });
}

pub fn log() -> Paint {
    let mut paint = frame();
    for x in -22..=30_i32 {
        let end = i32::from(x > 27) * 2;
        let hang = 4.0 + 8.0 * random(1, x.div_euclid(5), 0) + 3.0 * random(1, x, 1);
        for y in end..19 - end {
            let part = y as f32 / 18.0;
            let groove = random(1, x.div_euclid(9), y + 10) < 0.22;
            let light = 4.6 - 3.6 * part - if groove { 1.3 } else { 0.0 };
            let color = if (y as f32) < hang && x < 25 {
                tone(&MOSS, 4.2 - 2.8 * part - random(2, x, y))
            } else {
                tone(&WOOD, light)
            };
            paint.put(MIDDLE + x, FLOOR - 18 + y, color);
        }
    }
    paint.stroke((at(9.0, 15.0), 2.4), (at(15.0, 24.0), 1.6), WOOD[3]);
    paint.stroke((at(8.4, 16.0), 0.8), (at(14.0, 24.6), 0.7), WOOD[5]);
    let mut paint = paint.outlined(WOOD[0], MOSS[0]);
    paint.ellipse(at(-22.0, 9.0), Vec2::new(8.0, 10.0), |_| Some(WOOD[0]));
    rings(&mut paint, at(-22.0, 9.0), Vec2::new(7.0, 9.0));
    for (x, way) in [(20.0, -0.5), (22.0, 0.1), (24.0, 0.6)] {
        let way = Vec2::new(way, -1.0).normalize();
        paint.leaf(at(x, 0.0), way, Vec2::new(11.0, 5.0), 4.0, &LEAVES);
    }
    paint
}

/// Широкий пень с корнями во мху.
pub fn mossy_stump() -> Paint {
    let mut paint = frame();
    for (x, wide, light) in [
        (-24.0, 4.0, 3),
        (-13.0, 4.0, 4),
        (12.0, 4.0, 2),
        (24.0, 4.0, 2),
    ] {
        paint.stroke((at(x * 0.5, 9.0), wide), (at(x, 1.0), 1.4), WOOD[light]);
        paint.stroke(
            (at(x * 0.5 - 1.0, 11.0), 1.0),
            (at(x - 1.0, 2.0), 0.7),
            WOOD[light + 1],
        );
    }
    for up in 0..25 {
        let half = 16.0 + 5.0 * (1.0 - up as f32 / 25.0).powi(4);
        for x in -half as i32..=half as i32 {
            let across = x as f32 / half;
            let strand = (across * 9.0).round() as i32;
            let groove = random(3, strand, up / 6) < 0.33;
            let hang = 14.0 * random(3, x.div_euclid(5), 2) + 3.0 * random(3, x, 3);
            let color = if across < 0.35 && (25 - up) as f32 <= hang {
                tone(&MOSS, 3.6 - 1.4 * across - 1.4 * random(3, x, up + 40))
            } else {
                tone(&WOOD, 3.4 - 1.8 * across - if groove { 1.4 } else { 0.0 })
            };
            paint.put(MIDDLE + x, FLOOR - up, color);
        }
    }
    let mut paint = paint.outlined(WOOD[0], WOOD[0]);
    paint.ellipse(at(0.0, 25.0), Vec2::new(18.0, 8.0), |_| Some(WOOD[0]));
    rings(&mut paint, at(0.0, 25.5), Vec2::new(17.0, 7.2));
    for (x, turn) in [(-15.0, -0.7), (-12.0, -0.1), (-9.0, 0.5)] {
        let way = Vec2::new(turn, -1.0).normalize();
        paint.leaf(at(x, 24.0), way, Vec2::new(9.0, 4.6), 4.3, &LEAVES);
    }
    paint
}

/// Семейка из трёх грибов: шляпка с бликом, под ней пластинки в тени.
fn mushrooms(cap: &Ramp, spotted: bool) -> Paint {
    let mut paint = frame();
    for (x, stem, wide) in [(-10.0, 11.0, 9.0), (6.0, 16.0, 11.0), (17.0, 5.0, 6.5)] {
        let bottom = (at(x, 1.0), wide * 0.26 + 0.6);
        paint.stroke(bottom, (at(x, stem), wide * 0.2 + 0.4), 0xcdbf9f);
        paint.stroke((at(x - 1.0, 1.0), 0.8), (at(x - 0.6, stem), 0.6), 0xf6eccb);
        let half = Vec2::new(wide, wide * 0.92);
        paint.ellipse(at(x, stem), Vec2::new(wide, 2.4), |_| Some(0x6b4a40));
        paint.ellipse(at(x, stem), half, |part| {
            let light = 3.2 + 2.2 * part.dot(LIGHT) - 0.9 * part.x;
            (part.y < 0.04).then(|| tone(cap, light))
        });
        if spotted {
            for (dx, up, size) in [(-0.45, 0.35, 0.18), (0.1, 0.62, 0.16), (0.48, 0.26, 0.15)] {
                let spot = at(x + dx * wide, stem + up * wide);
                paint.ellipse(spot, Vec2::new(size * 1.3, size) * wide, |_| Some(0xfff1d8));
            }
        }
    }
    let mut paint = paint.outlined(cap[0], cap[0]);
    let grass = [ground::GRASS[1], ground::GRASS[3], ground::GRASS[5]];
    feet(&mut paint, 3, 20, &grass);
    paint
}

pub fn toadstools() -> Paint {
    const CAP: [Rgb; 7] = [
        0x2a0f1c, 0x5c1826, 0x8f2430, 0xb93a36, 0xd6573f, 0xec8055, 0xf9b184,
    ];
    mushrooms(&CAP, true)
}

pub fn brown_mushrooms() -> Paint {
    mushrooms(&WOOD, false)
}

fn berry_bush(seed: u32, leaf: Vec2) -> Paint {
    let mut paint = frame();
    let foliage = Foliage {
        seed,
        leaf,
        bright: 3.0,
        ramp: &LEAVES,
    };
    dome(&mut paint, at(0.0, 14.0), Vec2::new(22.0, 17.0), &foliage);
    paint.put(MIDDLE, FLOOR, LEAVES[0]);
    paint
}

pub fn rose_hip() -> Paint {
    let mut paint = berry_bush(8, Vec2::new(8.5, 5.0));
    for (x, up) in [
        (-18, 13),
        (-13, 22),
        (-9, 9),
        (-4, 27),
        (-3, 16),
        (4, 8),
        (6, 22),
        (12, 14),
        (16, 21),
        (18, 9),
    ] {
        berry(&mut paint, x, up, &AUTUMN);
    }
    paint
}

/// Калина: тяжёлые гроздья.
pub fn guelder_rose() -> Paint {
    const BERRIES: [Rgb; 7] = [
        0x2a0f1c, 0x5c1826, 0x8f2430, 0xb93a36, 0xd6573f, 0xec8055, 0xf9b184,
    ];
    let mut paint = berry_bush(21, Vec2::new(11.0, 6.6));
    for (x, up) in [(-16, 14), (-4, 24), (-6, 9), (9, 18), (14, 9)] {
        for (dx, down) in [(-3, 0), (0, 1), (3, 0), (-2, 3), (2, 3), (0, 5)] {
            berry(&mut paint, x + dx, up - down, &BERRIES);
        }
    }
    paint
}

/// Узкие листья из одной кочки. Возвращает, где кончаются стебли.
fn blades(paint: &mut Paint, seed: u32, count: i32, tall: Vec2, spread: f32, ramp: &Ramp) {
    for blade in 0..count {
        let across = blade as f32 / (count - 1) as f32 * 2.0 - 1.0;
        let long = tall.x + (tall.y - tall.x) * random(seed, blade, 1);
        let lean = across * spread + 0.5 * (random(seed, blade, 2) - 0.5);
        let light = 2.2 + 2.0 * random(seed, blade, 3) - 0.6 * across;
        let mut old = at(across * 8.0, 0.0);
        for step in 1..=8 {
            let part = step as f32 / 8.0;
            let new = at(
                across * 8.0 + lean * long * part * part,
                long * (part - 0.18 * part * part),
            );
            let wide = 1.3 * (1.0 - part) + 0.35;
            let color = tone(ramp, light + 1.6 * part - 0.6);
            paint.stroke((old, wide), (new, wide), color);
            old = new;
        }
    }
}

pub fn cattail(seed: u32) -> Paint {
    let mut paint = frame();
    // Круги на воде у стеблей.
    for (half, up) in [(17.0, 1.0), (11.0, 3.0)] {
        paint.stroke(
            (at(-half, up), 0.5),
            (at(half * 0.7, up), 0.5),
            ground::WATER[6],
        );
    }
    blades(&mut paint, seed, 13, Vec2::new(17.0, 36.0), 0.5, &LEAVES);
    for (index, x) in [-9.0, 0.0, 9.0].into_iter().enumerate() {
        let tall = 34.0 + 12.0 * random(seed, index as i32, 4);
        let lean = x * 0.12;
        paint.stroke((at(x, 1.0), 0.7), (at(x + lean, tall), 0.7), LEAVES[3]);
        let (low, high) = (at(x + lean, tall), at(x + lean, tall + 10.0));
        paint.stroke((low, 2.8), (high, 2.8), WOOD[0]);
        paint.stroke((low, 1.9), (high, 1.9), WOOD[2]);
        paint.stroke((low - Vec2::X, 0.6), (high - Vec2::X, 0.6), WOOD[4]);
        paint.stroke(
            (high - Vec2::Y * 3.0, 0.6),
            (high - Vec2::Y * 6.0, 0.4),
            WOOD[5],
        );
    }
    paint
}

pub fn lyme_grass(seed: u32) -> Paint {
    const DUNE: [Rgb; 7] = [
        0x24403c, 0x35594a, 0x4c7555, 0x6d9160, 0x94ab6d, 0xbcc47e, 0xe2dc9c,
    ];
    let mut paint = frame();
    blades(&mut paint, seed, 17, Vec2::new(18.0, 34.0), 0.75, &DUNE);
    for (index, x) in [-8.0, 0.0, 7.0].into_iter().enumerate() {
        let tall = 32.0 + 12.0 * random(seed, index as i32, 5);
        let lean = x * 0.7;
        paint.stroke(
            (at(x * 0.4, 2.0), 0.6),
            (at(x * 0.4 + lean, tall), 0.6),
            DUNE[4],
        );
        for step in 0..7 {
            let up = tall + step as f32 * 1.9;
            let out = if step % 2 == 0 { 1.2 } else { -1.2 };
            let seed_way = Vec2::new(out, -2.0).normalize();
            let root = at(x * 0.4 + lean * up / tall, up);
            paint.stroke((root, 0.8), (root + seed_way * 3.0, 0.5), ground::SAND[5]);
            paint.put(root.x as i32, root.y as i32, ground::SAND[2]);
        }
    }
    paint
}

/// Круглые листья с вырезом и прожилками. `flower` — раскрыт ли цветок.
pub fn water_lily(flower: bool) -> Paint {
    let mut paint = frame();
    let side = if flower { 1.0 } else { -1.0 };
    for (x, up, wide) in [(-8.0, 19.0, 9.0), (8.0, 15.0, 10.0), (-3.0, 6.5, 11.0)] {
        let center = at(side * x, up);
        let half = Vec2::new(wide, wide * 0.55);
        paint.ellipse(center + Vec2::Y * 2.0, half, |_| Some(ground::WATER[0]));
        paint.ellipse(center, half, |part| {
            let angle = part.to_angle();
            // Вырез смотрит вправо вниз.
            if (angle - 0.5).abs() < 0.24 {
                return None;
            }
            let vein = (angle * 5.0 / std::f32::consts::TAU).fract().abs() < 0.07;
            let light = 3.9 + 1.2 * part.dot(LIGHT);
            Some(match part.length() {
                far if far > 0.86 => LEAVES[if part.y < 0.0 { 6 } else { 2 }],
                far if vein && far > 0.15 => tone(&LEAVES, light - 1.0),
                _ => tone(&LEAVES, light),
            })
        });
    }
    if flower {
        let center = at(-3.0, 9.0);
        for turn in [-0.2, 3.34, -0.75, 3.9, -1.25, 4.4, -1.57] {
            let way = Vec2::from_angle(turn);
            paint.leaf(center, way, Vec2::new(9.0, 4.8), 3.0 - 0.5 * way.x, &PETALS);
        }
        paint.ellipse(center - Vec2::Y * 2.0, Vec2::new(2.4, 1.8), |_| {
            Some(0xf6c65a)
        });
    }
    paint.put(MIDDLE, FLOOR, ground::WATER[1]);
    paint
}

/// Большой валун в пятнах лишайника.
pub fn lichen_stone() -> Paint {
    let mut paint = frame();
    boulder(&mut paint, 5, at(0.0, 15.0), Vec2::new(23.0, 16.0), true);
    let spots = [
        (-11.0, 17.0, 5.5, 0x5f9d92, 0x8fc9b4),
        (4.0, 22.0, 4.8, 0x8f9a3a, 0xc4c654),
        (0.0, 10.0, 4.4, 0xb5562c, 0xe08a48),
        (13.0, 12.0, 5.2, 0x5f9d92, 0x8fc9b4),
        (-15.0, 8.0, 3.6, 0x8f9a3a, 0xc4c654),
    ];
    for (index, (x, up, radius, dark, light)) in spots.into_iter().enumerate() {
        let index = index as i32;
        paint.ellipse(at(x, up), Vec2::new(radius, radius * 0.8), |part| {
            let place = (part * radius).round().as_ivec2();
            let torn = random(7 + index as u32, place.x, place.y);
            match part.length() {
                far if far > 0.55 && torn < 0.3 => None,
                far if far > 0.6 => Some(light),
                _ if torn < 0.25 => Some(light),
                _ => Some(dark),
            }
        });
    }
    let grass = [ground::GRASS[1], ground::GRASS[3], ground::GRASS[5]];
    feet(&mut paint, 6, 22, &grass);
    paint.put_over(MIDDLE, FLOOR, ROCK[0]);
    paint
}

pub fn anthill() -> Paint {
    redrawn(classic::anthill(), WOOD[0])
}

pub fn lily_of_the_valley() -> Paint {
    redrawn(classic::lily_of_the_valley(), LEAVES[0])
}

pub fn anemones() -> Paint {
    redrawn(classic::anemones(), LEAVES[1])
}

pub fn chanterelles() -> Paint {
    redrawn(classic::chanterelles(), WOOD[1])
}

/// Мокрые ленты водорослей на песке: соседние кучки сливаются в одну полосу.
pub fn seaweed(seed: u32) -> Paint {
    const WET: [Rgb; 7] = [
        0x17222a, 0x1f3530, 0x2c4a36, 0x41613c, 0x5d7a43, 0x85984f, 0xb3b868,
    ];
    let mut paint = frame();
    for ribbon in 0..16 {
        let random = |salt| random(seed, ribbon, 60 + salt);
        let across = (ribbon * 7 % 16) as f32 / 15.0 * 2.0 - 1.0;
        let mut old = at(across * 14.0, 9.0 - 8.0 * random(0));
        let way = if ribbon % 2 == 0 { 1.0 } else { -1.0 };
        let light = 1.6 + 2.2 * random(1);
        let long = 3.0 + 4.0 * random(2);
        for step in 1..=7 {
            let wave = (step as f32 * 1.3 + 6.0 * random(3)).sin() * 1.6;
            let new = old + Vec2::new(way * long * 0.36, wave * 0.6);
            paint.stroke((old + Vec2::Y, 1.3), (new + Vec2::Y, 1.3), WET[0]);
            paint.stroke((old, 1.0), (new, 1.0), tone(&WET, light));
            if step % 3 == 0 {
                paint.put(new.x as i32, new.y as i32, tone(&WET, light + 1.7));
            }
            old = new;
        }
    }
    paint.put(MIDDLE, FLOOR, WET[0]);
    paint
}
