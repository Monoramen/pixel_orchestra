//! То, что видно от музыки: круги по земле, искры от струн и светящиеся ноты. Без ECS.
//!
//! Место каждой частицы считается от номера удара и его возраста, поэтому рисунок повторяем.

use std::f32::consts::TAU;

use bevy::math::{IVec2, Vec2};

use crate::{
    art::{painted, pixels::PixelSheet},
    world::noise,
};

/// Сторона обеих картинок. Музыкант стоит посередине, земля под ним — ряд [`GROUND`].
pub const SIZE: i32 = 112;
const GROUND: f32 = 72.0;
/// Где струны относительно земли под музыкантом.
const STRINGS: Vec2 = Vec2::new(0.0, -13.0);

const WAVE_SECONDS: f32 = 0.9;
const SPARK_SECONDS: f32 = 0.5;
const NOTE_SECONDS: f32 = 1.7;

/// Свет, основной цвет, отсвет вокруг.
const GOLD: [u32; 3] = [0xfff4c0, 0xffd45c, 0xdc8a34];
const TEAL: [u32; 3] = [0xe0fff0, 0x7cf0dc, 0x35988e];

/// Восьмая, две восьмые под ребром, шестнадцатая. `o` — светлая точка.
const NOTES: [&[&str]; 3] = [
    &[
        "..#..", "..##.", "..#.#", "..#..", "###..", "o##..", "##...",
    ],
    &[
        "..#####", "..#...#", "..#...#", "###.###", "o##.o##", "##..##.",
    ],
    &[
        "..##..", "..#.#.", "..##.#", "..#.#.", "###...", "o##...", "##....",
    ],
];

/// Откуда взялась частица.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// Удар по струнам вниз и вверх.
    Down,
    Up,
    /// Нота мелодии из песни.
    Melody,
}

#[derive(Debug, Clone, Copy)]
struct Puff {
    source: Source,
    index: u32,
    age: f32,
}

#[derive(Debug, Default)]
pub struct Aura(Vec<Puff>);

impl Aura {
    pub fn add(&mut self, source: Source, index: u32) {
        self.0.push(Puff {
            source,
            index,
            age: 0.0,
        });
    }

