//! Процедурный мир без края. Чанк зависит только от seed и своих координат,
//! поэтому его можно выгрузить и построить заново точно таким же.
//!
//! Проходимость следует из построения: у соседних чанков общие ворота, а от ворот
//! до середины чанка всегда проложена дорога. Ворот нет только там, где граница целиком
//! в воде и рядом есть обход посуше: связь чанков от этого не рвётся. Источники ставятся
//! только там, куда можно дойти от середины.
//!
//! Дорога ищет самый лёгкий путь: обходит воду и скалы, огибает рощи. Если воду не обойти,
//! через неё ведёт брод, а скала расступается.

use std::{cmp::Reverse, collections::BinaryHeap};

use bevy::math::{IVec2, Vec2Swizzles as _};

use super::{
    alley,
    biome::Biome,
    map::{CHUNK_SIZE, Cell, Chunk, Ground, ItemSpot, Object},
    noise::{chance, hash, smooth},
};
use crate::{
    phrases::PHRASES_PER_TRACK,
    synth::{SOURCES, Source, bank::Track},
};

/// Ниже этого вода, между ним и `FOREST_LEVEL` песок, выше лес.
const SAND_LEVEL: f32 = 0.30;
const FOREST_LEVEL: f32 = 0.45;

/// Вокруг старта всегда лес, а на таком расстоянии от него всегда есть пляж.
const START_FOREST_RADIUS: f32 = 24.0;
const NEAR_BEACH_DISTANCE: i32 = 34;
const NEAR_BEACH_RADIUS: f32 = 18.0;

/// Поляна вокруг старта, на которой ничего не загораживает путь.
const CLEARING: i32 = 5;
/// Источники у старта не дальше этого.
pub const STARTER_RADIUS: i32 = 5;
const STARTER_DISTANCE: std::ops::RangeInclusive<i32> = 2..=STARTER_RADIUS;
/// Бочка, бас и мелодия всегда ждут у старта, а аккорды даёт фонарь.
const STARTERS: [(u32, &str); 3] = [
    (salt::ITEM, "kick"),
    (salt::STARTER_BASS, "bass"),
    (salt::STARTER_LEAD, "synth"),
];
/// Столько клеток между источниками там, где их нужно много, и в остальном мире.
const SMALL_GAP: i32 = 3;
const ITEM_GAP: i32 = 5;
/// Источники чанка по порядку: каждому своё случайное место. Вокруг старта их два, у ближнего пляжа четыре.
const ITEM_SALTS: [u32; 4] = [
    salt::ITEM,
    salt::SECOND_ITEM,
    salt::THIRD_ITEM,
    salt::FOURTH_ITEM,
];
const NEAR_START_ITEMS: usize = 2;
const NEAR_BEACH_ITEMS: usize = 4;

const LANTERN_CHANCE: f32 = 0.6;

/// Кучи листьев и клады в песке. У старта и у ближнего пляжа они есть всегда.
const PILES: [(u32, f32); 2] = [(salt::PILE, 0.7), (salt::SECOND_PILE, 0.35)];
const UNDER_PILE_CHANCE: f32 = 0.5;
const BURIED_CHANCE: f32 = 0.5;
/// Ближе к другому источнику клада не бывает, иначе не видно, кто из них поёт.
const HIDDEN_GAP: i32 = 2;
const BROOK_CHANCE: f32 = 0.6;

/// Насколько легко пройти по клетке: дорога выбирает путь с наименьшей суммой.
mod cost {
    /// По уже проложенной дороге: поэтому дороги сливаются, а не идут рядом.
    pub const ROAD: i32 = 3;
    pub const OPEN: i32 = 10;
    /// Случайные добавки: пятна заставляют дорогу петлять, мелочь ломает прямые.
    pub const BENDS: f32 = 34.0;
    pub const WANDER: f32 = 8.0;
    pub const THICKET: i32 = 12;
    /// У самой воды и у самой скалы: пусть между ними и тропой остаётся место.
    pub const EDGE: i32 = 8;
    pub const ROCK: i32 = 60;
    pub const WATER: i32 = 150;
}

/// Скалы стоят там, где шум выше этого. Гряды вытянуты с запада на восток: так видно обрыв.
const ROCK_LEVEL: f32 = 0.645;
const ROCK_SPOTS: f32 = 13.0;
/// Ближе к старту скал нет.
const ROCK_FREE_RADIUS: i32 = 9;
/// Обход вокруг воды ищется не дальше стольких чанков.
const DETOUR: i32 = 2;
/// Чуть больше двух клеток снизу занимает обрыв, выше — дёрн. Ниже и уже этого скала не бывает.
const ROCK_SIDE: i32 = 3;
const CLIFF_HEIGHT: i32 = 2;

const SIDES: [IVec2; 4] = [IVec2::X, IVec2::Y, IVec2::NEG_X, IVec2::NEG_Y];

/// Назначения случайных чисел, чтобы они не повторяли друг друга.
mod salt {
    pub const LAND: u32 = 1;
    pub const LAND_DETAIL: u32 = 2;
    pub const GROUND: u32 = 3;
    pub const OBJECT: u32 = 4;
    pub const GROVE: u32 = 5;
    pub const HUB_X: u32 = 6;
    pub const HUB_Y: u32 = 7;
    /// Занимает два числа: для вертикальных и горизонтальных границ.
    pub const GATE: u32 = 8;
    pub const TRAIL: u32 = 10;
    pub const WALK: u32 = 12;
    pub const ITEM: u32 = 13;
    pub const SECOND_ITEM: u32 = 14;
    pub const KIND: u32 = 15;
    pub const BEACH_SIDE: u32 = 16;
    pub const LANTERN: u32 = 17;
    pub const PHRASE: u32 = 18;
    pub const STARTER_BASS: u32 = 19;
    pub const STARTER_LEAD: u32 = 20;
    pub const THIRD_ITEM: u32 = 21;
    pub const FOURTH_ITEM: u32 = 22;
    pub const PILE: u32 = 23;
    pub const SECOND_PILE: u32 = 24;
    pub const UNDER_PILE: u32 = 25;
    pub const BURIED: u32 = 26;
    pub const BROOK: u32 = 27;
    pub const ROCK: u32 = 28;
    pub const ROCK_DETAIL: u32 = 29;
    pub const ROCK_LIFE: u32 = 50;
    pub const ROCK_FOOT: u32 = 51;
    pub const BENDS: u32 = 52;
    pub const COTTAGE: u32 = 53;
}

