//! Запас готовых чанков. Чанк считают фоновые потоки заранее, пока он ещё далеко за краем экрана,
//! а система мира только расставляет готовое. Пройденные чанки остаются в запасе вместе
//! с картинками: на обратном пути их не приходится ни считать, ни отправлять видеокарте заново.

use std::{collections::HashMap, sync::Arc};

use bevy::{
    prelude::*,
    tasks::{AsyncComputeTaskPool, ComputeTaskPool, Task, TaskPool, futures::check_ready},
};

use super::{
    Area, CHUNK_SIZE, Chunk, KEEP_RADIUS, Land, Object, WorldMap, around, cottage,
    generator::Generator,
    noise::hash,
    ramon::{self, dress::Look},
    view::{self, ChunkLife},
};
use crate::art::{GameArt, pixels::PixelSheet, shrubs::Shrub, style::Style};

/// На столько чанков вокруг героя запас готовится заранее. Показ начинается на чанк ближе,
/// поэтому у фоновых потоков есть несколько секунд.
const PREPARE_RADIUS: i32 = KEEP_RADIUS;
/// Сколько чанков лежит в запасе. Картинки одного занимают до 2,5 МБ, у варианта 1 — до 0,8 МБ.
const CAPACITY: usize = 64;

/// Все картинки чанка: точками, а после отправки в `Assets` — ссылками на них.
#[derive(Clone)]
pub(super) struct Pictures<T> {
    /// Две, если есть вода, иначе одна.
    pub ground: Vec<T>,
    /// Домики и тайлы, на которых они стоят.
    pub cottages: Vec<(IVec2, T)>,
    /// Мощение и куски построек с их номерами. Только в усадьбе.
    pub paving: Option<T>,
    pub buildings: Vec<(usize, T)>,
    /// Какими постройки нарисованы сейчас: снег и листву кладёт `ramon::dress`.
    pub looks: Vec<Look>,
    pub flowers: Vec<(Vec2, Shrub)>,
}

impl Pictures<PixelSheet> {
    fn send(self, images: &mut Assets<Image>) -> Pictures<Handle<Image>> {
        let mut send = |sheet: PixelSheet| images.add(sheet.into_image());
        Pictures {
            ground: self.ground.into_iter().map(&mut send).collect(),
            cottages: self
                .cottages
                .into_iter()
                .map(|(tile, sheet)| (tile, send(sheet)))
                .collect(),
            paving: self.paving.map(&mut send),
            buildings: self
                .buildings
                .into_iter()
                .map(|(index, sheet)| (index, send(sheet)))
                .collect(),
            looks: self.looks,
            flowers: self.flowers,
        }
    }
}

/// Всё, что нужно, чтобы показать чанк. Срубленного здесь не знают: его убирают при показе.
pub(super) struct Ready<T> {
    pub chunk: Chunk,
    pub life: ChunkLife,
    pub land: Land,
    pub pictures: Pictures<T>,
}

impl Ready<PixelSheet> {
    /// Считает чанк. Долго, поэтому на ходу — только в фоне. Соседей, которых нет в `map`, строит сам.
    fn new(
        coord: IVec2,
        generator: &Generator,
        map: &WorldMap,
        style: Style,
        swatches: &PixelSheet,
    ) -> Self {
        let area = Area::around(coord, map, generator);
        let life = ChunkLife::new(coord, &area, generator);
        let land = Land::new(coord, &area, generator, &life.plants);
        let origin = coord * CHUNK_SIZE;
        let chunk = area.chunk_at(origin).clone();
        let cottages = chunk
            .cells()
            .filter(|(_, cell)| cell.object == Some(Object::Cottage))
            .map(|(local, _)| origin + local)
            .map(|tile| (tile, cottage::picture(hash(area.seed, 54, tile))))
            .collect();
        let is_ramon = generator.is_ramon();
        let buildings = if is_ramon {
            ramon::pieces(ramon::area_of(coord))
        } else {
            Vec::new()
        };
        let pictures = Pictures {
            ground: view::ground_frames(style, swatches, &land.terrain, &chunk),
            cottages,
            paving: is_ramon.then(|| ramon::ground(coord)),
            looks: vec![Look::default(); buildings.len()],
            buildings,
            flowers: if is_ramon {
                ramon::flowers(coord)
            } else {
                Vec::new()
            },
        };
        Self {
            chunk,
            life,
            land,
            pictures,
        }
    }

    fn send(self, images: &mut Assets<Image>) -> Ready<Handle<Image>> {
        Ready {
            chunk: self.chunk,
            life: self.life,
            land: self.land,
            pictures: self.pictures.send(images),
        }
    }
}

