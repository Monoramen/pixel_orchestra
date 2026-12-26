//! Удары по деревьям и кустам: растение вздрагивает, а срубленное дерево валится набок и исчезает.
//!
//! Что срублено, помнит [`super::WorldMap`], считает удары `nature`, а здесь только показ.

use std::f32::consts::FRAC_PI_2;

use bevy::prelude::*;

use super::view::{Crown, Shaking};
use crate::art::plants::PLANT_SIZE;

/// Сколько секунд дерево падает. К этому времени `nature` готовит звук и листья.
pub const FALL_SECONDS: f32 = 0.6;
/// Сколько секунд дерево подскакивает после удара о землю и на какой угол.
const REBOUND_SECONDS: f32 = 0.22;
const REBOUND: f32 = 0.14;
/// Сколько секунд оно потом лежит.
const LIE_SECONDS: f32 = 0.2;
/// Сколько секунд упавшее дерево тает.
const MELT_SECONDS: f32 = 0.3;
/// Сколько секунд растение дрожит от удара и сколько держится один сдвиг.
const SHAKE_SECONDS: f32 = 0.2;
const SHIFT_SECONDS: f32 = 0.05;
/// От середины кадра до подошвы ствола: вокруг неё дерево и поворачивается.
fn to_foot(sprite: &Sprite) -> f32 {
    let side = sprite.custom_size.map_or(PLANT_SIZE as f32, |size| size.y);
    side / 2.0 - 2.0
}

/// Растение ударили.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub enum Chop {
    Shake(IVec2),
    /// Куст срублен и исчезает сразу.
    Clear(IVec2),
    /// Дерево срублено и валится: `side` 1 — вправо, −1 — влево.
    Fell {
        tile: IVec2,
        side: f32,
    },
}

impl Chop {
    fn tile(self) -> IVec2 {
        match self {
            Self::Shake(tile) | Self::Clear(tile) | Self::Fell { tile, .. } => tile,
        }
    }
}

/// Тайл, на котором стоит растение.
#[derive(Component)]
pub struct Standing(pub IVec2);

/// Тень растения на этом тайле.
#[derive(Component)]
pub struct Shade(pub IVec2);

/// Растение дрожит от удара.
#[derive(Component)]
pub struct Trembling {
    home: f32,
    age: f32,
}

/// Дерево падает.
#[derive(Component)]
pub struct Falling {
    foot: Vec2,
    side: f32,
    age: f32,
}

/// На сколько точек сдвинуто растение после удара.
fn tremble(age: f32) -> f32 {
    match age {
        age if age >= SHAKE_SECONDS => 0.0,
        age if (age / SHIFT_SECONDS) as i32 % 2 == 0 => 1.0,
        _ => -1.0,
    }
}

/// Наклон падающего дерева в радианах: сначала медленно, потом быстрее.
/// Ударившись о землю, дерево один раз подскакивает.
pub fn tilt(age: f32) -> f32 {
    if age < FALL_SECONDS {
        return FRAC_PI_2 * (age / FALL_SECONDS).powi(2);
    }
    let part = ((age - FALL_SECONDS) / REBOUND_SECONDS).min(1.0);
    FRAC_PI_2 - REBOUND * 4.0 * part * (1.0 - part)
}

/// С какой скоростью растёт наклон до удара о землю, в радианах за секунду.
pub fn tilt_speed(age: f32) -> f32 {
    2.0 * FRAC_PI_2 * age.min(FALL_SECONDS) / (FALL_SECONDS * FALL_SECONDS)
}

/// Растение, которое ещё стоит: его место, картинка и дрожь от прошлого удара.
type Struck<'a> = (
    Entity,
    &'a Standing,
    &'a Transform,
    &'a Sprite,
    Option<&'a Trembling>,
);

