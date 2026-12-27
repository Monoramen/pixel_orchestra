//! Живность в мире: появляется вместе с чанком, гуляет у дома и замечает героя.

mod motion;

use motion::Trunk;
pub(super) use motion::{Life, Outdoors};

use bevy::prelude::*;

use super::{
    Chop, Ground, Ramon, TILE_SIZE, WorldMap, depth,
    ecology::{self, Dweller, Zone, doorstep},
    noise::hash,
    ramon, tile_at,
    view::{SHADOW_OPACITY, SHADOWS_Z, fade, plant_bottom},
};
use crate::{
    art::{
        GameArt,
        animals::{AnimalKind, frame},
        beasts::{self, BEAST_FLOOR, BEAST_SIZE},
        grand,
        pixels::SPRITE_SIZE,
        plants::{self, Plant},
    },
    light::LIGHT_Z,
    player::{MovePlayer, Player},
    state::in_world,
    weather::{MoveSky, Sky, snow::Dress},
};

/// После долгой паузы кадра никто не должен прыгать далеко.
const MAX_FRAME_SECONDS: f32 = 0.05;
/// Место, которое занимают лапы, в пикселях от точки на земле.
const PAWS: Rect = Rect {
    min: Vec2::new(-5.0, 0.0),
    max: Vec2::new(5.0, 4.0),
};
/// Птица сидит на ветке, а не на самом кончике листа.
const CLAWS: f32 = 2.0;
/// Светлячки горят поверх вечерней темноты.
const FIREFLY_Z: f32 = LIGHT_Z + 0.5;

/// Объёмный кадр стоит на земле там же, где плоский: середина у них на одной высоте.
const _: () = assert!(BEAST_SIZE as f32 / 2.0 - BEAST_FLOOR == SPRITE_SIZE as f32 / 2.0);

#[derive(Component)]
struct Animal {
    life: Life,
    /// Тень объёмного животного: в прыжке и в полёте она остаётся на земле.
    shadow: Option<Entity>,
    /// Дерево, на верхушке которого оно сидит.
    perch: Option<Plant>,
}

#[derive(Component)]
struct AnimalShadow;

type IsShadow = (With<AnimalShadow>, Without<Animal>);

pub struct WildlifePlugin;

impl Plugin for WildlifePlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Chop>().add_systems(
            Update,
            (leave, live)
                .chain()
                .after(MovePlayer)
                .after(MoveSky)
                .run_if(in_world),
        );
    }
}

/// Животное, которое живёт на этом тайле. Место одно и то же при каждой загрузке чанка.
pub(super) fn settle(dweller: &Dweller, is_isometric: bool) -> Life {
    let Dweller { kind, tile, .. } = *dweller;
    let number = hash(0, 78, tile);
    if let Some(roost) = dweller.roost {
        let mut life = Life::new(kind, roost.place, number);
        life.settle_on(roost);
        return life;
    }
    let trunk = dweller.tree.map(|(tile, plant)| {
        let top = if is_isometric {
            grand::top(plant)
        } else {
            plants::top(plant)
        };
        Trunk {
            tile,
            place: plant_bottom(tile, plant),
            top: top.expect("на дереве сидят и прячутся, только если оно высокое"),
        }
    });
    if let Some(trunk) = trunk
        && matches!(kind, AnimalKind::Crow | AnimalKind::Magpie)
    {
        let mut life = Life::new(kind, trunk.place, number);
        life.top = trunk.top - CLAWS;
        return life;
    }
    let corner = tile.as_vec2() * TILE_SIZE;
    let home = match kind {
        // Слева от ствола, на половине его высоты.
        AnimalKind::Woodpecker => corner + Vec2::new(2.0, 4.0),
        // На суку прямо перед стволом.
        AnimalKind::Owl => corner + Vec2::new(TILE_SIZE / 2.0, 6.0),
        _ => doorstep(tile),
    };
    let mut life = Life::new(kind, home, number);
    life.trunk = trunk;
    life.feed_on(dweller.blooms.clone());
    life.thirst = dweller.thirst;
    life
}

