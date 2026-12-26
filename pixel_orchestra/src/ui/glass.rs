//! Панель «ночное стекло», завиток у названия и отметки групп.

use bevy::math::{IRect, IVec2};

use super::{Canvas, rect};
use crate::art::pixels::dither;

/// Чем звук служит в музыке. У каждой группы своя отметка.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Rhythm,
    Bass,
    Melody,
    Effects,
}

/// Завиток скрипичного ключа в левом верхнем углу, в остальных он отражён.
const CURL: [&str; 9] = [
    "..######.",
    ".#......#",
    "#..###...",
    "#.#...#..",
    "#.#.#.#..",
    "#.#..##..",
    "#..#.....",
    "#...##...",
    ".#.......",
];
/// В панель ниже этого завитки не помещаются.
const CURL_PANEL: i32 = 48;

/// Панель с завитками в углах: сетка и меню.
pub fn panel(canvas: &mut Canvas, area: IRect) {
    slab(canvas, area);
    if area.height() >= CURL_PANEL {
        curls(canvas, area.inflate(-4));
    }
}

/// То же стекло в бронзовой рамке, но без завитков.
pub fn slab(canvas: &mut Canvas, area: IRect) {
    canvas.plate(area, 'k');
    let bronze = area.inflate(-1);
    canvas.plate(bronze, 't');
    let (width, right) = (bronze.width() - 2, bronze.max.x - 1);
    canvas.fill(rect(bronze.min.x + 1, bronze.min.y, width, 1), 'S');
    canvas.fill(rect(bronze.min.x + 1, bronze.max.y - 1, width, 1), 'b');
    let middle = bronze.center().y;
    canvas.fill(rect(right, middle, 1, bronze.max.y - 1 - middle), 'b');
    canvas.fill(area.inflate(-2), 'k');

    let glass = area.inflate(-3);
    canvas.fill(glass, 'z');
    let lit = glass.height() as f32 / 3.0;
    for y in glass.min.y..glass.max.y {
        let part = (y - glass.min.y) as f32 / lit;
        for x in glass.min.x..glass.max.x {
            let at = IVec2::new(x, y);
            if part + (dither(at) - 0.5) * 0.6 < 1.0 {
                canvas.blend(at, 'K', 0.45);
            }
        }
    }
}

fn curls(canvas: &mut Canvas, area: IRect) {
    for (y, row) in CURL.iter().enumerate() {
        for x in row.match_indices('#').map(|(x, _)| x as i32) {
            let y = y as i32;
            for column in [area.min.x + x, area.max.x - 1 - x] {
                for line in [area.min.y + y, area.max.y - 1 - y] {
                    canvas.dot(IVec2::new(column, line), 'b');
                }
            }
        }
    }
}

/// Лента с острыми концами: заголовок на верхней рамке панели. `half` — от середины до конца.
pub fn ribbon(canvas: &mut Canvas, top: IVec2, half: i32, title: &str) {
    const HEIGHT: i32 = 11;
    for y in 0..HEIGHT {
        let reach = half - (y - HEIGHT / 2).abs();
        for x in -reach..=reach {
            let at = top + IVec2::new(x, y);
            let is_rim = x.abs() == reach || y == 0 || y == HEIGHT - 1;
            let is_lit = (x.abs() as f32) < half as f32 - 19.0 + 9.0 * dither(at);
            let color = match (is_rim, is_lit) {
                (true, _) => 't',
                (_, true) => 'v',
                _ => 'z',
            };
            canvas.dot(at, color);
        }
    }
    canvas.text_centered(top.x + 1, top.y + 4, title, 'k');
    canvas.text_centered(top.x, top.y + 3, title, 's');
}

/// Линия с кольцом на конце. Начинается у названия в `from` и идёт в сторону `side`.
pub fn flourish(canvas: &mut Canvas, from: IVec2, side: i32, length: i32) {
    for step in 0..length {
        // У названия линия рвётся на точки.
        if step != 1 {
            let color = if step < 6 { 's' } else { 'y' };
            canvas.dot(from + IVec2::new(side * step, 1), 'k');
            canvas.dot(from + IVec2::new(side * step, 0), color);
        }
    }
    let ring = from + IVec2::X * side * (length + 1);
    for (x, y) in [(-1, 0), (0, -1), (1, 0), (0, 1), (1, -1), (-1, 1)] {
        canvas.dot(ring + IVec2::new(x * side, y), 'Y');
    }
}

/// Отметка группы 7×7: форма важнее цвета.
pub fn mark(canvas: &mut Canvas, corner: IVec2, group: Group) {
    let (rows, ramp) = match group {
        Group::Rhythm => (["#######"; 7], ['s', 'o', 'r']),
        Group::Bass => (
            [
                "..###..", ".#####.", "#######", "#######", "#######", ".#####.", "..###..",
            ],
            ['C', 'c', 'u'],
        ),
        Group::Melody => (
            [
                "...#...", "...#...", "..###..", "..###..", ".#####.", ".#####.", "#######",
            ],
            ['s', 'j', 'g'],
        ),
        Group::Effects => (
            [
                "...#...", "..###..", ".#####.", "#######", ".#####.", "..###..", "...#...",
            ],
            ['s', 'p', 'P'],
        ),
    };
    for (y, row) in rows.iter().enumerate() {
        let color = match y {
            0 => ramp[0],
            1..5 => ramp[1],
            _ => ramp[2],
        };
        canvas.stencil(corner + IVec2::Y * y as i32, &[row], color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_differ_in_shape_not_only_in_color() {
        let groups = [Group::Rhythm, Group::Bass, Group::Melody, Group::Effects];
        let shapes = groups.map(|group| {
            let mut canvas = Canvas::new(rect(0, 0, 7, 7));
            mark(&mut canvas, IVec2::ZERO, group);
            let filled = canvas.rgba.chunks(4).map(|dot| dot[3] > 0);
            filled.collect::<Vec<_>>()
        });
        for (index, shape) in shapes.iter().enumerate() {
            assert!(!shapes[index + 1..].contains(shape));
        }
    }
}
