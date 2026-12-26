//! Образцы земли: бесшовные квадраты травы, тропинки, песка, воды и брода.
//! Из них `world/terrain.rs` собирает картинку каждого чанка.

use bevy::math::IVec2;

use super::{cliff, palette, pixels::PixelSheet};
use crate::world::noise::{self, chance};

/// Сторона образца в пикселях. Образец повторяется без швов.
pub const SWATCH_SIZE: i32 = 128;

/// Место образца в листе.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Swatch {
    Grass,
    Path,
    Sand,
    Water,
    WaterSecondFrame,
    /// Плоские камни на мелководье: по камню на клетку.
    Ford,
}

const SWATCHES: [Swatch; 6] = [
    Swatch::Grass,
    Swatch::Path,
    Swatch::Sand,
    Swatch::Water,
    Swatch::WaterSecondFrame,
    Swatch::Ford,
];

/// Цвет образца в пикселе мира. Ось Y вниз.
pub fn pixel(sheet: &PixelSheet, swatch: Swatch, at: IVec2) -> [u8; 4] {
    let inside = at.rem_euclid(IVec2::splat(SWATCH_SIZE));
    let x = swatch as usize * SWATCH_SIZE as usize + inside.x as usize;
    let start = (inside.y as usize * sheet.width + x) * 4;
    std::array::from_fn(|channel| sheet.rgba[start + channel])
}

pub fn sheet() -> PixelSheet {
    let pictures = SWATCHES.map(draw);
    let side = SWATCH_SIZE as usize;
    let mut rgba = Vec::with_capacity(side * side * SWATCHES.len() * 4);
    for y in 0..side {
        for picture in &pictures {
            for symbol in &picture[y * side..(y + 1) * side] {
                rgba.extend(palette::rgba(*symbol).expect("образцы рисуются цветами палитры"));
            }
        }
    }
    PixelSheet {
        width: side * SWATCHES.len(),
        height: side,
        rgba,
    }
}

/// Плавный шум от 0 до 1, который повторяется через `SWATCH_SIZE`.
/// `spots` — размер пятен в пикселях, делитель `SWATCH_SIZE`.
pub fn tiled_noise(salt: u32, at: IVec2, spots: IVec2) -> f32 {
    noise::tiled(salt, at, spots, IVec2::splat(SWATCH_SIZE))
}

/// Сколько точек вверх тянется травинка в этом столбце: от 0 до `highest`, пучками.
pub fn blades(at: IVec2, highest: i32) -> i32 {
    let tuft = 1.7 * tiled_noise(40, at, IVec2::new(8, 32)) - 0.35;
    let column = at.x.rem_euclid(SWATCH_SIZE);
    let blade = 0.45 + 0.75 * chance(0, 41, IVec2::new(column, 0));
    ((tuft * blade).clamp(0.0, 1.0) * highest as f32).round() as i32
}

fn draw(swatch: Swatch) -> Vec<char> {
    let mut picture: Vec<char> = (0..SWATCH_SIZE * SWATCH_SIZE)
        .map(|index| base(swatch, IVec2::new(index % SWATCH_SIZE, index / SWATCH_SIZE)))
        .collect();
    match swatch {
        Swatch::Grass => {
            // Пучок: три травинки веером, у некоторых светлые кончики.
            for number in 0..34 {
                let tips = if number % 3 == 0 { '4' } else { '3' };
                stamp(&mut picture, number, '1', &[(-1, 1), (0, 1), (1, 1)]);
                stamp(
                    &mut picture,
                    number,
                    '3',
                    &[(-1, 0), (0, 0), (0, -1), (1, 0)],
                );
                stamp(&mut picture, number, tips, &[(-2, -1), (0, -2), (2, -1)]);
            }
            for number in 34..70 {
                stamp(&mut picture, number, '1', &[(0, 0), (1, 0), (1, -1)]);
            }
        }
        Swatch::Path => {
            // Камешек: светлый верх и тень под ним.
            for number in 0..30 {
                stamp(&mut picture, number, '9', &[(0, 0), (1, 0)]);
                stamp(&mut picture, number, '6', &[(0, 1), (1, 1)]);
            }
        }
        Swatch::Sand => {
            // Рябь от ветра и редкие песчинки.
            for number in 0..26 {
                let ripple = &[(0, 0), (1, 0), (2, 0), (3, 0), (4, 1), (5, 1)];
                stamp(&mut picture, number, 'E', ripple);
            }
            for number in 26..60 {
                stamp(&mut picture, number, 'I', &[(0, 0)]);
            }
        }
        Swatch::Ford => {}
        Swatch::Water | Swatch::WaterSecondFrame => {
            // Блики: во втором кадре короче и сдвинуты вниз.
            let glint: &[(i32, i32)] = if swatch == Swatch::Water {
                &[(0, 0), (1, 0), (2, 0), (3, 0), (4, 0), (5, 0), (6, 0)]
            } else {
                &[(1, 1), (2, 1), (3, 1), (4, 1)]
            };
            for number in 0..34 {
                stamp(&mut picture, number, 'N', glint);
            }
        }
    }
    picture
}

