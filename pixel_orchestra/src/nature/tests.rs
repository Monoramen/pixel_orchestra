//! Природа целиком: герой ходит по карте из символов, без окна и звука.

use super::*;
use crate::world::drawn_map::parse;

const FRAME: f32 = 1.0 / 60.0;

struct Scene {
    map: WorldMap,
    lands: Lands,
    nature: Nature,
    player: Player,
}

impl Scene {
    fn new(rows: &[&str], change: impl Fn(&mut crate::world::Chunk)) -> Self {
        let mut map = parse(rows);
        let mut chunk = map.chunk(IVec2::ZERO).unwrap().clone();
        change(&mut chunk);
        map.insert(IVec2::ZERO, chunk);
        let lands = Lands::of(&map);
        let mut nature = Nature::default();
        nature.follow_chunks(Place {
            map: &map,
            lands: &lands,
        });
        let player = Player::new(map.start_position());
        Self {
            map,
            lands,
            nature,
            player,
        }
    }

    fn walk(&mut self, wanted: Vec2, frames: usize) {
        for _ in 0..frames {
            self.player.walk(&self.map, wanted, FRAME);
            let place = Place {
                map: &self.map,
                lands: &self.lands,
            };
            self.nature.advance(FRAME, &self.player, place);
            for chop in &self.nature.chops {
                if let Chop::Clear(tile) | Chop::Fell { tile, .. } = chop {
                    self.map.fell(*tile);
                }
            }
        }
    }

    fn press(&mut self) -> Option<Action> {
        let place = Place {
            map: &self.map,
            lands: &self.lands,
        };
        let action = self.nature.action(&self.player, place)?;
        if let Action::Chop(..) = action {
            self.player.swing();
        }
        self.nature.act(action, place);
        Some(action)
    }

    fn heard(&mut self) -> Vec<Foley> {
        let heard = self.nature.heard.drain(..);
        heard.map(|heard| heard.sound).collect()
    }
}

fn spot(x: i32, y: i32) -> ItemSpot {
    ItemSpot {
        tile: IVec2::new(x, y),
        source: 1,
        phrase: 0,
    }
}

#[test]
fn sand_keeps_footprints_and_rustles_but_grass_does_not() {
    let mut scene = Scene::new(&["@::::::::"], |_| {});
    scene.walk(Vec2::X, 60);
    let prints = scene.nature.marks.prints.len();
    assert!(prints >= 3, "{prints}");
    assert!(scene.heard().iter().all(|sound| *sound == Foley::Sand));

    let mut scene = Scene::new(&["@........"], |_| {});
    scene.walk(Vec2::X, 60);
    assert!(scene.nature.marks.prints.is_empty() && scene.heard().is_empty());
}

#[test]
fn wave_washes_footprints_near_the_sea() {
    let rows = &["@::::::::", ":::::::::", ":::::::::", "~~~~~~~~~"];
    let mut scene = Scene::new(rows, |_| {});
    // Прошлая волна отступает: можно пройти у самой воды.
    scene.nature.time = 4.6;
    scene.walk(Vec2::X, 25);
    scene.walk(Vec2::NEG_Y, 24);
    scene.walk(Vec2::X, 35);
    let count = |scene: &Scene, is_near: bool| {
        let prints = scene.nature.marks.prints.iter();
        prints.filter(|print| (print.at.y < 32) == is_near).count()
    };
    let far = count(&scene, false);
    assert!(count(&scene, true) > 0 && far > 0);
    scene.walk(Vec2::ZERO, 60 * 6);
    assert_eq!(count(&scene, true), 0);
    assert!(count(&scene, false) > 0);
}

#[test]
fn third_dig_opens_the_treasure_and_only_once() {
    let mut scene = Scene::new(&["::::", "::::", "@:::"], |chunk| {
        chunk.hidden.push(spot(1, 0));
    });
    scene.walk(Vec2::X, 11);
    for number in 1..=DIGS {
        assert_eq!(scene.press(), Some(Action::Dig(spot(1, 0))));
        assert_eq!(scene.nature.found.len(), usize::from(number == DIGS));
    }
    assert!(scene.nature.is_found(IVec2::new(1, 0)));
    assert_eq!(scene.press(), None, "на месте источника копать нельзя");
}

