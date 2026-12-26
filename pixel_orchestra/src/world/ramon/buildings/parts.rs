//! Части построек: материалы и готовые детали, из которых `build.rs` собирает здание.
//! Числа здесь — устройство самой детали, а где она стоит и какого размера, сказано в файлах.

use std::{f32::consts::TAU, rc::Rc};

use bevy::math::{IVec2, IVec3, Vec2};

use super::{
    super::facade::{Facade, brick},
    format::{Color, Drawing, Mark, Skin},
};
use crate::art::palette::TRANSPARENT;
use crate::world::{
    iso::{Face, GABLED, HIPPED, Model, RIDGED, Side, leaves, shaded},
    noise::hash,
};

pub fn at(x: i32, y: i32, z: i32) -> IVec3 {
    IVec3::new(x, y, z)
}

/// Камень светлой отделки.
fn trim(face: Face, _: IVec3) -> char {
    match face {
        Face::Top => 'ё',
        Face::South => 'Ы',
        Face::Corner => 'Ь',
        _ => 'Ъ',
    }
}

/// Тот же материал на скошенном углу башни: темнее, чем на юге, светлее, чем на востоке.
fn half_shaded(color: char) -> char {
    match color {
        'Г' => 'Ж',
        'Д' | 'Ж' => 'Й',
        'Б' => 'И',
        'ё' | 'Ы' => 'Ь',
        '(' => 'Ь',
        other => shaded(other),
    }
}

/// Кирпич на любой грани.
fn bricks(face: Face, dot: IVec3) -> char {
    match face {
        Face::South => brick(dot.x, dot.z),
        // По скошенной грани сумма растёт через одну: чётность держит швы на месте.
        Face::Corner => half_shaded(brick((dot.x + dot.y) & !1, dot.z)),
        Face::Top => 'Ж',
        _ => shaded(brick(dot.y, dot.z)),
    }
}

fn plain(top: char, south: char, east: char) -> impl Fn(Face, IVec3) -> char + 'static {
    move |face, _| match face {
        Face::Top => top,
        Face::South => south,
        _ => east,
    }
}

/// Чем покрыта крыша.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cover {
    Metal,
    Tiles,
}

/// Скат: полосы от конька к карнизу или ряды черепицы. Под двускатной крышей — щипец.
pub fn roofing(cover: Cover, height: i32, face: Face, place: IVec3) -> char {
    let Face::Slope(side, along) = face else {
        return match face {
            Face::Top => '~',
            _ => bricks(face, place),
        };
    };
    let is_lit = matches!(side, Side::South | Side::West);
    let tones = match (cover, is_lit) {
        (Cover::Metal, true) => ['^', '~', '!'],
        (Cover::Metal, _) => ['~', '!', '@'],
        (Cover::Tiles, true) => ['&', 'Ю', 'Я'],
        (Cover::Tiles, _) => ['Ю', 'Я', 'И'],
    };
    if place.z >= height - 1 {
        return tones[0];
    }
    if cover != Cover::Tiles {
        return match along % 12 {
            // Западный скат виден почти с ребра, тонкие фальцы на нём рябят.
            _ if side == Side::West => tones[1],
            0 => tones[2],
            1 => tones[0],
            _ => tones[1],
        };
    }
    let row = place.z / 4;
    match (place.z % 4, (along + row % 2 * 4) % 8) {
        (0, _) | (_, 0) => tones[2],
        (3, _) => tones[0],
        _ => tones[1],
    }
}

/// Плоская железная крыша за парапетом.
fn deck(place: IVec3) -> char {
    if place.x % 24 == 0 { '@' } else { '!' }
}

