//! Рецепт внешности: из каких частей собран персонаж и какими красками он покрашен.
//!
//! Части не знают друг о друге, поэтому любую можно заменить отдельно. Новый герой или житель мира —
//! это новый `Look`, а не новый код. Новая причёска — маски для трёх видов и строка в [`Hair`].

use bevy::math::IVec2;

use super::{
    canvas::Mask,
    dye::{self, Dyes},
    instrument::Instrument,
    masks,
};
use crate::world::noise;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Hair {
    /// Взъерошенные вихры.
    Tousled,
    /// Те же вихры и пряди ниже плеч.
    Long,
    Curly,
}

/// Причёска с трёх сторон. Вид слева — отражение вида справа.
pub struct Crown {
    pub front: Mask,
    pub side: Mask,
    pub back: Mask,
}

impl Hair {
    pub const ALL: [Self; 3] = [Self::Tousled, Self::Long, Self::Curly];

    pub fn crown(self) -> Crown {
        match self {
            Self::Tousled | Self::Long => Crown {
                front: masks::HAIR_FRONT,
                side: masks::HAIR_SIDE,
                back: masks::HAIR_BACK,
            },
            Self::Curly => Crown {
                front: masks::CURLS_FRONT,
                side: masks::CURLS_SIDE,
                back: masks::CURLS_BACK,
            },
        }
    }
}

/// Что на плечах.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Wrap {
    /// Дорожный плащ до колен.
    Cape,
    /// Короткая накидка.
    Mantle,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Neckwear {
    /// Шарф с длинным концом.
    Scarf,
    /// Платок без конца.
    Kerchief,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Look {
    pub hair: Hair,
    pub wrap: Wrap,
    pub neckwear: Neckwear,
    pub has_satchel: bool,
    pub instrument: Option<Instrument>,
    pub dyes: Dyes,
}

impl Look {
    /// Странствующий музыкант, которым играет ребёнок.
    pub const MINSTREL: Self = Self {
        hair: Hair::Tousled,
        wrap: Wrap::Cape,
        neckwear: Neckwear::Scarf,
        has_satchel: true,
        instrument: Some(Instrument::Lute),
        dyes: Dyes::MINSTREL,
    };

    /// Другой музыкант: один и тот же `seed` всегда даёт одного и того же.
    /// Плащ, шарф и инструмент есть у каждого — по ним узнают музыканта.
    pub fn minstrel(seed: u32) -> Self {
        Self {
            wrap: pick(seed, 1, &[Wrap::Cape, Wrap::Cape, Wrap::Mantle]),
            neckwear: Neckwear::Scarf,
            instrument: Some(pick(seed, 2, &Instrument::ALL)),
            ..Self::villager(seed)
        }
    }

    /// Житель мира: любые части, инструмента нет.
    pub fn villager(seed: u32) -> Self {
        Self {
            hair: pick(seed, 0, &Hair::ALL),
            wrap: pick(seed, 1, &[Wrap::Mantle, Wrap::None, Wrap::Cape]),
            neckwear: pick(
                seed,
                3,
                &[Neckwear::Kerchief, Neckwear::None, Neckwear::Scarf],
            ),
            has_satchel: roll(seed, 4).is_multiple_of(2),
            instrument: None,
            dyes: Dyes::mixed(
                pick(seed, 5, &dye::HAIRS),
                pick(seed, 6, &dye::SKINS),
                pick(seed, 7, &dye::CLOAKS),
                pick(seed, 8, &dye::SCARVES),
                pick(seed, 9, &dye::PANTS),
            ),
        }
    }
}

/// У каждой части своя соль: новая причёска в списке не меняет никому плащ.
fn roll(seed: u32, salt: u32) -> u32 {
    noise::hash(seed, 7100 + salt, IVec2::ZERO)
}

fn pick<T: Copy>(seed: u32, salt: u32, from: &[T]) -> T {
    from[roll(seed, salt) as usize % from.len()]
}