#[derive(Resource, Default)]
pub(super) struct Stock {
    /// Каким рисунком нарисовано всё, что лежит в запасе и готовится.
    style: Style,
    ready: HashMap<IVec2, Ready<Handle<Image>>>,
    /// Забытая задача отменяется сама.
    tasks: HashMap<IVec2, Task<Ready<PixelSheet>>>,
}

impl Stock {
    /// Запас в прежнем рисунке больше не нужен.
    pub fn follow_style(&mut self, style: Style) {
        if self.style != style {
            self.style = style;
            self.ready.clear();
            self.tasks.clear();
        }
    }

    /// Готовит чанки сразу, на всех ядрах, и ждёт их: так мир открывается в начале игры.
    pub fn prepare_now(
        &mut self,
        coords: &[IVec2],
        generator: &Generator,
        map: &WorldMap,
        art: &GameArt,
        images: &mut Assets<Image>,
    ) {
        let pool = ComputeTaskPool::get_or_init(TaskPool::default);
        let made = pool.scope(|scope| {
            for coord in coords {
                scope.spawn(async move {
                    let ready = Ready::new(*coord, generator, map, art.style, &art.ground);
                    (*coord, ready)
                });
            }
        });
        let made = made.into_iter();
        self.ready
            .extend(made.map(|(coord, ready)| (coord, ready.send(images))));
    }

    /// Заказывает фоновым потокам всё, чего вокруг `center` ещё нет, и отменяет ненужное.
    pub fn order(&mut self, center: IVec2, generator: &Generator, map: &WorldMap, art: &GameArt) {
        let is_far = |coord: IVec2| (coord - center).abs().max_element() > PREPARE_RADIUS + 1;
        self.tasks.retain(|coord, _| !is_far(*coord));
        for coord in around(center, PREPARE_RADIUS) {
            let is_known = map.chunk(coord).is_some()
                || self.ready.contains_key(&coord)
                || self.tasks.contains_key(&coord);
            if is_known {
                continue;
            }
            let (generator, style) = (*generator, art.style);
            let (near, swatches) = (map.near(coord), Arc::clone(&art.ground));
            let pool = AsyncComputeTaskPool::get_or_init(TaskPool::default);
            let task =
                pool.spawn(async move { Ready::new(coord, &generator, &near, style, &swatches) });
            self.tasks.insert(coord, task);
        }
    }

    /// Забирает один готовый чанк. Не больше одного за кадр: его картинки едут на видеокарту.
    pub fn receive(&mut self, center: IVec2, images: &mut ResMut<Assets<Image>>) {
        let done = self
            .tasks
            .iter_mut()
            .filter(|(_, task)| task.is_finished())
            .find_map(|(coord, task)| Some((*coord, check_ready(task)?)));
        if let Some((coord, ready)) = done {
            self.tasks.remove(&coord);
            self.put(coord, ready.send(images), center);
        }
    }

    pub fn has(&self, coord: IVec2) -> bool {
        self.ready.contains_key(&coord)
    }

    pub fn take(&mut self, coord: IVec2) -> Option<Ready<Handle<Image>>> {
        self.ready.remove(&coord)
    }

