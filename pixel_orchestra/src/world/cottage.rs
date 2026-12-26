//! Дом со ступенями и палисадником. Нижний ряд тайлов занимает ограда.
use bevy::math::IVec2;

use super::{Cell, Ground, Object};
use crate::art::{painted::Paint, pixels::PixelSheet};

pub(super) fn cell(offset: IVec2) -> Cell {
    let mut cell = Cell::empty(Ground::Grass);
    cell.object = match (offset.x, offset.y) {
        (0, 0) => {
            cell.ground = Ground::Gravel;
            None
        }
        (_, 0) => Some(Object::Fence),
        (0, 1) => Some(Object::Cottage),
        (-1..=1, _) => Some(Object::Wall),
        _ => None,
    };
    cell
}

pub(super) fn picture(variant: u32) -> PixelSheet {
    let mut paint = Paint::new(IVec2::new(80, 64));
    let mut rect = |x, y, w, h, color| {
        for row in y..y + h {
            for col in x..x + w {
                paint.put(col, row, color);
            }
        }
    };
    let ink = 0x362737;
    let beam = 0x704036;
    let oak = 0xba7647;
    let light = 0xf3bd73;
    let roof = match variant % 3 {
        0 => [0x71303a, 0xb84d37, 0xe57b41],
        1 => [0x26374b, 0x40607b, 0x6991a0],
        _ => [0x254143, 0x387063, 0x68a17b],
    };
    // Цоколь, штукатурка и фахверк.
    rect(17, 18, 46, 30, ink);
    rect(19, 23, 42, 21, 0xffdc98);
    rect(19, 23, 42, 6, 0xce8e5a);
    for x in [19, 32, 46, 59] {
        rect(x, 25, 2, 19, beam);
    }
    for x in (19..60).step_by(7) {
        rect(x, 45, 6, 2, 0x8c7771);
    }
    for x in [22, 49] {
        rect(x, 31, 9, 10, ink);
        rect(x + 1, 32, 7, 8, 0xffac49);
        rect(x + 1, 32, 7, 3, 0xffed91);
        rect(x + 4, 32, 1, 8, beam);
        rect(x + 1, 35, 7, 1, beam);
        rect(x - 1, 41, 11, 2, oak);
    }
    rect(34, 30, 12, 18, ink);
    for x in [35, 38, 41] {
        rect(x, 32, 3, 15, beam);
        rect(x, 32, 2, 15, oak);
    }
    rect(42, 40, 2, 2, 0xffdb64);
    // Кирпичная труба и ряды черепицы со смещёнными швами.
    rect(49, 1, 8, 17, ink);
    rect(50, 2, 5, 14, 0xac5440);
    rect(48, 1, 10, 3, beam);
    rect(48, 1, 9, 1, light);
    for row in 0..6 {
        let left = 24 - row * 2;
        let y = 4 + row * 4;
        rect(left - 1, y, 82 - left * 2, 6, ink);
        for x in left..80 - left {
            let shade = usize::from((x + row * 3) % 7 != 0);
            rect(x, y + 1, 1, 4, roof[shade]);
            rect(x, y + 1, 1, 1, roof[1 + shade]);
        }
    }
    // Слуховое окно.
    rect(34, 14, 12, 10, ink);
    rect(36, 15, 8, 8, light);
    rect(38, 16, 4, 6, ink);
    for y in 0..7 {
        rect(39 - y, 8 + y, 2 + y * 2, 2, ink);
        rect(39 - y, 8 + y, 2, 1, roof[2]);
    }
    for step in 0..4 {
        let x = 33 - step;
        let y = 48 + step * 3;
        rect(x, y, 80 - 2 * x, 3, 0x514655);
        rect(x + 1, y, 78 - 2 * x, 2, 0x99939a);
        rect(x + 1, y, 76 - 2 * x, 1, 0xdad0b9);
    }
    for start in [0, 48] {
        for y in [53, 59] {
            rect(start, y, 32, 3, beam);
            rect(start, y, 32, 1, oak);
        }
        for x in (start + 1..start + 32).step_by(6) {
            rect(x, 50, 4, 14, ink);
            rect(x, 50, 3, 12, oak);
            rect(x, 51, 1, 10, light);
            rect(x + 1, 49, 2, 2, light);
        }
    }
    paint.into_sheet()
}
