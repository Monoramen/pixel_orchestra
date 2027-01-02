//! Нарисованные вручную части музыканта. Символы красок — в `Dye::of`, свет на масках только сверху:
//! сторону света добавляет `light`. Повороты нарисованы лицом вправо.

use super::{
    canvas::Mask,
    look::{Sides, Visage},
};

/// Лицо анфас, вполоборота и сбоку.
pub const FACES: [Visage; 3] = [
    Visage {
        mask: FACE_FRONT,
        eyes: &[3, 8],
        wide: 2,
        row: 3,
        mouth: Some(5),
    },
    Visage {
        mask: FACE_HALF,
        eyes: &[5, 9],
        wide: 2,
        row: 3,
        mouth: Some(7),
    },
    Visage {
        mask: FACE_SIDE,
        eyes: &[6],
        wide: 2,
        row: 3,
        mouth: None,
    },
];
pub const HAIR: Sides = Sides {
    front: HAIR_FRONT,
    half_front: HAIR_HALF_FRONT,
    side: HAIR_SIDE,
    half_back: HAIR_HALF_BACK,
    back: HAIR_BACK,
    left: [7, 6, 6, 6, 7],
};
pub const CURLS: Sides = Sides {
    front: CURLS_FRONT,
    half_front: CURLS_HALF_FRONT,
    side: CURLS_SIDE,
    half_back: CURLS_HALF_BACK,
    back: CURLS_BACK,
    left: [7, 6, 6, 6, 7],
};
/// Каре и мягкий берет. Светлые лепестки и медная серединка у виска.
pub const BERET: Sides = Sides {
    left: [6, 5, 5, 5, 6],
    front: &[
        "........ff..........",
        ".....ggghhgggg......",
        "...ghhhhhggggggg....",
        "..ghhhhggggggggggf..",
        ".ghhhgggggggggggfff.",
        ".ggggxggggggffffff..",
        ".ffgxGxgfffffeee22..",
        "..fffxfeee23344332..",
        "..223443332..23332..",
        "..23432..2.....232..",
        ".23432.........2322.",
        ".23332.........2322.",
        ".23332.........2332.",
        ".123332.......23321.",
        "..12332.......2321..",
        "...121.........21...",
    ],
    half_front: &[
        ".........ff.........",
        ".....ggghhhggg......",
        "...ghhhhhhgggggg....",
        "..ghhhhggggggggggf..",
        ".ghhhggggggggggffff.",
        ".gggggggxggggffffff.",
        ".ffggggxGxffffeee22.",
        "..ffffefxe334443332.",
        "..2233443322..23332.",
        "..23443332......232.",
        ".23343332........22.",
        ".23343332........22.",
        ".22333332........22.",
        ".12333322.......21..",
        "..122322........1...",
        "...1121.............",
    ],
    side: &[
        "........ff..........",
        ".....ggghhggg.......",
        "...ghhhhhgggggg.....",
        "..ghhhhgggggggggf...",
        ".ghhhgggggggggggff..",
        ".gggggggggxgggfffff.",
        ".ffggggggxGxffeee22.",
        "..ffgggfffxee344332.",
        "..22fffee334433332..",
        "..233343343332..2...",
        ".233344333332.......",
        ".23334333232........",
        ".223333332.2........",
        ".123333322..........",
        "..12233221..........",
        "...12112............",
    ],
    half_back: &[
        "........ff..........",
        ".....ggghhggg.......",
        "...ghhhhhgggggg.....",
        "..ghhhhgggggggggf...",
        ".ghhhgggggggggggff..",
        ".ggggggggggggggxff..",
        ".fggggggggggffxGxf..",
        "..ffgggggffffffx22..",
        "..22ffffffee333332..",
        "..2332344433332332..",
        ".23333443333233222..",
        ".2332433333233322...",
        ".2233433233333322...",
        ".1233332233323221...",
        "..12232233223221....",
        "...121221122121.....",
    ],
    back: &[
        ".........ff.........",
        ".....gggghhgggg.....",
        "...ghhhhhgggggggf...",
        "..ghhhhggggggggggf..",
        ".ghhhgggggggggggggf.",
        ".gggggggggggggggfff.",
        ".fggggggggggggfffff.",
        "..fffggggggffffff2..",
        "..222ffffffffee332..",
        "..2332344443332332..",
        ".233334433332333332.",
        ".233243333323333232.",
        ".223343323333323322.",
        ".123333223332333321.",
        "..1223223322322321..",
        "...12122112212121...",
    ],
};
/// Длинные пряди под причёской, ряды от ушей вниз.
pub const LOCKS: Sides = Sides {
    front: LOCKS_FRONT,
    half_front: LOCKS_HALF_FRONT,
    side: LOCKS_SIDE,
    half_back: LOCKS_HALF_BACK,
    back: LOCKS_BACK,
    left: [6, 5, 6, 7, 8],
};
/// Рубаха с ремнём сумки и поясом.
pub const TORSO: Sides = Sides {
    front: TORSO_FRONT,
    half_front: TORSO_HALF_FRONT,
    side: TORSO_SIDE,
    half_back: TORSO_HALF_BACK,
    back: TORSO_BACK,
    left: [11, 11, 12, 11, 11],
};
/// Плащ. Спереди виден только подол позади ног, сбоку — край у спины.
pub const CAPE: Sides = Sides {
    front: CAPE_FRONT,
    half_front: CAPE_HALF_FRONT,
    side: CAPE_SIDE,
    half_back: CAPE_HALF_BACK,
    back: CAPE_BACK,
    left: [9, 7, 7, 7, 9],
};

