//! Путь находки целиком: подойти, услышать, разбудить, получить карточку. Без окна и звука.

use bevy::{state::app::StatesPlugin, time::TimeUpdateStrategy};
use std::time::Duration;

use super::*;
use crate::{
    phrases::{PHRASES_PER_TRACK, Phrase},
    player::PlayerPlugin,
    sequencer::{StepAt, StepDue},
    song::{Beat, SongPlugin},
    state::StatePlugin,
    synth::{Source, bank::Track},
    world::drawn_map::parse,
};

fn game(rows: &[&str]) -> App {
    game_on(parse(rows))
}

fn game_on(map: WorldMap) -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, StatePlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            20,
        )))
        .init_resource::<Time<bevy_seedling::prelude::Audio>>()
        .init_resource::<ButtonInput<KeyCode>>()
        .insert_resource(map)
        .insert_resource(Phrases::built_in())
        .init_resource::<Assets<Image>>()
        .insert_resource(GameArt::default())
        .add_plugins((PlayerPlugin, ItemsPlugin));
    app.world_mut()
        .spawn((crate::camera::WorldCamera, Transform::default()));
    app.world_mut().spawn((
        crate::camera::UiCamera,
        Transform::default(),
        Visibility::default(),
    ));
    app.world_mut().spawn(ChunkRoot(IVec2::ZERO));
    app.update();
    set_state(&mut app, GameState::Explore);
    app
}

fn set_state(app: &mut App, state: GameState) {
    app.world_mut()
        .resource_mut::<NextState<GameState>>()
        .set(state);
    app.update();
}

fn hold(app: &mut App, key: KeyCode, frames: usize) {
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(key);
    for _ in 0..frames {
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .clear();
    }
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .release(key);
}

fn items(app: &mut App) -> Vec<(usize, bool)> {
    let world = app.world_mut();
    let mut query = world.query::<&Item>();
    query
        .iter(world)
        .map(|item| (item.spot.source, item.since_hop.is_finite()))
        .collect()
}

fn flights(app: &App) -> &[Flight] {
    &app.world().resource::<Flights>().0
}

/// Карта в один ряд, где источник далеко от старта: у старта бас-барабан просыпается с первого удара.
fn far_from_start(source: char) -> App {
    game(&[&format!("@......{source}........")])
}

/// Герой идёт вдоль ряда к источнику, куда бы тот ни отскочил, пока не коснётся его.
/// Возвращает тайлы, на которых источник побывал.
fn walk_to(app: &mut App, home: IVec2) -> Vec<IVec2> {
    let mut places = vec![home];
    // Одного кадра мало: пойманный на лету ответит только в следующем.
    let mut touching = 0;
    for _ in 0..1500 {
        let tile = app.world().resource::<Wakes>().0[&home].tile;
        if places.last() != Some(&tile) {
            places.push(tile);
        }
        let touched = app.world().resource::<Touched>().0;
        let item = touched.and_then(|entity| app.world().get::<Item>(entity));
        if item.is_some_and(|item| item.spot.tile == home && !item.is_leaping()) {
            touching += 1;
            if touching > 1 {
                return places;
            }
            app.update();
            continue;
        }
        touching = 0;
        let world = app.world_mut();
        let hero = world.query::<&Player>().single(world).unwrap();
        let away = (tile.x as f32 + 0.5) * TILE_SIZE - hero.pixel_position().x;
        let key = if away > 0.0 {
            KeyCode::KeyD
        } else {
            KeyCode::KeyA
        };
        hold(app, key, 1);
    }
    panic!("не дошёл: {places:?}");
}

fn is_awake(app: &App, tile: IVec2) -> bool {
    app.world().resource::<Wakes>().0[&tile].is_awake()
}

/// Начатые и отпущенные ноты, которые ещё никто не забрал.
fn notes(app: &App) -> (usize, usize) {
    use synth_engine::Event;
    let events = app.world().resource::<Sounds>().events();
    let count = |suits: fn(&Event) -> bool| events.iter().filter(|event| suits(&event.1)).count();
    (
        count(|event| matches!(event, Event::NoteOn { .. })),
        count(|event| matches!(event, Event::NoteOff { .. })),
    )
}

/// Кадр теста длится 20 мс.
fn wait(app: &mut App, seconds: f32) {
    for _ in 0..(seconds / 0.02) as usize {
        app.update();
    }
}

