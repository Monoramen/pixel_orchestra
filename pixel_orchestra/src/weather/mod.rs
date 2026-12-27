//! Погода: солнце, облака, ветер, дождь и снег сменяют друг друга сами.
//!
//! [`Sky`] считает, сколько чего в воздухе, без ECS и рендера. Мир смотрят сверху, неба не видно,
//! поэтому солнце и облака — это свет и тени на земле, а у каждой капли есть точка, куда она упадёт.
//! Проходимость карты погода не меняет.

mod clouds;
pub(crate) mod falling;
mod season;
mod sky;
pub(crate) mod snow;

use bevy::{
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, TaskPool, futures::check_ready},
};
pub use clouds::{Daylight, Shade};
pub use season::{Season, Year};
pub use sky::{Sky, Weather};
pub use snow::{drift, hides_from, lies};

use crate::{
    art::{GameArt, draw_layer, foliage::Foliage, grand, layer, shrubs, style::Style},
    camera::{CameraFollow, WorldCamera},
    light::LIGHT_Z,
    nature::{self, Nature, Place},
    player::{MovePlayer, Player},
    state::{GameState, in_world},
    synth::{Sounds, Storm},
    world::{CurrentBiome, Lands, Ramon, WorldMap},
};
use falling::Falling;
use snow::Dress;

/// Снег лежит поверх мелочей на земле, но под следами и ручьями.
const SNOW_Z: f32 = 0.55;
/// Дождь выше всего мира, но под темнотой: фонарь освещает и капли.
const FALLING_Z: f32 = LIGHT_Z - 1.0;
const MAX_FRAME_SECONDS: f32 = 0.05;
/// Снег на земле перерисовывается, когда его стало заметно больше или меньше.
const SNOW_STEPS: f32 = 64.0;
/// Пока открыта сетка или прибор, погода не мешает слушать.
const BEHIND_THE_GRID: f32 = 0.45;

/// Погода посчитана. Всё, что от неё зависит, идёт после.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct MoveSky;

#[derive(Resource, Default)]
struct InAir(Falling);

#[derive(Component)]
struct SnowLayer;

#[derive(Component)]
struct FallingLayer;

pub struct WeatherPlugin {
    pub seed: u32,
    /// Погода, которая не меняется, для проверки.
    pub fixed: Option<Weather>,
    /// С какого времени года начать. Сменяются они только в усадьбе.
    pub season: Option<Season>,
}

impl Plugin for WeatherPlugin {
    fn build(&self, app: &mut App) {
        let mut sky = Sky::new(self.seed, self.fixed);
        if app.world().contains_resource::<Ramon>() {
            let usual = match self.fixed {
                Some(Weather::Snow) => Season::Winter,
                _ => Season::Summer,
            };
            sky = sky.with_year(Year::new(self.season.unwrap_or(usual)));
        }
        app.insert_resource(sky)
            .init_resource::<InAir>()
            .init_resource::<Sounds>()
            .add_systems(OnExit(GameState::Loading), spawn_layers)
            .add_systems(
                Update,
                (
                    (move_sky.in_set(MoveSky), touch_world)
                        .chain()
                        .before(MovePlayer)
                        .run_if(in_world),
                    fall.after(MovePlayer).run_if(in_world),
                    dress_plants
                        .after(MoveSky)
                        .run_if(in_world.or_eager(resource_exists_and_changed::<GameArt>)),
                    dress_estate
                        .after(MoveSky)
                        .run_if(resource_exists::<Ramon>.and_then(resource_exists::<GameArt>)),
                    sound.after(MoveSky),
                ),
            )
            .add_systems(
                PostUpdate,
                (paint_snow_layer, paint_falling)
                    .after(CameraFollow)
                    .run_if(in_world.or_eager(resource_exists_and_changed::<GameArt>)),
            );
    }
}

fn spawn_layers(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    camera: Single<Entity, With<WorldCamera>>,
) {
    clouds::prepare();
    snow::prepare();
    let (snow, falling) = (layer(&mut images), layer(&mut images));
    commands.entity(*camera).with_children(|screen| {
        screen.spawn((
            SnowLayer,
            snow,
            Transform::from_xyz(0.0, 0.0, SNOW_Z),
            Visibility::Hidden,
        ));
        screen.spawn((
            FallingLayer,
            falling,
            Transform::from_xyz(0.0, 0.0, FALLING_Z),
            Visibility::Hidden,
        ));
    });
}

fn move_sky(time: Res<Time>, biome: Res<CurrentBiome>, mut sky: ResMut<Sky>) {
    sky.advance(time.delta_secs().min(MAX_FRAME_SECONDS), biome.0);
}

/// Ветер треплет плащ и листья, а снег запоминает следы.
fn touch_world(sky: Res<Sky>, mut nature: ResMut<Nature>, mut player: Single<&mut Player>) {
    nature.set_weather(sky.wind(), sky.lying());
    nature.set_foliage(sky.foliage());
    nature.set_wet(sky.wet());
    player.set_wind(sky.wind());
}