impl Skin {
    /// Цвет точки тела размером `size`.
    pub fn color(&self, size: IVec3, face: Face, dot: IVec3) -> char {
        let along = if face == Face::South { dot.x } else { dot.y };
        match self {
            Self::Brick => bricks(face, dot),
            Self::Globe => lit_globe(face),
            Self::Trim => trim(face, dot),
            Self::Stones => match face {
                Face::Top => 'ё',
                Face::South if dot.z % 8 == 0 => ')',
                Face::South => '(',
                _ if dot.z % 8 == 0 => 'Ё',
                _ => ')',
            },
            Self::Rubble => {
                let is_seam = (along + dot.z / 5 * 8) % 16 == 0 || dot.z == 4;
                match face {
                    Face::Top => 'l',
                    Face::South if is_seam => 'd',
                    Face::South => 'm',
                    _ if is_seam => 'K',
                    _ => 'x',
                }
            }
            Self::Slabs { step, colors, seam } => match face {
                Face::Top if dot.x % step.0 == 0 || dot.y % step.1 == 0 => seam.0,
                Face::Top => colors.0.0,
                Face::South if dot.x % step.0 == 0 => seam.0,
                Face::South => colors.1.0,
                _ if dot.y % step.1 == 0 => shaded(seam.0),
                _ => colors.2.0,
            },
            Self::Wild => match face {
                Face::Top => 's',
                Face::South => fieldstone(along, dot.z),
                _ => shaded_fieldstone(along, dot.z),
            },
            Self::Cave => cave(size.x.max(size.y), size.z, along, dot.z),
            Self::Balusters => baluster(face, along, dot.z, size.z),
            Self::Leaves => clipped(leaves(face, dot)),
            Self::Lawn => match hash(0, 91, dot.truncate().div_euclid(IVec2::new(2, 2))) % 8 {
                _ if face != Face::Top => '1',
                0..=1 => '2',
                2 => '4',
                _ => '3',
            },
            Self::Gravel => match hash(0, 92, dot.truncate().div_euclid(IVec2::splat(2))) % 12 {
                0..=2 => 'S',
                3 => '8',
                4..=5 => 's',
                _ => '9',
            },
            Self::Water => match hash(0, 93, at(dot.x / 5, dot.y / 2, 0).truncate()) % 9 {
                0 => 'c',
                1..=3 => 'N',
                _ => 'M',
            },
            Self::Falls => match (face, hash(0, 94, IVec2::new(along, dot.z / 6)) % 5) {
                (Face::Top, 0..=1) => 'C',
                (Face::Top, _) => 'c',
                (_, 0..=1) => 'w',
                (_, 2..=3) => 'C',
                _ => 'N',
            },
            Self::Deck => deck(dot),
            Self::Knob => match face {
                Face::Round(out) if out.x > 0.75 => 'Ъ',
                Face::Round(out) if out.x > 0.4 => 'Ь',
                Face::Round(out) if out.x > 0.1 => 'Ы',
                _ => 'ё',
            },
            Self::Plain(top, south, east) => match face {
                Face::Top => top.0,
                Face::South => south.0,
                _ => east.0,
            },
            Self::Masonry(low, high) => match face {
                Face::Round(out) if out.x > 0.4 || (dot.x + dot.y) % 11 == 0 => shaded(low.0),
                Face::Round(_) => low.0,
                _ => high.0,
            },
            Self::Grille { step, color } => {
                let is_bar = dot.z == 0 || dot.z == size.z - 1 || (dot.x + dot.y) % step == 0;
                if is_bar { color.0 } else { TRANSPARENT }
            }
            Self::Picture { south, east } => match (face, east) {
                (Face::South, _) => south.at(dot.x, dot.z),
                (_, Some(east)) => east.at(dot.y, dot.z),
                _ => match south.at(along, dot.z) {
                    TRANSPARENT => TRANSPARENT,
                    color => shaded(color),
                },
            },
            Self::Rim {
                step,
                fill,
                color,
                gap,
            } => match face {
                Face::Top => 'ё',
                _ if (dot.x + dot.y) % step < *fill => rounded(face, color.0),
                _ => rounded(face, gap.0),
            },
            Self::BrickRim => match face {
                Face::Top => 'ё',
                _ => rounded(face, brick(dot.x + dot.y, dot.z)),
            },
            Self::Sheets => rays(dot.truncate().as_vec2() - size.x as f32 / 2.0),
            Self::Slopes(light, dark) => match face {
                Face::Slope(Side::South | Side::West, _) => light.0,
                _ => dark.0,
            },
            Self::Metal => roofing(Cover::Metal, size.z, face, dot),
            Self::RedTiles => roofing(Cover::Tiles, size.z, face, dot),
            Self::FringedMetal {
                edge,
                line,
                foot,
                valley,
            } => {
                // Чужой скат поднимается к северу, и всё, что ниже него, закрыто.
                let inside = dot.y - (size.y - valley);
                if *valley > 0 && dot.z < inside * size.z / valley {
                    return TRANSPARENT;
                }
                let (across, whole, light, dark) = match face {
                    Face::South => (dot.x, size.x, 'Ы', 'И'),
                    Face::East => (dot.y, size.y, 'Ъ', 'Ц'),
                    _ => return roofing(Cover::Metal, size.z, face, dot),
                };
                let half = whole / 2;
                let under = size.z - (across - half).abs() * size.z / half - dot.z;
                match under {
                    _ if under < *edge => light,
                    _ if under < edge + line => dark,
                    _ if dot.z < *foot => light,
                    _ => bricks(face, dot),
                }
            }
        }
    }
}

/// Стриженая зелень желтее деревьев: те же пучки в цветах молодой липы.
fn clipped(color: char) -> char {
    match color {
        'T' => 'д',
        'б' | 'V' => 'ж',
        'в' => 'з',
        'W' | 'г' => 'и',
        'X' => 'й',
        other => other,
    }
}

/// Дикий песчаник: ряды камней разной длины.
pub fn fieldstone(along: i32, up: i32) -> char {
    const ROW: i32 = 5;
    const STONE: i32 = 11;
    // Ряды неровные: каждые несколько точек кладка сбивается вверх или вниз.
    let up = up + (hash(0, 98, IVec2::new(along.div_euclid(13), up.div_euclid(20))) % 3) as i32;
    let row = up.div_euclid(ROW);
    // Шов каждого камня сдвинут по-своему.
    let start = |stone: i32| {
        stone * STONE + (hash(0, 95, IVec2::new(stone, row)) % 7) as i32 + row.rem_euclid(2) * 5
    };
    let mut stone = along.div_euclid(STONE);
    while start(stone) > along {
        stone -= 1;
    }
    if up.rem_euclid(ROW) == 0 || start(stone) == along || start(stone + 1) == along {
        return 'D';
    }
    match hash(0, 96, IVec2::new(stone, row)) % 7 {
        _ if up.rem_euclid(ROW) == ROW - 1 && along == start(stone) + 1 => 's',
        0 => 's',
        1..=2 => 'E',
        _ => 'S',
    }
}

/// Он же на стороне, куда солнце не попадает.
pub fn shaded_fieldstone(along: i32, up: i32) -> char {
    match fieldstone(along, up) {
        'D' => 'A',
        color => shaded(color),
    }
}

