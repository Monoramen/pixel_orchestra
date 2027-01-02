//! Две карты: круглая в углу экрана и большая, которую открывает `M`.
//!
//! На обеих вид сверху. Усадьба нарисована заранее (`world::survey`), с крышами и кронами,
//! а лес с пляжем открывается по тайлам, пока герой идёт.

mod atlas;
mod chart;
mod draw;
mod land;
mod marks;
mod screen;
mod signs;

use bevy::{
    ecs::system::SystemParam,
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, TaskPool, futures::check_ready},
};

use crate::{
    camera::{CameraFollow, Corner, Screen, UiCamera},
    controls::Bindings,
    items::{Backpack, Pin, Wakes},
    nature::Nature,
    player::Player,
    scene::Walk,
    state::{GameState, in_world},
    ui::{Canvas, UI_Z, place, repaint},
    world::{
        Chop, Ramon, WorldMap,
        survey::{Survey, street_at},
        tile_at,
    },
};
use atlas::Atlas;
pub use draw::AREA;
use draw::{Scene, Seen, draw};
use land::{Fog, Land};
pub use screen::uses;

#[derive(Component)]
struct MapPicture;

/// Усадьба с высоты птичьего полёта. Появляется, когда дорисует фоновый поток.
#[derive(Resource)]
struct Estate(Survey);

#[derive(Resource)]
struct Drawing(Task<Survey>);

/// Всё, что известно о земле.
#[derive(SystemParam)]
struct Known<'w> {
    is_estate: Option<Res<'w, Ramon>>,
    estate: Option<Res<'w, Estate>>,
    atlas: Res<'w, Atlas>,
    fog: Res<'w, Fog>,
}

impl Known<'_> {
    /// Появился рисунок, что-то срубили или герой открыл новую землю.
    fn is_changed(&self) -> bool {
        let is_new = self
            .estate
            .as_ref()
            .is_some_and(|estate| estate.is_changed());
        is_new || self.atlas.is_changed() || self.fog.is_changed()
    }

    fn land(&self) -> Land<'_> {
        match self.is_estate {
            Some(_) => Land::Estate(self.estate.as_ref().map(|estate| &estate.0), &self.fog),
            None => Land::Tiles(&self.atlas),
        }
    }
}

/// Улица, на которой сейчас герой. Её имя — на табличке под мини-картой.
#[derive(Resource, Debug, Default, PartialEq)]
pub struct Street(pub Option<&'static str>);

/// Герой на карте и куда ему идти.
#[derive(SystemParam)]
struct Shown<'w, 's> {
    known: Known<'w>,
    player: Single<'w, 's, &'static Player>,
    bag: Res<'w, Backpack>,
    scene: Option<Res<'w, Walk>>,
}

impl Shown<'_, '_> {
    /// Места прогулки, где звук уже найден.
    fn found(&self) -> Vec<Pin> {
        self.scene
            .as_ref()
            .map_or_else(Vec::new, |scene| scene.pins())
    }

    /// Место, на которое показывает звёздочка.
    fn guide(&self, map: &WorldMap, wakes: &Wakes) -> Option<Vec2> {
        if let Some(goal) = self.scene.as_ref().and_then(|scene| scene.goal()) {
            return Some(self.known.land().place(goal));
        }
        let hero = tile_at(self.player.pixel_position());
        let tile = self.bag.guide(map, wakes, hero)?;
        Some(self.known.land().place_of_tile(tile))
    }
}

pub struct MinimapPlugin;

impl Plugin for MinimapPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(screen::ScreenPlugin)
            .init_resource::<Atlas>()
            .init_resource::<Fog>()
            .init_resource::<Street>()
            .init_resource::<Bindings>()
            .init_resource::<Screen>()
            .add_message::<Chop>()
            .add_systems(
                OnExit(GameState::Loading),
                (spawn_map, start_drawing.run_if(resource_exists::<Ramon>)),
            )
            .add_systems(
                Update,
                (
                    finish_drawing.run_if(resource_exists::<Drawing>),
                    forget_felled.run_if(resource_exists::<Ramon>),
                ),
            )
            .add_systems(
                PostUpdate,
                (look_around.run_if(in_world), show, redraw)
                    .chain()
                    .after(CameraFollow),
            );
    }
}

