//! Каменная кладка обрыва и плоские камни брода. Хранится ступень света, а не цвет:
//! вариант 1 берёт по ней символ палитры, вариант 2 — свой ряд цветов.
//!
//! Плотность — две точки на точку мира, ось Y вниз.

use std::sync::LazyLock;

use bevy::math::{IVec2, Vec2};

use crate::world::noise::{chance, tiled};

/// Сторона образца. Степень двойки, повторяется без швов.
const SIDE: i32 = 256;
/// Камней в ряду и рядов в образце.
const STONES: IVec2 = IVec2::new(10, 7);
/// Ступеней света от шва до блика.
pub const TONES: usize = 7;
/// Откуда светит: сверху слева, как весь мир.
const LIGHT: Vec2 = Vec2::new(-0.5, -0.86);

static STONEWORK: LazyLock<Vec<u8>> = LazyLock::new(|| {
    (0..SIDE * SIDE)
        .map(|index| stonework(IVec2::new(index % SIDE, index / SIDE)) as u8)
        .collect()
});

/// Считает кладку заранее: при первой скале был бы рывок.
pub fn prepare() {
    LazyLock::force(&STONEWORK);
}

/// Ступень кладки в точке мира.
#[inline]
pub fn tone(at: IVec2) -> i32 {
    let place = at & (SIDE - 1);
    i32::from(STONEWORK[(place.y * SIDE + place.x) as usize])
}

/// Валуны стоят столбами: каждый выше своей ширины, соседние столбы сдвинуты на полкамня.
fn stonework(at: IVec2) -> i32 {
    let size = Vec2::splat(SIDE as f32) / STONES.as_vec2();
    let shake = Vec2::new(
        tiled(280, at, IVec2::splat(8), IVec2::splat(SIDE)) - 0.5,
        tiled(281, at, IVec2::splat(8), IVec2::splat(SIDE)) - 0.5,
    );
    // Рваные края: точка чуть сдвинута шумом.
    let point = (at.as_vec2() + 0.5 + shake * 5.0) / size;
    let column = point.x.floor() as i32;

    // Два ближайших камня: место внутри первого и насколько далеко второй.
    let (mut first, mut second) = ((f32::MAX, Vec2::ZERO, IVec2::ZERO), f32::MAX);
    for x in column - 1..=column + 1 {
        let lift = 0.5 * x.rem_euclid(2) as f32;
        let row = (point.y - lift).floor() as i32;
        for y in row - 1..=row + 1 {
            let stone = IVec2::new(x, y).rem_euclid(STONES);
            let random = |salt| chance(0, salt, stone) - 0.5;
            let center = Vec2::new(
                x as f32 + 0.5 + 0.45 * random(282),
                y as f32 + lift + 0.5 + 0.55 * random(283),
            );
            let out = point - center;
            let far = Vec2::new(out.x * 1.15, out.y * 0.8).length();
            if far < first.0 {
                second = first.0;
                first = (far, out, stone);
            } else {
                second = second.min(far);
            }
        }
    }
    let (far, out, stone) = first;
    let gap = second - far;
    if gap < 0.07 {
        return 0;
    }
    let lit = (out / 0.6).dot(LIGHT);
    if gap < 0.17 && lit < 0.1 {
        return 1;
    }
    // Свет ложится ровными пятнами, а не плавно.
    let base = 3 - i32::from(chance(0, 284, stone) < 0.3);
    let step = match lit {
        lit if lit > 0.62 => 2,
        lit if lit > 0.12 => 1,
        lit if lit > -0.35 => 0,
        _ => -1,
    };
    // Редкие трещинки вдоль камня.
    let crack = tiled(285, at, IVec2::new(4, 16), IVec2::splat(SIDE)) > 0.86;
    (base + step - i32::from(crack)).clamp(1, TONES as i32 - 2)
}

/// Камень брода на клетке 32 × 32: ступень или `None`, если здесь вода.
/// `look` — случайное число клетки.
pub fn ford_stone(look: u32, at: IVec2) -> Option<i32> {
    let random = |salt| chance(look, salt, IVec2::ZERO);
    let big = (
        Vec2::new(13.0 + 6.0 * random(290), 13.0 + 2.0 * random(291)),
        Vec2::new(10.0 + 2.0 * random(292), 8.0 + 2.0 * random(293)),
    );
    // Маленький камень то слева, то справа.
    let side = if random(294) < 0.5 { 5.5 } else { 26.5 };
    let small = (
        Vec2::new(side, 24.0 - 3.0 * random(295)),
        Vec2::new(4.0, 2.8),
    );
    let point = at.as_vec2() + 0.5;
    let bump = 0.12 * (chance(look, 296, at / 4) - 0.5);
    [big, small].into_iter().find_map(|(center, half)| {
        let far = |lower: f32| {
            let part = (point - center - Vec2::Y * lower) / half;
            // Показатель больше двух: камень скорее плитка, чем овал.
            part.x.abs().powf(2.6) + part.y.abs().powf(2.6) + bump
        };
        let top = far(0.0);
        if top <= 1.0 {
            let part = (point - center) / half;
            let lit = part.dot(LIGHT);
            return Some(match top {
                top if top > 0.72 && lit > 0.2 => 6,
                top if top > 0.72 => 3,
                _ if lit > -0.1 => 5,
                _ => 4,
            });
        }
        // Боковина камня под плоским верхом, ниже тёмная линия у воды.
        match (far(2.0) <= 1.0, far(4.0) <= 1.0) {
            (true, _) => Some(2),
            (_, true) => Some(0),
            _ => None,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stonework_has_no_seam_and_uses_every_light() {
        let mut seen = [false; TONES];
        for y in 0..SIDE {
            for x in 0..SIDE {
                let at = IVec2::new(x, y);
                seen[tone(at) as usize] = true;
                assert_eq!(tone(at), tone(at - SIDE));
            }
        }
        assert!(seen[..TONES - 1].iter().all(|seen| *seen), "{seen:?}");
        // За краем образца камни продолжаются с другой стороны. Округление может сдвинуть отдельные точки.
        let differ = (0..SIDE)
            .filter(|y| stonework(IVec2::new(SIDE + 1, *y)) != stonework(IVec2::new(1, *y)));
        assert!(differ.count() < 4);
    }

    #[test]
    fn ford_stones_stay_inside_their_tile_and_leave_water_around() {
        for look in 0..200 {
            let edge = (0..32).flat_map(|along| {
                [(along, 0), (along, 31), (0, along), (31, along)].map(IVec2::from)
            });
            for at in edge {
                assert_eq!(ford_stone(look, at), None, "{look}, {at}");
            }
            assert!(ford_stone(look, IVec2::splat(16)).is_some());
        }
    }
}
