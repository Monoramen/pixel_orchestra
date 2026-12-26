//! Инструмент: силуэт задан шириной вдоль грифа, поэтому его можно повернуть как угодно,
//! и пятна света останутся целыми.

use bevy::math::Vec2;

use super::canvas::{Cloth, Dye, Layer};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Instrument {
    /// Корпус каплей.
    Lute,
    /// Корпус с талией.
    Guitar,
}

/// Форма: по ней рисуется любой щипковый инструмент.
struct Shape {
    /// Половина ширины корпуса через каждую точку, от нижнего края к грифу.
    body: &'static [f32],
    /// Где вдоль корпуса струнодержатель и отверстие.
    bridge: f32,
    hole: f32,
    /// Где кончается гриф и где — головка.
    neck: f32,
    head: f32,
}

const LUTE: Shape = Shape {
    body: &[
        2.0, 3.6, 4.6, 5.2, 5.4, 5.3, 5.0, 4.5, 3.9, 3.2, 2.5, 1.8, 1.2,
    ],
    bridge: 2.6,
    hole: 7.6,
    neck: 19.0,
    head: 23.0,
};
const GUITAR: Shape = Shape {
    body: &[2.6, 4.4, 5.2, 5.4, 5.0, 4.1, 3.4, 3.5, 4.0, 4.2, 3.8, 2.4],
    bridge: 2.6,
    hole: 7.4,
    neck: 19.0,
    head: 23.0,
};
/// Где середина корпуса, от нижнего края.
const MIDDLE: f32 = 4.5;

impl Instrument {
    pub const ALL: [Self; 2] = [Self::Lute, Self::Guitar];

    fn shape(self) -> &'static Shape {
        match self {
            Self::Lute => &LUTE,
            Self::Guitar => &GUITAR,
        }
    }

    /// `place` — середина корпуса, `neck` — куда смотрит гриф, `thin` — во сколько раз корпус
    /// сужен поворотом.
    pub fn draw(self, layer: &mut Layer, place: Vec2, neck: Vec2, thin: f32) {
        let shape = self.shape();
        let neck = neck.normalize_or(Vec2::NEG_Y);
        let aside = neck.perp();
        // Свет сверху слева, с какой бы стороны ни оказался этот край.
        let lit = aside.dot(Vec2::new(-0.5, -0.86)).signum();
        for at in Layer::places() {
            let out = at.as_vec2() + 0.5 - place;
            let along = out.dot(neck) + MIDDLE;
            if (0.0..shape.head).contains(&along)
                && let Some(dye) = shape.dye(along, out.dot(aside) * lit, thin)
            {
                layer.put(at, dye);
            }
        }
    }
}

impl Shape {
    /// `along` — от нижнего края к головке, `across` — от середины к свету.
    fn dye(&self, along: f32, across: f32, thin: f32) -> Option<Dye> {
        let last = self.body.len() - 1;
        if along >= last as f32 + 0.5 {
            // Гриф, за ним головка с колками: она шире.
            let (half, light) = if along < self.neck {
                (1.0, 2)
            } else {
                (1.6, 3)
            };
            let tone = if across > 0.0 { light } else { 1 };
            return (across.abs() <= half).then(|| Dye::new(Cloth::Leather, tone));
        }
        let first = (along as usize).min(last);
        let (a, b) = (self.body[first], self.body[(first + 1).min(last)]);
        let half = (a + (b - a) * along.fract()) * thin;
        if across.abs() > half {
            return None;
        }
        let from_hole = Vec2::new(along - self.hole, across / thin).length();
        if from_hole < 1.6 {
            return Some(Dye::new(Cloth::Leather, 0));
        }
        if (along - self.bridge).abs() < 0.5 && across.abs() < 2.2 * thin {
            return Some(Dye::new(Cloth::Leather, 1));
        }
        let tone = if across < 1.2 - half {
            1
        } else if across > half * 0.35 && across < half - 0.6 && along > 2.0 {
            3
        } else {
            2
        };
        Some(Dye::new(Cloth::Wood, tone))
    }
}
