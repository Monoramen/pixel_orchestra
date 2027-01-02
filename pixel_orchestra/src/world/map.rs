//! Карта мира без привязки к рендеру. Мир состоит из чанков, ось Y вверх.

use std::collections::{HashMap, HashSet};

use bevy::prelude::*;

use super::ramon::{garage::Pose, gates};

/// Сторона тайла в пикселях мира.
pub const TILE_SIZE: f32 = 16.0;
/// Сторона чанка в тайлах.
pub const CHUNK_SIZE: i32 = 16;
const CHUNK_CELLS: usize = (CHUNK_SIZE * CHUNK_SIZE) as usize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ground {
    Grass,
    TallGrass,
    Flowers,
    Path,
    Gravel,
    Sand,
    Shells,
    Water,
    /// Брод: плоские камни на мелководье.
    Ford,
    /// Скала: сверху дёрн, к югу каменный обрыв. На неё не забраться.
    Rock,
}

impl Ground {
    /// Можно ли здесь спрятаться.
    pub fn hides(self) -> bool {
        matches!(self, Self::TallGrass | Self::Shells)
    }
}

/// То, что стоит на земле. Путь загораживает всё, кроме куста.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Object {
    Tree,
    /// Растёт на песке, в отличие от остальных деревьев.
    Pine,
    Bush,
    Stone,
    Wall,
}

impl Object {
    /// Крона закрывает то, что стоит за стволом.
    pub fn is_tall(self) -> bool {
        matches!(self, Self::Tree | Self::Pine)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    pub ground: Ground,
    pub object: Option<Object>,
}

impl Cell {
    pub fn empty(ground: Ground) -> Self {
        Self {
            ground,
            object: None,
        }
    }

    /// Сквозь куст проходят, раздвигая ветки.
    pub fn is_solid(self) -> bool {
        let is_in_way = self.object.is_some_and(|object| object != Object::Bush);
        is_in_way || matches!(self.ground, Ground::Water | Ground::Rock)
    }
}

/// Место, где стоит источник.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItemSpot {
    pub tile: IVec2,
    /// Место в `SOURCES`.
    pub source: usize,
    /// Какую из фраз своей дорожки он хранит.
    pub phrase: usize,
}

impl ItemSpot {
    /// Центр тайла в пикселях мира.
    pub fn position(self) -> Vec2 {
        tile_center(self.tile)
    }
}

fn tile_center(tile: IVec2) -> Vec2 {
    (tile.as_vec2() + 0.5) * TILE_SIZE
}

/// Тайл, в котором лежит точка мира.
pub fn tile_at(position: Vec2) -> IVec2 {
    (position / TILE_SIZE).floor().as_ivec2()
}

/// Чанк, в котором лежит тайл.
pub fn chunk_of(tile: IVec2) -> IVec2 {
    tile.div_euclid(IVec2::splat(CHUNK_SIZE))
}

/// Что внутри тайла загорожено, по точкам: ряды снизу вверх, в ряду бит — это столбец.
pub type Dots = [u16; TILE_SIZE as usize];

/// Мост над тайлом, по тем же точкам.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Deck {
    /// Где под точкой экрана настил или то, что по бокам от него.
    pub over: Dots,
    /// Где по настилу ходят.
    pub open: Dots,
    /// Насыпь у моста: кто здесь стоит, может взойти на настил.
    pub enter: Dots,
}

/// На чём стоит герой: на земле или на мосту над ней.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Level {
    #[default]
    Ground,
    Bridge,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chunk {
    /// Ряды снизу вверх.
    cells: [Cell; CHUNK_CELLS],
    /// Тайлы, где преграда мельче клетки: перила лестниц. Ходьба смотрит сюда, а не на `cells`.
    pub dots: HashMap<IVec2, Dots>,
    /// Тайлы, над которыми проходит мост.
    pub decks: HashMap<IVec2, Deck>,
    /// Все источники, кроме фонаря.
    pub items: Vec<ItemSpot>,
    /// Фонарь — тоже источник. Пройти мимо него можно.
    pub lantern: Option<ItemSpot>,
    /// Тайлы с кучами листьев.
    pub piles: Vec<IVec2>,
    /// Номера калиток рядом. В клетках проём свободен: закрыт ли он, помнит [`WorldMap`].
    pub gates: Vec<usize>,
    /// Источники, которых не видно: под кучей листьев или в песке.
    pub hidden: Vec<ItemSpot>,
}