fn song(app: &App) -> &Song {
    app.world().resource()
}

fn plays(app: &App, track: Track, phrase: usize) -> bool {
    let phrase: Phrase = app.world().resource::<Phrases>().of(track)[phrase];
    let steps = phrase.steps.iter().enumerate();
    steps
        .into_iter()
        .all(|(index, step)| song(app).step(track.index(), index) == step)
}

fn is_playing(app: &App) -> bool {
    app.world().resource::<Sequencer>().is_playing()
}

fn hint_is_visible(app: &mut App) -> bool {
    let world = app.world_mut();
    let mut query = world.query_filtered::<&Visibility, With<hint::HintPicture>>();
    query.single(world).unwrap() != Visibility::Hidden
}

#[test]
fn source_gives_a_card_that_starts_the_music_and_stays_in_the_world() {
    let mut app = game(&["@..1."]);
    hold(&mut app, KeyCode::KeyF, 1);
    assert_eq!(items(&mut app), [(0, false)], "издалека взять нельзя");

    hold(&mut app, KeyCode::KeyD, 30);
    assert_eq!(items(&mut app), [(0, false)], "спящий стоит неподвижно");
    assert!(notes(&app).0 > 0, "но отзывается");
    assert!(app.world().resource::<Backpack>().is_empty());
    assert!(!song(&app).is_open(0) && !is_playing(&app));
    assert!(hint_is_visible(&mut app));

    hold(&mut app, KeyCode::KeyF, 1);
    assert!(app.world().resource::<Backpack>().has_any(0));
    assert!(plays(&app, Track::Kick, 0) && is_playing(&app));
    assert_eq!(items(&mut app).len(), 1);
    assert!(!hint_is_visible(&mut app));

    // Второе нажатие второй карточки не даёт.
    let before = app.world().resource::<Backpack>().clone();
    hold(&mut app, KeyCode::KeyF, 1);
    assert_eq!(*app.world().resource::<Backpack>(), before);
}

#[test]
fn stopped_music_is_not_started_by_the_next_card() {
    let mut app = game(&["@1.3...."]);
    hold(&mut app, KeyCode::KeyD, 6);
    hold(&mut app, KeyCode::KeyF, 1);
    assert!(is_playing(&app));
    app.world_mut().resource_mut::<Sequencer>().toggle_play(0.0);
    walk_to(&mut app, IVec2::new(3, 0));
    assert!(song(&app).is_open(Track::Snare.index()));
    assert!(!is_playing(&app));
}

#[test]
fn card_for_a_busy_track_stays_in_the_backpack() {
    let mut app = game(&["@2"]);
    let kick = SOURCES[0].sound();
    let walk = app.world().resource::<Phrases>().of(Track::Kick)[3];
    app.world_mut()
        .resource_mut::<Song>()
        .take_card(kick, &walk);
    hold(&mut app, KeyCode::KeyD, 10);
    hold(&mut app, KeyCode::KeyF, 1);
    assert!(app.world().resource::<Backpack>().has_any(1));
    assert!(plays(&app, Track::Kick, 3));
    assert_eq!(song(&app).source(0), Some(kick));
    assert_eq!(flights(&app).len(), 1);
    assert!(!flights(&app)[0].laid);
    wait(&mut app, 5.0);
    assert!(flights(&app).is_empty());
    assert!(plays(&app, Track::Kick, 3));
    assert_eq!(song(&app).source(0), Some(kick));
}

#[test]
fn card_waits_while_the_grid_is_open() {
    let mut app = game(&["@1"]);
    hold(&mut app, KeyCode::KeyD, 10);
    hold(&mut app, KeyCode::KeyF, 1);
    assert!(flights(&app)[0].laid);
    set_state(&mut app, GameState::Sequencer);
    wait(&mut app, 5.0);
    assert!(flights(&app)[0].is_hanging());
    set_state(&mut app, GameState::Explore);
    wait(&mut app, 5.0);
    assert!(flights(&app).is_empty());
}

#[test]
fn source_without_new_cards_just_sings() {
    let mut app = game(&["@2"]);
    for phrase in 0..PHRASES_PER_TRACK {
        app.world_mut().resource_mut::<Backpack>().add(1, phrase);
    }
    hold(&mut app, KeyCode::KeyD, 10);
    assert!(hint_is_visible(&mut app), "разбудить можно и без карточки");
    hold(&mut app, KeyCode::KeyF, 1);
    assert_eq!(items(&mut app), [(1, true)]);
    assert!(is_awake(&app, IVec2::X) && !hint_is_visible(&mut app));
    assert!(song(&app).is_empty());
}