    /// Кладёт чанк в запас. Лишним становится самый далёкий от героя.
    pub fn put(&mut self, coord: IVec2, ready: Ready<Handle<Image>>, center: IVec2) {
        self.ready.insert(coord, ready);
        while self.ready.len() > CAPACITY {
            let coords = self.ready.keys().copied();
            let Some(far) = coords.max_by_key(|coord| (*coord - center).length_squared()) else {
                return;
            };
            self.ready.remove(&far);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{
        sync::{Mutex, MutexGuard, PoisonError},
        time::{Duration, Instant},
    };

    use bevy::tasks::TaskPoolBuilder;

    use super::*;
    use crate::{
        art,
        player::Player,
        world::{
            ChunkRoot, LOAD_RADIUS, Lands, TILE_SIZE, WorldGenerator, chunk_of, missing_chunks,
            stream_chunks, view::GroundPicture,
        },
    };

    /// Тесты запаса идут по одному и в два фоновых потока: рядом звуковые тесты следят
    /// за настоящим временем, и занятые ядра им мешают.
    fn one_at_a_time() -> MutexGuard<'static, ()> {
        static TURN: Mutex<()> = Mutex::new(());
        AsyncComputeTaskPool::get_or_init(|| TaskPoolBuilder::new().num_threads(2).build());
        TURN.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn open(generator: Generator) -> World {
        let mut world = World::new();
        world.insert_resource(WorldMap::new(generator.start()));
        world.insert_resource(WorldGenerator(generator));
        world.insert_resource(GameArt {
            ground: Arc::new(art::ground::sheet()),
            ..default()
        });
        world.init_resource::<Lands>();
        world.init_resource::<Stock>();
        world.init_resource::<Assets<Image>>();
        world.run_system_cached(stream_chunks).unwrap();
        world
    }

    fn center(generator: &Generator) -> IVec2 {
        chunk_of(generator.start())
    }

    /// Переносит героя и ждёт, пока фоновые потоки подготовят всё вокруг.
    fn walk_to(world: &mut World, coord: IVec2) {
        let place = (coord.as_vec2() + 0.5) * CHUNK_SIZE as f32 * TILE_SIZE;
        let mut players = world.query_filtered::<Entity, With<Player>>();
        if let Some(old) = players.iter(world).next() {
            world.despawn(old);
        }
        world.spawn(Player::new(place));
        let started = Instant::now();
        loop {
            let before = world.resource::<WorldMap>().chunks().count();
            world.run_system_cached(stream_chunks).unwrap();
            let map = world.resource::<WorldMap>();
            // За кадр появляется не больше одного чанка.
            assert!(map.chunks().count() <= before + 1);
            if missing_chunks(map, coord).is_empty() && world.resource::<Stock>().tasks.is_empty() {
                return;
            }
            assert!(
                started.elapsed() < Duration::from_secs(60),
                "чанки не готовы"
            );
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    fn grounds(world: &mut World) -> HashMap<IVec2, AssetId<Image>> {
        let mut query = world.query::<(&GroundPicture, &Sprite)>();
        let grounds = query.iter(world);
        grounds
            .map(|(ground, sprite)| (ground.0, sprite.image.id()))
            .collect()
    }

    #[test]
    fn passed_chunks_return_with_the_same_pictures() {
        let _turn = one_at_a_time();
        for generator in [Generator::new(42), Generator::ramon(1)] {
            let home = center(&generator);
            let mut world = open(generator);
            let side = (2 * LOAD_RADIUS + 1) as usize;
            let first = grounds(&mut world);
            assert_eq!(first.len(), side * side, "весь экран готов сразу");

            // Так далеко, что от прежних чанков на экране ничего не остаётся.
            walk_to(&mut world, home + IVec2::X * 8);
            assert!(!grounds(&mut world).contains_key(&home));
            assert!(!world.resource::<Lands>().0.contains_key(&home));
            walk_to(&mut world, home);
            let again = grounds(&mut world);
            for (coord, picture) in first {
                assert_eq!(again[&coord], picture, "{coord}");
            }
            let mut roots = world.query::<&ChunkRoot>();
            let count = roots.iter(&world).count();
            let map = world.resource::<WorldMap>();
            assert_eq!(count, map.chunks().count());
            assert_eq!(count, world.resource::<Lands>().0.len());
        }
    }

    #[test]
    fn background_chunk_is_the_same_as_the_first_ones() {
        let _turn = one_at_a_time();
        let generator = Generator::new(42);
        let home = center(&generator);
        let mut world = open(generator);
        walk_to(&mut world, home + IVec2::X);
        for (coord, chunk) in world.resource::<WorldMap>().chunks() {
            assert_eq!(*chunk, generator.chunk(coord), "{coord}");
        }
    }

    #[test]
    fn felled_tree_stays_felled_after_the_return() {
        let _turn = one_at_a_time();
        let generator = Generator::new(42);
        let home = center(&generator);
        let mut world = open(generator);
        let tile = *world.resource::<Lands>().0[&home]
            .wood
            .keys()
            .next()
            .expect("в чанке есть что рубить");
        let standing = |world: &mut World| {
            let mut query = world.query::<&super::super::felling::Standing>();
            query.iter(world).filter(|plant| plant.0 == tile).count()
        };
        assert_eq!(standing(&mut world), 1);
        world.resource_mut::<WorldMap>().fell(tile);
        walk_to(&mut world, home + IVec2::X * 8);
        walk_to(&mut world, home);
        assert_eq!(standing(&mut world), 0);
        // Для пня и подлеска место дерева помнится.
        assert!(world.resource::<Lands>().0[&home].wood.contains_key(&tile));
    }

    #[test]
    fn stock_forgets_the_farthest_chunks_and_the_old_style() {
        let _turn = one_at_a_time();
        let generator = Generator::new(42);
        let home = center(&generator);
        let mut world = open(generator);
        for step in 1..=4 {
            walk_to(&mut world, home + IVec2::X * 7 * step);
        }
        let stock = world.resource::<Stock>();
        // Последние чанки могли уйти из запаса на карту.
        let count = stock.ready.len();
        assert!((CAPACITY / 2..=CAPACITY).contains(&count), "{count}");
        assert!(!stock.has(home - LOAD_RADIUS), "самый далёкий забыт");
        world.resource_mut::<Stock>().follow_style(Style::Painted);
        assert!(world.resource::<Stock>().ready.is_empty());
    }
}