#[derive(Debug, Clone, Copy)]
pub struct Generator {
    seed: u32,
    near_beach: IVec2,
    kind: MapKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MapKind {
    Wild,
    Alley,
    Ramon,
}

impl Generator {
    pub fn new(seed: u32) -> Self {
        let side = SIDES[hash(seed, salt::BEACH_SIDE, IVec2::ZERO) as usize % SIDES.len()];
        Self {
            seed,
            near_beach: side * NEAR_BEACH_DISTANCE,
            kind: MapKind::Wild,
        }
    }

    /// Тестовая карта: дорога из [`alley`]. От номера зависят только мелочи.
    pub fn alley(seed: u32) -> Self {
        Self {
            kind: MapKind::Alley,
            ..Self::new(seed)
        }
    }

    pub(super) fn ramon(seed: u32) -> Self {
        Self {
            kind: MapKind::Ramon,
            ..Self::new(seed)
        }
    }

    pub(super) fn is_ramon(&self) -> bool {
        self.kind == MapKind::Ramon
    }

    pub fn seed(&self) -> u32 {
        self.seed
    }

    pub fn start(&self) -> IVec2 {
        match self.kind {
            MapKind::Wild => self.crossing(IVec2::ZERO),
            MapKind::Alley => alley::START,
            MapKind::Ramon => super::ramon::START,
        }
    }

    /// Высота суши от 0 до 1: внизу вода, вверху лес.
    pub(super) fn land(&self, tile: IVec2) -> f32 {
        let hill = |center: IVec2, radius: f32| {
            let distance = (tile - center).as_vec2().length();
            (1.0 - distance / radius).max(0.0)
        };
        0.7 * smooth(self.seed, salt::LAND, tile, 26.0)
            + 0.3 * smooth(self.seed, salt::LAND_DETAIL, tile, 8.0)
            + 1.2 * hill(self.start(), START_FOREST_RADIUS)
            - 0.9 * hill(self.near_beach, NEAR_BEACH_RADIUS)
    }

    /// Вода считается частью пляжа.
    pub fn biome(&self, tile: IVec2) -> Biome {
        if self.kind == MapKind::Wild && self.land(tile) < FOREST_LEVEL {
            Biome::Beach
        } else {
            Biome::Forest
        }
    }

    pub fn chunk(&self, coord: IVec2) -> Chunk {
        match self.kind {
            MapKind::Alley => return alley::chunk(coord),
            MapKind::Ramon => return super::ramon::chunk(coord),
            MapKind::Wild => {}
        }
        let origin = coord * CHUNK_SIZE;
        let mut chunk = Chunk::from_fn(|local| self.wild_cell(origin + local));

        let hub = self.hub(coord);
        let mut roads = vec![hub];
        let mut trails = Vec::new();
        for side in SIDES {
            if !self.is_linked(coord, side) {
                continue;
            }
            let road = self.road(coord, side, hub, &chunk, &roads);
            if let Some(surface) = self.trail(coord, side) {
                trails.extend(
                    road.iter()
                        .chain([&hub])
                        .map(|tile| (*tile - origin, surface)),
                );
            }
            roads.extend(road);
        }
        // Перекрёсток без дорог в воде не нужен.
        let laid = roads.len() > 1 || self.dry_hub(coord).is_some();
        for tile in roads.iter().filter(|_| laid) {
            clear_way(&mut chunk, *tile - origin);
            self.push_rocks_back(origin, &mut chunk, *tile - origin);
        }
        self.shape_rocks(origin, &mut chunk);
        self.settle_rocks(origin, &mut chunk, &roads);
        if !laid {
            // Посреди моря: дорог сюда нет, значит, и искать здесь нечего.
            return chunk;
        }
        for (local, surface) in trails {
            paint_trail(&mut chunk, local, surface);
        }
        chunk.items = self.items(coord, &chunk, hub, &roads);
        chunk.lantern = self.lantern(coord, &chunk, hub, &roads);
        self.hide_finds(coord, &mut chunk, hub, &roads);
        if coord.abs().max_element() <= 1 || chance(self.seed, salt::COTTAGE, coord) < 0.25 {
            place_cottage(&mut chunk, origin, hub, &roads);
        }
        lay_covers(origin, &mut chunk);
        chunk
    }

    /// Местность до того, как по ней проложили дороги.
    fn wild_cell(&self, tile: IVec2) -> Cell {
        let land = self.land(tile);
        let look = chance(self.seed, salt::GROUND, tile);
        let luck = chance(self.seed, salt::OBJECT, tile);
        if land < SAND_LEVEL {
            return Cell::empty(Ground::Water);
        }
        if self.is_rocky(tile) {
            return Cell::empty(Ground::Rock);
        }
        if land < FOREST_LEVEL {
            return Cell {
                ground: if look < 0.06 {
                    Ground::Shells
                } else {
                    Ground::Sand
                },
                object: match luck {
                    luck if luck < 0.05 => Some(Object::Pine),
                    luck if luck < 0.07 => Some(Object::Stone),
                    _ => None,
                },
            };
        }

        let to_start = (tile - self.start()).abs().max_element();
        // Деревья растут рощами, между ними поляны.
        let trees = if smooth(self.seed, salt::GROVE, tile, 6.0) > 0.62 {
            0.6
        } else {
            0.05
        };
        Cell {
            ground: match look {
                look if look < 0.12 => Ground::TallGrass,
                look if look < 0.18 => Ground::Flowers,
                _ => Ground::Grass,
            },
            object: match luck {
                _ if to_start <= CLEARING => None,
                luck if luck < trees => Some(Object::Tree),
                luck if luck < trees + 0.03 => Some(Object::Bush),
                luck if luck < trees + 0.05 => Some(Object::Stone),
                _ => None,
            },
        }
    }

