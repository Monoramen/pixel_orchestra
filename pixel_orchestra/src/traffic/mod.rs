//! Машины на улицах: едут по своей полосе, ждут друг друга на перекрёстках, объезжают стоящих
//! у обочины, останавливаются перед героем, дымят, светят фарами и мигают перед поворотом.

mod drive;
mod lamps;
mod roads;
mod smoke;

use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, LazyLock},
};

use bevy::{
    image::{TextureAtlas, TextureAtlasLayout},
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, TaskPool, futures::check_ready},
};

use crate::{
    art::pixels::PixelSheet,
    light::{Daytime, Glow},
    player::{MovePlayer, Player},
    state::in_world,
    weather::{MoveSky, Sky},
    world::{
        Ramon, SHADOW_OPACITY, SHADOWS_Z, WorldMap, depth, plan_at,
        ramon::garage::{self, Frame, HEADINGS, Make, Pose},
        to_screen,
    },
};
use drive::{Traffic, is_seen};
use roads::{Roads, Street};
use smoke::{Puff, Smoke};

/// После долгой паузы кадра машины не должны прыгать далеко.
const MAX_FRAME_SECONDS: f32 = 0.05;
/// Машина, за которой стоит герой, становится такой прозрачной, и как быстро.
const FADED: f32 = 0.35;
const FADE_SPEED: f32 = 4.0;

static ROADS: LazyLock<Roads> = LazyLock::new(|| {
    let streets = garage::streets().map(|(half, points)| Street {
        half,
        points: points.to_vec(),
    });
    let (streets, obstacles): (Vec<_>, Vec<_>) = (streets.collect(), garage::obstacles().collect());
    Roads::new(&streets, &obstacles, garage::reach)
});

pub struct TrafficPlugin;

impl Plugin for TrafficPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Streets>()
            .init_resource::<Puffs>()
            .init_resource::<Lamps>()
            .init_resource::<Pictures>()
            .add_systems(
                Update,
                (
                    // Герой идёт после машин: в ту, что только что подъехала, он уже упрётся.
                    drive.before(MovePlayer),
                    (show_cars, show_smoke, show_lamps)
                        .chain()
                        .after(MovePlayer)
                        .after(MoveSky),
                )
                    .run_if(in_world.and_then(resource_exists::<Ramon>)),
            );
    }
}

#[derive(Resource, Default)]
struct Streets(Traffic);

#[derive(Resource, Default)]
struct Puffs {
    smoke: Smoke,
    dots: Dots,
}

#[derive(Resource, Default)]
struct Lamps {
    dots: Dots,
    beams: Vec<Entity>,
}

/// Свет от огней машины.
#[derive(Component)]
struct Beam;

/// Рисунок машины, отправленный видеокарте.
struct Picture {
    frame: Frame,
    sheet: Handle<Image>,
    shadow: Handle<Image>,
}

/// Спрайты одной машины: тень и столбцы кузова, у каждого своя глубина.
struct Shown {
    shadow: Entity,
    strips: Vec<Entity>,
    alpha: f32,
}

#[derive(Resource, Default)]
struct Pictures {
    /// Модели, которые рисуются в фоне (`None` — уже готова), и рисунки, которые ещё
    /// не понадобились.
    drawing: HashMap<Make, Option<Task<Vec<Frame>>>>,
    drawn: HashMap<(Make, u8), Frame>,
    ready: HashMap<(Make, u8), Arc<Picture>>,
    shown: HashMap<u32, Shown>,
}

impl Pictures {
    /// Рисует модель со всех сторон в фоне, пока машина ещё за краем экрана: рисунок стоит
    /// нескольких миллисекунд, и в повороте кадры шли бы рывками.
    fn prepare(&mut self, make: Make) {
        let drawing = self.drawing.entry(make).or_insert_with(|| {
            let pool = AsyncComputeTaskPool::get_or_init(TaskPool::default);
            Some(pool.spawn(async move {
                let ways = 0..HEADINGS;
                ways.map(|way| Frame::new(make, way)).collect()
            }))
        });
        if let Some(frames) = drawing.as_mut().and_then(check_ready) {
            *drawing = None;
            let frames = (0..HEADINGS).zip(frames);
            self.drawn
                .extend(frames.map(|(way, frame)| ((make, way), frame)));
        }
    }