impl Chunk {
    /// Заполняет чанк. Функция получает координаты тайла внутри чанка.
    pub fn from_fn(mut cell: impl FnMut(IVec2) -> Cell) -> Self {
        Self {
            cells: std::array::from_fn(|index| cell(local_tile(index))),
            dots: HashMap::new(),
            decks: HashMap::new(),
            gates: Vec::new(),
            items: Vec::new(),
            lantern: None,
            piles: Vec::new(),
            hidden: Vec::new(),
        }
    }

    /// Все источники вместе с фонарём.
    pub fn sources(&self) -> impl Iterator<Item = &ItemSpot> {
        self.items.iter().chain(&self.lantern)
    }

    /// Стоит ли на этом тайле мира источник, видимый или спрятанный, или лежит куча листьев.
    pub fn is_taken(&self, tile: IVec2) -> bool {
        let mut sources = self.sources().chain(&self.hidden);
        sources.any(|source| source.tile == tile) || self.piles.contains(&tile)
    }

    pub fn cell(&self, local: IVec2) -> Option<Cell> {
        let inside = local.min_element() >= 0 && local.max_element() < CHUNK_SIZE;
        inside.then(|| self.cells[cell_index(local)])
    }

    /// Паникует, если тайл вне чанка.
    pub fn cell_mut(&mut self, local: IVec2) -> &mut Cell {
        &mut self.cells[cell_index(local)]
    }

    pub fn cells(&self) -> impl Iterator<Item = (IVec2, Cell)> {
        self.cells
            .iter()
            .enumerate()
            .map(|(index, cell)| (local_tile(index), *cell))
    }

    /// Куда можно дойти от тайла, не выходя из чанка.
    pub fn reachable_from(&self, local: IVec2) -> Vec<IVec2> {
        let steps = self.steps_from(local).into_iter();
        steps.map(|(tile, _)| tile).collect()
    }

    /// То же и за сколько шагов без диагоналей.
    pub fn steps_from(&self, local: IVec2) -> Vec<(IVec2, i32)> {
        flood(local, |tile| self.cell(tile))
    }
}

fn local_tile(index: usize) -> IVec2 {
    IVec2::new(index as i32 % CHUNK_SIZE, index as i32 / CHUNK_SIZE)
}

fn cell_index(local: IVec2) -> usize {
    (local.y * CHUNK_SIZE + local.x) as usize
}

/// Обходит проходимые тайлы и считает шаги до каждого. Порядок зависит только от карты.
fn flood(start: IVec2, cell: impl Fn(IVec2) -> Option<Cell>) -> Vec<(IVec2, i32)> {
    let mut seen = HashSet::from([start]);
    let mut tiles = vec![(start, 0)];
    let mut next = 0;
    while next < tiles.len() {
        let (from, steps) = tiles[next];
        for step in [IVec2::X, IVec2::Y, IVec2::NEG_X, IVec2::NEG_Y] {
            let tile = from + step;
            if cell(tile).is_some_and(|cell| !cell.is_solid()) && seen.insert(tile) {
                tiles.push((tile, steps + 1));
            }
        }
        next += 1;
    }
    tiles
}

/// Загруженная часть мира.
#[derive(Resource, Debug, Clone)]
pub struct WorldMap {
    chunks: HashMap<IVec2, Chunk>,
    start: IVec2,
    /// Срубленные деревья и кусты. Сам чанк не меняется: по нему считают подлесок и животных,
    /// и после новой загрузки они должны остаться прежними.
    felled: HashSet<IVec2>,
    /// Калитки и ворота, которые открыл игрок.
    opened: HashSet<usize>,
    /// Машины, которые сейчас едут рядом с героем. Их место каждый кадр пишет `traffic`.
    pub cars: Vec<Pose>,
}

impl WorldMap {
    pub fn new(start: IVec2) -> Self {
        Self {
            chunks: HashMap::new(),
            start,
            felled: HashSet::new(),
            opened: HashSet::new(),
            cars: Vec::new(),
        }
    }

    pub fn insert(&mut self, coord: IVec2, chunk: Chunk) {
        self.chunks.insert(coord, chunk);
    }

    pub fn remove(&mut self, coord: IVec2) -> Option<Chunk> {
        self.chunks.remove(&coord)
    }

    /// Карта, на которой только этот чанк и его загруженные соседи, для фонового потока.
    pub(super) fn near(&self, coord: IVec2) -> Self {
        let is_near = |other: &IVec2| (*other - coord).abs().max_element() <= 1;
        let chunks = self.chunks.iter().filter(|(other, _)| is_near(other));
        Self {
            chunks: chunks
                .map(|(other, chunk)| (*other, chunk.clone()))
                .collect(),
            start: self.start,
            felled: HashSet::new(),
            opened: HashSet::new(),
            cars: Vec::new(),
        }
    }