#[test]
fn lantern_gives_a_card_too() {
    let mut map = parse(&["@.."]);
    let mut chunk = map.chunk(IVec2::ZERO).unwrap().clone();
    let source = Source::find("lantern").unwrap();
    chunk.lantern = Some(ItemSpot {
        tile: IVec2::X,
        source,
        phrase: 2,
    });
    map.insert(IVec2::ZERO, chunk);
    let mut app = game_on(map);
    hold(&mut app, KeyCode::KeyD, 10);
    hold(&mut app, KeyCode::KeyF, 1);
    assert!(plays(&app, Track::Pad, 2));
}

#[test]
fn nothing_is_picked_while_the_grid_is_open() {
    let mut app = game(&["@1"]);
    hold(&mut app, KeyCode::KeyD, 10);
    set_state(&mut app, GameState::Sequencer);
    hold(&mut app, KeyCode::KeyF, 1);
    assert!(app.world().resource::<Backpack>().is_empty());
}

#[test]
fn awake_source_stays_awake_when_its_chunk_returns() {
    let mut app = game(&["@1"]);
    hold(&mut app, KeyCode::KeyD, 10);
    hold(&mut app, KeyCode::KeyF, 1);
    let before = app.world().resource::<Backpack>().clone();

    let world = app.world_mut();
    let mut roots = world.query_filtered::<Entity, With<ChunkRoot>>();
    let root = roots.single(world).unwrap();
    world.despawn(root);
    app.update();
    assert!(
        items(&mut app).is_empty(),
        "источники уходят вместе с чанком"
    );

    app.world_mut().spawn(ChunkRoot(IVec2::ZERO));
    app.update();
    app.update();
    hold(&mut app, KeyCode::KeyF, 1);
    assert_eq!(items(&mut app), [(0, true)]);
    assert_eq!(*app.world().resource::<Backpack>(), before);
}

#[test]
fn found_treasure_sings_gives_a_card_and_returns_with_its_chunk() {
    let mut map = parse(&["@.."]);
    let mut chunk = map.chunk(IVec2::ZERO).unwrap().clone();
    let spot = ItemSpot {
        tile: IVec2::X,
        source: 0,
        phrase: 1,
    };
    chunk.hidden.push(spot);
    map.insert(IVec2::ZERO, chunk);
    let mut app = game_on(map);
    assert!(items(&mut app).is_empty(), "клад не видно");

    app.world_mut().write_message(SourceFound(spot));
    app.update();
    assert_eq!(items(&mut app), [(0, true)]);
    app.update();
    assert_eq!(items(&mut app).len(), 1, "источник появляется один раз");
    hold(&mut app, KeyCode::KeyD, 10);
    hold(&mut app, KeyCode::KeyF, 1);
    assert!(plays(&app, Track::Kick, 1));

    app.world_mut().resource_mut::<Nature>().open(spot.tile);
    let world = app.world_mut();
    let mut roots = world.query_filtered::<Entity, With<ChunkRoot>>();
    let root = roots.single(world).unwrap();
    world.despawn(root);
    world.spawn(ChunkRoot(IVec2::ZERO));
    app.update();
    assert_eq!(items(&mut app).len(), 1);
}

#[test]
fn far_kick_needs_four_knocks_and_remembers_them() {
    let mut app = far_from_start('1');
    let tile = IVec2::new(7, 0);
    walk_to(&mut app, tile);
    hold(&mut app, KeyCode::KeyF, 1);
    hold(&mut app, KeyCode::KeyF, 1);
    let world = app.world_mut();
    let mut roots = world.query_filtered::<Entity, With<ChunkRoot>>();
    let root = roots.single(world).unwrap();
    world.despawn(root);
    world.spawn(ChunkRoot(IVec2::ZERO));
    app.update();
    app.update();
    hold(&mut app, KeyCode::KeyF, 1);
    assert!(!is_awake(&app, tile));
    hold(&mut app, KeyCode::KeyF, 1);
    assert!(is_awake(&app, tile) && plays(&app, Track::Kick, 0));
}

