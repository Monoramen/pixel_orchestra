//! Живность: белка, ёж, лиса, зуёк и другие. Все смотрят вправо, влево их поворачивает `flip_x`.
//! Цвета приглушённые: ярче всего в мире источники.

use super::pixels::{PixelSheet, SPRITE_SIZE, Symbols, build_sheet, symbols};

/// Порядок совпадает с рядами листа.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AnimalKind {
    Squirrel,
    Hedgehog,
    Hare,
    Dragonfly,
    Firefly,
    Snail,
    Butterfly,
    Duck,
    Woodpecker,
    Fox,
    Owl,
    /// Зарянка.
    Robin,
    Ladybird,
    /// Малый зуёк, кулик песчаных берегов.
    Plover,
    /// Озёрная чайка.
    Gull,
    Bee,
    Fly,
    Pigeon,
    /// Серая ворона.
    Crow,
    Magpie,
}

/// Кадр животного, место в его ряду.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pose {
    Rest,
    /// Два кадра движения. У тех, кто взлетает от испуга, это взмахи крыльев.
    Step,
    SecondStep,
    /// Испугался: насторожился или спрятался. Светлячок в этом кадре погас.
    Alert,
}

pub const ANIMAL_COLUMNS: usize = 4;

/// Номер кадра в листе.
pub fn frame(kind: AnimalKind, pose: Pose) -> usize {
    kind as usize * ANIMAL_COLUMNS + pose as usize
}

type Rows = &'static [&'static str];

const SQUIRREL: [Rows; ANIMAL_COLUMNS] = [
    &[
        "..........Z.Z.",
        ".&&&......%%%.",
        "&&%%%....&%%k%",
        "&%%%Z....%%%%k",
        "&%%Z.....%%aa.",
        ".%%Z...&%%%a..",
        "..%%Z.&%%%%%b.",
        "..%%Z.%%%%aa..",
        "...%%Z%%%%a...",
        "....ZZ%%%%Z...",
        "......bbZbb...",
    ],
    &[
        "...........Z.Z",
        "..&&&......%%%",
        ".&%%%%...&%%k%",
        "&%%ZZ%%&%%%%%k",
        "&%Z..%%%%%%aa.",
        ".%Z..%%%%%a...",
        ".....Z%Zaab%..",
        "....bb....bb..",
    ],
    &[
        "&&&........Z.Z",
        "%%%&&......%%%",
        ".Z%%%&&&&%%%k%",
        "..ZZ%%%%%%%%%k",
        "....%%%%%%%aa.",
        "...%%Zaaaa%%..",
        "..bb.......bb.",
    ],
    &[
        ".&&&......Z.Z.",
        "&&%%%.....%%%.",
        "&%%%Z....&%k%%",
        "&%%Z.....%%%%k",
        ".%%Z.....%%aa.",
        "..%%Z...&%%a..",
        "..%%Z..&%%%%b.",
        "...%%Z.%%%aa..",
        "...%%ZZ%%%a...",
        "....ZZ%%%%a...",
        "......%%%%Z...",
        "......bbZbb...",
    ],
];

const HEDGEHOG: [Rows; ANIMAL_COLUMNS] = [
    &[
        "....t.t.t.....",
        "..tBbBtBbt....",
        ".tBbBbBbBbt...",
        "tBbtBbtBbBhh..",
        "BbBbBbBbBhkhh.",
        "BBbBbBbBbhhhhk",
        ".BBBBBBBHhhh..",
        "..bb....bb....",
    ],
    &[
        "....t.t.t.....",
        "..tBbBtBbt....",
        ".tBbBbBbBbt...",
        "tBbtBbtBbBhh..",
        "BbBbBbBbBhkhh.",
        "BBbBbBbBbhhhhk",
        ".BBBBBBBHhhh..",
        "...bb....bb...",
    ],
    &[
        "....t.t.t.....",
        "..tBbBtBbt....",
        ".tBbBbBbBbt...",
        "tBbtBbtBbBhh..",
        "BbBbBbBbBhkhh.",
        "BBbBbBbBbhhhhk",
        ".BBBBBBBHhhh..",
        ".bb....bb.....",
    ],
    &[
        "...t.t.t...",
        ".t.BtBbB.t.",
        "..BbBbBtB..",
        "tBbtBbBbBbt",
        ".BBbBtBbBB.",
        "tBbBbBbBbBt",
        ".zBBbBbBBz.",
        "..zBBBBBz..",
    ],
];

