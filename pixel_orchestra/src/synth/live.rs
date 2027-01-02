//! Живой синтезатор: движок `synth_engine` внутри звукового графа.

use std::sync::{
    Arc,
    atomic::{AtomicU32, AtomicUsize, Ordering},
};

use super::Delay;
use bevy::{ecs::system::SystemParam, prelude::*};
use bevy_seedling::{
    context::AudioContext,
    firewheel::{
        ClearScheduledEventsType, StreamInfo,
        channel_config::{ChannelConfig, ChannelCount},
        clock::EventInstant,
        event::{NodeEventType, ProcEvents},
        node::{
            AudioNode, AudioNodeInfo, AudioNodeProcessor, ConstructProcessorContext, EmptyConfig,
            NodeError, ProcBuffers, ProcExtra, ProcInfo, ProcStreamCtx, ProcessStatus,
        },
    },
    node::FirewheelNode,
    prelude::*,
};
use synth_engine::{
    Engine, Event, Kit, TimedEvent,
    ambient::{Hall, Sends},
};

/// Сколько последних точек волны помнит экран прибора.
pub const SCOPE_POINTS: usize = 96;
/// Точек в секунду: на экране помещается около 50 мс звука.
const SCOPE_HZ: f32 = 2_000.0;

/// Последние точки волны. Звуковой поток пишет, экран читает, никто никого не ждёт.
#[derive(Resource, Clone, Default)]
pub struct Scope(Arc<ScopeData>);

struct ScopeData {
    points: [AtomicU32; SCOPE_POINTS],
    next: AtomicUsize,
}

impl Default for ScopeData {
    fn default() -> Self {
        Self {
            points: std::array::from_fn(|_| AtomicU32::new(0)),
            next: AtomicUsize::new(0),
        }
    }
}

impl Scope {
    fn push(&self, value: f32) {
        let index = self.0.next.load(Ordering::Relaxed);
        self.0.points[index].store(value.to_bits(), Ordering::Relaxed);
        self.0
            .next
            .store((index + 1) % SCOPE_POINTS, Ordering::Release);
    }

    /// От старых точек к новым.
    pub fn read(&self) -> [f32; SCOPE_POINTS] {
        let next = self.0.next.load(Ordering::Acquire);
        std::array::from_fn(|index| {
            let point = &self.0.points[(next + index) % SCOPE_POINTS];
            f32::from_bits(point.load(Ordering::Relaxed))
        })
    }
}

/// Узел с движком.
#[derive(Component, Clone)]
pub struct SynthNode {
    /// Набор, с которым движок начинает. Дальше его меняют события.
    pub kit: Kit,
    pub scope: Scope,
    pub delay: Delay,
    pub ambient: bool,
    /// Есть только там, где нужны дилей и шиммер.
    pub sends: Option<Sends>,
}

impl AudioNode for SynthNode {
    type Configuration = EmptyConfig;

    fn info(&self, _: &EmptyConfig) -> Result<AudioNodeInfo, NodeError> {
        Ok(AudioNodeInfo::new()
            .debug_name("synth")
            .channel_config(ChannelConfig {
                num_inputs: ChannelCount::ZERO,
                num_outputs: ChannelCount::STEREO,
            }))
    }

    fn construct_processor(
        &self,
        _: &EmptyConfig,
        context: ConstructProcessorContext,
    ) -> Result<impl AudioNodeProcessor, NodeError> {
        let rate = context.stream_info.sample_rate.get() as f32;
        Ok(SynthProcessor {
            engine: engine(rate, &self.kit, self.sends),
            sends: self.sends,
            hall: self.ambient.then(|| Hall::new(rate)),
            kit: self.kit,
            scope: self.scope.clone(),
            delay: self.delay.clone(),
            scope_step: SCOPE_HZ / rate,
            scope_position: 0.0,
            loudest: 0.0,
        })
    }
}

fn engine(rate: f32, kit: &Kit, sends: Option<Sends>) -> Engine {
    let mut engine = match sends {
        Some(sends) => Engine::with_ambience(rate, sends),
        None => Engine::new(rate),
    };
    engine.load_kit(kit);
    engine
}

struct SynthProcessor {
    engine: Engine,
    sends: Option<Sends>,
    hall: Option<Hall>,
    /// Нынешние положения ручек: понадобятся, если сменится звуковое устройство.
    kit: Kit,
    scope: Scope,
    delay: Delay,
    scope_step: f32,
    scope_position: f32,
    /// Самый громкий сэмпл с последней точки экрана: так видны и короткие щелчки.
    loudest: f32,
}