/// Капли падают: на воде остаются круги, на земле — брызги.
#[expect(clippy::too_many_arguments, reason = "системе нужны все эти ресурсы")]
fn fall(
    time: Res<Time>,
    sky: Res<Sky>,
    biome: Res<CurrentBiome>,
    map: Res<WorldMap>,
    lands: Res<Lands>,
    player: Single<&Player>,
    mut nature: ResMut<Nature>,
    mut in_air: ResMut<InAir>,
) {
    let place = Place {
        map: &map,
        lands: &lands,
    };
    let seconds = time.delta_secs().min(MAX_FRAME_SECONDS);
    let center = player.pixel_position();
    let falling = &mut in_air.0;
    falling.set_foliage(sky.foliage());
    for drop in falling.advance(seconds, sky.air(), sky.wind(), biome.0, center) {
        if !nature.rain_on(drop, place) {
            falling.splash(drop);
        }
    }
}

/// У всех растений одна картинка: снег и наклон рисуются в ней, и меняются все сразу.
fn dress_plants(
    sky: Res<Sky>,
    art: Res<GameArt>,
    mut images: ResMut<Assets<Image>>,
    mut base: Local<Option<Vec<u8>>>,
    mut drawn: Local<Dress>,
    mut style: Local<Style>,
) {
    // В картинку только что положили другой лист, ещё без снега и ветра.
    if *style != art.style {
        *style = art.style;
        *base = None;
        *drawn = Dress::default();
    }
    let dress = Dress::new(sky.lying(), sky.wind().length(), sky.time());
    if *drawn == dress {
        return;
    }
    if let Some(mut image) = images.get_mut(&art.plants)
        && let Some(rgba) = &mut image.data
    {
        let base = base.get_or_insert_with(|| rgba.clone());
        *rgba = dress.draw(base, art.style.detail());
        *drawn = dress;
    }
}

/// Листы больших деревьев и кустов с листвой одного дня, ещё без снега и ветра.
struct Greenery {
    foliage: Foliage,
    grand: Vec<u8>,
    shrubs: Vec<u8>,
}

impl Greenery {
    fn new(foliage: Foliage) -> Self {
        Self {
            foliage,
            grand: grand::sheet_in(foliage).rgba,
            shrubs: shrubs::sheet_in(foliage).rgba,
        }
    }
}

/// Большие деревья и кусты изометрии лежат в своих картинках, от рисунка мира они не зависят.
/// Новую листву рисует фоновый поток: в кадр она не поместилась бы. До тех пор видна прежняя.
fn dress_estate(
    sky: Res<Sky>,
    art: Res<GameArt>,
    mut images: ResMut<Assets<Image>>,
    mut greenery: Local<Option<Greenery>>,
    mut next: Local<Option<Task<Greenery>>>,
    mut drawn: Local<Option<Dress>>,
) {
    let foliage = sky.foliage();
    if let Some(ready) = next.as_mut().and_then(check_ready) {
        *greenery = Some(ready);
        *next = None;
    }
    let is_old = greenery.as_ref().is_none_or(|now| now.foliage != foliage);
    if is_old && next.is_none() {
        let pool = AsyncComputeTaskPool::get_or_init(TaskPool::default);
        *next = Some(pool.spawn(async move { Greenery::new(foliage) }));
    }
    let Some(greenery) = &*greenery else {
        return;
    };
    let dress = Dress::new(sky.lying(), sky.wind().length(), sky.time());
    let dress = dress.with_foliage(greenery.foliage);
    if *drawn == Some(dress) {
        return;
    }
    for (handle, rgba) in [
        (&art.grand, dress.draw_grand(&greenery.grand)),
        (&art.shrubs, dress.draw_shrubs(&greenery.shrubs)),
    ] {
        if let Some(mut image) = images.get_mut(handle) {
            image.data = Some(rgba);
            *drawn = Some(dress);
        }
    }
}

/// Ветер и дождь звучат в движке синтезатора. В меню и на паузе тихо.
fn sound(sky: Res<Sky>, state: Res<State<GameState>>, mut sounds: ResMut<Sounds>) {
    let volume = match state.get() {
        GameState::Loading
        | GameState::Menu
        | GameState::Places
        | GameState::Paused
        | GameState::Settings => 0.0,
        GameState::Explore => 1.0,
        GameState::Sequencer | GameState::Groovebox | GameState::Map => BEHIND_THE_GRID,
    };
    // Обычный ветерок не слышен, а порыв слышен и виден одновременно.
    let wind = ((sky.wind().length() - 0.1) / 0.9).max(0.0);
    sounds.blow(Storm::Wind, wind * volume);
    sounds.blow(Storm::Rain, sky.air().rain * volume);
}

