//! Мир: генерация от seed, загрузка чанков вокруг героя и текущая местность.

mod alley;
mod biome;
mod cottage;
#[cfg(test)]
pub mod drawn_map;
mod ecology;
mod felling;
mod generator;
mod iso;
mod map;
pub(crate) mod noise;
mod painted_land;
#[cfg(test)]
mod picture;
mod ramon;
mod stock;
mod terrain;
mod valley;
mod view;
mod wildlife;

pub use biome::{Biome, CurrentBiome};
pub use iso::to_screen;
pub use map::{
    CHUNK_SIZE, Cell, Chunk, Ground, ItemSpot, Object, TILE_SIZE, WorldMap, chunk_of, tile_at,
};
pub(crate) use ramon::along_ground;
use ramon::{litter::Patch, puddles::Puddles};

#[cfg(test)]
pub use {generator::around_start, map::reachable};

pub use felling::{Chop, FALL_SECONDS, tilt, tilt_speed};
pub use generator::STARTER_RADIUS;
pub use terrain::{Material, wobble};
pub use valley::{Brook, Edit, SIDES, Valley};
pub use view::{FLAME, SHADOW_OPACITY, SHADOWS_Z, plant_bottom};

use std::{borrow::Cow, collections::HashMap};

use bevy::prelude::*;

use crate::{
    art::{GameArt, grand::GRAND_SCALE, plants::Plant},
    player::{MovePlayer, Player},
    song::{Beats, PlaySong},
    state::GameState,
};
use generator::Generator;
use stock::{Ready, Stock};
use terrain::Terrain;

/// Чанки загружаются на таком расстоянии от героя: до края экрана меньше двух чанков.
pub const LOAD_RADIUS: i32 = 2;
/// Выгружаются чуть дальше, чтобы на границе чанк не создавался снова и снова.
const KEEP_RADIUS: i32 = 3;

#[derive(Resource)]
struct WorldGenerator(Generator);

/// Чанк глазами `nature`: что нарисовано в каждом пикселе и откуда течёт ручей.
pub struct Land {
    pub terrain: Terrain,
    pub valley: Option<Valley>,
    /// Деревья и кусты, которые можно срубить, вместе с уже срубленными.
    pub wood: HashMap<IVec2, Plant>,
    /// Во сколько раз деревья здесь выше обычных.
    pub tree_scale: f32,
    /// Опавшая листва. Она бывает только в усадьбе.
    pub litter: Vec<Patch>,
    /// Где после дождя стоит вода. Тоже только в усадьбе.
    pub puddles: Option<Puddles>,
}

impl Land {
    fn new(coord: IVec2, area: &Area, generator: &Generator, plants: &[(IVec2, Plant)]) -> Self {
        // На скалу не забраться, её деревья не трогаем.
        let can_chop = |(tile, plant): &&(IVec2, Plant)| {
            plant.wood().is_some() && area.ground(*tile) != Ground::Rock
        };
        let wood: HashMap<_, _> = plants.iter().filter(can_chop).copied().collect();
        Self {
            litter: if area.is_ramon {
                ramon::litter::patches(coord, wood.iter())
            } else {
                Vec::new()
            },
            puddles: area.is_ramon.then(|| Puddles::new(coord)),
            wood,
            terrain: Terrain::new(coord, |tile| area.ground(tile)),
            // В усадьбе ручьёв нет.
            valley: (!area.is_ramon)
                .then(|| Valley::find(coord, area, generator))
                .flatten(),
            tree_scale: if area.is_ramon { GRAND_SCALE } else { 1.0 },
        }
    }
}

/// Земля загруженных чанков.
#[derive(Resource, Default)]
pub struct Lands(pub HashMap<IVec2, Land>);

impl Lands {
    /// Чанк, в котором лежит пиксель мира, и место пикселя в нём.
    pub fn at(&self, pixel: IVec2) -> Option<(&Land, IVec2)> {
        let side = IVec2::splat(CHUNK_SIZE * TILE_SIZE as i32);
        let land = self.0.get(&pixel.div_euclid(side))?;
        Some((land, pixel.rem_euclid(side)))
    }

    pub fn material(&self, pixel: IVec2) -> Option<Material> {
        let (land, local) = self.at(pixel)?;
        Some(land.terrain.material(local))
    }

