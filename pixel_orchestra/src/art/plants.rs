//! Всё, что поднимается над землёй: деревья, кусты, камни, фонарь, а ещё их тени.
//! Картинки рисуются кодом: крона складывается из розеток листьев со светом сверху слева.
//! Сплошного контура у растений нет, форму держат тень и свет.

use bevy::math::{IVec2, Vec2};

use super::{
    flora, models,
    palette::TRANSPARENT,
    pixels::{PixelSheet, Symbols, build_sheet},
};
use crate::world::noise::chance;

/// Сторона кадра в пикселях. Растение стоит на нижнем крае посередине.
pub const PLANT_SIZE: usize = 48;
const SIZE: i32 = PLANT_SIZE as i32;
/// Середина кадра по горизонтали.
pub(super) const MIDDLE: i32 = SIZE / 2;
/// Последний ряд, на котором стоит растение: под ним остаётся место для контура.
pub(super) const FLOOR: i32 = SIZE - 2;

/// Пять ступеней от тени к свету.
pub(super) type Ramp = [char; 5];

/// Ступень для света от 0 до 5: чем длиннее ряд, тем мельче переходы.
pub(super) fn step(ramp: &[char], tone: f32) -> char {
    let place = tone.max(0.0) * ramp.len() as f32 / 5.0;
    ramp[(place as usize).min(ramp.len() - 1)]
}

pub(super) const GREEN: Ramp = ['z', 'T', 'V', 'W', 'X'];
const AUTUMN: Ramp = ['z', 'B', 'Z', '%', '&'];
pub(super) const BIRCH: Ramp = ['T', 'V', 'W', 'X', '4'];
/// Листва липы светлее дубовой, но не такая жёлтая, как у берёзы.
pub(super) const LINDEN: Ramp = ['T', 'V', 'W', 'W', 'X'];
/// Ель темнее и холоднее травы, иначе она на ней теряется.
const SPRUCE: Ramp = ['z', '0', 'T', 'f', 'n'];
const NEEDLES: Ramp = ['0', 'T', 'T', 'V', 'W'];
const ROCK: Ramp = ['z', 'q', 'x', 'i', 'a'];
/// Свет падает сверху слева, ось Y вниз.
pub(super) const LIGHT: Vec2 = Vec2::new(-0.5, -0.86);

/// Место кадра в листе. Порядок совпадает с порядком в `sheet`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(test, derive(serde::Deserialize))]
pub enum Plant {
    BigTree,
    BigTreeSecond,
    BigTreeThird,
    BigAutumnTree,
    SmallTree,
    SmallTreeSecond,
    SmallAutumnTree,
    Birch,
    BirchSecond,
    /// Сосна на песке: ствол голый, хвоя только наверху.
    Pine,
    PineSecond,
    Spruce,
    SpruceSecond,
    SmallSpruce,
    /// Липа в цвету.
    Linden,
    LindenSecond,
    SmallLinden,
    Bush,
    BushSecond,
    Stone,
    /// Такие же камни, но у подошвы не трава, а песок.
    BeachStone,
    Lantern,
    Fern,
    FernSecond,
    Toadstools,
    BrownMushrooms,
    RoseHip,
    Cattail,
    CattailSecond,
    WaterLily,
    LilyPads,
    MossyStump,
    MossyLog,
    Anthill,
    LichenStone,
    LilyOfTheValley,
    /// Ветреница и хохлатка, весенние цветы рощи.
    Anemones,
    Chanterelles,
    /// Калина.
    GuelderRose,
    /// Колосняк, злак песчаных дюн.
    LymeGrass,
    LymeGrassSecond,
    /// Водоросли, которые выбросило на берег.
    Seaweed,
    SeaweedSecond,
    WideShadow,
    NarrowShadow,
}

/// Растение, которое можно срубить.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wood {
    Bush,
    Small,
    Tall,
}

impl Plant {
    /// Можно ли это срубить. Старые пни, брёвна и муравейники остаются как есть.
    pub fn wood(self) -> Option<Wood> {
        match self {
            Self::Bush | Self::BushSecond | Self::RoseHip | Self::GuelderRose => Some(Wood::Bush),
            Self::SmallTree
            | Self::SmallTreeSecond
            | Self::SmallAutumnTree
            | Self::SmallSpruce
            | Self::SmallLinden => Some(Wood::Small),
            _ => self.crown().map(|_| Wood::Tall),
        }
    }

