//! Неподвижная часть поляны: небо, горы, море, сцена, обрыв и ветки у края.
//! Каждый слой темнее и контрастнее предыдущего. Солнце стоит за сценой.
//!
//! Всё, на что нажимают, лежит в [`UI_SIZE`], а окно показывает больше, и сколько именно — решает его размер.
//! Поэтому слои рисуются на всю `area`: по бокам растут ещё деревья, внизу обрыв закрывают тёмные заросли.
//!
//! Середина сцены здесь — `x` 160. На экране она правее, на [`STAGE_SHIFT`]: слева лежат кнопки.

use bevy::math::{IRect, IVec2, Vec2};

use super::layout::STAGE_SHIFT;
use crate::{
    art::{
        pixels::{PixelSheet, dither},
        plants::{STAGE_TREE_SIZE, stage_boulder, stage_tree},
    },
    camera::UI_SIZE,
    ui::{Canvas, rect},
    world::noise::{chance, smooth},
};

/// Любое число: от него зависят пятна, листья и камни.
const SEED: u32 = 7;
const SUN: Vec2 = Vec2::new(160.0, 82.0);
const SUN_RADIUS: f32 = 29.0;
/// Где кончается небо и начинается море.
const HORIZON: i32 = 95;
/// Дальний край поляны.
const MEADOW: i32 = 112;
const PATH: Vec2 = Vec2::new(160.0, 130.0);
const PATH_SIZE: Vec2 = Vec2::new(112.0, 16.0);
/// Край обрыва.
const CLIFF: i32 = 148;
/// Середина пня, на котором стоит волшебник.
pub const PODIUM: IVec2 = IVec2::new(160, 131);

const WIDTH: i32 = UI_SIZE.x as i32;
const HEIGHT: i32 = UI_SIZE.y as i32;
/// Выше заросли у нижнего края не растут.
const THICKET: i32 = 30;
/// Ветки и заросли качаются на точку в обе стороны, за краем нужен запас.
const SWAY: i32 = 2;

/// Какую часть сцены видно в окне, которое показывает `screen`.
pub fn seen(screen: IRect) -> IRect {
    IRect::from_corners(screen.min - STAGE_SHIFT, screen.max - STAGE_SHIFT)
}

/// Слои, между которыми рисуется всё подвижное.
pub struct Backdrop {
    pub area: IRect,
    pub sky: Canvas,
    pub land: PixelSheet,
    front: PixelSheet,
}

impl Backdrop {
    pub fn new(area: IRect) -> Self {
        let mut sky = Canvas::new(area);
        draw_sky(&mut sky);
        Self {
            area,
            sky,
            land: layer(area, |canvas| {
                draw_mountains(canvas);
                draw_sea(canvas);
                draw_far_shore(canvas);
                draw_meadow(canvas);
                draw_boulders(canvas);
                draw_trees(canvas);
                draw_podium(canvas);
                draw_cliff(canvas);
            }),
            front: layer(area.inflate(SWAY), |canvas| {
                draw_thicket(canvas, area);
                draw_branches(canvas, area);
            }),
        }
    }

    /// Ветки у края окна. `sway` — на сколько точек их отклонил ветер.
    pub fn draw_front(&self, canvas: &mut Canvas, sway: i32) {
        // Холст может быть уже сдвинут на своё место на экране.
        canvas.paste(canvas.area().min - SWAY + IVec2::X * sway, &self.front);
    }
}

fn layer(area: IRect, draw: impl FnOnce(&mut Canvas)) -> PixelSheet {
    let mut canvas = Canvas::new(area);
    draw(&mut canvas);
    canvas.into_sheet()
}

/// Столбцы картинки слева направо.
fn columns(canvas: &Canvas) -> std::ops::Range<i32> {
    canvas.area().min.x..canvas.area().max.x
}

/// Случайное число от 0 до 1 для точки или номера.
fn random(salt: u32, x: i32, y: i32) -> f32 {
    chance(SEED, salt, IVec2::new(x, y))
}

/// Цвет ступени. Дробная часть решает, как часто виден следующий цвет.
fn step(ramp: &[char], tone: f32, at: IVec2, width: f32) -> char {
    let tone = tone + (dither(at) - 0.5) * width;
    ramp[(tone.max(0.0) as usize).min(ramp.len() - 1)]
}

