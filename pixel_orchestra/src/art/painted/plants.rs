//! Деревья, кусты, камни и фонарь варианта 2. Крона — купол из крупных остроконечных листьев:
//! внешние кольца лежат снизу, внутренние поверх, как черепица.

use bevy::math::{IVec2, Vec2};

use super::{
    AUTUMN, BIRCH_LEAVES, DETAIL, LEAVES, LIGHT, LINDEN_LEAVES, LINDEN_WOOD, MOSS, NEEDLES,
    PINE_WOOD, Paint, ROCK, Ramp, Rgb, SPRUCE_NEEDLES, WOOD, flora, ground, in_a_row, tone,
};
use crate::{
    art::{
        pixels::PixelSheet,
        plants::{PLANT_COLUMNS, PLANT_SIZE, Plant},
    },
    world::noise::chance,
};

/// Сторона кадра в точках картинки.
const SIZE: i32 = (PLANT_SIZE * DETAIL) as i32;
pub(super) const MIDDLE: i32 = SIZE / 2;
/// Последний ряд, на котором стоит растение.
pub(super) const FLOOR: i32 = SIZE - 3;

pub fn sheet() -> PixelSheet {
    let frames: [Paint; PLANT_COLUMNS] = [
        tree(1, 1.0, &LEAVES),
        tree(2, 0.97, &LEAVES),
        tree(3, 0.93, &LEAVES),
        tree(4, 1.0, &AUTUMN),
        small_tree(5, &LEAVES),
        small_tree(6, &LEAVES),
        small_tree(7, &AUTUMN),
        birch(10),
        birch(11),
        pine(12),
        pine(13),
        spruce(14, 87.0, 27.0, 6),
        spruce(15, 83.0, 25.0, 5),
        spruce(16, 45.0, 17.0, 4),
        linden(17, 1.0),
        linden(18, 0.95),
        linden(19, 0.56),
        bush(8, true),
        bush(9, false),
        stones(&[ground::GRASS[1], ground::GRASS[3], ground::GRASS[5]]),
        stones(&[ground::SAND[2], ground::SAND[3]]),
        lantern(),
        flora::understory(Plant::Fern),
        flora::understory(Plant::FernSecond),
        flora::understory(Plant::Toadstools),
        flora::understory(Plant::BrownMushrooms),
        flora::rose_hip(),
        flora::understory(Plant::Cattail),
        flora::understory(Plant::CattailSecond),
        flora::water_lily(true),
        flora::water_lily(false),
        flora::mossy_stump(),
        flora::log(),
        flora::anthill(),
        flora::lichen_stone(),
        flora::lily_of_the_valley(),
        flora::anemones(),
        flora::understory(Plant::Chanterelles),
        flora::guelder_rose(),
        flora::understory(Plant::LymeGrass),
        flora::understory(Plant::LymeGrassSecond),
        flora::understory(Plant::Seaweed),
        flora::understory(Plant::SeaweedSecond),
        shadow(Vec2::new(30.0, 10.0)),
        shadow(Vec2::new(17.0, 6.0)),
    ];
    in_a_row(&frames)
}

pub(super) fn frame() -> Paint {
    Paint::new(IVec2::splat(SIZE))
}

/// Место относительно основания: вправо и вверх.
pub(super) fn at(x: f32, up: f32) -> Vec2 {
    Vec2::new(MIDDLE as f32 + x, FLOOR as f32 - up)
}

/// Как выглядят листья одной кроны.
pub(super) struct Foliage<'a> {
    pub seed: u32,
    /// Длина и ширина листа.
    pub leaf: Vec2,
    /// Ступень середины купола.
    pub bright: f32,
    pub ramp: &'a Ramp,
}

