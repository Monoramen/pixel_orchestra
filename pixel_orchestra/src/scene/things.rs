//! Предметы прогулки в мире: круги на столбах, листья, резонатор, огни арки, дятел, цветы,
//! огонёк-проводник и окна дворца, которые загораются от нот.

use bevy::{
    math::{IRect, URect},
    prelude::*,
    sprite::Anchor,
};

use super::{
    LEAF_STEPS, panel,
    road::{self, Spot},
    story::{Place, Walk},
    view::draw_flower,
};
use crate::{
    art::{
        GameArt,
        animals::{AnimalKind, Pose, frame},
    },
    controls::{Action, Bindings, key_label},
    light::Glow,
    phrases::{keys_of, rung},
    player::Player,
    song::Song,
    state::GameState,
    synth::bank::Track,
    ui::{Canvas, font, rect, repaint, text_button},
    world::{depth, on_screen, palace_part, plan_at},
};

/// Рисунок предмета лежит в квадрате с серединой в нуле.
const SIDE: i32 = 32;
const AREA: IRect = rect(-SIDE / 2, -SIDE / 2, SIDE, SIDE);
/// Насколько ярки окна партии, пока она молчит, и на ноте.
const WINDOW_REST: f32 = 0.22;
const WINDOW_LIT: f32 = 0.9;
/// Удар клюва и вспышка ответа, в секундах.
const PECK: f64 = 0.12;
const FLASH: f64 = 0.3;
/// Цвет зажжённого окна.
const WARM: [u8; 3] = [0xff, 0xd8, 0x78];
/// Огонёк догоняет своё место за доли секунды.
const GUIDE_SPEED: f32 = 4.0;

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
enum Thing {
    Plate(usize),
    Leaf(usize),
    Clamp,
    Lamp(usize),
    Flower(usize),
    Case,
    /// Огонёк впереди героя.
    Guide,
    /// Кнопка действия над предметом.
    Sign,
}

#[derive(Component)]
struct Bird;

/// Окна дворца, которые горят от нот дорожки. У мелодии свои окна на каждую высоту.
#[derive(Component)]
struct Windows {
    track: Track,
    /// Ступени мелодии, на которые отзываются эти окна.
    rungs: std::ops::Range<usize>,
}

/// Что сейчас нарисовано: перерисовываем, только когда сменилось.
#[derive(Component, Default, PartialEq, Clone, Debug)]
struct Look {
    is_on: bool,
    is_lit: bool,
    text: &'static str,
}

/// Дорожка, ступени мелодии и прямоугольники: левый верхний угол и правый нижний.
type Group = (Track, std::ops::Range<usize>, &'static [[u32; 4]]);

/// Окна на картинке дворца: дорожка, ступени мелодии и места.
const WINDOWS: [Group; 8] = [
    (Track::Kick, 0..8, &[[224, 417, 293, 458]]),
    (Track::Hat, 0..8, &[[235, 361, 295, 405]]),
    (
        Track::Bass,
        0..8,
        &[[358, 393, 373, 440], [401, 416, 416, 463]],
    ),
    (
        Track::Lead,
        0..2,
        &[[166, 314, 178, 345], [196, 327, 208, 360]],
    ),
    (
        Track::Lead,
        2..4,
        &[
            [161, 255, 175, 298],
            [184, 266, 199, 310],
            [206, 277, 218, 320],
        ],
    ),
    (
        Track::Lead,
        4..8,
        &[
            [163, 218, 175, 244],
            [185, 229, 197, 255],
            [207, 240, 219, 266],
        ],
    ),
    (
        Track::Pad,
        0..8,
        &[
            [27, 192, 45, 258],
            [94, 197, 106, 235],
            [133, 220, 146, 253],
            [93, 245, 107, 288],
            [132, 265, 147, 304],
        ],
    ),
    (
        Track::Snare,
        0..8,
        &[
            [23, 134, 50, 171],
            [248, 262, 262, 295],
            [291, 284, 305, 323],
        ],
    ),
];

pub struct ThingsPlugin;

impl Plugin for ThingsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnExit(GameState::Loading), spawn)
            .add_systems(PostUpdate, (show_things, show_bird, light_windows));
    }
}

/// Где предмет стоит на земле и насколько поднят над ней.
fn place_of(thing: Thing) -> (Vec2, f32) {
    match thing {
        Thing::Plate(post) => {
            // Лицом к улице, ниже плафона. Стена у столба не должна закрыть круг.
            let post = on_screen(road::POSTS[post]) - Vec2::Y * 30.0;
            (post, 44.0)
        }
        Thing::Leaf(leaf) => (on_screen(road::leaf(leaf)), 0.0),
        Thing::Clamp => (on_screen(road::bench()) - Vec2::Y * 10.0, 14.0),
        Thing::Lamp(lamp) => (on_screen(road::arch_lamp(lamp)), 10.0),
        Thing::Flower(flower) => (on_screen(road::flower(flower)), 16.0),
        Thing::Case => (on_screen(road::SLAB + Vec2::new(26.0, 18.0)), 6.0),
        Thing::Guide | Thing::Sign => (Vec2::ZERO, 0.0),
    }
}