fn draw_sky(canvas: &mut Canvas) {
    // На каком расстоянии от солнца кончается каждый цвет.
    const RINGS: [(f32, char); 5] = [
        (14.0, 's'),
        (27.0, 'h'),
        (41.0, 'p'),
        (60.0, 'P'),
        (82.0, 'v'),
    ];
    for y in canvas.area().min.y..=HORIZON {
        for x in columns(canvas) {
            let at = IVec2::new(x, y);
            let from_sun = at.as_vec2() + 0.5 - SUN;
            let far = Vec2::new(from_sun.x / 2.6, from_sun.y).length() + (dither(at) - 0.5) * 10.0;
            let ring = RINGS.iter().find(|(reach, _)| far < *reach);
            canvas.dot(at, ring.map_or('z', |(_, color)| *color));
            if y < 46 && random(1, x, y) < 0.0035 {
                canvas.dot(at, if random(2, x, y) < 0.4 { 'w' } else { 'p' });
            }
        }
    }
    canvas.halo(SUN, Vec2::splat(SUN_RADIUS + 10.0), 's', 0.5);
    for y in 0..HORIZON {
        for x in columns(canvas) {
            let at = IVec2::new(x, y);
            let far = (at.as_vec2() + 0.5).distance(SUN);
            if far < SUN_RADIUS {
                let edge = far > SUN_RADIUS - 1.0;
                canvas.dot(at, if edge { 's' } else { 'w' });
            }
        }
    }
}

/// Середина облака, его низ, половина ширины, высота и цвета: край, тело, живот.
const CLOUDS: [(i32, i32, i32, i32, [char; 3]); 6] = [
    (22, 49, 48, 17, ['p', 'P', 'h']),
    (296, 46, 44, 17, ['p', 'P', 'h']),
    (88, 66, 21, 11, ['h', 'p', 's']),
    (236, 63, 23, 14, ['h', 'p', 's']),
    (-78, 24, 40, 13, ['v', 'U', 'P']),
    (392, 16, 36, 12, ['v', 'U', 'P']),
];

/// Облака плывут вправо и возвращаются слева. `shift` — на сколько точек уплыли.
pub fn draw_clouds(canvas: &mut Canvas, shift: i32) {
    for (index, (middle, bottom, half, height, [rim, body, belly])) in
        CLOUDS.into_iter().enumerate()
    {
        let around = canvas.area().width() + 2 * half;
        let left = canvas.area().min.x - half;
        let middle = (middle + shift - left).rem_euclid(around) + left;
        for x in -half..half {
            // Клубы: полукруги разной высоты, к краям ниже.
            let part = x as f32 / half as f32;
            let puff = |salt: u32| {
                let center = random(salt, index as i32, 0) * 1.0 - 0.5;
                let size = 0.35 + 0.25 * random(salt, index as i32, 1);
                let out = (part - center) / size;
                (1.0 - out * out).max(0.0).sqrt() * (1.1 - center.abs())
            };
            let slope = (1.0 - part * part) * 0.35;
            let tall = (3..7).map(puff).fold(slope, f32::max).min(1.0);
            let top = (tall * height as f32).round() as i32;
            for up in 0..top {
                let color = match up {
                    0 => belly,
                    1 if (x + index as i32) % 5 != 0 => belly,
                    up if up == top - 1 => rim,
                    _ => body,
                };
                canvas.dot(IVec2::new(middle + x, bottom - up), color);
            }
        }
    }
}

fn draw_mountains(canvas: &mut Canvas) {
    // Вершина, её высота над горизонтом и половина ширины подошвы.
    let peaks = [(70, 23, 34), (250, 23, 34), (110, 12, 17), (212, 11, 17)];
    for (middle, height, half) in peaks {
        let to_sun = if middle < 160 { 1 } else { -1 };
        for x in -half..=half {
            let slope = 1.0 - (x as f32 / half as f32).abs();
            let rough = smooth(SEED, 10, IVec2::new(middle + x, 0), 4.0) * 5.0 - 2.5;
            let top = (slope * height as f32 + rough * slope).round() as i32;
            // Гребень извилистый, к солнцу обращена одна сторона.
            for up in 0..=top {
                let ridge = (smooth(SEED, 11, IVec2::new(up, middle), 4.0) * 8.0 - 4.0) as i32;
                let lit = (x - ridge) * to_sun > 0;
                let fold = smooth(SEED, 16, IVec2::new(x + up, up * 2 - x), 3.5);
                let crack = fold > 0.6;
                let color = match (lit, crack) {
                    (true, _) if up == top => 'h',
                    (true, false) => 'p',
                    (true, true) | (false, true) => 'P',
                    (false, false) => 'v',
                };
                canvas.dot(IVec2::new(middle + x, HORIZON - 1 - up), color);
            }
        }
    }
}