/// Свод грота шириной `w` вместе с каменной каймой, внизу кованая решётка.
fn cave(w: i32, h: i32, x: i32, y: i32) -> char {
    const RIM: i32 = 6;
    let half = w as f32 / 2.0;
    let out = Vec2::new(
        x as f32 + 0.5 - half,
        (y as f32 + 0.5 - (h as f32 - half)).max(0.0),
    );
    let far = out.length();
    if far > half {
        return TRANSPARENT;
    }
    let hole = half - RIM as f32;
    if far > hole {
        // Клинья свода, а под ним — обычная кладка.
        let along = match out.y > 0.0 {
            true => (out.to_angle() * half) as i32,
            false => y,
        };
        return match along.rem_euclid(5) {
            0 => 'D',
            _ if far > half - 1.0 => 'E',
            1..=2 => 's',
            _ => 'S',
        };
    }
    let fence = (h / 3).min(13);
    let from = x - w / 2;
    match y {
        _ if y == fence - 3 || y == 1 => '<',
        _ if y < fence && from.rem_euclid(4) == 0 => '<',
        // Свет падает с запада: восточный откос проёма светлее.
        _ if out.x > hole - 3.0 => 'A',
        _ if far > hole - 2.0 => '5',
        _ if out.y > hole * 0.4 => 'k',
        _ => 'z',
    }
}

/// Точёный столбик: пузатый снизу, с тонкой шейкой.
fn baluster(face: Face, along: i32, up: i32, h: i32) -> char {
    const STEP: i32 = 6;
    let half = match up * 8 / h.max(1) {
        0 | 7 => 2,
        1 | 5 | 6 => 1,
        _ => 2,
    };
    let x = along.rem_euclid(STEP) - 2;
    let (is_here, is_dark) = match half {
        2 => ((-2..2).contains(&x), x == 1),
        _ => ((-1..1).contains(&x), x == 0),
    };
    match (is_here, is_dark, face) {
        (false, ..) => TRANSPARENT,
        (_, false, Face::South) => 'Ы',
        (_, true, Face::South) => 'Ь',
        (_, false, _) => 'Ъ',
        _ => 'Ё',
    }
}

/// Рисунок символами на постройке, повёрнутой фасадом на восток.
pub fn turned_picture(
    south: &'static Drawing,
    east: Option<&'static Drawing>,
) -> impl Fn(Face, IVec3) -> char + 'static {
    move |face, dot| match (face, east) {
        (Face::South, Some(east)) => east.at(dot.x, dot.z),
        (Face::South, _) => south.at(dot.x, dot.z),
        _ => match south.at(dot.y, dot.z) {
            TRANSPARENT => TRANSPARENT,
            color => shaded(color),
        },
    }
}

/// Стена с рисунками: сначала кирпич и цоколь, потом всё из файла по порядку.
pub fn facade(width: i32, height: i32, marks: &[Mark]) -> Facade {
    let mut facade = Facade::new(width, height);
    for mark in marks {
        mark.draw(&mut facade, width, height);
    }
    facade
}

impl Mark {
    fn draw(&self, facade: &mut Facade, width: i32, height: i32) {
        match self {
            Self::Bare => {
                for y in 0..height {
                    for x in 0..width {
                        facade.dot(x, y, brick(x, y));
                    }
                }
            }
            Self::Plinth(h) => facade.plinth(*h),
            Self::Band(y) => facade.band(*y),
            Self::Dentils(y) => facade.dentils(*y),
            Self::Rect { x, y, size, color } => x
                .iter()
                .for_each(|x| facade.rect(*x, *y, size.0, size.1, color.0)),
            Self::Window { x, y, size, bar } => {
                x.iter()
                    .for_each(|x| facade.window(*x, *y, size.0, size.1, bar.0));
            }
            Self::Hood { x, y, w } => x.iter().for_each(|x| facade.hood(*x, *y, *w)),
            Self::Hooded { x, y, size } => {
                x.iter().for_each(|x| facade.hooded(*x, *y, size.0, size.1));
            }
            Self::Sash { x, y, size } => {
                x.iter().for_each(|x| facade.sash(*x, *y, size.0, size.1));
            }
            Self::Arched {
                x,
                y,
                size: (w, h),
                frame,
                bar,
            } => x
                .iter()
                .for_each(|x| facade.arched(*x, *y, *w, *h, frame.0, bar.0)),
            Self::Lancet { x, y, size } => {
                x.iter().for_each(|x| facade.lancet(*x, *y, size.0, size.1));
            }
            Self::Slit { x, y, h } => x.iter().for_each(|x| facade.slit(*x, *y, *h)),
            Self::Cellar(x) => x.iter().for_each(|x| facade.cellar(*x)),
            Self::Door { x, y, size } => facade.door(*x, *y, size.0, size.1),
            Self::PanelDoor { x, y, size } => facade.panel_door(*x, *y, size.0, size.1),
            Self::Gates { x, y, size } => {
                x.iter().for_each(|x| facade.gates(*x, *y, size.0, size.1));
            }
            Self::Quoins(west, east) => facade.quoins(*west, *east),
            Self::GreatDoor { x, half, h } => facade.great_door(*x, *half, *h),
            Self::Clock { x, y, r } => facade.clock(*x, *y, *r),
        }
    }
}

/// Стороны печной и водосточной труб.
pub const CHIMNEY: i32 = 14;
pub const PIPE: i32 = 3;

/// Как стоит постройка: фасадом на юг, как описана в файле, или на восток.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turn {
    South,
    East,
}

