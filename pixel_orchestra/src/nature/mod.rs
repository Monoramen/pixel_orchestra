//! Живая земля: следы и прибой, ручьи, листья и трава, клады, звуки под ногами.
//!
//! [`Nature`] считает всё без ECS и рендера, системы ниже только передают ему героя и время.
//! Ручей, ямка и горка песка пути не загораживают. Проходимость меняет только рубка:
//! где росло дерево или куст, там потом можно пройти.

mod branches;
mod brooks;
mod chop;
mod draw;
mod leaf_fall;
mod leaves;
mod marks;
mod puddles;
mod shape;
mod view;
mod waves;

use std::collections::{HashMap, HashSet};

use bevy::prelude::*;
use bevy_seedling::prelude::{Audio, AudioTime};

use crate::{
    art::{
        foliage::Foliage,
        plants::{Plant, Wood},
    },
    controls::Bindings,
    gates::{NearGate, TurnGates},
    items::{ActionButton, Touched},
    player::{MovePlayer, Player},
    scene::Walk,
    sequencer::Sequencer,
    state::{GameState, in_world},
    synth::{Foley, Sounds, When},
    weather,
    world::{
        CHUNK_SIZE, Cell, Chop, Edit, Ground, ItemSpot, Lands, Material, Object, StreamChunks,
        TILE_SIZE, WorldMap, chunk_of, noise, tile_at,
    },
};
use branches::Branches;
use brooks::Brooks;
use chop::Fall;
use leaves::{Bed, Leaf, Leaves, Walker};
use marks::Marks;

pub(crate) use draw::paint_high;
#[cfg(test)]
pub(crate) use draw::{paint_front, paint_ground};

/// Подол героя на мосту выше листьев на дороге.
const BRIDGE_HEIGHT: f32 = 40.0;
/// После долгой паузы кадра листья не должны улетать за экран.
const MAX_FRAME_SECONDS: f32 = 0.05;
/// На таком расстоянии перед собой герой копает.
const ARM: f32 = 13.0;
/// Середина ступней выше точки земли: так прицел не сползает на соседний ряд.
const FEET_MIDDLE: f32 = 3.0;
/// Сколько раз надо копнуть, чтобы достать клад.
pub const DIGS: u8 = 3;
/// Куча листьев этого радиуса взлетает от одного нажатия.
const SCATTER: f32 = 14.0;
/// Как часто булькает родник и как часто может шуршать плащ.
const SPRING_SECONDS: f32 = 0.9;
const RUSTLE_SECONDS: f32 = 0.18;
/// Сила звука шагов и действий. Громкость растёт как квадрат силы: шаги на 12 дБ тише.
const QUIET: f32 = 0.5;
const LOUD: f32 = 1.0;
/// Меньше этого снега не видно, и следы на нём пропадают.
const THIN_SNOW: f32 = 0.15;
/// Круг на воде оставляет одна капля дождя из стольких.
const DROPS_PER_RING: f32 = 3.0;
/// Герой задевает камень на таком расстоянии от ступней.
const STONE_TOUCH: f32 = 11.0;

/// Повторяемая случайность для мелочей, которые не влияют на мир.
#[derive(Debug, Default)]
pub struct Dice(i32);

impl Dice {
    /// От 0 до 1, не включая 1.
    pub fn roll(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(1);
        noise::chance(0, 70, IVec2::new(self.0, 0))
    }

    pub fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[(self.roll() * from.len() as f32) as usize]
    }
}

/// Мир, каким его видит природа.
#[derive(Clone, Copy)]
pub struct Place<'a> {
    pub map: &'a WorldMap,
    pub lands: &'a Lands,
}