fn draw_sea(canvas: &mut Canvas) {
    const WATER: [char; 6] = ['s', 'h', 'p', 'P', 'v', 'U'];
    for y in HORIZON..MEADOW + 8 {
        // Мазки к зрителю длиннее, в каждом ряду свои.
        let length = 5 + (y - HORIZON) / 2;
        let offset = (random(12, y, 0) * 40.0) as i32;
        for x in columns(canvas) {
            let stroke = random(13, (x + offset) / length, y);
            let far = (x - 160).abs() as f32 / 24.0;
            let tone = far + stroke * 3.4 - 0.3;
            canvas.dot(
                IVec2::new(x, y),
                WATER[(tone.max(0.0) as usize).min(WATER.len() - 1)],
            );
        }
    }
}

/// Дальний берег и ели на нём: один тон, поэтому они кажутся далёкими.
fn draw_far_shore(canvas: &mut Canvas) {
    for (from, to) in [(canvas.area().min.x, 104), (222, canvas.area().max.x)] {
        for x in from..to {
            let to_tip = (x - from).min(to - 1 - x).min(10);
            let height = 1 + to_tip / 4;
            canvas.fill(rect(x, 107 - height, 1, height + 8), 'U');
        }
    }
    for index in 0..9 {
        for (start, side) in [(54, 1), (266, -1)] {
            let x = start + side * (index * 5 + (random(14, index, start) * 3.0) as i32);
            let height = 8 + (random(15, index, start) * 8.0) as i32 - index / 2;
            for down in 0..height {
                let half = down * 3 / height + down % 2;
                let y = 107 - height + down;
                canvas.fill(rect(x - half, y, 2 * half + 1, 1), 'U');
            }
        }
    }
}

/// Высота травинок над краем: пучками от 0 до 4 точек.
fn blades(salt: u32, x: i32) -> i32 {
    let tuft = smooth(SEED, salt, IVec2::new(x, 0), 5.0);
    (tuft * 3.0 + random(salt, x, 1) * 2.0) as i32
}

/// Насколько точка близко к солнечной дорожке посередине, от 0 до 1.
fn warmth(at: IVec2) -> f32 {
    let from = (at.as_vec2() - Vec2::new(160.0, 116.0)) / Vec2::new(120.0, 34.0);
    (1.0 - from.length()).max(0.0)
}

/// На сколько точек поляна выше у боков, чем посередине.
fn hill(x: i32) -> i32 {
    let far = ((x - 160).abs() as f32 / 160.0).min(1.3);
    (far * far * 9.0) as i32
}

fn draw_meadow(canvas: &mut Canvas) {
    const GRASS: [char; 5] = ['T', '1', '2', '3', '4'];
    const GROUND: [char; 5] = ['5', '6', '7', '8', '9'];
    for x in columns(canvas) {
        // По бокам поляна поднимается к камням.
        let top = MEADOW - hill(x) - blades(20, x);
        let part = (x as f32 - PATH.x) / PATH_SIZE.x;
        let half = (1.0 - part * part).max(0.0).sqrt() * PATH_SIZE.y;
        let bend = smooth(SEED, 21, IVec2::new(x, 0), 24.0) * 5.0 - 2.5;
        let path_top = (PATH.y + bend - half) as i32 + blades(22, x) / 2;
        let path_bottom = (PATH.y + bend + half) as i32 - blades(23, x);
        for y in top..CLIFF + 2 {
            let at = IVec2::new(x, y);
            let light = warmth(at);
            let spot = smooth(SEED, 24, IVec2::new(x, y * 3), 15.0);
            let color = if (path_top..path_bottom).contains(&y) {
                if y < path_top + 1 {
                    '5'
                } else {
                    let spot = smooth(SEED, 25, IVec2::new(x, y * 4), 17.0);
                    step(&GROUND, 0.8 + light * 2.6 + spot * 1.8, at, 0.35)
                }
            } else {
                step(&GRASS, 0.3 + light * 2.2 + spot * 2.0, at, 0.35)
            };
            canvas.dot(at, color);
        }
    }
    // Редкие травинки посветлее и камешки на тропе.
    let IRect { min, max } = canvas.area();
    for index in 0..90 * (max.x - min.x) / WIDTH {
        let at = IVec2::new(
            min.x + (random(26, index, 0) * (max.x - min.x) as f32) as i32,
            MEADOW + 2 + (random(26, index, 1) * 32.0) as i32,
        );
        let out = (at.as_vec2() - PATH) / PATH_SIZE;
        if out.length_squared() > 1.3 {
            canvas.dot(at, '3');
            canvas.dot(at + IVec2::new(1, -1), '3');
        } else if out.length_squared() < 0.7 && index % 3 == 0 {
            canvas.fill(rect(at.x, at.y, 2, 1), '9');
            canvas.fill(rect(at.x, at.y + 1, 2, 1), '6');
        }
    }
}

