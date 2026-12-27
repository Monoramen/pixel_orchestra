//! Большие деревья для изометрии: втрое выше героя, под стать зданиям усадьбы.
//! Узловатый ствол с корнями, сучья видны между шапками листвы, снаружи тёмный контур.
//! Кадр стоит на месте обычного: номер тот же, что у [`Plant`].

use bevy::math::{IVec2, Vec2};

use super::{
    foliage::{Crown, Foliage, Shed},
    palette::TRANSPARENT,
    pixels::{PixelSheet, Symbols, build_sheet},
    plants::{Frame, LIGHT, Plant},
};
use crate::world::noise::chance;

/// Сторона кадра в пикселях. Дерево стоит на нижнем крае посередине.
pub const GRAND_SIZE: usize = 112;
/// Деревья идут в начале `Plant`, за ними в листе тень.
pub const GRAND_COLUMNS: usize = Plant::SmallLinden as usize + 2;
const SHADOW: usize = GRAND_COLUMNS - 1;
/// Во сколько раз большое дерево выше обычного: на столько же выше летят его листья.
pub const GRAND_SCALE: f32 = GRAND_SIZE as f32 / super::plants::PLANT_SIZE as f32;

const MIDDLE: f32 = GRAND_SIZE as f32 / 2.0;
const FLOOR: f32 = GRAND_SIZE as f32 - 5.0;

/// Листва и хвоя светлее обычных: в большой кроне и так много тени.
/// Ступеней больше, чем у обычных деревьев, и у каждой породы свой цвет.
pub(super) const OAK: [char; 8] = ['0', 'T', 'б', 'V', 'в', 'W', 'г', 'X'];
const LINDEN: [char; 6] = ['T', 'д', 'ж', 'з', 'и', 'й'];
const BIRCH: [char; 6] = ['б', 'л', 'п', 'ф', 'ц', 'ч'];
const AUTUMN: [char; 7] = ['B', 'Z', 'ю', '%', 'я', '&', 'Э'];
pub const GOLD: [char; 6] = ['[', ']', '{', '}', '}', '|'];
/// Дубовый лист буреет, а не желтеет.
const RUSSET: [char; 6] = ['B', '[', 'b', ']', '{', 'S'];
const SPRUCE: [char; 7] = ['z', 'ш', 'щ', 'ъ', 'ы', 'ь', 'э'];
const NEEDLES: [char; 7] = ['ш', '0', 'T', 'б', 'V', 'в', 'W'];

/// Кора от света к тени.
type Bark = [char; 5];
const OAK_BARK: Bark = ['S', 't', 'b', 'B', 'z'];
const GREY_BARK: Bark = ['a', 'i', 'x', 'q', 'z'];
const WHITE_BARK: Bark = ['w', 'a', 'i', 'x', 'K'];
const RED_BARK: Bark = ['&', '%', 'Z', 'B', 'z'];

/// На какую долю времени года позже берёзы желтеют остальные.
pub const LINDEN_LATE: f32 = 0.05;
const MAPLE_LATE: f32 = 0.1;
const OAK_LATE: f32 = 0.2;

/// Чем и когда опадает дерево. У хвойных `None`.
pub fn shed(plant: Plant) -> Option<Shed> {
    use Plant as P;
    let (colors, late): (&[char], f32) = match plant {
        P::BigTree | P::BigTreeThird | P::SmallTree => (&RUSSET, OAK_LATE),
        P::BigTreeSecond | P::SmallTreeSecond => (&GOLD, MAPLE_LATE),
        P::BigAutumnTree | P::SmallAutumnTree => (&AUTUMN, MAPLE_LATE),
        P::Linden | P::LindenSecond | P::SmallLinden => (&GOLD, LINDEN_LATE),
        P::Birch | P::BirchSecond => (&GOLD, 0.0),
        _ => return None,
    };
    Some(Shed { late, colors })
}

