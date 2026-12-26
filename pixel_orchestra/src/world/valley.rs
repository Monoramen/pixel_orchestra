//! Ручьи: родник у края леса, вода сама находит дорогу к морю. Без рендера.
//!
//! Вода каждый раз занимает самый низкий тайл из соседних с ней. Поэтому на склоне выходит русло,
//! в ямке — лужа, а перед плотиной вода поднимается и ищет обход.

use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap, HashSet},
};

use bevy::math::IVec2;

use super::{Area, CHUNK_SIZE, Ground, generator::Generator, noise::chance};

/// На столько тайлов ручей выходит за свой чанк. Экран не шире, поэтому при загрузке
/// чанка ручей не появляется на глазах.
const MARGIN: i32 = 5;
const SIDE: i32 = CHUNK_SIZE + 2 * MARGIN;
/// Больше тайлов один родник не заливает.
const MOST_TILES: usize = 60;
/// Высоты хранятся целыми числами, чтобы их можно было точно сравнивать.
const UNIT: f32 = 10_000.0;
/// Глубина ямки: ниже нескольких тайлов вниз по склону.
const PIT_DEPTH: i32 = 1_200;
/// Неровности берега, из-за них русло извивается.
const BUMPS: f32 = 0.02;
/// Где бывает родник: у границы леса и песка.
const SPRING_HEIGHT: std::ops::Range<f32> = 0.40..0.52;
/// Длина ручья от родника до моря, в тайлах.
const LENGTH: std::ops::RangeInclusive<usize> = 5..=40;

pub const SIDES: [IVec2; 4] = [IVec2::X, IVec2::Y, IVec2::NEG_X, IVec2::NEG_Y];

/// Что ребёнок сделал с тайлом.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edit {
    Pit,
    /// Горка песка. Вода её обходит.
    Heap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    Open(i32),
    Blocked,
    Sea,
}

/// Высоты вокруг родника.
#[derive(Debug, Clone)]
pub struct Valley {
    corner: IVec2,
    places: Vec<Place>,
    pub spring: IVec2,
}

/// Куда дотекла вода.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Brook {
    /// Залитые тайлы в том порядке, в каком туда приходит вода, и откуда она пришла.
    pub tiles: Vec<(IVec2, Option<IVec2>)>,
    /// Течение: в какую сторону идёт вода. В лужах его нет.
    pub flow: HashMap<IVec2, IVec2>,
    /// Тайл моря, куда впадает ручей.
    pub mouth: Option<IVec2>,
}

impl Valley {
    /// Ручей чанка, если в нём есть откуда течь к морю.
    pub fn find(coord: IVec2, area: &Area, generator: &Generator) -> Option<Self> {
        if !generator.wants_brook(coord) {
            return None;
        }
        let corner = coord * CHUNK_SIZE - MARGIN;
        let place = |tile| match area.cell(tile) {
            cell if matches!(cell.ground, Ground::Water | Ground::Ford) => Place::Sea,
            cell if cell.is_solid() || area.has_item(tile) => Place::Blocked,
            _ => {
                let bump = chance(0, 60, tile) * BUMPS;
                Place::Open(((generator.land(tile) + bump) * UNIT) as i32)
            }
        };
        let mut valley = Self {
            corner,
            places: (0..SIDE * SIDE)
                .map(|index| place(corner + IVec2::new(index % SIDE, index / SIDE)))
                .collect(),
            spring: corner,
        };
        let mut springs: Vec<_> = (0..CHUNK_SIZE * CHUNK_SIZE)
            .map(|index| IVec2::new(index % CHUNK_SIZE, index / CHUNK_SIZE))
            .map(|local| coord * CHUNK_SIZE + local)
            .filter(|tile| matches!(valley.place(*tile), Some(Place::Open(_))))
            .filter(|tile| SPRING_HEIGHT.contains(&generator.land(*tile)))
            .collect();
        springs.sort_by_key(|tile| super::noise::hash(0, 61, *tile));
        springs.into_iter().take(12).find_map(|spring| {
            valley.spring = spring;
            let brook = valley.flood(&HashMap::new());
            let fits = brook.mouth.is_some() && LENGTH.contains(&brook.tiles.len());
            fits.then(|| valley.clone())
        })
    }

    fn place(&self, tile: IVec2) -> Option<Place> {
        let local = tile - self.corner;
        let inside = local.min_element() >= 0 && local.max_element() < SIDE;
        inside.then(|| self.places[(local.y * SIDE + local.x) as usize])
    }

    /// Может ли правка этого тайла изменить ручей.
    pub fn contains(&self, tile: IVec2) -> bool {
        self.place(tile).is_some()
    }