/// Купол листьев с серединой в `center`. `half` — половина ширины и высоты вместе с кончиками.
pub(super) fn dome(paint: &mut Paint, center: Vec2, half: Vec2, foliage: &Foliage) {
    let Foliage {
        seed,
        leaf,
        bright,
        ramp,
    } = *foliage;
    let reach = half - leaf.x * 0.62;
    paint.ellipse(center, reach.max(Vec2::ONE), |_| Some(ramp[0]));
    let rings = (reach.max_element() / (leaf.x * 0.46)).ceil().max(1.0);
    for ring in 0..=rings as i32 {
        let far = 1.0 - ring as f32 / rings;
        let around = std::f32::consts::TAU * far * reach.max_element();
        let count = (around / (leaf.y * 1.12)).round().max(1.0) as i32;
        let mut leaves: Vec<_> = (0..count)
            .map(|index| {
                let random = |salt| chance(seed, salt, IVec2::new(ring, index));
                // Кольца сдвинуты: листья ложатся в промежутки.
                let turn = index as f32 + 0.5 * (ring % 2) as f32 + 0.45 * (random(300) - 0.5);
                let out = Vec2::from_angle(std::f32::consts::TAU * turn / count as f32) * far;
                let way = out + Vec2::new(0.4 * (random(301) - 0.5), 0.34);
                let way = way.normalize_or(Vec2::Y);
                let light = bright + 2.0 * out.dot(LIGHT) + 1.1 * (random(302) - 0.5);
                let long = leaf.x * (0.86 + 0.28 * random(303));
                (center + out * reach - way * long * 0.25, way, long, light)
            })
            .collect();
        leaves.sort_by(|a, b| a.0.y.total_cmp(&b.0.y));
        for (root, way, long, light) in leaves {
            paint.leaf(root, way, Vec2::new(long, leaf.y), light, ramp);
        }
    }
}

/// Ствол с корнями: борозды вдоль, свет слева, мох на освещённом боку.
/// `half` — половина ширины на доле высоты от 0 до 1, `bend` — сдвиг середины.
fn trunk(
    paint: &mut Paint,
    seed: u32,
    tall: i32,
    ramp: &Ramp,
    half: impl Fn(f32) -> f32,
    bend: impl Fn(f32) -> f32,
) {
    for up in 0..tall {
        let part = up as f32 / tall as f32;
        let (half, middle) = (half(part), MIDDLE as f32 + bend(part));
        for x in (middle - half).round() as i32..=(middle + half).round() as i32 {
            let across = (x as f32 - middle) / half.max(0.5);
            // Борозды расходятся к корням вместе со стволом.
            let strand = (across * 4.0).round() as i32;
            let groove = chance(seed, 310, IVec2::new(strand, up / 5)) < 0.3;
            let crown = if part > 0.72 { 1.6 } else { 0.0 };
            let light = 3.7 - 1.7 * across - crown - if groove { 1.5 } else { 0.0 };
            paint.put(x, FLOOR - up, tone(ramp, light.max(0.6)));
        }
    }
}

/// Тонкие корни в стороны от основания.
fn roots(paint: &mut Paint, ramp: &Ramp, wide: f32) {
    for (way, drop, light) in [
        (-1.0, 1.0, 4),
        (1.0, 0.0, 2),
        (-0.45, 0.0, 3),
        (0.5, 1.0, 1),
    ] {
        let start = (at(way * wide * 0.4, 4.0), 2.0);
        paint.stroke(start, (at(way * wide, drop), 0.8), ramp[light]);
    }
}

fn tree(seed: u32, scale: f32, leaves: &Ramp) -> Paint {
    let mut paint = frame();
    let side = if seed.is_multiple_of(2) { 1.0 } else { -1.0 };
    roots(&mut paint, &WOOD, 13.0);
    trunk(
        &mut paint,
        seed,
        36,
        &WOOD,
        |up| 4.6 + 6.0 * (1.0 - up).powi(6),
        |up| side * 6.0 * up * (1.0 - up),
    );
    for (x, up) in [(-6, 3), (-5, 5), (-5, 6), (-4, 8), (-4, 9), (-4, 12)] {
        for x in x..x + 2 + up % 2 {
            paint.put_over(MIDDLE + x, FLOOR - up, MOSS[(3 - (x + 6).min(2)) as usize]);
        }
    }
    let mut paint = paint.outlined(WOOD[0], WOOD[0]);
    // Купола сзади наперёд: место, половина размера, яркость.
    let domes = [
        (-13.0, 40.0, Vec2::new(19.0, 16.0), 1.9),
        (14.0, 39.0, Vec2::new(18.5, 15.0), 1.4),
        (1.0, 68.0, Vec2::new(22.0, 17.0), 3.4),
        (-17.0, 54.0, Vec2::new(18.0, 16.0), 3.3),
        (17.0, 54.0, Vec2::new(18.0, 16.0), 2.5),
        (0.0, 47.0, Vec2::new(21.0, 18.0), 2.9),
    ];
    for (index, (x, up, half, bright)) in domes.into_iter().enumerate() {
        let foliage = Foliage {
            seed: seed * 10 + index as u32,
            leaf: Vec2::new(12.0, 6.6),
            bright,
            ramp: leaves,
        };
        let center = at(x * side * scale, up * scale);
        dome(&mut paint, center, half * scale, &foliage);
    }
    paint
}

