//! Живность в мире: появляется вместе с чанком, гуляет у дома и замечает героя.

mod motion;

pub(super) use motion::Life;

use bevy::prelude::*;

use super::{
    Chop, Ground, TILE_SIZE, WorldMap, depth,
    noise::hash,
    tile_at,
    view::{SHADOW_OPACITY, SHADOWS_Z},
};
use crate::{
    art::{
        GameArt,
        animals::{AnimalKind, frame},
        beasts::{self, BEAST_FLOOR, BEAST_SIZE},
        pixels::SPRITE_SIZE,
    },
    light::LIGHT_Z,
    player::{MovePlayer, Player},
    state::in_world,
};

/// После долгой паузы кадра никто не должен прыгать далеко.
const MAX_FRAME_SECONDS: f32 = 0.05;
/// Место, которое занимают лапы, в пикселях от точки на земле.
const PAWS: Rect = Rect {
    min: Vec2::new(-5.0, 0.0),
    max: Vec2::new(5.0, 4.0),
};
/// Светлячки горят поверх вечерней темноты.
const FIREFLY_Z: f32 = LIGHT_Z + 0.5;

/// Объёмный кадр стоит на земле там же, где плоский: середина у них на одной высоте.
const _: () = assert!(BEAST_SIZE as f32 / 2.0 - BEAST_FLOOR == SPRITE_SIZE as f32 / 2.0);

#[derive(Component)]
struct Animal {
    life: Life,
    /// Тень объёмного животного: в прыжке и в полёте она остаётся на земле.
    shadow: Option<Entity>,
}

#[derive(Component)]
struct AnimalShadow;

type IsShadow = (With<AnimalShadow>, Without<Animal>);

pub struct WildlifePlugin;

impl Plugin for WildlifePlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Chop>().add_systems(
            Update,
            (leave, live).chain().after(MovePlayer).run_if(in_world),
        );
    }
}

/// Животное, которое живёт на этом тайле. Место одно и то же при каждой загрузке чанка.
pub(super) fn settle(kind: AnimalKind, tile: IVec2) -> Life {
    let corner = tile.as_vec2() * TILE_SIZE;
    let home = corner
        + match kind {
            // Слева от ствола, на половине его высоты.
            AnimalKind::Woodpecker => Vec2::new(2.0, 4.0),
            // На суку прямо перед стволом.
            AnimalKind::Owl => Vec2::new(TILE_SIZE / 2.0, 6.0),
            _ => Vec2::new(TILE_SIZE / 2.0, 4.0),
        };
    Life::new(kind, home, hash(0, 78, tile))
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

/// Животные — потомки чанка: выгружаются вместе с ним. В изометрии они объёмные.
pub(super) fn spawn(
    commands: &mut Commands,
    art: &GameArt,
    root: Entity,
    animals: Vec<(AnimalKind, IVec2)>,
    is_isometric: bool,
) {
    for (kind, tile) in animals {
        let life = settle(kind, tile);
        if let Some([index, shadow]) = beast_frames(&life).filter(|_| is_isometric) {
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
                Animal { life, shadow },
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
            Animal { life, shadow: None },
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

/// Где животное стоит в глубину. Дятел и сова сидят на стволе, поэтому они ближе дерева:
/// оно стоит на нижнем крае тайла.
pub(super) fn floor(life: &Life) -> f32 {
    let ground = life.place.y.round();
    match life.kind {
        AnimalKind::Woodpecker | AnimalKind::Owl => ground - 8.0,
        _ => ground,
    }
}

/// Может ли животное стоять в этой точке: утка — только на воде, остальные — только на суше.
fn is_free(map: &WorldMap, life: &Life, place: Vec2) -> bool {
    let paws = Rect::from_corners(place + PAWS.min, place + PAWS.max);
    match life.kind {
        _ if life.flies() => true,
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
        _ => !map.is_rect_blocked(paws),
    }
}

/// Дерево срубили: дятел и сова улетают.
fn leave(mut chops: MessageReader<Chop>, mut animals: Query<&mut Animal>) {
    for chop in chops.read() {
        let Chop::Fell { tile, .. } = chop else {
            continue;
        };
        for mut animal in &mut animals {
            if animal.life.sits_on(*tile) {
                animal.life.leave();
            }
        }
    }
}

fn live(
    mut commands: Commands,
    time: Res<Time>,
    map: Res<WorldMap>,
    player: Single<&Player>,
    mut animals: Query<(Entity, &mut Animal, &mut Transform, &mut Sprite)>,
    mut shadows: Query<(&mut Transform, &mut Sprite), IsShadow>,
) {
    let seconds = time.delta_secs().min(MAX_FRAME_SECONDS);
    let hero = player.pixel_position();
    for (entity, mut animal, mut transform, mut sprite) in &mut animals {
        let life = &animal.life;
        // Правила места зависят только от вида, а не от того, где животное сейчас.
        let rules = life.clone();
        animal
            .life
            .advance(seconds, hero, |place| is_free(&map, &rules, place));
        let life = &animal.life;
        if life.is_gone() {
            commands.entity(entity).despawn();
            continue;
        }
        transform.set_if_neq(Transform::from_translation(middle(life)));
        let shadow = animal
            .shadow
            .and_then(|shadow| shadows.get_mut(shadow).ok());
        if let (Some([index, shade]), Some((mut place, mut shadow))) = (beast_frames(life), shadow)
        {
            show_frame(&mut sprite, index);
            show_frame(&mut shadow, shade);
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
    use crate::world::drawn_map::parse;

    #[test]
    fn duck_stays_on_water_and_hare_on_land() {
        let map = parse(&["~~~", "@.T"]);
        let (duck, hare) = [AnimalKind::Duck, AnimalKind::Hare]
            .map(|kind| settle(kind, IVec2::ZERO))
            .into();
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
            .add_systems(Update, live);
        app.world_mut().spawn(Player::new(map.start_position()));
        app.insert_resource(map);
        app.add_systems(Startup, |mut commands: Commands, art: Res<GameArt>| {
            let root = commands.spawn_empty().id();
            let animals = vec![(AnimalKind::Hedgehog, IVec2::X)];
            spawn(&mut commands, &art, root, animals, false);
        });
        for _ in 0..5 {
            app.update();
        }
        let mut sprites = app.world_mut().query::<(&Animal, &Sprite)>();
        let (_, sprite) = sprites.single(app.world()).unwrap();
        let hidden = frame(AnimalKind::Hedgehog, crate::art::animals::Pose::Alert);
        assert_eq!(sprite.texture_atlas.as_ref().unwrap().index, hidden);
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
            .add_systems(Update, live);
        app.world_mut().spawn(Player::new(map.start_position()));
        app.insert_resource(map);
        app.add_systems(Startup, |mut commands: Commands, art: Res<GameArt>| {
            let root = commands.spawn_empty().id();
            let animals = vec![(AnimalKind::Hare, IVec2::X)];
            spawn(&mut commands, &art, root, animals, true);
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
}