const HARE: [Rows; ANIMAL_COLUMNS] = [
    &[
        "......bt.bt.",
        "......bt.bt.",
        "......bh.bh.",
        "......bhbh..",
        "......tttt..",
        ".....ttttkt.",
        ".....tttttta",
        "....bttttaa.",
        "...bttttta..",
        "..bttttttt..",
        ".btttttatt..",
        "abttbtttat..",
        "aabbbtttbtt.",
    ],
    &[
        ".....bbtt.....",
        "......bhtt....",
        "........ttttt.",
        "..bttttttttkt.",
        ".bttttttttttta",
        "abttttttttaa..",
        "abbttttttt....",
        "..bbb...btt...",
        ".bbb.....btt..",
    ],
    &[
        "....bbtt......",
        ".....bhtttt...",
        "..btttttttkt..",
        "abttttttttttta",
        "abtttttttaa...",
        ".bbttttattt...",
        ".bb.......tt..",
        "bb.........tt.",
    ],
    &[
        "......bt.bt.",
        "......bt.bt.",
        "......bh.bh.",
        "......bh.bh.",
        "......bhbh..",
        "......tttt..",
        ".....ttttkt.",
        ".....tttttta",
        "......tttaa.",
        ".....bttta..",
        "....btttta..",
        "....bttttat.",
        "...bttttat..",
        "..abtttttt..",
        "..abbbttbtt.",
    ],
];

const DRAGONFLY: [Rows; ANIMAL_COLUMNS] = [
    &[
        "..CCO.CCO.......",
        "...lCO.lCO......",
        "....lCOCCO.nn...",
        "UuUnUuUMMMMNkN..",
        "......lCOCO.....",
        ".....lCOlC......",
    ],
    &[
        "...C...C........",
        "...CO..CO.......",
        "....CO..CO......",
        "....lCO.CO......",
        ".....lCOCO.nn...",
        "UuUnUuUMMMMNkN..",
        "......lCOCl.....",
        ".....COCl.......",
    ],
    &[
        "...........nn...",
        "UuUnUuUMMMMNkN..",
        "....lCOCCO......",
        "...lCO.lCO......",
        "..CCO.CCO.......",
    ],
    &[
        "...C...C........",
        "...CO..CO.......",
        "....CO..CO......",
        "....lCO.CO......",
        ".....lCOCO.nn...",
        "UuUnUuUMMMMNkN..",
        "......lCOCl.....",
        ".....COCl.......",
    ],
];

const FIREFLY: [Rows; ANIMAL_COLUMNS] = [
    &[".y.", "ysy", ".y."],
    &[".Y.", "YyY", ".Y."],
    &["...", ".Y.", "..."],
    &["...", ".b.", "..."],
];

const SNAIL: [Rows; ANIMAL_COLUMNS] = [
    &[
        "...bttt....l.l",
        "..btSSStb..l.l",
        ".btSbbbSt..ll.",
        ".bSbttSbt.all.",
        ".btSbbStballl.",
        "..bttttballl..",
        ".illllllllli..",
    ],
    &[
        "...bttt...l..l",
        "..btSSStb..l.l",
        ".btSbbbSt..ll.",
        ".bSbttSbt.all.",
        ".btSbbStballl.",
        "..bttttballl..",
        "iilllllllli...",
    ],
    &[
        "...bttt....l.l",
        "..btSSStb..l.l",
        ".btSbbbSt..ll.",
        ".bSbttSbt.all.",
        ".btSbbStballl.",
        "..bttttballl..",
        "..illlllllllii",
    ],
    &[
        "...bttt....",
        "..btSSStb..",
        ".btSbbbSt..",
        ".bSbttSbt..",
        ".btSbbStb..",
        "..bttttbB..",
        "...illlli..",
    ],
];

const BUTTERFLY: [Rows; ANIMAL_COLUMNS] = [
    &[
        "k.......k",
        "%%&.k.&%%",
        "%M%&k&%M%",
        "%%%%k%%%%",
        ".Z%%k%%Z.",
        ".%MZkZM%.",
        "..Z...Z..",
    ],
    &[
        "..k...k..",
        "..%&k&%..",
        "..M%k%M..",
        "..%%k%%..",
        "..Z%k%Z..",
        "..MZkZM..",
        "...Z.Z...",
    ],
    &[
        "k.......k",
        "%%&.k.&%%",
        "%M%&k&%M%",
        "%%%%k%%%%",
        ".Z%%k%%Z.",
        ".%MZkZM%.",
        "..Z...Z..",
    ],
    &[
        "...k.k...",
        "...&k&...",
        "...%k%...",
        "...%k%...",
        "...ZkZ...",
        "....k....",
    ],
];