impl Place<'_> {
    fn cell(&self, tile: IVec2) -> Option<Cell> {
        self.map.cell(tile)
    }

    /// Клад на этом тайле.
    fn hidden(&self, tile: IVec2) -> Option<ItemSpot> {
        let chunk = self.map.chunk(chunk_of(tile))?;
        chunk.hidden.iter().find(|spot| spot.tile == tile).copied()
    }

    fn is_free(&self, tile: IVec2) -> bool {
        let chunk = self.map.chunk(chunk_of(tile));
        chunk.is_some_and(|chunk| chunk.sources().all(|source| source.tile != tile))
    }

    /// Сколько пикселей от песка до моря.
    fn to_sea(self, at: IVec2) -> Option<f32> {
        let (land, local) = self.lands.at(at)?;
        land.terrain.to_sea(local).map(f32::from)
    }
}

/// Что сделает кнопка действия.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Action {
    /// Копнуть там, где спрятан клад.
    Dig(ItemSpot),
    Shape(IVec2, Option<Edit>),
    Ring(IVec2),
    /// Замахнуться на дерево или куст. Сам удар приходит, когда топор долетит.
    Chop(IVec2, (Plant, Wood)),
    Splash(Vec2),
    /// Раскидать листья вокруг точки.
    Scatter(Vec2),
}

/// Звук, который ждёт отправки.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Heard {
    sound: Foley,
    /// Ступень пентатоники: у каждого камня своя, и у камней брода тоже.
    rung: usize,
    strength: f32,
}

#[derive(Resource, Default)]
pub struct Nature {
    time: f32,
    edits: HashMap<IVec2, Edit>,
    /// Сколько раз копнули над кладом.
    digs: HashMap<IVec2, u8>,
    /// Разобранные кучи и найденные клады.
    opened: HashSet<IVec2>,
    brooks: Brooks,
    marks: Marks,
    leaves: Leaves,
    branches: Branches,
    /// Нетронутые кучи.
    piles: HashSet<IVec2>,
    /// Чанки, которые уже учтены.
    known: HashSet<IVec2>,
    /// Камни, которых герой касается сейчас.
    stones: HashSet<IVec2>,
    /// Куст, в котором он стоит.
    bush: Option<IVec2>,
    /// Тайл перед героем, с которым можно что-то сделать.
    target: Option<IVec2>,
    dice: Dice,
    until_spring: f32,
    until_rustle: f32,
    /// Ветер погоды и сколько снега лежит, от 0 до 1.
    wind: Vec2,
    snow: f32,
    foliage: Foliage,
    /// Насколько промокла земля, от 0 до 1.
    wet: f32,
    /// Что герой рубит: удар придётся сюда.
    aimed: Option<(IVec2, (Plant, Wood))>,
    /// Сколько раз ударили по дереву или кусту, который ещё стоит.
    blows: HashMap<IVec2, u8>,
    /// Деревья, которые падают.
    falls: Vec<Fall>,
    /// Удары, о которых мир ещё не знает.
    chops: Vec<Chop>,
    heard: Vec<Heard>,
    found: Vec<ItemSpot>,
}

fn center_of(tile: IVec2) -> Vec2 {
    (tile.as_vec2() + 0.5) * TILE_SIZE
}

fn pixel(place: Vec2) -> IVec2 {
    place.floor().as_ivec2()
}

impl Nature {
    /// Нашли ли уже этот клад.
    pub fn is_found(&self, tile: IVec2) -> bool {
        self.opened.contains(&tile)
    }

    /// Течёт ли здесь ручей.
    pub fn has_brook(&self, tile: IVec2) -> bool {
        self.brooks.is_wet(tile)
    }

    /// Погода вокруг: ветер и сколько лежит снега.
    pub fn set_weather(&mut self, wind: Vec2, snow: f32) {
        self.wind = wind;
        self.snow = snow;
    }

    pub fn set_foliage(&mut self, foliage: Foliage) {
        self.foliage = foliage;
    }

    pub fn set_wet(&mut self, wet: f32) {
        self.wet = wet;
    }

    /// Сколько листьев листопада летит: у крон и ниже.
    #[cfg(test)]
    pub fn falling_leaves(&self) -> (usize, usize) {
        let count = |is_high| {
            let leaves = self.leaves.iter().filter(|leaf| leaf.is_falling());
            leaves.filter(|leaf| leaf.is_high() == is_high).count()
        };
        (count(true), count(false))
    }

