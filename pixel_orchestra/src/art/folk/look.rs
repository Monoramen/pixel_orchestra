//! Рецепт внешности: из каких частей собран персонаж и какими красками он покрашен.
//!
//! Части не знают друг о друге, поэтому любую можно заменить отдельно. Новый герой или житель мира —
//! это новый `Look`, а не новый код. Новая причёска — маски с пяти сторон и строка в [`Hair`].

use bevy::math::IVec2;

use super::{
    canvas::Mask,
    dye::{self, Dyes},
    finery,
    instrument::Instrument,
    masks,
    pose::Angle,
};
use crate::world::noise;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Hair {
    /// Взъерошенные вихры.
    Tousled,
    /// Те же вихры и пряди ниже плеч.
    Long,
    Curly,
    /// Волшебные: прямая чёлка и волосы до пояса. В `ALL` их нет, жителям они не достаются.
    Flowing,
    /// Медное каре под беретом Милы. Не входит в случайные причёски.
    Beret,
}

/// Часть с пяти сторон. Повороты влево — отражения поворотов вправо.
#[derive(Clone, Copy)]
pub struct Sides {
    pub front: Mask,
    pub half_front: Mask,
    pub side: Mask,
    pub half_back: Mask,
    pub back: Mask,
    /// Левый столбец каждой маски в кадре, в том же порядке.
    pub left: [i32; 5],
}

impl Sides {
    /// Маска и её левый столбец.
    pub fn at(&self, angle: Angle) -> (Mask, i32) {
        let mask = match angle {
            Angle::Front => self.front,
            Angle::HalfFront => self.half_front,
            Angle::Side => self.side,
            Angle::HalfBack => self.half_back,
            Angle::Back => self.back,
        };
        (mask, self.left[angle as usize])
    }
}

impl Hair {
    pub const ALL: [Self; 3] = [Self::Tousled, Self::Long, Self::Curly];

    /// Волосы на голове.
    pub fn crown(self) -> &'static Sides {
        match self {
            Self::Tousled | Self::Long => &masks::HAIR,
            Self::Curly => &masks::CURLS,
            Self::Flowing => &finery::HAIR,
            Self::Beret => &masks::BERET,
        }
    }

    /// Пряди ниже ушей.
    pub fn locks(self) -> Option<&'static Sides> {
        match self {
            Self::Long => Some(&masks::LOCKS),
            Self::Flowing => Some(&finery::LOCKS),
            Self::Tousled | Self::Curly | Self::Beret => None,
        }
    }
}

/// Лицо: взгляд решает, где глаза и какого они размера.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Gaze {
    /// Прищур под тёмными бровями.
    Keen,
}

/// Лицо с одной стороны. Столбцы и ряды считаются от угла маски.
pub struct Visage {
    pub mask: Mask,
    pub eyes: &'static [i32],
    /// Ширина глаза и ряд, с которого он начинается: высота у всех три точки.
    pub wide: i32,
    pub row: i32,
    /// Столбец рта, если его видно анфас.
    pub mouth: Option<i32>,
}

impl Gaze {
    pub fn visage(self, angle: Angle) -> Option<&'static Visage> {
        let [front, half, side] = match self {
            Self::Keen => &masks::FACES,
        };
        match angle {
            Angle::Front => Some(front),
            Angle::HalfFront => Some(half),
            Angle::Side => Some(side),
            Angle::HalfBack | Angle::Back => None,
        }
    }
}

/// Во что одет.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Outfit {
    /// Рубаха, штаны и сапоги.
    Traveller,
    /// Бледно-розовое платье с кушаком и шлейфом, туфельки.
    Dress,
}

/// Телосложение: насколько персонаж меньше обычного.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Build {
    Usual,
    /// Ниже ростом, руки короче, плечи уже.
    Small,
}

impl Build {
    /// На сколько точек короче ноги.
    pub fn short(self) -> i32 {
        match self {
            Self::Usual => 0,
            Self::Small => 3,
        }
    }

    /// Во сколько раз короче руки.
    pub fn reach(self) -> f32 {
        match self {
            Self::Usual => 1.0,
            Self::Small => 0.7,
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
    pub gaze: Gaze,
    pub build: Build,
    pub outfit: Outfit,
    /// Чёрный колпак волшебника.
    pub has_hat: bool,
    /// Посох за спиной.
    pub has_staff: bool,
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
        gaze: Gaze::Keen,
        build: Build::Usual,
        outfit: Outfit::Traveller,
        has_hat: false,
        has_staff: false,
        has_satchel: true,
        instrument: Some(Instrument::Lute),
        dyes: Dyes::MINSTREL,
    };

    /// Мила, гитаристка с ромашкой на берете.
    pub const MILA: Self = Self {
        hair: Hair::Beret,
        wrap: Wrap::Mantle,
        has_satchel: false,
        instrument: Some(Instrument::Guitar),
        dyes: Dyes::mixed(
            dye::HAIRS[2],
            dye::SKINS[0],
            [dye::PANTS[0][0], 0x29504a, 0x477b61, 0x8caa72],
            dye::SCARVES[1],
            dye::PANTS[0],
        ),
        ..Self::MINSTREL
    };

    /// Волшебница, которой играет ребёнок: розовые волосы и платье, чёрный колпак, посох за спиной.
    pub const WIZARD: Self = Self {
        hair: Hair::Flowing,
        wrap: Wrap::None,
        neckwear: Neckwear::None,
        gaze: Gaze::Keen,
        build: Build::Small,
        outfit: Outfit::Dress,
        has_hat: true,
        has_staff: true,
        has_satchel: false,
        instrument: None,
        dyes: Dyes::WIZARD,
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
            gaze: Gaze::Keen,
            build: Build::Usual,
            outfit: Outfit::Traveller,
            has_hat: false,
            has_staff: false,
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
