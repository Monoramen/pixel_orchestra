//! Источники в мире: спящего надо разбудить, и он отдаст карточку с фразой, а сам останется на месте.

mod backpack;
mod flight;
mod hint;
mod motion;
mod progress;
mod shelf;
mod sparks;
mod wake;

pub use backpack::Backpack;

use std::collections::HashMap;

pub(crate) use hint::outlined;

use bevy::ecs::system::SystemParam;
use bevy::{prelude::*, sprite::Anchor};
use bevy_seedling::prelude::{Audio, AudioTime};

use crate::{
    art::{
        GameArt,
        icons::Icon,
        sources::{self, SOURCE_SIZE, View},
    },
    controls::{Action, Bindings, Controls},
    light::Glow,
    nature::{Nature, SourceFound},
    phrases::Phrases,
    player::{MovePlayer, Player},
    sequencer::{Sequencer, step_seconds},
    song::{Beats, PlaySong, Pulse, Song},
    state::GameState,
    synth::{Drone, PREVIEW_GATE, SOURCES, Sounds, When, bank::Track},
    world::{
        CHUNK_SIZE, ChunkRoot, ItemSpot, SHADOW_OPACITY, SHADOWS_Z, StreamChunks, TILE_SIZE,
        WorldMap, chunk_of, depth,
    },
};
use flight::Flight;
use hint::SparkArt;
use motion::{DANCE_LIFT, LEAP_SECONDS, flash, hop_height, leap, note_lift};
use shelf::Flights;
use wake::{Answer, Input, Task, Wake, landing};

/// Низ источника относительно середины его тайла.
const ITEM_BOTTOM: f32 = -7.0;
const HINT_HEIGHT: f32 = 21.0;
/// Кадр стоит на нижнем крае тайла, а место источника — середина тайла.
const ANCHOR: Anchor = Anchor(Vec2::new(0.0, TILE_SIZE / 2.0 / SOURCE_SIZE as f32 - 0.5));
/// Столько источник поёт на картинке.
const SING_SECONDS: f32 = 0.7;
/// Фонарь выше остальных источников.
const LANTERN_HINT_HEIGHT: f32 = 34.0;
/// Кто ждёт не дальше стольких тайлов от старта, того разбудить проще.
const STARTER_RADIUS: i32 = 5;
/// Карточка крупнее подсказки, поэтому её середина выше: источник под ней виден.
const CARD_ABOVE_HINT: f32 = 16.0;
/// Растение с фонарём нарисовано на тайл выше его места.
const LANTERN_RISE: f32 = 16.0;
/// За сколько секунд проснувшийся источник разгорается.
const GLOW_SECONDS: f32 = 0.8;
/// Как часто шуршит тот, кто прячется.
const RUSTLE_SECONDS: f32 = 0.45;
/// Протяжная нота начинается после ноты от касания: её отпускание оборвало бы обе.
const HOLD_AFTER_TOUCH: f32 = PREVIEW_GATE as f32 + 0.1;

/// Источник, который стоит в мире.
#[derive(Component)]
struct Item {
    /// Место, где его поставил мир. Спящий мог отскочить от него.
    spot: ItemSpot,
    /// Откуда и куда был последний отскок и сколько секунд назад.
    from: Vec2,
    to: Vec2,
    since_leap: f32,
    /// Сколько секунд прошло с начала прыжка на месте и с последней ноты.
    since_hop: f32,
    since_sung: f32,
    until_rustle: f32,
    /// Насколько разгорелся: 0 — спит, 1 — проснулся.
    glow: f32,
}

impl Item {
    fn new(spot: ItemSpot, wake: &Wake) -> Self {
        let place = stand(spot, wake.tile);
        Self {
            spot,
            from: place,
            to: place,
            since_leap: f32::INFINITY,
            since_hop: f32::INFINITY,
            since_sung: f32::INFINITY,
            until_rustle: 0.0,
            glow: f32::from(wake.is_awake()),
        }
    }

    /// Точка мира под источником, без высоты прыжка.
    fn place(&self) -> Vec2 {
        self.from.lerp(self.to, leap(self.since_leap).0)
    }

    fn is_leaping(&self) -> bool {
        self.since_leap < LEAP_SECONDS
    }

    fn leap_to(&mut self, place: Vec2) {
        self.from = self.place();
        self.to = place;
        self.since_leap = 0.0;
    }

