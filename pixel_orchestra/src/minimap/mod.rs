//! Круглая карта в углу экрана: где герой уже был, где стоят источники и в какой стороне старт.

mod atlas;
mod draw;

use bevy::prelude::*;

use crate::{
    camera::{CameraFollow, Corner, Screen, UiCamera},
    controls::{Action, Bindings, Controls},
    items::{Backpack, Wakes},
    nature::Nature,
    player::Player,
    state::{GameState, in_world},
    ui::{Canvas, UI_Z, place, repaint},
    world::{WorldMap, tile_at},
};
use atlas::Atlas;
use draw::{AREA, Grain, Scene, draw};

#[derive(Component)]
struct MapPicture;

/// Ребёнок убрал карту с экрана. Помнить дорогу она продолжает.
#[derive(Resource, Default)]
struct Folded(bool);

pub struct MinimapPlugin;

impl Plugin for MinimapPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Atlas>()
            .init_resource::<Folded>()
            .init_resource::<Bindings>()
            .init_resource::<Screen>()
            .add_systems(OnExit(GameState::Loading), spawn_map)
            .add_systems(Update, fold.run_if(in_state(GameState::Explore)))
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

fn fold(controls: Controls, mut folded: ResMut<Folded>) {
    if controls.just_pressed(Action::Map) {
        folded.0 = !folded.0;
    }
}

/// Земля вокруг меняется, только когда герой перешёл на другой тайл или загрузился чанк.
fn look_around(
    player: Single<&Player>,
    map: Res<WorldMap>,
    nature: Res<Nature>,
    mut atlas: ResMut<Atlas>,
    mut last: Local<Option<IVec2>>,
) {
    let hero = tile_at(player.pixel_position());
    if *last != Some(hero) || map.is_changed() {
        *last = Some(hero);
        atlas.look_around(&map, hero, |tile| nature.has_brook(tile));
    }
}

fn show(
    state: Res<State<GameState>>,
    folded: Res<Folded>,
    mut shown: Single<&mut Visibility, With<MapPicture>>,
) {
    let is_shown = *state.get() == GameState::Explore && !folded.0;
    shown.set_if_neq(if is_shown {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    });
}

#[expect(clippy::too_many_arguments, reason = "системе нужны все эти ресурсы")]
fn redraw(
    screen: Res<Screen>,
    bag: Res<Backpack>,
    player: Single<&Player>,
    map: Res<WorldMap>,
    atlas: Res<Atlas>,
    wakes: Res<Wakes>,
    shown: Single<(&Sprite, &Visibility), With<MapPicture>>,
    mut images: ResMut<Assets<Image>>,
) {
    let (sprite, visibility) = *shown;
    if *visibility == Visibility::Hidden {
        return;
    }
    let hero = tile_at(player.pixel_position());
    let scene = Scene {
        grain: Grain::new(screen.ui()),
        atlas: &atlas,
        hero,
        facing: player.facing(),
        start: tile_at(map.start_position()),
        guide: bag.guide(&map, &wakes, hero),
    };
    if let Some(mut image) = images.get_mut(&sprite.image) {
        repaint(&mut image, draw(&scene, wakes.pins()));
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

    fn tap_fold(app: &mut App) {
        let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keyboard.press(KeyCode::KeyM);
        app.update();
        let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keyboard.release(KeyCode::KeyM);
        keyboard.clear();
    }

    #[test]
    fn map_is_shown_on_a_walk_and_folds_with_a_key() {
        let mut app = game();
        enter(&mut app, GameState::Menu);
        assert!(!is_shown(&mut app));
        assert_eq!(app.world().resource::<Atlas>().at(IVec2::ZERO), None);
        enter(&mut app, GameState::Explore);
        assert!(is_shown(&mut app));
        assert!(app.world().resource::<Atlas>().at(IVec2::ZERO).is_some());

        tap_fold(&mut app);
        assert!(!is_shown(&mut app));
        enter(&mut app, GameState::Sequencer);
        // В приборе `M` — клавиша пианино, карту она не трогает.
        tap_fold(&mut app);
        enter(&mut app, GameState::Explore);
        assert!(!is_shown(&mut app));
        tap_fold(&mut app);
        assert!(is_shown(&mut app));
        enter(&mut app, GameState::Sequencer);
        assert!(!is_shown(&mut app));
    }
}
