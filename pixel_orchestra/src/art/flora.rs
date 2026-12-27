//! Подлесок и берег: папоротник, валежник, грибы, шиповник, рогоз, кувшинки, пни,
//! муравейники, камни в лишайнике, весенние цветы, а на песке колосняк и водоросли. Кадры те же, что у деревьев, и лежат в одном листе с ними.

use bevy::math::{IVec2, Vec2};

use super::{
    pixels::Symbols,
    plants::{FLOOR, Frame, GREEN, MIDDLE},
};
use crate::world::noise::chance;

fn random(seed: u32, x: i32, y: i32) -> f32 {
    chance(seed, 50, IVec2::new(x, y))
}

/// Пять перистых листьев дугами расходятся из одной точки.
pub fn fern(seed: u32) -> Symbols {
    let mut frame = Frame::new();
    // Сначала задний лист, потом верхние, боковые последними. Сторона, высота, насколько свисает.
    let fronds = [
        (0.1, 15.0, 0.9),
        (-0.62, 14.0, 1.15),
        (0.68, 13.0, 1.2),
        (-1.0, 8.0, 1.5),
        (1.0, 7.0, 1.5),
    ];
    let root = Vec2::new(MIDDLE as f32, FLOOR as f32);
    for (index, (side, height, droop)) in fronds.into_iter().enumerate() {
        let height = height + 2.0 * random(seed, index as i32, 0) - 1.0;
        let along = |part: f32| {
            root + Vec2::new(
                side * 14.0 * part,
                -height * (2.0 * part - droop * part * part),
            )
        };
        // Задний лист темнее.
        let ramp = if index == 0 {
            ['V', 'V', 'T']
        } else {
            ['X', 'W', 'T']
        };
        for step in 0..=24 {
            let part = step as f32 / 24.0;
            let at = along(part);
            let way = (along(part + 0.04) - at).normalize();
            // Поперёк листа, к свету.
            let up = if way.x >= 0.0 {
                way.perp()
            } else {
                -way.perp()
            } * -1.0;
            // Край зубчатый: каждая вторая пара пёрышек короче.
            let wide = 3.2 * (1.0 - part).powf(0.7) * (part * 6.0).min(1.0);
            let wide = if step / 2 % 2 == 0 { wide } else { wide - 1.3 };
            for out in -3..=3 {
                let out = out as f32;
                if out.abs() > wide {
                    continue;
                }
                let dot = at + up * out + way * out.abs() * 0.5;
                let tone = match out {
                    _ if out > 1.5 => 0,
                    _ if out > -0.5 => 1,
                    _ => 2,
                };
                frame.put(dot.x.round() as i32, dot.y.round() as i32, ramp[tone]);
            }
            // Жилка.
            if index > 0 && step < 16 {
                frame.put(at.x.round() as i32, at.y.round() as i32, 'V');
            }
        }
    }
    for x in -2..=2 {
        frame.put(MIDDLE + x, FLOOR, 'T');
    }
    frame.0
}

/// Упавший ствол во мху, слева виден спил.
pub fn log() -> Symbols {
    let mut frame = Frame::new();
    let bark = ['t', 'b', 'b', 'B', 'b', 'B', 'B', 'z', 'z'];
    for x in -11..=15 {
        let moss = 1 + (4.0 * random(1, x / 3, 0) + 1.5 * random(1, x, 1)) as i32;
        let end = i32::from(x > 13);
        for (y, bark) in bark.into_iter().enumerate() {
            let y = y as i32;
            if y < end || y > 8 - end {
                continue;
            }
            let groove = random(1, x / 4, y + 10) < 0.25;
            let symbol = match y {
                0 if x < 12 => 'X',
                _ if y < moss && x < 12 => ['W', 'W', 'V', 'V', 'T', 'T'][y as usize],
                _ if groove => 'z',
                _ => bark,
            };
            frame.put(MIDDLE + x, FLOOR - 8 + y, symbol);
        }
    }
    let end = Vec2::new((MIDDLE - 11) as f32, FLOOR as f32 - 3.5);
    frame.ellipse(end, Vec2::new(3.5, 4.5), |part| match part.length() {
        far if far > 0.8 => 'B',
        far if far > 0.55 => 't',
        far if far > 0.3 => 'S',
        _ => 'b',
    });
    // Обломанный сук и папоротник у ствола.
    for (x, y, symbol) in [
        (5, 9, 'b'),
        (6, 10, 'b'),
        (7, 11, 't'),
        (6, 9, 'B'),
        (11, 1, 'W'),
        (12, 2, 'X'),
        (13, 3, 'X'),
        (12, 0, 'V'),
        (14, 1, 'W'),
        (15, 2, 'W'),
    ] {
        frame.put(MIDDLE + x, FLOOR - y, symbol);
    }
    frame.0
}

