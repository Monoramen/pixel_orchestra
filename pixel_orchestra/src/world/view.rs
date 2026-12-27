//! Показ чанков: земля одной картинкой, деревья и кусты отдельными спрайтами,
//! чтобы герой мог зайти за них.

use bevy::{
    prelude::*,
    tasks::{ComputeTaskPool, TaskPool},
};

use super::{
    Area, CHUNK_SIZE, Chunk, ChunkRoot, Lands, TILE_SIZE, WorldMap, depth,
    ecology::{Dweller, Ecology, Spots},
    felling::{Shade, Standing},
    generator::Generator,
    noise::chance,
    painted_land, ramon,
    stock::Pictures,
    terrain::Terrain,
    wildlife,
};
use crate::{
    art::{
        GameArt,
        grand::{self, GRAND_SIZE},
        ground::Swatch,
        pixels::PixelSheet,
        plants::{FLAME_HEIGHT, PLANT_SIZE, Plant},
        shrubs::{SHRUB_SIZE, Shrub},
        style::Style,
    },
    player::Player,
    song::{Beats, Pulse},
    synth::bank::Track,
};

const GROUND_Z: f32 = 0.0;
pub const SHADOWS_Z: f32 = 0.7;
/// На видеокарте это выглядит как 0,42 из `docs/STYLES.md`, смотри `palette::overlay`.
pub const SHADOW_OPACITY: f32 = 0.6;
/// Сколько секунд держится кадр воды.
const WATER_FRAME_SECONDS: f32 = 0.7;
/// Дерево, за которым стоит герой, становится таким прозрачным.
pub(super) const FADED: f32 = 0.35;
/// Как быстро дерево меняет прозрачность, долей в секунду.
const FADE_SPEED: f32 = 4.0;
/// Место кустика цветов в глубину: на сколько оно выше нижнего края картинки.
pub(super) const SHRUB_DEPTH: f32 = 5.0;

/// Сколько секунд куст стоит сдвинутым после удара бочки.
const SHAKE_SECONDS: f32 = 0.09;

/// Два кадра земли с водой.
#[derive(Component)]
pub struct WaterFrames([Handle<Image>; 2]);

/// Земля чанка одной картинкой. Внутри — координаты чанка.
#[derive(Component)]
pub struct GroundPicture(pub(super) IVec2);

/// Высокое дерево. Внутри — место кроны в мире.
#[derive(Component)]
pub struct Crown(Rect);

/// Куст, который вздрагивает на бочку. Внутри — где он стоит по X.
#[derive(Component)]
pub struct Shaking(f32);

/// Всё живое и неподвижное, что стоит на земле чанка.
#[derive(Clone, Default)]
pub(super) struct ChunkLife {
    pub plants: Vec<(IVec2, Plant)>,
    pub animals: Vec<Dweller>,
}

impl ChunkLife {
    pub fn new(coord: IVec2, area: &Area, generator: &Generator) -> Self {
        let ecology = Ecology::new(generator.seed(), coord, area);
        let plants = plants(coord, area);
        Self {
            animals: ecology.animals(area, &spots(coord, &plants)),
            plants,
        }
    }

    /// Убирает срубленное и тех, кто на нём сидел.
    pub fn forget(&mut self, is_felled: impl Fn(IVec2) -> bool) {
        self.plants.retain(|(tile, _)| !is_felled(*tile));
        self.animals.retain(|life| !is_felled(life.tile));
        // Белке больше некуда забраться, но сама она никуда не делась.
        for life in &mut self.animals {
            life.tree = life.tree.filter(|(tile, _)| !is_felled(*tile));
        }
    }
}

