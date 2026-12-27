//! Лица героев 16×14: значок того, кем сейчас играют.

use bevy::math::IVec2;

use super::Canvas;
use crate::art::skin::Skin;

const WIZARD_FACE: [&str; 14] = [
    "........KKd.....",
    ".......KKK.d....",
    "......KKKz......",
    ".....KKKKzz.....",
    ".....yyyYYz.....",
    ".dKKKKKKKKKKzz..",
    "..zzKKKKKKzzzz..",
    "..ppPppppPppP...",
    "..phhpphhpphP...",
    "..pPkkhhkkhPP...",
    "..phwkhhwkhPR...",
    "..pphhhhhhPPR...",
    "..pPphHHhhPPR...",
    "..PPsssssssPR...",
];
const MINSTREL_FACE: [&str; 14] = [
    ".....b...bb.....",
    "..b.bbtbbtb.b...",
    "..bbttbttbbbb...",
    ".bbtttbttbtbbB..",
    ".bttbbttbbbbbB..",
    "bbtbbbbbbbbbbbB.",
    "BbbbBbbbbBbbbBB.",
    "BbBhhBhhBhhBbBB.",
    ".BBhkkhhkkhBBB..",
    ".BhhwkhhwkhhBB..",
    "..HhhhhhhhhHB...",
    "..ooohhHhhooo...",
    ".rooorrrrroorR..",
    "enrrrrrrrrrrRne.",
];

/// `place` — середина значка.
pub fn draw_hero_face(canvas: &mut Canvas, skin: Skin, place: IVec2) {
    let face = match skin {
        Skin::Wizard => &WIZARD_FACE,
        Skin::Minstrel => &MINSTREL_FACE,
    };
    canvas.sprite(place - IVec2::new(8, 7), face);
}