    /// Рисует машину под новым углом один раз, дальше берёт готовое.
    fn take(&mut self, pose: &Pose, images: &mut Assets<Image>) -> Arc<Picture> {
        let (make, heading) = (pose.make, pose.heading);
        let picture = self.ready.entry((make, heading)).or_insert_with(|| {
            let drawn = self.drawn.remove(&(make, heading));
            let frame = drawn.unwrap_or_else(|| Frame::new(make, heading));
            Arc::new(Picture {
                sheet: images.add(frame.sheet.clone().into_image()),
                shadow: images.add(frame.shadow.clone().into_image()),
                frame,
            })
        });
        Arc::clone(picture)
    }
}

/// Часть машины, клуб дыма или огонь.
#[derive(Component)]
struct TrafficSprite;

fn drive(
    time: Res<Time>,
    player: Single<&Player>,
    mut streets: ResMut<Streets>,
    mut map: ResMut<WorldMap>,
) {
    let seconds = time.delta_secs().min(MAX_FRAME_SECONDS);
    let hero = plan_at(player.ground());
    let traffic = &mut streets.0;
    traffic.advance(&ROADS, seconds, hero, !player.is_on_bridge());
    let near = traffic.cars.iter().map(|car| car.pose(&ROADS));
    let near = near.filter(|pose| is_seen(to_screen(pose.middle - hero)));
    // Мини-карта перерисовывается, когда меняется карта, а машин на ней нет.
    map.bypass_change_detection().cars = near.collect();
}

fn show_cars(
    time: Res<Time>,
    player: Single<&Player>,
    streets: Res<Streets>,
    mut pictures: ResMut<Pictures>,
    mut images: ResMut<Assets<Image>>,
    mut commands: Commands,
    mut sprites: Sprites,
) {
    let hero = plan_at(player.ground());
    let mut kept = HashSet::new();
    for car in &streets.0.cars {
        pictures.prepare(car.make);
        let pose = car.pose(&ROADS);
        if !is_seen(to_screen(pose.middle - hero)) {
            continue;
        }
        kept.insert(car.id);
        let picture = pictures.take(&pose, &mut images);
        let shown = pictures.shown.entry(car.id).or_insert_with(|| Shown {
            shadow: commands.spawn(blank()).id(),
            strips: Vec::new(),
            alpha: 1.0,
        });
        let is_hidden = picture.frame.hides(&pose, player.sprite_rect());
        let target = if is_hidden { FADED } else { 1.0 };
        let step = FADE_SPEED * time.delta_secs();
        shown.alpha += (target - shown.alpha).clamp(-step, step);
        let alpha = shown.alpha * car.shown.clamp(0.0, 1.0);

        let mut put = |entity: Entity, image: &Handle<Image>, part: Rect, place: Vec3, alpha| {
            let sprite = Sprite {
                rect: Some(part),
                color: Color::WHITE.with_alpha(alpha),
                ..Sprite::from_image(image.clone())
            };
            let transform = Transform::from_translation(place);
            match sprites.get_mut(entity) {
                Ok((mut old, mut from, mut visibility)) => {
                    *old = sprite;
                    from.set_if_neq(transform);
                    visibility.set_if_neq(Visibility::Inherited);
                }
                // Спрайт появится только в конце кадра: сразу даём ему всё.
                Err(_) => {
                    commands
                        .entity(entity)
                        .insert((sprite, transform, Visibility::Inherited));
                }
            }
        };
        let under = picture.frame.shadow_rect(&pose);
        put(
            shown.shadow,
            &picture.shadow,
            Rect::from_corners(Vec2::ZERO, under.size()),
            under.center().extend(SHADOWS_Z),
            SHADOW_OPACITY * car.shown.clamp(0.0, 1.0),
        );
        let mut count = 0;
        for (strip, floor) in picture.frame.strips(&pose) {
            let Some(entity) = shown.strips.get(count) else {
                break;
            };
            let left = count as f32 * strip.width();
            let part = Rect::new(left, 0.0, left + strip.width(), strip.height());
            let place = strip.center().extend(depth(floor));
            put(*entity, &picture.sheet, part, place, alpha);
            count += 1;
        }
        // В повороте столбцов становится больше или меньше.
        for entity in &shown.strips[count..] {
            if let Ok((_, _, mut visibility)) = sprites.get_mut(*entity) {
                visibility.set_if_neq(Visibility::Hidden);
            }
        }
        let all = picture.frame.strips(&pose).count();
        while shown.strips.len() < all {
            shown.strips.push(commands.spawn(blank()).id());
        }
    }
    pictures.shown.retain(|id, shown| {
        let is_kept = kept.contains(id);
        if !is_kept {
            commands.entity(shown.shadow).despawn();
            for entity in &shown.strips {
                commands.entity(*entity).despawn();
            }
        }
        is_kept
    });
}