impl Turn {
    /// Место и размер тела после поворота вокруг юго-западного угла.
    pub fn put(self, place: IVec3, size: IVec3) -> (IVec3, IVec3) {
        match self {
            Self::South => (place, size),
            Self::East => (
                at(-place.y - size.y, place.x, place.z),
                at(size.y, size.x, size.z),
            ),
        }
    }

    /// То же для точки или вещи, у которой `at` — середина.
    pub fn point(self, place: IVec3) -> IVec3 {
        self.put(place, IVec3::ZERO).0
    }

    pub fn sides(self, sides: &'static [Side]) -> &'static [Side] {
        match (self, sides) {
            (Self::East, GABLED) => RIDGED,
            (Self::East, RIDGED) => GABLED,
            _ => sides,
        }
    }
}

impl Model {
    pub(super) fn walls(&mut self, place: IVec3, size: IVec3, south: Facade, east: Facade) {
        self.block(place, size, move |face, dot| match face {
            Face::South => south.at(dot.x, dot.z),
            Face::East => shaded(east.at(dot.y, dot.z)),
            _ => deck(dot),
        });
    }

    pub fn trim(&mut self, place: IVec3, size: IVec3) {
        self.block(place, size, trim);
    }

    /// Карниз, кирпичный парапет и зубцы под белыми шапками вдоль всех четырёх сторон.
    /// Крыша лежит за ними.
    pub fn battlement(&mut self, place: IVec3, w: i32, d: i32) {
        const MERLON: i32 = 8;
        self.trim(place + at(-2, -2, 0), at(w + 4, d + 4, 5));
        self.block(place + at(0, 0, 5), at(w, d, 1), |_, dot| deck(dot));
        let up = place + at(0, 0, 5);
        for (shift, size) in [
            (at(0, 0, 0), at(w, 5, 8)),
            (at(0, d - 5, 0), at(w, 5, 8)),
            (at(0, 0, 0), at(5, d, 8)),
            (at(w - 5, 0, 0), at(5, d, 8)),
        ] {
            self.block(up + shift, size, |face, dot| match face {
                Face::Top => 'Ы',
                _ => bricks(face, dot),
            });
        }
        // Крайние зубцы стоят по углам, остальные делят место поровну.
        let steps = |side: i32| {
            let gaps = ((side - MERLON) / 14).max(1);
            (0..=gaps).map(move |i| (side - MERLON) * i / gaps)
        };
        let mut merlon = |place: IVec3, size: IVec3| {
            self.block(place, size.with_z(5), bricks);
            self.trim(place + at(-1, -1, 5), size.with_z(4) + at(2, 2, 0));
        };
        for x in steps(w) {
            for y in [0, d - 5] {
                merlon(up + at(x, y, 8), at(MERLON, 5, 0));
            }
        }
        for y in steps(d) {
            for x in [0, w - 5] {
                merlon(up + at(x, y, 8), at(5, MERLON, 0));
            }
        }
    }

    fn metal(&mut self, place: IVec3, size: IVec3, sides: &'static [Side]) {
        self.roof(place, size, sides, move |face, dot| {
            roofing(Cover::Metal, size.z, face, dot)
        });
    }

    /// Железный шпиль с двумя шарами, `top` — остриё крыши.
    pub fn finial(&mut self, top: IVec3, h: i32) {
        self.block(top - at(1, 1, 3), at(2, 2, h + 3), plain('!', '@', '<'));
        self.ball(top - at(3, 3, 3), at(6, 6, 6), plain('~', '!', '@'));
        self.ball(top + at(-2, -2, h - 2), at(4, 4, 4), plain('~', '!', '@'));
    }

    pub fn chimney(&mut self, place: IVec3, h: i32) {
        self.block(place, at(CHIMNEY, CHIMNEY, h), bricks);
        self.trim(place + at(-1, -1, h - 12), at(16, 16, 2));
        self.trim(place + at(-2, -2, h), at(18, 18, 4));
        self.block(place + at(3, 3, h + 4), at(8, 8, 1), plain('B', 'B', 'B'));
    }

    /// Водосточная труба с воронкой.
    pub fn pipe(&mut self, place: IVec3, h: i32) {
        self.block(place, at(PIPE, PIPE, h), plain('^', '~', '@'));
        for z in [h * 2 / 5, h * 4 / 5] {
            self.block(place + at(-1, -1, z), at(5, 5, 2), plain('^', '^', '!'));
        }
        self.block(place + at(-2, -2, h), at(7, 7, 5), plain('^', '~', '@'));
    }

    /// Щипец на фасаде: белая кайма и кирпич внутри, за ним железная крыша длиной `d`.
    pub fn gable(&mut self, place: IVec3, w: i32, d: i32, rise: i32, turn: Turn) {
        let sides = turn.sides(GABLED);
        let (corner, size) = turn.put(place + at(-3, 3, 0), at(w + 6, d, rise + 1));
        self.metal(corner, size, sides);
        let (corner, size) = turn.put(place + at(-4, 0, 0), at(w + 8, 6, rise + 4));
        self.roof(corner, size, sides, |face, dot| match face {
            Face::Slope(Side::East, _) => 'Ъ',
            Face::Slope(..) => 'ё',
            _ => trim(face, dot),
        });
        let (corner, size) = turn.put(place + at(2, -1, 0), at(w - 4, 2, rise - 3));
        self.roof(corner, size, sides, |face, dot| match face {
            Face::Slope(..) => 'И',
            _ => bricks(face, dot),
        });
    }