    /// `pulse` — последняя нота его дорожки, если он под неё танцует.
    fn view(&self, pulse: Option<Pulse>) -> View {
        let is_heard = pulse.is_some_and(|pulse| pulse.is_held);
        if is_heard || self.since_sung.min(self.since_hop) < SING_SECONDS {
            View::Sing
        } else {
            View::Rest
        }
    }

    fn hop(&mut self) {
        self.since_hop = 0.0;
    }

    fn sing(&mut self, sounds: &mut Sounds) {
        self.since_sung = 0.0;
        sounds.play(SOURCES[self.spot.source].sound());
    }
}

/// Тень источника. Стоит рядом с ним, а не внутри него: при прыжке она остаётся на земле.
#[derive(Component)]
struct ItemShadow(Entity);

/// Кадр источника. У фонаря его нет: он нарисован вместе с растениями.
fn picture(art: &GameArt, icon: Icon, view: View) -> Option<Sprite> {
    let atlas = TextureAtlas {
        layout: art.sources_layout.clone(),
        index: sources::frame(icon, view)?,
    };
    Some(Sprite {
        custom_size: Some(Vec2::splat(SOURCE_SIZE as f32)),
        ..Sprite::from_atlas_image(art.sources.clone(), atlas)
    })
}

/// Середина тайла, на котором источник стоит сейчас.
fn stand(spot: ItemSpot, tile: IVec2) -> Vec2 {
    ItemSpot { tile, ..spot }.position()
}

/// Источник, которого герой сейчас касается.
#[derive(Resource, Default)]
pub struct Touched(Option<Entity>);

impl Touched {
    pub fn is_some(&self) -> bool {
        self.0.is_some()
    }
}

/// Что герой уже сделал с источником каждого места. Переживает выгрузку чанка.
#[derive(Resource, Default)]
pub struct Wakes(HashMap<IVec2, Wake>);

/// Источник глазами карты.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pin {
    pub tile: IVec2,
    pub track: Track,
    pub is_awake: bool,
}

impl Wakes {
    /// Источник этого места не спит с самого начала и карточку не отдаёт.
    pub fn rouse(&mut self, spot: ItemSpot) {
        let wake = Wake::awake(SOURCES[spot.source].track(), spot.tile);
        self.0.entry(spot.tile).or_insert(wake);
    }

    /// Где стоят те, кого ещё не разбудили, вместе с теми, кто прячется.
    pub fn sleeping(&self) -> impl Iterator<Item = Vec2> {
        let asleep = self.0.values().filter(|wake| !wake.is_awake());
        asleep.map(|wake| (wake.tile.as_vec2() + 0.5) * TILE_SIZE)
    }

    /// Все, кого герой мог увидеть. Того, кто ещё прячется, надо искать на слух.
    pub fn pins(&self) -> impl Iterator<Item = Pin> {
        let seen = self.0.values();
        seen.filter(|wake| wake.is_awake() || wake.task() != Task::Rustle)
            .map(|wake| Pin {
                tile: wake.tile,
                track: wake.track(),
                is_awake: wake.is_awake(),
            })
    }
}

/// Протяжная нота того, кого сейчас будят удержанием.
#[derive(Resource, Default)]
struct Held(Option<(Entity, Drone)>);

/// Источник только что проснулся.
#[derive(Message)]
pub struct SourceWoke(Entity);

#[cfg(test)]
impl SourceWoke {
    pub fn new(source: Entity) -> Self {
        Self(source)
    }
}

/// На какой высоте над источником висит подсказка.
fn hint_height(source: usize) -> f32 {
    if SOURCES[source].is_lantern() {
        LANTERN_HINT_HEIGHT
    } else {
        HINT_HEIGHT
    }
}

/// Источники загруженных чанков появляются в мире.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct SpawnItems;

pub struct ItemsPlugin;

impl Plugin for ItemsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<Bindings>()
            .init_resource::<Backpack>()
            .init_resource::<Song>()
            .init_resource::<Sounds>()
            .init_resource::<Beats>()
            .init_resource::<Sequencer>()
            .init_resource::<Touched>()
            .init_resource::<Nature>()
            .add_message::<SourceFound>()
            .add_message::<SourceWoke>()
            .init_resource::<Wakes>()
            .init_resource::<Held>()
            .add_plugins(shelf::ShelfPlugin)
            .add_systems(OnExit(GameState::Loading), hint::spawn_hint)
            .add_systems(OnExit(GameState::Explore), let_go)
            .add_systems(
                Update,
                (
                    spawn_items
                        .in_set(SpawnItems)
                        .after(StreamChunks)
                        .run_if(not(in_state(GameState::Loading))),
                    (touch_items, wake_items, sparks::gather_sparks, give_cards)
                        .chain()
                        .after(MovePlayer)
                        .run_if(in_state(GameState::Explore)),
                    (
                        (animate_items, move_shadows).chain(),
                        sparks::animate_sparks,
                        hint::show_hint,
                    )
                        // Прыжок виден в том же кадре, в котором нота стала слышна.
                        .after(PlaySong)
                        .run_if(not(in_state(GameState::Loading))),
                )
                    .chain(),
            );
    }
}