fn blank() -> impl Bundle {
    (TrafficSprite, Visibility::Hidden, Transform::default())
}

type Sprites<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut Sprite,
        &'static mut Transform,
        &'static mut Visibility,
    ),
    With<TrafficSprite>,
>;

type Beams<'w, 's> = Query<
    'w,
    's,
    (&'static mut Glow, &'static mut Transform),
    (With<Beam>, Without<TrafficSprite>),
>;

/// Мелкий рисунок из листа: клуб дыма или огонь.
struct Dot {
    place: Vec3,
    frame: usize,
    alpha: f32,
}

/// Спрайты для мелких рисунков из одного листа: лишние спрятаны до следующего раза.
#[derive(Default)]
struct Dots {
    sprites: Vec<Entity>,
    look: Option<(Handle<Image>, Handle<TextureAtlasLayout>)>,
}

impl Dots {
    /// Отправляет лист видеокарте, если его там ещё нет.
    fn prepare(
        &mut self,
        sheet: fn() -> PixelSheet,
        images: &mut Assets<Image>,
        layouts: &mut Assets<TextureAtlasLayout>,
    ) {
        self.look.get_or_insert_with(|| {
            let sheet = sheet();
            let side = UVec2::splat(sheet.height as u32);
            let count = (sheet.width / sheet.height) as u32;
            let layout = TextureAtlasLayout::from_grid(side, count, 1, None, None);
            (images.add(sheet.into_image()), layouts.add(layout))
        });
    }

    fn show(
        &mut self,
        dots: impl Iterator<Item = Dot>,
        commands: &mut Commands,
        sprites: &mut Sprites,
    ) {
        let Some((image, layout)) = &self.look else {
            return;
        };
        let mut count = 0;
        for dot in dots {
            let color = Color::WHITE.with_alpha(dot.alpha);
            count += 1;
            let Some(entity) = self.sprites.get(count - 1) else {
                let atlas = TextureAtlas {
                    layout: layout.clone(),
                    index: dot.frame,
                };
                let sprite = Sprite {
                    color,
                    ..Sprite::from_atlas_image(image.clone(), atlas)
                };
                let transform = Transform::from_translation(dot.place);
                let entity = commands.spawn((TrafficSprite, sprite, transform));
                self.sprites.push(entity.id());
                continue;
            };
            if let Ok((mut sprite, mut transform, mut visibility)) = sprites.get_mut(*entity) {
                sprite.color = color;
                if let Some(atlas) = &mut sprite.texture_atlas {
                    atlas.index = dot.frame;
                }
                transform.translation = dot.place;
                visibility.set_if_neq(Visibility::Inherited);
            }
        }
        for entity in self.sprites.iter().skip(count) {
            if let Ok((_, _, mut visibility)) = sprites.get_mut(*entity) {
                visibility.set_if_neq(Visibility::Hidden);
            }
        }
    }
}