fn small_tree(seed: u32, leaves: &Ramp) -> Paint {
    let mut paint = frame();
    let side = if seed.is_multiple_of(2) { 1.0 } else { -1.0 };
    roots(&mut paint, &WOOD, 7.0);
    let bend = |up: f32| side * 3.0 * up * (1.0 - up);
    trunk(
        &mut paint,
        seed,
        18,
        &WOOD,
        |up| 2.4 + 3.0 * (1.0 - up).powi(5),
        bend,
    );
    let mut paint = paint.outlined(WOOD[0], WOOD[0]);
    let foliage = Foliage {
        seed,
        leaf: Vec2::new(11.0, 6.2),
        bright: 3.0,
        ramp: leaves,
    };
    dome(&mut paint, at(side, 26.0), Vec2::new(20.0, 18.0), &foliage);
    paint
}

/// Белый ствол с тёмными чёрточками, листья мелкие и светлые.
fn birch(seed: u32) -> Paint {
    const BARK: [Rgb; 5] = [0x2c2630, 0x6f6a6e, 0xaaa69c, 0xdcd8c6, 0xf8f4e2];
    const TALL: i32 = 50;
    let mut paint = frame();
    let side = if seed.is_multiple_of(2) { 1.0 } else { -1.0 };
    for up in 0..TALL {
        let part = up as f32 / TALL as f32;
        let middle = MIDDLE as f32 + side * 5.0 * part * (1.0 - part);
        let half = 2.6 + 2.0 * (1.0 - part).powi(10);
        for x in (middle - half).round() as i32..=(middle + half).round() as i32 {
            let across = (x as f32 - middle) / half;
            let old = chance(seed, 320, IVec2::new(x / 2, up / 2)) * 9.0 > up as f32;
            let dash = chance(seed, 321, IVec2::new(i32::from(across > 0.1), up / 2)) < 0.2;
            let light = 3.6 - 1.5 * across - if part > 0.75 { 1.2 } else { 0.0 };
            let step = if old || dash { 0.0 } else { light.max(1.0) };
            paint.put(x, FLOOR - up, tone(&BARK, step));
        }
    }
    let mut paint = paint.outlined(BARK[0], BARK[1]);
    for (index, (x, up, half, bright)) in [
        (-9.0, 44.0, Vec2::new(14.0, 11.0), 2.1),
        (9.0, 47.0, Vec2::new(14.0, 11.0), 1.9),
        (0.0, 73.0, Vec2::new(14.0, 13.0), 3.5),
        (-8.0, 60.0, Vec2::new(14.0, 12.0), 3.4),
        (9.0, 61.0, Vec2::new(14.0, 12.0), 2.7),
    ]
    .into_iter()
    .enumerate()
    {
        let foliage = Foliage {
            seed: seed * 10 + index as u32,
            leaf: Vec2::new(8.0, 4.8),
            bright,
            ramp: &BIRCH_LEAVES,
        };
        dome(&mut paint, at(x * side, up), half, &foliage);
    }
    paint
}