    pub fn advance(&mut self, seconds: f32) {
        for puff in &mut self.0 {
            puff.age += seconds;
        }
        self.0.retain(|puff| puff.age < NOTE_SECONDS);
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Круги на земле: их рисуют под музыкантом.
    pub fn waves(&self) -> PixelSheet {
        let mut sheet = empty();
        for puff in self.0.iter().filter(|puff| puff.source != Source::Melody) {
            let part = puff.age / WAVE_SECONDS;
            if part >= 1.0 {
                continue;
            }
            let is_down = puff.source == Source::Down;
            // Волна быстро уходит от ног и замирает у края света.
            let far = 1.0 - (1.0 - part) * (1.0 - part);
            let reach = if is_down { 46.0 } else { 28.0 };
            let half = Vec2::new(9.0 + (reach - 9.0) * far, 0.0);
            let half = Vec2::new(half.x, half.x * 0.5);
            let ramp = if is_down { GOLD } else { TEAL };
            let color = ramp[if part < 0.3 { 0 } else { 1 }];
            // Прозрачность ступенями: плавная размыла бы линию.
            let alpha = [150, 105, 60][((part * 3.0) as usize).min(2)];
            let steps = (half.x * 7.0) as i32;
            for step in 0..steps {
                let angle = step as f32 / steps as f32 * TAU;
                // Дуга рвётся тем сильнее, чем дальше ушла волна.
                let gap = (angle * 4.0 + puff.index as f32).sin();
                if gap < part * 1.7 - 1.0 {
                    continue;
                }
                let at = Vec2::new(SIZE as f32 / 2.0, GROUND) + Vec2::from_angle(angle) * half;
                put(&mut sheet, at.floor().as_ivec2(), color, alpha);
            }
        }
        sheet
    }

    /// Искры и ноты в воздухе: их рисуют поверх темноты, они светятся сами.
    pub fn sparks(&self) -> PixelSheet {
        let mut sheet = empty();
        let strings = Vec2::new(SIZE as f32 / 2.0, GROUND) + STRINGS;
        for puff in &self.0 {
            let random = |salt: u32| noise::chance(puff.index, 7200 + salt, IVec2::ZERO);
            let ramp = match puff.source {
                Source::Down => GOLD,
                Source::Up => TEAL,
                Source::Melody if puff.index % 2 == 0 => TEAL,
                Source::Melody => GOLD,
            };
            if puff.source != Source::Melody && puff.age < SPARK_SECONDS {
                let part = puff.age / SPARK_SECONDS;
                for index in 0..5 {
                    let angle = TAU * (random(index) * 0.5 + 0.5);
                    let far = (8.0 + 12.0 * random(10 + index)) * (1.0 - (1.0 - part).powi(2));
                    let fall = 7.0 * part * part;
                    let at = strings + Vec2::from_angle(angle) * far + Vec2::Y * fall;
                    twinkle(&mut sheet, at.floor().as_ivec2(), &ramp, part);
                }
            }
            // На слабую долю нота не вылетает: иначе вокруг тесно.
            if puff.source == Source::Up {
                continue;
            }
            let part = puff.age / NOTE_SECONDS;
            let side = if puff.index / 2 % 2 == 0 { 1.0 } else { -1.0 };
            let out = side * (12.0 + 10.0 * random(20) + 7.0 * part);
            let sway = (puff.age * 4.5 + TAU * random(21)).sin() * 2.0;
            let up = 4.0 + 38.0 * (1.0 - (1.0 - part).powf(1.6));
            let at = strings + Vec2::new(out + sway, -up);
            let shape = NOTES[(random(22) * NOTES.len() as f32) as usize];
            draw_note(&mut sheet, at.floor().as_ivec2(), shape, &ramp, part);
        }
        sheet
    }
}

/// Искра: сначала крестик, потом пара точек, потом ничего.
fn twinkle(sheet: &mut PixelSheet, at: IVec2, ramp: &[u32; 3], part: f32) {
    if part < 0.55 {
        for way in [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y] {
            put(sheet, at + way, ramp[1], 200);
        }
        put(sheet, at, ramp[0], 255);
    } else {
        put(sheet, at, ramp[1], 220);
        put(sheet, at + IVec2::Y, ramp[2], 160);
    }
}

fn draw_note(sheet: &mut PixelSheet, middle: IVec2, shape: &[&str], ramp: &[u32; 3], part: f32) {
    let corner = middle - IVec2::new(shape[0].len() as i32, shape.len() as i32) / 2;
    let (body, glow) = match part {
        part if part < 0.65 => (255, 90),
        part if part < 0.85 => (170, 50),
        _ => (85, 0),
    };
    let dots = || {
        shape.iter().enumerate().flat_map(move |(y, row)| {
            let place = move |x: usize| corner + IVec2::new(x as i32, y as i32);
            let filled = row.bytes().enumerate().filter(|(_, dot)| *dot != b'.');
            filled.map(move |(x, dot)| (place(x), dot))
        })
    };
    for (at, _) in dots() {
        for way in [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y] {
            put(sheet, at + way, ramp[2], glow);
        }
    }
    for (at, dot) in dots() {
        let color = if dot == b'o' || part < 0.12 {
            ramp[0]
        } else {
            ramp[1]
        };
        put(sheet, at, color, body);
    }
}

fn empty() -> PixelSheet {
    let side = SIZE as usize;
    PixelSheet {
        width: side,
        height: side,
        rgba: vec![0; side * side * 4],
    }
}

/// Более яркая точка побеждает: отсвет не ложится поверх ноты.
fn put(sheet: &mut PixelSheet, at: IVec2, color: u32, alpha: u8) {
    if at.min_element() < 0 || at.max_element() >= SIZE {
        return;
    }
    let start = ((at.y * SIZE + at.x) * 4) as usize;
    let dot = &mut sheet.rgba[start..start + 4];
    if dot[3] < alpha {
        let [red, green, blue, _] = painted::rgba(color);
        dot.copy_from_slice(&[red, green, blue, alpha]);
    }
}

/// Насколько середина картинки выше земли под музыкантом.
pub fn center_above_ground() -> f32 {
    GROUND - SIZE as f32 / 2.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lit(sheet: &PixelSheet) -> usize {
        sheet.rgba.chunks(4).filter(|dot| dot[3] > 0).count()
    }

    #[test]
    fn strum_sends_a_wave_and_a_note_and_then_everything_fades() {
        let mut aura = Aura::default();
        aura.add(Source::Down, 3);
        aura.advance(0.2);
        assert!(lit(&aura.waves()) > 40 && lit(&aura.sparks()) > 15);
        aura.advance(WAVE_SECONDS);
        assert_eq!(lit(&aura.waves()), 0);
        aura.advance(NOTE_SECONDS);
        assert!(aura.is_empty());
    }

    #[test]
    fn same_strum_always_looks_the_same_and_stays_inside() {
        for index in 0..40 {
            let shot = |age: f32| {
                let mut aura = Aura::default();
                aura.add(Source::Down, index);
                aura.advance(age);
                aura.sparks()
            };
            for age in [0.1, 0.6, 1.2, 1.6] {
                let sheet = shot(age);
                assert_eq!(sheet, shot(age));
                let side = SIZE as usize;
                let edge = |at: usize| {
                    [at, (side - 1) * side + at, at * side, at * side + side - 1]
                        .into_iter()
                        .any(|place| sheet.rgba[place * 4 + 3] > 0)
                };
                assert!(!(0..side).any(edge), "удар {index}, {age} с");
            }
        }
    }
}