/// Стоит ли сейчас дерево из этой колонки голым.
pub fn is_bare(column: usize, foliage: Foliage) -> bool {
    let is_evergreen = (Plant::Pine.index()..=Plant::SmallSpruce.index()).contains(&column);
    !is_evergreen && foliage.leaves(OAK_LATE).fallen > 0.5
}

/// Место дерева в листе или `None`, если это не дерево.
pub fn column(plant: Plant) -> Option<usize> {
    (plant.index() < SHADOW).then_some(plant.index())
}

pub fn shadow_column() -> usize {
    SHADOW
}

/// Крона, за которой может скрыться герой: ширина и высота от земли.
pub fn crown(plant: Plant) -> Vec2 {
    if plant.crown().is_some() {
        Vec2::new(72.0, 104.0)
    } else {
        Vec2::new(52.0, 72.0)
    }
}

/// Высота верхушки высокого дерева над землёй: на ней сидят вороны и сороки.
pub fn top(plant: Plant) -> Option<f32> {
    TOPS.iter()
        .find_map(|(tree, top)| (*tree == plant).then_some(*top))
}

const TOPS: [(Plant, f32); 12] = [
    (Plant::BigTree, 107.0),
    (Plant::BigTreeSecond, 102.0),
    (Plant::BigTreeThird, 96.0),
    (Plant::BigAutumnTree, 98.0),
    (Plant::Birch, 104.0),
    (Plant::BirchSecond, 107.0),
    (Plant::Pine, 107.0),
    (Plant::PineSecond, 108.0),
    (Plant::Spruce, 111.0),
    (Plant::SpruceSecond, 108.0),
    (Plant::Linden, 109.0),
    (Plant::LindenSecond, 103.0),
];

/// Деревья летом.
pub fn sheet() -> PixelSheet {
    sheet_in(Foliage::default())
}

pub fn sheet_in(foliage: Foliage) -> PixelSheet {
    let crown = |summer, autumn, late| Crown {
        summer,
        autumn,
        leaves: foliage.leaves(late),
    };
    let oak = crown(&OAK, &RUSSET, OAK_LATE);
    let maple = crown(&AUTUMN, &AUTUMN, MAPLE_LATE);
    let golden = crown(&OAK, &GOLD, MAPLE_LATE);
    let lime = crown(&LINDEN, &GOLD, LINDEN_LATE);
    let white = crown(&BIRCH, &GOLD, 0.0);
    let frames: [Symbols; GRAND_COLUMNS] = [
        broad(1, 1.0, &oak),
        broad(2, 0.95, &golden),
        broad(3, 0.9, &oak),
        broad(4, 0.95, &maple),
        broad(5, 0.66, &oak),
        broad(6, 0.62, &golden),
        broad(7, 0.66, &maple),
        birch(8, &white),
        birch(9, &white),
        pine(10),
        pine(11),
        spruce(12, 100.0, 31.0, 9),
        spruce(13, 96.0, 28.0, 8),
        spruce(14, 66.0, 20.0, 6),
        linden(15, 1.0, &lime),
        linden(16, 0.94, &lime),
        linden(17, 0.66, &lime),
        shadow(),
    ];
    build_sheet(&frames, GRAND_COLUMNS)
}

fn shadow() -> Symbols {
    let mut frame = Frame::sized(GRAND_SIZE);
    let center = Vec2::new(MIDDLE + 12.0, FLOOR - 3.0);
    frame.ellipse(center, Vec2::new(36.0, 9.0), |_| 'z');
    frame.0
}

/// Место над корнями дерева: вправо и вверх.
fn place(x: f32, up: f32) -> Vec2 {
    Vec2::new(MIDDLE + x, FLOOR - up)
}