/// Что сейчас вокруг животных.
pub(super) fn outdoors(sky: &Sky) -> Outdoors {
    Outdoors {
        snow: sky.lying(),
        flowers: sky.foliage().flowers(),
        wet: sky.wet(),
        rain: sky.air().rain,
    }
}

/// Кадры объёмного животного и его тени в листе `GameArt::beasts`.
pub(super) fn beast_frames(life: &Life) -> Option<[usize; 2]> {
    Some([
        beasts::frame(life.kind, life.pose(), life.phase(), life.heading)?,
        beasts::shadow_frame(life.kind, life.heading)?,
    ])
}

/// Середина тени на земле.
pub(super) fn shadow_middle(life: &Life) -> Vec3 {
    (life.place.round() + Vec2::Y * (SPRITE_SIZE as f32 / 2.0)).extend(SHADOWS_Z)
}

fn beast_sprite(art: &GameArt, index: usize) -> Sprite {
    let atlas = TextureAtlas {
        layout: art.beasts_layout.clone(),
        index,
    };
    Sprite {
        custom_size: Some(Vec2::splat(BEAST_SIZE as f32)),
        ..Sprite::from_atlas_image(art.beasts.clone(), atlas)
    }
}

/// Животные — потомки чанка: выгружаются вместе с ним.
pub(super) fn spawn(commands: &mut Commands, art: &GameArt, root: Entity, animals: Vec<Dweller>) {
    for dweller in animals {
        let life = settle(&dweller, true);
        let kind = life.kind;
        let perch = dweller.tree.filter(|_| life.sits_on_top());
        let perch = perch.map(|(_, plant)| plant);
        if let Some([index, shadow]) = beast_frames(&life) {
            let shadow = Sprite {
                color: Color::WHITE.with_alpha(SHADOW_OPACITY),
                ..beast_sprite(art, shadow)
            };
            let place = Transform::from_translation(shadow_middle(&life));
            let shadow = commands.spawn((ChildOf(root), AnimalShadow, shadow, place));
            let shadow = Some(shadow.id());
            commands.spawn((
                ChildOf(root),
                beast_sprite(art, index),
                Transform::from_translation(middle(&life)),
                Animal {
                    life,
                    shadow,
                    perch,
                },
            ));
            continue;
        }
        let atlas = TextureAtlas {
            layout: art.animals_layout.clone(),
            index: frame(kind, life.pose()),
        };
        commands.spawn((
            ChildOf(root),
            Sprite {
                flip_x: life.looks_left,
                custom_size: Some(Vec2::splat(SPRITE_SIZE as f32)),
                ..Sprite::from_atlas_image(art.animals.clone(), atlas)
            },
            Transform::from_translation(middle(&life)),
            Animal {
                life,
                shadow: None,
                perch,
            },
        ));
    }
}

/// Середина картинки. Всё округлено до пикселя.
pub(super) fn middle(life: &Life) -> Vec3 {
    let ground = life.place.round();
    let z = match life.kind {
        AnimalKind::Firefly => FIREFLY_Z,
        _ => depth(floor(life)),
    };
    (ground + Vec2::Y * (life.height() + SPRITE_SIZE as f32 / 2.0)).extend(z)
}

/// Где животное стоит в глубину. Птицы на дереве чуть ближе него, чтобы оно их не закрыло.
/// Дерево стоит на нижнем крае тайла, а место дятла и совы выше: на середине ствола.
pub(super) fn floor(life: &Life) -> f32 {
    let ground = life.place.y.round();
    match life.kind {
        AnimalKind::Woodpecker | AnimalKind::Owl => ground - 8.0,
        AnimalKind::Crow | AnimalKind::Magpie => ground - 2.0,
        _ if life.climbs() => ground - 2.0,
        _ => ground,
    }
}