/// Крупные пятна тона, на которых потом рисуются мелочи.
fn base(swatch: Swatch, at: IVec2) -> char {
    let noise = |salt, x, y| tiled_noise(salt, at, IVec2::new(x, y));
    match swatch {
        Swatch::Ford => ford(at),
        Swatch::Grass => {
            // Верхний край каждого пятна из травинок.
            let bend = (14.0 * noise(42, 16, 8)) as i32;
            let root = at + IVec2::new(bend, blades(at, 4));
            let noise = |salt, x, y| tiled_noise(salt, root, IVec2::new(x, y));
            let tone = 0.65 * noise(1, 32, 16) + 0.35 * noise(2, 16, 8);
            level(tone, &[(0.36, '1'), (0.64, '2')], '3')
        }
        Swatch::Path => {
            let tone = 0.6 * noise(4, 32, 8) + 0.4 * noise(5, 16, 4);
            level(tone, &[(0.3, '6'), (0.6, '7')], '8')
        }
        Swatch::Sand => {
            let tone = 0.6 * noise(6, 32, 8) + 0.4 * noise(7, 16, 4);
            level(tone, &[(0.28, 'E'), (0.8, 'F')], 'I')
        }
        Swatch::Water | Swatch::WaterSecondFrame => {
            let tone = 0.6 * noise(8, 32, 4) + 0.4 * noise(9, 16, 2);
            level(tone, &[(0.42, 'J'), (0.7, 'L')], 'M')
        }
    }
}

/// Светлое мелководье с камнем посреди каждой клетки.
fn ford(at: IVec2) -> char {
    const TILE: i32 = 16;
    const STONE: [char; cliff::TONES] = ['J', 'q', 'q', 'x', 'i', 'i', 'a'];
    // Клетка мира в образце начинается с нижнего ряда предыдущей.
    let at = (at - IVec2::Y).rem_euclid(IVec2::splat(SWATCH_SIZE));
    let look = noise::hash(0, 10, at / TILE);
    match cliff::ford_stone(look, at % TILE * 2) {
        Some(tone) => STONE[tone as usize],
        None if tiled_noise(11, at, IVec2::new(16, 4)) > 0.7 => 'O',
        None => 'N',
    }
}

fn level(tone: f32, steps: &[(f32, char)], top: char) -> char {
    steps
        .iter()
        .find(|(limit, _)| tone < *limit)
        .map_or(top, |(_, symbol)| *symbol)
}

/// Ставит фигурку в случайное место образца. Через край она переходит на другую сторону.
fn stamp(picture: &mut [char], number: i32, symbol: char, shape: &[(i32, i32)]) {
    let place = |axis| (chance(0, 20, IVec2::new(number, axis)) * SWATCH_SIZE as f32) as i32;
    let corner = IVec2::new(place(0), place(1));
    for (x, y) in shape {
        let at = (corner + IVec2::new(*x, *y)).rem_euclid(IVec2::splat(SWATCH_SIZE));
        picture[(at.y * SWATCH_SIZE + at.x) as usize] = symbol;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_sheet_is_valid() {
        let sheet = sheet();
        assert_eq!((sheet.width, sheet.height), (768, 128));
        assert_eq!(sheet.rgba.len(), 768 * 128 * 4);
    }

    #[test]
    fn order_matches_the_sheet() {
        for (place, swatch) in SWATCHES.into_iter().enumerate() {
            assert_eq!(swatch as usize, place);
        }
    }

    #[test]
    fn blades_grow_in_tufts_with_bare_spots_between_them() {
        let heights: Vec<_> = (0..SWATCH_SIZE)
            .map(|x| blades(IVec2::new(x, 0), 4))
            .collect();
        assert!(heights.iter().all(|height| (0..=4).contains(height)));
        assert!(heights.contains(&0) && heights.contains(&4));
        let seam = IVec2::new(SWATCH_SIZE, 0);
        assert_eq!(blades(seam, 4), heights[0]);
    }

    #[test]
    fn noise_has_no_seam() {
        for y in 0..SWATCH_SIZE {
            let near = |x| tiled_noise(1, IVec2::new(x, y), IVec2::splat(16));
            assert!((near(SWATCH_SIZE - 1) - near(SWATCH_SIZE)).abs() < 0.15);
            assert_eq!(near(-1), near(SWATCH_SIZE - 1));
        }
    }
}