/// Ствол наклонён ветром, кверху рыжеет. Хвоя лежит плоскими подушками.
fn pine(seed: u32) -> Paint {
    const TALL: f32 = 68.0;
    let mut paint = frame();
    let side = if seed.is_multiple_of(2) { 1.0 } else { -1.0 };
    let bend = |up: f32| side * (12.0 * up * up - 4.0);
    roots(&mut paint, &WOOD, 8.0);
    trunk(
        &mut paint,
        seed,
        TALL as i32,
        &PINE_WOOD,
        |up| 2.5 + 2.6 * (1.0 - up).powi(6),
        bend,
    );
    for (way, up, long) in [(-1.0, 0.58, 17.0), (1.0, 0.7, 15.0)] {
        let start = at(bend(up), up * TALL);
        let end = start + Vec2::new(way * side * long, -long * 0.5);
        paint.stroke((start, 1.6), (end, 0.8), PINE_WOOD[2]);
    }
    let mut paint = paint.outlined(WOOD[0], WOOD[1]);
    for (index, (x, up, half, bright)) in [
        (-17.0, 51.0, Vec2::new(18.0, 9.0), 2.3),
        (17.0, 58.0, Vec2::new(18.0, 9.5), 2.1),
        (-8.0, 67.0, Vec2::new(20.0, 10.0), 3.0),
        (6.0, 77.0, Vec2::new(18.0, 10.0), 3.4),
    ]
    .into_iter()
    .enumerate()
    {
        needles(
            &mut paint,
            seed * 10 + index as u32,
            at(x * side, up),
            half,
            bright,
        );
    }
    paint
}

/// Подушка хвои: пучки иголок веером вверх и в стороны.
fn needles(paint: &mut Paint, seed: u32, center: Vec2, half: Vec2, bright: f32) {
    paint.ellipse(center, half * 0.8, |_| Some(NEEDLES[0]));
    for row in 0..4 {
        let up = 1.0 - row as f32 / 1.8;
        let wide = (1.0 - 0.7 * up * up).max(0.1).sqrt() * half.x;
        let count = (wide / 3.2) as i32;
        for index in 0..=count {
            let random = |salt| chance(seed, salt, IVec2::new(row, index));
            let across = (index as f32 / count.max(1) as f32 * 2.0 - 1.0) * 0.86;
            let root = center + Vec2::new(across * wide, (0.55 - 0.62 * up) * half.y);
            let light = bright + 1.3 * up - 0.7 * across + random(330) - 0.5;
            for needle in -3..=3 {
                let way = Vec2::from_angle(needle as f32 * 0.36 + 0.5 * across);
                let way = Vec2::new(way.y, -way.x);
                let long = 5.6 + 2.0 * random(331) - 0.5 * (needle as f32).abs();
                let shade = f32::from(needle > 0) + f32::from(needle == 3);
                let tip = root + way * long;
                paint.stroke((root, 0.7), (tip, 0.4), tone(&NEEDLES, light - shade));
                paint.put(
                    tip.x as i32,
                    tip.y as i32,
                    tone(&NEEDLES, light - shade + 1.0),
                );
            }
        }
    }
}

/// Ель конусом: ярусы ветвей лежат друг на друге, лапы свисают вниз и в стороны.
/// `tall` — высота, `wide` — половина ширины нижнего яруса.
fn spruce(seed: u32, tall: f32, wide: f32, tiers: i32) -> Paint {
    let mut paint = frame();
    roots(&mut paint, &WOOD, 6.0);
    trunk(&mut paint, seed, 14, &WOOD, |_| 2.6, |_| 0.0);
    let mut paint = paint.outlined(WOOD[0], WOOD[0]);
    let step = (tall - 8.0) / (tiers as f32 + 1.0);
    for tier in 0..tiers {
        let half = wide * (1.0 - tier as f32 / (tiers as f32 + 0.15));
        let low = 9.0 + step * tier as f32;
        let high = low + step * 1.55;
        // Тёмная глубина яруса и тень под ним.
        for (x, y, point) in Paint::around(at(0.0, (low + high) / 2.0), Vec2::new(half, step)) {
            let across = (point.x - MIDDLE as f32).abs() / half;
            let up = FLOOR as f32 - point.y;
            if across < 0.88 && up > low - 3.0 + 4.0 * across && up < high - step * 1.5 * across {
                paint.put(x, y, SPRUCE_NEEDLES[0]);
            }
        }
        // Ряды лап снизу вверх: верхние ложатся поверх нижних.
        for row in 0..3 {
            let part = row as f32 / 3.0;
            let reach = half * (1.0 - 0.9 * part);
            let count = (reach / 2.6).round().max(1.0) as i32;
            for index in 0..=count {
                let random = |salt| chance(seed, salt, IVec2::new(tier * 3 + row, index));
                let across = index as f32 / count as f32 * 2.0 - 1.0;
                let root = at(
                    across * reach * 0.72,
                    low + step * (0.5 + part) + 2.5 * across * across,
                );
                let light = 3.9 - 1.6 * across - 0.7 * part + random(332) - 0.5;
                // У верхушки лапы короче и прижаты к стволу.
                let long = (step * 0.42 + 2.5 * random(333)).min(2.0 + half * 0.5);
                let aside = across * (half / 14.0).min(1.0);
                paw(&mut paint, root, aside, long, light);
            }
        }
    }
    let top = at(0.0, tall - 1.0);
    let below = at(0.0, tall - step);
    paint.stroke((below, 2.6), (top, 0.5), SPRUCE_NEEDLES[2]);
    paint.stroke((below - Vec2::X, 1.2), (top, 0.5), SPRUCE_NEEDLES[4]);
    paint
}