    pub fn chunk(&self, coord: IVec2) -> Option<&Chunk> {
        self.chunks.get(&coord)
    }

    pub fn chunks(&self) -> impl Iterator<Item = (IVec2, &Chunk)> {
        self.chunks.iter().map(|(coord, chunk)| (*coord, chunk))
    }

    /// Центр стартового тайла в пикселях мира.
    pub fn start_position(&self) -> Vec2 {
        tile_center(self.start)
    }

    /// Сколько клеток от старта, если ходить и наискосок.
    pub fn from_start(&self, tile: IVec2) -> i32 {
        (tile - self.start).abs().max_element()
    }

    /// Тайл мира или `None`, если его чанк не загружен.
    pub fn cell(&self, tile: IVec2) -> Option<Cell> {
        let coord = chunk_of(tile);
        let mut cell = self.chunk(coord)?.cell(tile - coord * CHUNK_SIZE)?;
        if cell.object.is_some() && self.is_felled(tile) {
            cell.object = None;
        }
        Some(cell)
    }

    /// Дерево или куст на этом тайле срублены: теперь здесь можно пройти.
    pub fn fell(&mut self, tile: IVec2) {
        self.felled.insert(tile);
    }

    /// Всё срубленное.
    pub fn felled(&self) -> impl Iterator<Item = IVec2> {
        self.felled.iter().copied()
    }

    pub fn is_felled(&self, tile: IVec2) -> bool {
        self.felled.contains(&tile)
    }

    /// Задевает ли прямоугольник непроходимый тайл. Незагруженный чанк — стена.
    /// Касание границы тайла столкновением не считается.
    pub fn is_rect_blocked(&self, rect: Rect) -> bool {
        self.is_blocked_at(Level::Ground, rect)
    }

    /// То же для того, кто стоит на этом ярусе.
    pub fn is_blocked_at(&self, level: Level, rect: Rect) -> bool {
        let min = (rect.min / TILE_SIZE).floor().as_ivec2();
        let max = (rect.max / TILE_SIZE).ceil().as_ivec2();
        (min.y..max.y)
            .any(|y| (min.x..max.x).any(|x| self.is_tile_in_way(IVec2::new(x, y), level, rect)))
    }

    /// Задевает ли прямоугольник на земле едущую машину.
    pub fn is_car_at(&self, rect: Rect) -> bool {
        let Rect { min, max } = rect;
        let places = [min, max, Vec2::new(min.x, max.y), Vec2::new(max.x, min.y)];
        let mut cars = self.cars.iter();
        cars.any(|car| places.iter().any(|place| car.is_near(*place, 0.0)))
    }

    /// Калитки рядом с точкой мира.
    pub fn gates_near(&self, place: Vec2) -> &[usize] {
        let chunk = self.chunk(chunk_of(tile_at(place)));
        chunk.map_or(&[], |chunk| &chunk.gates)
    }

    pub fn is_gate_open(&self, gate: usize) -> bool {
        self.opened.contains(&gate)
    }

    /// Открывает закрытую калитку и закрывает открытую.
    pub fn turn_gate(&mut self, gate: usize) {
        if !self.opened.remove(&gate) {
            self.opened.insert(gate);
        }
    }

    /// Задевает ли прямоугольник на земле створки калитки.
    pub fn is_gate_at(&self, rect: Rect) -> bool {
        let mut gates = self.gates_near(rect.center()).iter();
        gates.any(|gate| gates::stops(*gate, self.is_gate_open(*gate), rect))
    }

    /// На каком ярусе оказался тот, кто был на `level` и ступил на точку `place`.
    pub fn level_at(&self, place: Vec2, level: Level) -> Level {
        let tile = tile_at(place);
        let coord = chunk_of(tile);
        let deck = self
            .chunk(coord)
            .and_then(|chunk| chunk.decks.get(&(tile - coord * CHUNK_SIZE)));
        let Some(deck) = deck else {
            return Level::Ground;
        };
        let dot = (place - tile.as_vec2() * TILE_SIZE).as_ivec2();
        let is_in = |dots: &Dots| dots[dot.y as usize] >> dot.x & 1 == 1;
        if is_in(&deck.enter) || level == Level::Bridge && is_in(&deck.over) {
            Level::Bridge
        } else {
            Level::Ground
        }
    }