const FACE_FRONT: Mask = &[
    ".ccccccccccc.",
    "ccccccccccccc",
    "ccc22ccc22ccc",
    "cdckkccckkcdc",
    "cddxkcccxkddc",
    "cddokcccokddc",
    ".cddcdccddcc.",
    ".bccccccccbb.",
    "..bccaaaccb..",
    "...bbcccbb...",
];

const FACE_SIDE: Mask = &[
    "cccccccccc",
    "cccccccccd",
    "cccccc22cd",
    "cccccckkcd",
    "cbbcccxkcd",
    "cbacccokcd",
    "bccccddcc.",
    "bbcccdccc.",
    ".bbccccaa.",
    "...bbccc..",
];

const HAIR_FRONT: Mask = &[
    ".......3...33......",
    "...33.343.343..3...",
    "...34433443443332..",
    ".3.344443443343232.",
    ".23344443344333322.",
    ".233444333344333322",
    "223344333333433332.",
    "1223433333333333322",
    "122332.2332.232322.",
    "12.232..232..2.3221",
    ".1.12....2.....221.",
    ".112...........211.",
    "..12...........21..",
    "...1...........1...",
];

const HAIR_SIDE: Mask = &[
    ".......33..3......",
    "...3..3443343.....",
    "...3334443443432..",
    ".3.344443344333232",
    ".2334444334433332.",
    ".23344433334433332",
    ".223433333333332.2",
    "2223333323332332..",
    ".222333222332.23..",
    "2.222332.122...2..",
    ".1.2233...1.......",
    "..1222............",
    ".1.122............",
    "...1.1............",
];

const HAIR_BACK: Mask = &[
    ".......3...33......",
    "...33.343.343..3...",
    "...34433443443332..",
    ".3.344443443343232.",
    ".23344443344333322.",
    ".23344433334433332.",
    "2233443333334333322",
    "1223433333333333322",
    ".223333333333333221",
    "1223333233332333221",
    "1223332333233323221",
    ".12233223322332221.",
    ".11223223322322221.",
    "..112212232122121..",
    "...12.112211.21....",
    "......1..1..1......",
];

const CURLS_FRONT: Mask = &[
    "......33..333......",
    "...3334433444332...",
    "..3443344334433322.",
    ".344433333333344322",
    ".334332333233334332",
    "3443333443334433322",
    "3433234433234433222",
    "2333233332333323322",
    "3342122232222223322",
    "2332.1.22.1.2.12332",
    "123............2321",
    ".122...........221.",
    "1231...........1221",
    ".12.............21.",
];

