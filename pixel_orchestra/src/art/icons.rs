//! Значки 16×16. Кнопки нарисованы здесь, а инструменты — уменьшенные картинки из `assets/instruments/`,
//! их собирает `tools/instruments.py`. Все различаются силуэтом, а не только цветом.

use super::{
    pixels::{PixelSheet, Sprite16, build_sheet, soft_outline, symbols},
    sources::decode,
};

/// Место значка в листе. Сначала инструменты в порядке `ROWS` из `tools/instruments.py`,
/// за ними кнопки в порядке `SPRITES`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Kick,
    Crash,
    Snare,
    Cowbell,
    Hat,
    Ride,
    Bass,
    BassSynth,
    Synth,
    Guitar,
    Play,
    Stop,
    Turtle,
    Hare,
    Undo,
    Broom,
    Yes,
    No,
    Note,
    Backpack,
    Knob,
    Exit,
    Lantern,
    /// Карандаш: открыть синтезатор.
    Edit,
    /// Домик: на поляну.
    Home,
    Speaker,
    /// Шестерёнка: настройки.
    Gear,
}

/// Столько первых значков — уменьшенные картинки инструментов.
const INSTRUMENTS: usize = Icon::Play as usize;

impl Icon {
    pub fn index(self) -> usize {
        self as usize
    }
}

const PLAY: Sprite16 = [
    "................",
    "...kkk..........",
    "...kjjkk........",
    "...kjjjjkk......",
    "...kjjjjjjkk....",
    "...kjjjjjjjjkk..",
    "...kjjjjjjjjjjk.",
    "...kjjjjjjjjjjk.",
    "...kggggggggggk.",
    "...kggggggggkk..",
    "...kggggggkk....",
    "...kggggkk......",
    "...kggkk........",
    "...kkk..........",
    "................",
    "................",
];

const STOP: Sprite16 = [
    "................",
    "................",
    "..kkkkkkkkkkkk..",
    "..kooooooooook..",
    "..kooooooooook..",
    "..kooooooooook..",
    "..kooooooooook..",
    "..kooooooooook..",
    "..krrrrrrrrrrk..",
    "..krrrrrrrrrrk..",
    "..krrrrrrrrrrk..",
    "..krrrrrrrrrrk..",
    "..krrrrrrrrrrk..",
    "..kkkkkkkkkkkk..",
    "................",
    "................",
];

const TURTLE: Sprite16 = [
    "................",
    "................",
    "................",
    "....kkkkkk......",
    "..kkGgGGgGkk....",
    ".kGgGGggGGgGk...",
    ".kgGGgGGgGGgkkk.",
    "kGGggGGGGggGkjjk",
    "kGgGGgGGgGGgkjkk",
    "kgGGGGggGGGGkjjk",
    "kkkkkkkkkkkkjjk.",
    ".kjjjjjjjjjjjk..",
    ".kjjkkkkkkjjk...",
    ".kkkk....kkkk...",
    "................",
    "................",
];

const HARE: Sprite16 = [
    "......kk..kk....",
    ".....klpkklpk...",
    ".....klpkklpk...",
    ".....klpkklpk...",
    "......klpklpk...",
    "......kllllllk..",
    ".....klllllkllk.",
    "..kkkklllllllpk.",
    ".kllllllllllllk.",
    "kwkllllllllkkk..",
    "kwklllllllllk...",
    ".kkllllllkllk...",
    "..kllllkkkllk...",
    ".klllkk..kllkk..",
    ".kkkkk...kkkkk..",
    "................",
];

const UNDO: Sprite16 = [
    "................",
    "................",
    ".....kk.........",
    "....kck.........",
    "...kcck.........",
    "..kccckkkkkk....",
    ".kcccccccccckk..",
    ".kccccccccccuck.",
    "..kccckkkkkkuuk.",
    "...kcck....kuuk.",
    "....kck....kuuk.",
    ".....kk...kkuuk.",
    "....kkkkkkuuuk..",
    "....kuuuuuuuk...",
    "....kkkkkkkk....",
    "................",
];

const BROOM: Sprite16 = [
    "............kkk.",
    "...........ktbk.",
    "..........ktbk..",
    ".........ktbk...",
    "........ktbk....",
    ".......ktbk.....",
    "....kkktbk......",
    "...krrrkk.......",
    "..kyyrrrk.......",
    ".kyYyyrrk.......",
    ".kyyYyyrk.......",
    "kyYyyYyk........",
    "kyyYyyk.........",
    "kYyyYk..........",
    ".kkkk...........",
    "................",
];

