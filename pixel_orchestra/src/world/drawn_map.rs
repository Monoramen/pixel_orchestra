//! Карты, нарисованные символами. Нужны тестам: на них видно, что проверяется.
//!
//! Цифры — источники с первой фразой: `1` — первый в `SOURCES`. Символ `@` — старт.

use bevy::math::IVec2;

use super::{
    map::{CHUNK_SIZE, Cell, Chunk, Ground, ItemSpot, Object, WorldMap, chunk_of},
    noise::hash,
};

/// Читает карту из строк, записанных сверху вниз. Вокруг неё стена.
pub fn parse(rows: &[&str]) -> WorldMap {
    let symbol = |tile: IVec2| {
        let row = usize::try_from(rows.len() as i32 - 1 - tile.y).ok()?;
        let column = usize::try_from(tile.x).ok()?;
        rows.get(row)?.chars().nth(column)
    };
    let size = IVec2::new(rows[0].chars().count() as i32, rows.len() as i32);
    let tiles = || (0..size.y).flat_map(|y| (0..size.x).map(move |x| IVec2::new(x, y)));

    let start = tiles().find(|tile| symbol(*tile) == Some('@'));
    let mut map = WorldMap::new(start.expect("на карте нужен старт"));
    let last = chunk_of(size - 1);
    for coord in (0..=last.y).flat_map(|y| (0..=last.x).map(move |x| IVec2::new(x, y))) {
        let origin = coord * CHUNK_SIZE;
        let mut chunk = Chunk::from_fn(|local| cell(symbol(origin + local).unwrap_or('T')));
        for tile in tiles().filter(|tile| chunk_of(*tile) == coord) {
            if let Some(number) = symbol(tile).and_then(|symbol| symbol.to_digit(10)) {
                chunk.items.push(ItemSpot {
                    tile,
                    source: number as usize - 1,
                    phrase: 0,
                });
            }
        }
        map.insert(coord, chunk);
    }
    map
}

fn cell(symbol: char) -> Cell {
    let (ground, object) = match symbol {
        '.' | '1'..='9' => (Ground::Grass, None),
        ',' => (Ground::TallGrass, None),
        '*' => (Ground::Flowers, None),
        '-' | '@' => (Ground::Path, None),
        ':' => (Ground::Sand, None),
        '~' => (Ground::Water, None),
        'T' => (Ground::Grass, Some(Object::Tree)),
        'b' => (Ground::Grass, Some(Object::Bush)),
        'o' => (Ground::Grass, Some(Object::Stone)),
        _ => panic!("неизвестный символ карты: {symbol}"),
    };
    Cell { ground, object }
}

/// Луг с редкими деревьями: `radius` чанков в каждую сторону от старта. Везде можно пройти.
pub fn meadow(radius: i32) -> WorldMap {
    let mut map = WorldMap::new(IVec2::ZERO);
    for y in -radius..=radius {
        for x in -radius..=radius {
            let coord = IVec2::new(x, y);
            let meadow_cell = |local: IVec2| {
                let tile = coord * CHUNK_SIZE + local;
                // На чётных рядах деревьев нет, поэтому они ничего не загораживают.
                let is_open = tile.y % 2 == 0 || tile == IVec2::ZERO;
                cell(match hash(1, 1, tile) % 12 {
                    0 | 1 if !is_open => 'T',
                    2 if !is_open => 'b',
                    3 => ',',
                    4 => '*',
                    5 => ':',
                    _ => '.',
                })
            };
            map.insert(coord, Chunk::from_fn(meadow_cell));
        }
    }
    map
}

/// Большая карта: пруд, тропинки и роща с узким входом.
const ROWS: &[&str] = &[
    "TTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTT",
    "T,T.T...T....,.,.T,bTTTTTTTTTT.TT.,.TT,TT..T",
    "T.....,*..*,........,.,..*..T.,.T.o.....TT.T",
    "T*......3...................,.....T........T",
    "TT..*.......-.......,*T....,:::::::::.....,T",
    "T.,..,.,....-..T.*.T....T,,::~~~~~~~::1....T",
    "T.....*.....-...b..*......::~~~~~~~~~::....T",
    "T..T........-.,...T..*T.b::~~~~~~~~~~~::...T",
    "TT..b..T.b,.-,...*T...T.,::~~~~~~~~~~~::...T",
    "T.,*..T...,.-*o..,...*...::~~~~~~~~~~~::,,TT",
    "T..T.....,**-..*..*...,...::~~~~~~~~~::,...T",
    "T...*......,-..,...T,,T..,.::~~~~~~~::..,.TT",
    "TT..,.......-..o,T,...*,.,..::::-::::.....TT",
    "T........*,b-..o..,,*....2o..T..-,......,.bT",
    "T....To,.T,.-....1......T......*-.,*,.....TT",
    "T..-----------@--------------------------.TT",
    "T.T..T.b.,.T-....,b.......-.*...,.b.......TT",
    "TT,T........-T.....T...T,.-,*T,.4.......,,TT",
    "Tb..,...,4..-T.,...,......-.......,...,T,.TT",
    "TT,..,..T...-,....,...TTTT.TTTT,T...TT....*T",
    "T..b.....**.-....,..b*T..*..*.T.*b..,2...o.T",
    "T....*..,...-.,.,..,.TT.*.3*..T*.,........TT",
    "TT..,,.*....-..T......T*..*..*T..,.,.....bTT",
    "T,....,..*o.-,..TT*...TTTTTTTTT.....T.....TT",
    "T..,.....bb,-.,...,.......,,...b..b...,..,.T",
    "T....,.,.,................*T....T......b*..T",
    "T.**T...bb,TTT,.TTTTT.TT.T.*...TTTT,T..TT..T",
    "TTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTTT",
];

#[test]
fn top_row_of_text_has_the_highest_y() {
    let map = parse(&["T.", "@2"]);
    let object = |x, y| map.cell(IVec2::new(x, y)).unwrap().object;
    assert_eq!(object(0, 1), Some(Object::Tree));
    assert_eq!(object(1, 1), None);
    assert_eq!(object(2, 0), Some(Object::Tree), "за краем стена");
    let tile = IVec2::new(1, 0);
    let items = &map.chunk(IVec2::ZERO).unwrap().items;
    let (source, phrase) = (1, 0);
    assert_eq!(
        *items,
        [ItemSpot {
            tile,
            source,
            phrase
        }]
    );
}

#[test]
fn items_of_the_big_map_are_reachable_across_chunks() {
    let map = parse(ROWS);
    let reached = super::map::reachable(&map);
    let items: Vec<_> = map.chunks().flat_map(|(_, chunk)| &chunk.items).collect();
    assert_eq!(items.len(), 8);
    assert!(items.iter().all(|item| reached.contains(&item.tile)));
}
