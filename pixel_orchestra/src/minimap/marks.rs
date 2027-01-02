//! Значки обеих карт: источники, флажок старта, звёздочка и стрелка героя. Без ECS.

use std::f32::consts::FRAC_PI_4;

use bevy::math::{IVec2, Vec2};

use crate::{groovebox::track_color, items::Pin, ui::Canvas};

/// `#` — цвет значка, остальные символы — из палитры.
const AWAKE: [&str; 5] = [".kkk.", "k###k", "k#w#k", "k###k", ".kkk."];
const ASLEEP: [&str; 5] = [".....", "..k..", ".kPk.", "..k..", "....."];
const FLAG: [&str; 7] = [
    ".kkkk..", ".ksook.", ".ksoook", ".ksook.", ".kskk..", ".ksk...", "..k....",
];
const STAR: [&str; 7] = [
    "...k...", "..kyk..", ".kyyyk.", "kyy#yyk", ".kyyyk.", "..kyk..", "...k...",
];
/// Древко стоит на самом месте старта, поэтому рисунок сдвинут вверх и вправо.
pub const FLAG_FOOT: IVec2 = IVec2::new(1, -3);
/// Стрелка героя на север и на северо-восток, остальные получаются поворотом.
const ARROWS: [[&str; 5]; 2] = [
    ["..#..", ".###.", ".###.", "##.##", "....."],
    [".####", "..###", "...##", "....#", "....."],
];

/// Холст и та его часть, на которой видны значки.
pub struct Marks<'a, Seen: Fn(IVec2) -> bool> {
    pub canvas: &'a mut Canvas,
    pub is_seen: Seen,
}

impl<Seen: Fn(IVec2) -> bool> Marks<'_, Seen> {
    pub fn source(&mut self, at: IVec2, pin: Pin) {
        let rows = if pin.is_awake { &AWAKE } else { &ASLEEP };
        self.stamp(at, rows, track_color(pin.track));
    }

    /// `at` — середина рисунка.
    pub fn flag(&mut self, at: IVec2) {
        self.stamp(at, &FLAG, 'o');
    }

    pub fn star(&mut self, at: IVec2) {
        self.stamp(at, &STAR, 'w');
    }

    /// Значок с серединой в `at`. Всё, что вышло за карту, обрезается.
    fn stamp(&mut self, at: IVec2, rows: &[&str], main: char) {
        let half = rows.len() as i32 / 2;
        for (y, row) in rows.iter().enumerate() {
            for (x, symbol) in row.chars().enumerate() {
                let dot = at + IVec2::new(x as i32, y as i32) - half;
                if symbol != '.' && (self.is_seen)(dot) {
                    self.canvas
                        .dot(dot, if symbol == '#' { main } else { symbol });
                }
            }
        }
    }

    /// Стрелка героя. `facing` — куда он смотрит на карте, ось Y вверх.
    pub fn arrow(&mut self, at: IVec2, facing: Vec2) {
        let dots: Vec<_> = arrow_dots(facing).map(|dot| at + dot).collect();
        for dot in &dots {
            for side in [IVec2::X, IVec2::Y, IVec2::NEG_X, IVec2::NEG_Y] {
                self.canvas.dot(dot + side, 'k');
            }
        }
        for dot in dots {
            self.canvas.dot(dot, 'w');
        }
    }
}

/// Сторона света: восьмые доли круга от севера по часовой стрелке.
pub fn eighth(facing: Vec2) -> i32 {
    let part = (facing.x.atan2(facing.y) / FRAC_PI_4).round() as i32;
    part.rem_euclid(8)
}

/// Точки стрелки вокруг середины, ось Y вниз.
fn arrow_dots(facing: Vec2) -> impl Iterator<Item = IVec2> {
    let part = eighth(facing);
    let turn = move |at: IVec2| (0..part / 2).fold(at, |at, _| IVec2::new(-at.y, at.x));
    let rows = ARROWS[(part % 2) as usize];
    rows.into_iter().enumerate().flat_map(move |(y, row)| {
        row.match_indices('#')
            .map(move |(x, _)| turn(IVec2::new(x as i32, y as i32) - 2))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrow_points_where_the_hero_looks() {
        for part in 0..8 {
            let angle = part as f32 * FRAC_PI_4;
            let facing = Vec2::new(angle.sin(), angle.cos());
            // У стрелки больше всего точек впереди середины, а острие дальше всех.
            let screen = facing * Vec2::new(1.0, -1.0);
            let tip = arrow_dots(facing)
                .map(|dot| dot.as_vec2())
                .max_by(|a, b| a.dot(screen).total_cmp(&b.dot(screen)));
            assert!(tip.unwrap().normalize().dot(screen) > 0.99, "{part}");
        }
    }
}
