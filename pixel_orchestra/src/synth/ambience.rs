//! Фон местности: на пляже шумят волны.
//!
//! Чтобы заменить шум на свой, положите зацикленный WAV в `assets/sounds/waves.wav`.

use std::{
    f32::consts::PI,
    num::{NonZeroU32, NonZeroUsize},
};

use bevy::prelude::*;
use bevy_seedling::{
    context::{StreamRestartEvent, StreamStartEvent},
    firewheel::sample_resource::InterleavedResourceF32,
    pool::label::PoolLabel,
    prelude::*,
};

use super::wav_override;
use crate::{
    state::GameState,
    world::{Biome, CurrentBiome},
};

/// Волны тише нот: они фон, а не инструмент.
const WAVES_VOLUME: f32 = 0.5;
/// За столько секунд фон появляется или стихает.
const FADE_SECONDS: f32 = 2.0;

#[derive(PoolLabel, Debug, Clone, PartialEq, Eq, Hash)]
struct AmbiencePool;

/// Шина фона. Хранит, насколько он сейчас слышен: от 0 до 1.
#[derive(Component)]
struct AmbienceBus(f32);

#[derive(Component)]
struct Waves;

pub struct AmbiencePlugin;

impl Plugin for AmbiencePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_bus)
            .add_systems(Update, fade_waves)
            .add_observer(
                |event: On<StreamStartEvent>,
                 commands: Commands,
                 old: Query<Entity, With<Waves>>,
                 server: Res<AssetServer>,
                 samples: ResMut<Assets<AudioSample>>| {
                    start_waves(event.sample_rate, commands, old, server, samples);
                },
            )
            .add_observer(
                |event: On<StreamRestartEvent>,
                 commands: Commands,
                 old: Query<Entity, With<Waves>>,
                 server: Res<AssetServer>,
                 samples: ResMut<Assets<AudioSample>>| {
                    start_waves(event.current_rate, commands, old, server, samples);
                },
            );
    }
}

fn spawn_bus(mut commands: Commands) {
    commands
        .spawn((
            AmbienceBus(0.0),
            SamplerPool(AmbiencePool),
            PoolSize(1..=1),
            VolumeNode {
                volume: Volume::SILENT,
                ..default()
            },
        ))
        .connect(MainBus);
}

fn start_waves(
    rate: NonZeroU32,
    mut commands: Commands,
    old: Query<Entity, With<Waves>>,
    server: Res<AssetServer>,
    mut samples: ResMut<Assets<AudioSample>>,
) {
    for entity in &old {
        commands.entity(entity).despawn();
    }
    let waves = wav_override("waves", &server).unwrap_or_else(|| {
        let resource = InterleavedResourceF32 {
            data: render_waves(rate.get()),
            channels: NonZeroUsize::MIN,
            sample_rate: Some(rate),
        };
        samples.add(AudioSample::new(resource, rate))
    });
    commands.spawn((Waves, AmbiencePool, SamplePlayer::new(waves).looping()));
}

/// В меню и на паузе волн не слышно. Время игры на паузе стоит, поэтому здесь настоящее.
fn fade_waves(
    time: Res<Time<Real>>,
    state: Res<State<GameState>>,
    biome: Res<CurrentBiome>,
    bus: Single<(&mut AmbienceBus, &mut VolumeNode)>,
) {
    let (mut bus, mut node) = bus.into_inner();
    let is_quiet = matches!(
        state.get(),
        GameState::Menu | GameState::Places | GameState::Paused | GameState::Settings
    );
    let is_heard = biome.0 == Biome::Beach && !is_quiet;
    let target = if is_heard { 1.0 } else { 0.0 };
    if bus.0 == target {
        return;
    }
    let step = time.delta_secs() / FADE_SECONDS;
    bus.0 += (target - bus.0).clamp(-step, step);
    node.volume = Volume::Linear(bus.0 * WAVES_VOLUME);
}

/// Шум прибоя, который можно повторять по кругу: в начале и в конце тишина.
fn render_waves(sample_rate: u32) -> Vec<f32> {
    const SECONDS: f32 = 7.0;
    const PEAK: f32 = 0.25;
    let rate = sample_rate as f32;
    let length = (SECONDS * rate) as usize;
    let mut noise = Noise::new();
    let mut samples: Vec<_> = (0..length)
        .map(|index| {
            let part = index as f32 / (length - 1) as f32;
            // Волна быстро накатывает и медленно отступает.
            let swell = (PI * part.sqrt()).sin().max(0.0).powi(2);
            let high_hz = 500.0 + 1_800.0 * swell;
            noise.next_in_band(120.0, high_hz, rate) * swell
        })
        .collect();
    let loudest = samples.iter().fold(0.0_f32, |max, s| max.max(s.abs()));
    samples.iter_mut().for_each(|s| *s *= PEAK / loudest);
    samples
}

/// Повторяемый шум с двумя простыми фильтрами.
struct Noise {
    seed: u32,
    below_high: f32,
    below_low: f32,
}

impl Noise {
    fn new() -> Self {
        Self {
            seed: 0x9e37_79b9,
            below_high: 0.0,
            below_low: 0.0,
        }
    }

    fn next_in_band(&mut self, low_hz: f32, high_hz: f32, rate: f32) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        let white = self.seed as f32 / u32::MAX as f32 * 2.0 - 1.0;

        let smoothing = |hz: f32| 1.0 - (-2.0 * PI * hz / rate).exp();
        self.below_high += smoothing(high_hz) * (white - self.below_high);
        self.below_low += smoothing(low_hz) * (self.below_high - self.below_low);
        self.below_high - self.below_low
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waves_loop_without_a_click() {
        let samples = render_waves(48_000);
        let peak = samples.iter().fold(0.0_f32, |max, s| max.max(s.abs()));
        assert!((peak - 0.25).abs() < 0.001);
        assert!(samples[0].abs() < 0.001 && samples[samples.len() - 1].abs() < 0.001);
    }
}