/// Источники — потомки чанка: выгружаются вместе с ним. Клад появляется, когда его нашли,
/// и сразу подпрыгивает и поёт.
#[expect(clippy::too_many_arguments, reason = "системе нужны все эти ресурсы")]
fn spawn_items(
    chunks: Query<(Entity, Ref<ChunkRoot>)>,
    map: Res<WorldMap>,
    art: Res<GameArt>,
    spark_art: Res<SparkArt>,
    nature: Res<Nature>,
    mut found: MessageReader<SourceFound>,
    mut wakes: ResMut<Wakes>,
    mut sounds: ResMut<Sounds>,
    mut commands: Commands,
) {
    let found: Vec<_> = found.read().map(|SourceFound(spot)| *spot).collect();
    for (root, chunk) in &chunks {
        let ChunkRoot(coord) = *chunk;
        let here = map.chunk(coord).filter(|_| chunk.is_added());
        let old = here.into_iter().flat_map(|chunk| {
            let hidden = chunk.hidden.iter();
            let open = hidden.filter(|spot| nature.is_found(spot.tile) && !found.contains(spot));
            chunk.sources().chain(open).map(|spot| (*spot, false))
        });
        let new = found.iter().filter(|spot| chunk_of(spot.tile) == coord);
        for (spot, is_new) in old.chain(new.map(|spot| (*spot, true))) {
            let source = &SOURCES[spot.source];
            let wake = wakes.0.entry(spot.tile).or_insert_with(|| {
                let at_start = map.from_start(spot.tile) <= STARTER_RADIUS;
                Wake::new(source.track(), spot.tile, at_start)
            });
            sparks::spawn_sparks(&mut commands, &spark_art, &map, root, spot, wake);
            let mut item = Item::new(spot, wake);
            if is_new {
                item.hop();
                item.sing(&mut sounds);
            }
            let place = item.place();
            let mut entity = commands.spawn((
                ChildOf(root),
                full_glow(spot.source).waking(item.glow),
                item,
                Transform::from_translation(place.extend(depth(place.y + ITEM_BOTTOM))),
                Visibility::default(),
            ));
            if let Some(sprite) = picture(&art, source.icon, View::Rest) {
                entity.insert((sprite, ANCHOR));
            }
            let owner = entity.id();
            if let Some(mut shadow) = picture(&art, source.icon, View::Shadow) {
                shadow.color = Color::WHITE.with_alpha(SHADOW_OPACITY);
                commands.spawn((
                    ChildOf(root),
                    ItemShadow(owner),
                    shadow,
                    ANCHOR,
                    Transform::from_translation(place.extend(SHADOWS_Z)),
                ));
            }
        }
    }
}

/// Свет проснувшегося источника.
fn full_glow(source: usize) -> Glow {
    if SOURCES[source].is_lantern() {
        Glow::LANTERN.from_below(LANTERN_RISE)
    } else {
        Glow::ITEM
    }
}

fn touch_items(
    player: Single<&Player>,
    wakes: Res<Wakes>,
    mut items: Query<(Entity, &mut Item)>,
    mut touched: ResMut<Touched>,
    mut sounds: ResMut<Sounds>,
) {
    let now = motion::touched(
        player.pixel_position(),
        items.iter().map(|(entity, item)| (entity, item.place())),
        touched.0,
    );
    if now == touched.0 {
        return;
    }
    touched.0 = now;
    let Some((_, mut item)) = now.and_then(|entity| items.get_mut(entity).ok()) else {
        return;
    };
    if let Some(wake) = wakes.0.get(&item.spot.tile) {
        if wake.sings_when_touched() {
            item.sing(&mut sounds);
        }
        // Спящий отзывается, но не двигается.
        if wake.is_awake() {
            item.hop();
        }
    }
}

