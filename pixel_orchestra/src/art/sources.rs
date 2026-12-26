//! Источники в мире: те же, что на значках, но с объёмом и на своей опоре.
//! Обводки нет, форму держат свет слева сверху и тень справа. Ярче животных: их надо заметить.
//! Значки из `icons` остаются для сетки, полки и карточек.

use super::{
    icons::Icon,
    palette::TRANSPARENT,
    pixels::{PixelSheet, Symbols, build_sheet},
};

/// Сторона кадра в пикселях. Источник стоит на нижнем крае посередине.
pub const SOURCE_SIZE: usize = 32;

/// Кадр источника, место в его ряду.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Rest,
    /// Звучит: палочки подняты, тарелка отскочила, клавиши и огоньки горят.
    Sing,
    /// Тень на земле, рисуется отдельно: когда источник подпрыгивает, она остаётся.
    Shadow,
}

pub const SOURCE_COLUMNS: usize = 3;

struct Drawing {
    icon: Icon,
    rest: &'static [&'static str],
    /// Какие строки другие, когда источник поёт.
    sing: &'static [(usize, &'static str)],
}

/// Номер кадра в листе. У фонаря его нет: он нарисован вместе с растениями.
pub fn frame(icon: Icon, view: View) -> Option<usize> {
    let row = DRAWINGS.iter().position(|drawing| drawing.icon == icon)?;
    Some(row * SOURCE_COLUMNS + view as usize)
}

/// Бас-барабан на упорах, вполоборота. На ударе кожа расходится кругом.
const KICK: Drawing = Drawing {
    icon: Icon::Kick,
    rest: &[
        "..........hhhhoooooom...",
        "......wwwwllloooooooom..",
        "....wwwooooolllooooooom.",
        "...wwoowwwwwoollooooooom",
        "..woowwwwwwwwwoolwmoooom",
        ".wwowwwwwwwwwwwommoooooo",
        ".wowwwwwwwwwwwwsrmoooooo",
        "wwowwwwwwwwwwwssrmmowmor",
        "wowwwwwwooowwssssrmorrrr",
        "wowwwwwoooorsssssrmrrrrr",
        "wowwwwwooorrsssssrmrrrrr",
        "lowwwwwoorrrssssSrmrrrrd",
        "lowwwwwwrrrssssSSrmrwmrd",
        "llowwwwwssssssSSrmmrrrd.",
        ".lowwwwssssssSSSrmrrrd..",
        ".llowwssssssSSSrmmrRd...",
        "..loossssssSSSrrmRR.....",
        "...lmrrsssSSrrmm........",
        "...mmmmrrrrrmmm.mm......",
        ".mm...mmmmmmm.....m.....",
        "d..................md...",
    ],
    sing: &[
        (5, ".wwowwwSSSSSwwwommoooooo"),
        (6, ".wowwwSwwwwwSwwsrmoooooo"),
        (7, "wwowwSwwwwwwwSssrmmowmor"),
        (8, "wowwSwwwyyywwwSssrmorrrr"),
        (9, "wowwSwwyyyyywwSssrmrrrrr"),
        (10, "wowwSwwyyyyywwSssrmrrrrr"),
        (11, "lowwSwwyyyyywwSsSrmrrrrd"),
        (12, "lowwSwwwyyywwwSSSrmrwmrd"),
        (13, "llowwSwwwwwwwSSSrmmrrrd."),
        (14, ".lowwwSwwwwwSSSSrmrrrd.."),
        (15, ".llowwsSSSSSSSSrmmrRd..."),
    ],
};

/// Напольный том и колотушка.
const TOM: Drawing = Drawing {
    icon: Icon::Tom,
    rest: &[
        "........................",
        "........................",
        "........................",
        "........................",
        "........................",
        ".......wwwllllll....tS..",
        "....wwwwwwwwwwwwmttt....",
        "...wwwwwwwwwwwtttwsm....",
        "..wwwwwooowtttwwssssm...",
        "..wwwwoorrrwwsssssssm...",
        "..wwwwwrrrwsssssssSSm...",
        "..mwwwwwsssssssSSSSmd...",
        "..hmwwwssssssSSSmmmdR...",
        "..hhmddwwwlllllldddRR...",
        "..hhhlodddddddddrmRRR...",
        "..hhhlooooolooorrmRRR...",
        "..hhhlooooolooorrmRRR...",
        "..hhhlooooolooorrmRRR...",
        "..hhhlooooolooorrmRRR...",
        "..hhhlooooolooorrmRRR...",
        "..hhhlooooolooorrmRRR...",
        "..whhlooooolooorrmRRd...",
        "..dwhlooooolooorrmRdd...",
        "...dwlloooolooordddd....",
        "....dddllllmmmmddddm....",
        "....l..ddddddddd...m....",
        "....dz.............dz...",
    ],
    sing: &[
        (0, ".......................S"),
        (1, "......................t."),
        (2, "....................tt.."),
        (3, "...................t...."),
        (4, ".............ooo.tt....."),
        (5, ".......wwwllloort......."),
        (6, "....wwwwwwwwworrmmm....."),
        (7, "...wwwwwSSyyyrrrwwsm...."),
        (8, "..wwwwSSyyyyyyySSsssm..."),
        (9, "..wwwwSyyyyyyyyySsssm..."),
        (10, "..wwwwSSyyyyyyySSsSSm..."),
        (11, "..mwwwwwSSyyySSSSSSmd..."),
    ],
};

