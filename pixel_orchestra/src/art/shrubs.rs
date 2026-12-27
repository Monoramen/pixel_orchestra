//! Кусты и цветы для изометрии: круглые кроны и пышные кустики с тёмным контуром,
//! в одном стиле с большими деревьями и оградой. Без ECS.

use bevy::math::{IVec2, Vec2};

use super::{
    flora::{BROWN_CAP, RED_CAP, mushrooms},
    foliage::{Crown, Foliage, Leaves, Shed, speck},
    grand::OAK,
    pixels::{PixelSheet, Symbols, build_sheet},
    plants::{Frame, LIGHT, Plant, step},
};
use crate::world::noise::chance;

/// Сторона кадра в пикселях. Куст стоит на нижнем крае посередине.
pub const SHRUB_SIZE: usize = 48;
pub const SHRUB_COLUMNS: usize = 12;

/// Место кадра в листе. Порядок совпадает с порядком в `sheet`, тени в конце.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shrub {
    Round,
    Broad,
    /// Куст в рыжих цветах.
    Ember,
    /// Куст в белых цветах.
    Snowball,
    WhiteFlowers,
    PinkFlowers,
    GoldFlowers,
    /// Ромашки на газоне.
    Daisies,
    /// Грибы под деревьями.
    Toadstools,
    BrownMushrooms,
    WideShadow,
    SmallShadow,
}

const MIDDLE: f32 = SHRUB_SIZE as f32 / 2.0;
const FLOOR: f32 = SHRUB_SIZE as f32 - 4.0;

/// Осенью кусты желтеют, рыжеют и краснеют, каждый по-своему.
const YELLOW: [char; 6] = ['[', ']', '{', '}', '}', '|'];
const RUST: [char; 6] = ['B', '[', 'ю', '%', 'я', '&'];
const CRIMSON: [char; 6] = ['B', 'Z', 'ю', 'ю', '%', 'я'];
/// На какую долю времени года позже берёзы желтеют кусты.
const LATE: f32 = 0.08;

/// Пучков листвы в кусте.
const TUFTS: i32 = 44;

impl Shrub {
    pub fn index(self) -> usize {
        self as usize
    }

    /// Каким кустом показать растение или `None`, если это не куст.
    pub fn of(plant: Plant) -> Option<Self> {
        match plant {
            Plant::Bush => Some(Self::Round),
            Plant::BushSecond => Some(Self::Broad),
            Plant::RoseHip => Some(Self::Ember),
            Plant::GuelderRose => Some(Self::Snowball),
            _ => None,
        }
    }

    /// Мелочь ниже травинок: тени от неё не видно.
    pub fn is_low(self) -> bool {
        matches!(self, Self::Daisies) || self.is_mushroom()
    }

    pub fn is_mushroom(self) -> bool {
        matches!(self, Self::Toadstools | Self::BrownMushrooms)
    }

    pub fn shadow(self) -> Self {
        match self {
            Self::Round | Self::Broad | Self::Ember | Self::Snowball => Self::WideShadow,
            _ => Self::SmallShadow,
        }
    }

    /// Грибы и тени ни ветер, ни снег не трогают.
    pub fn is_still(index: usize) -> bool {
        index >= Self::Toadstools.index()
    }
}

/// Чем и когда опадает куст.
pub fn shed(plant: Plant) -> Option<Shed> {
    let colors: &[char] = match Shrub::of(plant)? {
        Shrub::Broad => &RUST,
        Shrub::Snowball => &CRIMSON,
        _ => &YELLOW,
    };
    Some(Shed { late: LATE, colors })
}

/// Стоит ли сейчас куст из этой колонки голым.
pub fn is_bare(column: usize, foliage: Foliage) -> bool {
    column <= Shrub::Snowball.index() && foliage.leaves(LATE).fallen > 0.5
}

/// Кусты и цветы летом.
pub fn sheet() -> PixelSheet {
    sheet_in(Foliage::default())
}

pub fn sheet_in(foliage: Foliage) -> PixelSheet {
    let crown = |autumn| Crown {
        summer: &OAK,
        autumn,
        leaves: foliage.leaves(LATE),
    };
    let leaves = foliage.leaves(0.0);
    let family = |cap, spotted| match ((1.0 - leaves.rotten) * 3.0).ceil() as usize {
        0 => Frame::sized(SHRUB_SIZE).0,
        count => mushrooms(cap, spotted, count),
    };
    // Клумба увядает целиком, и тень уходит вместе с ней.
    let small = Vec2::new(8.0, 3.0) * (1.0 - leaves.fallen);
    let frames: [Symbols; SHRUB_COLUMNS] = [
        bush(31, Vec2::new(13.0, 11.0), None, &crown(&YELLOW)),
        bush(32, Vec2::new(16.0, 11.5), None, &crown(&RUST)),
        bush(
            33,
            Vec2::new(14.5, 12.0),
            Some(['%', '&', 'S']),
            &crown(&YELLOW),
        ),
        bush(
            34,
            Vec2::new(14.0, 12.5),
            Some(['l', 'w', 'w']),
            &crown(&CRIMSON),
        ),
        flowers(41, ['a', 'w', 'Y'], leaves),
        flowers(42, ['P', 'p', 's'], leaves),
        flowers(43, ['&', 'Y', 's'], leaves),
        daisies(44, leaves),
        family(RED_CAP, true),
        family(BROWN_CAP, false),
        shadow(Vec2::new(17.0, 6.0), 6.0),
        shadow(small, 3.0),
    ];
    build_sheet(&frames, SHRUB_COLUMNS)
}