    pub fn index(self) -> usize {
        self as usize
    }

    /// Крона, за которой может скрыться герой: ширина и высота от земли.
    pub fn crown(self) -> Option<Vec2> {
        match self {
            Self::BigTree | Self::BigTreeSecond | Self::BigTreeThird | Self::BigAutumnTree => {
                Some(Vec2::new(36.0, 43.0))
            }
            Self::Birch | Self::BirchSecond => Some(Vec2::new(28.0, 42.0)),
            Self::Pine | Self::PineSecond => Some(Vec2::new(34.0, 42.0)),
            Self::Spruce | Self::SpruceSecond => Some(Vec2::new(26.0, 43.0)),
            Self::Linden | Self::LindenSecond => Some(Vec2::new(30.0, 43.0)),
            _ => None,
        }
    }
}

/// Высота верхушки высокого дерева над землёй: на ней сидят вороны и сороки.
pub fn top(plant: Plant) -> Option<f32> {
    TOPS.iter()
        .find_map(|(tree, top)| (*tree == plant).then_some(*top))
}

const TOPS: [(Plant, f32); 12] = [
    (Plant::BigTree, 45.0),
    (Plant::BigTreeSecond, 44.0),
    (Plant::BigTreeThird, 46.0),
    (Plant::BigAutumnTree, 46.0),
    (Plant::Birch, 44.0),
    (Plant::BirchSecond, 41.0),
    (Plant::Pine, 46.0),
    (Plant::PineSecond, 46.0),
    (Plant::Spruce, 46.0),
    (Plant::SpruceSecond, 44.0),
    (Plant::Linden, 47.0),
    (Plant::LindenSecond, 44.0),
];

pub const PLANT_COLUMNS: usize = 45;

pub fn sheet() -> PixelSheet {
    let frames: [Symbols; PLANT_COLUMNS] = [
        tree(1, 17.0, 14, &GREEN),
        tree(2, 16.5, 13, &GREEN),
        tree(3, 15.5, 16, &GREEN),
        tree(4, 17.0, 14, &AUTUMN),
        tree(5, 9.0, 6, &GREEN),
        tree(6, 8.5, 7, &GREEN),
        tree(7, 9.0, 6, &AUTUMN),
        birch(10),
        birch(11),
        pine(12),
        pine(13),
        spruce(14, 44, 14.0, 6),
        spruce(15, 42, 13.0, 5),
        spruce(16, 23, 8.5, 4),
        linden(17, 1.0),
        linden(18, 0.95),
        linden(19, 0.56),
        bush(8, true),
        bush(9, false),
        stones(&['1', '2', '3']),
        stones(&['D', 'E']),
        lantern(),
        models::wild(Plant::Fern),
        models::wild(Plant::FernSecond),
        models::wild(Plant::Toadstools),
        models::wild(Plant::BrownMushrooms),
        flora::rose_hip(),
        models::wild(Plant::Cattail),
        models::wild(Plant::CattailSecond),
        models::wild(Plant::WaterLily),
        models::wild(Plant::LilyPads),
        flora::mossy_stump(),
        flora::log(),
        flora::anthill(),
        flora::lichen_stone(),
        models::wild(Plant::LilyOfTheValley),
        models::wild(Plant::Anemones),
        models::wild(Plant::Chanterelles),
        flora::guelder_rose(),
        models::wild(Plant::LymeGrass),
        models::wild(Plant::LymeGrassSecond),
        models::wild(Plant::Seaweed),
        models::wild(Plant::SeaweedSecond),
        shadow(15.0, 5.0),
        shadow(8.0, 3.0),
    ];
    build_sheet(&frames, PLANT_COLUMNS)
}

/// Кадр, на котором можно рисовать и за краями: лишнее обрезается.
pub(super) struct Frame(pub(super) Symbols);

impl Frame {
    pub(super) fn new() -> Self {
        Self::sized(PLANT_SIZE)
    }

    pub(super) fn sized(side: usize) -> Self {
        Self(vec![vec![TRANSPARENT; side]; side])
    }