/// Дятел держится за край правой башни арки.
fn bird_place() -> Vec2 {
    on_screen(Place::Arch.stand()) + Vec2::new(168.0, 105.0)
}

fn warm_glass(at: IVec2, [red, _, blue, alpha]: [u8; 4], is_stone: bool) -> Option<[u8; 4]> {
    let [r, g, b] = WARM;
    // Ступени каменные: на них ложится свет из двери, гуще к середине узора.
    if is_stone {
        return (alpha > 0 && (at.x + at.y) % 2 == 0).then_some([r, g, b, 150]);
    }
    (alpha > 0 && blue > red).then_some([r, g, b, 255])
}

fn spawn(mut commands: Commands, mut images: ResMut<Assets<Image>>, art: Res<GameArt>) {
    let things = (0..2)
        .map(Thing::Plate)
        .chain((0..4).map(Thing::Leaf))
        .chain((0..4).map(Thing::Lamp))
        .chain((0..3).map(Thing::Flower))
        .chain([Thing::Clamp, Thing::Case, Thing::Guide, Thing::Sign]);
    for thing in things {
        let (ground, up) = place_of(thing);
        let image = images.add(draw(thing, &Look::default()).into_sheet().into_image());
        let z = match thing {
            Thing::Guide | Thing::Sign => depth(-1e6),
            _ => depth(ground.y),
        };
        commands.spawn((
            thing,
            Look::default(),
            Sprite::from_image(image),
            Transform::from_translation((ground + Vec2::Y * up).round().extend(z)),
            Visibility::Hidden,
        ));
    }
    let perch = bird_place();
    commands.spawn((
        Bird,
        Sprite {
            custom_size: Some(Vec2::splat(16.0)),
            ..Sprite::from_atlas_image(
                art.animals.clone(),
                TextureAtlas {
                    layout: art.animals_layout.clone(),
                    index: frame(AnimalKind::Woodpecker, Pose::Rest),
                },
            )
        },
        Transform::from_translation(perch.extend(depth(perch.y - 135.0))),
        Visibility::Hidden,
    ));
    for (track, rungs, parts) in WINDOWS {
        for [left, top, right, bottom] in parts {
            let is_stone = track == Track::Kick;
            let part = URect::new(*left, *top, *right, *bottom);
            let (sheet, place) = palace_part(part, |at, color| warm_glass(at, color, is_stone));
            commands.spawn((
                Windows {
                    track,
                    rungs: rungs.clone(),
                },
                Sprite::from_image(images.add(sheet.into_image())),
                Transform::from_translation(place),
                Anchor::CENTER,
                Visibility::Hidden,
            ));
        }
    }
}

/// Горит ли предмет и вспыхнул ли он сейчас.
fn look(thing: Thing, walk: &Walk, song: &Song, label: &'static str) -> Look {
    let has = |place: Place, step| song.has(place.track().index(), step);
    let rings = |place: Place, step: usize| {
        let track = place.track().index();
        walk.shine(track) > 0.5
            && has(place, step)
            && walk.step.is_some_and(|now| now / 2 == step / 2)
    };
    let (is_on, is_lit) = match thing {
        Thing::Plate(post) => {
            let step = panel::CLAMPS[post];
            (has(Place::Gate, step), rings(Place::Gate, step))
        }
        Thing::Leaf(leaf) => {
            let step = LEAF_STEPS[leaf];
            (has(Place::Ring, step), rings(Place::Ring, step))
        }
        Thing::Clamp => {
            let bass = Track::Bass.index();
            (!song.is_track_empty(bass), walk.shine(bass) > 0.5)
        }
        Thing::Lamp(lamp) => {
            let is_on = walk.answer >> lamp & 1 == 1;
            let is_now = walk.step.is_some_and(|now| now / 4 == lamp);
            (is_on, is_on && is_now && walk.since(walk.answered, FLASH))
        }
        Thing::Flower(flower) => {
            let is_open = panel::has_flower(song, flower);
            (is_open, is_open && walk.shine(Track::Pad.index()) > 0.5)
        }
        Thing::Case => (walk.is_done(Place::Palace), walk.concert.is_some()),
        Thing::Guide | Thing::Sign => (true, false),
    };
    Look {
        is_on,
        is_lit,
        text: if thing == Thing::Sign { label } else { "" },
    }
}