/// Малый барабан на треноге, на нём палочки.
const SNARE: Drawing = Drawing {
    icon: Icon::Snare,
    rest: &[
        "........................",
        "........................",
        "........................",
        ".......wwwlllllll....tS.",
        ".St..wwwwwwwwwwwwmttt...",
        "...ttttwwwwwwwwwttwmm...",
        "..wwwwwtttwwwtttsssssm..",
        "..wwwwwwwwttttsssssssm..",
        "..wwwwwwbtwssstbssSSSm..",
        "..mwwwwwwsssssssSSSmmd..",
        "..pmwwwsssssssSSSmmddR..",
        "..ppmddwwwllllllldddRR..",
        "..ppplrddddddddddRRmRR..",
        "..wpplrrrrlrrrlRRRRmRd..",
        "..dwplrrrrlrrrlRRRRmdd..",
        "...dwllrrrlrrrlRRdddd...",
        "....dddlllllmmmddddd....",
        ".......dddddddddd.......",
        "...........ld...........",
        ".........ll.dmm.........",
        ".......ll...d..mm.......",
        ".....ll.....d....mm.....",
        "....d.......d......d....",
    ],
    sing: &[
        (0, "S......................."),
        (1, ".t.....................S"),
        (2, "..tt.................tt."),
        (3, "....t..wwwlllllll..tt..."),
        (4, ".....twwwwwwwwwwwtt....."),
        (5, "...wwwttSSSyySSttwwmm..."),
        (6, "..wwwwSStyyyyybySSsssm.."),
        (7, "..wwwwSyybyyyyyyySsssm.."),
        (8, "..wwwwSSyyyyyyyySSSSSm.."),
        (9, "..mwwwwwSSSyySSSSSSmmd.."),
    ],
};

/// Деревянная коробочка на козлах: в щели темно, сверху лежит колотушка.
const WOODBLOCK: Drawing = Drawing {
    icon: Icon::Woodblock,
    rest: &[
        "........................",
        "........................",
        "....................tt..",
        "........ss......tttt....",
        "....hhhsssYhtttthhhhhp..",
        "...&&&&sYYYt&&&&&&&&R...",
        "..&&&&&&YY&&&&&&&&&RR...",
        "..oooooooooooooooooRR...",
        "..rrrrrrrrrrrrrrrrrRR...",
        "..rrzzzzzzzzzzzzzrrRR...",
        "..rrzzzzzzzzzzzzzrrRR...",
        "..rrooooooooooooorrR....",
        "..RRRRRRRRRRRRRRRRRR....",
        "......tB.........bB.....",
        "......B...........B.....",
        ".....tB...........bB....",
        "....tbbbbbbbbbbbbbb.B...",
        "....tB.............bB...",
        "....B...............B...",
        "...tB...............bB..",
    ],
    sing: &[
        (0, ".....................SSS"),
        (1, "............ss...SSSS..."),
        (2, "...........ssYYSS......."),
        (3, "...........sYYY........."),
        (4, "....hhhhhhhhYYhhhhhhhp.."),
        (5, "...&&&&&&&&&&&&&&&&&R..."),
        (6, "..&&&&&&&&&&&&&&&&&RR..."),
    ],
};