const YES: Sprite16 = [
    "................",
    "................",
    ".............kk.",
    "............kjjk",
    "...........kjjjk",
    "..........kjjjk.",
    ".kk......kjjjk..",
    "kjjk....kjjjk...",
    "kjjjk..kjjjk....",
    ".kjjjkkjjjk.....",
    "..kgggggjk......",
    "...kggggk.......",
    "....kggk........",
    ".....kk.........",
    "................",
    "................",
];

const NO: Sprite16 = [
    "................",
    "..kk........kk..",
    ".kook......kook.",
    ".koook....koook.",
    "..koook..koook..",
    "...koookkoook...",
    "....kooooook....",
    ".....koooook....",
    ".....krrrrrk....",
    "....krrrrrrk....",
    "...krrrkkrrrk...",
    "..krrrk..krrrk..",
    ".krrrk....krrrk.",
    ".krrk......krrk.",
    "..kk........kk..",
    "................",
];

const NOTE: Sprite16 = [
    "................",
    ".....kkkkkkkkk..",
    ".....kyyyyyyyk..",
    ".....kyyyyyyyk..",
    ".....kykkkkkyk..",
    ".....kyk...kyk..",
    ".....kyk...kyk..",
    ".....kyk...kyk..",
    ".....kyk...kyk..",
    "..kkkkyk.kkkyk..",
    ".kyyyyyk.kyyyk..",
    ".kyyyyyk.kyyyk..",
    ".kYyyyYk.kYyYk..",
    "..kkkkk...kkk...",
    "................",
    "................",
];

const BACKPACK: Sprite16 = [
    "................",
    "......kkkk......",
    ".....kr..rk.....",
    "...kkkkkkkkkk...",
    "..krrrrrrrrrrk..",
    "..krrrrrrrrrrk..",
    "..krrrrrrrrrrk..",
    "..kRrrryyrrrRk..",
    ".kkkRRRyyRRRkkk.",
    "kYkooookkooookYk",
    "kYkooooooooookYk",
    "kYkoYYYYYYYYokYk",
    "kYkoYooooooYokYk",
    "kkkoYYYYYYYYokkk",
    "..kkkkkkkkkkkk..",
    "................",
];

const KNOB: Sprite16 = [
    "................",
    ".kkkkkkkkkkkkkk.",
    ".kvvvvvvvvvvvvk.",
    ".kvkkkvvvkkkvvk.",
    ".kkoookvkccckvk.",
    ".kkokokvkcckkvk.",
    ".kkokokvkccckvk.",
    ".kvkkkvvvkkkvvk.",
    ".kvvvvvvvvvvvvk.",
    ".kvyyvjjvppvllk.",
    ".kvyyvjjvppvllk.",
    ".kvvvvvvvvvvvvk.",
    ".kzzzzzzzzzzzzk.",
    ".kkkkkkkkkkkkkk.",
    "................",
    "................",
];

const EXIT: Sprite16 = [
    "................",
    ".kkkkkkkkk......",
    ".ktttttttk......",
    ".ktBbbbbtk......",
    ".ktBbbbbtk..k...",
    ".ktBbbbbtk..kk..",
    ".ktBbbbbtkkkkjk.",
    ".ktBbbbbkjjjjjjk",
    ".ktBbbYbkjjjjjjk",
    ".ktBbbbbtkkkkjk.",
    ".ktBbbbbtk..kk..",
    ".ktBbbbbtk..k...",
    ".ktBbbbbtk......",
    ".ktBbbbbtk......",
    ".kkkkkkkkk......",
    "................",
];

const LANTERN: Sprite16 = [
    ".......kk.......",
    "......kBBk......",
    ".....kbbbbk.....",
    "....kkkkkkkk....",
    "....kbyyyybk....",
    "....kyywwyyk....",
    "....kywwwwyk....",
    "....kywwwwyk....",
    "....kyywwyyk....",
    "....kbyYYybk....",
    "....kkkkkkkk....",
    "......kbbk......",
    "......kbBk......",
    "......kbBk......",
    ".....kbbBBk.....",
    ".....kkkkkk.....",
];

const EDIT: Sprite16 = [
    "................",
    "...........kkk..",
    "..........kprrk.",
    ".........kwprrrk",
    "........kYwwprrk",
    ".......kyyYwwpk.",
    "......kyyyyYwk..",
    ".....kyyyyyYk...",
    "....kyyyyyYk....",
    "...kyyyyyYk.....",
    "..ksyyyyYk......",
    "..kssyyYk.......",
    ".ksssSYk........",
    ".kkssSk.........",
    ".kkkkk..........",
    "................",
];