    fn side(&self) -> i32 {
        self.0.len() as i32
    }

    fn contains(&self, x: i32, y: i32) -> bool {
        (0..self.side()).contains(&x) && (0..self.side()).contains(&y)
    }

    pub(super) fn put(&mut self, x: i32, y: i32, symbol: char) {
        if self.contains(x, y) {
            self.0[y as usize][x as usize] = symbol;
        }
    }

    fn is_empty(&self, x: i32, y: i32) -> bool {
        !self.contains(x, y) || self.0[y as usize][x as usize] == TRANSPARENT
    }

    /// Тёмный контур снаружи фигуры.
    pub(super) fn outlined(mut self, symbol: char) -> Symbols {
        let side = self.side();
        let edge: Vec<_> = (0..side * side)
            .map(|index| (index % side, index / side))
            .filter(|(x, y)| {
                self.is_empty(*x, *y)
                    && [(0, 1), (1, 0), (0, -1), (-1, 0)]
                        .iter()
                        .any(|(dx, dy)| !self.is_empty(x + dx, y + dy))
            })
            .collect();
        for (x, y) in edge {
            self.put(x, y, symbol);
        }
        self.0
    }

    /// Лист 5×3, вытянутый в сторону `way`, и тень под ним. Свет `tone` — от 0 до 5,
    /// сколько бы ступеней ни было в `ramp`.
    pub(super) fn leaf(&mut self, center: Vec2, way: Vec2, tone: f32, ramp: &[char]) {
        let step = |tone: f32| step(ramp, tone);
        for (shift, darker) in [(Vec2::new(0.7, 1.0), 1.6), (Vec2::ZERO, 0.0)] {
            let middle = center + shift;
            let corner = middle.floor().as_ivec2();
            for y in corner.y - 3..=corner.y + 3 {
                for x in corner.x - 3..=corner.x + 3 {
                    let out = Vec2::new(x as f32, y as f32) + 0.5 - middle;
                    let part = Vec2::new(out.dot(way) / 2.6, out.perp_dot(way) / 1.4);
                    if part.length_squared() <= 1.0 {
                        // Половина листа отвёрнута от света.
                        let fold = if out.dot(LIGHT) < -0.4 { 0.6 } else { 0.0 };
                        self.put(x, y, step(tone - darker - fold));
                    }
                }
            }
        }
    }

    /// Кольца листьев: внешние темнее, внутренние ложатся поверх.
    fn rosette(&mut self, seed: u32, center: Vec2, radius: f32, tone: f32, ramp: &Ramp) {
        for (ring, part) in [1.0, 0.62, 0.25].into_iter().enumerate() {
            let reach = radius * part;
            let count = (reach * 1.9).round().max(3.0);
            for index in 0..count as i32 {
                let random = |salt| chance(seed, salt, IVec2::new(ring as i32, index));
                let turn = (index as f32 + 0.7 * random(4)) / count;
                let way = Vec2::from_angle(std::f32::consts::TAU * turn);
                let light = 0.75 * way.dot(LIGHT) * part;
                let tone = tone + 0.45 * ring as f32 + light + 0.7 * random(5) - 0.35;
                self.leaf(center + way * reach, way, tone, ramp);
            }
        }
    }

    /// Крона из 12 розеток: сзади тёмные, спереди и к свету яркие.
    pub(super) fn crown(&mut self, seed: u32, center: Vec2, size: Vec2, bright: f32, ramp: &Ramp) {
        let mut places: Vec<_> = (0..12)
            .map(|index| {
                let random = |salt| chance(seed, salt, IVec2::new(index, 0));
                // Восемь по краю, четыре ближе к середине.
                let (part, count) = if index < 8 { (0.66, 8.0) } else { (0.28, 4.0) };
                let turn = (index as f32 + 0.6 * random(6)) / count;
                let reach = part + 0.12 * random(7);
                (
                    index,
                    Vec2::from_angle(std::f32::consts::TAU * turn) * reach,
                )
            })
            .collect();
        places.sort_by(|(_, a), (_, b)| a.dot(LIGHT).total_cmp(&b.dot(LIGHT)));
        self.ellipse(center, size * 0.8, |_| ramp[0]);
        for (index, place) in places {
            let tone = bright + 1.5 * place.dot(LIGHT);
            let seed = seed * 100 + index as u32;
            self.rosette(seed, center + place * size, size.x * 0.32, tone, ramp);
        }
    }

