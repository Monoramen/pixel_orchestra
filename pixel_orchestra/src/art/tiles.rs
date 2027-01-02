//! Мелочи поверх земли: травинки, цветы и ракушки.
//! Сама земля — в `ground.rs`, деревья и камни — в `plants.rs`.

use super::{
    models,
    pixels::{PixelSheet, Sprite16, build_sheet, symbols},
};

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

fn sprites() -> [super::pixels::Symbols; 3] {
    [
        models::grass(true).clone(),
        symbols(&FLOWERS),
        symbols(&SHELLS),
    ]
}

pub fn sheet() -> PixelSheet {
    build_sheet(&sprites(), 3)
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
        let sprites = sprites();
        assert_eq!(
            sprites[TileSprite::TallGrass.index() as usize],
            *models::grass(true)
        );
        assert_eq!(
            sprites[TileSprite::Shells.index() as usize],
            symbols(&SHELLS)
        );
    }
}
