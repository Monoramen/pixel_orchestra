//! Нарисованные вручную части музыканта. Символы красок — в `Dye::of`, свет на масках только сверху:
//! сторону света добавляет `light`. Вид сбоку нарисован лицом вправо.

use super::canvas::Mask;

/// Лицо без волос.
pub const FACE_FRONT: Mask = &[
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

pub const FACE_SIDE: Mask = &[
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

pub const HAIR_FRONT: Mask = &[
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

pub const HAIR_SIDE: Mask = &[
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

pub const HAIR_BACK: Mask = &[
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

pub const CURLS_FRONT: Mask = &[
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

pub const CURLS_SIDE: Mask = &[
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

pub const CURLS_BACK: Mask = &[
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

/// Длинные пряди под причёской, ряды от ушей вниз.
pub const LOCKS_FRONT: Mask = &[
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

pub const LOCKS_SIDE: Mask = &[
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

pub const LOCKS_BACK: Mask = &[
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

/// Рубаха с ремнём сумки и поясом.
pub const TORSO_FRONT: Mask = &[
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

pub const TORSO_SIDE: Mask = &[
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

pub const TORSO_BACK: Mask = &[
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

/// Подол позади ног, если смотреть спереди.
pub const CAPE_FRONT: Mask = &[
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

/// Плащ сбоку: край у спины, подол уходит назад.
pub const CAPE_SIDE: Mask = &[
    "....hggg", "...hhggg", "...hhgfg", "..hhggfg", "..hhggfg", "..hhgffg", ".hhggfgg", ".hhggfgg",
    ".hhgffgg", ".hggfggf", "hhggfggf", "hggffgff", "hggfggfe", "ggf.gfe.", "gf...e..",
];

pub const CAPE_BACK: Mask = &[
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