const DUCK: [Rows; ANIMAL_COLUMNS] = [
    &[
        "..........VV...",
        ".........VWVV..",
        ".........VVkVSS",
        ".........VVVVS.",
        "K........aaaa..",
        "Kli.iilliBbbb..",
        ".llliixxiibbbB.",
        "..lliiiiiibbB..",
        "...liiiiiiiB...",
        "NN.NNNNNNNN.NN.",
    ],
    &[
        "..........VV...",
        ".........VWVV..",
        ".........VVkVSS",
        ".........VVVVS.",
        "K........aaaa..",
        "Kli.iilliBbbb..",
        ".llliixxiibbbB.",
        "..lliiiiiibbB..",
        "...liiiiiiiB...",
        ".NNNNN.NNNNNN..",
    ],
    &[
        "..........VV...",
        ".........VWVV..",
        ".........VVkVSS",
        ".........VVVVS.",
        "K........aaaa..",
        "Kli.iilliBbbb..",
        ".llliixxiibbbB.",
        "..lliiiiiibbB..",
        "...liiiiiiiB...",
        "NNN.NNNNN.NNNN.",
    ],
    &[
        "..........VV...",
        ".........VWVVSS",
        ".........VVkVS.",
        ".........VVVV..",
        "K..ll....VVVV..",
        "Klillll..aaaa..",
        ".llliilliibbbB.",
        "..lliixxiibbB..",
        "...liiiiiiiB...",
        ".NNNNNNNNNNNNN.",
    ],
];

/// Держится за ствол, который справа от него.
const WOODPECKER: [Rows; ANIMAL_COLUMNS] = [
    &[
        "...%%K....",
        "..%KKKK...",
        "..Kwwkwxxx",
        ".KKwwwKx..",
        ".KwKaaa...",
        "KKwwaaab..",
        "KwwKaaa.b.",
        "KKwKaaa...",
        "KwKKaaab..",
        "KKwK&&..b.",
        ".KKK%&....",
        ".KK.......",
        ".K........",
    ],
    &[
        "...%%K....",
        "..%KKKK...",
        "..Kwwkwxxx",
        ".KKwwwKx..",
        ".KwKaaa...",
        "KKwwaaab..",
        "KwwKaaa.b.",
        "KKwKaaa...",
        "KwKKaaab..",
        "KKwK&&..b.",
        ".KKK%&....",
        ".KK.......",
        ".K........",
    ],
    &[
        "....%%K...",
        "...%KKKK..",
        "...Kwwkwxx",
        "..KKwwwKx.",
        ".KwKaaa...",
        "KKwwaaab..",
        "KwwKaaa.b.",
        "KKwKaaa...",
        "KwKKaaab..",
        "KKwK&&..b.",
        ".KKK%&....",
        ".KK.......",
        ".K........",
    ],
    &[
        "....K%%...",
        "...KKKK%..",
        "xxxwkwwK..",
        "..xKwwwKK.",
        ".KwKaaa...",
        "KKwwaaab..",
        "KwwKaaa.b.",
        "KKwKaaa...",
        "KwKKaaab..",
        "KKwK&&..b.",
        ".KKK%&....",
        ".KK.......",
        ".K........",
    ],
];

