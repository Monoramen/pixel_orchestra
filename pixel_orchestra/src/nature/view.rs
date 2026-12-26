//! Два слоя природы на экране: на земле и перед героем.

use bevy::prelude::*;

use super::{Nature, Place, draw};
use crate::{
    art::{GameArt, draw_layer, layer},
    camera::{CameraFollow, WorldCamera},
    player::Player,
    state::{GameState, in_world},
    world::{Lands, WorldMap, depth},
};

/// Выше мелочей на земле, но ниже теней от растений.
const GROUND_Z: f32 = 0.6;

#[derive(Component)]
struct GroundLayer;

#[derive(Component)]
struct FrontLayer;

pub struct NatureViewPlugin;

impl Plugin for NatureViewPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnExit(GameState::Loading), spawn_layers)
            .add_systems(
                PostUpdate,
                paint
                    .after(CameraFollow)
                    .before(TransformSystems::Propagate)
                    // На паузе природа стоит, но новый стиль виден сразу.
                    .run_if(in_world.or_eager(resource_exists_and_changed::<GameArt>)),
            );
    }
}

fn spawn_layers(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    camera: Single<Entity, With<WorldCamera>>,
) {
    let (ground, front) = (layer(&mut images), layer(&mut images));
    commands.entity(*camera).with_children(|screen| {
        screen.spawn((GroundLayer, ground, Transform::from_xyz(0.0, 0.0, GROUND_Z)));
        screen.spawn((FrontLayer, front, Visibility::Hidden));
    });
}

type Front<'w, 's> = Single<
    'w,
    's,
    (
        &'static Sprite,
        &'static mut Transform,
        &'static mut Visibility,
    ),
    (With<FrontLayer>, Without<WorldCamera>),
>;

#[expect(clippy::too_many_arguments, reason = "системе нужны все эти ресурсы")]
fn paint(
    nature: Res<Nature>,
    art: Res<GameArt>,
    map: Res<WorldMap>,
    lands: Res<Lands>,
    camera: Single<&Transform, With<WorldCamera>>,
    player: Single<&Player>,
    ground: Single<&Sprite, With<GroundLayer>>,
    front: Front,
    mut images: ResMut<Assets<Image>>,
    mut scratch: Local<Vec<u8>>,
) {
    let center = camera.translation.truncate().as_ivec2();
    let place = Place {
        map: &map,
        lands: &lands,
    };
    let hero = player.sprite_rect().min.y;
    if let Some(mut image) = images.get_mut(&ground.image) {
        draw_layer(art.style, &mut image, &mut scratch, |rgba| {
            draw::paint_ground(&nature, place, center, hero, rgba);
        });
    }
    let (sprite, mut transform, mut visibility) = front.into_inner();
    // Сразу перед героем: деревья ближе к зрителю закрывают и листья.
    transform.translation.z = depth(hero - 1.0) - camera.translation.z;
    let any = draw::has_front(&nature, hero);
    visibility.set_if_neq(if any {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    });
    if any && let Some(mut image) = images.get_mut(&sprite.image) {
        draw_layer(art.style, &mut image, &mut scratch, |rgba| {
            draw::paint_front(&nature, center, hero, rgba);
        });
    }
}