/// Хай-хэт с педалью: закрыт, на ударе верхняя тарелка отскакивает.
const HAT: Drawing = Drawing {
    icon: Icon::Hat,
    rest: &[
        "...........l............",
        "...........l............",
        "...........ld...........",
        "...........ll...........",
        "..........ssyy..........",
        "...ssssyysssyyyyyyYYY...",
        "ssssywwwyyssyyyYYYYYYYYY",
        "syyyyyyyyyyyYYYYYYYYYYYb",
        "yyyyyyyyyYYYYYYYYYYYbbbb",
        "YYYyyyYYYYYYYYYYYbbbbBBB",
        "YYYYYYYbbbbbbbbbbBBBBBBB",
        "YYYbbbbbbbbbbBBBBBBBBBBB",
        ".....bbbbBBBBBBBBBB.....",
        "...........wm...........",
        "...........wm...........",
        "...........wm...........",
        "...........wm...........",
        "...........wm...........",
        "..........lmmmd.........",
        ".........lmld.md........",
        "........l.mld.m.d.......",
        "........lm.ld..md.......",
        ".......lm..ld...md......",
        "......lm...ld....md.....",
        "......m..lllll....d.....",
        ".....lm.mmmmmm....md....",
        "....lm..dddddd.....md...",
    ],
    sing: &[
        (1, "..........swwyyyyyyYYY.."),
        (2, ".......sssssyyyyYYYYYYYY"),
        (3, "...sssyyyyssyyYYYYYYYYbb"),
        (4, ".sssywwwyyyyYYYYYYYYbbb."),
        (5, "ssyyyyyyyyYYYYYYYYbbb..."),
        (6, "yyyyyyyyYYYYYYYbb......."),
        (7, "..yyyYYYYYYld.........s."),
        (8, ".....YYYYYYYYYYbbbb....."),
        (9, "YsYYYYYYYYYbbbbbbbbbbBBB"),
        (11, "YYYwbbbbbbbbbBBBBBBBBBBB"),
    ],
};

/// Пара маракасов, воткнутая в песок.
const MARACAS: Drawing = Drawing {
    icon: Icon::Maracas,
    rest: &[
        "........................",
        "................yy......",
        ".....yy.......ssyyyy....",
        "...ssyyoo....sswyyyYY...",
        "..sswyoooo...syyyyyYY...",
        "..syyooooo..syyyyyYYYY..",
        ".syyyoooorr.eeeyyYYnnn..",
        ".rrrooooRRR.yyyeeeeYYb..",
        ".yyorrrrrrR.wwwyYYYSSS..",
        ".wwwooorSSS..yywwwwYb...",
        "..oowwwwrR...yYYYYYbb...",
        "..oooorrRR....YYYYbb....",
        "...oorrRRb....tbYY......",
        ".....rr..tb...tb........",
        "..........tb.tb.........",
        "..........tbtb..........",
        "...........tbb..........",
        "...........ttb..........",
        "...........ttb..........",
        "..........tb.tb.........",
        "..........tb.tb.........",
        ".......IIIIIIIIII.......",
        ".....IIIIIIFFFFFFFF.....",
        "....IFFFFFFFFFFFDDDD....",
    ],
    sing: &[
        (0, ".................yy....."),
        (1, "....yy.....s...ssyyyy..."),
        (2, "..ssyyoo......sswyyyYY.."),
        (3, ".sswyoooo.....syyyyyYY.."),
        (4, ".syyooooo...ssyyyyyYYYY."),
        (5, "syyyoooorr...eeeyyYYnnn."),
        (6, "rrrooooRRR...yyyeeeeYYb."),
        (7, "yyorrrrrrR.s.wwwyYYYSSS."),
        (8, "wwwooorSSS....yywwwwYb.."),
        (9, ".oowwwwrR.....yYYYYYbb.."),
        (10, ".oooorrRR......YYYYbb..."),
        (11, "..oorrRRtb.....tbYY....."),
        (12, "....rr..tb....tb........"),
        (13, ".........tb...tb........"),
        (14, "..........b..tb........."),
        (15, "..........tb.tb........."),
        (17, "...........tb..........."),
    ],
};