/// Круглый куст: шар листвы, приплюснутый снизу. `bloom` — тень, лепесток и блик цветов.
/// Кто летом цвёл, осенью стоит в красных ягодах.
fn bush(seed: u32, size: Vec2, bloom: Option<[char; 3]>, crown: &Crown) -> Symbols {
    let mut frame = Frame::sized(SHRUB_SIZE);
    let center = Vec2::new(MIDDLE, FLOOR - size.y);
    let mut twigs = Frame::sized(SHRUB_SIZE);
    if crown.is_thin() {
        // Прутья расходятся от корня веером и не выходят за летнюю крону.
        for index in 0..7 {
            let across = (index - 3) as f32 / 3.0;
            let luck = chance(seed, 117, IVec2::new(index, 0));
            let up = (1.0 - across * across * 0.8).sqrt() * (0.75 + 0.2 * luck);
            let from = Vec2::new(MIDDLE + across * 2.0, FLOOR - 1.0);
            let to = center + Vec2::new(across * 0.86, 0.5 - up * 1.4) * size;
            twigs.spray(seed * 9 + index as u32, (from, to), 2, ['b', 'B']);
        }
    }
    frame.depth(seed, center, size * 0.92, crown);
    let mut tufts: Vec<_> = (0..TUFTS)
        .map(|index| {
            let part = Vec2::from_angle(index as f32 * 2.4) * (index as f32 / TUFTS as f32).sqrt();
            (part, chance(seed, 86, IVec2::new(index, 0)))
        })
        .collect();
    // Нижние пучки ближе к зрителю: их светлый верх ложится на тёмный низ верхних.
    tufts.sort_by(|(a, _), (b, _)| a.y.total_cmp(&b.y));
    for (part, luck) in tufts {
        let bright = 2.1 + 1.1 * part.dot(LIGHT) + 0.9 * luck - 0.45;
        frame.tuft(seed, center + part * size * 0.84, 3.4 + luck, bright, crown);
    }
    if let Some(bloom) = bloom {
        for index in 0..26 {
            // Точки по спирали: цветы не слипаются.
            let part = Vec2::from_angle(index as f32 * 2.4) * (index as f32 / 26.0).sqrt() * 0.86;
            let shift = chance(seed, 87, IVec2::new(index, 0)) * 2.0 - 1.0;
            let at = (center + part * size + shift).floor().as_ivec2();
            let luck = chance(seed, 118, IVec2::new(index, 0));
            if luck < crown.leaves.berries && index % 2 == 0 {
                frame.put(at.x, at.y, 'r');
                frame.put(at.x + 1, at.y, 'r');
                frame.put(at.x, at.y + 1, 'R');
                frame.put(at.x + 1, at.y + 1, 'R');
            }
            if part.dot(LIGHT) > -0.62 && crown.leaves.blooms(luck) {
                frame.blossom(at, bloom, index % 3 != 0);
            }
        }
    }
    frame.finished(seed, Frame::sized(SHRUB_SIZE), &twigs, crown)
}

impl Frame {
    /// Пучок листвы: сверху слева светлый, снизу тёмный, край неровный.
    fn tuft(&mut self, seed: u32, center: Vec2, radius: f32, bright: f32, crown: &Crown) {
        let corner = (center - radius).floor().as_ivec2();
        let side = (radius * 2.0).ceil() as i32 + 1;
        for index in 0..side * side {
            let at = corner + IVec2::new(index % side, index / side);
            let part = (at.as_vec2() + 0.5 - center) / Vec2::new(radius, radius * 0.85);
            let luck = chance(seed, 85, at);
            if part.length() < 0.8 + 0.3 * luck
                && let Some((ramp, light)) = crown.leaf(speck(seed, at))
            {
                let tone = light + bright + 1.5 * part.dot(LIGHT) + 0.9 * luck - 0.45;
                self.put(at.x, at.y, step(ramp, tone));
            }
        }
    }

    /// Цветок: крестик лепестков 3×3 или бутон из двух точек.
    fn blossom(&mut self, at: IVec2, [dark, petal, heart]: [char; 3], is_open: bool) {
        if !is_open {
            self.put(at.x, at.y, petal);
            self.put(at.x + 1, at.y + 1, dark);
            return;
        }
        for (x, y, color) in [
            (0, -1, petal),
            (-1, 0, petal),
            (1, 0, dark),
            (0, 1, dark),
            (0, 0, heart),
        ] {
            self.put(at.x + x, at.y + y, color);
        }
    }
}