    /// Растут ли здесь скалы, пока по чанку не проложены дороги.
    fn is_rocky(&self, tile: IVec2) -> bool {
        if (tile - self.start()).abs().max_element() <= ROCK_FREE_RADIUS {
            return false;
        }
        let stretched = tile * IVec2::new(1, 2);
        let ridge = 0.8 * smooth(self.seed, salt::ROCK, stretched, ROCK_SPOTS)
            + 0.2 * smooth(self.seed, salt::ROCK_DETAIL, stretched, 5.0);
        ridge > ROCK_LEVEL && self.land(tile) >= SAND_LEVEL
    }

    /// Можно ли здесь пройти, не переходя воду и не прорубая скалу.
    fn is_open(&self, tile: IVec2) -> bool {
        self.land(tile) >= SAND_LEVEL && !self.is_rocky(tile)
    }

    /// Случайное место посреди чанка.
    fn crossing(&self, coord: IVec2) -> IVec2 {
        let offset = |salt| 5 + (hash(self.seed, salt, coord) % 6) as i32;
        coord * CHUNK_SIZE + IVec2::new(offset(salt::HUB_X), offset(salt::HUB_Y))
    }

    /// Где сходятся дороги чанка: ближайшая к его середине суша, если она вообще есть.
    fn hub(&self, coord: IVec2) -> IVec2 {
        self.dry_hub(coord).unwrap_or_else(|| self.crossing(coord))
    }

    fn dry_hub(&self, coord: IVec2) -> Option<IVec2> {
        let middle = self.crossing(coord);
        if coord == IVec2::ZERO || self.is_open(middle) {
            return Some(middle);
        }
        let origin = coord * CHUNK_SIZE;
        // Край чанка не подходит: вокруг перекрёстка нужно место.
        (0..CHUNK_SIZE * CHUNK_SIZE)
            .map(|index| IVec2::new(index % CHUNK_SIZE, index / CHUNK_SIZE))
            .filter(|local| local.min_element() >= 2 && local.max_element() < CHUNK_SIZE - 2)
            .map(|local| origin + local)
            .filter(|tile| self.is_open(*tile))
            .min_by_key(|tile| (*tile - middle).length_squared())
    }

    /// Граница принадлежит двум чанкам, и оба должны видеть её одинаково.
    fn border(coord: IVec2, side: IVec2) -> (IVec2, u32) {
        (coord + side.min(IVec2::ZERO), side.y.unsigned_abs())
    }

    /// Есть ли дорога к соседу. Тупиковый брод в чанк, где одна вода, никуда не ведёт.
    fn is_linked(&self, coord: IVec2, side: IVec2) -> bool {
        let is_dead_end = |coord| {
            let ways = SIDES.iter().filter(|side| self.is_kept(coord, **side));
            self.dry_hub(coord).is_none() && ways.count() < 2
        };
        self.is_kept(coord, side) && !is_dead_end(coord) && !is_dead_end(coord + side)
    }

    /// Лишний брод: его концы уже связаны границами, которые мельче. Самая глубокая граница
    /// любого кольца не нужна, поэтому без лишних бродов весь мир остаётся связным.
    fn is_kept(&self, coord: IVec2, side: IVec2) -> bool {
        let depth = |coord: IVec2, side: IVec2| {
            let (border, axis) = Self::border(coord, side);
            let (_, height) = self.pass(border, axis);
            // Высота целым числом и место: двух одинаковых границ не бывает.
            let deep = height.map_or(0, |height| ((1.0 - height) * 1e6) as i32);
            (deep, border.x, border.y, axis)
        };
        let own = depth(coord, side);
        if own.0 == 0 {
            return true;
        }
        // Окно вокруг границы одно и то же для обоих её чанков.
        let (first, _) = Self::border(coord, side);
        let last = first + side.abs();
        let mut seen = vec![coord];
        let mut next = 0;
        while next < seen.len() {
            let from = seen[next];
            next += 1;
            for step in SIDES {
                let near = from + step;
                let inside = near.cmpge(first - DETOUR).all() && near.cmple(last + DETOUR).all();
                if !inside || seen.contains(&near) || depth(from, step) >= own {
                    continue;
                }
                if near == coord + side {
                    return false;
                }
                seen.push(near);
            }
        }
        true
    }

    /// Клетка чанка у границы, через которую проходит дорога к соседу.
    fn gate(&self, coord: IVec2, side: IVec2) -> IVec2 {
        let (border, axis) = Self::border(coord, side);
        let (along, _) = self.pass(border, axis);
        let across = if side.max_element() > 0 {
            CHUNK_SIZE - 1
        } else {
            0
        };
        let local = if axis == 0 {
            IVec2::new(across, along)
        } else {
            IVec2::new(along, across)
        };
        coord * CHUNK_SIZE + local
    }

