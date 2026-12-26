//! Медальон: круглая кнопка с золотым ободом. Состояния видны и без цвета.

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::math::{IVec2, Vec2};

use super::Canvas;
use crate::art::pixels::dither;

/// Откуда светит на обод, ось Y вниз.
const LIGHT: Vec2 = Vec2::new(-0.5, -0.86);
/// На сколько кольцо выбранной кнопки дальше обода.
const RING_GAP: f32 = 4.0;

/// Треугольник «играть».
const PLAY: [&str; 15] = [
    "kk...........",
    "kwkk.........",
    "kwwwkk.......",
    "kwwwwwkk.....",
    "kwssssssk....",
    "kwssssssskk..",
    "kwsssssssssk.",
    "kwssssssssssk",
    "kwSSSSSSSSSk.",
    "kwSSSSSSSkk..",
    "kwSSSSSSk....",
    "kSSSSSkk.....",
    "kYYYkk.......",
    "kYkk.........",
    "kk...........",
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Look {
    Rest,
    /// Вокруг разорванное кольцо с искрами. `turn` — его поворот в радианах.
    Selected {
        turn: f32,
    },
    Pressed,
}

#[derive(Debug, Clone, Copy)]
pub struct Medallion {
    /// Угол между четырьмя средними точками: диаметр чётный, как у значков.
    center: IVec2,
    radius: i32,
    /// Свет снизу диска, ореол и кольцо.
    light: char,
    halo: char,
    ring: char,
}

impl Medallion {
    pub fn small(center: IVec2, light: char) -> Self {
        Self {
            center,
            radius: 12,
            light,
            halo: 'y',
            ring: 's',
        }
    }

    /// Главная кнопка: одна на экран и единственная зелёная.
    pub fn main(center: IVec2) -> Self {
        Self {
            center,
            radius: 16,
            light: 'G',
            halo: 'g',
            ring: 'j',
        }
    }

    /// Рисует кнопку без значка. Возвращает место его середины: нажатая кнопка опущена.
    pub fn draw(self, canvas: &mut Canvas, look: Look) -> IVec2 {
        let pressed = look == Look::Pressed;
        let place = self.center + IVec2::Y * i32::from(pressed);
        let (center, radius) = (place.as_vec2(), self.radius as f32);
        let glow = match look {
            Look::Rest => 0.2,
            Look::Selected { .. } => 0.45,
            Look::Pressed => 0.6,
        };
        canvas.halo(center, Vec2::splat(radius * 1.75), self.halo, glow);

        let main = self.radius > 12;
        let gold = if main { 2.0 } else { 1.0 };
        for y in -self.radius..self.radius {
            for x in -self.radius..self.radius {
                let at = place + IVec2::new(x, y);
                let out = Vec2::new(x as f32, y as f32) + 0.5;
                let far = out.length();
                if far > radius {
                    continue;
                }
                let color = if far > radius - 1.0 {
                    'k'
                } else if far > radius - 1.0 - gold {
                    rim(out.normalize().dot(LIGHT))
                } else if far > radius - 2.0 - gold {
                    'k'
                } else {
                    let down = out.y / radius;
                    let start = match (main, pressed) {
                        (_, true) => -0.8,
                        (true, _) => -0.35,
                        (false, _) => 0.5,
                    };
                    let lit = (down - start) / 0.5 + dither(at) - 0.5 > 0.0;
                    if lit { self.light } else { 'z' }
                };
                canvas.dot(at, color);
            }
        }
        if let Look::Selected { turn } = look {
            self.draw_ring(canvas, turn);
        }
        place
    }

    /// Палочка у выбранной кнопки, кивает на каждый удар. `beat` — сколько ударов прошло.
    pub fn point_at(self, canvas: &mut Canvas, beat: f32) {
        let nod = i32::from(beat.fract() < 0.3);
        wand(canvas, self.center + IVec2::new(-self.radius - 7, 2 + nod));
    }

    fn draw_ring(self, canvas: &mut Canvas, turn: f32) {
        let radius = self.radius as f32 + RING_GAP;
        let center = self.center.as_vec2();
        let dots = (radius * 8.0) as i32;
        for index in 0..dots {
            let angle = TAU * index as f32 / dots as f32;
            // Четыре разрыва, в каждом искра.
            let from_gap = (angle + FRAC_PI_2 / 2.0).rem_euclid(FRAC_PI_2) - FRAC_PI_2 / 2.0;
            if from_gap.abs() > 0.24 {
                let out = Vec2::from_angle(angle + turn) * radius;
                canvas.dot((center + out).floor().as_ivec2(), self.ring);
            }
        }
        for index in 0..4 {
            let out = Vec2::from_angle(FRAC_PI_2 * index as f32 + turn) * radius;
            let at = (center + out).floor().as_ivec2();
            for (x, y) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)] {
                canvas.dot(at + IVec2::new(x, y), 'w');
            }
        }
    }
}

fn rim(light: f32) -> char {
    match light {
        light if light > 0.7 => 's',
        light if light > 0.1 => 'y',
        light if light > -0.35 => 'Y',
        _ => 'b',
    }
}

/// Треугольник главной кнопки. `place` — середина диска.
pub fn play_sign(canvas: &mut Canvas, place: IVec2) {
    canvas.sprite(place - IVec2::new(5, 7), &PLAY);
}

/// Дирижёрская палочка показывает на выбранную кнопку. `tip` — её светлый конец.
pub fn wand(canvas: &mut Canvas, tip: IVec2) {
    for step in 1..11 {
        let color = match step {
            1..7 => 'w',
            7..9 => 'S',
            _ => 'b',
        };
        let at = tip + IVec2::new(-step, step);
        canvas.dot(at + IVec2::Y, 'k');
        canvas.dot(at, color);
    }
    spark(canvas, tip);
}

/// Искра на конце палочки.
pub fn spark(canvas: &mut Canvas, at: IVec2) {
    for (x, y) in [(0, -2), (0, 2), (-2, 0), (2, 0)] {
        canvas.dot(at + IVec2::new(x, y), 'Y');
    }
    for (x, y) in [(0, -1), (0, 1), (-1, 0), (1, 0)] {
        canvas.dot(at + IVec2::new(x, y), 'y');
    }
    canvas.dot(at, 'w');
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::rect;

    /// Яркость без цвета, как на чёрно-белой картинке.
    fn gray(look: Look) -> Vec<i32> {
        let mut canvas = Canvas::new(rect(0, 0, 60, 60));
        canvas.fill(rect(0, 0, 60, 60), 'z');
        Medallion::small(IVec2::splat(30), 'R').draw(&mut canvas, look);
        let dots = canvas.rgba.chunks(4);
        dots.map(|dot| dot[..3].iter().map(|part| i32::from(*part)).sum())
            .collect()
    }

    #[test]
    fn states_differ_without_color() {
        let looks = [Look::Rest, Look::Selected { turn: 0.0 }, Look::Pressed].map(gray);
        for (first, second) in [(0, 1), (0, 2), (1, 2)] {
            let pairs = looks[first].iter().zip(&looks[second]);
            let changed = pairs.filter(|(a, b)| (*a - *b).abs() > 90).count();
            assert!(changed > 60, "{first} и {second}: {changed}");
        }
    }
}