/// Может ли животное стоять в этой точке: утка — только на воде, остальные — только на суше
/// и не на улице, а звери ещё и только среди деревьев.
fn is_free(map: &WorldMap, is_ramon: bool, kind: AnimalKind, place: Vec2) -> bool {
    let paws = Rect::from_corners(place + PAWS.min, place + PAWS.max);
    let zone = |side: f32| {
        let place = place + Vec2::X * side;
        if is_ramon {
            return ramon::haunts::zone(place);
        }
        let cell = map.cell(tile_at(place));
        cell.map_or(Zone::Street, |cell| Zone::of(cell.ground))
    };
    match kind {
        AnimalKind::Duck => [
            paws.min,
            paws.max,
            Vec2::new(paws.min.x, paws.max.y),
            Vec2::new(paws.max.x, paws.min.y),
        ]
        .into_iter()
        .all(|corner| {
            let cell = map.cell(tile_at(corner));
            cell.is_some_and(|cell| cell.ground == Ground::Water)
        }),
        _ => {
            let zones = ecology::zones(kind);
            let sides = [PAWS.min.x, 0.0, PAWS.max.x];
            !map.is_rect_blocked(paws) && sides.iter().all(|side| zones.contains(&zone(*side)))
        }
    }
}

/// Дерево срубили: птицы улетают, белка спрыгивает.
fn leave(mut chops: MessageReader<Chop>, mut animals: Query<&mut Animal>) {
    for chop in chops.read() {
        let Chop::Fell { tile, .. } = chop else {
            continue;
        };
        for mut animal in &mut animals {
            animal.life.lose_tree(*tile);
        }
    }
}

#[expect(clippy::too_many_arguments, reason = "системе нужны все эти ресурсы")]
fn live(
    mut commands: Commands,
    time: Res<Time>,
    map: Res<WorldMap>,
    sky: Res<Sky>,
    ramon: Option<Res<Ramon>>,
    player: Single<&Player>,
    mut animals: Query<(Entity, &mut Animal, &mut Transform, &mut Sprite)>,
    mut shadows: Query<(&mut Transform, &mut Sprite), IsShadow>,
) {
    let seconds = time.delta_secs().min(MAX_FRAME_SECONDS);
    let hero = player.pixel_position();
    let dress = Dress::new(sky.lying(), sky.wind().length(), sky.time());
    let outdoors = outdoors(&sky);
    let is_ramon = ramon.is_some();
    for (entity, mut animal, mut transform, mut sprite) in &mut animals {
        let (kind, flies) = (animal.life.kind, animal.life.flies());
        animal.life.advance(seconds, hero, outdoors.rain, |place| {
            flies || is_free(&map, is_ramon, kind, place)
        });
        let life = &animal.life;
        if life.is_gone() {
            commands.entity(entity).despawn();
            continue;
        }
        let mut place = middle(life);
        if let Some(tree) = animal.perch.filter(|_| !life.is_leaving()) {
            // Верхушку качает ветер, и птицу вместе с ней.
            place.x += dress.sway(tree, life.top, is_ramon);
        }
        transform.set_if_neq(Transform::from_translation(place));
        // Кто не зимует, тот прячется, пока лежит снег, а кто боится дождя — пока он идёт.
        let is_out = if life.is_out(&outdoors) { 1.0 } else { 0.0 };
        fade(&mut sprite, is_out, seconds);
        let shadow = animal
            .shadow
            .and_then(|shadow| shadows.get_mut(shadow).ok());
        if let (Some([index, shade]), Some((mut place, mut shadow))) = (beast_frames(life), shadow)
        {
            show_frame(&mut sprite, index);
            show_frame(&mut shadow, shade);
            fade(&mut shadow, is_out * SHADOW_OPACITY, seconds);
            place.set_if_neq(Transform::from_translation(shadow_middle(life)));
            continue;
        }
        show_frame(&mut sprite, frame(life.kind, life.pose()));
        if sprite.flip_x != life.looks_left {
            sprite.flip_x = life.looks_left;
        }
    }
}