fn spawn_map(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    camera: Single<Entity, With<UiCamera>>,
) {
    let empty = Canvas::new(AREA);
    let map = Sprite {
        custom_size: Some(AREA.size().as_vec2()),
        ..Sprite::from_image(images.add(empty.into_sheet().into_image()))
    };
    commands.entity(*camera).with_children(|screen| {
        screen.spawn(Corner::TopRight).with_child((
            MapPicture,
            map,
            place(AREA, UI_Z),
            Visibility::Hidden,
        ));
    });
}

/// Рисунок усадьбы считается несколько секунд: пока ребёнок в меню, он успеет.
fn start_drawing(mut commands: Commands) {
    let pool = AsyncComputeTaskPool::get_or_init(TaskPool::default);
    commands.insert_resource(Drawing(pool.spawn(async { Survey::new() })));
}

fn finish_drawing(mut commands: Commands, mut drawing: ResMut<Drawing>, map: Res<WorldMap>) {
    if let Some(mut survey) = check_ready(&mut drawing.0) {
        // Что-то могли срубить, пока рисунок готовился.
        for tile in map.felled() {
            survey.fell(tile);
        }
        commands.insert_resource(Estate(survey));
        commands.remove_resource::<Drawing>();
    }
}

/// Срубленного дерева нет и на карте.
fn forget_felled(
    mut chops: MessageReader<Chop>,
    estate: Option<ResMut<Estate>>,
    mut images: ResMut<screen::EstateImages>,
) {
    let Some(mut estate) = estate else {
        chops.clear();
        return;
    };
    for chop in chops.read() {
        if let Chop::Clear(tile) | Chop::Fell { tile, .. } = chop {
            estate.0.fell(*tile);
            images.forget();
        }
    }
}

/// Земля вокруг меняется, только когда герой перешёл на другой тайл или загрузился чанк.
#[expect(clippy::too_many_arguments, reason = "системе нужны все эти ресурсы")]
fn look_around(
    player: Single<&Player>,
    map: Res<WorldMap>,
    nature: Res<Nature>,
    is_estate: Option<Res<Ramon>>,
    mut atlas: ResMut<Atlas>,
    mut fog: ResMut<Fog>,
    mut street: ResMut<Street>,
    mut last: Local<Option<IVec2>>,
) {
    let hero = tile_at(player.pixel_position());
    if *last == Some(hero) && !map.is_changed() {
        return;
    }
    *last = Some(hero);
    if is_estate.is_some() {
        let place = Land::Estate(None, &fog).place(player.pixel_position());
        fog.look_around(place);
        let here = street_at(player.ground(), street.0);
        street.set_if_neq(Street(here));
    } else {
        atlas.look_around(&map, hero, |tile| nature.has_brook(tile));
    }
}

fn show(state: Res<State<GameState>>, mut shown: Single<&mut Visibility, With<MapPicture>>) {
    shown.set_if_neq(if *state.get() == GameState::Explore {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    });
}

#[expect(clippy::too_many_arguments, reason = "системе нужны все эти ресурсы")]
fn redraw(
    screen: Res<Screen>,
    shown: Shown,
    map: Res<WorldMap>,
    wakes: Res<Wakes>,
    picture: Single<(&Sprite, &Visibility), With<MapPicture>>,
    mut images: ResMut<Assets<Image>>,
    mut frame: Local<Option<Canvas>>,
    mut drawn: Local<Option<Seen>>,
) {
    let (sprite, visibility) = *picture;
    if *visibility == Visibility::Hidden {
        // Пока карты не видно, земля на ней могла измениться.
        *drawn = None;
        return;
    }
    let land = shown.known.land();
    let scene = Scene {
        point: screen.ui() as i32,
        land,
        hero: land.place(shown.player.pixel_position()),
        facing: land.way(shown.player.facing()),
        start: land.place(map.start_position()),
        guide: shown.guide(&map, &wakes),
    };
    let pins: Vec<_> = wakes.pins().chain(shown.found()).collect();
    let seen = Some(scene.seen(&pins));
    if *drawn == seen && !shown.known.is_changed() {
        return;
    }
    if frame
        .as_ref()
        .is_none_or(|frame| frame.unit() != scene.point)
    {
        *frame = Some(draw::frame(scene.point));
    }
    if let (Some(mut image), Some(frame)) = (images.get_mut(&sprite.image), frame.as_ref()) {
        repaint(&mut image, draw(&scene, frame, &pins));
        *drawn = seen;
    }
}