/// Еловая лапа: иголки веером вниз. `across` от −1 до 1 — в какую сторону она отведена.
fn paw(paint: &mut Paint, root: Vec2, across: f32, long: f32, light: f32) {
    for needle in [-2, 2, -1, 1, 0_i32] {
        let turn = 0.95 * across + 0.3 * needle as f32;
        let way = Vec2::new(turn.sin(), turn.cos());
        let tip = root + way * (long - 0.7 * needle.abs() as f32);
        let shade = 0.8 * needle.abs() as f32;
        let color = |more: f32| tone(&SPRUCE_NEEDLES, (light - shade + more).max(1.0));
        paint.stroke((root, 0.9), (tip, 0.5), color(0.0));
        paint.put(tip.x as i32, tip.y as i32, color(1.4));
    }
}

/// Крона липы яйцом, шире книзу и начинается низко. Листья широкие, в них бледные соцветия.
fn linden(seed: u32, scale: f32) -> Paint {
    const BLOSSOM: [Rgb; 3] = [0xa79a4c, 0xe6d683, 0xfbf3bd];
    let mut paint = frame();
    let side = if seed.is_multiple_of(2) { 1.0 } else { -1.0 };
    roots(&mut paint, &LINDEN_WOOD, 11.0 * scale);
    trunk(
        &mut paint,
        seed,
        (32.0 * scale) as i32,
        &LINDEN_WOOD,
        |up| (3.8 + 4.0 * (1.0 - up).powi(6)) * scale,
        |_| 0.0,
    );
    let mut paint = paint.outlined(LINDEN_WOOD[0], LINDEN_WOOD[0]);
    // Купола сзади наперёд: место, половина размера, яркость.
    let domes = [
        (-13.0, 32.0, Vec2::new(16.0, 13.0), 1.9),
        (13.0, 32.0, Vec2::new(16.0, 13.0), 1.4),
        (0.0, 76.0, Vec2::new(12.0, 11.0), 3.7),
        (9.0, 62.0, Vec2::new(14.0, 13.0), 2.6),
        (-9.0, 62.0, Vec2::new(14.0, 13.0), 3.5),
        (14.0, 46.0, Vec2::new(15.0, 14.0), 2.1),
        (-14.0, 46.0, Vec2::new(15.0, 14.0), 3.1),
        (0.0, 42.0, Vec2::new(18.0, 16.0), 2.8),
    ];
    for (index, (x, up, half, bright)) in domes.into_iter().enumerate() {
        let foliage = Foliage {
            seed: seed * 10 + index as u32,
            leaf: Vec2::new(8.6, 6.8),
            bright,
            ramp: &LINDEN_LEAVES,
        };
        // Листья молодой липы такие же, поэтому купола уменьшаются не так сильно.
        let half = half * scale.max(0.66);
        dome(&mut paint, at(x * scale, up * scale), half, &foliage);
    }
    // Соцветия: прицветник и под ним три цветка.
    for (index, (x, up)) in [
        (-19.0, 48.0),
        (-9.0, 58.0),
        (-3.0, 72.0),
        (7.0, 64.0),
        (15.0, 50.0),
        (3.0, 48.0),
        (-10.0, 38.0),
        (9.0, 34.0),
    ]
    .into_iter()
    .enumerate()
    {
        if scale < 0.7 && index % 2 == 1 {
            continue;
        }
        let jitter = |salt| chance(seed, salt, IVec2::new(index as i32, 0)) * 4.0 - 2.0;
        let place = at((x * side + jitter(334)) * scale, up * scale + jitter(335));
        let IVec2 { x, y } = place.as_ivec2();
        for (dx, dy, step) in [
            (0, -2, 0),
            (0, -1, 0),
            (-2, 1, 1),
            (-1, 0, 2),
            (0, 1, 1),
            (1, 0, 2),
            (2, 1, 1),
            (0, 2, 2),
            (-1, 2, 0),
            (1, 2, 0),
        ] {
            paint.put(x + dx, y + dy, BLOSSOM[step]);
        }
    }
    paint
}