const FOX: [Rows; ANIMAL_COLUMNS] = [
    &[
        "...........Z..Z.",
        "...........%Z.%Z",
        "...........%%%%.",
        "...........%%k%.",
        ".&&&......%%%%ak",
        "&%%%%&&&&%%%aaa.",
        "a%%%%%%%%%%%a...",
        "aaZ%%%%%%%%aa...",
        ".a.%%%%%%%%a....",
        "...%Z....%Z.....",
        "...%Z....%Z.....",
        "...BB....BB.....",
    ],
    &[
        "...........Z..Z.",
        "...........%Z.%Z",
        "...........%%%%.",
        "...........%%k%.",
        ".&&&......%%%%ak",
        "&%%%%&&&&%%%aaa.",
        "a%%%%%%%%%%%a...",
        "aaZ%%%%%%%%aa...",
        ".a.%%%%%%%%a....",
        "..%Z......%Z....",
        ".%Z........%Z...",
        ".B..........B...",
    ],
    &[
        "...........Z..Z.",
        "...........%Z.%Z",
        "...........%%%%.",
        "...........%%k%.",
        ".&&&......%%%%ak",
        "&%%%%&&&&%%%aaa.",
        "a%%%%%%%%%%%a...",
        "aaZ%%%%%%%%aa...",
        ".a.%%%%%%%%a....",
        "....%Z..%Z......",
        ".....%Z%Z.......",
        ".....BBB........",
    ],
    &[
        "......Z..Z...",
        "......%Z.%Z..",
        "......%%%%...",
        "......%%k%...",
        "......%%%%ak.",
        "......%%aaa..",
        ".....%%aa....",
        "....%%%aa....",
        "...%%%%aa....",
        "...%%%%%a....",
        "&%.%%%%%a....",
        "a%%%%Z%%a....",
        ".aa%%%B.BB...",
    ],
];

/// Сидит на суку. Днём спит, в последнем кадре глаза открыты.
const OWL: [Rows; ANIMAL_COLUMNS] = [
    &[
        "..B......B..",
        "..bB....Bb..",
        "..bbbbbbbb..",
        ".bttttttttb.",
        ".bSSSttSSSb.",
        ".bBBBttBBBb.",
        ".bbtSkkStbb.",
        "BbtSbSSbStbB",
        "BbSbSbSbSSbB",
        "BbtSbSSbStbB",
        ".BbtSbSbtbB.",
        "..BbtSStbB..",
        "tbbSZbbZSbbt",
        ".BBbBBBBbBB.",
    ],
    &[
        "..B......B..",
        "..bB....Bb..",
        "..bbbbbbbb..",
        ".bttttttttb.",
        ".bSSSttSSSb.",
        ".bIkIttIkIb.",
        ".bbtSkkStbb.",
        "BbtSbSSbStbB",
        "BbSbSbSbSSbB",
        "BbtSbSSbStbB",
        ".BbtSbSbtbB.",
        "..BbtSStbB..",
        "tbbSZbbZSbbt",
        ".BBbBBBBbBB.",
    ],
    &[
        "..B......B..",
        "..bB....Bb..",
        "..bbbbbbbb..",
        ".bttttttttb.",
        ".bSSSttSSSb.",
        ".bBBBttBBBb.",
        ".bbtSkkStbb.",
        "BbtSbSSbStbB",
        "BbSbSbSbSSbB",
        "BbtSbSSbStbB",
        ".BbtSbSbtbB.",
        "..BbtSStbB..",
        "tbbSZbbZSbbt",
        ".BBbBBBBbBB.",
    ],
    &[
        "..B......B..",
        "..bB....Bb..",
        "..bbbbbbbb..",
        ".bttttttttb.",
        ".bIIIttIIIb.",
        ".bIkIttIkIb.",
        ".bbtSkkStbb.",
        "BbtSbSSbStbB",
        "BbSbSbSbSSbB",
        "BbtSbSSbStbB",
        ".BbtSbSbtbB.",
        "..BbtSStbB..",
        "tbbSZbbZSbbt",
        ".BBbBBBBbBB.",
    ],
];

/// У птиц и божьей коровки средние кадры — полёт, а последний — шаг по земле.
const ROBIN: [Rows; ANIMAL_COLUMNS] = [
    &[
        "....bbb..",
        "...bbkbK.",
        "...b&&&..",
        "..bb&&&..",
        ".bbbZ&a..",
        "bBb.aaa..",
        "B...K.K..",
    ],
    &[
        ".bb.......",
        ".tbb.bbb..",
        "..tbbbkbK.",
        "..bbb&&&..",
        "bbbbZ&&...",
        "B..aaa....",
    ],
    &[
        "....bbb..",
        "..bbbkbK.",
        "bbbtb&&&.",
        "B.bbtZ&..",
        "..tbba...",
        "..bb.....",
    ],
    &[
        "......bbb.",
        "B....bbkbK",
        "bb..bb&&&.",
        ".bbbbZ&&..",
        "..bbaaa...",
        "....K.K...",
    ],
];