    fn is_tile_in_way(&self, tile: IVec2, level: Level, rect: Rect) -> bool {
        let coord = chunk_of(tile);
        let Some(chunk) = self.chunk(coord) else {
            return true;
        };
        let local = tile - coord * CHUNK_SIZE;
        let is_solid = || self.cell(tile).is_none_or(Cell::is_solid);
        let deck = chunk.decks.get(&local).filter(|_| level == Level::Bridge);
        let dots = match (chunk.dots.get(&local), deck) {
            (None, None) => return is_solid(),
            (Some(dots), None) => *dots,
            (dots, Some(deck)) => {
                let ground = |row: usize| match dots {
                    Some(dots) => dots[row],
                    None if is_solid() => u16::MAX,
                    None => 0,
                };
                std::array::from_fn(|row| {
                    ground(row) & !deck.over[row] | deck.over[row] & !deck.open[row]
                })
            }
        };
        let side = TILE_SIZE as i32;
        let low = (rect.min.floor().as_ivec2() - tile * side).max(IVec2::ZERO);
        let high = (rect.max.ceil().as_ivec2() - tile * side).min(IVec2::splat(side));
        let columns = (low.x..high.x).fold(0_u32, |columns, x| columns | 1 << x);
        (low.y..high.y).any(|y| u32::from(dots[y as usize]) & columns != 0)
    }
}

/// Все загруженные тайлы, до которых можно дойти от старта.
#[cfg(test)]
pub fn reachable(map: &WorldMap) -> HashSet<IVec2> {
    flood(map.start, |tile| map.cell(tile))
        .into_iter()
        .map(|(tile, _)| tile)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::drawn_map::parse;

    #[test]
    fn negative_tiles_belong_to_negative_chunks() {
        assert_eq!(chunk_of(IVec2::new(-1, 16)), IVec2::new(-1, 1));
        assert_eq!(chunk_of(IVec2::new(-16, 15)), IVec2::new(-1, 0));
        assert_eq!(chunk_of(IVec2::new(-17, 0)), IVec2::new(-2, 0));
        assert_eq!(tile_at(Vec2::new(-0.5, 16.0)), IVec2::new(-1, 1));
    }

    #[test]
    fn chunk_cells_report_their_own_coordinates() {
        let mut chunk = Chunk::from_fn(|_| Cell::empty(Ground::Grass));
        let place = IVec2::new(3, 11);
        chunk.cell_mut(place).ground = Ground::Water;
        for (local, cell) in chunk.cells() {
            assert_eq!(chunk.cell(local), Some(cell));
            assert_eq!(cell.ground == Ground::Water, local == place);
        }
        assert_eq!(chunk.cell(IVec2::new(16, 0)), None);
        assert_eq!(chunk.cell(IVec2::new(0, -1)), None);
    }

    #[test]
    fn unloaded_chunk_is_a_wall() {
        let mut map = WorldMap::new(IVec2::ZERO);
        let spot = Rect::new(4.0, 4.0, 12.0, 12.0);
        assert!(map.is_rect_blocked(spot));
        map.insert(IVec2::ZERO, Chunk::from_fn(|_| Cell::empty(Ground::Sand)));
        assert!(!map.is_rect_blocked(spot));
        map.remove(IVec2::ZERO);
        assert!(map.is_rect_blocked(spot));
    }

    #[test]
    fn felled_tree_lets_pass_even_after_its_chunk_is_loaded_again() {
        let mut map = parse(&["@T"]);
        let tree = Rect::new(20.0, 4.0, 28.0, 12.0);
        assert!(map.is_rect_blocked(tree));
        map.fell(IVec2::X);
        assert!(!map.is_rect_blocked(tree));
        let chunk = map.chunk(IVec2::ZERO).unwrap().clone();
        assert_eq!(chunk.cell(IVec2::X).unwrap().object, Some(Object::Tree));
        map.remove(IVec2::ZERO);
        assert!(map.is_rect_blocked(tree));
        map.insert(IVec2::ZERO, chunk);
        assert!(!map.is_rect_blocked(tree));
    }

    #[test]
    fn touching_a_wall_is_not_a_collision() {
        let map = parse(&["@T"]);
        assert!(!map.is_rect_blocked(Rect::new(4.0, 4.0, 16.0, 12.0)));
        assert!(map.is_rect_blocked(Rect::new(4.0, 4.0, 16.1, 12.0)));
    }
}