const CURLS_SIDE: Mask = &[
    "......33.333......",
    "...333443344332...",
    "..344334433443332.",
    ".34443333333333322",
    ".33433233323344332",
    "344333344333443322",
    "343323443323433222",
    "233323333233323322",
    "33421233321222221.",
    "233322333221.1....",
    "1232223322........",
    ".12322221.........",
    "123211221.........",
    ".1221.1...........",
    "..1...............",
];

const CURLS_BACK: Mask = &[
    "......33..333......",
    "...3334433444332...",
    "..3443344334433322.",
    ".344433333333344322",
    ".334332333233334332",
    "3443333443334433322",
    "3433234433234433222",
    "2333233332333323322",
    "3344212333212334322",
    "2333322332332333221",
    "1233234432334322321",
    ".123233322333232221",
    "1232122332123321221",
    ".12322123322122221.",
    "..121.1221.1221.1..",
];

const LOCKS_FRONT: Mask = &[
    ".33...............33.",
    "2332.............2332",
    "2332.............2322",
    "2332.............2322",
    ".2332...........2322.",
    ".2332...........2321.",
    ".1232...........2321.",
    "..122...........221..",
    "..12.............21..",
];

const LOCKS_SIDE: Mask = &[
    "333332222.",
    "2333332222",
    "2333233222",
    "2332333221",
    "2332332221",
    ".233232221",
    ".233232211",
    ".123223221",
    ".12322321.",
    "..122.221.",
    "..12...1..",
];

const LOCKS_BACK: Mask = &[
    "33333333333333332",
    "23333233333323322",
    "23332333233332322",
    "23332333233332322",
    "23323332333323322",
    ".233233323332332.",
    ".233233233323322.",
    ".123233233233221.",
    ".12322323323222..",
    "..122.2232.221...",
    "..12...22...1....",
];

const TORSO_FRONT: Mask = &[
    "...ccccc...",
    "..wxcccwwv.",
    ".wBxxcwwwwv",
    ".wCBxwwwwwv",
    ".vwCBwwwwvv",
    "..vwwCBwvv.",
    "..BCDHHDCB.",
    "..ABCGGCBA.",
    "..vwwvwwwv.",
    "..uvwvwwvu.",
];

const TORSO_SIDE: Mask = &[
    "...ccc...",
    "..wwwww..",
    ".vwwwwww.",
    ".vwwwwww.",
    ".vvwwwww.",
    "..vwwwwv.",
    "..BCCDDH.",
    "..ABBCCG.",
    "..vwwwwv.",
    "..uvwwvv.",
];

const TORSO_BACK: Mask = &[
    "...wwwww...",
    "..wwwwwwwv.",
    ".vwwwwwwwwv",
    ".vwwwwwwwwv",
    ".vwwwwwwwvv",
    "..vwwwwwvv.",
    "..BCDDDDCB.",
    "..ABCCCCBA.",
    "..vwwvwwwv.",
    "..uvwvwwvu.",
];

/// Короткая накидка на плечах, спереди распахнута.
pub const MANTLE_FRONT: Mask = &[
    "....hh.....hg....",
    "..ghhhg...ghhgg..",
    ".ghhhgg...gghggg.",
    ".ghhggg...ggggggf",
    "ghhggggf.fgggggff",
    "ghggfggf.fggfggff",
    "gggffgf...fgffgfe",
    ".gf.ff.....ff.fe.",
];

pub const MANTLE_SIDE: Mask = &[
    "....hhhg....",
    "...hhhhgg...",
    "..ghhhgggg..",
    ".gghhggggg..",
    ".gghgggfgg..",
    "gggggggfgff.",
    "gfgggfgffgf.",
    "ff.gff.ff.f.",
];

const CAPE_FRONT: Mask = &[
    "..fffffffffff..",
    ".fffffffffffff.",
    ".fffffffffffff.",
    ".fffeffffefffff",
    "ffffeffffefffff",
    "ffeffffffeffeff",
    "ffeffeffffffeff",
    "ffeffeffeffffff",
    "feffffffeffefff",
    "feffffeffffefff",
    "fe.ffeef.ffeeff",
    "e...ee....ee.fe",
];