/// Расставляет готовый чанк. Ничего долгого здесь быть не должно: это основной поток.
pub(super) fn spawn_chunk(
    commands: &mut Commands,
    art: &GameArt,
    coord: IVec2,
    pictures: &Pictures<Handle<Image>>,
    life: ChunkLife,
) -> Entity {
    let root = commands
        .spawn((
            ChunkRoot(coord),
            Transform::default(),
            Visibility::default(),
        ))
        .id();
    spawn_ground(commands, root, coord, &pictures.ground);
    if let Some(paving) = &pictures.paving {
        super::ramon::spawn_paving(commands, root, coord, paving);
        super::ramon::spawn_lamps(commands, root, coord);
    }
    super::ramon::spawn_buildings(commands, root, coord, &pictures.buildings);
    for (place, shrub) in &pictures.flowers {
        spawn_flowers(commands, art, root, *place, *shrub);
    }
    wildlife::spawn(commands, art, root, life.animals);
    for (tile, plant) in life.plants {
        spawn_plant(commands, art, root, tile, plant);
    }
    root
}

/// Где в чанке могут сидеть птицы и кормиться пчёлы.
pub(super) fn spots(coord: IVec2, plants: &[(IVec2, Plant)]) -> Spots {
    let tall = plants.iter().filter(|(_, plant)| plant.crown().is_some());
    use ramon::haunts;
    Spots {
        // У больших деревьев дупла и сучья выше, чем сидят птицы.
        trunks: Vec::new(),
        tops: tall.copied().collect(),
        blooms: haunts::blooms(coord),
        dens: haunts::dens(coord),
        roosts: haunts::roosts(coord),
        pools: haunts::pools(coord),
    }
}

/// Что стоит в чанке и на каких тайлах мира. За усадьбой ухаживают: ни пней, ни брёвен,
/// только посаженные деревья и кусты.
pub(super) fn plants(coord: IVec2, area: &Area) -> Vec<(IVec2, Plant)> {
    let origin = coord * CHUNK_SIZE;
    let chunk = area.chunk_at(origin);
    let planted = chunk.cells().filter_map(|(local, _)| {
        let tile = origin + local;
        Some((tile, ramon::plant(tile)?))
    });
    let lantern = chunk.lantern.map(|spot| (spot.tile, Plant::Lantern));
    planted.chain(lantern).collect()
}

fn spawn_ground(commands: &mut Commands, root: Entity, coord: IVec2, frames: &[Handle<Image>]) {
    let side = CHUNK_SIZE as f32 * TILE_SIZE;
    let center = (coord.as_vec2() + 0.5) * side;
    let mut ground = commands.spawn((
        ChildOf(root),
        GroundPicture(coord),
        Sprite {
            custom_size: Some(Vec2::splat(side)),
            ..Sprite::from_image(frames[0].clone())
        },
        Transform::from_translation(center.extend(GROUND_Z)),
    ));
    if let [first, second] = frames {
        ground.insert(WaterFrames([first.clone(), second.clone()]));
    }
}

/// Картинки земли в стиле `style`: две, если на чанке есть вода, иначе одна.
pub(super) fn ground_frames(
    style: Style,
    swatches: &PixelSheet,
    terrain: &Terrain,
    chunk: &Chunk,
) -> Vec<PixelSheet> {
    match style {
        Style::Painted => painted_land::paint(terrain, chunk),
        Style::Classic if terrain.has_water() => [Swatch::Water, Swatch::WaterSecondFrame]
            .map(|water| terrain.paint(swatches, water))
            .into(),
        Style::Classic => vec![terrain.paint(swatches, Swatch::Water)],
    }
}

/// Перерисовывает землю загруженных чанков в новом стиле.
pub fn repaint_ground(
    art: Res<GameArt>,
    map: Res<WorldMap>,
    lands: Res<Lands>,
    grounds: Query<(&GroundPicture, &Sprite, Option<&WaterFrames>)>,
    mut images: ResMut<Assets<Image>>,
    mut shown: Local<Style>,
) {
    if *shown == art.style {
        return;
    }
    *shown = art.style;
    if art.style == Style::Painted {
        painted_land::prepare();
    }
    let mut jobs = Vec::new();
    for (GroundPicture(coord), sprite, water) in &grounds {
        if let (Some(chunk), Some(land)) = (map.chunk(*coord), lands.0.get(coord)) {
            let handles = water.map_or(std::slice::from_ref(&sprite.image), |water| &water.0[..]);
            jobs.push((handles, &land.terrain, chunk));
        }
    }
    let (style, swatches) = (art.style, &*art.ground);
    let pool = ComputeTaskPool::get_or_init(TaskPool::default);
    let painted = pool.scope(|scope| {
        for (_, terrain, chunk) in &jobs {
            scope.spawn(async move { ground_frames(style, swatches, terrain, chunk) });
        }
    });
    for ((handles, ..), frames) in jobs.into_iter().zip(painted) {
        for (handle, frame) in handles.iter().zip(frames) {
            if let Some(mut image) = images.get_mut(handle) {
                frame.show_in(&mut image);
            }
        }
    }
}