impl Frame {
    /// Сук или ствол, который сужается от `from` к `to`. Кора в продольных бороздах.
    fn limb(&mut self, seed: u32, from: Vec2, to: Vec2, wide: (f32, f32), bark: &Bark) {
        let way = (to - from).normalize_or(Vec2::NEG_Y);
        let side = way.perp();
        let side = if side.x < 0.0 || side.x == 0.0 && side.y > 0.0 {
            -side
        } else {
            side
        };
        let steps = (from.distance(to) * 2.0).ceil() as i32;
        for step in 0..=steps {
            let part = step as f32 / steps as f32;
            // Ствол не прямой: его ведёт в стороны.
            let bend = (chance(seed, 81, IVec2::new(step / 14, 0)) - 0.5) * wide.0 * 0.35;
            let middle = from.lerp(to, part) + side * bend;
            let half = wide.0 + (wide.1 - wide.0) * part;
            let count = (half * 4.0).ceil() as i32;
            for index in -count..=count {
                let across = index as f32 / count as f32;
                let at = (middle + side * across * half).floor().as_ivec2();
                let groove = chance(
                    seed,
                    82,
                    IVec2::new((across * half).round() as i32, step / 9),
                );
                let tone = 1.5 + across * 1.7 + if groove < 0.35 { 1.2 } else { 0.0 };
                self.put(at.x, at.y, bark[tone.clamp(0.0, 4.0) as usize]);
            }
        }
    }

    /// Корни расходятся от подошвы ствола.
    fn roots(&mut self, seed: u32, half: f32, bark: &Bark) {
        for (index, (x, down)) in [(-2.4_f32, 0.0), (2.4, 0.0), (-1.1, 3.0), (1.2, 3.0)]
            .into_iter()
            .enumerate()
        {
            let from = place(x.signum() * half * 0.4, half * 1.3);
            let to = place(x * half, -down);
            let wide = (half * 0.55, 0.8);
            self.limb(seed + 20 + index as u32, from, to, wide, bark);
        }
    }

    /// Шапка листвы: верх на свету, низ в тени. Листья смотрят наружу и вниз.
    fn clump(&mut self, seed: u32, center: Vec2, size: Vec2, bright: f32, crown: &Crown) {
        self.depth(seed, center, size * 0.86, crown);
        let count = (size.x * size.y * 0.42) as i32;
        let mut leaves: Vec<_> = (0..count)
            .map(|index| {
                let random = |salt| chance(seed, salt, IVec2::new(index, 0));
                let way = Vec2::from_angle(std::f32::consts::TAU * random(83));
                (way * random(84).sqrt(), random(85), random(114))
            })
            .collect();
        // Освещённые листья лежат поверх.
        leaves.sort_by(|(a, ..), (b, ..)| a.dot(LIGHT).total_cmp(&b.dot(LIGHT)));
        for (part, luck, hold) in leaves {
            let Some((ramp, light)) = crown.leaf(hold) else {
                continue;
            };
            let tone = light + bright + 1.7 * part.dot(LIGHT) + 1.3 * luck - 0.65;
            let way = (part + Vec2::new(0.0, 0.5)).normalize_or(Vec2::Y);
            self.leaf(center + part * size, way, tone, ramp);
        }
    }
}

