//! Музыкант в мире: лютня, радость и слух. Без окна и звука.

use bevy::{state::app::StatesPlugin, time::TimeUpdateStrategy};
use std::time::Duration;

use super::*;
use crate::{
    items::ItemsPlugin,
    phrases::Phrases,
    player::PlayerPlugin,
    song::SongPlugin,
    state::StatePlugin,
    world::{ChunkRoot, drawn_map::parse},
};

impl Minstrel {
    /// Играет уже полторы секунды: нужен кадрам мира.
    pub fn playing() -> Self {
        let mut minstrel = Self::default();
        minstrel.strummer.toggle();
        for frame in 0..96 {
            let now = f64::from(frame) / 60.0;
            let steps = std::iter::empty();
            let (_, heard) = minstrel
                .strummer
                .advance(now, 1.0 / 60.0, steps, 100, false);
            minstrel.aura.advance(1.0 / 60.0);
            if let Some(strum) = heard {
                let source = [Source::Up, Source::Down][usize::from(strum.is_down)];
                minstrel.aura.add(source, strum.index);
            }
        }
        minstrel
    }

    /// Круги на земле и частицы в воздухе.
    pub fn aura(&self) -> [PixelSheet; 2] {
        [self.aura.waves(), self.aura.sparks()]
    }
}

fn game(rows: &[&str]) -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, StatePlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            20,
        )))
        .init_resource::<Time<Audio>>()
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<Assets<Image>>()
        .init_resource::<CurrentBiome>()
        .insert_resource(Sky::new(1, None))
        .insert_resource(parse(rows))
        .insert_resource(Phrases::built_in())
        .insert_resource(GameArt::default())
        .insert_resource(Skin::Minstrel)
        .add_message::<StepDue>()
        .add_plugins((PlayerPlugin, ItemsPlugin, SongPlugin, MinstrelPlugin));
    app.world_mut()
        .spawn((crate::camera::WorldCamera, Transform::default()));
    app.world_mut().spawn((
        crate::camera::UiCamera,
        Transform::default(),
        Visibility::default(),
    ));
    app.world_mut().spawn(ChunkRoot(IVec2::ZERO));
    app.update();
    enter(&mut app, GameState::Explore);
    app
}

fn enter(app: &mut App, state: GameState) {
    app.world_mut()
        .resource_mut::<NextState<GameState>>()
        .set(state);
    app.update();
}

fn hold(app: &mut App, key: KeyCode, frames: usize) {
    let keys = |app: &mut App, change: fn(&mut ButtonInput<KeyCode>, KeyCode)| {
        change(
            &mut app.world_mut().resource_mut::<ButtonInput<KeyCode>>(),
            key,
        );
    };
    keys(app, ButtonInput::press);
    for _ in 0..frames {
        app.update();
        keys(app, |keys, _| keys.clear());
    }
    keys(app, ButtonInput::release);
}

fn wait(app: &mut App, frames: usize) {
    for _ in 0..frames {
        app.update();
    }
}

fn clip(app: &mut App) -> Clip {
    let world = app.world_mut();
    let figure = world.query::<&Player>().single(world).unwrap().figure();
    world.resource::<Minstrel>().shot(&figure).clip
}

#[test]
fn key_takes_out_the_lute_and_a_step_puts_it_away() {
    let mut app = game(&["@......."]);
    assert_eq!(clip(&mut app), Clip::Idle);
    hold(&mut app, KeyCode::KeyL, 1);
    wait(&mut app, 30);
    assert_eq!(clip(&mut app), Clip::Play);
    let sent = app.world().resource::<Sounds>().events().len();
    assert!(sent > 0, "первый аккорд уже в очереди");

    hold(&mut app, KeyCode::KeyD, 15);
    assert!(matches!(clip(&mut app), Clip::Walk | Clip::Run));
    wait(&mut app, 60);
    assert_eq!(clip(&mut app), Clip::Idle);
}

#[test]
fn only_the_minstrel_plays() {
    let mut app = game(&["@......."]);
    *app.world_mut().resource_mut::<Skin>() = Skin::Wizard;
    hold(&mut app, KeyCode::KeyL, 1);
    wait(&mut app, 30);
    assert!(app.world().resource::<Minstrel>().strummer.is_away());
}

#[test]
fn he_rejoices_when_a_source_wakes_up() {
    let mut app = game(&["@......."]);
    let source = app.world_mut().spawn_empty().id();
    app.world_mut().write_message(SourceWoke::new(source));
    wait(&mut app, 2);
    assert_eq!(clip(&mut app), Clip::Celebrate);
    wait(&mut app, 90);
    assert_eq!(clip(&mut app), Clip::Idle);
}

#[test]
fn he_listens_only_near_a_sleeping_source() {
    let mut app = game(&["@......."]);
    wait(&mut app, 120);
    assert_eq!(clip(&mut app), Clip::Idle, "рядом никого");

    let mut app = game(&["@...3..."]);
    assert!(app.world().resource::<Wakes>().sleeping().count() > 0);
    assert_eq!(clip(&mut app), Clip::Idle);
    wait(&mut app, 120);
    assert_eq!(clip(&mut app), Clip::Listen);
    hold(&mut app, KeyCode::KeyL, 1);
    wait(&mut app, 10);
    assert_eq!(clip(&mut app), Clip::Play);
}

#[test]
fn opening_the_grid_puts_the_lute_away() {
    let mut app = game(&["@......."]);
    hold(&mut app, KeyCode::KeyL, 1);
    wait(&mut app, 30);
    enter(&mut app, GameState::Sequencer);
    wait(&mut app, 30);
    assert_eq!(clip(&mut app), Clip::Idle);
}