    /// Летит ли что-нибудь у самых крон.
    pub fn has_high(&self) -> bool {
        self.leaves.iter().any(Leaf::is_high)
    }

    /// Упала капля дождя. Возвращает, попала ли она в воду.
    pub fn rain_on(&mut self, at: Vec2, place: Place) -> bool {
        let is_water = self.is_water(place, pixel(at));
        if is_water && self.dice.roll() * DROPS_PER_RING < 1.0 {
            self.marks.ring(at, 4.0);
        }
        is_water
    }

    /// Учитывает чанки, которые появились или исчезли.
    fn follow_chunks(&mut self, place: Place) {
        let lands = &place.lands.0;
        let known: Vec<_> = self.known.iter().copied().collect();
        for coord in known {
            if !lands.contains_key(&coord) {
                self.known.remove(&coord);
                self.brooks.unload(coord);
                self.piles.retain(|tile| chunk_of(*tile) != coord);
                self.leaves.keep_homes(|home| home != coord);
                self.branches.keep_homes(|home| home != coord);
            }
        }
        for (coord, land) in lands {
            let Some(chunk) = place.map.chunk(*coord) else {
                continue;
            };
            if !self.known.insert(*coord) {
                continue;
            }
            if let Some(valley) = &land.valley {
                self.brooks.load(*coord, valley, &self.edits);
            }
            for tile in chunk
                .piles
                .iter()
                .filter(|tile| !self.opened.contains(*tile))
            {
                self.piles.insert(*tile);
                self.leaves
                    .pile_up(center_of(*tile), *coord, &mut self.dice);
            }
            for (local, cell) in chunk.cells() {
                let tile = *coord * CHUNK_SIZE + local;
                if cell.object == Some(Object::Tree) && noise::hash(0, 71, tile).is_multiple_of(4) {
                    self.leaves.litter(center_of(tile), *coord, &mut self.dice);
                }
            }
        }
    }

    /// Накрывает ли пиксель вода: море, волна, ручей или лужа.
    fn is_water(&self, place: Place, at: IVec2) -> bool {
        place.lands.material(at) == Some(Material::Water)
            || self.is_under_wave(place, at)
            || self.brooks.depth(at) > 0.0
            || self.is_puddle(place, at)
    }

    fn is_under_wave(&self, place: Place, at: IVec2) -> bool {
        place
            .to_sea(at)
            .is_some_and(|distance| distance < waves::reach(self.time, at))
    }

    fn advance(&mut self, seconds: f32, player: &Player, place: Place) {
        if seconds <= 0.0 {
            return;
        }
        self.time += seconds;
        self.brooks.advance(seconds);
        self.bubble(seconds, place);
        if player.has_struck() {
            self.strike(player.ground(), place);
        }
        self.drop_crowns(seconds);
        for foot in player.footfalls() {
            self.step(foot, player, place);
        }
        if !player.is_on_bridge() {
            self.touch_stones(player.ground(), place);
            self.part_bushes(tile_at(player.ground()), place);
        }
        self.shed_leaves(seconds, player.ground(), place);
        self.move_leaves(seconds, player, place);

        let mut marks = std::mem::take(&mut self.marks);
        marks.advance(
            seconds,
            |at| self.is_under_wave(place, at) || self.brooks.depth(at) > 0.0,
            |at| self.is_water(place, at),
        );
        if self.snow < THIN_SNOW {
            marks.melt();
        }
        self.marks = marks;
    }

    fn hear(&mut self, sound: Foley, tile: IVec2, strength: f32) {
        let rung = noise::hash(0, 72, tile) as usize;
        self.heard.push(Heard {
            sound,
            rung,
            strength,
        });
    }

    fn bubble(&mut self, seconds: f32, place: Place) {
        self.until_spring -= seconds;
        if self.until_spring > 0.0 {
            return;
        }
        self.until_spring = SPRING_SECONDS;
        for land in place.lands.0.values() {
            if let Some(valley) = &land.valley {
                self.marks.ring(center_of(valley.spring), 5.0);
            }
        }
    }