/// Дуб или клён: толстый ствол, сучья и широкая крона из отдельных шапок.
fn broad(seed: u32, scale: f32, crown: &Crown) -> Symbols {
    let mut frame = Frame::sized(GRAND_SIZE);
    let lean = if seed.is_multiple_of(2) { 3.0 } else { -3.0 } * scale;
    let half = 6.5 * scale;
    let fork = 40.0 * scale;
    frame.limb(
        seed,
        place(0.0, 0.0),
        place(lean, fork),
        (half, half * 0.75),
        &OAK_BARK,
    );
    frame.roots(seed, half, &OAK_BARK);
    // Шапки снизу вверх: верхние ложатся на нижние и затеняют их.
    let clumps = [
        (-31.0, 45.0, 14.0),
        (31.0, 47.0, 14.0),
        (-13.0, 47.0, 13.0),
        (14.0, 44.0, 12.0),
        (-34.0, 62.0, 14.0),
        (34.0, 64.0, 13.0),
        (0.0, 59.0, 15.0),
        (-19.0, 72.0, 16.0),
        (20.0, 74.0, 16.0),
        (-9.0, 88.0, 14.0),
        (10.0, 90.0, 13.0),
        (0.0, 76.0, 14.0),
    ];
    let spot = |index: usize| {
        let (x, up, size) = clumps[index];
        let random = |salt| chance(seed, salt, IVec2::new(index as i32, 1)) * 6.0 - 3.0;
        let at = place((x + random(86)) * scale + lean, (up + random(87)) * scale);
        (at, Vec2::new(size, size * 0.8) * scale)
    };
    for index in [0, 1, 4, 5, 7, 8] {
        let (to, _) = spot(index);
        let from = place(lean, fork * 0.86);
        frame.limb(seed + index as u32, from, to, (half * 0.55, 1.0), &OAK_BARK);
    }
    let mut twigs = Frame::sized(GRAND_SIZE);
    if crown.is_thin() {
        for index in 0..clumps.len() {
            let ((to, size), root) = (spot(index), place(lean, fork * 0.86));
            if ![0, 1, 4, 5, 7, 8].contains(&index) {
                let wide = (half * 0.28, 0.6);
                frame.limb(seed + index as u32, root, to, wide, &OAK_BARK);
            }
            twigs.fan(seed * 40 + index as u32, root, to, size, ['b', 'B']);
        }
    }
    let bare = Frame(frame.0.clone());
    for (index, (x, up, _)) in clumps.iter().enumerate() {
        let (at, size) = spot(index);
        // Крона целиком тоже круглая: слева и сверху светлее.
        let bright = 2.1 + (up - 64.0) / 45.0 - x / 70.0;
        frame.clump(seed * 40 + index as u32, at, size, bright, crown);
    }
    frame.finished(seed, bare, &twigs, crown)
}

/// Лист стриженой липы, остриём вниз: цифра — на сколько ступеней он здесь светлее своей тени.
const LEAF: [&str; 7] = [
    "...2...", ".2.31.1", "2233211", ".23321.", "2232110", ".12110.", "...1...",
];