const LADYBIRD: [Rows; ANIMAL_COLUMNS] = [
    &["..ZZ..", ".%k%%.", "%%%k%k", "k%k%%k", ".k..k."],
    &["il..li", ".ilil.", ".%kZ%.", "%%.%%k", ".kkkk."],
    &["......", ".%..%.", "ilKKli", ".lKKl.", "..kk.."],
    &["..ZZ..", ".%k%%.", "%%%k%k", "k%k%%k", "..kk.."],
];

const PLOVER: [Rows; ANIMAL_COLUMNS] = [
    &[
        ".....7tt..",
        "....7aKkt.",
        "....tkkkaK",
        "...7taaa..",
        "..77tKKa..",
        "B777ttaa..",
        ".B77taaa..",
        "....aaa...",
        "....S.S...",
        "....S.S...",
    ],
    &[
        ".....7tt..",
        "....7aKkt.",
        "....tkkkaK",
        "...7taaa..",
        "..77tKKa..",
        "B777ttaa..",
        ".B77taaa..",
        "....aaa...",
        "...S...S..",
        "..S.....S.",
    ],
    &[
        ".....7tt..",
        "....7aKkt.",
        "....tkkkaK",
        "...7taaa..",
        "..77tKKa..",
        "B777ttaa..",
        ".B77taaa..",
        "....aaa...",
        ".....SS...",
        "....S.S...",
    ],
    &[
        "......7tt..",
        ".....7aKkt.",
        ".....tkkkaK",
        ".....taaa..",
        "....7tKKa..",
        "...77taaa..",
        "..777taa...",
        "BB77taa....",
        ".....SS....",
        ".....SS....",
    ],
];

const GULL: [Rows; ANIMAL_COLUMNS] = [
    &[
        ".........BBB..",
        "........BBkBZZ",
        "........aBBB..",
        ".......aaaa...",
        ".....iiiaaa...",
        "KK.xiiiiiaaa..",
        ".KKKxiiiiaaa..",
        "...aaaaaaaa...",
        ".....aaaaa....",
        "......Z.Z.....",
        "......Z.Z.....",
    ],
    &[
        "K.......KK......",
        "KKi....ixK......",
        ".xii..iix.......",
        "..xiiiii..BBB...",
        "...xiiiiaBBkBZZ.",
        "aaaaiiiaaaBB....",
        "..aaaaaaaa......",
        "....aaaa........",
    ],
    &[
        "..........BBB...",
        "aaaaiiiiaBBkBZZ.",
        "..aaiiiiaaBB....",
        "...xiiiiaaa.....",
        "..xiiiiaa.......",
        ".xiix.iix.......",
        "KKi....xK.......",
        "K.......K.......",
    ],
    &[
        ".........BBB..",
        "........BBkBZZ",
        "........aBBB..",
        ".......aaaa...",
        ".....iiiaaa...",
        "KK.xiiiiiaaa..",
        ".KKKxiiiiaaa..",
        "...aaaaaaaa...",
        ".....aaaaa....",
        ".....Z...Z....",
        "....Z.....Z...",
    ],
];

const BEE: [Rows; ANIMAL_COLUMNS] = [
    &["..CC..", "...CO.", "YByBYk", ".YBYy."],
    &["..CC..", "...CO.", "YByBYk", ".YBYy."],
    &["......", "YByBYk", "CCBYy.", ".CC..."],
    &["..CC..", "...CO.", "YByBYk", ".YBYy."],
];

const FLY: [Rows; ANIMAL_COLUMNS] = [
    &["l.l.", "KzKr", ".KK."],
    &["l.l.", "KzKr", ".KK."],
    &["....", "KzKr", "llK."],
    &["l.l.", "KzKr", ".KK."],
];

/// Голубь ходит по земле, а от героя взлетает: кадры в том же порядке, что у зарянки.
const PIGEON: [Rows; ANIMAL_COLUMNS] = [
    &[
        "........++..",
        ".......+Y+K.",
        ".......nen..",
        ".....*##P*..",
        "..*$###$$...",
        "==+*$$$$*...",
        "....$##$....",
        ".....&.&....",
    ],
    &[
        ".#*.........",
        ".*#*.....++.",
        "..*#*...+Y+K",
        "=+*$$$$nen..",
        "==..$##$P...",
        "......##....",
    ],
    &[
        ".........++.",
        "........+Y+K",
        "=+*$$$$nen..",
        "==.*##$$P...",
        "..*#*.##....",
        ".*#.........",
    ],
    &[
        ".........++.",
        "........+Y+K",
        "........nen.",
        ".....*##P*..",
        "..*$###$$...",
        "==+*$$$$*...",
        "....$##$....",
        "....&...&...",
    ],
];