    /// Слуховое окно на скате над фасадом: `skin` — щёки и лицо под маленькой крышей.
    pub fn dormer(&mut self, place: IVec3, w: i32, h: i32, frame: char, turn: Turn) {
        let sides = turn.sides(GABLED);
        let mut south = Facade::new(w, h);
        south.rect(0, 0, w, h, frame);
        south.arched(w / 2, 5, (w - 9) | 1, h - 8, 'B', 'b');
        let (corner, size) = turn.put(place, at(w, 40, h));
        self.block(corner, size, move |face, dot| match (turn, face) {
            (Turn::South, Face::South) => south.at(dot.x, dot.z),
            (Turn::East, Face::East) => shaded(south.at(dot.y, dot.z)),
            (Turn::South, _) if dot.y % 5 == 0 => 'B',
            (Turn::East, _) if dot.x % 5 == 0 => 'B',
            (Turn::South, _) => shaded(frame),
            _ => frame,
        });
        let rise = w / 2 + 2;
        let (corner, size) = turn.put(place + at(-3, -2, h), at(w + 6, 42, rise));
        self.metal(corner, size, sides);
        let (corner, size) = turn.put(place + at(-3, -3, h), at(w + 6, 3, rise));
        self.roof(corner, size, sides, move |face, dot| match face {
            Face::Slope(..) => '^',
            _ if dot.z < 2 => 'B',
            _ => frame,
        });
    }

    /// Фонарь: гранёное стекло в железной раме под шатром. `middle` — середина дна.
    pub fn lantern(&mut self, middle: IVec3, glass: char) {
        let iron = || plain('@', '<', 'z');
        self.ball(middle - at(2, 2, 3), at(4, 4, 4), iron());
        self.block(middle - at(3, 3, 0), at(6, 6, 1), iron());
        // Кверху стекло шире.
        for (side, z, h) in [(6, 1, 3), (8, 4, 6)] {
            self.block(
                middle + at(-side / 2, -side / 2, z),
                at(side, side, h),
                move |face, dot| {
                    let along = if face == Face::South { dot.x } else { dot.y };
                    match (along == 0 || along == side - 1, face) {
                        (true, _) | (_, Face::Top) => '<',
                        (_, Face::South) => glass,
                        _ => shaded(glass),
                    }
                },
            );
        }
        self.block(middle + at(-5, -5, 10), at(10, 10, 1), iron());
        self.roof(
            middle + at(-5, -5, 11),
            at(10, 10, 5),
            HIPPED,
            |face, _| match face {
                Face::Slope(Side::South | Side::West, _) => '@',
                _ => '<',
            },
        );
        self.ball(middle + at(-1, -1, 15), at(3, 3, 3), iron());
    }

    /// Стриженая зелень: брус с неровным верхом и редкими листьями по краям.
    pub fn hedge(&mut self, place: IVec3, size: IVec3) {
        let heights = move |dot: IVec2| {
            let far = size.truncate() - 1 - dot;
            let edge = dot.min(far).min_element();
            let look = hash(0, 97, (dot + place.truncate()).div_euclid(IVec2::splat(2)));
            let tuft = (look % 3) as i32;
            match edge {
                0 if look.is_multiple_of(7) => 0,
                0 => size.z - 2 - tuft,
                1 => size.z - 1 - tuft / 2,
                _ => size.z - tuft / 2,
            }
        };
        self.field(place, size, heights, move |face, dot| {
            // Рисунок листвы идёт по карте, а не по кускам: стыков не видно.
            let dot = dot + place;
            let is_low = dot.z - place.z <= size.z - 4;
            clipped(match face {
                Face::Top if is_low => leaves(Face::South, dot),
                face => leaves(face, dot),
            })
        });
    }

