//! Подлесок и берег: папоротник, валежник, грибы, шиповник, рогоз, пни,
//! муравейники, камни в лишайнике, а на песке колосняк и водоросли. Кадры те же, что у деревьев, и лежат в одном листе с ними.

use bevy::math::{IVec2, Vec2};

use super::{
    pixels::Symbols,
    plants::{FLOOR, Frame, GREEN, MIDDLE},
};
use crate::world::noise::chance;

fn random(seed: u32, x: i32, y: i32) -> f32 {
    chance(seed, 50, IVec2::new(x, y))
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