/// Кнопка действия: одна на всё в мире. Назначенная в настройках, `Enter` или левая кнопка мыши.
#[derive(SystemParam)]
pub struct ActionButton<'w, 's> {
    controls: Controls<'w, 's>,
    mouse: Res<'w, ButtonInput<MouseButton>>,
}

impl ActionButton<'_, '_> {
    pub fn just_pressed(&self) -> bool {
        self.controls.just_pressed(Action::Act) || self.mouse.just_pressed(MouseButton::Left)
    }

    pub fn is_held(&self) -> bool {
        self.controls.is_pressed(Action::Act) || self.mouse.pressed(MouseButton::Left)
    }
}

/// Передаёт источникам, что делает герой, и показывает их ответ.
#[expect(clippy::too_many_arguments, reason = "системе нужны все эти ресурсы")]
fn wake_items(
    time: Res<Time>,
    clock: Res<Time<Audio>>,
    button: ActionButton,
    mut player: Single<&mut Player>,
    map: Res<WorldMap>,
    touched: Res<Touched>,
    sequencer: Res<Sequencer>,
    mut items: Query<(Entity, &mut Item)>,
    mut wakes: ResMut<Wakes>,
    mut held: ResMut<Held>,
    mut sounds: ResMut<Sounds>,
    mut woke: MessageWriter<SourceWoke>,
) {
    let hero = player.pixel_position();
    let seconds = time.delta_secs();
    let pressed = button.just_pressed();
    let is_down = button.is_held();
    if pressed && touched.is_some() {
        player.reach();
    }
    // Кого сейчас держат и пора ли ему звучать.
    let mut holding = None;
    for (entity, mut item) in &mut items {
        let Some(wake) = wakes.0.get_mut(&item.spot.tile) else {
            continue;
        };
        if item.is_leaping() {
            continue;
        }
        let input = Input {
            distance: hero.distance(item.place()),
            touched: touched.0 == Some(entity),
            pressed,
            held: is_down,
        };
        let sound = SOURCES[item.spot.source].sound();
        if wake.is_held(&input) {
            holding = Some((entity, sound, item.since_sung > HOLD_AFTER_TOUCH));
        }
        match wake.advance(&input, seconds) {
            Some(Answer::Sing) => {
                item.sing(&mut sounds);
                item.hop();
            }
            Some(Answer::JumpAway) => {
                item.sing(&mut sounds);
                match jump_target(&map, wake.tile, hero) {
                    Some(tile) => {
                        wake.tile = tile;
                        let place = stand(item.spot, tile);
                        item.leap_to(place);
                    }
                    // Отскочить некуда: подпрыгивает на месте.
                    None => item.hop(),
                }
            }
            Some(Answer::Wake) => {
                // Нота замолчит раньше, чем источник запоёт.
                holding = None;
                woke.write(SourceWoke(entity));
            }
            None => {}
        }
        item.until_rustle -= seconds;
        if let Some(strength) = wake.rustle(input.distance)
            && item.until_rustle <= 0.0
        {
            item.until_rustle = RUSTLE_SECONDS;
            let when = sequencer
                .next_step(clock.now().0)
                .map_or(When::Now, When::At);
            sounds.play_softly(sound, strength, when);
        }
    }

    if let Some((entity, drone)) = held.0
        && holding.is_none_or(|(now, ..)| now != entity)
    {
        sounds.release(drone);
        held.0 = None;
    }
    if let Some((entity, sound, true)) = holding
        && held.0.is_none()
    {
        held.0 = Some((entity, sounds.hold(sound)));
    }
}

/// Куда отскочит источник с тайла `from`.
fn jump_target(map: &WorldMap, from: IVec2, hero: Vec2) -> Option<IVec2> {
    let coord = chunk_of(from);
    let origin = coord * CHUNK_SIZE;
    let chunk = map.chunk(coord)?;
    let hero = hero / TILE_SIZE - origin.as_vec2();
    let is_free = |local| !chunk.is_taken(origin + local);
    landing(chunk, from - origin, hero, is_free).map(|local| origin + local)
}

/// Открыли сетку или прибор, не отпустив кнопку: нота не должна тянуться дальше.
fn let_go(mut held: ResMut<Held>, mut sounds: ResMut<Sounds>) {
    if let Some((_, drone)) = held.0.take() {
        sounds.release(drone);
    }
}