    /// Земля для карты из теста, без ручьёв.
    #[cfg(test)]
    pub fn of(map: &WorldMap) -> Self {
        let ground = |tile| map.cell(tile).map_or(Ground::Grass, |cell| cell.ground);
        let wood = |coord: IVec2, chunk: &Chunk| {
            let plants = chunk.cells().filter_map(|(local, cell)| {
                let plant = match cell.object? {
                    Object::Tree => Plant::BigTree,
                    Object::Pine => Plant::Pine,
                    Object::Bush => Plant::Bush,
                    Object::Stone | Object::Cottage | Object::Wall | Object::Fence => return None,
                };
                Some((coord * CHUNK_SIZE + local, plant))
            });
            plants.collect()
        };
        let land = |coord, chunk| Land {
            terrain: Terrain::new(coord, ground),
            valley: None,
            tree_scale: 1.0,
            litter: Vec::new(),
            puddles: None,
            wood: wood(coord, chunk),
        };
        Self(
            map.chunks()
                .map(|(coord, chunk)| (coord, land(coord, chunk)))
                .collect(),
        )
    }
}

/// Порядок показа всего, что стоит на земле: у кого основание ниже на экране, тот впереди.
/// Значения лежат между землёй и вечерней темнотой на миллионы пикселей от старта.
pub fn depth(bottom: f32) -> f32 {
    50.0 - bottom * 1e-5
}

/// Корень загруженного чанка: всё, что в нём стоит, — его потомки.
#[derive(Component)]
pub struct ChunkRoot(pub IVec2);

/// Чанки появились или исчезли.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct StreamChunks;

/// Усадьба в изометрии: с ней игра открывается, если не просить другую карту.
/// Ресурс добавляют до `GamePlugin`.
#[derive(Resource)]
pub struct Ramon;

pub struct WorldGenPlugin {
    pub seed: u32,
    /// Тестовая карта из `alley` вместо обычного мира.
    pub is_alley: bool,
}

impl Plugin for WorldGenPlugin {
    fn build(&self, app: &mut App) {
        info!("Мир номер {}", self.seed);
        let generator = if self.is_alley {
            Generator::alley(self.seed)
        } else if app.world().contains_resource::<Ramon>() {
            Generator::ramon(self.seed)
        } else {
            Generator::new(self.seed)
        };
        app.add_plugins(wildlife::WildlifePlugin)
            .insert_resource(WorldMap::new(generator.start()))
            .insert_resource(WorldGenerator(generator))
            .init_resource::<CurrentBiome>()
            .init_resource::<Beats>()
            .init_resource::<Lands>()
            .init_resource::<Stock>()
            .add_message::<Chop>()
            .add_systems(OnExit(GameState::Loading), stream_chunks)
            .add_systems(
                Update,
                (
                    (view::repaint_ground, stream_chunks.in_set(StreamChunks)).chain(),
                    notice_biome,
                    view::fade_trees,
                    (ramon::fade_buildings, ramon::dress::dress_buildings)
                        .run_if(resource_exists::<Ramon>),
                    view::animate_water,
                    (
                        view::shake_bushes.after(PlaySong),
                        felling::take_chops.after(StreamChunks),
                        felling::tremble_plants,
                        felling::drop_trees,
                    )
                        .chain(),
                )
                    .after(MovePlayer)
                    .run_if(not(in_state(GameState::Loading))),
            );
    }
}

/// Чанки тестовой карты вокруг старта.
#[cfg(test)]
pub fn alley_map() -> WorldMap {
    let generator = Generator::alley(1);
    let mut map = WorldMap::new(generator.start());
    for coord in missing_chunks(&map, IVec2::ZERO) {
        map.insert(coord, generator.chunk(coord));
    }
    map
}

/// Чанк вместе с восемью соседями: от них зависят его края.
pub struct Area<'a> {
    is_ramon: bool,
    seed: u32,
    corner: IVec2,
    chunks: Vec<Cow<'a, Chunk>>,
}

impl<'a> Area<'a> {
    /// Незагруженных соседей строит заново.
    fn around(coord: IVec2, map: &'a WorldMap, generator: &Generator) -> Self {
        let corner = coord - 1;
        let chunks = (0..9)
            .map(|index| corner + IVec2::new(index % 3, index / 3))
            .map(|near| match map.chunk(near) {
                Some(chunk) => Cow::Borrowed(chunk),
                None => Cow::Owned(generator.chunk(near)),
            })
            .collect();
        Self {
            is_ramon: generator.is_ramon(),
            seed: generator.seed(),
            corner,
            chunks,
        }
    }

    /// Паникует, если тайл дальше соседнего чанка.
    fn chunk_at(&self, tile: IVec2) -> &Chunk {
        let place = chunk_of(tile) - self.corner;
        &self.chunks[(place.y * 3 + place.x) as usize]
    }

    fn cell(&self, tile: IVec2) -> Cell {
        let local = tile.rem_euclid(IVec2::splat(CHUNK_SIZE));
        let cell = self.chunk_at(tile).cell(local);
        cell.expect("координаты внутри чанка")
    }

    fn ground(&self, tile: IVec2) -> Ground {
        self.cell(tile).ground
    }

    /// Стоит ли здесь источник, видимый или спрятанный, или лежит куча листьев.
    fn has_item(&self, tile: IVec2) -> bool {
        self.chunk_at(tile).is_taken(tile)
    }
}