/// Крона стриженой липы: шар из крупных листьев, они лежат рядами, как черепица.
/// Верх и левый бок на солнце желтеют. Под шаром видна развилка ствола.
pub fn clipped_crown(size: IVec2) -> Symbols {
    const RAMP: [char; 8] = ['T', 'д', 'ж', 'з', 'и', 'й', 'ч', 'y'];
    /// Между кольцами листьев и между листьями в кольце.
    const STEP: Vec2 = Vec2::new(5.4, 4.6);
    let half = size.as_vec2() / 2.0;
    // Листья выступают за шар: край кроны зубчатый.
    let inner = half - Vec2::new(4.0, 4.5);
    let mut rows = vec![vec![TRANSPARENT; size.x as usize]; size.y as usize];
    let mut put = |at: IVec2, symbol: char| {
        if at.cmpge(IVec2::ZERO).all() && at.cmplt(size).all() {
            rows[at.y as usize][at.x as usize] = symbol;
        }
    };
    for step in 0..8 {
        for (way, bark) in [(-1, '7'), (1, '5')] {
            let x = half.x as i32 + way * (1 + step / 2);
            put(IVec2::new(x, size.y - 1 - step), bark);
            put(IVec2::new(x - 1, size.y - 1 - step), '6');
        }
    }
    let inside = |dot: Vec2| ((dot - half) / inner).length();
    for y in 0..size.y {
        for x in 0..size.x {
            if inside(Vec2::new(x as f32, y as f32) + 0.5) < 0.97 {
                put(IVec2::new(x, y), RAMP[1]);
            }
        }
    }
    // Кольцами от края к середине: край получается круглым.
    let rings = (inner.max_element() / STEP.y).round() as i32;
    let mut leaves: Vec<_> = (0..=rings)
        .flat_map(|ring| {
            let far = 1.0 - ring as f32 / rings as f32;
            let count =
                (std::f32::consts::TAU * far * inner.max_element() / STEP.x).max(1.0) as i32;
            (0..count).map(move |index| {
                let random = |salt| chance(63, salt, IVec2::new(index, ring)) - 0.5;
                let turn = (index as f32 + random(83) * 0.5) / count as f32 + ring as f32 * 0.37;
                let part = Vec2::from_angle(turn * std::f32::consts::TAU) * far;
                (part * (1.0 + random(84) * 0.1), random(85))
            })
        })
        .collect();
    // Верхние листья ложатся на нижние.
    leaves.sort_by(|(one, _), (other, _)| other.y.total_cmp(&one.y));
    for (part, luck) in leaves {
        let place = part * inner;
        // Шар: у края листья отвёрнуты от солнца сильнее.
        let front = (1.0 - part.length_squared()).max(0.0).sqrt();
        let light = part.dot(Vec2::new(-0.8, -1.5)) + front * 0.9 + luck * 1.7;
        let tone = (1.5 + light).round().clamp(0.0, 4.0) as usize;
        let corner = (half + place - Vec2::splat(3.0)).round().as_ivec2();
        let dots = LEAF.iter().enumerate().flat_map(|(y, line)| {
            line.chars()
                .enumerate()
                .filter_map(move |(x, dot)| Some((x, y, dot.to_digit(10)?)))
        });
        // Тень листа отделяет его от соседей.
        for (x, y, _) in dots.clone() {
            let at = corner + IVec2::new(x as i32, y as i32);
            put(at + IVec2::Y, RAMP[tone.saturating_sub(2).min(1)]);
            put(at + IVec2::X, RAMP[tone.saturating_sub(2)]);
        }
        for (x, y, dot) in dots {
            let at = corner + IVec2::new(x as i32, y as i32);
            put(at, RAMP[tone + dot as usize]);
        }
    }
    rows
}

/// Голая крона стриженой липы. Второе число — место верхушки ствола, от которой идут ветви.
pub fn clipped_branches() -> (Symbols, IVec2) {
    const BARK: Bark = ['7', '6', '6', '5', 'B'];
    let anchor = Vec2::new(40.0, 56.0);
    let mut frame = Frame::sized(80);
    let mut twigs = Frame::sized(80);
    // Верх ствола летом закрыт листвой, на картинке постройки его нет.
    let foot = anchor + Vec2::Y * 22.0;
    frame.limb(59, foot, anchor, (1.8, 1.9), &BARK);
    let ends = [
        (-17.0, 7.0),
        (17.0, 7.0),
        (-13.0, 17.0),
        (13.0, 18.0),
        (-5.0, 22.0),
        (6.0, 24.0),
        (0.0, 12.0),
    ];
    for (index, (x, up)) in ends.into_iter().enumerate() {
        let to = anchor + Vec2::new(x, -up);
        frame.limb(
            60 + index as u32,
            anchor + Vec2::Y * 3.0,
            to,
            (1.5, 0.6),
            &BARK,
        );
        // Липу стригут каждый год, поэтому тонкие ветки торчат щёткой.
        twigs.fan(61 + index as u32, anchor, to, Vec2::splat(7.5), ['6', '5']);
    }
    let mut frame = frame.outlined('B');
    for (row, twigs) in frame.iter_mut().zip(&twigs.0) {
        for (dot, twig) in row.iter_mut().zip(twigs) {
            if *dot == TRANSPARENT {
                *dot = *twig;
            }
        }
    }
    (frame, anchor.as_ivec2())
}