pub(super) const RED_CAP: [char; 3] = ['Z', '%', '&'];
pub(super) const BROWN_CAP: [char; 3] = ['B', 'b', 't'];

/// Семейка из `count` грибов, не больше трёх. `cap` — тень, основа и свет шляпки.
pub(super) fn mushrooms(cap: [char; 3], spotted: bool, count: usize) -> Symbols {
    let mut frame = Frame::new();
    // Место, высота ножки и половина ширины шляпки.
    let family = [(3, 7, 5), (-5, 5, 4), (8, 2, 3)];
    for (x, stem, wide) in family.into_iter().take(count) {
        for up in 0..=stem {
            frame.put(MIDDLE + x - 1, FLOOR - up, 'a');
            frame.put(MIDDLE + x, FLOOR - up, 'i');
        }
        let (center, high) = (MIDDLE + x, FLOOR - stem);
        let tall = wide - 1;
        for up in 0..=tall {
            let part = up as f32 / (tall as f32 + 0.6);
            let half = (wide as f32 * (1.0 - part * part).sqrt()).round() as i32;
            for dx in -half..half {
                let symbol = match () {
                    () if up == 0 || dx == half - 1 => cap[0],
                    () if dx < 0 && up > 1 => cap[2],
                    () => cap[1],
                };
                frame.put(center + dx, high - up, symbol);
            }
        }
        if spotted {
            for (dx, up) in [(-2, 1), (0, 2), (2, 1), (-1, 3)] {
                if up < tall && dx < wide - 1 {
                    frame.put(center + dx, high - up, 'I');
                }
            }
        }
    }
    for (x, up) in [(-8, 1), (-7, 0), (-2, 0), (-1, 1), (5, 0), (6, 1), (10, 0)] {
        frame.put(MIDDLE + x, FLOOR - up, if up == 0 { '1' } else { '3' });
    }
    frame.0
}

pub fn toadstools() -> Symbols {
    mushrooms(RED_CAP, true, 3)
}

pub fn brown_mushrooms() -> Symbols {
    mushrooms(BROWN_CAP, false, 3)
}

/// Куст с дугами веток, на которых висят ягоды.
pub fn rose_hip() -> Symbols {
    let mut frame = Frame::new();
    let center = Vec2::new(MIDDLE as f32, FLOOR as f32 - 6.5);
    frame.crown(8, center, Vec2::new(9.0, 7.0), 2.9, &GREEN);
    for side in [-1, 1] {
        for step in 0..9 {
            let (x, up) = (side * (5 + step), 11 + step - step * step / 5);
            frame.put(MIDDLE + x, FLOOR - up, 'b');
            if step % 3 == 1 {
                frame.put(MIDDLE + x, FLOOR - up - 1, 'W');
                frame.put(MIDDLE + x + side, FLOOR - up - 1, 'V');
            }
        }
    }
    let berries = [
        (-12, 8),
        (12, 9),
        (-9, 5),
        (-7, 11),
        (-4, 8),
        (-3, 4),
        (0, 11),
        (1, 7),
        (4, 3),
        (5, 10),
        (8, 6),
        (9, 12),
    ];
    // Приглушённые: ярче всего в мире должны быть источники.
    for (x, up) in berries {
        frame.put(MIDDLE + x, FLOOR - up, '&');
        frame.put(MIDDLE + x + 1, FLOOR - up, '%');
        frame.put(MIDDLE + x, FLOOR - up + 1, '%');
        frame.put(MIDDLE + x + 1, FLOOR - up + 1, 'Z');
    }
    frame.0
}