/// Ставит растение на нижний край тайла вместе с тенью.
fn spawn_plant(commands: &mut Commands, art: &GameArt, root: Entity, tile: IVec2, plant: Plant) {
    let bottom = plant_bottom(tile, plant);
    let grand = grand::column(plant);
    let shrub = Shrub::of(plant);
    let (side, picture, shadow) = match (grand, shrub) {
        (Some(column), _) => (
            GRAND_SIZE,
            grand_sprite(art, column),
            Some(grand_sprite(art, grand::shadow_column())),
        ),
        (_, Some(shrub)) => (
            SHRUB_SIZE,
            shrub_sprite(art, shrub),
            Some(shrub_sprite(art, shrub.shadow())),
        ),
        _ => (
            PLANT_SIZE,
            plant_sprite(art, plant),
            plant_shadow(plant).map(|shadow| plant_sprite(art, shadow)),
        ),
    };
    let center = bottom + Vec2::Y * (side as f32 / 2.0);
    if let Some(shadow) = shadow {
        commands.spawn((
            ChildOf(root),
            Shade(tile),
            Sprite {
                color: Color::WHITE.with_alpha(SHADOW_OPACITY),
                ..shadow
            },
            Transform::from_translation(center.extend(SHADOWS_Z)),
        ));
    }
    let mut entity = commands.spawn((
        ChildOf(root),
        Standing(tile),
        picture,
        Transform::from_translation(center.extend(depth(bottom.y + 2.0))),
    ));
    if let Some(size) = grand.map(|_| grand::crown(plant)).or(plant.crown()) {
        entity.insert(Crown(Rect::from_corners(
            bottom + Vec2::new(-size.x / 2.0, TILE_SIZE * 0.7),
            bottom + Vec2::new(size.x / 2.0, size.y),
        )));
    }
    if matches!(
        plant,
        Plant::Bush | Plant::BushSecond | Plant::RoseHip | Plant::GuelderRose
    ) {
        entity.insert(Shaking(center.x));
    }
}

/// Кустик цветов. Сквозь него ходят, рубить его нельзя.
fn spawn_flowers(commands: &mut Commands, art: &GameArt, root: Entity, bottom: Vec2, shrub: Shrub) {
    let center = bottom + Vec2::Y * (SHRUB_SIZE as f32 / 2.0);
    if !shrub.is_low() {
        commands.spawn((
            ChildOf(root),
            Sprite {
                color: Color::WHITE.with_alpha(SHADOW_OPACITY),
                ..shrub_sprite(art, shrub.shadow())
            },
            Transform::from_translation(center.extend(SHADOWS_Z)),
        ));
    }
    commands.spawn((
        ChildOf(root),
        shrub_sprite(art, shrub),
        Transform::from_translation(center.extend(depth(bottom.y + SHRUB_DEPTH))),
    ));
}

/// Середина нижнего края растения в пикселях мира.
pub fn plant_bottom(tile: IVec2, plant: Plant) -> Vec2 {
    // Лёгкий сдвиг, чтобы роща не стояла ровными рядами.
    let shift = if plant.crown().is_some() {
        (chance(0, 41, tile) * 5.0).floor() - 2.0
    } else {
        0.0
    };
    (tile.as_vec2() + Vec2::new(0.5, 0.0)) * TILE_SIZE + Vec2::new(shift, 0.0)
}