/// Меняет кадр, только если он другой: иначе спрайт каждый раз готовился бы заново.
fn show_frame(sprite: &mut Mut<Sprite>, index: usize) {
    let shown = sprite.texture_atlas.as_ref().map(|atlas| atlas.index);
    if shown != Some(index)
        && let Some(atlas) = &mut sprite.texture_atlas
    {
        atlas.index = index;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        weather::Weather,
        world::{Area, Location, chunk_of, drawn_map::parse, generator::Generator, view},
    };

    fn on_ground(kind: AnimalKind, tile: IVec2) -> Dweller {
        Dweller::new(kind, tile)
    }

    /// Снег лёг: ёж спрятался, лиса осталась.
    #[test]
    fn snow_hides_everyone_but_the_fox() {
        let map = parse(&["@........."]);
        let mut app = App::new();
        let step = std::time::Duration::from_millis(16);
        app.add_plugins(MinimalPlugins)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(step))
            .insert_resource(GameArt::default())
            .insert_resource(Sky::settled(Weather::Snow))
            .add_systems(Update, live);
        app.world_mut().spawn(Player::new(map.start_position()));
        app.insert_resource(map);
        app.add_systems(Startup, |mut commands: Commands, art: Res<GameArt>| {
            let root = commands.spawn_empty().id();
            let kinds = [AnimalKind::Hedgehog, AnimalKind::Fox];
            let animals = kinds.map(|kind| on_ground(kind, IVec2::X * 8)).to_vec();
            spawn(&mut commands, &art, root, animals);
        });
        for _ in 0..60 {
            app.update();
        }
        let world = app.world_mut();
        let mut animals = world.query::<(&Animal, &Sprite)>();
        for (animal, sprite) in animals.iter(world) {
            let is_fox = animal.life.kind == AnimalKind::Fox;
            assert_eq!(sprite.color.alpha(), if is_fox { 1.0 } else { 0.0 });
        }
        let mut shadows = world.query_filtered::<&Sprite, With<AnimalShadow>>();
        let shown = shadows
            .iter(world)
            .filter(|shadow| shadow.color.alpha() > 0.0);
        assert_eq!(shown.count(), 1);
    }

    #[test]
    fn duck_stays_on_water_and_hare_on_land() {
        let map = parse(&["~~~", "@.T"]);
        let (duck, hare) = (AnimalKind::Duck, AnimalKind::Hare);
        let is_free = |map: &WorldMap, kind: &AnimalKind, place| is_free(map, false, *kind, place);
        let (water, land, tree) = (
            Vec2::new(24.0, 20.0),
            Vec2::new(24.0, 4.0),
            Vec2::new(40.0, 4.0),
        );
        assert!(is_free(&map, &duck, water) && !is_free(&map, &duck, land));
        assert!(is_free(&map, &hare, land) && !is_free(&map, &hare, water));
        assert!(!is_free(&map, &hare, tree));
    }

    /// Настоящая система: рядом с героем ёж сворачивается, картинка меняется вместе с ним.
    #[test]
    fn hedgehog_hides_from_the_hero_in_the_real_game() {
        let map = parse(&["@..."]);
        let mut app = App::new();
        let step = std::time::Duration::from_millis(16);
        app.add_plugins(MinimalPlugins)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(step))
            .insert_resource(GameArt::default())
            .insert_resource(Sky::new(1, None))
            .add_systems(Update, live);
        app.world_mut().spawn(Player::new(map.start_position()));
        app.insert_resource(map);
        app.add_systems(Startup, |mut commands: Commands, art: Res<GameArt>| {
            let root = commands.spawn_empty().id();
            let animals = vec![on_ground(AnimalKind::Hedgehog, IVec2::X)];
            spawn(&mut commands, &art, root, animals);
        });
        for _ in 0..5 {
            app.update();
        }
        let mut sprites = app.world_mut().query::<(&Animal, &Sprite)>();
        let (animal, sprite) = sprites.single(app.world()).unwrap();
        let hidden = crate::art::animals::Pose::Alert;
        assert_eq!(
            frame(AnimalKind::Hedgehog, animal.life.pose()),
            frame(AnimalKind::Hedgehog, hidden)
        );
        let [index, _] = beast_frames(&animal.life).unwrap();
        assert_eq!(sprite.texture_atlas.as_ref().unwrap().index, index);
    }

    /// В изометрии зверь поворачивается туда, куда бежит, а в прыжке его тень остаётся на земле.
    #[test]
    fn hare_turns_and_leaves_its_shadow_on_the_ground() {
        let map = parse(&["......", "......", "@.....", "......"]);
        let mut app = App::new();
        let step = std::time::Duration::from_millis(16);
        app.add_plugins(MinimalPlugins)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(step))
            .insert_resource(GameArt::default())
            .insert_resource(Sky::new(1, None))
            .add_systems(Update, live);
        app.world_mut().spawn(Player::new(map.start_position()));
        app.insert_resource(map);
        app.add_systems(Startup, |mut commands: Commands, art: Res<GameArt>| {
            let root = commands.spawn_empty().id();
            let animals = vec![on_ground(AnimalKind::Hare, IVec2::X)];
            spawn(&mut commands, &art, root, animals);
        });
        let mut highest: f32 = 0.0;
        for _ in 0..20 {
            app.update();
            let world = app.world_mut();
            let mut shadows = world.query_filtered::<&Transform, With<AnimalShadow>>();
            let shadow = shadows.single(world).unwrap().translation;
            let mut animals = world.query::<(&Animal, &Transform, &Sprite)>();
            let (animal, place, sprite) = animals.single(world).unwrap();
            let [index, _] = beast_frames(&animal.life).unwrap();
            assert_eq!(sprite.texture_atlas.as_ref().unwrap().index, index);
            assert!(!sprite.flip_x && shadow.z < place.translation.z);
            assert_eq!(shadow.x, place.translation.x);
            highest = highest.max(place.translation.y - shadow.y);
        }
        assert!(highest > 3.0, "{highest}");
    }

    /// Герой гоняет живность усадьбы, но ни на улицу, ни на лужайку никто из зверей не выходит.
    #[test]
    fn beasts_of_the_estate_never_step_on_a_street() {
        let generator = Generator::new(Location::Ramon, 1);
        let mut map = WorldMap::new(generator.start());
        // Лисы живут только у нор, поэтому смотрим вокруг первой из них и у ворот.
        let den = (0..900)
            .map(|index| chunk_of(generator.start()) + IVec2::new(index % 30, index / 30) - 15)
            .find(|coord| !ramon::haunts::dens(*coord).is_empty())
            .unwrap();
        let mut lives = Vec::new();
        for middle in [den, chunk_of(generator.start())] {
            let coords: Vec<_> = super::super::around(middle, 3);
            for coord in &coords {
                map.insert(*coord, generator.chunk(*coord));
            }
            for coord in super::super::around(middle, 2) {
                let area = Area::around(coord, &map, &generator);
                let life = view::ChunkLife::new(coord, &area, &generator);
                lives.extend(life.animals.iter().map(|dweller| settle(dweller, true)));
            }
        }
        lives.retain(|life| !life.flies() && !life.sits_on_top());
        assert!(lives.iter().any(|life| life.kind == AnimalKind::Fox));
        assert!(lives.len() > 5, "{}", lives.len());
        for mut life in lives {
            let kind = life.kind;
            let mut hero = life.place + Vec2::new(60.0, 20.0);
            for frame in 0..60 * 30 {
                // Треть времени герой далеко, остальное — догоняет.
                if frame % 900 < 300 {
                    hero = life.place + Vec2::splat(400.0);
                } else {
                    let way = life.place - hero;
                    hero = hero.lerp(life.place, if way.length() > 200.0 { 0.5 } else { 0.0 });
                    hero += way.normalize_or_zero() * 1.4;
                }
                life.advance(1.0 / 60.0, hero, 0.0, |place| {
                    is_free(&map, true, kind, place)
                });
                let is_up = life.height() > 6.0;
                if frame % 15 == 0 && !is_up && !life.climbs() {
                    let zone = ramon::haunts::zone(life.place);
                    // У самого ствола белка стоит на занятом тайле, но и он не на улице.
                    assert!(ecology::zones(kind).contains(&zone), "{kind:?}: {zone:?}");
                }
            }
        }
    }
}