#[expect(clippy::too_many_arguments, reason = "системе нужны все эти ресурсы")]
fn show_smoke(
    time: Res<Time>,
    player: Single<&Player>,
    streets: Res<Streets>,
    sky: Res<Sky>,
    mut puffs: ResMut<Puffs>,
    mut images: ResMut<Assets<Image>>,
    mut layouts: ResMut<Assets<TextureAtlasLayout>>,
    mut commands: Commands,
    mut sprites: Sprites,
) {
    let hero = plan_at(player.ground());
    let Puffs { smoke, dots } = &mut *puffs;
    let cars = streets.0.cars.iter();
    let cars = cars.map(|car| (car, car.pose(&ROADS)));
    let cars = cars.filter(|(_, pose)| is_seen(to_screen(pose.middle - hero)));
    let seconds = time.delta_secs().min(MAX_FRAME_SECONDS);
    smoke.advance(seconds, cars, sky.wind(), sky.lying());
    dots.prepare(smoke::sheet, &mut images, &mut layouts);
    let all = smoke.puffs.iter().map(puff_dot);
    dots.show(all, &mut commands, &mut sprites);
}

fn puff_dot(puff: &Puff) -> Dot {
    Dot {
        // Клуб чуть ближе своей точки на земле: бампер его не закрывает.
        place: puff.middle().extend(depth(puff.ground.y - 1.0)),
        frame: puff.frame(),
        alpha: puff.alpha(),
    }
}

/// Огни и их свет на дороге.
#[expect(clippy::too_many_arguments, reason = "системе нужны все эти ресурсы")]
fn show_lamps(
    player: Single<&Player>,
    streets: Res<Streets>,
    daytime: Res<Daytime>,
    pictures: Res<Pictures>,
    mut lamps: ResMut<Lamps>,
    mut images: ResMut<Assets<Image>>,
    mut layouts: ResMut<Assets<TextureAtlasLayout>>,
    mut commands: Commands,
    mut sprites: Sprites,
    mut glows: Beams,
) {
    let hero = plan_at(player.ground());
    let (mut dots, mut beams) = (Vec::new(), Vec::new());
    for car in &streets.0.cars {
        let pose = car.pose(&ROADS);
        if !is_seen(to_screen(pose.middle - hero)) {
            continue;
        }
        // За машиной, которая закрыла героя, прозрачны и огни.
        let seen = pictures.shown.get(&car.id).map_or(1.0, |shown| shown.alpha);
        let alpha = seen * car.shown.clamp(0.0, 1.0);
        let lit = lamps::lamps(car, &pose);
        beams.extend(lamps::glows(car, &pose, &lit, daytime.hour()));
        dots.extend(lit.into_iter().map(|lamp| Dot {
            place: lamp.place.extend(depth(lamp.floor)),
            frame: lamp.kind as usize,
            alpha,
        }));
    }
    lamps.dots.prepare(lamps::sheet, &mut images, &mut layouts);
    lamps
        .dots
        .show(dots.into_iter(), &mut commands, &mut sprites);

    for (index, (place, glow)) in beams.iter().enumerate() {
        let transform = Transform::from_translation(place.extend(0.0));
        let Some(entity) = lamps.beams.get(index) else {
            let entity = commands.spawn((Beam, *glow, transform)).id();
            lamps.beams.push(entity);
            continue;
        };
        if let Ok((mut old, mut from)) = glows.get_mut(*entity) {
            old.set_if_neq(*glow);
            from.set_if_neq(transform);
        }
    }
    // Спрятанный свет всё равно светил бы, поэтому лишний убираем совсем.
    for entity in lamps.beams.drain(beams.len()..) {
        commands.entity(entity).despawn();
    }
}

#[cfg(test)]
pub(crate) mod moment;
#[cfg(test)]
mod tests;