    /// Герой раздвигает куст, через который идёт: шаг бывает шире куста, поэтому дело не в ступнях.
    fn part_bushes(&mut self, tile: IVec2, place: Place) {
        let cell = place.cell(tile);
        let bush = cell
            .is_some_and(|cell| cell.object == Some(Object::Bush))
            .then_some(tile);
        if bush.is_some() && bush != self.bush {
            self.chops.push(Chop::Shake(tile));
            self.hear(Foley::Leaves, tile, QUIET);
        }
        self.bush = bush;
    }

    /// Ступня встала на землю.
    fn step(&mut self, foot: Vec2, player: &Player, place: Place) {
        let (tile, at) = (tile_at(foot), pixel(foot));
        let velocity = player.velocity();
        if player.is_on_bridge() {
            // Под ногами доски, а не то, что нарисовано на земле под мостом.
            self.hear(Foley::Wood, tile, QUIET);
            return;
        }
        if self.is_water(place, at) {
            self.marks.ring(foot, 9.0);
            let colors = &['O', 'O', 'N'];
            self.marks
                .spray(foot, velocity * 0.4, 55.0, 5, colors, &mut self.dice);
            // У каждого шага своя высота, поэтому вода булькает, а не стучит.
            let drop = IVec2::new(self.dice.0, 1);
            self.hear(Foley::Water, drop, QUIET);
            return;
        }
        let Some(cell) = place.cell(tile) else {
            return;
        };
        if self.leaves.has_near(foot, 6.0) {
            self.hear(Foley::Leaves, tile, QUIET);
            return;
        }
        let material = place.lands.material(at);
        if self.is_damp(place, at) {
            // Мокрая дорожка: пара капель из-под подошвы.
            self.marks
                .spray(foot, velocity * 0.2, 26.0, 2, &['O', '~'], &mut self.dice);
        }
        if material.is_some_and(|material| weather::lies(cell.ground, material, at, self.snow)) {
            self.marks.step(foot, player.facing(), true);
            let back = velocity * -0.15;
            self.marks
                .spray(foot, back, 30.0, 2, &['w', 'a'], &mut self.dice);
            self.hear(Foley::Snow, tile, QUIET);
            return;
        }
        if self.kick_litter(foot, velocity, place) {
            self.hear(Foley::Leaves, tile, QUIET);
            return;
        }
        match cell.ground {
            Ground::Ford => {
                self.marks.ring(foot, 6.0);
                self.hear(Foley::Stone, tile, QUIET);
            }
            Ground::Shells => self.hear(Foley::Shells, tile, QUIET),
            Ground::TallGrass => {
                self.leaves
                    .cut_grass(foot, velocity, chunk_of(tile), &mut self.dice);
                self.hear(Foley::Grass, tile, QUIET);
            }
            _ => {}
        }
        if material == Some(Material::Sand) {
            self.marks.step(foot, player.facing(), false);
            let back = velocity * -0.15;
            self.marks
                .spray(foot, back, 32.0, 2, &['E', 'I'], &mut self.dice);
            if cell.ground != Ground::Shells {
                self.hear(Foley::Sand, tile, QUIET);
            }
        }
    }

    /// Задетый камень звенит один раз, пока герой от него не отойдёт.
    fn touch_stones(&mut self, ground: Vec2, place: Place) {
        let near = tile_at(ground);
        let around = (0..9).map(|index| near + IVec2::new(index % 3, index / 3) - 1);
        let touched: HashSet<_> = around
            .filter(|tile| is_stone(place, *tile))
            .filter(|tile| {
                let corner = tile.as_vec2() * TILE_SIZE;
                let nearest = ground.clamp(corner, corner + TILE_SIZE);
                ground.distance(nearest) < STONE_TOUCH - TILE_SIZE / 4.0
            })
            .collect();
        for tile in touched.difference(&self.stones.clone()) {
            self.hear(Foley::Stone, *tile, QUIET);
        }
        self.stones = touched;
    }