#[cfg(test)]
mod tests {
    use bevy::state::app::StatesPlugin;

    use super::*;
    use crate::{
        art::GameArt, items::ItemsPlugin, player::PlayerPlugin, state::StatePlugin,
        world::drawn_map::parse,
    };

    fn game() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, StatePlugin))
            .init_resource::<Time<bevy_seedling::prelude::Audio>>()
            .init_resource::<ButtonInput<KeyCode>>()
            .insert_resource(parse(&["@......."]))
            .insert_resource(crate::phrases::Phrases::built_in())
            .init_resource::<Assets<Image>>()
            .insert_resource(GameArt::default())
            .add_plugins((PlayerPlugin, ItemsPlugin, MinimapPlugin));
        app.world_mut()
            .spawn((UiCamera, Transform::default(), Visibility::default()));
        app.update();
        app
    }

    fn enter(app: &mut App, state: GameState) {
        app.world_mut()
            .resource_mut::<NextState<GameState>>()
            .set(state);
        app.update();
    }

    fn is_shown(app: &mut App) -> bool {
        let world = app.world_mut();
        let mut query = world.query_filtered::<&Visibility, With<MapPicture>>();
        *query.single(world).unwrap() == Visibility::Inherited
    }

    /// Нажимает клавишу и ждёт, пока сменится экран.
    fn tap(app: &mut App, key: KeyCode) -> GameState {
        let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keyboard.press(key);
        app.update();
        let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keyboard.release(key);
        keyboard.clear();
        app.update();
        *app.world().resource::<State<GameState>>().get()
    }

    #[test]
    fn small_map_is_shown_on_a_walk_and_the_big_one_opens_with_a_key() {
        let mut app = game();
        enter(&mut app, GameState::Menu);
        assert!(!is_shown(&mut app));
        assert_eq!(app.world().resource::<Atlas>().at(IVec2::ZERO), None);
        enter(&mut app, GameState::Explore);
        assert!(is_shown(&mut app));
        assert!(app.world().resource::<Atlas>().at(IVec2::ZERO).is_some());

        // Открывает и закрывает одна и та же кнопка, а `Esc` только закрывает.
        assert_eq!(tap(&mut app, KeyCode::KeyM), GameState::Map);
        assert!(!is_shown(&mut app));
        assert_eq!(tap(&mut app, KeyCode::KeyM), GameState::Explore);
        assert!(is_shown(&mut app));
        assert_eq!(tap(&mut app, KeyCode::KeyM), GameState::Map);
        assert_eq!(tap(&mut app, KeyCode::Escape), GameState::Explore);

        // В приборе `M` — клавиша пианино, карту она не открывает.
        enter(&mut app, GameState::Groovebox);
        assert_eq!(tap(&mut app, KeyCode::KeyM), GameState::Groovebox);
        assert!(!is_shown(&mut app));
    }

    #[test]
    fn hero_stands_while_the_map_is_open() {
        let mut app = game();
        enter(&mut app, GameState::Explore);
        tap(&mut app, KeyCode::KeyM);
        let place = |app: &mut App| {
            let world = app.world_mut();
            let mut query = world.query::<&Player>();
            query.single(world).unwrap().pixel_position()
        };
        let before = place(&mut app);
        let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keyboard.press(KeyCode::KeyD);
        for _ in 0..5 {
            std::thread::sleep(std::time::Duration::from_millis(5));
            app.update();
        }
        assert_eq!(place(&mut app), before);
    }
}
