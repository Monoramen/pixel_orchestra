//! Большие деревья для изометрии: втрое выше героя, под стать зданиям усадьбы.
//! Сами деревья сняты с моделей Blender (`models`), здесь — чем они желтеют и какого они роста.
//! Кодом рисуется только стриженая липа.
//! Кадр стоит на месте обычного: номер тот же, что у [`Plant`].

use bevy::math::{IVec2, Vec2};

use super::{
    foliage::{Foliage, Leaves, Shed},
    models,
    palette::TRANSPARENT,
    pixels::{PixelSheet, Symbols, build_sheet},
    plants::{Frame, Plant},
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

const AUTUMN: [char; 7] = ['B', 'Z', 'ю', '%', 'я', '&', 'Э'];
pub const GOLD: [char; 6] = ['[', ']', '{', '}', '}', '|'];
/// Дубовый лист буреет, а не желтеет.
const RUSSET: [char; 6] = ['B', '[', 'b', ']', '{', 'S'];
/// Кора от света к тени.
type Bark = [char; 5];
/// На какую долю времени года позже берёзы желтеют остальные.
pub const LINDEN_LATE: f32 = 0.05;
const MAPLE_LATE: f32 = 0.1;
const OAK_LATE: f32 = 0.2;

/// Деревья по колонкам листа: цвета осени от тени к свету и насколько позже берёзы они наступают.
/// У хвойных осени нет.
type Autumn = Option<(&'static [char], f32)>;
const TREES: [(Plant, Autumn); SHADOW] = [
    (Plant::BigTree, Some((&RUSSET, OAK_LATE))),
    (Plant::BigTreeSecond, Some((&GOLD, MAPLE_LATE))),
    (Plant::BigTreeThird, Some((&RUSSET, OAK_LATE))),
    (Plant::BigAutumnTree, Some((&AUTUMN, MAPLE_LATE))),
    (Plant::SmallTree, Some((&RUSSET, OAK_LATE))),
    (Plant::SmallTreeSecond, Some((&GOLD, MAPLE_LATE))),
    (Plant::SmallAutumnTree, Some((&AUTUMN, MAPLE_LATE))),
    (Plant::Birch, Some((&GOLD, 0.0))),
    (Plant::BirchSecond, Some((&GOLD, 0.0))),
    (Plant::Pine, None),
    (Plant::PineSecond, None),
    (Plant::Spruce, None),
    (Plant::SpruceSecond, None),
    (Plant::SmallSpruce, None),
    (Plant::Linden, Some((&GOLD, LINDEN_LATE))),
    (Plant::LindenSecond, Some((&GOLD, LINDEN_LATE))),
    (Plant::SmallLinden, Some((&GOLD, LINDEN_LATE))),
];

/// Чем и когда опадает дерево. У хвойных `None`.
pub fn shed(plant: Plant) -> Option<Shed> {
    let (colors, late) = TREES[column(plant)?].1?;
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
    (Plant::BigTree, 110.0),
    (Plant::BigTreeSecond, 106.0),
    (Plant::BigTreeThird, 106.0),
    (Plant::BigAutumnTree, 104.0),
    (Plant::Birch, 110.0),
    (Plant::BirchSecond, 111.0),
    (Plant::Pine, 108.0),
    (Plant::PineSecond, 108.0),
    (Plant::Spruce, 108.0),
    (Plant::SpruceSecond, 108.0),
    (Plant::Linden, 111.0),
    (Plant::LindenSecond, 104.0),
];

/// Деревья летом.
pub fn sheet() -> PixelSheet {
    sheet_in(Foliage::default())
}

pub fn sheet_in(foliage: Foliage) -> PixelSheet {
    let tree = |column: usize| {
        let model = models::tree(column);
        let crown = match TREES[column].1 {
            Some((colors, late)) => model.autumn(colors, foliage.leaves(late)),
            None => model.same(Leaves::default()),
        };
        model.drawn(&crown, true)
    };
    let mut frames: Vec<Symbols> = (0..SHADOW).map(tree).collect();
    frames.push(shadow());
    build_sheet(&frames, GRAND_COLUMNS)
}

fn shadow() -> Symbols {
    let mut frame = Frame::sized(GRAND_SIZE);
    let center = Vec2::new(MIDDLE + 12.0, FLOOR - 3.0);
    frame.ellipse(center, Vec2::new(36.0, 9.0), |_| 'z');
    frame.0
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