fn draw_boulders(canvas: &mut Canvas) {
    // Середина, половина ширины и высоты. Стоят кучками, между ними видно море.
    let boulders = [
        (4, 103, 6.0, 4.5),
        (15, 103, 5.0, 4.0),
        (41, 107, 6.5, 5.5),
        (61, 108, 8.5, 6.5),
        (76, 110, 6.0, 5.0),
        (88, 111, 5.5, 4.5),
        (104, 112, 5.0, 4.0),
        (117, 111, 8.0, 5.5),
        (190, 113, 5.0, 4.5),
        (203, 111, 8.5, 6.0),
        (219, 112, 7.0, 5.0),
        (237, 111, 5.0, 4.0),
        (250, 109, 6.0, 4.5),
        (265, 107, 8.0, 6.0),
        (304, 103, 6.5, 5.0),
        (316, 101, 5.0, 4.5),
    ];
    // Дальше кучки продолжаются до края окна, у каждой стороны свои.
    let more = (0..).map(|index| {
        let side = if index % 2 == 0 { -1 } else { 1 };
        let out = 170 + index / 2 * 15 + (random(34, index, 0) * 9.0) as i32;
        let x = 160 + side * out;
        let size = 4.5 + random(34, index, 1) * 3.5;
        (out, (x, MEADOW - hill(x), size, size * 0.8))
    });
    let reach = (160 - canvas.area().min.x).max(canvas.area().max.x - 160) + 10;
    let more = more.take_while(|(out, _)| *out < reach);
    let more: Vec<_> = more.map(|(_, boulder)| boulder).collect();
    for (index, (x, y, width, height)) in boulders.into_iter().chain(more).enumerate() {
        let rock = stage_boulder(index as u32 + 1, Vec2::new(width, height));
        let half = rock.len() as i32 / 2;
        canvas.symbols(IVec2::new(x, y) - half, &rock);
        // Подошву закрывает трава.
        let foot = y + height as i32 - 1;
        for step in -(width as i32) - 1..=width as i32 + 1 {
            let tall = blades(27, x + step).min(3);
            let color = if random(28, x + step, y) < 0.3 {
                '2'
            } else {
                '1'
            };
            canvas.fill(rect(x + step, foot - tall + 1, 1, tall + 2), color);
        }
        cast_shadow(canvas, IVec2::new(x, foot + 3), width as i32);
    }
}

/// Солнце за сценой, поэтому тень ложится к зрителю.
fn cast_shadow(canvas: &mut Canvas, foot: IVec2, half: i32) {
    for down in 0..5 {
        let half = half - down / 2;
        for x in -half..=half {
            canvas.blend(foot + IVec2::new(x, down), 'z', 0.42 - 0.06 * down as f32);
        }
    }
}

fn draw_trees(canvas: &mut Canvas) {
    let size = STAGE_TREE_SIZE as i32;
    // Два дерева обрамляют сцену, остальные видны только в широком окне. Дальние рисуются первыми.
    let trees = [
        (10, true, -236, 120),
        (8, true, -172, 121),
        (9, false, 490, 122),
        (7, false, -104, 126),
        (6, true, 424, 125),
        (5, true, -40, 119),
        (11, false, 358, 120),
        (3, false, 28, 123),
        (4, true, 293, 123),
    ];
    for (seed, autumn, x, y) in trees {
        let foot = IVec2::new(x, y);
        cast_shadow(canvas, foot + IVec2::Y, 16);
        cast_shadow(canvas, foot + IVec2::Y * 4, 12);
        let corner = foot - IVec2::new(size / 2, size - 2);
        canvas.symbols(corner, &stage_tree(seed, autumn));
    }
}

