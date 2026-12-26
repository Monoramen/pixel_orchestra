//! Значки инструментов и кнопок. Все различаются силуэтом, а не только цветом.

use super::pixels::{PixelSheet, Sprite16, build_sheet, soft_outline, symbols};

/// Место значка в листе. Порядок совпадает с порядком в `SPRITES`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Kick,
    Snare,
    Hat,
    Woodblock,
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
    Bass,
    Synth,
    Lantern,
    Tom,
    Maracas,
    BassSynth,
    Keytar,
    /// Карандаш: открыть синтезатор.
    Edit,
    /// Домик: на поляну.
    Home,
    Speaker,
    /// Шестерёнка: настройки.
    Gear,
}

impl Icon {
    pub fn index(self) -> usize {
        self as usize
    }

    /// Строки символов палитры.
    pub fn pixels(self) -> &'static Sprite16 {
        &SPRITES[self.index()]
    }
}

const KICK: Sprite16 = [
    "................",
    ".....kkkkkk.....",
    "...kkoooorrkk...",
    "..koowwwwwsrrk..",
    ".koowwwwwwssrrk.",
    ".kowwwwwwwwssRk.",
    "kowwwwooorwssrRk",
    "kowwwoooorrssSRk",
    "kowwwoooorrssSRk",
    "kowwwworrrsssSRk",
    ".kowwwwwwwssSRk.",
    ".krowwwwsssSRRk.",
    "..krrwssssSRRk..",
    ".kkkRRrRRRRRkkk.",
    "kmkkkkkkkkkkkkdk",
    "kkk..........kkk",
];

const SNARE: Sprite16 = [
    "kk............kk",
    "kSkk........kkSk",
    ".kkSkk....kkSkk.",
    "...kkSkkkkSkk...",
    "..kkwwStwSwskk..",
    ".kwwwwwtSwwsssk.",
    "kwwwwwStwSwsssSk",
    "klwwwSwwwwSssSdk",
    "kmmkkkkkkkkkkmdk",
    "kpkmmmmmmmmmmkRk",
    "kprrlrrrrrrlrRRk",
    "kprrlrrrrrrlrRRk",
    "kmmmlrrrrrrlmmdk",
    ".kkkmmmmmmmmkkk.",
    "..kmmkkmmkkddk..",
    "..kkk..kk..kkk..",
];

const HAT: Sprite16 = [
    ".......kk.......",
    "......klmk......",
    "....kkkkkkkk....",
    "..kkyysyyyYYkk..",
    ".kyswwyyyyyYYYk.",
    "kyyswyyyyyyYYYbk",
    ".kkyyyyyyYYYbkk.",
    ".kYkkkkkkkkkkBk.",
    "..kkYYYbbbbBkk..",
    "....kkkkkkkk....",
    "......klmk......",
    "......klmk......",
    ".....kklmkk.....",
    "....klklmkmk....",
    "..kklkklmkkmkk..",
    "..kkk.kkkk.kkk..",
];

const WOODBLOCK: Sprite16 = [
    "...........kkk..",
    ".........kkStkk.",
    "....kkkkkStkk...",
    "...kswyYktkk....",
    "...kwyyYkkkkkkk.",
    "..kkyyYYkoooookk",
    ".khhkkkkhhhhokRk",
    "khhhhhhhhhhokRRk",
    "kkkkkkkkkkkkrRRk",
    "koooooooooookRRk",
    "korkkkkkkkkrkRRk",
    "korkzzzzzzkrkRk.",
    "korroooooorrkk..",
    "kRRRRRRRRRRRk...",
    ".kkkkkkkkkkk....",
    "................",
];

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

const BASS: Sprite16 = [
    ".............kk.",
    "...........kktlk",
    "..........klSttk",
    "..........kkStkk",
    ".........kbSkklk",
    "...kk...kbSk.kk.",
    "..keCk.kbSk.....",
    ".keeekkbSk......",
    ".keeeeBSkkkk....",
    "..keeewSeeek....",
    ".kCeewwweeenk...",
    "keeemmwweeenk...",
    "keeeemmkkkkk....",
    "keyeeennk.......",
    ".kennnnk........",
    "..kkkkk.........",
];