/// Рогоз стоит в воде у берега.
pub fn cattail(seed: u32) -> Symbols {
    let mut frame = Frame::new();
    for x in -8..=8 {
        if random(seed, x / 3, 5) < 0.6 {
            frame.put(MIDDLE + x, FLOOR, 'N');
        }
    }
    for blade in 0..11 {
        let root = blade - 5;
        let tall = 9 + (9.0 * random(seed, blade, 1)) as i32;
        let lean = root as f32 * 0.05 + 0.2 * (random(seed, blade, 2) - 0.5);
        let color = ['W', 'V', 'T'][(random(seed, blade, 3) * 3.0) as usize];
        for up in 0..tall {
            let bend = lean * (up * up) as f32 / 10.0;
            let symbol = if up > tall - 4 { 'X' } else { color };
            frame.put(MIDDLE + root + bend.round() as i32, FLOOR - 1 - up, symbol);
        }
    }
    for (index, x) in [-4, 0, 4].into_iter().enumerate() {
        let tall = 15 + (6.0 * random(seed, index as i32, 4)) as i32;
        for up in 0..tall + 7 {
            let symbols: &[char] = match up - tall {
                ..0 => &['V'],
                0..=4 => &['b', 'B'],
                _ => &['t'],
            };
            for (dx, symbol) in symbols.iter().enumerate() {
                frame.put(MIDDLE + x + dx as i32, FLOOR - 1 - up, *symbol);
            }
        }
    }
    frame.0
}

/// Круглые листья на воде, у каждого вырез. `flower` — раскрыт ли цветок.
pub fn water_lily(flower: bool) -> Symbols {
    let mut frame = Frame::new();
    let side = if flower { 1.0 } else { -1.0 };
    for (x, up, wide) in [(-3.5, 9.0, 4.0), (3.5, 7.0, 4.5), (-1.5, 3.0, 5.0)] {
        let center = Vec2::new(MIDDLE as f32 + side * x, FLOOR as f32 - up);
        let size = Vec2::new(wide, wide * 0.55);
        frame.ellipse(center + Vec2::Y, size, |_| 'J');
        frame.ellipse(center, size, |part| match () {
            // Вырез и прожилка.
            () if part.x > 0.0 && part.y.abs() < part.x * 0.3 => 'L',
            () if part.length_squared() > 0.6 && part.y < 0.0 => 'X',
            () if part.y > 0.35 => 'V',
            () => 'W',
        });
    }
    frame.put(MIDDLE, FLOOR, 'L');
    if flower {
        let rows = ["...a...", ".a.a.a.", "aIaIaIa", "iaIsIai", ".iaaai."];
        for (y, row) in rows.iter().enumerate() {
            for (x, symbol) in row.chars().enumerate().filter(|(_, symbol)| *symbol != '.') {
                frame.put(MIDDLE - 4 + x as i32, FLOOR - 9 + y as i32, symbol);
            }
        }
    }
    frame.0
}

/// Широкий старый пень с корнями. Просто пень: он не звучит.
pub fn mossy_stump() -> Symbols {
    let mut frame = Frame::new();
    for up in 0..12 {
        let root = [5, 3, 2, 1][(up as usize).min(3)] * i32::from(up < 4);
        let half = 8 + root;
        for x in -half..=half {
            // Между корнями просветы.
            if up == 0 && (x + 20) % 7 > 4 {
                continue;
            }
            // Мох свисает со спила слева и лежит на корнях.
            let hangs = 6.0 * random(3, (x + 20) / 3, 0) + 1.5 * random(3, x, 1);
            let mossy = (x < 3 && (12 - up) as f32 <= hangs) || (up < 3 && (x + 20) % 9 < 4);
            let shade = i32::from(x > 2) + i32::from(x > 6) + i32::from((x + 20) % 4 == 0);
            let symbol = if mossy {
                ['W', 'V', 'V', 'T'][shade as usize]
            } else {
                ['t', 'b', 'B', 'z'][shade as usize]
            };
            frame.put(MIDDLE + x, FLOOR - up, symbol);
        }
    }
    let top = Vec2::new(MIDDLE as f32 + 0.5, FLOOR as f32 - 12.0);
    frame.ellipse(top, Vec2::new(8.5, 3.6), |part| match part.length() {
        far if far > 0.86 => 'B',
        far if far > 0.66 => 'S',
        far if far > 0.5 => 't',
        far if far > 0.26 => 'S',
        _ => 't',
    });
    for (x, up) in [(-8, 13), (-7, 14), (-6, 14), (-5, 15), (-7, 13), (-6, 13)] {
        frame.put(MIDDLE + x, FLOOR - up, if up > 13 { 'X' } else { 'W' });
    }
    frame.0
}

