//! Проверка ритма насквозь: от расчёта шагов до готовых сэмплов на главной шине.

use std::{
    num::{NonZeroU32, NonZeroUsize},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use bevy_seedling::{
    SeedlingCorePlugin,
    firewheel::sample_resource::InterleavedResourceF32,
    firewheel::{
        channel_config::{ChannelConfig, ChannelCount},
        event::ProcEvents,
        node::{
            AudioNode, AudioNodeInfo, AudioNodeProcessor, ConstructProcessorContext, EmptyConfig,
            NodeError, ProcBuffers, ProcExtra, ProcInfo, ProcessStatus,
        },
    },
    platform::mock::MockBackendPlugin,
};

use synth_engine::{BASE_KEY, MachineKind, ParamId, TrackKit};

use super::*;
use crate::sequencer::{Transport, step_seconds};
use live::LiveSynth;

const RATE: f64 = 48_000.0;

/// Начало и конец каждого звука в сэмплах.
type Spans = Arc<Mutex<Vec<(i64, i64)>>>;

/// Узел, который записывает, когда было слышно звук.
#[derive(Component, Clone)]
struct Probe(Spans);

struct ProbeProcessor {
    spans: Spans,
    last_loud: i64,
}

impl AudioNode for Probe {
    type Configuration = EmptyConfig;

    fn info(&self, _: &EmptyConfig) -> Result<AudioNodeInfo, NodeError> {
        Ok(AudioNodeInfo::new().channel_config(ChannelConfig {
            num_inputs: ChannelCount::STEREO,
            num_outputs: ChannelCount::STEREO,
        }))
    }

    fn construct_processor(
        &self,
        _: &EmptyConfig,
        _: ConstructProcessorContext,
    ) -> Result<impl AudioNodeProcessor, NodeError> {
        Ok(ProbeProcessor {
            spans: self.0.clone(),
            last_loud: i64::MIN / 2,
        })
    }
}

impl AudioNodeProcessor for ProbeProcessor {
    fn events(&mut self, _: &ProcInfo, _: &mut ProcEvents, _: &mut ProcExtra) {}

    fn process(
        &mut self,
        info: &ProcInfo,
        buffers: ProcBuffers,
        _: &mut ProcExtra,
    ) -> ProcessStatus {
        let mut spans = self.spans.lock().unwrap();
        for (index, sample) in buffers.inputs[0][..info.frames].iter().enumerate() {
            if sample.abs() > 1e-6 {
                let at = info.clock_samples.0 + index as i64;
                // Звуки в тестах не длиннее 0,1 с, внутри них тишины дольше 10 мс нет.
                if at - self.last_loud > 480 {
                    spans.push((at, at));
                } else if let Some(span) = spans.last_mut() {
                    span.1 = at;
                }
                self.last_loud = at;
            }
        }
        ProcessStatus::ClearAllOutputs
    }
}

#[derive(Resource, Default)]
struct Song(Transport, Vec<f64>);

/// Появлялась ли волна на экране прибора.
#[derive(Resource, Default)]
struct WaveSeen(bool);

fn watch_scope(scope: Res<Scope>, mut seen: ResMut<WaveSeen>) {
    seen.0 |= scope.read().iter().any(|point| *point != 0.0);
}

/// Ставит звук банка на все шаги через общую очередь, как это делает песня.
fn play_steps(
    mut song: ResMut<Song>,
    clock: Res<Time<Audio>>,
    synth: LiveSynth,
    mut sounds: ResMut<Sounds>,
) {
    // Узел попадает в граф не в первом кадре, до этого ноты некому играть.
    if !synth.is_ready() {
        return;
    }
    let now = clock.now().0;
    if !song.0.is_playing() {
        song.0.start(now);
    }
    sounds.set_kit(0, &short_noise());
    for step in song.0.advance(now) {
        song.1.push(step.seconds);
        sounds.note_on(0, 0, BASE_KEY, 1.0, When::At(step.seconds));
    }
}

/// Короткий шум без пауз внутри.
fn short_noise() -> TrackKit {
    TrackKit::new(MachineKind::Chip)
        .with(ParamId::Knob1, 2_000.0)
        .with(ParamId::Knob2, 0.05)
        .with(ParamId::Knob6, 1.0)
        .with(ParamId::Knob8, 0.0)
}

/// То же вместо WAV-файла.
fn use_sample(mut samples: ResMut<Assets<AudioSample>>, mut sounds: ResMut<Sounds>) {
    let rate = NonZeroU32::new(RATE as u32).unwrap();
    let data = (0..2_400).map(|index| if index % 7 < 3 { 0.3 } else { -0.3 });
    let resource = InterleavedResourceF32 {
        data: data.collect(),
        channels: NonZeroUsize::MIN,
        sample_rate: Some(rate),
    };
    let sample = samples.add(AudioSample::new(resource, rate));
    // Открытие устройства ищет свои WAV и сбросило бы сэмпл, поставленный раньше.
    sounds.samples[0].get_or_insert(sample);
}

#[test]
fn samples_reach_the_output_exactly_on_the_beat() {
    drop(check_rhythm(|app| {
        app.add_systems(Update, (use_sample, play_steps).chain());
    }));
}

#[test]
fn live_synth_plays_exactly_on_the_beat() {
    let app = check_rhythm(|app| {
        app.init_resource::<WaveSeen>()
            .add_systems(Update, (play_steps, watch_scope));
    });
    assert!(app.world().resource::<WaveSeen>().0, "экран пуст");
}

/// Что ребёнок делает в тесте паузы и когда, в секундах от первой ноты.
#[derive(Resource, Default)]
struct PauseScript {
    started: Option<f64>,
    paused: bool,
    resumed: bool,
}

const PAUSE_AT: f64 = 0.5;
const RESUME_AT: f64 = 1.0;
const LONG_NOTE: f64 = 1.5;

/// Долгая нота, посреди неё пауза, а потом такая же нота ещё раз.
fn hold_pause_and_hold_again(
    clock: Res<Time<Audio>>,
    synth: LiveSynth,
    mut script: ResMut<PauseScript>,
    mut sounds: ResMut<Sounds>,
) {
    if !synth.is_ready() {
        return;
    }
    let now = clock.now().0;
    let hold = |sounds: &mut Sounds| {
        sounds.note_on(0, 0, BASE_KEY, 1.0, When::Now);
        sounds.note_off(0, BASE_KEY, When::At(now + LONG_NOTE));
    };
    let Some(started) = script.started else {
        script.started = Some(now);
        sounds.set_kit(0, &TrackKit::new(MachineKind::DualVco));
        hold(&mut sounds);
        return;
    };
    if !script.paused && now - started > PAUSE_AT {
        script.paused = true;
        sounds.hush();
    }
    if !script.resumed && now - started > RESUME_AT {
        script.resumed = true;
        hold(&mut sounds);
    }
}

#[test]
fn pause_silences_a_long_note_and_does_not_cut_the_next_one() {
    let (_, spans) = listen(|app| {
        app.init_resource::<PauseScript>()
            .add_systems(Update, hold_pause_and_hold_again);
    });
    let seconds: Vec<_> = spans
        .iter()
        .map(|(from, to)| (to - from) as f64 / RATE)
        .collect();
    let [first, second] = seconds[..] else {
        panic!("звуков должно быть два: {seconds:?}");
    };
    assert!(first < PAUSE_AT + 0.3, "нота звучит на паузе: {first}");
    assert!(second > LONG_NOTE - 0.1, "нота оборвалась: {second}");
}

/// Прогоняет четыре секунды звука. Возвращает, когда он был слышен.
fn listen(add_song: impl FnOnce(&mut App)) -> (App, Vec<(i64, i64)>) {
    let spans = Spans::default();
    let probe = Probe(spans.clone());
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        AssetPlugin::default(),
        TransformPlugin,
        SeedlingCorePlugin,
        MockBackendPlugin,
        NotesPlugin,
    ))
    .insert_resource(AudioGraphTemplate::Empty)
    .init_resource::<Song>()
    .register_simple_node::<Probe>()
    .add_systems(PreStartup, move |mut commands: Commands| {
        commands
            .spawn((MainBus, VolumeNode::default()))
            .chain_node(probe.clone())
            .connect(AudioGraphOutput);
    });
    add_song(&mut app);
    app.finish();
    app.cleanup();

    // Кадры нарочно неровные: ритм не должен от них зависеть.
    let started = Instant::now();
    let mut frame = 0;
    while started.elapsed() < Duration::from_secs(4) {
        app.update();
        std::thread::sleep(Duration::from_millis([5, 16, 33, 9][frame % 4]));
        frame += 1;
    }

    let spans = spans.lock().unwrap().clone();
    (app, spans)
}

fn check_rhythm(add_song: impl FnOnce(&mut App)) -> App {
    let (app, spans) = listen(add_song);
    let onsets: Vec<_> = spans.into_iter().map(|(from, _)| from).collect();
    let planned = &app.world().resource::<Song>().1;
    assert!(onsets.len() >= 15, "нот слышно: {}", onsets.len());
    assert!(planned.len() - onsets.len() <= 1, "потерялись ноты");
    let step = step_seconds(90) * RATE;
    for pair in onsets.windows(2) {
        let gap = (pair[1] - pair[0]) as f64;
        assert!((gap - step).abs() <= 2.0, "{gap} вместо {step}: {onsets:?}");
    }
    let shift = onsets[0] as f64 - planned[0] * RATE;
    assert!(shift.abs() < 200.0, "первая нота сдвинута на {shift}");
    app
}