/// Проснувшийся отдаёт карточку, и она сама ложится на пустую дорожку. Самая первая включает музыку.
/// Если все карточки уже собраны, источник просто поёт.
#[expect(clippy::too_many_arguments, reason = "системе нужны все эти ресурсы")]
fn give_cards(
    mut woke: MessageReader<SourceWoke>,
    phrases: Res<Phrases>,
    clock: Res<Time<Audio>>,
    wakes: Res<Wakes>,
    mut items: Query<&mut Item>,
    mut backpack: ResMut<Backpack>,
    mut song: ResMut<Song>,
    mut sequencer: ResMut<Sequencer>,
    mut flights: ResMut<Flights>,
    mut sounds: ResMut<Sounds>,
) {
    for SourceWoke(entity) in woke.read() {
        let Ok(mut item) = items.get_mut(*entity) else {
            continue;
        };
        item.hop();
        let spot = item.spot;
        // Вместо голоса уже звучит последняя треть фразы.
        let wake = wakes.0.get(&spot.tile);
        if !wake.is_some_and(|wake| matches!(wake.task(), Task::Gather(_))) {
            item.sing(&mut sounds);
        }
        let is_first = backpack.is_empty();
        let Some(phrase) = backpack.add(spot.source, spot.phrase) else {
            continue;
        };
        let source = &SOURCES[spot.source];
        let phrase = phrases.of(source.track())[phrase];
        let before = song.source(source.track().index());
        let laid = song.take_card(source.sound(), &phrase);
        if is_first {
            sequencer.play(clock.now().0);
        }
        flights.0.push(Flight {
            source: spot.source,
            phrase,
            from: item.to + Vec2::Y * (hint_height(spot.source) + CARD_ABOVE_HINT),
            laid,
            before,
            step_seconds: step_seconds(sequencer.bpm()) as f32,
            age: 0.0,
        });
    }
}

/// Кроме ответов герою, проснувшийся танцует под ноты своей дорожки.
fn animate_items(
    time: Res<Time>,
    beats: Res<Beats>,
    map: Res<WorldMap>,
    wakes: Res<Wakes>,
    mut items: Query<(
        &mut Item,
        &mut Transform,
        &mut Glow,
        &mut Visibility,
        Option<&mut Sprite>,
    )>,
) {
    let seconds = time.delta_secs();
    for (mut item, mut transform, mut glow, mut visibility, sprite) in &mut items {
        item.since_leap += seconds;
        item.since_hop += seconds;
        item.since_sung += seconds;
        let wake = wakes.0.get(&item.spot.tile);
        let source = &SOURCES[item.spot.source];
        let is_awake = wake.is_some_and(Wake::is_awake);
        if is_awake {
            item.glow = (item.glow + seconds / GLOW_SECONDS).min(1.0);
        }
        let pulse = beats.heard(source.track().index()).filter(|_| is_awake);
        let flash = pulse.filter(|_| source.is_lantern()).map_or(0.0, flash);
        let light = full_glow(item.spot.source).waking(item.glow);
        glow.set_if_neq(light.wider(flash));

        let is_hiding = wake.is_some_and(|wake| {
            let cell = map.cell(wake.tile);
            let is_covered = cell.is_some_and(|cell| cell.ground.hides());
            !is_awake && wake.task() == Task::Rustle && is_covered
        });
        visibility.set_if_neq(if is_hiding {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });

        if let Some(mut sprite) = sprite
            && let Some(index) = sources::frame(source.icon, item.view(pulse))
            && sprite.texture_atlas.as_ref().map(|atlas| atlas.index) != Some(index)
            && let Some(atlas) = &mut sprite.texture_atlas
        {
            atlas.index = index;
        }

        // Фонарь врыт в землю: прыгал бы только его свет.
        let height = if source.is_lantern() {
            0.0
        } else {
            let answer = hop_height(item.since_hop) + leap(item.since_leap).1;
            answer.max(pulse.map_or(0.0, |pulse| note_lift(pulse, DANCE_LIFT)))
        };
        let place = item.place().round();
        let z = depth(place.y + ITEM_BOTTOM);
        transform.translation = (place + Vec2::Y * height).extend(z);
    }
}

/// Тень отскакивает и прячется вместе с источником, но остаётся на земле.
fn move_shadows(
    items: Query<(&Item, &Visibility)>,
    mut shadows: Query<(&ItemShadow, &mut Transform, &mut Visibility), Without<Item>>,
) {
    for (ItemShadow(owner), mut transform, mut visibility) in &mut shadows {
        if let Ok((item, shown)) = items.get(*owner) {
            transform.translation = item.place().round().extend(SHADOWS_Z);
            visibility.set_if_neq(*shown);
        }
    }
}

#[cfg(test)]
mod tests;