/// Квадрат чанков вокруг `center`: сначала ближние.
fn around(center: IVec2, radius: i32) -> Vec<IVec2> {
    let mut coords: Vec<_> = (-radius..=radius)
        .flat_map(|y| (-radius..=radius).map(move |x| center + IVec2::new(x, y)))
        .collect();
    coords.sort_by_key(|coord| (*coord - center).length_squared());
    coords
}

/// Какие чанки пора загрузить: сначала ближние.
fn missing_chunks(map: &WorldMap, center: IVec2) -> Vec<IVec2> {
    let mut coords = around(center, LOAD_RADIUS);
    coords.retain(|coord| map.chunk(*coord).is_none());
    coords
}

/// Из чего расставлен чанк, который сейчас на карте. С этим он вернётся в запас.
#[derive(Component)]
struct Shown {
    life: view::ChunkLife,
    pictures: stock::Pictures<Handle<Image>>,
}

#[expect(clippy::too_many_arguments, reason = "системе нужны все эти ресурсы")]
fn stream_chunks(
    player: Option<Single<&Player>>,
    generator: Res<WorldGenerator>,
    art: Res<GameArt>,
    mut roots: Query<(Entity, &ChunkRoot, &mut Shown)>,
    mut stock: ResMut<Stock>,
    mut map: ResMut<WorldMap>,
    mut lands: ResMut<Lands>,
    mut images: ResMut<Assets<Image>>,
    mut commands: Commands,
) {
    let position = player
        .as_ref()
        .map_or(map.start_position(), |player| player.pixel_position());
    let center = chunk_of(tile_at(position));

    stock.follow_style(art.style);
    let missing = missing_chunks(&map, center);
    // В начале нужен весь экран сразу, а на ходу чанки считаются в фоне
    // и встают на место по одному за кадр, чтобы не было рывков.
    let at_once = if player.is_some() {
        stock.receive(center, &mut images);
        1
    } else {
        stock.prepare_now(&missing, &generator.0, &map, &art, &mut images);
        usize::MAX
    };
    let ready: Vec<_> = missing
        .into_iter()
        .filter(|coord| stock.has(*coord))
        .take(at_once)
        .collect();
    for coord in ready {
        let Some(Ready {
            chunk,
            life,
            land,
            pictures,
        }) = stock.take(coord)
        else {
            continue;
        };
        let mut seen = life.clone();
        seen.forget(|tile| map.is_felled(tile));
        let is_ramon = generator.0.is_ramon();
        let root = view::spawn_chunk(
            &mut commands,
            &art,
            coord,
            &chunk,
            &pictures,
            seen,
            is_ramon,
        );
        commands.entity(root).insert(Shown { life, pictures });
        map.insert(coord, chunk);
        lands.0.insert(coord, land);
    }
    for (entity, ChunkRoot(coord), mut shown) in &mut roots {
        if (*coord - center).abs().max_element() <= KEEP_RADIUS {
            continue;
        }
        if let (Some(chunk), Some(land)) = (map.remove(*coord), lands.0.remove(coord)) {
            let ready = Ready {
                chunk,
                land,
                life: std::mem::take(&mut shown.life),
                pictures: shown.pictures.clone(),
            };
            stock.put(*coord, ready, center);
        }
        commands.entity(entity).despawn();
    }
    stock.order(center, &generator.0, &map, &art);
}

fn notice_biome(
    player: Single<&Player>,
    generator: Res<WorldGenerator>,
    mut current: ResMut<CurrentBiome>,
) {
    let biome = generator.0.biome(tile_at(player.pixel_position()));
    current.set_if_neq(CurrentBiome(biome));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen_never_shows_the_edge_of_the_loaded_world() {
        let loaded = (LOAD_RADIUS * CHUNK_SIZE) as f32 * TILE_SIZE;
        assert!(crate::camera::VIEW_SIZE.as_vec2().max_element() / 2.0 < loaded);
    }

    #[test]
    fn near_chunks_are_loaded_first_and_only_once() {
        let generator = Generator::new(1);
        let mut map = WorldMap::new(generator.start());
        let center = IVec2::new(-4, 9);
        let missing = missing_chunks(&map, center);
        assert_eq!((missing.len(), missing[0]), (25, center));
        for coord in missing {
            map.insert(coord, generator.chunk(coord));
        }
        assert!(missing_chunks(&map, center).is_empty());
        assert_eq!(missing_chunks(&map, center + IVec2::X).len(), 5);
    }

    #[test]
    fn lower_things_are_in_front_even_far_from_the_start() {
        for y in [0.0, 5000.0, -300_000.0, 300_000.0] {
            assert!(depth(y) > depth(y + 1.0));
            assert!(depth(y) > 1.0 && depth(y) < crate::light::LIGHT_Z);
        }
    }
}