    fn move_leaves(&mut self, seconds: f32, player: &Player, place: Place) {
        let walker = Walker {
            ground: player.ground(),
            // В прыжке ноги листьев не задевают, только подол. С моста до них не достать.
            velocity: if player.is_airborne() || player.is_on_bridge() {
                Vec2::ZERO
            } else {
                player.velocity()
            },
            hem: player.hem().map(|(mut place, velocity)| {
                if player.is_on_bridge() {
                    place.z += BRIDGE_HEIGHT;
                }
                (place, velocity)
            }),
            wind: self.wind,
        };
        let brooks = &self.brooks;
        let bed = |leaf: Vec2| {
            let at = pixel(leaf);
            if brooks.depth(at) > 0.0 {
                Bed::River(brooks.flow(tile_at(leaf)))
            } else if matches!(
                place.lands.material(at),
                Some(Material::Water | Material::Ford)
            ) {
                Bed::Sea
            } else {
                Bed::Dry
            }
        };
        let is_wall = |tile| {
            let cell = place.cell(tile);
            cell.is_some_and(|cell| cell.object.is_some() || cell.ground == Ground::Rock)
        };
        for splash in self.branches.advance(seconds, &walker, bed, is_wall) {
            self.marks.ring(splash, 7.0);
        }
        let lifted = self.leaves.advance(seconds, &walker, bed, &mut self.dice);
        self.until_rustle -= seconds;
        if lifted > 0 && self.until_rustle <= 0.0 {
            self.until_rustle = RUSTLE_SECONDS;
            self.hear(Foley::Leaves, tile_at(walker.ground), QUIET);
        }
        if lifted > 0 {
            self.check_piles(place);
        }
    }

    /// Под разобранной кучей может оказаться источник.
    fn check_piles(&mut self, place: Place) {
        let mut open = Vec::new();
        for tile in &self.piles {
            let center = center_of(*tile);
            self.leaves.settle(center);
            if self.leaves.is_scattered(center) {
                open.push(*tile);
            }
        }
        for tile in open {
            self.piles.remove(&tile);
            self.opened.insert(tile);
            self.found.extend(place.hidden(tile));
        }
    }

    /// Что сделает кнопка, если нажать её сейчас.
    fn action(&self, player: &Player, place: Place) -> Option<Action> {
        if player.is_on_bridge() {
            return None;
        }
        let ground = player.ground();
        let aim = ground + Vec2::Y * FEET_MIDDLE + player.facing() * ARM;
        let tile = tile_at(aim);
        for tile in [tile, tile_at(ground)] {
            let spot = place.hidden(tile);
            let buried = |spot: &ItemSpot| !self.is_found(spot.tile) && !self.piles.contains(&tile);
            if let Some(spot) = spot.filter(buried) {
                return Some(Action::Dig(spot));
            }
        }
        let near = |pile: &&IVec2| center_of(**pile).distance(aim) < SCATTER;
        if let Some(pile) = self.piles.iter().find(near) {
            return Some(Action::Scatter(center_of(*pile)));
        }
        if is_stone(place, tile) {
            return Some(Action::Ring(tile));
        }
        if let Some(plant) = place.wood(tile) {
            return Some(Action::Chop(tile, plant));
        }
        // Пень с места не сдвинуть.
        if place.map.is_felled(tile) {
            return None;
        }
        let cell = place.cell(tile)?;
        if cell.ground == Ground::Water || self.is_puddle(place, pixel(aim)) {
            return Some(Action::Splash(aim));
        }
        if cell.is_solid() || !place.is_free(tile) || place.hidden(tile).is_some() {
            return None;
        }
        let lands = &place.lands.0;
        let mut valleys = lands.values().filter_map(|land| land.valley.as_ref());
        if valleys.any(|valley| valley.spring == tile) {
            return Some(Action::Splash(center_of(tile)));
        }
        let is_sand = matches!(cell.ground, Ground::Sand | Ground::Shells);
        match self.edits.get(&tile) {
            Some(Edit::Heap) => Some(Action::Shape(tile, None)),
            _ if self.brooks.is_wet(tile) => Some(Action::Shape(tile, Some(Edit::Heap))),
            Some(Edit::Pit) => Some(Action::Shape(tile, None)),
            None if is_sand => Some(Action::Shape(tile, Some(Edit::Pit))),
            None => None,
        }
    }

