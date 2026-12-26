//! Цвета красок. Тени уходят в холодный лиловый, свет — в тёплый жёлтый.

use super::canvas::{Cloth, Dye};
use crate::art::painted::Rgb;

/// Глубокая тень, тень, основной цвет, свет.
pub type Tones = [Rgb; 4];

/// Самые тёмные ступени у разных вещей общие: так палитра остаётся небольшой.
const DUSK: Rgb = 0x1a1226;
const UMBER: Rgb = 0x2b1724;
const BARK: Rgb = 0x4f2a2e;

/// Первая краска в каждом ряду — музыканта, которым играет ребёнок.
pub const HAIRS: [Tones; 5] = [
    [UMBER, BARK, 0x7e4631, 0xb9713d],
    [DUSK, 0x2c2440, 0x463a58, 0x75678a],
    [BARK, 0x8c3f2c, 0xc86a34, 0xf3a552],
    [BARK, 0x9c6a3c, 0xd8a552, 0xf8dc8c],
    [0x34304a, 0x77748e, 0xb4b2be, 0xeae6de],
];
pub const SKINS: [Tones; 4] = [
    [BARK, 0xb96f62, 0xeeb08a, 0xffdcb0],
    [BARK, 0xa05a4c, 0xd8925e, 0xf4c088],
    [UMBER, 0x743c3c, 0xaa6548, 0xd6945f],
    [UMBER, 0x4e2a34, 0x7a4638, 0xa96a4a],
];
pub const CLOAKS: [Tones; 5] = [
    [0x16303f, 0x1f5158, 0x35807a, 0x6cb596],
    [0x14302e, 0x25523c, 0x46794a, 0x86ab58],
    [0x22244c, 0x34407c, 0x5468ac, 0x8ea2d4],
    [0x34204a, 0x573468, 0x82528c, 0xb888ae],
    [BARK, 0x7c4a32, 0xb67c44, 0xe4b46a],
];
pub const SCARVES: [Tones; 4] = [
    [BARK, 0x7c2a3a, 0xc24c3c, 0xee8652],
    [UMBER, 0x5a1c38, 0x962c44, 0xcc5a54],
    [BARK, 0xa0642c, 0xdc9a3c, 0xffd673],
    [0x16303f, 0x2a5c74, 0x4c94a4, 0x98d0c4],
];
pub const PANTS: [Tones; 3] = [
    [DUSK, 0x242a48, 0x3a4668, 0x5c6e8e],
    [UMBER, 0x40283a, 0x644248, 0x8e665a],
    [DUSK, 0x24383c, 0x3e5a4e, 0x688662],
];
const SHIRT: Tones = [BARK, 0x9c8a94, 0xe6d3b0, 0xfff4d6];
const LEATHER: Tones = [UMBER, BARK, 0x8a5236, 0xc4864e];
const WOOD: Tones = [BARK, 0x9a5a28, 0xdc9a3c, 0xffd673];
/// Контур и нижний край радужки.
const INK: Tones = [DUSK, 0x2f7f86, 0x2f7f86, 0x2f7f86];

/// Индексированная палитра: цвет каждой ступени каждого материала в порядке [`Cloth`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Dyes([Tones; Cloth::COUNT]);

impl Dyes {
    pub const MINSTREL: Self = Self::mixed(HAIRS[0], SKINS[0], CLOAKS[0], SCARVES[0], PANTS[0]);

    /// Лицо и глаза у волшебницы те же, что у музыканта. Штанов нет: их краской нарисованы листья
    /// на посохе, а краской шарфа — чёрный колпак.
    pub const WIZARD: Self = {
        const PLUM: Rgb = 0x7a2a58;
        const ROSE: Rgb = 0xd45c98;
        Self([
            [PLUM, ROSE, 0xf58cb8, 0xffbcd4],
            SKINS[0],
            [PLUM, 0xa83a72, ROSE, 0xf58cb8],
            [DUSK, 0x282134, 0x3b3249, 0x64587a],
            [PLUM, 0xe8a0bc, 0xfcd2dc, 0xfff2f0],
            [BARK, 0x4f7f2c, 0x86bb3e, 0xc6e27a],
            [BARK, 0x86561f, 0xac7c30, 0xd3a650],
            [BARK, 0xa8741f, 0xecbc3e, 0xfff094],
            INK,
        ])
    };

    pub const fn mixed(hair: Tones, skin: Tones, cloak: Tones, scarf: Tones, pants: Tones) -> Self {
        Self([hair, skin, cloak, scarf, SHIRT, pants, LEATHER, WOOD, INK])
    }

    pub fn color(&self, dye: Dye) -> Rgb {
        self.0[dye.cloth as usize][usize::from(dye.tone)]
    }

    /// Та же палитра, где каждый цвет заменён: `change` получает ступень и цвет.
    pub fn changed(mut self, change: impl Fn(u8, Rgb) -> Rgb) -> Self {
        for tones in &mut self.0 {
            for (tone, color) in tones.iter_mut().enumerate() {
                *color = change(tone as u8, *color);
            }
        }
        self
    }

    /// Сколько всего разных цветов.
    pub fn count(&self) -> usize {
        let mut colors: Vec<_> = self.0.iter().flatten().collect();
        colors.sort_unstable();
        colors.dedup();
        colors.len()
    }
}
