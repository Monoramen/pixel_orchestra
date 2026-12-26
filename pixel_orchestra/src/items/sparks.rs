//! Огоньки вокруг спящих синтезатора и клавитары. Каждый играет свою треть фразы.

use bevy::prelude::*;
use bevy_seedling::prelude::{Audio, AudioTime};

use super::{Backpack, Item, SourceWoke, Wakes, hint::SparkArt, motion::TOUCH_DISTANCE, wake};
use crate::{
    light::Glow,
    phrases::{Phrases, keys_of},
    player::Player,
    sequencer::{Sequencer, step_seconds},
    song::{Song, velocity},
    synth::{SOURCES, Sounds, When},
    world::{CHUNK_SIZE, ItemSpot, WorldMap, chunk_of, depth},
};

/// Огонёк висит чуть выше земли и качается.
const HEIGHT: f32 = 2.0;
/// Нота чуть короче своих шагов, иначе соседние сливаются.
const NOTE_PART: f64 = 0.9;

#[derive(Component)]
pub(super) struct Spark {
    /// Место источника: по нему его помнит `Wakes`.
    home: IVec2,
    light: usize,
    place: Vec2,
}

/// Ставит огоньки, которые ещё не собраны. Они потомки чанка, как и сам источник.
pub(super) fn spawn_sparks(
    commands: &mut Commands,
    art: &SparkArt,
    map: &WorldMap,
    root: Entity,
    spot: ItemSpot,
    wake: &mut wake::Wake,
) {
    let coord = chunk_of(spot.tile);
    let origin = coord * CHUNK_SIZE;
    let Some(chunk) = map.chunk(coord).filter(|_| wake.is_waiting_for_any()) else {
        return;
    };
    let is_free = |local| !chunk.is_taken(origin + local);
    let lights = wake::lights(chunk, spot.tile - origin, spot.tile, is_free);
    wake.expect_lights(lights.len());
    for (light, local) in lights.into_iter().enumerate() {
        if !wake.is_waiting_for(light) {
            continue;
        }
        let tile = origin + local;
        let place = ItemSpot { tile, ..spot }.position();
        commands.spawn((
            ChildOf(root),
            Spark {
                home: spot.tile,
                light,
                place,
            },
            art.sprite(light),
            Glow::SPARK,
            Transform::from_translation(place.extend(depth(place.y - 8.0))),
        ));
    }
}

pub(super) fn animate_sparks(time: Res<Time>, mut sparks: Query<(&Spark, &mut Transform)>) {
    for (spark, mut transform) in &mut sparks {
        // Соседние качаются не вместе.
        let bob = (time.elapsed_secs() * 3.0 + spark.light as f32 * 2.0).sin();
        transform.translation.x = spark.place.x;
        transform.translation.y = spark.place.y + (HEIGHT + bob * 1.5).round();
    }
}

#[expect(clippy::too_many_arguments, reason = "системе нужны все эти ресурсы")]
pub(super) fn gather_sparks(
    player: Single<&Player>,
    phrases: Res<Phrases>,
    clock: Res<Time<Audio>>,
    sequencer: Res<Sequencer>,
    song: Res<Song>,
    backpack: Res<Backpack>,
    sparks: Query<(Entity, &Spark)>,
    mut items: Query<(Entity, &mut Item)>,
    mut wakes: ResMut<Wakes>,
    mut sounds: ResMut<Sounds>,
    mut woke: MessageWriter<SourceWoke>,
    mut commands: Commands,
) {
    let hero = player.pixel_position();
    for (entity, spark) in &sparks {
        if hero.distance(spark.place) >= TOUCH_DISTANCE {
            continue;
        }
        commands.entity(entity).despawn();
        let owner = items
            .iter_mut()
            .find(|(_, item)| item.spot.tile == spark.home);
        let (Some((source, mut item)), Some(wake)) = (owner, wakes.0.get_mut(&spark.home)) else {
            continue;
        };
        // Та самая фраза, которую источник скоро отдаст.
        let spot = item.spot;
        let phrase = backpack.next(spot.source, spot.phrase);
        let track = SOURCES[spot.source].track();
        let phrase = &phrases.of(track)[phrase.unwrap_or(spot.phrase)];
        let sound = SOURCES[spot.source].sound();
        let start = sequencer
            .next_step(clock.now().0)
            .map_or(When::Now, When::At);
        let second = step_seconds(sequencer.bpm());
        for (after, step) in wake::third(phrase, spark.light) {
            for key in keys_of(step.keys) {
                sounds.play_note(
                    sound,
                    song.pitch_with(sound, key),
                    velocity(step.loud),
                    start.later(after as f64 * second),
                    f64::from(step.length) * second * NOTE_PART,
                );
            }
        }
        item.hop();
        if wake.gather(spark.light) {
            woke.write(SourceWoke(source));
        }
    }
}