fn draw(thing: Thing, look: &Look) -> Canvas {
    let mut canvas = Canvas::new(AREA);
    let Look { is_on, is_lit, .. } = *look;
    let zero = IVec2::ZERO;
    if is_lit {
        canvas.halo(Vec2::ZERO, Vec2::splat(14.0), '|', 0.6);
    }
    match thing {
        Thing::Plate(_) => {
            canvas.disc(zero, 7, 'k');
            canvas.disc(zero, 6, if is_on { 'Y' } else { ']' });
            canvas.disc(zero, 4, if is_on { 'y' } else { '{' });
            canvas.disc(zero, 2, if is_lit { 'w' } else { 'b' });
        }
        Thing::Leaf(_) => {
            let rows = if is_lit { LIT_LEAF } else { LEAF };
            canvas.sprite(IVec2::new(-7, -4), rows);
            if is_on {
                canvas.frame(rect(-9, -6, 18, 13), 'y');
            }
        }
        Thing::Clamp => {
            canvas.plate(rect(-12, -7, 24, 15), 'k');
            canvas.plate(rect(-11, -6, 22, 13), 'b');
            canvas.disc(IVec2::new(3, 0), 4, 'B');
            for (y, thick) in [(-3, 2), (2, 1)] {
                let color = if is_lit {
                    'w'
                } else if is_on {
                    'y'
                } else {
                    'S'
                };
                canvas.fill(rect(-10, y, 20, thick), color);
            }
        }
        Thing::Lamp(_) => {
            canvas.fill(rect(-1, 5, 2, 7), 'k');
            canvas.plate(rect(-5, -7, 10, 13), 'k');
            let flame = if is_lit {
                'w'
            } else if is_on {
                'y'
            } else {
                'q'
            };
            canvas.plate(rect(-3, -5, 6, 9), flame);
            canvas.fill(rect(-2, -9, 4, 2), 'k');
        }
        Thing::Flower(flower) => draw_flower(&mut canvas, IVec2::new(0, 12), flower, is_on),
        Thing::Case => {
            canvas.plate(rect(-13, -5, 26, 11), 'k');
            canvas.plate(rect(-12, -4, 24, 9), if is_on { 'R' } else { 'B' });
            canvas.fill(rect(-12, 0, 24, 1), 'k');
            canvas.fill(rect(-1, -1, 3, 3), 'y');
        }
        Thing::Guide => {
            canvas.halo(Vec2::ZERO, Vec2::splat(11.0), 'y', 0.5);
            canvas.disc(zero, 2, 'y');
            canvas.disc(zero, 1, 'w');
        }
        Thing::Sign => {
            let width = (font::pixel_width(look.text) + 8).clamp(11, SIDE);
            text_button(
                &mut canvas,
                rect(-width / 2, -6, width, 11),
                look.text,
                'y',
                true,
            );
            canvas.fill(rect(-1, 5, 2, 2), 'k');
        }
    }
    canvas
}

const LEAF: &[&str] = &[
    "......kk......",
    "....kkZ%kk....",
    "..kkZ%%&&%kk..",
    ".kZ%%&BB&%%Zk.",
    "kBBBBBB&&&%%Zk",
    ".kZ%%&&BB%%Zk.",
    "..kkZ%%&%%kk..",
    "....kkkkkk....",
];
const LIT_LEAF: &[&str] = &[
    "......kk......",
    "....kkYykk....",
    "..kkYyyyyykk..",
    ".kYyywtwyyyYk.",
    "kttttttwwyyyYk",
    ".kYyywwttyyYk.",
    "..kkYyyyyykk..",
    "....kkkkkk....",
];

type Shown = (
    Entity,
    &'static Thing,
    &'static mut Look,
    &'static Sprite,
    &'static mut Transform,
    &'static mut Visibility,
    Has<Glow>,
);