    /// Где на границе удобнее всего пройти. На суше, если там есть хоть немного суши,
    /// иначе там, где мельче всего: тогда второе число — высота дна.
    fn pass(&self, border: IVec2, axis: u32) -> (i32, Option<f32>) {
        let wanted = 2 + (hash(self.seed, salt::GATE + axis, border) % 12) as i32;
        // Граница глазами левого или нижнего чанка: клетки по обе стороны от неё.
        let out = if axis == 0 { IVec2::X } else { IVec2::Y };
        let both = |along: i32| {
            let tile = border * CHUNK_SIZE + out * (CHUNK_SIZE - 1) + out.yx() * along;
            [tile, tile + out]
        };
        let is_open = |along: &i32| both(*along).iter().all(|tile| self.is_open(*tile));
        let height = |along: i32| {
            let [near, far] = both(along).map(|tile| self.land(tile));
            near.min(far)
        };
        let along = 2..CHUNK_SIZE - 2;
        let dry = along.clone().filter(is_open);
        if let Some(along) = dry.min_by_key(|along| ((along - wanted).abs(), *along)) {
            return (along, None);
        }
        let shallow = along.max_by(|a, b| height(*a).total_cmp(&height(*b)));
        let along = shallow.unwrap_or(wanted);
        // Скала расступится, она не вода.
        let height = height(along);
        (along, (height < SAND_LEVEL).then_some(height))
    }

    /// Видна ли на дороге тропинка: иначе это просто свободный проход.
    fn trail(&self, coord: IVec2, side: IVec2) -> Option<Ground> {
        let (border, axis) = Self::border(coord, side);
        match chance(self.seed, salt::TRAIL + axis, border) {
            n if n < 0.4 => Some(Ground::Path),
            n if n < 0.7 => Some(Ground::Gravel),
            _ => None,
        }
    }

    /// Самая лёгкая дорога от ворот к середине, без самой середины. `laid` — уже проложенные.
    fn road(
        &self,
        coord: IVec2,
        side: IVec2,
        hub: IVec2,
        chunk: &Chunk,
        laid: &[IVec2],
    ) -> Vec<IVec2> {
        let origin = coord * CHUNK_SIZE;
        let place = |local: IVec2| (local.y * CHUNK_SIZE + local.x) as usize;
        let price = |local: IVec2| {
            let cell = chunk.cell(local)?;
            let tile = origin + local;
            if laid.contains(&tile) {
                return Some(cost::ROAD);
            }
            let ground = match cell.ground {
                Ground::Water => cost::WATER,
                Ground::Rock => cost::ROCK,
                _ => cost::OPEN,
            };
            let near_edge = SIDES.iter().any(|step| {
                let near = chunk.cell(local + step);
                near.is_some_and(|near| matches!(near.ground, Ground::Water | Ground::Rock))
            });
            let wander = chance(self.seed, salt::WALK, tile) * cost::WANDER
                + smooth(self.seed, salt::BENDS, tile, 4.0) * cost::BENDS;
            let thicket = i32::from(cell.object.is_some()) * cost::THICKET;
            Some(ground + wander as i32 + thicket + i32::from(near_edge) * cost::EDGE)
        };

        // Волна идёт от середины, поэтому следующий шаг дороги — откуда она пришла.
        let (gate, hub) = (self.gate(coord, side) - origin, hub - origin);
        let mut next: Vec<Option<IVec2>> = vec![None; (CHUNK_SIZE * CHUNK_SIZE) as usize];
        next[place(hub)] = Some(hub);
        let mut wave = BinaryHeap::from([Reverse((0, hub.to_array(), hub.to_array()))]);
        let mut done = vec![false; next.len()];
        while let Some(Reverse((sum, tile, from))) = wave.pop() {
            let (tile, from) = (IVec2::from(tile), IVec2::from(from));
            if std::mem::replace(&mut done[place(tile)], true) {
                continue;
            }
            next[place(tile)] = Some(from);
            if tile == gate {
                break;
            }
            for near in SIDES.map(|step| tile + step) {
                if let Some(price) = price(near)
                    && !done[place(near)]
                {
                    wave.push(Reverse((sum + price, near.to_array(), tile.to_array())));
                }
            }
        }
        let mut road = Vec::new();
        let mut tile = gate;
        while tile != hub {
            road.push(origin + tile);
            tile = next[place(tile)].expect("волна дошла до ворот");
        }
        road
    }

    /// Отодвигает скалы от дороги: ущелье в одну клетку выглядит щелью.
    fn push_rocks_back(&self, origin: IVec2, chunk: &mut Chunk, local: IVec2) {
        for index in 0..9 {
            let near = local + IVec2::new(index % 3, index / 3) - 1;
            let cell = chunk.cell(near);
            if cell.is_some_and(|cell| cell.ground == Ground::Rock) {
                self.break_rock(origin, chunk, near);
            }
        }
    }

    /// Убирает обломки, на которых не поместился бы обрыв.
    fn shape_rocks(&self, origin: IVec2, chunk: &mut Chunk) {
        // Что стоит у соседа, отсюда не видно, поэтому каждая часть скалы держится сама.
        let is_rock = |chunk: &Chunk, local: IVec2| {
            let cell = chunk.cell(local);
            cell.is_some_and(|cell| cell.ground == Ground::Rock)
        };
        let run = |chunk: &Chunk, local: IVec2, step: IVec2| {
            let far = |step: IVec2| {
                (1..ROCK_SIDE)
                    .take_while(|count| is_rock(chunk, local + step * *count))
                    .count() as i32
            };
            1 + far(step) + far(-step)
        };
        loop {
            let scraps: Vec<_> = chunk
                .cells()
                .filter(|(_, cell)| cell.ground == Ground::Rock)
                .map(|(local, _)| local)
                .filter(|local| {
                    [IVec2::X, IVec2::Y]
                        .into_iter()
                        .any(|step| run(chunk, *local, step) < ROCK_SIDE)
                })
                .collect();
            if scraps.is_empty() {
                break;
            }
            for local in scraps {
                self.break_rock(origin, chunk, local);
            }
        }
    }

    /// На месте скалы остаётся трава или песок.
    fn break_rock(&self, origin: IVec2, chunk: &mut Chunk, local: IVec2) {
        let ground = match self.biome(origin + local) {
            Biome::Forest => Ground::Grass,
            Biome::Beach => Ground::Sand,
        };
        *chunk.cell_mut(local) = Cell::empty(ground);
    }