    /// Круглый куст у стены.
    pub fn bush(&mut self, place: IVec3, side: i32) {
        self.ball(place - at(0, 0, side / 4), at(side, side, side), leaves);
    }
}

/// Шестнадцать мест по кругу. Направления заданы дробями: картинка одинакова везде.
fn circle(radius: i32) -> impl Iterator<Item = (i32, i32)> {
    [(100, 0), (92, 38), (71, 71), (38, 92)]
        .into_iter()
        .flat_map(|(x, y)| [(x, y), (-y, x), (-x, -y), (y, -x)])
        .map(move |(x, y)| (x * radius / 100, y * radius / 100))
}

/// Железные листы, которые сходятся к середине круглой крыши: светлые фальцы и тень к востоку.
/// `out` — направление от середины.
fn rays(out: Vec2) -> char {
    const SHEETS: f32 = 12.0;
    let sheet = (out.y.atan2(out.x) / TAU + 1.0) * SHEETS;
    // Фальц одной толщины у края и у середины.
    let seam = (sheet - sheet.round()).abs() * TAU / SHEETS * out.length();
    let light = -out.normalize_or_zero().dot(Vec2::new(0.8, 0.6));
    match (seam < 0.8 && out.length() > 4.0, light) {
        (true, 0.3..) => 'ё',
        (true, -0.5..) => '^',
        (true, _) => '~',
        (_, 0.3..) => '^',
        (_, -0.5..) => '~',
        _ => '!',
    }
}

/// Железный конус со шпилем. `side` — ширина основания.
pub fn cone_roof(model: &mut Model, place: IVec3, side: i32, h: i32, pole: i32) {
    model.cone(place, at(side, side, h), move |_, dot| {
        rays(dot.truncate().as_vec2() + 0.5 - side as f32 / 2.0)
    });
    let top = place + at(side / 2, side / 2, h);
    model.ball(top - at(4, 4, 5), at(8, 8, 7), plain('~', '!', '@'));
    model.block(top - at(1, 1, 0), at(2, 2, pole), plain('!', '@', '<'));
    model.ball(
        top + at(-2, -2, pole - 2),
        at(4, 4, 4),
        plain('~', '!', '@'),
    );
}

/// Восьмигранный ствол башни: углы срезаны на `cut`, рисунки ложатся на прямые грани.
pub fn shaft(model: &mut Model, place: IVec3, size: IVec3, cut: i32, south: Facade, east: Facade) {
    model.octagon(place, size, cut, move |face, dot| match face {
        Face::South => south.at(dot.x - cut, dot.z),
        Face::East => shaded(east.at(dot.y - cut, dot.z)),
        Face::Corner => bricks(face, dot),
        _ => deck(dot),
    });
}

/// Каменное основание восьмигранной башни в два ряда.
pub fn foot(model: &mut Model, side: i32, cut: i32) {
    for (out, z, h) in [(4, 0, 7), (3, 7, 7)] {
        let size = at(side + 2 * out, side + 2 * out, h);
        model.octagon(
            at(-out, -out, z),
            size,
            cut + out / 2,
            move |face, dot| match face {
                Face::Top => 'ё',
                Face::South if dot.z == h - 1 => 'ё',
                Face::South => 'Ы',
                Face::Corner => 'Ь',
                _ => 'Ъ',
            },
        );
    }
}

/// Белый венец башни ворот: зубчики, карниз и крупные каменные зубцы. `place` — верх ствола.
pub fn crown(model: &mut Model, place: IVec3, side: i32, cut: i32) {
    let mut ring = |out: i32, z: i32, high: i32, is_toothed: bool| {
        let wide = side + 2 * out;
        let skin = move |face: Face, dot: IVec3| {
            let along = match face {
                Face::South => dot.x,
                Face::Corner => (dot.x + dot.y) / 2,
                _ => dot.y,
            };
            match face {
                _ if is_toothed && along % 6 >= 4 => 'Ф',
                Face::Top if out == 3 => deck(dot),
                _ => trim(face, dot),
            }
        };
        model.octagon(
            place + at(-out, -out, z),
            at(wide, wide, high),
            cut + out / 2,
            skin,
        );
    };
    ring(2, -5, 5, true);
    ring(4, 0, 5, false);
    ring(3, 5, 4, false);
    // Восемь зубцов: по два на прямую грань, между ними — срезанные углы.
    for (x, y) in circle(side / 2 + 1).filter(|(x, y)| x.abs() != y.abs() && x * y != 0) {
        let middle = place + at(side / 2 + x, side / 2 + y, 5);
        model.trim(middle - at(4, 4, 0), at(9, 9, 13));
    }
}

/// Кирпичные зубцы под белыми шапками по кругу.
pub fn round_merlons(model: &mut Model, middle: IVec3, radius: i32) {
    for (x, y) in circle(radius) {
        let middle = middle + at(x, y, 0);
        model.block(middle - at(4, 4, 0), at(8, 8, 5), bricks);
        model.trim(middle + at(-5, -5, 5), at(10, 10, 4));
    }
}

/// Круглая стена, вокруг которой обёрнут рисунок.
pub fn round_walls(model: &mut Model, place: IVec3, size: IVec3, skin: Facade, shift: i32) {
    model.drum(place, size, move |face, dot| {
        rounded(face, skin.at(dot.x + dot.y - shift, dot.z))
    });
}

/// Стена над сводом, сложенная из узких брусков: снизу видна его толщина.
pub fn arch(model: &mut Model, place: IVec3, size: IVec3, axis: i32, half: i32, vault: i32) {
    let mut south = Facade::new(size.x, size.z);
    south.opening(axis, half, vault);
    let south = Rc::new(south);
    for x in 0..size.x {
        let from = x - axis;
        let low = match from.abs() <= half {
            true => Facade::vault(from, half, vault),
            false => 0,
        };
        let south = south.clone();
        model.block(
            place + at(x, 0, low),
            at(1, size.y, size.z - low),
            move |face, dot| match face {
                Face::South => south.at(x, dot.z + low),
                Face::East if low == 0 && dot.z < 12 => 'Ъ',
                Face::East if dot.y < 5 => 'Ъ',
                Face::East => shaded(brick(dot.y, dot.z)),
                _ => 'Ы',
            },
        );
    }
}

/// Ряды цветов в круге: каждый — кочка листьев с яркой верхушкой.
pub fn flowers(model: &mut Model, place: IVec3, side: i32, colors: &[Color]) {
    let middle = side / 2;
    for y in (0..side).step_by(6) {
        for x in (0..side).step_by(6) {
            let from = IVec2::new(x + 3 - middle, y + 3 - middle);
            if colors.is_empty() || from.length_squared() > middle.pow(2) {
                continue;
            }
            let corner = place + at(x, y, 0);
            let look = hash(0, 72, corner.truncate());
            // К середине клумба выше.
            let up = 3 + (look % 5) as i32 + ((middle + 12).pow(2) - from.length_squared()) / 500;
            let bloom = colors[look as usize / 8 % colors.len()].0;
            model.block(corner, at(6, 6, up), |face, dot| {
                match (face, (dot.x + dot.y + dot.z) % 3) {
                    (Face::East, _) => 'f',
                    (_, 0) => 'g',
                    _ => 'G',
                }
            });
            model.block(
                corner + at(1, 1, up),
                at(4, 4, 2),
                move |face, _| match face {
                    Face::East => shaded(bloom),
                    _ => bloom,
                },
            );
        }
    }
}

/// Тон круглой стены: к правому краю темнее.
fn rounded(face: Face, color: char) -> char {
    match face {
        Face::Round(out) if out.x > 0.85 => shaded(color),
        Face::Round(out) if out.x > 0.4 => half_shaded(color),
        _ => color,
    }
}

/// Круглая крыша из колец, которые кверху уже. `radius` — радиус нижнего.
pub fn rings(model: &mut Model, middle: IVec3, count: i32, radius: i32, tones: [char; 4]) {
    for index in 0..count {
        let radius = radius * (count - index) / count;
        let corner = middle + at(-radius, -radius, index * 2);
        model.drum(corner, at(radius * 2, radius * 2, 2), move |face, dot| {
            // Верх кольца — тоже скат: свет на нём зависит от стороны, а не от грани.
            let from = dot.truncate() - radius;
            let away = (from.x - from.y / 3) as f32 / radius.max(1) as f32;
            let speck = hash(0, 84, from.div_euclid(IVec2::splat(3))) % 100;
            let tone = (away + 1.0) * 1.9 + speck as f32 / 250.0 - 0.2;
            let tone = (tone.max(0.0) as usize).min(tones.len() - 1);
            match face {
                Face::Top => tones[tone],
                _ => tones[(tone + 1).min(tones.len() - 1)],
            }
        });
    }
}

/// Плафон горит: сердцевина белая, к краю стекло теплее.
fn lit_globe(face: Face) -> char {
    match face {
        Face::Round(out) if out.x > 0.6 || out.z < -0.5 => 'Y',
        Face::Round(out) if out.x > 0.3 || out.z < 0.0 => 'y',
        _ => 'w',
    }
}

/// Кирпичный столб оград: каменное основание, стрельчатая ниша и острая железная крыша.
pub fn pier(
    model: &mut Model,
    side: i32,
    h: i32,
    rise: i32,
    base: i32,
    globe: Option<i32>,
    turn: Turn,
) {
    let front = match turn {
        Turn::South => Face::South,
        Turn::East => Face::East,
    };
    model.block(IVec3::ZERO, at(side, side, h), move |face, dot| {
        let along = if face == Face::South { dot.x } else { dot.y };
        let is_edge = along == 2 || along == side - 3;
        match face {
            _ if face == front && is_edge && dot.z < h - 4 => 'Ц',
            _ => bricks(face, dot),
        }
    });
    for (out, z, high) in [(2, 0, base - 2), (1, base - 2, 2)] {
        let size = at(side + 2 * out, side + 2 * out, high);
        model.block(at(-out, -out, z), size, move |face, dot| {
            match (trim(face, dot), face) {
                (_, Face::South) if dot.x == size.x / 2 && out == 2 => ')',
                (_, Face::East) if dot.y == size.y / 2 && out == 2 => 'Ё',
                (color, _) => color,
            }
        });
    }
    // Плечи, на которые опирается крыша.
    model.block(at(-1, -1, h - 4), at(side + 2, side + 2, 4), bricks);
    let sides = turn.sides(GABLED);
    // `turn` поворачивает вокруг угла, поэтому столб возвращается на своё место.
    let put = |place: IVec3, size: IVec3| {
        let (corner, size) = turn.put(place, size);
        let back = if turn == Turn::East { side } else { 0 };
        (corner + at(back, 0, 0), size)
    };
    let (corner, size) = put(at(-2, 1, h), at(side + 4, side + 1, rise + 1));
    model.roof(corner, size, sides, |face, dot| match face {
        Face::Slope(Side::South | Side::West, _) => '@',
        Face::Slope(_, along) if along % 5 == 4 => 'z',
        Face::Slope(..) if dot.z % 5 == 4 => '=',
        Face::Slope(..) => '<',
        _ => bricks(face, dot),
    });
    let wide = side + 2;
    let (corner, size) = put(at(-1, -1, h), at(wide, 3, rise));
    model.roof(corner, size, sides, move |face, dot| {
        if face != front {
            return 'Г';
        }
        let along = if face == Face::South { dot.x } else { dot.y };
        let from = (2 * along + 1 - wide).abs();
        let under = rise - from * rise / wide - dot.z;
        let color = match under {
            ..3 => 'Г',
            3..=4 => 'Ц',
            _ => return bricks(face, dot),
        };
        if face == Face::East {
            shaded(color)
        } else {
            color
        }
    });
    let Some(up) = globe else {
        return;
    };
    let middle = side / 2;
    let iron = || plain('@', '<', 'z');
    let (corner, size) = put(at(middle - 3, -1, up), at(6, 1, 7));
    model.block(corner, size, iron());
    let (corner, size) = put(at(middle - 1, -5, up - 1), at(2, 5, 2));
    model.block(corner, size, iron());
    let (corner, size) = put(at(middle - 4, -9, up), at(8, 8, 8));
    model.ball(corner, size, |face, _| lit_globe(face));
}

/// Как поднимается марш.
#[derive(Debug, Clone, Copy)]
pub struct Rise {
    /// Высота в начале и в конце.
    pub up: (i32, i32),
    pub steps: Option<i32>,
    /// Сколько точек стены видно под верхом и ниже какой высоты её нет совсем.
    pub deep: i32,
    pub foot: Option<i32>,
}

impl Rise {
    /// Высота на доле пути `part`.
    fn level(self, part: f32) -> i32 {
        let (from, to) = (self.up.0 as f32, self.up.1 as f32);
        let part = match self.steps.map(|steps| steps as f32) {
            // Первая ступень уже выше начала, а последняя вровень с концом.
            Some(steps) if to > from => ((part * steps).floor() + 1.0) / steps,
            Some(steps) => (part * steps).floor() / steps,
            None => part,
        };
        (from + (to - from) * part.min(1.0)).round() as i32
    }