/// Пень-подиум: кольца на спиле и кора сбоку.
fn draw_podium(canvas: &mut Canvas) {
    let middle = PODIUM.as_vec2();
    canvas.halo(middle + Vec2::Y * 5.0, Vec2::new(26.0, 9.0), 'z', 0.42);
    let size = Vec2::new(17.0, 5.0);
    for x in -17_i32..17 {
        let edge = (1.0 - ((x as f32 + 0.5) / size.x).powi(2)).max(0.0).sqrt() * size.y;
        let bottom = PODIUM.y + edge as i32;
        for down in 0..6 {
            let color = match (x.rem_euclid(5), down) {
                (_, 5) | (0, _) => 'B',
                _ if x > 8 => 'B',
                _ => 'b',
            };
            canvas.dot(IVec2::new(PODIUM.x + x, bottom + down), color);
        }
    }
    for y in -5..5 {
        for x in -17..17 {
            let out = (Vec2::new(x as f32, y as f32) + 0.5) / size;
            let far = out.length();
            if far <= 1.0 {
                let color = match far {
                    // Дальний край подсвечен солнцем.
                    far if far > 0.86 && y < 0 => 's',
                    far if far > 0.86 => 'b',
                    far if (0.5..0.62).contains(&far) => 'b',
                    _ => 't',
                };
                canvas.dot(PODIUM + IVec2::new(x, y), color);
            }
        }
    }
}

fn draw_cliff(canvas: &mut Canvas) {
    // Чем ниже ряд камней, тем он темнее.
    const ROWS: [[char; 5]; 3] = [
        ['Q', '5', '6', '7', '8'],
        ['Q', 'z', '5', '6', '7'],
        ['Q', 'Q', 'z', '5', '6'],
    ];
    const STONE: Vec2 = Vec2::new(17.0, 11.0);
    let middle_of = |cell: IVec2| {
        let shift = if cell.y % 2 == 0 { 0.0 } else { 0.5 };
        let jump = Vec2::new(random(30, cell.x, cell.y), random(31, cell.x, cell.y)) - 0.5;
        (cell.as_vec2() + Vec2::new(shift + 0.5, 0.5) + jump * Vec2::new(0.45, 0.3)) * STONE
    };
    for y in CLIFF..canvas.area().max.y {
        for x in columns(canvas) {
            let at = IVec2::new(x, y);
            let point = Vec2::new(x as f32, (y - CLIFF) as f32) + 0.5;
            let home = (point / STONE).floor().as_ivec2();
            let mut near = [(f32::INFINITY, IVec2::ZERO, Vec2::ZERO); 2];
            for index in 0..9 {
                let cell = home + IVec2::new(index % 3, index / 3) - 1;
                let out = (point - middle_of(cell)) / STONE;
                let far = out.length();
                if far < near[0].0 {
                    near = [(far, cell, out), near[0]];
                } else if far < near[1].0 {
                    near[1].0 = far;
                }
            }
            let [(far, cell, out), (second, ..)] = near;
            let ramp = &ROWS[cell.y.clamp(0, 2) as usize];
            let color = if second - far < 0.1 {
                ramp[0]
            } else {
                let light = -out.y * 2.2 - out.x * 0.7;
                let tone = 2.1 + light + random(32, cell.x, cell.y) * 0.8 - 0.4;
                step(ramp, tone.clamp(1.0, 4.4), at, 0.4)
            };
            canvas.dot(at, color);
        }
    }
    // Трава свисает с края неровной бахромой, под ней тень.
    for x in columns(canvas) {
        let hang = CLIFF + 1 + blades(33, x);
        let light = warmth(IVec2::new(x, 140));
        for y in CLIFF - 3..hang {
            let color = match hang - y {
                1 => 'T',
                2..=3 => '1',
                _ if light > 0.25 => '3',
                _ => '2',
            };
            canvas.dot(IVec2::new(x, y), color);
        }
        for down in 0..3 {
            canvas.blend(IVec2::new(x, hang + down), 'z', 0.5);
        }
    }
}