#[expect(clippy::too_many_arguments, reason = "системе нужны все эти ресурсы")]
fn show_things(
    time: Res<Time>,
    state: Res<State<GameState>>,
    walk: Res<Walk>,
    song: Res<Song>,
    bindings: Option<Res<Bindings>>,
    player: Single<&Player>,
    mut things: Query<Shown>,
    mut images: ResMut<Assets<Image>>,
    mut commands: Commands,
) {
    let label = bindings.and_then(|bindings| key_label(bindings.key(Action::Act)));
    for (entity, thing, mut now, sprite, mut transform, mut visibility, has_glow) in &mut things {
        let moved = match thing {
            Thing::Guide => walk.next().map(|goal| {
                let place = road::guide(plan_at(player.ground()), goal);
                let sway = (time.elapsed_secs() * 2.0).sin() * 3.0;
                on_screen(place) + Vec2::Y * (26.0 + sway)
            }),
            Thing::Sign => walk.near.map(Spot::sign),
            _ => Some(transform.translation.truncate()),
        };
        // Огонёк ждёт, пока игрок занят заданием.
        let is_free = !walk.is_busy() && *state.get() == GameState::Explore;
        let is_steady = !matches!(thing, Thing::Guide | Thing::Sign);
        let is_shown = walk.is_on && moved.is_some() && (is_steady || is_free);
        visibility.set_if_neq(if is_shown {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        let new = look(*thing, &walk, &song, label.unwrap_or("F"));
        let shines = is_shown && new.is_on && !matches!(thing, Thing::Sign | Thing::Case);
        // Слой света видит и спрятанное, поэтому свет снимается вместе с предметом.
        if shines != has_glow {
            let mut entity = commands.entity(entity);
            if shines {
                entity.insert(Glow::SPARK);
            } else {
                entity.remove::<Glow>();
            }
        }
        let Some(moved) = moved.filter(|_| is_shown) else {
            continue;
        };
        if !is_steady {
            let old = transform.translation.truncate();
            let part = 1.0 - (-GUIDE_SPEED * time.delta_secs()).exp();
            // Издалека огонёк не летит через весь парк, а появляется сразу.
            let is_far = old.distance(moved) > 300.0 || *thing == Thing::Sign;
            let place = if is_far { moved } else { old.lerp(moved, part) };
            transform.translation = place.extend(transform.translation.z);
        }
        if *now != new {
            if let Some(mut image) = images.get_mut(&sprite.image) {
                repaint(&mut image, draw(*thing, &new).into_sheet());
            }
            *now = new;
        }
    }
}

type ShownBird = (
    &'static mut Sprite,
    &'static mut Transform,
    &'static mut Visibility,
);

fn show_bird(walk: Res<Walk>, bird: Option<Single<ShownBird, With<Bird>>>) {
    let Some((mut sprite, mut transform, mut visibility)) = bird.map(Single::into_inner) else {
        return;
    };
    visibility.set_if_neq(if walk.is_on {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    });
    let is_startled = walk.startled > 0.0;
    let is_pecking = walk.since(walk.pecked, PECK);
    let pose = if is_startled { Pose::Alert } else { Pose::Rest };
    if let Some(atlas) = &mut sprite.texture_atlas {
        let index = frame(AnimalKind::Woodpecker, pose);
        if atlas.index != index {
            atlas.index = index;
        }
    }
    let shift = Vec2::new(
        if is_pecking { 2.0 } else { 0.0 },
        if is_startled { 3.0 } else { 0.0 },
    );
    let place = (bird_place() + shift).round();
    transform.translation = place.extend(transform.translation.z);
}

fn light_windows(
    walk: Res<Walk>,
    song: Res<Song>,
    mut windows: Query<(&Windows, &mut Sprite, &mut Visibility)>,
) {
    for (window, mut sprite, mut visibility) in &mut windows {
        let light = if walk.is_on {
            brightness(window, &walk, &song)
        } else {
            0.0
        };
        visibility.set_if_neq(if light > 0.0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        sprite.color = Color::WHITE.with_alpha(light);
    }
}

fn brightness(window: &Windows, walk: &Walk, song: &Song) -> f32 {
    let track = window.track.index();
    if song.is_track_empty(track) || walk.muted[track] {
        return 0.0;
    }
    let is_ours = walk.sounding(track).is_some_and(|sounding| {
        window.track.is_drum()
            || keys_of(sounding.step.keys)
                .any(|key| window.rungs.contains(&rung(window.track, key).0))
    });
    let shine = if is_ours { walk.shine(track) } else { 0.0 };
    WINDOW_REST + (WINDOW_LIT - WINDOW_REST) * shine
}

/// Рисунки всех предметов рядом, для просмотра глазами.
#[cfg(test)]
pub(super) fn all_pictures() -> Vec<Canvas> {
    let looks = [(false, false), (true, false), (true, true)];
    let things = [
        Thing::Plate(0),
        Thing::Leaf(0),
        Thing::Clamp,
        Thing::Lamp(0),
        Thing::Flower(0),
        Thing::Flower(2),
        Thing::Case,
        Thing::Guide,
        Thing::Sign,
    ];
    let pictures = looks.into_iter().flat_map(|(is_on, is_lit)| {
        things.map(|thing| {
            let text = "F";
            draw(
                thing,
                &Look {
                    is_on,
                    is_lit,
                    text,
                },
            )
        })
    });
    pictures.collect()
}
