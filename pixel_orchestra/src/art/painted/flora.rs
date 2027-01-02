//! Подлесок и берег варианта 2.

use bevy::math::{IVec2, Vec2};

use super::{
    AUTUMN, LEAVES, LIGHT, MOSS, Paint, ROCK, Rgb, WOOD, enlarge, ground,
    plants::{FLOOR, Foliage, MIDDLE, at, berry, boulder, dome, feet, frame},
    recolor, tone,
};
use crate::{
    art::{
        flora as classic, models,
        pixels::{Symbols, build_sheet},
        plants::Plant,
    },
    world::noise::chance,
};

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

/// Круглые листья с вырезом и прожилками. `flower` — раскрыт ли цветок.
pub fn water_lily(flower: bool) -> Paint {
    let plant = if flower {
        Plant::WaterLily
    } else {
        Plant::LilyPads
    };
    redrawn(models::wild(plant), ground::WATER[0])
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
    redrawn(models::wild(Plant::LilyOfTheValley), LEAVES[0])
}

pub fn anemones() -> Paint {
    redrawn(models::wild(Plant::Anemones), LEAVES[1])
}

pub fn understory(plant: Plant) -> Paint {
    let edge = match plant {
        Plant::Chanterelles | Plant::Toadstools | Plant::BrownMushrooms => WOOD[1],
        Plant::Seaweed | Plant::SeaweedSecond => ground::WATER[0],
        _ => LEAVES[0],
    };
    redrawn(models::wild(plant), edge)
}