/// Сколько точек зарослям есть где расти. В окне высотой с холст — нисколько: там всё занято кнопками.
fn thicket(area: IRect) -> i32 {
    (area.max.y - HEIGHT).clamp(0, THICKET)
}

/// Тёмная трава у самого зрителя: дальний ряд зелёный, ближний почти чёрный с лиловой кромкой.
fn draw_thicket(canvas: &mut Canvas, area: IRect) {
    let room = thicket(area) as f32;
    if room == 0.0 {
        return;
    }
    for (row, tall, rim, color) in [(0, 0.95, '2', 'T'), (1, 0.6, 'v', 'Q')] {
        for x in columns(canvas) {
            let clump = smooth(SEED, 35 + row, IVec2::new(x, 0), 24.0);
            // Травинки острые: соседние столбцы сильно отличаются по высоте.
            let blade = random(37 + row, x, 0) * random(37 + row, x, 1);
            let tall = room * tall * (0.45 + 0.55 * clump) + blade * 7.0 - 3.0;
            let top = area.max.y - tall as i32;
            canvas.dot(IVec2::new(x, top - 1), rim);
            canvas.fill(rect(x, top, 1, canvas.area().max.y - top), color);
        }
    }
}

/// Тёмные ветки по углам окна. Кромка лиловая: за ними светлое небо.
fn draw_branches(canvas: &mut Canvas, area: IRect) {
    // Начало — от угла окна, рядом с которым растёт ветка. Откуда растёт ветка, куда, сколько точек длиной и как быстро клонится вниз.
    let branches = [
        ((-6, -4), (0.75, 0.66), 58, 0.006),
        ((-8, 22), (0.6, 0.8), 32, 0.004),
        ((-8, -22), (0.8, -0.6), 40, 0.018),
        ((-2, 6), (0.8, -0.6), 40, 0.012),
    ];
    for ((x, y), (right, down), length, droop) in branches {
        for side in [1.0, -1.0] {
            let start = Vec2::new(
                if side > 0.0 {
                    (area.min.x + x) as f32
                } else {
                    (area.max.x - 1 - x) as f32
                },
                (y + if down > 0.0 {
                    area.min.y
                } else {
                    area.max.y - thicket(area) / 2
                }) as f32,
            );
            let way = Vec2::new(right * side, down);
            branch(canvas, start, way.normalize(), length, droop);
        }
    }
}

fn branch(canvas: &mut Canvas, start: Vec2, way: Vec2, length: i32, droop: f32) {
    let place = |along: f32| start + way * along + Vec2::Y * droop * along * along;
    // Сначала кромка всех листьев, поверх неё сами листья.
    for (shift, color) in [(-Vec2::Y, 'v'), (Vec2::ZERO, 'Q')] {
        for step in 0..length {
            let along = step as f32;
            let at = place(along);
            canvas.dot((at + shift).floor().as_ivec2(), color);
            if step % 6 != 0 || step < 4 {
                continue;
            }
            let ahead = (place(along + 1.0) - at).normalize();
            let size = 10.0 * (1.0 - along / length as f32).sqrt() + 3.0;
            for turn in [0.85_f32, -0.85] {
                let leaf = Vec2::from_angle(turn).rotate(ahead);
                for far in 0..size as i32 {
                    let part = far as f32 / size;
                    // Лист широкий посередине и клонится к земле.
                    let wide = ((part * 3.1).sin() * 1.1).max(0.3);
                    let middle = at + leaf * far as f32 + Vec2::Y * part * part * 3.0 + shift;
                    let across = leaf.perp() * wide;
                    canvas.line(
                        (middle - across).floor().as_ivec2(),
                        (middle + across).floor().as_ivec2(),
                        color,
                    );
                }
            }
        }
    }
}

/// Блики на воде: две картинки по очереди.
pub fn draw_glints(canvas: &mut Canvas, frame: i32) {
    for index in 0..22 {
        let y = HORIZON + 2 + (random(40, index, 0) * 13.0) as i32;
        let x = 160 + ((random(41, index, 0) - 0.5) * 2.0 * (30.0 + index as f32)) as i32;
        if index % 2 == frame {
            canvas.fill(rect(x, y, 2 + index % 4, 1), 's');
        }
    }
}