/// Липа: высокая плотная крона яйцом, в листве бледные соцветия.
fn linden(seed: u32, scale: f32, crown: &Crown) -> Symbols {
    let mut frame = Frame::sized(GRAND_SIZE);
    let half = 4.5 * scale;
    frame.limb(
        seed,
        place(0.0, 0.0),
        place(0.0, 50.0 * scale),
        (half, half * 0.6),
        &GREY_BARK,
    );
    frame.roots(seed, half, &GREY_BARK);
    let clumps = [
        (-19.0, 33.0, 13.0),
        (19.0, 35.0, 13.0),
        (0.0, 36.0, 14.0),
        (-24.0, 48.0, 13.0),
        (24.0, 50.0, 13.0),
        (-9.0, 54.0, 15.0),
        (11.0, 57.0, 14.0),
        (-17.0, 67.0, 13.0),
        (17.0, 69.0, 13.0),
        (0.0, 74.0, 15.0),
        (-6.0, 87.0, 12.0),
        (7.0, 88.0, 11.0),
        (0.0, 95.0, 9.0),
    ];
    let spot = |index: usize| {
        let (x, up, size) = clumps[index];
        let random = |salt| chance(seed, salt, IVec2::new(index as i32, 1)) * 4.0 - 2.0;
        let at = place((x + random(86)) * scale, (up + random(87)) * scale);
        (at, Vec2::new(size, size * 0.8) * scale)
    };
    let mut twigs = Frame::sized(GRAND_SIZE);
    if crown.is_thin() {
        let tall = place(0.0, 97.0 * scale);
        let from = place(0.0, 48.0 * scale);
        frame.limb(seed + 1, from, tall, (half * 0.6, 0.7), &GREY_BARK);
        for (index, (_, up, _)) in clumps.iter().enumerate() {
            let (to, size) = spot(index);
            let root = place(0.0, (up - 15.0) * scale);
            frame.limb(seed + index as u32, root, to, (half * 0.3, 0.6), &GREY_BARK);
            twigs.fan(seed * 40 + index as u32, root, to, size, ['q', 'K']);
        }
    }
    let bare = Frame(frame.0.clone());
    for (index, (x, up, _)) in clumps.into_iter().enumerate() {
        let (at, size) = spot(index);
        let bright = 2.0 + (up - 60.0) / 50.0 - x / 55.0;
        frame.clump(seed * 40 + index as u32, at, size, bright, crown);
        for flower in 0..3 {
            let random = |salt| chance(seed + 9, salt, IVec2::new(index as i32, flower)) - 0.6;
            let at = (at + Vec2::new(random(88), random(89)) * size).as_ivec2();
            if !crown.leaves.blooms(random(115) + 0.6) {
                continue;
            }
            for (x, y, symbol) in [(0, 0, 's'), (1, 0, 'I'), (0, 1, 'F')] {
                frame.put(at.x + x, at.y + y, symbol);
            }
        }
    }
    frame.finished(seed, bare, &twigs, crown)
}