/// Холмик из хвоинок, по нему ползут муравьи.
pub fn anthill() -> Symbols {
    let mut frame = Frame::new();
    for up in 0..15 {
        let part = up as f32 / 15.0;
        let half = (14.0 * (1.0 - part.powf(1.4))) as i32 + (2.0 * random(4, 0, up)) as i32;
        for x in -half..=half {
            let away = x as f32 / 14.0 - part * 0.5;
            let tone = 2.0 - 1.8 * away + 1.8 * random(4, (x + up) / 2, up) - 0.9;
            let symbol = ['5', '6', '7', '8'][tone.clamp(0.0, 3.0) as usize];
            frame.put(MIDDLE + x, FLOOR - up, symbol);
        }
    }
    for (x, up) in [(-6, 3), (-4, 6), (-1, 9), (2, 4), (5, 7), (7, 2), (0, 13)] {
        frame.put(MIDDLE + x, FLOOR - up, 'k');
        frame.put(MIDDLE + x + 1, FLOOR - up, 'k');
    }
    for x in [-13, -11, -8, 6, 9, 12] {
        frame.put(MIDDLE + x, FLOOR, '1');
        frame.put(MIDDLE + x, FLOOR - 1, '3');
    }
    frame.0
}

/// Большой валун в пятнах лишайника трёх цветов.
pub fn lichen_stone() -> Symbols {
    let mut frame = Frame::new();
    let floor = FLOOR as f32;
    frame.boulder(5, Vec2::new(24.0, floor - 7.5), Vec2::new(11.0, 8.0));
    // Пятно: место, радиус, цвет края и середины.
    let spots = [
        (-5, 9, 3.0, 'N', 'M'),
        (2, 11, 2.6, 'X', 'W'),
        (0, 5, 2.4, '%', 'Z'),
        (6, 6, 2.8, 'N', 'M'),
        (-7, 4, 2.0, 'X', 'W'),
        (4, 2, 1.8, '%', 'Z'),
    ];
    for (x, up, radius, edge, inside) in spots {
        let center = Vec2::new((MIDDLE + x) as f32 + 0.5, floor - up as f32 + 0.5);
        frame.ellipse(center, Vec2::splat(radius), |part| {
            let at = (part * radius).round().as_ivec2();
            if part.length() < 0.5 || (at.x + at.y) % 3 == 0 {
                inside
            } else {
                edge
            }
        });
    }
    for x in -10..=10 {
        for up in 0..(3.4 * random(6, x, 0)) as i32 {
            frame.put(MIDDLE + x, FLOOR - up, ['1', '2', '3'][up as usize]);
        }
    }
    frame.put(MIDDLE, FLOOR, '1');
    frame.0
}

/// Ставит рисунок из строк на землю посередине кадра.
fn standing(rows: &[&str]) -> Symbols {
    let mut frame = Frame::new();
    let left = MIDDLE - rows[0].len() as i32 / 2;
    let top = FLOOR + 1 - rows.len() as i32;
    for (y, row) in rows.iter().enumerate() {
        for (x, symbol) in row.chars().enumerate().filter(|(_, symbol)| *symbol != '.') {
            frame.put(left + x as i32, top + y as i32, symbol);
        }
    }
    frame.0
}

/// Широкие листья парами, над ними дуги с белыми колокольчиками.
pub fn lily_of_the_valley() -> Symbols {
    standing(&[
        "......VV............",
        ".....V..Va......VV..",
        "..X.V...aia....V..Va",
        ".XWVV....i.X..V...ai",
        ".XWWVa....XWT.VX...i",
        ".XWWaia..XWWT.XWT...",
        ".XWWVi..XWWVTXWWT...",
        "..XWWV..XWWVTXWVT...",
        "..XWWVTXWWVTXWWVT...",
        "...XWVTXWWVTXWVT....",
        "....WVTXWVTXWVT.....",
        ".....VVTWVTWVT......",
        "......TTVTTTT.......",
    ])
}

/// Белые звёздочки ветреницы и сиреневые кисти хохлатки над резными листьями.
pub fn anemones() -> Symbols {
    standing(&[
        "..............p.......",
        "....a........pm.......",
        "...aIa........pp......",
        "....a...a....pm....a..",
        "..X.V..aIa....pp..aIa.",
        ".XWXV...a....pmX...a..",
        "X.W.VX..V.X...VWX..V..",
        ".XWWVWX.VXWX.XVWWX.VX.",
        "..VWVWVXVWVWXVVWVXWVWX",
        "...TVTV.TVTV.TVTV.TVT.",
    ])
}