    /// Наверху скалы растут деревья и кусты, у подножия — кусты и отколовшиеся валуны.
    fn settle_rocks(&self, origin: IVec2, chunk: &mut Chunk, roads: &[IVec2]) {
        for index in 0..CHUNK_SIZE * CHUNK_SIZE {
            let local = IVec2::new(index % CHUNK_SIZE, index / CHUNK_SIZE);
            let tile = origin + local;
            let is_rock = |local: IVec2| {
                let cell = chunk.cell(local);
                cell.is_some_and(|cell| cell.ground == Ground::Rock)
            };
            let cell = chunk.cell(local).expect("клетка внутри чанка");
            let object = match cell.ground {
                Ground::Rock => {
                    // Не у самого края: ствол стоит на дёрне, а не на обрыве.
                    let is_top = (1..=CLIFF_HEIGHT).all(|down| is_rock(local - IVec2::Y * down))
                        && is_rock(local + IVec2::X)
                        && is_rock(local - IVec2::X);
                    match chance(self.seed, salt::ROCK_LIFE, tile) {
                        luck if is_top && luck < 0.38 => Some(Object::Tree),
                        luck if is_top && luck < 0.55 => Some(Object::Bush),
                        _ => None,
                    }
                }
                Ground::Water | Ground::Ford => None,
                _ if !is_rock(local + IVec2::Y) || roads.contains(&tile) => continue,
                ground => {
                    let is_sand = matches!(ground, Ground::Sand | Ground::Shells);
                    match chance(self.seed, salt::ROCK_FOOT, tile) {
                        luck if luck < 0.18 => Some(Object::Stone),
                        luck if luck < 0.5 && !is_sand => Some(Object::Bush),
                        _ => None,
                    }
                }
            };
            chunk.cell_mut(local).object = object;
        }
    }

    fn items(&self, coord: IVec2, chunk: &Chunk, hub: IVec2, roads: &[IVec2]) -> Vec<ItemSpot> {
        let origin = coord * CHUNK_SIZE;
        // Источник стоит рядом с тропой, а не на ней.
        let on_way = |local| {
            let cell = chunk.cell(local);
            cell.is_some_and(|cell| {
                matches!(cell.ground, Ground::Path | Ground::Gravel | Ground::Ford)
            })
        };
        let free: Vec<_> = chunk
            .reachable_from(hub - origin)
            .into_iter()
            .map(|local| origin + local)
            .filter(|tile| !roads.contains(tile) && !on_way(*tile - origin))
            .collect();
        // Случайное свободное место не ближе `gap` клеток к уже занятым.
        let pick = |salt, items: &[ItemSpot], gap: i32, suits: &dyn Fn(IVec2) -> bool| {
            let apart = |tile: IVec2| items.iter().all(|item| distance(tile, item.tile) >= gap);
            let tiles = free.iter().copied();
            let tiles: Vec<_> = tiles.filter(|tile| apart(*tile) && suits(*tile)).collect();
            let index = hash(self.seed, salt, coord) as usize % tiles.len().max(1);
            tiles.get(index).copied()
        };

        let mut items = Vec::new();
        if let Some((biome, count, place)) = self.place_near_start(coord) {
            let sources = sources_of(biome);
            let at_home = |tile| self.biome(tile) == biome;
            for (number, salt) in ITEM_SALTS.into_iter().take(count).enumerate() {
                let source = sources[(place * count + number) % sources.len()];
                let tile = pick(salt, &items, SMALL_GAP, &at_home);
                items.extend(tile.map(|tile| self.spot(tile, source)));
            }
            return items;
        }
        if coord == IVec2::ZERO {
            let near = |tile| STARTER_DISTANCE.contains(&distance(tile, hub));
            for (salt, id) in STARTERS {
                let source = Source::find(id).expect("источник есть в списке");
                let tile = pick(salt, &items, SMALL_GAP, &near);
                items.extend(tile.map(|tile| self.spot(tile, source)));
            }
        } else {
            let tile = pick(salt::ITEM, &items, ITEM_GAP, &|_| true);
            items.extend(tile.map(|tile| self.item(coord, tile, 0)));
        }
        if chance(self.seed, salt::SECOND_ITEM, coord) < 0.5 {
            let tile = pick(salt::SECOND_ITEM, &items, ITEM_GAP, &|_| true);
            items.extend(tile.map(|tile| self.item(coord, tile, 1)));
        }
        items
    }

    /// Чанки вокруг старта и у ближнего пляжа раздают источники своей местности по порядку,
    /// чтобы недалеко нашёлся каждый. Возвращает местность, сколько в чанке источников и его номер в очереди.
    fn place_near_start(&self, coord: IVec2) -> Option<(Biome, usize, usize)> {
        if let Some(place) = self.near_beach_place(coord) {
            return Some((Biome::Beach, NEAR_BEACH_ITEMS, place));
        }
        let mut ring = (-1..=1)
            .flat_map(|y| (-1..=1).map(move |x| IVec2::new(x, y)))
            .filter(|near| *near != IVec2::ZERO && self.near_beach_place(*near).is_none());
        let place = ring.position(|near| near == coord)?;
        Some((Biome::Forest, NEAR_START_ITEMS, place))
    }

    /// Номер чанка среди четырёх, которые сходятся у ближнего пляжа.
    fn near_beach_place(&self, coord: IVec2) -> Option<usize> {
        let corner = (self.near_beach.as_vec2() / CHUNK_SIZE as f32).round();
        let place = coord - corner.as_ivec2() + 1;
        let inside = place.min_element() >= 0 && place.max_element() < 2;
        inside.then_some((place.y * 2 + place.x) as usize)
    }