/// Пышный кустик цветов: листья розеткой, над ними соцветия.
/// Сначала пропадают соцветия, потом желтеют и исчезают листья.
fn flowers(seed: u32, bloom: [char; 3], leaves: Leaves) -> Symbols {
    let crown = Crown {
        summer: &OAK,
        autumn: &YELLOW,
        leaves,
    };
    let mut frame = Frame::sized(SHRUB_SIZE);
    let base = Vec2::new(MIDDLE, FLOOR - 4.0);
    let random = |salt, index| chance(seed, salt, IVec2::new(index, 1));
    for (index, (x, up)) in [(-3, 5), (3, 5), (-6, 1), (6, 1), (0, 2), (-3, -1), (3, -1)]
        .into_iter()
        .enumerate()
    {
        let luck = random(88, index as i32);
        let at = base + Vec2::new(x as f32, -up as f32);
        frame.tuft(
            seed,
            at,
            3.2 + luck * 0.8,
            1.7 + luck - x as f32 / 9.0,
            &crown,
        );
    }
    for (index, (x, up)) in [
        (-4, 6),
        (4, 6),
        (0, 9),
        (-7, 2),
        (7, 2),
        (0, 4),
        (-3, 1),
        (3, 1),
    ]
    .into_iter()
    .enumerate()
    {
        if !leaves.blooms(random(119, index as i32)) {
            continue;
        }
        let at = base.as_ivec2() + IVec2::new(x, -up);
        frame.blossom(at + IVec2::Y, ['T', 'T', 'T'], true);
        frame.blossom(at, bloom, true);
        // Крупный цветок: лепестки и по углам.
        if index < 6 {
            frame.put(at.x - 1, at.y - 1, bloom[1]);
            frame.put(at.x + 1, at.y - 1, bloom[1]);
            frame.put(at.x + 1, at.y + 1, bloom[0]);
            frame.put(at.x - 1, at.y + 1, bloom[0]);
        }
    }
    let none = || Frame::sized(SHRUB_SIZE);
    frame.finished(seed, none(), &none(), &crown)
}

/// Несколько ромашек в траве: низкие, без контура, чтобы газон не рябил.
fn daisies(seed: u32, leaves: Leaves) -> Symbols {
    let mut frame = Frame::sized(SHRUB_SIZE);
    let base = IVec2::new(MIDDLE as i32, FLOOR as i32);
    for index in 0..16 {
        let random = |salt| chance(seed, salt, IVec2::new(index, 2));
        if !leaves.holds(random(120)) {
            continue;
        }
        let x = (random(90) * 17.0) as i32 - 8;
        let y = (random(91) * 7.0) as i32 - 5;
        let high = 2 + (random(92) * 3.0) as i32;
        for up in 0..high {
            let color = if up + 1 == high { '4' } else { 'V' };
            frame.put(base.x + x, base.y + y - up, color);
        }
    }
    for (x, up, is_open) in [
        (-6, 4, true),
        (0, 7, true),
        (5, 3, true),
        (-2, 2, false),
        (7, 7, false),
    ] {
        if leaves.blooms(chance(seed, 119, IVec2::new(x, up))) {
            frame.blossom(base + IVec2::new(x, -up), ['a', 'w', 'y'], is_open);
        }
    }
    frame.0
}

fn shadow(size: Vec2, right: f32) -> Symbols {
    let mut frame = Frame::sized(SHRUB_SIZE);
    let center = Vec2::new(MIDDLE + right, FLOOR - size.y * 0.55);
    if size.min_element() > 0.3 {
        frame.ellipse(center, size, |_| 'z');
    }
    frame.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shrubs_stand_on_the_ground_and_keep_off_the_edges() {
        let sheet = sheet();
        assert_eq!(
            (sheet.width, sheet.height),
            (SHRUB_COLUMNS * SHRUB_SIZE, SHRUB_SIZE)
        );
        let filled = |frame: usize, x: usize, y: usize| {
            sheet.rgba[(y * sheet.width + frame * SHRUB_SIZE + x) * 4 + 3] > 0
        };
        let last = SHRUB_SIZE - 1;
        for frame in 0..SHRUB_COLUMNS {
            for at in 0..SHRUB_SIZE {
                let edges = [(at, 0), (at, last), (0, at), (last, at)];
                assert!(
                    !edges.iter().any(|(x, y)| filled(frame, *x, *y)),
                    "{frame}, {at}"
                );
            }
            let foot = (last - 9..=last).any(|y| (0..SHRUB_SIZE).any(|x| filled(frame, x, y)));
            assert!(foot, "кадр {frame} висит в воздухе");
        }
        assert_eq!(Shrub::SmallShadow.index(), SHRUB_COLUMNS - 1);
        assert_eq!(Shrub::of(Plant::BigTree), None);
    }
}
