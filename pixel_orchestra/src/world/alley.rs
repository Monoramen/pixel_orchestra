//! Тестовая карта: лесная дорога с фонарями, которая тянется на запад и восток без конца.
//! Источников, кроме фонарей, здесь нет: играет `concert`.

use bevy::math::IVec2;

use super::map::{CHUNK_SIZE, Cell, Chunk, Ground, ItemSpot, Object};
use crate::synth::Source;

/// Старт на дороге, рядом с первым фонарём.
pub const START: IVec2 = IVec2::new(4, 7);

/// Чанки дороги чередуются. Строки сверху вниз, `L` — фонарь.
const ROAD: [[&str; CHUNK_SIZE as usize]; 2] = [
    [
        "TTTTTTTTTTTTTTTT",
        "TTTTTTTTTTTTTTTT",
        "TT.TTTT.TTTTT.TT",
        "T,..TT.*..TT..,T",
        ".b.*..,...b..*..",
        "..,.....*....,..",
        "...b..L....b....",
        ".*....--......*.",
        "----------------",
        ".....*.....,....",
        "..b.....b.....b.",
        ".,..*......*..,.",
        "....,..b.,......",
        "T.*...........*T",
        "TT..,b...*b..,TT",
        "TTT.......,..TTT",
    ],
    [
        "TTTTTTTTTTTTTTTT",
        "TTTTTTTTTTTTTTTT",
        "TTTT.TTTTTT.TTTT",
        "TT.*..TTT..,..TT",
        "..,.b..*..b..*..",
        "*....,......,...",
        ".b..,....L....b.",
        "...*....--..,...",
        "----------------",
        "..,......*......",
        "b....b.,....b..*",
        "..*......*......",
        ".....,.b.....,..",
        "T,.........*...T",
        "TT.b..*..,...bTT",
        "TTTT..,.....TTTT",
    ],
];

pub fn chunk(coord: IVec2) -> Chunk {
    if coord.y != 0 {
        return Chunk::from_fn(|_| cell('T'));
    }
    let rows = &ROAD[coord.x.rem_euclid(2) as usize];
    let symbol = |local: IVec2| {
        let row = rows[(CHUNK_SIZE - 1 - local.y) as usize].as_bytes();
        char::from(row[local.x as usize])
    };
    let mut chunk = Chunk::from_fn(|local| cell(symbol(local)));
    let lamp = chunk.cells().find(|(local, _)| symbol(*local) == 'L');
    chunk.lantern = lamp.map(|(local, _)| ItemSpot {
        tile: coord * CHUNK_SIZE + local,
        source: Source::find("lantern").expect("фонарь есть среди источников"),
        phrase: 0,
    });
    chunk
}

fn cell(symbol: char) -> Cell {
    let (ground, object) = match symbol {
        'T' => (Ground::Grass, Some(Object::Tree)),
        'b' => (Ground::Grass, Some(Object::Bush)),
        ',' => (Ground::TallGrass, None),
        '*' => (Ground::Flowers, None),
        '-' => (Ground::Path, None),
        _ => (Ground::Grass, None),
    };
    Cell { ground, object }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{WorldMap, chunk_of, reachable};

    #[test]
    fn road_goes_on_past_lanterns_and_never_leaves_the_forest() {
        let mut map = WorldMap::new(START);
        for index in 0..15 {
            let coord = IVec2::new(index % 5 - 2, index / 5 - 1);
            map.insert(coord, chunk(coord));
        }
        let reached = reachable(&map);
        assert!(reached.iter().all(|tile| chunk_of(*tile).y == 0));
        for x in -2 * CHUNK_SIZE..3 * CHUNK_SIZE {
            assert!(reached.contains(&IVec2::new(x, START.y)), "{x}");
        }
        for x in -2..=2 {
            let lantern = map.chunk(IVec2::new(x, 0)).unwrap().lantern.unwrap();
            assert!(reached.contains(&lantern.tile));
        }
    }
}