    /// Закрашенный овал. `symbol` получает место внутри него: от −1 до 1 по каждой оси.
    pub(super) fn ellipse(&mut self, center: Vec2, size: Vec2, symbol: impl Fn(Vec2) -> char) {
        let (from, to) = ((center - size).as_ivec2(), (center + size).as_ivec2());
        for y in from.y..=to.y {
            for x in from.x..=to.x {
                let part = (Vec2::new(x as f32, y as f32) + 0.5 - center) / size;
                if part.length_squared() <= 1.0 {
                    self.put(x, y, symbol(part));
                }
            }
        }
    }

    /// Округлый камень: свет ровными пятнами, шов с теневой стороны и трещина.
    pub(super) fn boulder(&mut self, seed: u32, center: Vec2, size: Vec2) {
        self.ellipse(center, size, |part| {
            let away = -part.dot(LIGHT);
            if part.length_squared() > 0.74 && away > 0.35 {
                return ROCK[0];
            }
            let spot = chance(seed, 8, (part * 2.0).round().as_ivec2());
            let tone = 2.6 - 1.7 * away + 0.7 * spot - 0.35;
            ROCK[tone.clamp(1.0, 4.0) as usize]
        });
        let crack = center + size * Vec2::new(0.1, -0.35);
        for (x, y) in [(0, 0), (1, 1), (1, 2), (2, 3)] {
            if (y as f32) < size.y * 0.7 {
                self.put(crack.x as i32 + x, crack.y as i32 + y, ROCK[1]);
            }
        }
    }
}

fn tree(seed: u32, radius: f32, trunk: i32, leaves: &Ramp) -> Symbols {
    tree_in(Frame::new(), seed, radius, trunk, leaves)
}

/// Сторона кадра большого дерева для меню. Дерево стоит на предпоследнем ряду посередине.
pub const STAGE_TREE_SIZE: usize = 80;

/// Большое дерево для меню: в кадр мира такое не помещается.
pub fn stage_tree(seed: u32, autumn: bool) -> Symbols {
    let leaves = if autumn { &AUTUMN } else { &GREEN };
    tree_in(Frame::sized(STAGE_TREE_SIZE), seed, 28.0, 24, leaves)
}

/// Один валун посередине своего кадра, для меню. `size` — половина ширины и высоты.
pub fn stage_boulder(seed: u32, size: Vec2) -> Symbols {
    let mut frame = Frame::sized(2 * size.max_element().ceil() as usize + 2);
    let middle = Vec2::splat(frame.side() as f32 / 2.0);
    frame.boulder(seed, middle, size);
    frame.0
}

fn tree_in(mut frame: Frame, seed: u32, radius: f32, trunk: i32, leaves: &Ramp) -> Symbols {
    let (middle, floor) = (frame.side() / 2, frame.side() - 2);
    let side = if seed.is_multiple_of(2) { 1 } else { -1 };
    let thick = match radius {
        radius if radius > 20.0 => 4,
        radius if radius > 12.0 => 2,
        _ => 1,
    };
    for up in 0..trunk + 4 {
        // Ствол чуть изогнут, у корней расширяется.
        let bend = side * (up * (trunk - up)).max(0) / 30;
        let root = [3, 1, 1][(up as usize).min(2)] * i32::from(up < 3);
        let (left, right) = (-thick - root, thick + root);
        for x in left..=right {
            // Под кроной темно, правая сторона в тени, кора в продольных бороздах.
            let shade = i32::from(up > trunk - 5) + i32::from(x > 0) + i32::from(x == right);
            let groove = i32::from((x + 8) % 3 == 0 && up % 5 != 0);
            let dark = shade + groove + i32::from(x > left);
            let bark = ['t', 'b', 'B', 'z'][dark.min(3) as usize];
            frame.put(middle + bend + x, floor - up, bark);
        }
    }
    let center = Vec2::new(middle as f32, (floor - trunk) as f32 - radius * 0.72);
    frame.crown(seed, center, Vec2::new(radius, radius * 0.92), 2.3, leaves);
    frame.0
}