    fn act(&mut self, action: Action, place: Place) {
        let sand = &['E', 'F', 'I', 'D'];
        let water = &['O', 'O', 'N', 'C'];
        match action {
            Action::Dig(spot) => {
                let center = center_of(spot.tile);
                self.marks
                    .spray(center, Vec2::ZERO, 75.0, 14, sand, &mut self.dice);
                self.hear(Foley::Sand, spot.tile, LOUD);
                let digs = self.digs.entry(spot.tile).or_default();
                *digs += 1;
                if *digs >= DIGS {
                    self.opened.insert(spot.tile);
                    self.found.push(spot);
                }
            }
            Action::Shape(tile, edit) => {
                let center = center_of(tile);
                self.marks
                    .spray(center, Vec2::ZERO, 60.0, 10, sand, &mut self.dice);
                self.hear(Foley::Sand, tile, LOUD);
                if self.brooks.is_wet(tile) {
                    self.marks
                        .spray(center, Vec2::ZERO, 70.0, 8, water, &mut self.dice);
                    self.hear(Foley::Water, tile, LOUD);
                }
                match edit {
                    Some(edit) => self.edits.insert(tile, edit),
                    None => self.edits.remove(&tile),
                };
                for (coord, land) in &place.lands.0 {
                    let valley = land.valley.as_ref();
                    if let Some(valley) = valley.filter(|valley| valley.contains(tile)) {
                        self.brooks.reroute(*coord, valley, &self.edits);
                    }
                }
            }
            Action::Chop(tile, plant) => self.aimed = Some((tile, plant)),
            Action::Ring(tile) => self.hear(Foley::Stone, tile, LOUD),
            Action::Splash(at) => {
                self.marks.ring(at, 14.0);
                self.marks
                    .spray(at, Vec2::ZERO, 90.0, 18, water, &mut self.dice);
                self.hear(Foley::Water, tile_at(at), LOUD);
            }
            Action::Scatter(center) => {
                self.leaves.burst(center, SCATTER, &mut self.dice);
                self.hear(Foley::Leaves, tile_at(center), LOUD);
                self.check_piles(place);
            }
        }
    }
}

/// Природа для кадров без окна.
#[cfg(test)]
impl Nature {
    /// Герой `frames` кадров идёт в сторону `wanted`. Чанки должны быть загружены.
    pub fn walk(&mut self, player: &mut Player, place: Place, wanted: Vec2, frames: usize) {
        self.follow_chunks(place);
        for _ in 0..frames {
            player.walk(place.map, wanted, 1.0 / 60.0);
            self.advance(1.0 / 60.0, player, place);
        }
    }

    /// Сколько раз с начала прогулки хлюпнула вода.
    pub fn water_steps(&self) -> usize {
        let water = |heard: &&Heard| heard.sound == Foley::Water;
        self.heard.iter().filter(water).count()
    }

    pub fn open(&mut self, tile: IVec2) {
        self.opened.insert(tile);
    }

    /// Рубит высокое дерево, которого на карте нет: видно только то, что от него летит.
    pub fn fell_tree(&mut self, tile: IVec2, hero: Vec2, place: Place) {
        for _ in 0..chop::blows(Wood::Tall) {
            self.chop(tile, (Plant::BigTree, Wood::Tall), hero, place);
        }
    }

    pub fn shape(&mut self, tile: IVec2, edit: Edit, place: Place) {
        self.act(Action::Shape(tile, Some(edit)), place);
    }
}

fn is_stone(place: Place, tile: IVec2) -> bool {
    let cell = place.cell(tile);
    cell.is_some_and(|cell| cell.object == Some(Object::Stone))
}