    fn low(self) -> i32 {
        let low = self.up.0.min(self.up.1) - self.deep;
        self.foot.map_or(low, |foot| low.max(foot))
    }

    fn high(self) -> i32 {
        self.up.0.max(self.up.1)
    }

    /// Край ли это ступени, когда весь путь длиной `long` точек.
    fn is_nose(self, part: f32, long: f32) -> bool {
        self.steps.is_some_and(|steps| {
            let step = (part * steps as f32).fract();
            let from_edge = if self.up.1 > self.up.0 {
                step
            } else {
                1.0 - step
            };
            from_edge * long / (steps as f32) < 1.5
        })
    }
}

/// Прямой марш на север.
pub fn flight(
    model: &mut Model,
    place: IVec3,
    size: IVec3,
    rise: Rise,
    skin: &'static Skin,
    turn: Turn,
) {
    let low = rise.low();
    let (corner, whole) = turn.put(place + at(0, 0, low), at(size.x, size.y, rise.high() - low));
    let part = move |dot: IVec2| {
        let along = match turn {
            Turn::South => dot.y,
            Turn::East => whole.x - 1 - dot.x,
        };
        (along as f32 + 0.5) / size.y as f32
    };
    let heights = move |dot| rise.level(part(dot)) - low;
    model.field(corner, whole, heights, move |face, dot| {
        let part = part(dot.truncate());
        let under = rise.level(part) - low - dot.z;
        match face {
            _ if under > rise.deep => TRANSPARENT,
            // Наклонная плита сложена из уступов в одну точку: они не грани.
            _ if rise.steps.is_none() && under <= 1 => skin.color(whole, Face::Top, dot),
            Face::Top if rise.is_nose(part, size.y as f32) => 'ё',
            _ => skin.color(whole, face, dot),
        }
    });
}

/// Кусок кольца вокруг `middle`. `turn` — начальный угол и величина поворота в градусах.
/// Материал развёрнут вдоль дуги, поэтому швы идут по кругу.
pub fn arc(
    model: &mut Model,
    middle: IVec3,
    (near, far): (i32, i32),
    turn: (i32, i32),
    rise: Rise,
    inner: Option<i32>,
    skin: &'static Skin,
) {
    let low = rise.low();
    let high = rise.high().max(inner.unwrap_or(i32::MIN));
    let whole = at(2 * far, 2 * far, high - low);
    let (start, sweep) = (turn.0 as f32, turn.1 as f32);
    // Доля пути вдоль дуги, направление и расстояние от середины.
    let find = move |dot: IVec2| {
        let out = dot.as_vec2() + 0.5 - far as f32;
        let part = (out.to_angle().to_degrees() - start).rem_euclid(360.0) / sweep;
        let away = out.length();
        (part, out / away, away)
    };
    let level = move |part: f32, away: f32| {
        let edge = rise.level(part);
        let Some(inner) = inner else {
            return edge;
        };
        let across = (away - near as f32) / (far - near) as f32;
        (inner as f32 + (edge - inner) as f32 * across).round() as i32
    };
    let heights = move |dot| {
        let (part, _, away) = find(dot);
        let is_here = part <= 1.0 && (near as f32..far as f32).contains(&away);
        if is_here { level(part, away) - low } else { 0 }
    };
    let long = sweep.to_radians() * far as f32;
    model.field(
        middle + at(-far, -far, low),
        whole,
        heights,
        move |face, dot| {
            let (part, way, away) = find(dot.truncate());
            let part = part.min(1.0);
            let under = level(part, away) - low - dot.z;
            // Развёртка: вдоль дуги, поперёк неё и вверх.
            let along = (part * long) as i32;
            let across = (away as i32 - near).max(0);
            let size = at(long as i32, far - near, whole.z);
            let is_flat = face == Face::Top || rise.steps.is_none() && under <= 1;
            if under
                > rise
                    .deep
                    .max(rise.deep + level(part, away) - rise.level(part))
            {
                return TRANSPARENT;
            }
            if is_flat {
                return match rise.is_nose(part, sweep.to_radians() * away) {
                    true => 'ё',
                    false => skin.color(size, Face::Top, at(along, across, dot.z)),
                };
            }
            let is_riser =
                rise.steps.is_some() && away - near as f32 > 1.5 && far as f32 - away > 1.5;
            // Стена внешнего края смотрит наружу, внутреннего — к середине.
            let is_outer = away * 2.0 > (near + far) as f32;
            let east = if is_outer { way.x } else { -way.x };
            if is_riser {
                return skin.color(size, Face::South, at(across, across, dot.z));
            }
            let face = match east {
                0.8.. => Face::East,
                0.45.. => Face::Corner,
                _ => Face::South,
            };
            skin.color(size, face, at(along, along, dot.z))
        },
    );
}