/// Тонкий белый ствол с чёрными чёрточками и светлая крона.
fn birch(seed: u32) -> Symbols {
    const TRUNK: i32 = 20;
    let mut frame = Frame::new();
    let side = if seed.is_multiple_of(2) { 1 } else { -1 };
    let bend = |up: i32| side * (up * (TRUNK - up)).max(0) / 50;
    for up in 0..TRUNK + 4 {
        // Внизу кора старая и тёмная.
        let old = chance(seed, 12, IVec2::new(0, up / 2)) * 5.0 > up as f32;
        let root = i32::from(up == 0);
        for x in -1 - root..=1 + root {
            let dash = chance(seed, 13, IVec2::new(i32::from(x > 0), up)) < 0.3;
            let bark = match x {
                _ if old || up == 0 => 'B',
                _ if dash => 'K',
                _ if x > 0 || up > TRUNK - 3 => 'i',
                _ => 'a',
            };
            frame.put(MIDDLE + bend(up) + x, FLOOR - up, bark);
        }
    }
    let center = Vec2::new(MIDDLE as f32, (FLOOR - TRUNK) as f32 - 8.0);
    frame.crown(seed, center, Vec2::new(11.5, 11.5), 2.2, &BIRCH);
    frame.0
}

/// Ствол наклонён ветром, кверху рыжеет. Хвоя лежит плоскими подушками.
fn pine(seed: u32) -> Symbols {
    const TRUNK: i32 = 34;
    let mut frame = Frame::new();
    let side = if seed.is_multiple_of(2) { 1 } else { -1 };
    let bend = |up: i32| side * (up * up / 220 - 2);
    for up in 0..TRUNK {
        let root = [2, 1][(up as usize).min(1)] * i32::from(up < 2);
        for x in -1 - root..=1 + root {
            let groove = i32::from(chance(seed, 14, IVec2::new(x, up / 2)) < 0.3);
            let shade = (x.signum() + 1 + groove).min(2) as usize;
            let bark = if up < 13 {
                ['b', 'B', 'z'][shade]
            } else {
                ['&', '%', 'Z'][shade]
            };
            frame.put(MIDDLE + bend(up) + x, FLOOR - up, bark);
        }
    }
    // Сук: сторона, высота, длина.
    for (way, up, long) in [(-side, 20, 8), (side, 25, 7)] {
        for step in 0..long {
            frame.put(MIDDLE + way * step, FLOOR - up - step / 2, 'Z');
        }
    }
    // Подушка хвои: место, половина ширины и высоты. Верхняя рисуется последней.
    for (index, (x, up, size)) in [
        (-8, 25, Vec2::new(8.0, 3.6)),
        (8, 29, Vec2::new(8.0, 4.0)),
        (-4, 33, Vec2::new(9.5, 4.2)),
        (2, 37, Vec2::new(8.0, 4.0)),
    ]
    .into_iter()
    .enumerate()
    {
        let center = Vec2::new((MIDDLE + side * x) as f32, (FLOOR - up) as f32);
        frame.crown(seed + index as u32, center, size, 2.4, &NEEDLES);
    }
    frame.0
}