/// Серая ворона: тело пепельное, голова, крылья и хвост чёрные.
const CROW: [Rows; ANIMAL_COLUMNS] = [
    &[
        ".........zz...",
        "........zmzzKK",
        "........zzzK..",
        ".......xzzz...",
        ".....iiizzi...",
        "...zKKiiiii...",
        "..zKKKKiix....",
        ".kzKKzxxx.....",
        "kk....K.K.....",
    ],
    &[
        ".zK...........",
        ".zKK......zz..",
        "..zKK....zmzzK",
        "...zKKiiizzz..",
        "kkzzxiiiizz...",
        "kk...xxii.....",
    ],
    &[
        "..........zz..",
        ".........zmzzK",
        "kkzzKKiiizzz..",
        "kk.zKKiiizz...",
        "..zKK.xii.....",
        ".zK...........",
    ],
    &[
        ".........zz...",
        "........zmzzKK",
        "........zzzK..",
        "........zzz...",
        ".......xzzz...",
        ".....iiizzi...",
        "...zKKiiiii...",
        "..zKKKKiix....",
        ".kzKKzxxx.....",
        "kk....K.K.....",
    ],
];

const MAGPIE: [Rows; ANIMAL_COLUMNS] = [
    &[
        "...........zz..",
        "..........zmzKK",
        "..........zzz..",
        ".......aazzz...",
        ".....zwwazzz...",
        "...nUzzUaaa....",
        ".nUUzz.aaa.....",
        "nUU.....K.K....",
    ],
    &[
        ".....az........",
        ".....waz...zz..",
        "......waz.zmzKK",
        "nUUUzzzwazzz...",
        ".nUUUzzaaaz....",
        "........aa.....",
    ],
    &[
        "...........zz..",
        "..........zmzKK",
        "nUUUzzzwazzz...",
        ".nUUUzwaaaz....",
        "......wz.a.....",
        ".....az........",
    ],
    &[
        "...........zz..",
        "..........zmzKK",
        "..........zzz..",
        "nU........zz...",
        ".nUU...aazzz...",
        "..nUUzwwazzz...",
        "....zzzUaaa....",
        ".......aaa.....",
        "........K.K....",
    ],
];

const ANIMALS: [[Rows; ANIMAL_COLUMNS]; 20] = [
    SQUIRREL, HEDGEHOG, HARE, DRAGONFLY, FIREFLY, SNAIL, BUTTERFLY, DUCK, WOODPECKER, FOX, OWL,
    ROBIN, LADYBIRD, PLOVER, GULL, BEE, FLY, PIGEON, CROW, MAGPIE,
];

pub fn sheet() -> PixelSheet {
    let sprites: Vec<_> = ANIMALS.iter().flatten().map(|rows| framed(rows)).collect();
    build_sheet(&sprites, ANIMAL_COLUMNS)
}

/// Ставит рисунок на нижний край квадрата 16×16 посередине.
fn framed(rows: &[&str]) -> Symbols {
    let empty = ".".repeat(SPRITE_SIZE);
    let left = (SPRITE_SIZE - rows[0].len()) / 2;
    let mut frame = symbols(&vec![empty.as_str(); SPRITE_SIZE - rows.len()]);
    frame.extend(rows.iter().map(|row| {
        format!("{:.<SPRITE_SIZE$}", ".".repeat(left) + row)
            .chars()
            .collect::<Vec<_>>()
    }));
    frame
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_frame_is_drawn_and_stands_on_the_floor() {
        let sheet = sheet();
        assert_eq!((sheet.width, sheet.height), (64, 320));
        let last = frame(AnimalKind::Magpie, Pose::Alert);
        assert_eq!(last + 1, ANIMALS.len() * ANIMAL_COLUMNS);
        for rows in ANIMALS.iter().flatten() {
            let sprite = framed(rows);
            assert!(
                rows.iter().all(|row| row.len() == rows[0].len()),
                "{rows:?}"
            );
            // Погасший светлячок — одна точка посередине.
            let bottom = SPRITE_SIZE - if rows.len() == 3 { 2 } else { 1 };
            assert!(
                sprite[bottom].iter().any(|symbol| *symbol != '.'),
                "{rows:?}"
            );
        }
    }
}