/// Берёза: тонкий белый ствол, ветви плетьми свисают вниз.
fn birch(seed: u32, crown: &Crown) -> Symbols {
    let mut frame = Frame::sized(GRAND_SIZE);
    let lean = if seed.is_multiple_of(2) { 4.0 } else { -4.0 };
    let top = place(lean, 84.0);
    frame.limb(seed, place(0.0, 0.0), top, (3.2, 1.2), &WHITE_BARK);
    for up in 0..70 {
        // Чёрные чёрточки, у земли кора старая и вся тёмная.
        let old = chance(seed, 12, IVec2::new(0, up)) * 16.0 > up as f32;
        for x in -3..=3 {
            let at = place(lean * up as f32 / 84.0 + x as f32, up as f32).as_ivec2();
            let dash = chance(seed, 13, IVec2::new(x / 3, up)) < 0.16;
            let inside = frame.0[at.y as usize][at.x as usize] != TRANSPARENT;
            if inside && (old || dash) {
                frame.put(at.x, at.y, 'K');
            }
        }
    }
    let clumps = [
        (-15.0, 62.0, 11.0),
        (16.0, 64.0, 11.0),
        (0.0, 70.0, 13.0),
        (-10.0, 80.0, 12.0),
        (11.0, 82.0, 11.0),
        (0.0, 92.0, 10.0),
    ];
    let mut twigs = Frame::sized(GRAND_SIZE);
    if crown.is_thin() {
        for (index, (x, up, size)) in clumps.into_iter().enumerate() {
            let root = place(lean * (up - 16.0) / 84.0, up - 16.0);
            let (to, size) = (place(x + lean * 0.8, up), Vec2::new(size, size * 0.72));
            frame.limb(seed + index as u32, root, to, (1.1, 0.5), &GREY_BARK);
            twigs.fan(seed * 40 + index as u32, root, to, size, ['5', 'K']);
        }
    }
    let bare = Frame(frame.0.clone());
    // Плети: сзади длинные и тёмные, спереди короче и светлее.
    for index in 0..34 {
        let random = |salt| chance(seed, salt, IVec2::new(index, 2));
        let near = index as f32 / 34.0;
        let x = (random(90) * 2.0 - 1.0) * 25.0;
        let from = 74.0 - x.abs() * 0.5 + near * 8.0;
        let long = 40.0 - near * 16.0 - x.abs() * 0.3 + random(91) * 8.0;
        let drift = x.signum() * 0.12;
        if crown.is_thin() && index % 2 == 0 {
            let to = Vec2::new(x + drift * long, from - long);
            let start = place(lean * 0.8 + x * 0.8, from + 6.0);
            twigs.twig(start, place(lean * 0.8 + to.x, to.y), ['5', 'K']);
        }
        for step in 0..(long / 2.6) as i32 {
            let down = step as f32 * 2.6;
            let sway = if step % 2 == 0 { 0.8 } else { -0.8 };
            let at = place(lean * 0.8 + x + drift * down + sway, from - down);
            let tone = 1.3 + near * 1.5 - x / 45.0 + random(92) - down / long * 0.9;
            let hold = chance(seed, 116, IVec2::new(index, step));
            let Some((ramp, light)) = crown.leaf(hold) else {
                continue;
            };
            frame.leaf(
                at,
                Vec2::new(drift + sway * 0.3, 1.0).normalize(),
                tone + light,
                ramp,
            );
        }
    }
    for (index, (x, up, size)) in clumps.into_iter().enumerate() {
        let at = place(x + lean * 0.8, up);
        let bright = 2.2 + (up - 74.0) / 45.0 - x / 45.0;
        let size = Vec2::new(size, size * 0.72);
        frame.clump(seed * 40 + index as u32, at, size, bright, crown);
    }
    frame.finished(seed, bare, &twigs, crown)
}

/// Сосна: рыжий ствол, хвоя подушками наверху.
fn pine(seed: u32) -> Symbols {
    let mut frame = Frame::sized(GRAND_SIZE);
    let side = if seed.is_multiple_of(2) { 1.0 } else { -1.0 };
    let top = place(6.0 * side, 84.0);
    frame.limb(seed, place(0.0, 0.0), top, (4.0, 1.8), &RED_BARK);
    frame.roots(seed, 4.0, &OAK_BARK);
    let clumps = [
        (-20.0, 56.0, 15.0),
        (21.0, 66.0, 15.0),
        (-14.0, 76.0, 16.0),
        (10.0, 86.0, 17.0),
        (-2.0, 95.0, 13.0),
    ];
    for (index, (x, up, size)) in clumps.into_iter().enumerate() {
        let at = place(x * side, up);
        let from = place(side * (up - 12.0) * 6.0 / 84.0, up - 12.0);
        frame.limb(seed + index as u32, from, at, (1.8, 0.8), &RED_BARK);
        let size = Vec2::new(size, size * 0.48);
        frame.clump(
            seed * 40 + index as u32,
            at,
            size,
            2.5,
            &Crown::evergreen(&NEEDLES),
        );
    }
    frame.outlined('z')
}

