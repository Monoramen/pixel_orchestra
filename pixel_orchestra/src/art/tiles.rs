//! Мелочи поверх земли: травинки, цветы и ракушки.
//! Сама земля — в `ground.rs`, деревья и камни — в `plants.rs`.

use super::pixels::{PixelSheet, Sprite16, build_sheet, symbols};

/// Место тайла в листе. Порядок совпадает с порядком в `SPRITES`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileSprite {
    TallGrass,
    Flowers,
    Shells,
}

impl TileSprite {
    pub fn index(self) -> u32 {
        self as u32
    }
}

const TALL_GRASS: Sprite16 = [
    "................",
    "................",
    "...4............",
    ".4.3.3..........",
    ".33323..........",
    "..121......3....",
    ".........3.3.4..",
    ".........23232..",
    "..........121...",
    "................",
    ".....4..........",
    "...3.3.3........",
    "...33233........",
    "....121.........",
    "................",
    "................",
];

const FLOWERS: Sprite16 = [
    "................",
    "....p...........",
    "...psp..........",
    "....H......w....",
    "....1.....wSw...",
    "...........l....",
    "...........1....",
    "................",
    "................",
    "..w.............",
    ".wSw.......p....",
    "..l.......psp...",
    "..1........H....",
    "...........1....",
    "................",
    "................",
];

const SHELLS: Sprite16 = [
    "................",
    "................",
    "...pp...........",
    "..pIpI..........",
    "..pIpI..........",
    "...HH...........",
    "................",
    "................",
    "...........&....",
    "..........&h&...",
    ".........&hh&%..",
    "..........&&%...",
    ".........%...%..",
    "................",
    "................",
    "................",
];

const SPRITES: [Sprite16; 3] = [TALL_GRASS, FLOWERS, SHELLS];

pub fn sheet() -> PixelSheet {
    build_sheet(&SPRITES.map(|sprite| symbols(&sprite)), SPRITES.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_sheet_is_valid() {
        let sheet = sheet();
        assert_eq!((sheet.width, sheet.height), (48, 16));
    }

    #[test]
    fn enum_order_matches_the_sheet() {
        assert_eq!(SPRITES[TileSprite::TallGrass.index() as usize], TALL_GRASS);
        assert_eq!(SPRITES[TileSprite::Shells.index() as usize], SHELLS);
    }
}