/// Ель конусом: ярусы ветвей лежат друг на друге, каждый бросает тень на нижний.
/// `tall` — высота, `wide` — половина ширины нижнего яруса.
fn spruce(seed: u32, tall: i32, wide: f32, tiers: i32) -> Symbols {
    let mut frame = Frame::new();
    for up in 0..5 {
        let root = i32::from(up == 0);
        for x in -1 - root..=1 + root {
            let bark = if x < 0 { 'b' } else { 'B' };
            frame.put(MIDDLE + x, FLOOR - up, bark);
        }
    }
    let step = (tall - 4) as f32 / (tiers as f32 + 0.6);
    for tier in 0..tiers {
        let half = wide * (1.0 - tier as f32 / (tiers as f32 + 0.3));
        let low = 3.0 + step * tier as f32;
        let high = low + step * 1.6;
        let reach = half.round() as i32;
        for x in -reach..=reach {
            let across = x as f32 / half;
            // Лапы кончаются зубцами, у краёв они выше: конус круглый.
            let tooth = [0.0, 1.0, 2.0, 1.0][(x + tier + 40) as usize % 4];
            let bottom = (low + 1.5 * across * across + tooth).round() as i32;
            let top = (high - (high - low - 2.0) * across.abs()).round() as i32;
            // Тень под ярусом.
            for up in bottom - 2..bottom {
                if tier > 0 && !frame.is_empty(MIDDLE + x, FLOOR - up) {
                    frame.put(MIDDLE + x, FLOOR - up, SPRUCE[0]);
                }
            }
            for up in bottom..=top.max(bottom) {
                // Кончики лап на свету, а под верхним ярусом темно.
                let deep = (up - bottom) as f32 / (high - low);
                let spot = chance(seed, 16, IVec2::new(x, up / 2));
                let tone = 3.5 - 1.5 * across - 2.2 * deep + 0.9 * spot - 0.45;
                let symbol = SPRUCE[tone.clamp(0.0, 4.0) as usize];
                frame.put(MIDDLE + x, FLOOR - up, symbol);
            }
        }
    }
    for up in tall - 3..=tall {
        frame.put(MIDDLE, FLOOR - up, SPRUCE[3]);
    }
    frame.0
}

/// Крона липы яйцом, шире книзу и начинается низко. В листве бледные соцветия.
fn linden(seed: u32, scale: f32) -> Symbols {
    let mut frame = Frame::new();
    let trunk = (13.0 * scale) as i32;
    let half = if scale > 0.7 { 2 } else { 1 };
    for up in 0..trunk + 3 {
        let root = [2, 1][(up as usize).min(1)] * i32::from(up < 2);
        for x in -half - root..=half + root {
            let groove = i32::from((x + 8) % 2 == 0 && up % 4 != 0);
            let dark = i32::from(x > -half) + i32::from(x > 0) + groove;
            let under = i32::from(up > trunk - 3);
            let bark = ['i', 'x', 'q', 'z'][(dark + under).min(3) as usize];
            frame.put(MIDDLE + x, FLOOR - up, bark);
        }
    }
    let place = |x: f32, up: f32| Vec2::new(MIDDLE as f32 + x, FLOOR as f32 - up * scale);
    for (index, (up, size, bright)) in [
        (18.5, Vec2::new(14.0, 9.5), 2.3),
        (27.0, Vec2::new(12.0, 9.5), 2.7),
        (35.0, Vec2::new(8.0, 7.5), 3.0),
    ]
    .into_iter()
    .enumerate()
    {
        let seed = seed * 10 + index as u32;
        frame.crown(seed, place(0.0, up), size * scale, bright, &LINDEN);
    }
    // Соцветия висят по два-три цветка.
    for (index, (x, up)) in [
        (-8.0, 19.0),
        (-3.0, 25.0),
        (-9.0, 28.0),
        (4.0, 31.0),
        (-3.0, 36.0),
        (8.0, 23.0),
        (2.0, 17.0),
    ]
    .into_iter()
    .enumerate()
    {
        let jitter = |salt| chance(seed, salt, IVec2::new(index as i32, 0)) * 3.0 - 1.5;
        let at = place((x + jitter(17)) * scale, up + jitter(18)).as_ivec2();
        frame.put(at.x, at.y, 'I');
        frame.put(at.x, at.y + 1, '9');
        if scale > 0.7 {
            let way = if index % 2 == 0 { 1 } else { -1 };
            frame.put(at.x + way, at.y + 1, 'I');
        }
    }
    frame.0
}

fn bush(seed: u32, berries: bool) -> Symbols {
    let mut frame = Frame::new();
    let center = Vec2::new(MIDDLE as f32, FLOOR as f32 - 5.0);
    frame.crown(seed, center, Vec2::new(8.5, 6.0), 3.1, &GREEN);
    if berries {
        // Ягоды приглушённые: яркими бывают только предметы.
        for (x, y) in [(-4, -7), (1, -9), (4, -5), (-1, -4), (-6, -3)] {
            frame.put(MIDDLE + x, FLOOR + y, '%');
            frame.put(MIDDLE + x, FLOOR + y - 1, '&');
        }
    }
    frame.0
}