pub fn take_chops(
    mut chops: MessageReader<Chop>,
    mut commands: Commands,
    plants: Query<Struck, Without<Falling>>,
    shades: Query<(Entity, &Shade)>,
) {
    for chop in chops.read() {
        let plant = plants.iter().find(|(_, at, ..)| at.0 == chop.tile());
        let Some((entity, _, transform, sprite, trembling)) = plant else {
            continue;
        };
        // Новый удар может застать растение сдвинутым.
        let home = trembling.map_or(transform.translation.x, |trembling| trembling.home);
        match *chop {
            Chop::Shake(_) => {
                commands.entity(entity).insert(Trembling { home, age: 0.0 });
                continue;
            }
            Chop::Clear(_) => commands.entity(entity).despawn(),
            Chop::Fell { side, .. } => {
                let foot = Vec2::new(home, transform.translation.y - to_foot(sprite));
                commands
                    .entity(entity)
                    .remove::<(Crown, Shaking, Trembling)>()
                    .insert(Falling {
                        foot,
                        side,
                        age: 0.0,
                    });
            }
        }
        for (shade, _) in shades.iter().filter(|(_, at)| at.0 == chop.tile()) {
            commands.entity(shade).despawn();
        }
    }
}

/// Работает после `shake_bushes`: удар важнее бочки.
pub fn tremble_plants(
    time: Res<Time>,
    mut commands: Commands,
    mut plants: Query<(Entity, &mut Trembling, &mut Transform)>,
) {
    for (entity, mut trembling, mut transform) in &mut plants {
        trembling.age += time.delta_secs();
        transform.translation.x = trembling.home + tremble(trembling.age);
        if trembling.age >= SHAKE_SECONDS {
            commands.entity(entity).remove::<Trembling>();
        }
    }
}

pub fn drop_trees(
    time: Res<Time>,
    mut commands: Commands,
    mut trees: Query<(Entity, &mut Falling, &mut Transform, &mut Sprite)>,
) {
    for (entity, mut tree, mut transform, mut sprite) in &mut trees {
        tree.age += time.delta_secs();
        let turn = Quat::from_rotation_z(-tree.side * tilt(tree.age));
        let middle = tree.foot + (turn * (Vec3::Y * to_foot(&sprite))).truncate();
        transform.rotation = turn;
        transform.translation = middle.round().extend(transform.translation.z);
        let lying = tree.age - FALL_SECONDS - REBOUND_SECONDS - LIE_SECONDS;
        let left = 1.0 - lying / MELT_SECONDS;
        if left <= 0.0 {
            commands.entity(entity).despawn();
        } else if left < sprite.color.alpha() {
            sprite.color.set_alpha(left);
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::time::TimeUpdateStrategy;

    use super::*;

    #[test]
    fn tree_falls_faster_and_faster_and_then_lies() {
        assert_eq!(tilt(0.0), 0.0);
        assert!(tilt(FALL_SECONDS / 2.0) < FRAC_PI_2 / 2.0);
        assert_eq!(tilt(FALL_SECONDS * 2.0), FRAC_PI_2);
    }

    /// Настоящие системы: удар возвращает дерево на место, последний его валит и убирает.
    #[test]
    fn struck_tree_returns_to_its_place_and_felled_one_disappears() {
        let mut app = App::new();
        let frame = std::time::Duration::from_millis(16);
        app.add_plugins(MinimalPlugins)
            .insert_resource(TimeUpdateStrategy::ManualDuration(frame))
            .add_message::<Chop>()
            .add_systems(Update, (take_chops, tremble_plants, drop_trees).chain());
        let tile = IVec2::new(-3, 2);
        let place = Transform::from_xyz(-40.0, 56.0, 50.0);
        let world = app.world_mut();
        let tree = world.spawn((Standing(tile), Sprite::default(), place)).id();
        let shade = world.spawn((Shade(tile), Sprite::default(), place)).id();
        let other = (Standing(IVec2::ZERO), Sprite::default(), place);
        let other = world.spawn(other).id();

        for _ in 0..2 {
            app.world_mut().write_message(Chop::Shake(tile));
            app.update();
            app.update();
            assert_ne!(app.world().get::<Transform>(tree), Some(&place));
        }
        for _ in 0..20 {
            app.update();
        }
        assert_eq!(app.world().get::<Transform>(tree), Some(&place));

        app.world_mut()
            .write_message(Chop::Fell { tile, side: 1.0 });
        for _ in 0..30 {
            app.update();
        }
        let fallen = app.world().get::<Transform>(tree).unwrap();
        assert!(fallen.translation.x > place.translation.x + 5.0);
        assert!(app.world().get_entity(shade).is_err());
        for _ in 0..70 {
            app.update();
        }
        assert!(app.world().get_entity(tree).is_err());
        assert_eq!(app.world().get::<Transform>(other), Some(&place));
    }
}