#[test]
fn woodblock_jumps_away_three_times_and_is_caught_without_the_button() {
    let mut app = game(&["@...3..........."]);
    let home = IVec2::new(4, 0);
    let places = walk_to(&mut app, home);
    assert_eq!(places.len(), 4, "{places:?}");
    assert!(is_awake(&app, home));
    assert!(app.world().resource::<Backpack>().has_any(2));
}

#[test]
fn hat_hides_in_the_grass_until_the_hero_steps_on_it() {
    let mut map = parse(&["@....5.."]);
    let mut chunk = map.chunk(IVec2::ZERO).unwrap().clone();
    let home = IVec2::new(5, 0);
    chunk.cell_mut(home).ground = crate::world::Ground::TallGrass;
    map.insert(IVec2::ZERO, chunk);
    let mut app = game_on(map);
    let is_hidden = |app: &mut App| {
        let world = app.world_mut();
        let mut query = world.query_filtered::<&Visibility, With<Item>>();
        let item = *query.single(world).unwrap();
        let mut query = world.query_filtered::<&Visibility, With<ItemShadow>>();
        assert_eq!(
            *query.single(world).unwrap(),
            item,
            "тень прячется вместе с ним"
        );
        item == Visibility::Hidden
    };
    app.update();
    assert!(is_hidden(&mut app));
    let before = notes(&app).0;
    wait(&mut app, 2.0);
    assert!(notes(&app).0 > before, "шуршит, пока герой рядом");
    hold(&mut app, KeyCode::KeyD, 100);
    assert!(is_awake(&app, home) && !is_hidden(&mut app));
    assert!(app.world().resource::<Backpack>().has_any(4));
}

#[test]
fn bass_wakes_while_the_button_is_held_and_its_note_always_ends() {
    let mut app = game(&["@7.."]);
    hold(&mut app, KeyCode::KeyD, 10);
    wait(&mut app, 0.5);
    let press = |app: &mut App, seconds: f32| {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.press(KeyCode::KeyF);
        wait(app, seconds);
    };
    let release = |app: &mut App| {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.release(KeyCode::KeyF);
        app.update();
    };
    press(&mut app, 0.6);
    let (on, off) = notes(&app);
    assert_eq!(on, off + 1, "нота тянется");
    release(&mut app);
    let (on, off) = notes(&app);
    assert_eq!(on, off);
    assert!(!is_awake(&app, IVec2::X));

    // Открыли сетку, не отпустив кнопку.
    press(&mut app, 0.3);
    set_state(&mut app, GameState::Sequencer);
    let (on, off) = notes(&app);
    assert_eq!(on, off);
    set_state(&mut app, GameState::Explore);
    press(&mut app, 1.6);
    release(&mut app);
    let (on, off) = notes(&app);
    assert_eq!(on, off);
    assert!(is_awake(&app, IVec2::X) && plays(&app, Track::Bass, 0));
}

#[test]
fn synth_wakes_when_all_its_lights_are_gathered() {
    let mut app = game(&["..@9............"]);
    let home = IVec2::new(3, 0);
    let count = |app: &mut App| {
        let world = app.world_mut();
        world.query::<&sparks::Spark>().iter(world).count()
    };
    assert_eq!(count(&mut app), 3);
    let on = notes(&app).0;
    hold(&mut app, KeyCode::KeyD, 400);
    hold(&mut app, KeyCode::KeyA, 400);
    assert_eq!(count(&mut app), 0);
    assert!(notes(&app).0 > on);
    assert!(is_awake(&app, home) && plays(&app, Track::Lead, 0));
}

#[test]
fn sleeping_lantern_glows_half_as_wide_and_grows() {
    let mut map = parse(&["@.."]);
    let mut chunk = map.chunk(IVec2::ZERO).unwrap().clone();
    chunk.lantern = Some(ItemSpot {
        tile: IVec2::X,
        source: Source::find("lantern").unwrap(),
        phrase: 0,
    });
    map.insert(IVec2::ZERO, chunk);
    let mut app = game_on(map);
    let glow = |app: &mut App| {
        let world = app.world_mut();
        let mut query = world.query_filtered::<&Glow, With<Item>>();
        *query.single(world).unwrap()
    };
    let full = full_glow(Source::find("lantern").unwrap());
    assert_eq!(glow(&mut app), full.waking(0.0));
    hold(&mut app, KeyCode::KeyD, 10);
    hold(&mut app, KeyCode::KeyF, 1);
    wait(&mut app, 1.0);
    assert_eq!(glow(&mut app), full);
}