#[test]
fn sand_can_be_dug_and_filled_again() {
    let mut scene = Scene::new(&["@:::"], |_| {});
    scene.walk(Vec2::X, 11);
    let tile = IVec2::X;
    assert_eq!(scene.press(), Some(Action::Shape(tile, Some(Edit::Pit))));
    assert_eq!(scene.press(), Some(Action::Shape(tile, None)));
    assert!(scene.nature.edits.is_empty());
}

#[test]
fn running_through_a_pile_reveals_what_is_under_it() {
    let pile = IVec2::new(4, 1);
    let mut scene = Scene::new(&[".........", "@........", "........."], |chunk| {
        chunk.piles.push(pile);
        chunk.hidden.push(spot(4, 1));
    });
    assert!(scene.nature.found.is_empty());
    for way in [Vec2::X, Vec2::NEG_X, Vec2::X, Vec2::NEG_X] {
        scene.walk(way, 100);
    }
    assert_eq!(scene.nature.found, [spot(4, 1)]);
    assert!(scene.heard().contains(&Foley::Leaves));
}

/// Игра без окна, герой уже в мире.
fn game(scene: Scene) -> App {
    use crate::{art::GameArt, items::ItemsPlugin, player::PlayerPlugin, state::StatePlugin};
    use bevy::{state::app::StatesPlugin, time::TimeUpdateStrategy};

    let mut app = App::new();
    let frame = std::time::Duration::from_millis(16);
    app.add_plugins((MinimalPlugins, StatesPlugin, StatePlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(frame))
        .init_resource::<Time<Audio>>()
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<crate::world::CurrentBiome>()
        .insert_resource(scene.map)
        .insert_resource(scene.lands)
        .insert_resource(crate::phrases::Phrases::built_in())
        .init_resource::<Assets<Image>>()
        .insert_resource(GameArt::default())
        .add_plugins((PlayerPlugin, ItemsPlugin, NaturePlugin));
    let place = (Transform::default(), Visibility::default());
    app.world_mut().spawn((crate::camera::WorldCamera, place));
    let place = (Transform::default(), Visibility::default());
    app.world_mut().spawn((crate::camera::UiCamera, place));
    app.world_mut().spawn(crate::world::ChunkRoot(IVec2::ZERO));
    app.update();
    let mut state = app.world_mut().resource_mut::<NextState<GameState>>();
    state.set(GameState::Explore);
    app.update();
    app
}

/// Настоящие системы: кнопка достаёт клад, источник встаёт на его место, слои рисуются.
#[test]
fn button_digs_up_a_source_in_the_real_game() {
    let scene = Scene::new(&["@:::"], |chunk| chunk.hidden.push(spot(1, 0)));
    let mut app = game(scene);

    let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    keys.press(KeyCode::KeyD);
    for _ in 0..8 {
        app.update();
    }
    let sources = |app: &App| {
        let mut messages = app
            .world()
            .resource::<Messages<SourceFound>>()
            .iter_current_update_messages();
        messages.next().is_some()
    };
    let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    keys.release(KeyCode::KeyD);
    let mut found = false;
    for _ in 0..DIGS {
        assert!(!found, "клад показался раньше времени");
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.press(KeyCode::KeyF);
        app.update();
        found |= sources(&app);
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.release(KeyCode::KeyF);
        keys.clear();
    }
    assert!(found);
    let drawn = app
        .world()
        .resource::<Assets<Image>>()
        .iter()
        .any(|(_, image)| {
            let data = image.data.as_ref();
            image.width() == crate::camera::VIEW_SIZE.x
                && data.is_some_and(|data| data.iter().any(|byte| *byte > 0))
        });
    assert!(drawn, "слой природы пуст");
}

#[test]
fn stone_rings_once_while_the_hero_stands_by_it() {
    let mut scene = Scene::new(&["@..o"], |_| {});
    let rings = |scene: &mut Scene| {
        let heard = scene.heard().into_iter();
        heard.filter(|sound| *sound == Foley::Stone).count()
    };
    scene.walk(Vec2::X, 90);
    assert_eq!(rings(&mut scene), 1);
    assert_eq!(scene.press(), Some(Action::Ring(IVec2::new(3, 0))));
    scene.heard();
    scene.walk(Vec2::NEG_X, 30);
    scene.walk(Vec2::X, 60);
    assert_eq!(rings(&mut scene), 1);
}

#[test]
fn unloaded_chunk_takes_its_leaves_away_and_scattered_pile_does_not_return() {
    let mut scene = Scene::new(&["@..."], |chunk| chunk.piles.push(IVec2::new(1, 0)));
    assert!(scene.nature.leaves.iter().count() >= leaves::PILE_LEAVES);
    scene.walk(Vec2::X, 12);
    let mut presses = 0;
    while !scene.nature.piles.is_empty() && presses < 10 {
        scene.press();
        presses += 1;
    }
    assert!(scene.nature.piles.is_empty());
    let (map, lands) = (scene.map, scene.lands);
    let empty = Lands::default();
    scene.nature.follow_chunks(Place {
        map: &map,
        lands: &empty,
    });
    assert_eq!(scene.nature.leaves.iter().count(), 0);
    scene.nature.follow_chunks(Place {
        map: &map,
        lands: &lands,
    });
    assert!(scene.nature.piles.is_empty());
}

#[test]
fn snow_keeps_footprints_and_creaks_until_it_melts() {
    let mut scene = Scene::new(&["@........"], |_| {});
    scene.nature.set_weather(Vec2::ZERO, 1.0);
    scene.walk(Vec2::X, 60);
    let prints = &scene.nature.marks.prints;
    assert!(prints.len() >= 3 && prints.iter().all(|print| print.on_snow));
    assert!(scene.heard().iter().all(|sound| *sound == Foley::Snow));
    scene.nature.set_weather(Vec2::ZERO, 0.0);
    scene.walk(Vec2::ZERO, 1);
    assert!(scene.nature.marks.prints.is_empty());
}

#[test]
fn rain_leaves_rings_only_on_water() {
    let mut scene = Scene::new(&["@.~~~~"], |_| {});
    let place = Place {
        map: &scene.map,
        lands: &scene.lands,
    };
    let ground = center_of(tile_at(scene.player.ground()));
    let sea = ground + Vec2::X * TILE_SIZE * 3.0;
    let mut nature = std::mem::take(&mut scene.nature);
    assert!((0..30).all(|_| !nature.rain_on(ground, place)));
    assert!(nature.marks.rings.is_empty());
    assert!((0..30).all(|_| nature.rain_on(sea, place)));
    assert!(nature.marks.rings.len() > 3);
}

/// Бьёт, пока есть что рубить. Возвращает, что увидит мир.
fn chop_down(scene: &mut Scene) -> Vec<Chop> {
    while let Some(Action::Chop(..)) = scene.press() {
        assert!(scene.nature.falls.is_empty(), "удар раньше топора");
        scene.walk(Vec2::ZERO, 35);
    }
    std::mem::take(&mut scene.nature.chops)
}

#[test]
fn tree_falls_after_a_few_blows_and_opens_the_way() {
    let mut scene = Scene::new(&["@T.."], |_| {});
    let tile = IVec2::X;
    scene.walk(Vec2::X, 60);
    let blocked = scene.player.ground().x;
    let chops = chop_down(&mut scene);
    let shake = Chop::Shake(tile);
    let fell = Chop::Fell { tile, side: 1.0 };
    assert_eq!(chops, [shake, shake, shake, fell]);
    assert_eq!(scene.press(), None, "пень рубить нельзя");
    assert!(scene.heard().contains(&Foley::Wood));

    let leaves = scene.nature.leaves.iter().count();
    scene.walk(Vec2::X, 60);
    assert!(scene.player.ground().x > blocked + TILE_SIZE);
    assert!(scene.heard().contains(&Foley::Leaves), "дерево упало молча");
    assert!(scene.nature.leaves.iter().count() > leaves);
    scene.walk(Vec2::ZERO, 60 * 40);
    assert!(
        scene.nature.leaves.iter().count() < leaves,
        "листья копятся"
    );
}

#[test]
fn bush_takes_fewer_blows_and_is_cleared_at_once() {
    let mut scene = Scene::new(&["@b.."], |_| {});
    let tile = IVec2::X;
    let aims = |scene: &Scene| {
        let place = Place {
            map: &scene.map,
            lands: &scene.lands,
        };
        let action = scene.nature.action(&scene.player, place);
        matches!(action, Some(Action::Chop(..)))
    };
    for _ in 0..60 {
        if !aims(&scene) {
            scene.walk(Vec2::X, 1);
        }
    }
    scene.nature.chops.clear();
    let chops = chop_down(&mut scene);
    assert_eq!(chops, [Chop::Shake(tile), Chop::Clear(tile)]);
    assert!(!scene.map.cell(tile).unwrap().is_solid());
}

#[test]
fn hero_walks_through_a_bush_and_it_rustles() {
    let mut scene = Scene::new(&["@b.."], |_| {});
    scene.walk(Vec2::X, 60);
    assert!(scene.player.ground().x > 2.0 * TILE_SIZE);
    assert!(scene.nature.chops.contains(&Chop::Shake(IVec2::X)));
    assert!(scene.heard().contains(&Foley::Leaves));
}

#[test]
fn felled_place_keeps_a_stump_and_a_standing_tree_does_not_have_one() {
    let mut scene = Scene::new(&["@T.."], |_| {});
    let painted = |scene: &Scene| {
        let place = Place {
            map: &scene.map,
            lands: &scene.lands,
        };
        let size = crate::camera::VIEW_SIZE;
        let mut rgba = vec![0; (size.x * size.y * 4) as usize];
        paint_ground(&Nature::default(), place, IVec2::ZERO, 0.0, &mut rgba);
        let wood = crate::art::palette::rgba('S').unwrap();
        rgba.as_chunks::<4>().0.contains(&wood)
    };
    assert!(!painted(&scene));
    scene.map.fell(IVec2::X);
    assert!(painted(&scene));
}

/// До касания лезвия с деревом ничего не происходит, и уйти от удара нельзя.
#[test]
fn blow_lands_with_the_axe_and_not_with_the_button() {
    let mut scene = Scene::new(&["@T.."], |_| {});
    scene.walk(Vec2::X, 60);
    scene.heard();
    let place = scene.player.ground();
    scene.press();
    scene.walk(Vec2::NEG_X, 8);
    assert!(scene.nature.chops.is_empty() && scene.heard().is_empty());
    scene.walk(Vec2::NEG_X, 8);
    assert_eq!(scene.nature.chops, [Chop::Shake(IVec2::X)]);
    assert!(scene.heard().contains(&Foley::Wood));
    assert!(scene.player.ground().distance(place) < 1.0);
    scene.walk(Vec2::NEG_X, 30);
    assert!(scene.player.ground().x < place.x, "после удара можно идти");
}

/// Настоящие системы: одно долгое нажатие валит дерево целиком, а потом герой просто стоит.
#[test]
fn holding_the_button_chops_until_the_tree_falls() {
    let mut scene = Scene::new(&["@T.."], |_| {});
    scene.walk(Vec2::X, 60);
    let hero = scene.player;
    scene.player = Player::new(Vec2::ZERO);
    let mut app = game(scene);
    let mut players = app.world_mut().query::<&mut Player>();
    *players.single_mut(app.world_mut()).unwrap() = hero;

    let is_felled = |app: &App| app.world().resource::<WorldMap>().is_felled(IVec2::X);
    let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
    mouse.press(MouseButton::Left);
    app.update();
    let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
    mouse.clear();
    for _ in 0..60 {
        app.update();
    }
    assert!(!is_felled(&app), "дерево упало быстрее, чем бьёт топор");
    for _ in 0..90 {
        app.update();
    }
    assert!(is_felled(&app));
}