const HOME: Sprite16 = [
    ".......kk.......",
    "......krrk......",
    ".....krrrrk.....",
    "....krrrrrrk....",
    "...krrrrrrrrk...",
    "..krrrrrrrrrrk..",
    ".krRRRRRRRRRRrk.",
    ".kkkkkkkkkkkkkk.",
    "..ksssssssssSk..",
    "..kskkkkskkkSk..",
    "..kskbbkskykSk..",
    "..kskbbkskkkSk..",
    "..kskbYksssSSk..",
    "..kskbbkssSSSk..",
    "..kkkkkkkkkkkk..",
    "................",
];

const SPEAKER: Sprite16 = [
    "................",
    ".......kk..kkk..",
    "......kck..kyyk.",
    ".....kcck...kkyk",
    "..kkkccckkkk.kyk",
    ".kccccccckyyk.ky",
    ".kccccccckkkykky",
    ".kccccccck.kykky",
    ".kuuuuuuuk.kykky",
    ".kuuuuuuukkkykky",
    ".kuuuuuuukyyk.ky",
    "..kkkuuukkkk.kyk",
    ".....kuuk...kkyk",
    "......kuk..kyyk.",
    ".......kk..kkk..",
    "................",
];

const GEAR: Sprite16 = [
    "................",
    "......kkkk......",
    "..kk..kllk..kk..",
    ".kllkkkllkkkllk.",
    ".klllllllllllmk.",
    "..klllllllllmk..",
    "..kkllkkkkllkk..",
    "kkklllk..klmmkkk",
    "klllllk..klmmmmk",
    "kkklllk..klmmkkk",
    "..kkllkkkkmmkk..",
    "..klllllllmmmk..",
    ".klllmmmmmmmmmk.",
    ".kmmkkkmmkkkmmk.",
    "..kk..kmmk..kk..",
    "......kkkk......",
];

static SPRITES: [Sprite16; 17] = [
    PLAY, STOP, TURTLE, HARE, UNDO, BROOM, YES, NO, NOTE, BACKPACK, KNOB, EXIT, LANTERN, EDIT,
    HOME, SPEAKER, GEAR,
];
pub const ICON_COLUMNS: usize = INSTRUMENTS + SPRITES.len();

pub fn sheet() -> PixelSheet {
    let instruments = decode(include_bytes!("../../assets/sources/icons.png"));
    let buttons = build_sheet(
        &SPRITES.map(|sprite| soft_outline(&symbols(&sprite))),
        SPRITES.len(),
    );
    let rows = |sheet: &PixelSheet| sheet.width * 4;
    let rgba = instruments
        .rgba
        .chunks(rows(&instruments))
        .zip(buttons.rgba.chunks(rows(&buttons)))
        .flat_map(|(left, right)| [left, right].concat())
        .collect();
    PixelSheet {
        width: instruments.width + buttons.width,
        height: buttons.height,
        rgba,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::pixels::SPRITE_SIZE;

    #[test]
    fn built_in_sheet_is_valid() {
        let sheet = sheet();
        assert_eq!((sheet.width, sheet.height), (432, 16));
        assert_eq!(sheet.rgba.len(), 432 * 16 * 4);
        let instruments = decode(include_bytes!("../../assets/sources/icons.png"));
        assert_eq!(instruments.width, INSTRUMENTS * SPRITE_SIZE);
        assert_eq!(instruments.height, SPRITE_SIZE);
    }

    #[test]
    fn enum_order_matches_the_sheet() {
        let sprite = |icon: Icon| SPRITES[icon.index() - INSTRUMENTS];
        assert_eq!(sprite(Icon::Play), PLAY);
        assert_eq!(sprite(Icon::Hare), HARE);
        assert_eq!(sprite(Icon::Backpack), BACKPACK);
        assert_eq!(sprite(Icon::Exit), EXIT);
        assert_eq!(sprite(Icon::Lantern), LANTERN);
        assert_eq!(sprite(Icon::Edit), EDIT);
        assert_eq!(sprite(Icon::Speaker), SPEAKER);
        assert_eq!(sprite(Icon::Gear), GEAR);
        assert_eq!(Icon::Gear.index() + 1, ICON_COLUMNS);
    }
}