    /// Фонарь у перекрёстка: у старта и у ближнего пляжа всегда, дальше не в каждом чанке.
    fn lantern(
        &self,
        coord: IVec2,
        chunk: &Chunk,
        hub: IVec2,
        roads: &[IVec2],
    ) -> Option<ItemSpot> {
        let near_beach = self.near_beach_place(coord).is_some();
        let needed = near_beach || coord == IVec2::ZERO;
        if !needed && chance(self.seed, salt::LANTERN, coord) > LANTERN_CHANCE {
            return None;
        }
        let reached = chunk.reachable_from(hub - coord * CHUNK_SIZE);
        let suits = |tile: &IVec2| {
            reached.contains(&(*tile - coord * CHUNK_SIZE))
                && !roads.contains(tile)
                && chunk.items.iter().all(|item| item.tile != *tile)
        };
        // Сначала места выше дороги: там фонарь не закрывает героя.
        let around = |middle: IVec2| {
            (-1..=1)
                .rev()
                .flat_map(move |y| (-1..=1).map(move |x| middle + IVec2::new(x, y)))
        };
        // Если перекрёсток у ближнего пляжа оказался в лесу, фонарь стоит дальше у дороги, на песке.
        let on_beach = roads
            .iter()
            .filter(|_| near_beach)
            .flat_map(|tile| around(*tile))
            .filter(|tile| self.biome(*tile) == Biome::Beach)
            .find(suits);
        let tile = on_beach.or_else(|| around(hub).find(suits))?;
        let biome = self.biome(tile);
        let source = SOURCES
            .iter()
            .position(|source| source.is_lantern() && source.home == biome)?;
        Some(self.spot(tile, source))
    }

    /// Насыпает кучи листьев и прячет источники под ними и в песке.
    fn hide_finds(&self, coord: IVec2, chunk: &mut Chunk, hub: IVec2, roads: &[IVec2]) {
        let origin = coord * CHUNK_SIZE;
        let mut free = chunk.reachable_from(hub - origin);
        free.retain(|local| {
            let tile = origin + *local;
            !roads.contains(&tile)
                && chunk
                    .sources()
                    .all(|source| distance(source.tile, tile) >= HIDDEN_GAP)
        });
        let pick = |salt, taken: &[IVec2], grounds: &[Ground]| {
            let suits = |local: &&IVec2| {
                let ground = chunk.cell(**local).map(|cell| cell.ground);
                ground.is_some_and(|ground| grounds.contains(&ground))
                    && taken
                        .iter()
                        .all(|tile| distance(*tile, origin + **local) >= HIDDEN_GAP)
            };
            let tiles: Vec<_> = free.iter().filter(suits).collect();
            let index = hash(self.seed, salt, coord) as usize % tiles.len().max(1);
            tiles.get(index).map(|local| origin + **local)
        };

        let at_start = coord == IVec2::ZERO;
        let mut piles = Vec::new();
        for (salt, likely) in PILES {
            let wanted = at_start || chance(self.seed, salt, coord) < likely;
            let tile = pick(salt, &piles, &[Ground::Grass]).filter(|_| wanted);
            piles.extend(tile);
        }
        let mut hidden = Vec::new();
        let under_pile = at_start || chance(self.seed, salt::UNDER_PILE, coord) < UNDER_PILE_CHANCE;
        hidden.extend(piles.first().filter(|_| under_pile).copied());
        let buried = self.near_beach_place(coord).is_some()
            || chance(self.seed, salt::BURIED, coord) < BURIED_CHANCE;
        hidden.extend(pick(salt::BURIED, &piles, &[Ground::Sand]).filter(|_| buried));
        chunk.hidden = hidden
            .into_iter()
            .map(|tile| self.item(coord, tile, 2))
            .collect();
        chunk.piles = piles;
    }

    /// Может ли в чанке начаться ручей: дальше решает местность.
    pub(super) fn wants_brook(&self, coord: IVec2) -> bool {
        self.kind == MapKind::Wild
            && (self.near_beach_place(coord).is_some()
                || chance(self.seed, salt::BROOK, coord) < BROOK_CHANCE)
    }

    /// Источники местности чередуются от чанка к чанку, чтобы рядом были разные.
    fn item(&self, coord: IVec2, tile: IVec2, number: i32) -> ItemSpot {
        let sources = sources_of(self.biome(tile));
        let shift = (hash(self.seed, salt::KIND, IVec2::ZERO) % 64) as i32;
        let turn = coord.x + 2 * coord.y + number + shift;
        self.spot(
            tile,
            sources[turn.rem_euclid(sources.len() as i32) as usize],
        )
    }