/// Песня звучит, а её шаги отправляет тест. Аудиочасы стоят на нуле.
fn with_song(mut app: App) -> App {
    app.add_message::<StepDue>().add_plugins(SongPlugin);
    app
}

/// Часы вместо звуковых: их двигает тест.
#[derive(Resource, Default)]
struct Clock(f64);

/// Высоты источников над землёй, слева направо.
fn heights(app: &mut App) -> Vec<f32> {
    let world = app.world_mut();
    let mut query = world.query::<(&Item, &Transform)>();
    let mut found: Vec<_> = query
        .iter(world)
        .map(|(item, at)| (item.spot.tile.x, at.translation.y - item.place().round().y))
        .collect();
    found.sort_by_key(|(x, _)| *x);
    found.into_iter().map(|(_, height)| height).collect()
}

#[test]
fn awake_source_jumps_in_the_very_frame_its_note_sounds() {
    const FRAME: f64 = 1.0 / 60.0;
    // Нота отправлена за пять с половиной кадров до своего момента.
    const START: f64 = 5.5 * FRAME;
    let step = step_seconds(133);
    for (loud, top) in [(true, DANCE_LIFT), (false, DANCE_LIFT / 2.0)] {
        // Первый бас-барабан у старта, второй далеко и спит.
        let mut app = game(&["@1.........1."]);
        app.init_resource::<Clock>().add_systems(
            Update,
            (|clock: Res<Clock>, mut beats: ResMut<Beats>| beats.advance(clock.0)).in_set(PlaySong),
        );
        hold(&mut app, KeyCode::KeyD, 10);
        hold(&mut app, KeyCode::KeyF, 1);
        assert!(is_awake(&app, IVec2::X));
        wait(&mut app, 2.0);
        assert_eq!(heights(&mut app), [0.0; 2], "без нот все стоят");

        app.world_mut().resource_mut::<Beats>().send(Beat {
            track: Track::Kick.index(),
            start: START,
            step,
            length: step,
            loud,
        });
        let mut highest: f32 = 0.0;
        for frame in 0..30 {
            let now = f64::from(frame) * FRAME;
            app.insert_resource(Clock(now));
            app.update();
            let part = ((now - START) / step).clamp(0.0, 1.0) as f32;
            let expected = (4.0 * part * (1.0 - part) * top).round();
            assert_eq!(heights(&mut app), [expected, 0.0], "кадр {frame}");
            highest = highest.max(expected);
        }
        assert_eq!(highest, top);
    }
}

#[test]
fn only_awake_lantern_flashes_on_the_chord() {
    let lantern = Source::find("lantern").unwrap();
    let mut map = parse(&["@.."]);
    let mut chunk = map.chunk(IVec2::ZERO).unwrap().clone();
    chunk.lantern = Some(ItemSpot {
        tile: IVec2::X,
        source: lantern,
        phrase: 0,
    });
    map.insert(IVec2::ZERO, chunk);
    let mut app = with_song(game_on(map));
    let glow = |app: &mut App| {
        let world = app.world_mut();
        let mut query = world.query_filtered::<&Glow, With<Item>>();
        *query.single(world).unwrap()
    };
    let play = |app: &mut App| {
        let world = app.world_mut();
        world.write_message(StepDue(StepAt {
            step: 0,
            seconds: 0.0,
            bpm: 90,
            shift: 0,
        }));
        app.update();
    };
    let phrase = Phrases::built_in().of(Track::Pad)[0];
    let mut song = app.world_mut().resource_mut::<Song>();
    song.take_card(SOURCES[lantern].sound(), &phrase);
    let full = full_glow(lantern);
    play(&mut app);
    assert_eq!(glow(&mut app), full.waking(0.0), "спящий не вспыхивает");

    hold(&mut app, KeyCode::KeyD, 10);
    hold(&mut app, KeyCode::KeyF, 1);
    wait(&mut app, 1.0);
    play(&mut app);
    let pulse = app.world().resource::<Beats>().heard(Track::Pad.index());
    let wider = flash(pulse.unwrap());
    assert!(wider > 0.0);
    assert_eq!(glow(&mut app), full.wider(wider));
}