const CAPE_SIDE: Mask = &[
    "....hggg", "...hhggg", "...hhgfg", "..hhggfg", "..hhggfg", "..hhgffg", ".hhggfgg", ".hhggfgg",
    ".hhgffgg", ".hggfggf", "hhggfggf", "hggffgff", "hggfggfe", "ggf.gfe.", "gf...e..",
];

const CAPE_BACK: Mask = &[
    ".....hhhhhg....",
    "...hhhhhgggg...",
    "..hhhhggggggg..",
    ".hhhgggggggggf.",
    ".hhggggfggggff.",
    ".hhgggffgggggf.",
    "hhggggffggfggff",
    "hhgfgggfggffgff",
    "hhgfgggggggfgff",
    "hggfggfggggfggf",
    "hggffgffgggggff",
    "hggffggfggfggff",
    "hggfgggffgffgff",
    "ggggfggffggffgf",
    "gggf.gg.fgg.fff",
    ".gf...g..g...f.",
];

pub const BOOT_FRONT: Mask = &[".CDCB.", "BBCBBB", "BCDCCB", "AAAAAA"];
pub const BOOT_SIDE: Mask = &["CDCB...", "BCCDC..", "BCCCCDB", "AAAAAAA"];
/// Нога сзади: пятка поднята, носок вниз.
pub const BOOT_RAISED: Mask = &["CDCB..", "CCBB..", "ABCDC.", ".AACC.", "...AA."];

pub const SATCHEL: Mask = &["BCCCCB", "CDDDCB", "CCHHCB", "BCGGCB", "ABCCBA", ".AAAA."];

/// Шарф вокруг шеи.
pub const SCARF_FRONT: Mask = &[
    "..rsssssssr..",
    ".rsttttssssr.",
    "rssttsssrssrr",
    ".rrssssrrsrr.",
    "...rrrrrrr...",
];
pub const SCARF_SIDE: Mask = &[
    "..sssssss..",
    ".sttttsssr.",
    "rsttsssrssr",
    ".rrsssrrsr.",
    "...rrrrr...",
];

/// Кисть руки.
pub const HAND: Mask = &["cd.", "ccb", ".b."];

// Вполоборота: ближний к зрителю бок слева, если персонаж к нему лицом, и справа, если спиной.

const FACE_HALF: Mask = &[
    ".cccccccccc.",
    "cccccccccccd",
    "ccccc22cc22d",
    "bcccckkcckkd",
    "bbccdxkccxkd",
    "bcccdokccokd",
    ".bcccddccdd.",
    ".bbccccccbc.",
    "..bbcccaac..",
    "....bbccb...",
];

/// Щека, которую видно из-за волос со спины.
pub const CHEEK: Mask = &["..cc", ".bcd", ".bcc", ".bcc", "bcc.", "bb.."];

const HAIR_HALF_FRONT: Mask = &[
    ".......3...33......",
    "...33.343.3443.3...",
    "...34433444344333..",
    ".3.344443444334432.",
    ".233444433443443332",
    ".233444333344333332",
    "2233443333334333322",
    "12334333333333333.2",
    "1223332.2332.232.2.",
    "12.22332.2..23..22.",
    ".1.22232....2...22.",
    ".112223.........21.",
    "..12122............",
    "...1.12............",
];

const HAIR_HALF_BACK: Mask = &[
    ".......3...33......",
    "...33.343.343..3...",
    "...34433443443332..",
    ".3.344443443343232.",
    ".23344443344333322.",
    ".23344433334433332.",
    "2233443333334333322",
    "1223433333333333322",
    ".22333333333333322.",
    "12233332333323322..",
    "1223332333233222...",
    ".122333223323321...",
    ".11223332233221....",
    "..1122322321221....",
    "...122.11221.1.....",
    "......1..1.........",
];