/// У того, что растёт в воде, у низких цветов, грибов и водорослей тени нет.
pub(super) fn plant_shadow(plant: Plant) -> Option<Plant> {
    match plant {
        Plant::Cattail | Plant::CattailSecond | Plant::WaterLily | Plant::LilyPads => None,
        Plant::Toadstools | Plant::BrownMushrooms | Plant::Chanterelles => None,
        Plant::LilyOfTheValley | Plant::Anemones => None,
        Plant::Seaweed | Plant::SeaweedSecond => None,
        Plant::MossyStump | Plant::MossyLog | Plant::Anthill => Some(Plant::WideShadow),
        _ if plant.crown().is_some() => Some(Plant::WideShadow),
        _ => Some(Plant::NarrowShadow),
    }
}

fn plant_sprite(art: &GameArt, plant: Plant) -> Sprite {
    let atlas = TextureAtlas {
        layout: art.plants_layout.clone(),
        index: plant.index(),
    };
    Sprite {
        custom_size: Some(Vec2::splat(PLANT_SIZE as f32)),
        ..Sprite::from_atlas_image(art.plants.clone(), atlas)
    }
}

fn grand_sprite(art: &GameArt, column: usize) -> Sprite {
    let atlas = TextureAtlas {
        layout: art.grand_layout.clone(),
        index: column,
    };
    Sprite {
        custom_size: Some(Vec2::splat(GRAND_SIZE as f32)),
        ..Sprite::from_atlas_image(art.grand.clone(), atlas)
    }
}

fn shrub_sprite(art: &GameArt, shrub: Shrub) -> Sprite {
    let atlas = TextureAtlas {
        layout: art.shrubs_layout.clone(),
        index: shrub.index(),
    };
    Sprite {
        custom_size: Some(Vec2::splat(SHRUB_SIZE as f32)),
        ..Sprite::from_atlas_image(art.shrubs.clone(), atlas)
    }
}

/// Дерево перед героем становится прозрачным, чтобы ребёнок не потерял его из виду.
pub fn fade_trees(
    time: Res<Time>,
    player: Single<&Player>,
    mut trees: Query<(&Crown, &Transform, &mut Sprite)>,
) {
    let hero = player.sprite_rect();
    let hero_depth = depth(hero.min.y);
    for (Crown(crown), transform, mut sprite) in &mut trees {
        let hides = transform.translation.z > hero_depth && !crown.intersect(hero).is_empty();
        let target = if hides { FADED } else { 1.0 };
        fade(&mut sprite, target, time.delta_secs());
    }
}

/// Плавно ведёт непрозрачность к `target`.
pub(super) fn fade(sprite: &mut Mut<Sprite>, target: f32, seconds: f32) {
    let step = FADE_SPEED * seconds;
    let alpha = sprite.color.alpha();
    if alpha != target {
        let next = alpha + (target - alpha).clamp(-step, step);
        sprite.color.set_alpha(next);
    }
}

pub fn shake_bushes(beats: Res<Beats>, mut bushes: Query<(&Shaking, &mut Transform)>) {
    let shift = shake(beats.heard(Track::Kick.index()));
    for (Shaking(home), mut transform) in &mut bushes {
        let x = home + shift;
        if transform.translation.x != x {
            transform.translation.x = x;
        }
    }
}

/// На сколько точек сдвинуты кусты после удара бочки.
fn shake(kick: Option<Pulse>) -> f32 {
    f32::from(kick.is_some_and(|kick| kick.age < SHAKE_SECONDS))
}

pub fn animate_water(time: Res<Time>, mut waters: Query<(&WaterFrames, &mut Sprite)>) {
    let frame = (time.elapsed_secs() / WATER_FRAME_SECONDS) as usize % 2;
    for (WaterFrames(frames), mut sprite) in &mut waters {
        if sprite.image != frames[frame] {
            sprite.image = frames[frame].clone();
        }
    }
}

/// Где у фонаря огонёк относительно центра его спрайта.
pub const FLAME: Vec2 = Vec2::new(0.0, FLAME_HEIGHT - PLANT_SIZE as f32 / 2.0);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bush_shifts_by_one_dot_on_the_kick_and_returns() {
        let after = |age| {
            shake(Some(Pulse {
                age,
                part: 0.0,
                is_held: true,
                loud: true,
            }))
        };
        assert_eq!(shake(None), 0.0);
        assert_eq!([0.0, SHAKE_SECONDS].map(after), [1.0, 0.0]);
    }
}