impl SynthProcessor {
    /// Повторяет изменения настроек в наборе.
    fn remember(&mut self, event: Event) {
        let tracks = &mut self.kit.tracks;
        match event {
            Event::Param {
                track,
                param,
                value,
            } => {
                if let Some(track) = tracks.get_mut(usize::from(track)) {
                    track.params[param.index()] = value;
                }
            }
            Event::Machine { track, machine } => {
                if let Some(track) = tracks.get_mut(usize::from(track)) {
                    track.set_machine(machine);
                }
            }
            Event::Tempo { bpm } => self.kit.tempo = bpm,
            _ => {}
        }
    }

    fn draw_scope(&mut self, samples: &[f32]) {
        for sample in samples {
            if sample.abs() > self.loudest.abs() {
                self.loudest = *sample;
            }
            self.scope_position += self.scope_step;
            if self.scope_position >= 1.0 {
                self.scope_position -= 1.0;
                self.scope.push(self.loudest);
                self.loudest = 0.0;
            }
        }
    }
}

impl AudioNodeProcessor for SynthProcessor {
    /// Firewheel делит блок в момент события, поэтому смещение всегда нулевое.
    fn events(&mut self, _: &ProcInfo, events: &mut ProcEvents, _: &mut ProcExtra) {
        for event in events.drain() {
            let Some(&event) = event.downcast_ref::<Event>() else {
                continue;
            };
            self.remember(event);
            let now = TimedEvent { offset: 0, event };
            self.engine.process(&[now], &mut [], &mut []);
        }
    }

    fn process(
        &mut self,
        info: &ProcInfo,
        buffers: ProcBuffers,
        _: &mut ProcExtra,
    ) -> ProcessStatus {
        let [left, right] = buffers.outputs else {
            return ProcessStatus::ClearAllOutputs;
        };
        let (left, right) = (&mut left[..info.frames], &mut right[..info.frames]);
        self.engine.process(&[], left, right);
        if let Some(hall) = &mut self.hall {
            hall.process(left, right, 0.3);
        }
        self.draw_scope(left);
        if let Some(delay) = info.process_to_playback_delay {
            self.delay.measured(delay.as_secs_f32());
        }
        ProcessStatus::OutputsModified
    }

    /// Вызывается не в звуковом потоке, поэтому здесь можно создать движок заново.
    fn new_stream(&mut self, stream: &StreamInfo, _: &mut ProcStreamCtx) {
        let rate = stream.sample_rate.get() as f32;
        self.engine = engine(rate, &self.kit, self.sends);
        if self.hall.is_some() {
            self.hall = Some(Hall::new(rate));
        }
        self.scope_step = SCOPE_HZ / rate;
        self.delay.forget();
    }
}

/// Отправка событий движку. Пока нет звукового устройства, события пропадают.
#[derive(SystemParam)]
pub struct LiveSynth<'w, 's> {
    context: Option<ResMut<'w, AudioContext>>,
    node: Query<'w, 's, &'static FirewheelNode, With<SynthNode>>,
}

impl LiveSynth<'_, '_> {
    /// Узел уже в звуковом графе, и события дойдут.
    pub fn is_ready(&self) -> bool {
        self.context.is_some() && self.node.single().is_ok()
    }

    /// `None` вместо времени — сыграть сразу, иначе в точный момент аудиочасов, в секундах.
    ///
    /// `forget` сначала отменяет всё, что отправлено раньше и ещё не прозвучало.
    ///
    /// `urgent` отдаёт события звуковому потоку сразу, иначе это сделает `bevy_seedling` в конце кадра.
    ///
    /// Вызывать один раз за кадр со всеми событиями: каждый вызов ждёт звуковой контекст.
    /// Второй вызов позволен только нотам, сыгранным вживую.
    pub fn send(&mut self, forget: bool, urgent: bool, events: Vec<(Option<f64>, Event)>) {
        let (Some(context), Ok(node)) = (&mut self.context, self.node.single()) else {
            return;
        };
        if events.is_empty() {
            return;
        }
        let node = node.0;
        context.with(move |context| {
            if forget {
                context.cancel_scheduled_events_for(node, ClearScheduledEventsType::All);
            }
            for (seconds, event) in events {
                let time =
                    seconds.map(|seconds| EventInstant::AtClockSeconds(InstantSeconds(seconds)));
                context.schedule_event_for(node, NodeEventType::custom(event), time);
            }
            if urgent && let Err(error) = context.update() {
                warn!("Нота подождёт конца кадра: {error}");
            }
        });
    }
}