/// Ель: ярусы тяжёлых лап, каждая свисает и кончается светлой хвоей.
fn spruce(seed: u32, tall: f32, wide: f32, tiers: i32) -> Symbols {
    let mut frame = Frame::sized(GRAND_SIZE);
    frame.limb(
        seed,
        place(0.0, 0.0),
        place(0.0, tall * 0.8),
        (3.0, 1.0),
        &OAK_BARK,
    );
    frame.roots(seed, 3.0, &OAK_BARK);
    let step = (tall - 12.0) / tiers as f32;
    for tier in 0..tiers {
        let part = tier as f32 / tiers as f32;
        let half = wide * (1.0 - part) + 2.5;
        let low = 9.0 + step * tier as f32;
        let paws = (half / 2.4) as i32 + 3;
        // От середины к краям и обратно: передние лапы ложатся поверх боковых.
        let mut order: Vec<_> = (0..paws)
            .map(|i| i as f32 / (paws - 1) as f32 * 2.0 - 1.0)
            .collect();
        order.sort_by(|a, b| b.abs().total_cmp(&a.abs()));
        for across in order {
            let luck = chance(seed, 93, IVec2::new(tier, (across * 50.0) as i32));
            let from = place(across * half * 0.12, low + step * 1.55);
            let front = 1.0 - across * across;
            let to = place(
                across * half * (0.9 + luck * 0.2),
                low + 2.5 - front * 3.5 + luck * 3.0,
            );
            let way = (to - from).normalize_or(Vec2::Y);
            let count = (from.distance(to) / 2.2).ceil() as i32;
            for needle in 0..=count {
                let along = needle as f32 / count.max(1) as f32;
                let spread = way.perp() * (1.0 - along) * 1.5;
                let droop = Vec2::new(0.0, along * along * 1.5);
                let tone = 0.6 + along * 2.6 - across * 1.1 + luck * 0.8 + part * 0.5;
                for side in [spread, -spread] {
                    frame.leaf(from.lerp(to, along) + side + droop, way, tone, &SPRUCE);
                }
            }
        }
    }
    frame.limb(
        seed,
        place(0.0, tall - 6.0),
        place(0.0, tall),
        (1.0, 0.5),
        &['n', 'n', 'f', 'T', 'z'],
    );
    frame.outlined('z')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grand_trees_stand_on_the_ground_and_keep_off_the_edges() {
        let sheet = sheet();
        assert_eq!(
            (sheet.width, sheet.height),
            (GRAND_COLUMNS * GRAND_SIZE, GRAND_SIZE)
        );
        let filled = |frame: usize, x: usize, y: usize| {
            sheet.rgba[(y * sheet.width + frame * GRAND_SIZE + x) * 4 + 3] > 0
        };
        let last = GRAND_SIZE - 1;
        for frame in 0..GRAND_COLUMNS {
            for at in 0..GRAND_SIZE {
                let edges = [(at, 0), (0, at), (last, at)];
                assert!(
                    !edges.iter().any(|(x, y)| filled(frame, *x, *y)),
                    "{frame}, {at}"
                );
            }
            let foot = (last - 8..=last).any(|y| filled(frame, GRAND_SIZE / 2, y));
            assert!(foot, "кадр {frame} висит в воздухе");
        }
        assert_eq!(column(Plant::SmallLinden), Some(SHADOW - 1));
        assert_eq!(column(Plant::Bush), None);
    }

    /// Птица не должна висеть над деревом или тонуть в кроне.
    #[test]
    fn tops_match_the_drawn_trees() {
        let sheet = sheet();
        for (plant, top) in TOPS {
            let middle = plant.index() * GRAND_SIZE + GRAND_SIZE / 2;
            let is_drawn = |y: usize| {
                (middle - 1..=middle + 1).any(|x| sheet.rgba[(y * sheet.width + x) * 4 + 3] > 0)
            };
            let row = (0..GRAND_SIZE).find(|y| is_drawn(*y)).unwrap();
            assert_eq!(top, (GRAND_SIZE - row) as f32, "{plant:?}");
        }
    }
}