/// Лисички: шляпка воронкой, край волнистый. Ярче землёй, но не жёлтые, как предметы.
pub fn chanterelles() -> Symbols {
    standing(&[
        "....99.99........",
        "...9SSSSS9.......",
        "...tSSSSSt.......",
        "....tSSSt...99.9.",
        "9.99.tSt...9SSSSt",
        "SSSSttSt....tSSt.",
        ".tSt.tSt.....St..",
        "..St.tSt.....St..",
        ".3St3tStt.3..St3.",
        "13311331.13311331",
    ])
}

/// Калина: рыхлый куст, тяжёлые тёмные гроздья свисают с веток.
pub fn guelder_rose() -> Symbols {
    let mut frame = Frame::new();
    let center = Vec2::new(MIDDLE as f32, FLOOR as f32 - 9.0);
    for up in 0..5 {
        for x in [-3, 0, 3] {
            frame.put(MIDDLE + x + x.signum() * up / 3, FLOOR - up, 'b');
        }
    }
    frame.crown(21, center, Vec2::new(10.0, 8.0), 2.9, &GREEN);
    for (x, up) in [(-10, 9), (-4, 14), (-3, 6), (4, 10), (10, 7)] {
        frame.put(MIDDLE + x, FLOOR - up - 1, 'b');
        for (y, row) in ["%Z%Z", "Z%Z%", ".%Z."].iter().enumerate() {
            for (dx, symbol) in row.chars().enumerate().filter(|(_, symbol)| *symbol != '.') {
                frame.put(MIDDLE + x - 2 + dx as i32, FLOOR - up + y as i32, symbol);
            }
        }
        frame.put(MIDDLE + x - 2, FLOOR - up, '&');
    }
    frame.0
}

/// Сизые листья колосняка дугами в стороны и несколько прямых колосьев.
pub fn lyme_grass(seed: u32) -> Symbols {
    let mut frame = Frame::new();
    for blade in 0..15 {
        let root = blade - 7;
        let tall = 9 + (7.0 * random(seed, blade, 30)) as i32;
        let lean = root as f32 * 0.07 + 0.3 * (random(seed, blade, 31) - 0.5);
        let color = ['2', '3', 'V'][(random(seed, blade, 32) * 3.0) as usize];
        for up in 0..tall {
            let bend = (lean * (up * up) as f32 / 9.0).round() as i32;
            let symbol = match up {
                ..2 => 'V',
                _ if up > tall - 4 => '4',
                _ => color,
            };
            frame.put(MIDDLE + root / 2 + bend, FLOOR - up, symbol);
        }
    }
    for (index, x) in [-4, 0, 3].into_iter().enumerate() {
        let tall = 15 + (6.0 * random(seed, index as i32, 33)) as i32;
        for up in 0..tall + 7 {
            let at = MIDDLE + x + x.signum() * up / 7;
            if up < tall {
                frame.put(at, FLOOR - up, '3');
            } else {
                frame.put(at, FLOOR - up, '9');
                let ear = if up % 2 == 0 { 'S' } else { '8' };
                frame.put(at + 1, FLOOR - up, ear);
            }
        }
    }
    frame.0
}

/// Тёмная низкая полоса: соседние сливаются в одну вдоль воды.
pub fn seaweed(seed: u32) -> Symbols {
    let mut frame = Frame::new();
    for x in -10..=10_i32 {
        let edge = 1.0 - (x.abs() as f32 / 11.0).powi(4);
        let middle = 3 + (2.5 * random(seed, x / 4, 40)) as i32;
        let half = (edge * (1.0 + 2.2 * random(seed, x, 41))).round() as i32;
        for up in middle - half..=middle + half {
            let light = random(seed, x, up + 50);
            let symbol = match up - middle {
                lower if lower == -half => 'z',
                _ if light < 0.12 => 't',
                _ if light < 0.4 => 'T',
                _ if light < 0.6 => '1',
                _ => 'B',
            };
            frame.put(MIDDLE + x, FLOOR - up, symbol);
        }
    }
    // Обрывки стеблей с пузырьками.
    for (x, up, symbol) in [
        (-8, 7, 'T'),
        (-7, 8, '2'),
        (5, 7, 'T'),
        (6, 8, 'b'),
        (0, 0, 'B'),
    ] {
        frame.put(MIDDLE + x, FLOOR - up, symbol);
    }
    frame.0
}