/// Кучка из трёх камней разного размера. `foot` — чем закрыта подошва, от тени к свету.
fn stones(foot: &[char]) -> Symbols {
    let mut frame = Frame::new();
    let (middle, floor) = (MIDDLE as f32, FLOOR as f32);
    frame.boulder(1, Vec2::new(middle - 1.0, floor - 6.5), Vec2::new(7.0, 6.5));
    frame.boulder(2, Vec2::new(middle + 6.0, floor - 3.5), Vec2::new(5.0, 4.5));
    frame.boulder(3, Vec2::new(middle - 7.0, floor - 2.5), Vec2::new(3.5, 3.2));
    for x in -10..=10 {
        let height = (chance(1, 9, IVec2::new(x, 0)) * (foot.len() as f32 + 0.6)) as i32;
        for up in 0..height {
            frame.put(MIDDLE + x, FLOOR - up, foot[up as usize]);
        }
    }
    frame.put(MIDDLE, FLOOR, foot[0]);
    frame.0
}

/// Высота огонька фонаря над землёй.
pub const FLAME_HEIGHT: f32 = 26.0;

fn lantern() -> Symbols {
    let mut frame = Frame::new();
    let rows = [
        "...KK...", "..KKKK..", ".KKKKKK.", ".KsyyYK.", ".KswyYK.", ".KswyYK.", ".KsyyYK.",
        "..KKKK..", "...KK...",
    ];
    let top = FLOOR - 30;
    for (y, row) in rows.iter().enumerate() {
        for (x, symbol) in row.chars().enumerate() {
            frame.put(MIDDLE - 4 + x as i32, top + y as i32, symbol);
        }
    }
    for y in top + rows.len() as i32..=FLOOR {
        frame.put(MIDDLE - 1, y, 'b');
        frame.put(MIDDLE, y, 'B');
    }
    for x in -3..3 {
        frame.put(MIDDLE + x, FLOOR, 'q');
    }
    frame.outlined('k')
}

/// Тень лежит вокруг основания и вытянута от света вправо.
fn shadow(width: f32, height: f32) -> Symbols {
    let mut frame = Frame::new();
    let center = Vec2::new(MIDDLE as f32 + width * 0.35, FLOOR as f32 - 2.5);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let part = (Vec2::new(x as f32, y as f32) - center) / Vec2::new(width, height);
            if part.length_squared() <= 1.0 {
                frame.put(x, y, 'z');
            }
        }
    }
    frame.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_sheet_is_valid() {
        let sheet = sheet();
        assert_eq!(
            (sheet.width, sheet.height),
            (PLANT_COLUMNS * PLANT_SIZE, 48)
        );
        assert_eq!(Plant::NarrowShadow.index() + 1, PLANT_COLUMNS);
    }

    #[test]
    fn plants_stand_on_the_floor_and_fit_the_frame() {
        let sheet = sheet();
        let filled = |frame: usize, x: usize, y: usize| {
            sheet.rgba[(y * sheet.width + frame * PLANT_SIZE + x) * 4 + 3] > 0
        };
        for frame in 0..PLANT_COLUMNS {
            assert!((0..PLANT_SIZE).any(|x| filled(frame, x, FLOOR as usize)));
            assert!(!(0..PLANT_SIZE).any(|x| filled(frame, x, 0)), "{frame}");
            assert!(!(0..PLANT_SIZE).any(|y| filled(frame, 0, y)), "{frame}");
            assert!(!(0..PLANT_SIZE).any(|y| filled(frame, PLANT_SIZE - 1, y)));
        }
    }

    /// Птица не должна висеть над деревом или тонуть в кроне.
    #[test]
    fn tops_match_the_drawn_trees() {
        let sheet = sheet();
        for (plant, top) in TOPS {
            let middle = plant.index() * PLANT_SIZE + PLANT_SIZE / 2;
            let is_drawn = |y: usize| {
                (middle - 1..=middle + 1).any(|x| sheet.rgba[(y * sheet.width + x) * 4 + 3] > 0)
            };
            let row = (0..PLANT_SIZE).find(|y| is_drawn(*y)).unwrap();
            assert_eq!(top, (PLANT_SIZE - row) as f32, "{plant:?}");
        }
    }
}