/// Бас-гитара на подставке. Когда звучит, струны дрожат.
const BASS: Drawing = Drawing {
    icon: Icon::Bass,
    rest: &[
        ".....mSt........",
        "....lbSttm......",
        ".....bStt.......",
        "....lbSttm......",
        ".....bStb.......",
        "......bSB.......",
        "......bbb.......",
        "......bSB.......",
        "......bBB.......",
        "......bSb.......",
        "......bBB.......",
        "......bSB.......",
        "......bbb.......",
        "......bSB.......",
        "......bBB.......",
        "..ee..bSB..ee...",
        ".Ceee.bBB.eeen..",
        ".Ceee.BSB.eeen..",
        ".CeeeeBBBeeeen..",
        "..CeeeeSeeeen...",
        "..Ceewwweeeen...",
        "..CewzzSzzeen...",
        ".Ceewwwwwwsenn..",
        "CeeeewwSwwseenn.",
        "Ceeeezzzzzeeenn.",
        "CeeeeeeSeeeyenn.",
        "eeeeeeeeeeeeenn.",
        ".eeeellllleeynn.",
        "..eeemmmmmennn..",
        "...nnnnnnnnn....",
        "..dddddddddd.d..",
        ".d............d.",
    ],
    sing: &[
        (4, ".....bstb......."),
        (5, "......bsB......."),
        (6, "......bbs......."),
        (7, "......bsB......."),
        (8, "......sBB......."),
        (9, "......bsb......."),
        (10, "......bBs......."),
        (11, "......bsB......."),
        (12, "......sbb......."),
        (13, "......bsB......."),
        (14, "......bBs......."),
        (15, "..ee..bsB..ee..."),
        (16, ".Ceee.sBB.eeen.."),
        (17, ".Ceee.BsB.eeen.."),
        (18, ".CeeeeBBseeeen.."),
        (19, "..Ceeeeseeeen..."),
        (20, "..Ceewsweeeen..."),
        (21, "..Cewzzszzeen..."),
        (22, ".Ceewwwwswsenn.."),
        (23, "Ceeeewwswwseenn."),
        (24, "Ceeeezszzzeeenn."),
        (25, "Ceeeeeeseeeyenn."),
        (26, "eeeeeeeeseeeenn."),
    ],
};

/// Басовый синтезатор на ящике, на ноте загораются огоньки.
const BASS_SYNTH: Drawing = Drawing {
    icon: Icon::BassSynth,
    rest: &[
        "...CCCCCCCCCCCCCCCCCC...",
        "...Ceeeeeeeeeeeeeeeen...",
        "...Cezwewzezwewzezwen...",
        "...Cewlewlewlewlewlen...",
        "..Ceeeeeeeeeeeeeeeeeen..",
        "..CeReReReReReReReReen..",
        "..Ceeeeeeeeeeeeeeeeeen..",
        ".Cewzwzwlwzwzwzwlwzwzen.",
        ".Cewlwlwlwlwlwlwlwlwlen.",
        ".Cewlwlwlwlwlwlwlwlwlen.",
        ".eeeeeeeeeeeeeeeeeeeeee.",
        ".nnnnnnnnnnnnnnnnnnnnnn.",
        ".zzzzzzzzzzzzzzzzzzzzzz.",
        "...ttSStttttttttbbbbb...",
        "...ttSBtttttttttbbbbb...",
        "...ttSStttttttttbbbbb...",
        "...BBSSBBBBBBBBBbbbbb...",
        "...ttSStttttttttbbbbb...",
        "...ttSStttttttttbbbbb...",
        "...ttSBtttttttttbbbbb...",
        "...bbSSbbbbbbbbbbbbbb...",
    ],
    sing: &[
        (5, "..CeReyeyeReReyeReReen.."),
        (8, ".Cewlylwlwlwlylwlwlwlen."),
        (9, ".Cewlylwlwlwlylwlwlwlen."),
    ],
};

/// Синтезатор на складной стойке, на экране бежит волна.
const SYNTH: Drawing = Drawing {
    icon: Icon::Synth,
    rest: &[
        "..cccccccccccccccccccc..",
        "..cuuuuuuuuuuuuuuuuuuU..",
        "..cuUuUuuzzzzzzuuUuUuU..",
        "..cuyuouuzeeeezuupujuU..",
        ".cuuUuUuuzzzzzzuuUuUuuU.",
        ".cuuuuuuuuuuuuuuuuuuuuU.",
        ".cuuuuuuuuuuuuuuuuuuuuU.",
        "UUUUUUUUUUUUUUUUUUUUUUUU",
        "uwzwzzwwlwwzwzzwwzwwlwwU",
        "uwzwwzwwlwwzwwzwwzwwlwwU",
        "uwlwwlwwlwwlwwlwwlwwlwwU",
        "uwlwwlwwlwwlwwlwwlwwlwwU",
        "UUUUUUUUUUUUUUUUUUUUUUUU",
        ".....mdd........ldd.....",
        ".......md......ld.......",
        "........mdd..ldd........",
        "..........mddd..........",
        "..........ldmd..........",
        "........ldd..mdd........",
        ".......ld......md.......",
        ".....ldd........mdd.....",
        "...dddd..........dddd...",
    ],
    sing: &[
        (2, "..cuyuouunjnnnjuupujuU.."),
        (3, "..cuUuUuujnjnjnuuUuUuU.."),
        (4, ".cuuUuUuunnnjnnuuUuUuuU."),
        (10, "uwlyylwwlyylwwlwwlyylwwU"),
        (11, "uwlyylwwlyylwwlwwlyylwwU"),
    ],
};