    fn spot(&self, tile: IVec2, source: usize) -> ItemSpot {
        ItemSpot {
            tile,
            source,
            phrase: hash(self.seed, salt::PHRASE, tile) as usize % PHRASES_PER_TRACK,
        }
    }
}

/// Источники местности без фонаря: он стоит у перекрёстков.
fn sources_of(biome: Biome) -> Vec<usize> {
    (0..SOURCES.len())
        .filter(|source| SOURCES[*source].home == biome && !SOURCES[*source].is_lantern())
        .collect()
}

/// Двор в пять клеток шириной. От дороги к двери идёт свободный проход.
fn place_cottage(chunk: &mut Chunk, origin: IVec2, hub: IVec2, roads: &[IVec2]) {
    for &road in roads {
        let gate = road - origin + IVec2::Y;
        let Some(Ground::Path | Ground::Gravel) = chunk.cell(gate - IVec2::Y).map(|c| c.ground)
        else {
            continue;
        };
        let yard = (0..4).flat_map(|y| (-2..=2).map(move |x| IVec2::new(x, y)));
        let free = |offset: IVec2| {
            let local = gate + offset;
            let tile = origin + local;
            local.min_element() > 0
                && local.max_element() < CHUNK_SIZE - 1
                && chunk.cell(local).is_some_and(|c| {
                    matches!(
                        c.ground,
                        Ground::Grass | Ground::Flowers | Ground::TallGrass
                    )
                })
                && !roads.contains(&tile)
                && !chunk.is_taken(tile)
        };
        if !yard.clone().all(free) {
            continue;
        }
        let mut next = chunk.clone();
        for offset in yard {
            let cell = next.cell_mut(gate + offset);
            *cell = super::cottage::cell(offset);
        }
        let reached = next.reachable_from(hub - origin);
        if next
            .sources()
            .chain(&next.hidden)
            .all(|spot| reached.contains(&(spot.tile - origin)))
            && next
                .piles
                .iter()
                .all(|tile| reached.contains(&(*tile - origin)))
        {
            *chunk = next;
            return;
        }
    }
}

/// Сколько клеток между тайлами, если ходить и наискосок.
fn distance(a: IVec2, b: IVec2) -> i32 {
    (a - b).abs().max_element()
}

/// Вокруг хай-хэта растёт трава, вокруг маракасов лежат ракушки: там они и прячутся.
fn lay_covers(origin: IVec2, chunk: &mut Chunk) {
    let hiding = |spot: &&ItemSpot| SOURCES[spot.source].track() == Track::Hat;
    let homes: Vec<_> = chunk.items.iter().filter(hiding).copied().collect();
    for near in homes.iter().flat_map(|spot| {
        let home = spot.tile - origin;
        (0..9).map(move |index| home + IVec2::new(index % 3, index / 3) - 1)
    }) {
        let Some(cell) = chunk.cell(near).filter(|cell| !cell.is_solid()) else {
            continue;
        };
        chunk.cell_mut(near).ground = match cell.ground {
            Ground::Grass | Ground::Flowers => Ground::TallGrass,
            Ground::Sand => Ground::Shells,
            other => other,
        };
    }
}

/// Тропа шириной в две клетки. На песке и у воды её не видно.
fn paint_trail(chunk: &mut Chunk, local: IVec2, surface: Ground) {
    for near in [(0, 0), (1, 0), (0, -1), (1, -1)] {
        let near = local + IVec2::from(near);
        if let Some(cell) = chunk.cell(near)
            && matches!(
                cell.ground,
                Ground::Grass | Ground::TallGrass | Ground::Flowers
            )
        {
            *chunk.cell_mut(near) = Cell::empty(surface);
        }
    }
}

fn clear_way(chunk: &mut Chunk, local: IVec2) {
    let cell = chunk.cell_mut(local);
    cell.object = None;
    if cell.ground == Ground::Water {
        cell.ground = Ground::Ford;
    }
}

/// Кусок мира вокруг старта: `radius` чанков в каждую сторону.
#[cfg(test)]
pub fn around_start(seed: u32, radius: i32) -> super::map::WorldMap {
    let generator = Generator::new(seed);
    let mut map = super::map::WorldMap::new(generator.start());
    for y in -radius..=radius {
        for x in -radius..=radius {
            let coord = IVec2::new(x, y);
            map.insert(coord, generator.chunk(coord));
        }
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::map::reachable;

    #[test]
    fn hat_and_maracas_always_have_where_to_hide() {
        for seed in 0..150 {
            for (coord, chunk) in around_start(seed, 3).chunks() {
                let hat = |spot: &&ItemSpot| SOURCES[spot.source].track() == Track::Hat;
                for spot in chunk.items.iter().filter(hat) {
                    let home = spot.tile - coord * CHUNK_SIZE;
                    for index in 0..9 {
                        let near = home + IVec2::new(index % 3, index / 3) - 1;
                        let cell = chunk.cell(near);
                        let bare = cell.is_some_and(|cell| {
                            let open = [Ground::Grass, Ground::Flowers, Ground::Sand];
                            !cell.is_solid() && open.contains(&cell.ground)
                        });
                        assert!(!bare, "seed {seed}, {spot:?}, {near}");
                    }
                    assert!(chunk.cell(home).unwrap().ground.hides(), "seed {seed}");
                }
            }
        }
    }

    #[test]
    fn cottage_steps_are_reachable_from_the_road() {
        let mut houses = 0;
        for seed in 0..20 {
            let map = around_start(seed, 1);
            let reached = reachable(&map);
            for (coord, chunk) in map.chunks() {
                for (local, cell) in chunk.cells() {
                    if cell.object != Some(Object::Cottage) {
                        continue;
                    }
                    houses += 1;
                    let gate = coord * CHUNK_SIZE + local - IVec2::Y;
                    assert!(reached.contains(&gate));
                    assert_eq!(map.cell(gate).unwrap().ground, Ground::Gravel);
                    for x in [-2, -1, 1, 2] {
                        assert_eq!(
                            map.cell(gate + IVec2::X * x).unwrap().object,
                            Some(Object::Fence)
                        );
                    }
                }
            }
        }
        assert!(houses > 0);
    }

    #[test]
    fn same_seed_gives_the_same_world() {
        for coord in [IVec2::ZERO, IVec2::new(-5, 3), IVec2::new(1000, -1000)] {
            let chunk = Generator::new(42).chunk(coord);
            assert_eq!(chunk, Generator::new(42).chunk(coord));
            assert_ne!(chunk, Generator::new(43).chunk(coord));
        }
    }

    #[test]
    fn every_item_and_chunk_can_be_reached_from_the_start() {
        for seed in 0..150 {
            // Обход вокруг воды может выйти за три чанка от старта.
            let map = around_start(seed, 3 + DETOUR);
            let reached = reachable(&map);
            let generator = Generator::new(seed);
            for (coord, chunk) in map.chunks() {
                if coord.abs().max_element() > 3 {
                    continue;
                }
                if let Some(hub) = generator.dry_hub(coord) {
                    assert!(reached.contains(&hub), "seed {seed}, чанк {coord}");
                }
                for item in chunk.sources() {
                    assert!(reached.contains(&item.tile), "seed {seed}, {item:?}");
                }
            }
        }
    }

    #[test]
    fn neighbours_agree_about_the_road_between_them() {
        for seed in 0..20 {
            let generator = Generator::new(seed);
            for index in 0..49 {
                let coord = IVec2::new(index % 7, index / 7) - 3;
                for side in SIDES {
                    let there = generator.is_linked(coord + side, -side);
                    assert_eq!(generator.is_linked(coord, side), there, "{seed}, {coord}");
                    assert_eq!(
                        generator.trail(coord, side),
                        generator.trail(coord + side, -side)
                    );
                    let gate = generator.gate(coord, side);
                    assert_eq!(gate + side, generator.gate(coord + side, -side));
                }
            }
        }
    }

    #[test]
    fn roads_go_around_the_water_and_rocks_never_stand_on_them() {
        let (mut fords, mut roads) = (0, 0);
        for seed in 0..40 {
            for (_, chunk) in around_start(seed, 3).chunks() {
                for (local, cell) in chunk.cells() {
                    fords += usize::from(cell.ground == Ground::Ford);
                    roads += usize::from(matches!(cell.ground, Ground::Path | Ground::Gravel));
                    if cell.ground != Ground::Rock {
                        continue;
                    }
                    for step in [IVec2::X, IVec2::Y] {
                        let is_rock = |far: &i32| {
                            let near = chunk.cell(local + step * *far);
                            near.is_some_and(|cell| cell.ground == Ground::Rock)
                        };
                        let there = (1..ROCK_SIDE).take_while(is_rock).count() as i32;
                        let back = (1..ROCK_SIDE).map(|far| -far).take_while(is_rock).count();
                        let long = 1 + there + back as i32;
                        assert!(long >= ROCK_SIDE, "seed {seed}, {local}");
                    }
                }
            }
        }
        println!("брод {fords}, тропа {roads}");
        assert!(
            fords > 0 && fords * 12 < roads,
            "брод {fords}, тропа {roads}"
        );
    }

    #[test]
    fn four_tracks_wait_near_the_start() {
        for seed in 0..500 {
            let generator = Generator::new(seed);
            let start = generator.start();
            assert_eq!(generator.biome(start), Biome::Forest);
            let chunk = generator.chunk(IVec2::ZERO);
            for (_, id) in STARTERS {
                let source = Source::find(id).unwrap();
                let mut items = chunk.items.iter();
                let near = items.any(|item| {
                    item.source == source && STARTER_DISTANCE.contains(&distance(item.tile, start))
                });
                assert!(near, "seed {seed}, {id}");
            }
            let lantern = chunk.lantern.expect("у старта всегда есть фонарь");
            assert!(distance(lantern.tile, start) <= 1);
            assert_eq!(SOURCES[lantern.source].id, "lantern");
        }
    }

    #[test]
    fn beach_and_every_source_are_close_to_the_start() {
        for seed in 0..150 {
            let map = around_start(seed, 3);
            let generator = Generator::new(seed);
            assert_eq!(generator.biome(generator.near_beach), Biome::Beach);
            for (index, source) in SOURCES.iter().enumerate() {
                let copies = map
                    .chunks()
                    .flat_map(|(_, chunk)| chunk.sources())
                    .filter(|spot| spot.source == index)
                    .count();
                assert!(copies >= 2, "seed {seed}, {}: {copies}", source.id);
            }
        }
    }

    #[test]
    fn sources_live_in_their_own_biome() {
        for seed in 0..50 {
            let generator = Generator::new(seed);
            for (_, chunk) in around_start(seed, 3).chunks() {
                for spot in chunk.sources() {
                    assert_eq!(SOURCES[spot.source].home, generator.biome(spot.tile));
                }
            }
        }
    }

    #[test]
    fn places_keep_their_phrases_and_use_all_of_them() {
        let map = around_start(42, 3);
        let mut counts = [0; PHRASES_PER_TRACK];
        for (coord, chunk) in map.chunks() {
            let again = Generator::new(42).chunk(coord);
            assert!(chunk.sources().eq(again.sources()));
            chunk.sources().for_each(|spot| counts[spot.phrase] += 1);
        }
        assert!(counts.iter().all(|count| *count > 0), "{counts:?}");
    }

    #[test]
    fn hidden_sources_can_be_reached_and_do_not_crowd_others() {
        for seed in 0..100 {
            let map = around_start(seed, 3 + DETOUR);
            let reached = reachable(&map);
            let mut buried = 0;
            let near = map
                .chunks()
                .filter(|(coord, _)| coord.abs().max_element() <= 3);
            for (coord, chunk) in near {
                for spot in &chunk.hidden {
                    assert!(reached.contains(&spot.tile), "seed {seed}, {spot:?}");
                    let mut others = chunk.sources();
                    assert!(others.all(|other| distance(other.tile, spot.tile) >= HIDDEN_GAP));
                    let ground = map.cell(spot.tile).unwrap().ground;
                    let in_pile = chunk.piles.contains(&spot.tile);
                    let expected = if in_pile { Ground::Grass } else { Ground::Sand };
                    assert_eq!(ground, expected);
                    buried += usize::from(!in_pile);
                }
                if coord == IVec2::ZERO {
                    assert!(!chunk.hidden.is_empty(), "seed {seed}: у старта нет клада");
                }
            }
            assert!(buried > 0, "seed {seed}: в песке ничего нет");
        }
    }

    #[test]
    fn lantern_stands_beside_the_road_and_never_on_an_item() {
        for seed in 0..100 {
            let generator = Generator::new(seed);
            for (coord, chunk) in around_start(seed, 2).chunks() {
                let Some(lantern) = chunk.lantern else {
                    continue;
                };
                let cell = chunk.cell(lantern.tile - coord * CHUNK_SIZE).unwrap();
                assert!(!cell.is_solid());
                assert_ne!(lantern.tile, generator.hub(coord));
                assert!(chunk.items.iter().all(|item| item.tile != lantern.tile));
            }
        }
    }
}
