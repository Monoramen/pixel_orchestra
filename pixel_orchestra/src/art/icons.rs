//! Значки 16×16. Порядок кадров общий для встроенного листа и замены из assets/sprites.

use super::pixels::{PixelSheet, Sprite16, build_sheet, soft_outline, symbols};

mod instruments;
use instruments::{BASS, BASS_SYNTH, COWBELL, CRASH, GUITAR, HAT, KICK, POLY, RIDE, SNARE, SYNTH};

/// Первые десять мест совпадают с порядком источников в мире.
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
    /// Источник — фонарь, на панели он представлен полифоническим синтезатором.
    Lantern,
    /// Карандаш: открыть синтезатор.
    Edit,
    /// Домик: в главное меню.
    Home,
    Speaker,
    /// Шестерёнка: настройки.
    Gear,
}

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

static SPRITES: [Sprite16; 27] = [
    KICK, CRASH, SNARE, COWBELL, HAT, RIDE, BASS, BASS_SYNTH, SYNTH, GUITAR, PLAY, STOP, TURTLE,
    HARE, UNDO, BROOM, YES, NO, NOTE, BACKPACK, KNOB, EXIT, POLY, EDIT, HOME, SPEAKER, GEAR,
];
pub const ICON_COLUMNS: usize = SPRITES.len();

pub fn sheet() -> PixelSheet {
    let sprites = SPRITES.map(|sprite| soft_outline(&symbols(&sprite)));
    build_sheet(&sprites, ICON_COLUMNS)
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
        assert_eq!(sheet.width, ICON_COLUMNS * SPRITE_SIZE);
    }

    #[test]
    fn enum_order_matches_the_sheet() {
        let sprite = |icon: Icon| SPRITES[icon.index()];
        assert_eq!(sprite(Icon::Kick), KICK);
        assert_eq!(sprite(Icon::Synth), SYNTH);
        assert_eq!(sprite(Icon::Guitar), GUITAR);
        assert_eq!(sprite(Icon::Play), PLAY);
        assert_eq!(sprite(Icon::Hare), HARE);
        assert_eq!(sprite(Icon::Backpack), BACKPACK);
        assert_eq!(sprite(Icon::Exit), EXIT);
        assert_eq!(sprite(Icon::Lantern), POLY);
        assert_eq!(sprite(Icon::Edit), EDIT);
        assert_eq!(sprite(Icon::Speaker), SPEAKER);
        assert_eq!(sprite(Icon::Gear), GEAR);
        assert_eq!(Icon::Gear.index() + 1, ICON_COLUMNS);
    }
}