/// Клавитара: синтезатор, который носят как гитару.
const KEYTAR: Drawing = Drawing {
    icon: Icon::Keytar,
    rest: &[
        ".................PPP....",
        ".................cPPP...",
        "................cuuPP...",
        "...............cuuU.....",
        "..............ccluU.....",
        ".............ccllU......",
        ".............cllU.......",
        "............cllU........",
        "........c..culUU........",
        ".......ccuucuuU.........",
        ".......cuuuuuU..........",
        "......cuuuuuu...........",
        ".....cuuuuumwuu.........",
        "....cuuuuuzzwwuU........",
        "...ccuuuuzzzwwUU........",
        "...cuppuzwzwwwU.........",
        "..cuouuuwzwwwU..........",
        ".cuuuouwmwmwU...........",
        "ccuyuuwzwmwU............",
        "cuuuuwzwmwUU............",
        "uuuuuwwmwmU.............",
        "UUuuzwmwmU..............",
        ".UUuuwwmU...............",
        "...duumUU.d.............",
        "..mmmmmmmmmdd...........",
        ".ddddddddddddd..........",
    ],
    sing: &[
        (5, ".............ccyyU......"),
        (6, ".............cylU......."),
        (8, "........c..cuyUU........"),
        (15, "...cuppuyyzwwwU........."),
        (16, "..cuouuuwyyywU.........."),
        (17, ".cuuuouwmwyyU..........."),
        (18, "ccuyuuyzwmwU............"),
        (19, "cuuuuwyymwUU............"),
        (20, "uuuuuwwyymU............."),
        (21, "UUuuzwmwyU.............."),
    ],
};

const DRAWINGS: [Drawing; 10] = [
    KICK, TOM, SNARE, WOODBLOCK, HAT, MARACAS, BASS, BASS_SYNTH, SYNTH, KEYTAR,
];

pub fn sheet() -> PixelSheet {
    let frames: Vec<_> = DRAWINGS
        .iter()
        .flat_map(|drawing| {
            let mut singing = drawing.rest.to_vec();
            for (row, symbols) in drawing.sing {
                singing[*row] = symbols;
            }
            let width = drawing.rest[0].len();
            [framed(drawing.rest), framed(&singing), shadow(width)]
        })
        .collect();
    build_sheet(&frames, SOURCE_COLUMNS)
}

fn empty() -> Symbols {
    vec![vec![TRANSPARENT; SOURCE_SIZE]; SOURCE_SIZE]
}

/// Ставит рисунок на нижний край кадра посередине.
fn framed(rows: &[&str]) -> Symbols {
    let mut frame = empty();
    let (left, top) = ((SOURCE_SIZE - rows[0].len()) / 2, SOURCE_SIZE - rows.len());
    for (y, row) in rows.iter().enumerate() {
        for (x, symbol) in row.chars().enumerate() {
            frame[top + y][left + x] = symbol;
        }
    }
    frame
}

/// Овал у подошвы, сдвинут от света вправо.
fn shadow(width: usize) -> Symbols {
    let mut frame = empty();
    let half = width as f32 / 2.0;
    let center = (SOURCE_SIZE as f32 / 2.0 + 3.0, SOURCE_SIZE as f32 - 3.0);
    for (y, row) in frame.iter_mut().enumerate() {
        for (x, symbol) in row.iter_mut().enumerate() {
            let across = (x as f32 + 0.5 - center.0) / half;
            let down = (y as f32 + 0.5 - center.1) / 3.0;
            if across * across + down * down <= 1.0 {
                *symbol = 'z';
            }
        }
    }
    frame
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth::SOURCES;

    #[test]
    fn every_source_except_lanterns_has_a_picture() {
        for source in &SOURCES {
            let found = frame(source.icon, View::Rest).is_some();
            assert_eq!(found, !source.is_lantern(), "{}", source.id);
        }
        let sheet = sheet();
        let size = (sheet.width / SOURCE_SIZE, sheet.height / SOURCE_SIZE);
        assert_eq!(size, (SOURCE_COLUMNS, DRAWINGS.len()));
    }

    #[test]
    fn rows_are_even_and_there_is_no_black_outline() {
        for Drawing { icon, rest, sing } in &DRAWINGS {
            let rows = || rest.iter().chain(sing.iter().map(|(_, row)| row));
            assert!(rows().all(|row| row.len() == rest[0].len()), "{icon:?}");
            assert!(sing.iter().all(|(row, _)| *row < rest.len()), "{icon:?}");
            // Самое тёмное — ночной `z`.
            let black = rest.concat().matches('k').count();
            assert_eq!(black, 0, "{icon:?}");
        }
    }
}