type Layer<'w, 's, T> =
    Single<'w, 's, (&'static Sprite, &'static mut Visibility), (With<T>, Without<WorldCamera>)>;

fn show(visibility: &mut Mut<Visibility>, is_shown: bool) {
    visibility.set_if_neq(if is_shown {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    });
}

#[expect(clippy::too_many_arguments, reason = "системе нужны все эти ресурсы")]
fn paint_snow_layer(
    sky: Res<Sky>,
    map: Res<WorldMap>,
    lands: Res<Lands>,
    camera: Single<&Transform, With<WorldCamera>>,
    layer: Layer<SnowLayer>,
    art: Res<GameArt>,
    mut images: ResMut<Assets<Image>>,
    mut scratch: Local<Vec<u8>>,
    mut drawn: Local<Option<(IVec2, i32, Style)>>,
) {
    let (sprite, mut visibility) = layer.into_inner();
    let step = (sky.lying() * SNOW_STEPS).round() as i32;
    show(&mut visibility, step > 0);
    if step == 0 {
        *drawn = None;
        return;
    }
    let center = camera.translation.truncate().as_ivec2();
    if *drawn == Some((center, step, art.style)) && !lands.is_changed() {
        return;
    }
    if let Some(mut image) = images.get_mut(&sprite.image) {
        let lying = step as f32 / SNOW_STEPS;
        draw_layer(art.style, &mut image, &mut scratch, |rgba| {
            snow::paint(&map, &lands, lying, center, rgba);
        });
        *drawn = Some((center, step, art.style));
    }
}

fn paint_falling(
    in_air: Res<InAir>,
    nature: Res<Nature>,
    camera: Single<&Transform, With<WorldCamera>>,
    layer: Layer<FallingLayer>,
    mut images: ResMut<Assets<Image>>,
) {
    let (sprite, mut visibility) = layer.into_inner();
    let any = !in_air.0.is_empty() || nature.has_high();
    show(&mut visibility, any);
    if !any {
        return;
    }
    if let Some(mut image) = images.get_mut(&sprite.image)
        && let Some(rgba) = &mut image.data
    {
        let center = camera.translation.truncate().as_ivec2();
        in_air.0.paint(center, rgba);
        nature::paint_high(&nature, center, rgba);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{art::plants, world::drawn_map::parse};

    /// Настоящие системы без окна: снег ложится на экран и на деревья, дождь идёт, в меню тихо.
    #[test]
    fn weather_reaches_the_screen_the_plants_and_the_synth() {
        for (weather, on_ground, in_air) in [
            (Weather::Sun, false, false),
            (Weather::Rain, false, true),
            (Weather::Snow, true, true),
        ] {
            let map = parse(&["@....", ".T..."]);
            let step = std::time::Duration::from_millis(50);
            let mut app = App::new();
            app.add_plugins((
                MinimalPlugins,
                AssetPlugin::default(),
                bevy::state::app::StatesPlugin,
            ))
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(step))
            .init_asset::<Image>()
            .insert_state(GameState::Loading)
            .init_resource::<CurrentBiome>()
            .init_resource::<Nature>()
            .insert_resource(Lands::of(&map))
            .add_plugins(WeatherPlugin {
                seed: 1,
                fixed: Some(weather),
                season: None,
            });
            let world = app.world_mut();
            world.spawn((WorldCamera, Transform::default()));
            world.spawn(Player::new(map.start_position()));
            world.insert_resource(map);
            let base = plants::sheet();
            let mut images = world.resource_mut::<Assets<Image>>();
            let handle = images.add(base.clone().into_image());
            world.insert_resource(GameArt {
                plants: handle.clone(),
                ..default()
            });
            app.update();
            let mut next = app.world_mut().resource_mut::<NextState<GameState>>();
            next.set(GameState::Explore);
            for _ in 0..300 {
                app.update();
            }

            let world = app.world_mut();
            let mut ground = world.query_filtered::<&Visibility, With<SnowLayer>>();
            let shown = *ground.single(world).unwrap() != Visibility::Hidden;
            assert_eq!(shown, on_ground, "{weather:?}");
            let mut air = world.query_filtered::<&Visibility, With<FallingLayer>>();
            let shown = *air.single(world).unwrap() != Visibility::Hidden;
            assert_eq!(shown, in_air, "{weather:?}");
            let sheet = world.resource::<Assets<Image>>().get(&handle).unwrap();
            let is_white = sheet.data.as_ref() != Some(&base.rgba);
            assert!(is_white || !on_ground, "{weather:?}");
            let events = world.resource::<Sounds>().events();
            let sings = |event: &(crate::synth::When, synth_engine::Event)| {
                matches!(event.1, synth_engine::Event::NoteOn { track: 10, .. })
            };
            assert_eq!(events.iter().any(sings), weather == Weather::Rain);
        }
    }
}