    /// Пускает воду из родника.
    pub fn flood(&self, edits: &HashMap<IVec2, Edit>) -> Brook {
        // Море ниже всего: рядом с ним ручей кончается.
        let height = |tile| match (self.place(tile)?, edits.get(&tile)) {
            (Place::Blocked, _) | (Place::Open(_), Some(Edit::Heap)) => None,
            (Place::Sea, _) => Some(i32::MIN),
            (Place::Open(height), Some(Edit::Pit)) => Some(height - PIT_DEPTH),
            (Place::Open(height), None) => Some(height),
        };
        let mut brook = Brook::default();
        let mut seen = HashSet::from([self.spring]);
        let mut next = BinaryHeap::from([Reverse((0, 0, self.spring.to_array(), None))]);
        let mut parents = HashMap::new();
        while let Some(Reverse((level, _, tile, from))) = next.pop() {
            let (tile, from) = (IVec2::from(tile), from.map(IVec2::from));
            if let Some(from) = from {
                parents.insert(tile, from);
            }
            if level == i32::MIN {
                brook.mouth = Some(tile);
                break;
            }
            brook.tiles.push((tile, from));
            // На краю долины и после долгого пути вода уходит в песок.
            let at_edge = SIDES.iter().any(|side| !self.contains(tile + side));
            if at_edge || brook.tiles.len() == MOST_TILES {
                break;
            }
            for near in SIDES.map(|side| tile + side) {
                if let Some(height) = height(near)
                    && seen.insert(near)
                {
                    let order = seen.len();
                    next.push(Reverse((
                        height,
                        order,
                        near.to_array(),
                        Some(tile.to_array()),
                    )));
                }
            }
        }
        let last = brook.mouth.or(brook.tiles.last().map(|(tile, _)| *tile));
        let mut tile = last.unwrap_or(self.spring);
        while let Some(from) = parents.get(&tile) {
            brook.flow.insert(*from, tile - *from);
            tile = *from;
        }
        brook
    }

    /// Долина из строк: цифра — высота, `~` — море, `#` — камень, `@` — родник на высоте 9.
    #[cfg(test)]
    pub fn drawn(rows: &[&str]) -> Self {
        let mut spring = None;
        let places = (0..SIDE * SIDE)
            .map(|index| IVec2::new(index % SIDE, index / SIDE))
            .map(|tile| {
                let row = (rows.len() as i32 - 1).checked_sub(tile.y);
                let row = row.and_then(|row| rows.get(usize::try_from(row).ok()?));
                match row.and_then(|row| row.chars().nth(tile.x as usize)) {
                    Some('~') => Place::Sea,
                    Some('@') => {
                        spring = Some(tile);
                        Place::Open(9_000)
                    }
                    Some(digit) if digit.is_ascii_digit() => {
                        Place::Open((digit as i32 - '0' as i32) * 1_000)
                    }
                    _ => Place::Blocked,
                }
            })
            .collect();
        Self {
            corner: IVec2::ZERO,
            places,
            spring: spring.expect("на карте нужен родник"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::WorldMap;

    // Нулевой ряд и столбец — край долины, поэтому рисунок окружён камнем.
    const SLOPE: &[&str] = &[
        "#########",
        "#8888888#",
        "#@76543~#",
        "#8888888#",
        "#8765432~",
        "#########",
    ];

    fn wet(brook: &Brook) -> Vec<IVec2> {
        brook.tiles.iter().map(|(tile, _)| *tile).collect()
    }

    #[test]
    fn brook_runs_down_to_the_sea() {
        let brook = Valley::drawn(SLOPE).flood(&HashMap::new());
        assert_eq!(brook.mouth, Some(IVec2::new(7, 3)));
        assert_eq!(
            wet(&brook),
            (1..7).map(|x| IVec2::new(x, 3)).collect::<Vec<_>>()
        );
        assert!(brook.flow.values().all(|way| *way == IVec2::X));
    }

    #[test]
    fn dam_sends_the_water_another_way() {
        let valley = Valley::drawn(SLOPE);
        let dam = IVec2::new(3, 3);
        let brook = valley.flood(&HashMap::from([(dam, Edit::Heap)]));
        assert!(brook.mouth.is_some() && !wet(&brook).contains(&dam));
        // Плотину убрали — ручей вернулся.
        assert_eq!(valley.flood(&HashMap::new()).tiles.len(), 6);
    }

    #[test]
    fn ditch_leads_the_water_away_and_dries_the_old_bed() {
        let valley = Valley::drawn(SLOPE);
        let ditch = IVec2::new(3, 2);
        let brook = valley.flood(&HashMap::from([(ditch, Edit::Pit)]));
        // Канавка глубиной 1,2 ещё выше русла: вода остаётся на месте.
        assert_eq!(brook.mouth, Some(IVec2::new(7, 3)));

        let low = Valley::drawn(&[
            "#########",
            "#@76666~#",
            "#7777777#",
            "#7777777#",
            "#777~777#",
            "#########",
        ]);
        assert_eq!(low.flood(&HashMap::new()).mouth, Some(IVec2::new(7, 4)));
        let ditch = [(3, 3), (3, 2), (4, 2)].map(|(x, y)| (IVec2::new(x, y), Edit::Pit));
        let brook = low.flood(&ditch.into());
        assert_eq!(brook.mouth, Some(IVec2::new(4, 1)));
        assert!(!wet(&brook).contains(&IVec2::new(6, 4)));
    }

    #[test]
    fn closed_hollow_becomes_a_pool_and_never_overflows_the_limit() {
        let brook = Valley::drawn(&["#####", "#@11#", "#111#", "#####"]).flood(&HashMap::new());
        assert_eq!((brook.tiles.len(), brook.mouth), (6, None));
    }

    #[test]
    fn most_worlds_have_a_brook_near_the_first_beach() {
        let worlds = 40;
        let with_brook = (0..worlds)
            .filter(|seed| {
                let generator = Generator::new(*seed);
                let map = WorldMap::new(generator.start());
                let coords = (0..49).map(|index| IVec2::new(index % 7, index / 7) - 3);
                coords.into_iter().any(|coord| {
                    Valley::find(coord, &Area::around(coord, &map, &generator), &generator)
                        .is_some()
                })
            })
            .count();
        println!("ручей есть в {with_brook} мирах из {worlds}");
        assert!(with_brook >= 38, "{with_brook}");
    }
}