fn bush(seed: u32, berries: bool) -> Paint {
    let mut paint = frame();
    let foliage = Foliage {
        seed,
        leaf: Vec2::new(11.0, 6.4),
        bright: 3.2,
        ramp: &LEAVES,
    };
    dome(&mut paint, at(0.0, 12.0), Vec2::new(20.0, 14.5), &foliage);
    paint.put(MIDDLE, FLOOR, LEAVES[0]);
    if berries {
        for (x, up) in [(-9, 13), (1, 19), (8, 10), (-3, 7), (-13, 6), (12, 16)] {
            berry(&mut paint, x, up, &AUTUMN);
        }
    }
    paint
}

/// Ягода 3×3 с бликом и тёмным краем снизу.
pub(super) fn berry(paint: &mut Paint, x: i32, up: i32, ramp: &Ramp) {
    let rows = [[3, 4, 2], [4, 3, 2], [2, 2, 1]];
    for (y, row) in rows.into_iter().enumerate() {
        for (dx, step) in row.into_iter().enumerate() {
            paint.put(MIDDLE + x + dx as i32, FLOOR - up + y as i32, ramp[step]);
        }
    }
    paint.put(MIDDLE + x, FLOOR - up, ramp[6]);
}

/// Округлый валун: пласты света, трещины и мох сверху.
pub(super) fn boulder(paint: &mut Paint, seed: u32, center: Vec2, half: Vec2, mossy: bool) {
    for (x, y, point) in Paint::around(center, half) {
        let part = (point - center) / half;
        let angle = (part.to_angle() * 2.0).round() as i32;
        // Край чуть гранёный.
        let edge = 1.0 - 0.09 * chance(seed, 340, IVec2::new(angle, 0));
        // Низ камня врос в землю, поэтому плоский.
        let far = (part.x.abs().powf(2.1)
            + part.y.abs().powf(if part.y > 0.0 { 2.6 } else { 1.9 }))
        .sqrt()
            / edge;
        if far > 1.0 {
            continue;
        }
        let rim = far > 1.0 - 1.7 / half.min_element();
        // Пласты идут дугами поперёк камня.
        let layer =
            part.y * 3.2 + part.x * part.x * 1.1 + 0.4 * chance(seed, 341, IVec2::new(x / 6, 0));
        let seam = layer.rem_euclid(1.0) < 0.17 && far > 0.35;
        let light =
            3.9 + 1.9 * part.dot(LIGHT) + 0.8 * chance(seed, 342, IVec2::new(x / 3, y / 2)) - 0.4;
        let color = if rim {
            ROCK[usize::from(part.dot(LIGHT) > 0.3)]
        } else {
            tone(&ROCK, if seam { light - 1.4 } else { light }.max(1.0))
        };
        paint.put(x, y, color);
        let hang = -0.62 + 0.34 * chance(seed, 343, IVec2::new(x / 3, 0));
        if mossy && !rim && part.y < hang && part.x < 0.45 {
            let light = 2.4 + 1.5 * chance(seed, 344, IVec2::new(x, y)) - part.x;
            paint.put(x, y, tone(&MOSS, light));
        }
    }
}

/// Кучка из трёх камней. `foot` — травинки или песок у подошвы.
fn stones(foot: &[Rgb]) -> Paint {
    let mut paint = frame();
    let mossy = foot.len() > 2;
    boulder(&mut paint, 1, at(-2.0, 12.5), Vec2::new(15.0, 13.0), mossy);
    boulder(&mut paint, 2, at(13.0, 6.5), Vec2::new(10.5, 8.0), false);
    boulder(&mut paint, 3, at(-15.0, 4.5), Vec2::new(8.0, 6.0), false);
    feet(&mut paint, 1, 22, foot);
    paint
}

