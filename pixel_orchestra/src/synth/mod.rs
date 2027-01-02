//! Звук: движок синтезатора, очередь нот к нему и фон местности.
//!
//! Чтобы заменить бочку, малый или хэт на свой звук, положите WAV в `assets/sounds/`, например `kick.wav`.

mod ambience;
pub mod bank;
mod delay;
#[cfg(windows)]
mod exclusive;
mod foley;
mod instruments;
mod live;
mod loudness;
mod output;
mod queue;
mod storm;
mod stream;

pub use delay::Delay;
pub use foley::Foley;
pub use instruments::{SOURCES, Source, sources_of, track_icon};
pub use live::{SCOPE_POINTS, Scope};
pub use loudness::{Loudness, Mute};
pub use output::{Fast, Output};
pub use queue::{CONCERT, Drone, PREVIEW_GATE, Sounds, When, start_kit};
pub use storm::Storm;

use bevy::prelude::*;
use bevy_seedling::{
    context::{AudioContextConfig, StreamRestartEvent, StreamStartEvent},
    platform::cpal::CpalPlatformPlugin,
    pool::label::PoolLabel,
    prelude::*,
};

use bank::BANK;
use live::SynthNode;

#[cfg(test)]
pub(crate) use loudness::MASTER_VOLUME;

/// Хватает на все ударные на самом быстром темпе вместе с нотами от нажатий.
const VOICES: usize = 32;

/// Столько событий движок принимает за раз. При открытии песни уходят ручки всех дорожек сразу,
/// а лишнее `firewheel` складывал бы, выделяя память прямо в звуковом потоке.
const SETTINGS_AT_ONCE: usize = 2048;

/// Здесь уходят в движок ноты, сыгранные вживую. Класть их в `Sounds` надо раньше, в том же `PreUpdate`.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct SendLive;

/// Голоса, которыми звучат свои WAV.
#[derive(PoolLabel, Debug, Clone, PartialEq, Eq, Hash)]
struct NotePool;

pub struct SynthPlugin;

impl Plugin for SynthPlugin {
    fn build(&self, app: &mut App) {
        let mut context = AudioContextConfig::default();
        context.0.event_queue_capacity = SETTINGS_AT_ONCE;
        context.0.immediate_event_capacity = SETTINGS_AT_ONCE;
        app.insert_resource(context);
        // Стандартный граф bevy_seedling уже ставит лимитер после главной шины.
        app.add_plugins((
            SeedlingPlugins.build().disable::<CpalPlatformPlugin>(),
            stream::StreamPlugin,
            NotesPlugin,
            ambience::AmbiencePlugin,
        ));
    }
}

/// Всё, кроме звукового устройства, чтобы тест мог подставить своё.
struct NotesPlugin;

impl Plugin for NotesPlugin {
    fn build(&self, app: &mut App) {
        app.register_simple_node::<SynthNode>()
            .init_resource::<Scope>()
            .init_resource::<Delay>()
            .init_resource::<Output>()
            .init_resource::<Sounds>()
            .init_resource::<Loudness>()
            .init_resource::<Mute>()
            .add_systems(Startup, (spawn_voices, spawn_synth))
            .add_systems(Update, loudness::set_master_volume)
            // Bevy_seedling забирает события в `Last`, а складывают их сюда в `Update`.
            .add_systems(PostUpdate, queue::send)
            // Сыгранное вживую не ждёт конца кадра.
            .add_systems(
                PreUpdate,
                queue::send.in_set(SendLive).run_if(queue::is_urgent),
            )
            .add_observer(
                |_: On<StreamStartEvent>, server: Res<AssetServer>, sounds: ResMut<Sounds>| {
                    load_samples(&server, sounds);
                },
            )
            // Другое устройство может работать на другой частоте.
            .add_observer(
                |_: On<StreamRestartEvent>,
                 server: Res<AssetServer>,
                 mut sounds: ResMut<Sounds>| {
                    // Движок создан заново, и всё, что тянулось, замолчало.
                    sounds.forget_storms();
                    load_samples(&server, sounds);
                },
            );
    }
}

fn spawn_voices(mut commands: Commands) {
    commands
        .spawn((SamplerPool(NotePool), PoolSize(VOICES..=VOICES)))
        .connect(MainBus);
}

fn spawn_synth(
    mut commands: Commands,
    (scope, delay): (Res<Scope>, Res<Delay>),
    song: Option<Res<crate::song::Song>>,
    ramon: Option<Res<crate::song::ramon::Arrangement>>,
    mut sounds: ResMut<Sounds>,
) {
    let (kit, scope) = (start_kit(), scope.clone());
    let ambient = song.is_some_and(|song| song.ambient);
    sounds.ambient = ambient;
    commands
        .spawn(SynthNode {
            kit,
            scope,
            delay: delay.clone(),
            ambient,
            sends: ramon.map(|_| crate::song::ramon::SENDS),
        })
        .connect(MainBus);
}

/// Один WAV не сыграет разные высоты, поэтому заменяются только ударные.
fn load_samples(server: &AssetServer, mut sounds: ResMut<Sounds>) {
    for (sample, preset) in sounds.samples.iter_mut().zip(&BANK) {
        if preset.track.is_drum() {
            *sample = wav_override(preset.id, server);
        }
    }
}

/// `assets/sounds/<id>.wav`, если он есть.
fn wav_override(id: &str, server: &AssetServer) -> Option<Handle<AudioSample>> {
    has_wav_override(id).then(|| server.load(format!("sounds/{id}.wav")))
}

#[cfg(not(target_arch = "wasm32"))]
fn has_wav_override(id: &str) -> bool {
    bevy::asset::io::file::FileAssetReader::get_base_path()
        .join(format!("assets/sounds/{id}.wav"))
        .is_file()
}

/// В браузере нет файловой системы, там всегда встроенные звуки.
#[cfg(target_arch = "wasm32")]
fn has_wav_override(_id: &str) -> bool {
    false
}

#[cfg(test)]
mod tests;
