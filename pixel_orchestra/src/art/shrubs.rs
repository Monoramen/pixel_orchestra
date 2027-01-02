//! Кусты и цветы для изометрии. Они сняты с моделей Blender (`models`), здесь — чем и когда они желтеют.
//! Грибы берутся из листа подлеска, тени рисуются кодом. Без ECS.

use bevy::math::Vec2;

use super::{
    foliage::{Foliage, Shed},
    models,
    pixels::{PixelSheet, Symbols, build_sheet},
    plants::{Frame, Plant},
};

/// Сторона кадра в пикселях. Куст стоит на нижнем крае посередине.
pub const SHRUB_SIZE: usize = 48;
pub const SHRUB_COLUMNS: usize = 12;

/// Место кадра в листе. Порядок совпадает с порядком в `sheet`, тени в конце.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(test, derive(serde::Deserialize))]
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
    let bush = |shrub: Shrub, autumn| {
        let model = models::shrub(shrub.index());
        model.drawn(&model.autumn(autumn, foliage.leaves(LATE)), true)
    };
    let leaves = foliage.leaves(0.0);
    // Сначала пропадают соцветия, потом желтеют и исчезают листья. Ромашки остаются зелёными.
    let flowers = |shrub: Shrub| {
        let model = models::shrub(shrub.index());
        match shrub {
            Shrub::Daisies => model.drawn(&model.same(leaves), false),
            _ => model.drawn(&model.autumn(&YELLOW, leaves), true),
        }
    };
    let family = |plant| match ((1.0 - leaves.rotten) * 3.0).ceil() as usize {
        0 => Frame::sized(SHRUB_SIZE).0,
        count => models::mushrooms(plant, count),
    };
    // Клумба увядает целиком, и тень уходит вместе с ней.
    let small = Vec2::new(8.0, 3.0) * (1.0 - leaves.fallen);
    let frames: [Symbols; SHRUB_COLUMNS] = [
        bush(Shrub::Round, &YELLOW),
        bush(Shrub::Broad, &RUST),
        bush(Shrub::Ember, &YELLOW),
        bush(Shrub::Snowball, &CRIMSON),
        flowers(Shrub::WhiteFlowers),
        flowers(Shrub::PinkFlowers),
        flowers(Shrub::GoldFlowers),
        flowers(Shrub::Daisies),
        family(Plant::Toadstools),
        family(Plant::BrownMushrooms),
        shadow(Vec2::new(17.0, 6.0), 6.0),
        shadow(small, 3.0),
    ];
    build_sheet(&frames, SHRUB_COLUMNS)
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