/// Подошву закрывают травинки: `foot` — цвета от корня к кончику.
pub(super) fn feet(paint: &mut Paint, seed: u32, half: i32, foot: &[Rgb]) {
    for x in -half..=half {
        let tall = (chance(seed, 345, IVec2::new(x, 0)) * (foot.len() as f32 * 2.0 + 0.8)) as i32;
        for up in 0..tall {
            paint.put(MIDDLE + x, FLOOR - up, foot[(up / 2) as usize % foot.len()]);
        }
    }
    paint.put(MIDDLE, FLOOR, foot[0]);
}

/// Кованый фонарь на столбе. Огонёк на той же высоте, что и в варианте 1.
fn lantern() -> Paint {
    const IRON: [Rgb; 5] = [0x14121e, 0x2a2636, 0x474357, 0x6f6b7c, 0xa8a3a6];
    const FIRE: [Rgb; 4] = [0xc55b24, 0xf09a38, 0xffd66e, 0xfff6cf];
    let mut paint = frame();
    let mut fill = |x: i32, up: i32, wide: i32, tall: i32, color| {
        for up in up..up + tall {
            for x in x..x + wide {
                paint.put(MIDDLE + x, FLOOR - up, color);
            }
        }
    };
    // Столб и ступенчатое основание.
    for (x, step) in [(-2, 4), (-1, 4), (0, 3), (1, 2)] {
        fill(x, 0, 1, 44, WOOD[step]);
    }
    for (half, up) in [(6, 0), (5, 2), (3, 4)] {
        fill(-half, up, half * 2, 2, IRON[2]);
        fill(-half, up + 1, half * 2, 1, IRON[3]);
        fill(half - 2, up, 2, 2, IRON[1]);
    }
    fill(-3, 24, 6, 2, IRON[3]);
    fill(1, 24, 2, 2, IRON[1]);
    // Стекло в раме.
    fill(-5, 44, 10, 2, IRON[2]);
    fill(-5, 45, 10, 1, IRON[4]);
    fill(-6, 46, 12, 13, IRON[1]);
    fill(-5, 47, 10, 11, FIRE[1]);
    fill(-4, 48, 8, 9, FIRE[2]);
    fill(-2, 49, 4, 6, FIRE[3]);
    fill(4, 47, 1, 11, FIRE[0]);
    fill(-6, 46, 1, 13, IRON[3]);
    // Крыша уступами и кольцо.
    for (row, half) in [8, 7, 6, 4, 3, 1, 1].into_iter().enumerate() {
        fill(-half, 59 + row as i32, half * 2, 1, IRON[2]);
        fill(-half, 59 + row as i32, half, 1, IRON[3]);
        fill(half - 1, 59 + row as i32, 1, 1, IRON[1]);
    }
    fill(-7, 60, 5, 1, IRON[4]);
    paint.outlined(IRON[0], IRON[0])
}

/// Тень лежит вокруг основания и вытянута от света вправо.
fn shadow(half: Vec2) -> Paint {
    let mut paint = frame();
    let center = at(half.x * 0.3, 4.0);
    paint.ellipse(center, half, |_| Some(0x0c1a26));
    // Тест и посадка на землю ждут точку в нижнем ряду.
    paint.put(MIDDLE, FLOOR, 0x0c1a26);
    paint
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plants_stand_on_the_floor_and_fit_the_frame() {
        let sheet = sheet();
        let side = PLANT_SIZE * DETAIL;
        assert_eq!((sheet.width, sheet.height), (PLANT_COLUMNS * side, side));
        let filled = |frame: usize, x: usize, y: usize| {
            sheet.rgba[(y * sheet.width + frame * side + x) * 4 + 3] > 0
        };
        for frame in 0..PLANT_COLUMNS {
            let low = (FLOOR as usize..side).any(|y| (0..side).any(|x| filled(frame, x, y)));
            assert!(low, "кадр {frame} висит в воздухе");
            for at in 0..side {
                let edge =
                    filled(frame, at, 0) || filled(frame, 0, at) || filled(frame, side - 1, at);
                assert!(!edge, "кадр {frame} обрезан");
            }
        }
    }
}
