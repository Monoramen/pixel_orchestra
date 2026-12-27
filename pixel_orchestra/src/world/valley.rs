//! Ручьи: вода из родника сама находит дорогу к морю. Без рендера.
//! В Рамони ручьёв нет: долины ждут локацию, в которой будет открытая вода.
//!
//! Вода каждый раз занимает самый низкий тайл из соседних с ней. Поэтому на склоне выходит русло,
//! в ямке — лужа, а перед плотиной вода поднимается и ищет обход.

use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap, HashSet},
};

use bevy::math::IVec2;

use super::CHUNK_SIZE;

/// На столько тайлов ручей выходит за свой чанк. Экран не шире, поэтому при загрузке
/// чанка ручей не появляется на глазах.
const MARGIN: i32 = 5;
const SIDE: i32 = CHUNK_SIZE + 2 * MARGIN;
/// Больше тайлов один родник не заливает.
const MOST_TILES: usize = 60;
/// Глубина ямки. Высоты — целые числа, чтобы их можно было точно сравнивать. Ниже нескольких тайлов вниз по склону.
const PIT_DEPTH: i32 = 1_200;
pub const SIDES: [IVec2; 4] = [IVec2::X, IVec2::Y, IVec2::NEG_X, IVec2::NEG_Y];

/// Что ребёнок сделал с тайлом.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edit {
    Pit,
    /// Горка песка. Вода её обходит.
    Heap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(test), expect(dead_code, reason = "высоты задаст локация с водой"))]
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
}