const SYNTH: Sprite16 = [
    "................",
    "kkkkkkkkkkkkkkkk",
    "kcccccccccccccuk",
    "kuykokzzzzkpkjuk",
    "kuukukzjjzkukuUk",
    "kuuuuuuuuuuuuuUk",
    "kkkkkkkkkkkkkkkk",
    "kwkkwkwkkwkkwkwk",
    "kwkkwkwkkwkkwkwk",
    "kwwlwwlwwlwwlwlk",
    "kUUUUUUUUUUUUUUk",
    "kkkkkkkkkkkkkkkk",
    "..kmmkk..kkmmk..",
    "...kkmmkkmmkk...",
    "...kkmmkkmmkk...",
    "..kmmkk..kkmmk..",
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

const TOM: Sprite16 = [
    "............kk..",
    "...........kSk..",
    "....kkkkkkkSkk..",
    "..kkwwwwwwtsskk.",
    "..kwwwwwrrwssSk.",
    "..kwwwwwrrwssSk.",
    "..klkkwwwssSkdk.",
    "..kommkkkkkmmRk.",
    "..koolmmmmmlrRk.",
    "..koolooorrlrRk.",
    "..koolooorrlrRk.",
    "..koolooorrlrRk.",
    "..kmmlooorrlmdk.",
    "..kkkmmmmmmmkkk.",
    "..kmkkkkkkkkkdk.",
    "..kkk.......kkk.",
];

const MARACAS: Sprite16 = [
    "...........kkk..",
    "..kkk....kkyyYk.",
    ".kooohk..kswyyYk",
    "kohwoork.kywyyYk",
    "kohoorrk.kyyyyYk",
    "kwwwwwwk.keeeenk",
    "krrrrRRk.kyyYYbk",
    ".krrrRk..kYYYbk.",
    "..krRkkk..kYbk..",
    "...kkbtk.kStkk..",
    "....kkbtkStk....",
    ".....kkbStk.....",
    "......kStbk.....",
    ".....kStkkbk....",
    "....kStk..kbk...",
    "....kkk...kkk...",
];

const BASS_SYNTH: Sprite16 = [
    "................",
    "...kkkkkkkkkk...",
    "..kCCCCCCCCCek..",
    "..kewkewkewkek..",
    "..kewwewwewwek..",
    ".keeeeeeeeeeenk.",
    ".keyerererereyk.",
    ".keeeeeeeeeeenk.",
    "keeeeeeeeeeeeenk",
    "kwkwkwwkwkwkwwkk",
    "kwkwkwwkwkwkwwkk",
    "kwwwlwwwlwwwlwlk",
    "kwwwlwwwlwwwlwlk",
    "knnnnnnnnnnnnnnk",
    ".kkkkkkkkkkkkkk.",
    "................",
];

const KEYTAR: Sprite16 = [
    ".............kk.",
    "............kPPk",
    "...........kcPPk",
    "..........kclkk.",
    ".........kclkk..",
    "....kkk.kclUk...",
    "...kccckclUk....",
    "..kcyucckkkk....",
    ".kcuuouuwwkUk...",
    ".kcyuuuwkkwUk...",
    "kcuouuwwkwwUk...",
    "kcuuuwkkwwUk....",
    "kuuuwwkwwUk.....",
    ".kuuwwwwUk......",
    "..kUUUUUk.......",
    "...kkkkk........",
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
    KICK, SNARE, HAT, WOODBLOCK, PLAY, STOP, TURTLE, HARE, UNDO, BROOM, YES, NO, NOTE, BACKPACK,
    KNOB, EXIT, BASS, SYNTH, LANTERN, TOM, MARACAS, BASS_SYNTH, KEYTAR, EDIT, HOME, SPEAKER, GEAR,
];
pub const ICON_COLUMNS: usize = SPRITES.len();

pub fn sheet() -> PixelSheet {
    build_sheet(
        &SPRITES.map(|sprite| soft_outline(&symbols(&sprite))),
        ICON_COLUMNS,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_sheet_is_valid() {
        let sheet = sheet();
        assert_eq!((sheet.width, sheet.height), (432, 16));
    }

    #[test]
    fn enum_order_matches_the_sheet() {
        assert_eq!(SPRITES[Icon::Woodblock.index()], WOODBLOCK);
        assert_eq!(SPRITES[Icon::Hare.index()], HARE);
        assert_eq!(SPRITES[Icon::Backpack.index()], BACKPACK);
        assert_eq!(*Icon::Exit.pixels(), EXIT);
        assert_eq!(*Icon::Lantern.pixels(), LANTERN);
        assert_eq!(*Icon::Keytar.pixels(), KEYTAR);
        assert_eq!(*Icon::Edit.pixels(), EDIT);
        assert_eq!(*Icon::Speaker.pixels(), SPEAKER);
        assert_eq!(*Icon::Gear.pixels(), GEAR);
    }
}