const CURLS_HALF_FRONT: Mask = &[
    "......33..333......",
    "...3334433444332...",
    "..3443344334433322.",
    ".344433333333344322",
    ".334332333233334332",
    "3443333443334433322",
    "3433234433234433222",
    "2333233332333323322",
    "33443332122.2.223.2",
    "2333232.2.1.2..1222",
    "1233223.........221",
    ".12332.........221.",
    "123221..........21.",
    ".1221..............",
    "..1................",
];

const CURLS_HALF_BACK: Mask = &[
    "......33..333......",
    "...3334433444332...",
    "..3443344334433322.",
    ".344433333333344322",
    ".334332333233334332",
    "3443333443334433322",
    "3433234433234433222",
    "2333233332333323322",
    "334421233321233432.",
    "23333223323323322..",
    "1233234432334322...",
    ".1232333223332321..",
    "12321223321233221..",
    ".123221233221221...",
    "..121.1221.121.....",
];

const LOCKS_HALF_FRONT: Mask = &[
    ".33.................",
    "2333.............32.",
    "23332............22.",
    "23332............22.",
    "23332............22.",
    ".23322...........21.",
    ".12332...........2..",
    "..1232..............",
    "..1222..............",
    "...12...............",
];

const LOCKS_HALF_BACK: Mask = &[
    "3333333333333332.",
    "2333323333332332.",
    "2333233323333232.",
    "2333233323333232.",
    "2332333233332322.",
    ".233233323332322.",
    ".233233233323321.",
    ".12323323323321..",
    ".1232232332322...",
    "..122.2232.221...",
    "..12...22...1....",
];

const TORSO_HALF_FRONT: Mask = &[
    "....cccc..",
    "..wwxccwv.",
    ".wwBxxcwwv",
    ".wwwCBxwwv",
    ".vwwwCBwwv",
    "..vwwwwBv.",
    "..BCCDHHC.",
    "..ABCCGGB.",
    "..vwwwvwv.",
    "..uvwwvvu.",
];

const TORSO_HALF_BACK: Mask = &[
    "...wwww....",
    "..wwwwwwv..",
    ".vwwwwwwwv.",
    ".vwwwwwwwv.",
    ".vwwwwwwwv.",
    "..vwwwwwv..",
    "..BCDDCCB..",
    "..ABCCCBA..",
    "..vwwvwwv..",
    "..uvwvwvu..",
];

pub const MANTLE_HALF: Mask = &[
    "....hhhh..hhg....",
    "..ghhhhgg.ghhg...",
    ".ghhhhggg.ggggg..",
    ".ghhhgggg.fggggf.",
    "ghhhggggf..ggggff",
    "ghhgggfgf..fgfgf.",
    "gggfgggf...fgfff.",
    ".gf.fg.f....f.f..",
];

const CAPE_HALF_FRONT: Mask = &[
    "...ffffffff...",
    "..fffffffffff.",
    "..ffffffffffff",
    ".gfffeffffffff",
    ".gffefffffefff",
    ".gffefffffefff",
    "ggfeffeffffffe",
    "gfefffeffffefe",
    "gfefffefffeff.",
    "gefffeffffeff.",
    "ge.ffe.fffef..",
    "e...e...e.f...",
];

const CAPE_HALF_BACK: Mask = &[
    "....hhhhhg....",
    "..hhhhhhggg...",
    ".hhhhhgggggg..",
    ".hhhhggggggf..",
    ".hhhggfggggf..",
    "hhhggffggggf..",
    "hhhggfgggfggf.",
    "hhggfggggfggf.",
    "hhggfgggffggf.",
    "hhgggfggfgggf.",
    "hggggfggfggff.",
    "hggfggggfggff.",
    "hgffgggffgff..",
    "ggf.ggff.ffg..",
    "gg..gf...gf...",
    ".g...f........",
];

pub const BOOT_HALF_FRONT: Mask = &["CDCB..", "BCDCB.", "BCCDCB", "ABCCCB", ".AAAAA"];
pub const BOOT_HALF_BACK: Mask = &[".CDCB.", ".BCDCB", "BBCCCB", "ABBBBA", "AAAA.."];