/// Клад показался: `items` ставит на это место источник.
#[derive(Message)]
pub struct SourceFound(pub ItemSpot);

pub struct NaturePlugin;

impl Plugin for NaturePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Nature>()
            .init_resource::<Lands>()
            .init_resource::<NearGate>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<Bindings>()
            .init_resource::<Sounds>()
            .init_resource::<Sequencer>()
            .add_message::<SourceFound>()
            .add_message::<Chop>()
            .add_plugins(view::NatureViewPlugin)
            .add_systems(
                Update,
                (live, act.run_if(in_state(GameState::Explore)), tell)
                    .chain()
                    .after(MovePlayer)
                    .after(StreamChunks)
                    .after(TurnGates)
                    .run_if(in_world),
            );
    }
}

fn live(
    time: Res<Time>,
    player: Single<&Player>,
    map: Res<WorldMap>,
    lands: Res<Lands>,
    mut nature: ResMut<Nature>,
) {
    let place = Place {
        map: &map,
        lands: &lands,
    };
    if lands.is_changed() {
        nature.follow_chunks(place);
    }
    nature.target = None;
    nature.advance(time.delta_secs().min(MAX_FRAME_SECONDS), &player, place);
}

/// Кнопка действия. Источник, которого касается герой, и калитка важнее земли под ногами.
#[expect(clippy::too_many_arguments, reason = "системе нужны все эти ресурсы")]
fn act(
    button: ActionButton,
    touched: Res<Touched>,
    gate: Res<NearGate>,
    scene: Option<Res<Walk>>,
    mut player: Single<&mut Player>,
    map: Res<WorldMap>,
    lands: Res<Lands>,
    mut nature: ResMut<Nature>,
) {
    if touched.is_some() || gate.is_some() || scene.is_some_and(|scene| scene.takes_action()) {
        return;
    }
    let place = Place {
        map: &map,
        lands: &lands,
    };
    let Some(action) = nature.action(&player, place) else {
        return;
    };
    nature.target = match action {
        Action::Dig(spot) => Some(spot.tile),
        Action::Shape(tile, _) | Action::Chop(tile, _) => Some(tile),
        // Камень, вода и куча понятны и так.
        Action::Ring(_) | Action::Splash(_) | Action::Scatter(_) => None,
    };
    // Пока кнопку держат, герой рубит удар за ударом. Остальное — по разу на нажатие.
    let goes_on = matches!(action, Action::Chop(..)) && button.is_held() && !player.is_swinging();
    if button.just_pressed() || goes_on {
        if let Action::Chop(..) = action {
            player.swing();
        } else {
            player.reach();
        }
        nature.act(action, place);
    }
}

/// Отправляет звуки, находки и удары по деревьям. Шаги и камни попадают в ритм, если играет музыка,
/// а действие звучит сразу.
fn tell(
    clock: Res<Time<Audio>>,
    sequencer: Res<Sequencer>,
    mut nature: ResMut<Nature>,
    mut sounds: ResMut<Sounds>,
    mut found: MessageWriter<SourceFound>,
    mut chops: MessageWriter<Chop>,
    mut map: ResMut<WorldMap>,
) {
    for chop in nature.chops.drain(..) {
        if let Chop::Clear(tile) | Chop::Fell { tile, .. } = chop {
            map.fell(tile);
        }
        chops.write(chop);
    }
    if nature.heard.is_empty() && nature.found.is_empty() {
        return;
    }
    let on_beat = sequencer
        .next_step(clock.now().0)
        .map_or(When::Now, When::At);
    for heard in nature.heard.drain(..) {
        let when = if heard.strength < LOUD {
            on_beat
        } else {
            When::Now
        };
        sounds.touch(
            heard.sound,
            heard.rung,
            sequencer.shift(),
            heard.strength,
            when,
        );
    }
    found.write_batch(nature.found.drain(..).map(SourceFound));
}

#[cfg(test)]
mod tests;
