//! Звуковой поток: обычный, вместе с другими программами, или быстрый (`exclusive`).
//! Заменяет `CpalPlatformPlugin` из `bevy_seedling`: тот умеет только обычный.

use std::{cell::RefCell, mem::ManuallyDrop, num::NonZeroU32};

use bevy::prelude::*;
use bevy_seedling::{
    context::{
        AudioContext, PreStreamRestartEvent, SampleRate, StreamRestartEvent, StreamStartEvent,
    },
    firewheel::{
        FirewheelContext,
        cpal::{CpalConfig, CpalStream, DeviceId, IoStreamError, cpal::ErrorKind},
    },
    prelude::{SeedlingStartupSystems, SeedlingSystems},
};

use super::Output;
#[cfg(windows)]
use super::exclusive::Exclusive;

/// Самый большой блок, который движок считает за раз. У всех потоков он один: `firewheel` падает,
/// если при смене устройства он стал другим. Столько же берёт `cpal`, когда размер не просят.
const BLOCK: NonZeroU32 = NonZeroU32::new(1024).unwrap();

thread_local! {
    /// Звуковой контекст живёт в своём потоке, и всё, что ему принадлежит, лежит там же.
    /// Само оно не закрывается, это делает `close`: пока Windows завершает поток, ждать в нём другой
    /// поток нельзя, программа зависла бы при выходе.
    static STREAM: RefCell<ManuallyDrop<Option<Stream>>> =
        const { RefCell::new(ManuallyDrop::new(None)) };
}

enum Stream {
    Shared(Box<CpalStream>),
    #[cfg(windows)]
    Exclusive(Exclusive),
}

impl Stream {
    fn shared(context: &mut FirewheelContext, device: Option<DeviceId>) -> Result<Self, String> {
        let mut config = CpalConfig::default();
        // Размер блока решает само устройство: так задержка наименьшая.
        config.output.desired_block_frames = None;
        config.output.device_id = device;
        let stream = CpalStream::new(context, config).map_err(|error| error.to_string())?;
        let block = stream.info().max_block_frames;
        debug_assert_eq!(block, BLOCK);
        Ok(Self::Shared(Box::new(stream)))
    }

    #[cfg(windows)]
    fn exclusive(context: &mut FirewheelContext, device: Option<DeviceId>) -> Result<Self, String> {
        let id = device.map(|device| device.id().to_owned());
        Exclusive::open(context, id, BLOCK).map(Self::Exclusive)
    }

    #[cfg(not(windows))]
    fn exclusive(_: &mut FirewheelContext, _: Option<DeviceId>) -> Result<Self, String> {
        Err("быстрый режим есть только в Windows".into())
    }

    fn rate(&self) -> NonZeroU32 {
        match self {
            Self::Shared(stream) => stream.info().sample_rate,
            #[cfg(windows)]
            Self::Exclusive(stream) => stream.rate(),
        }
    }

    /// Звук больше не идёт, поток надо открыть заново.
    fn is_lost(&mut self) -> bool {
        match self {
            Self::Shared(stream) => {
                let mut is_lost = false;
                for error in stream.poll_status() {
                    let IoStreamError::Output(error) = error else {
                        continue;
                    };
                    match error.kind() {
                        ErrorKind::DeviceChanged => {}
                        ErrorKind::StreamInvalidated
                        | ErrorKind::DeviceNotAvailable
                        | ErrorKind::DeviceBusy
                        | ErrorKind::HostUnavailable => is_lost = true,
                        _ => warn!("Звуковое устройство: {error}"),
                    }
                }
                is_lost
            }
            #[cfg(windows)]
            Self::Exclusive(stream) => !stream.is_running(),
        }
    }
}

/// Что попробовать открыть.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    /// `None` — устройство, выбранное в системе.
    pub device: Option<DeviceId>,
    pub is_exclusive: bool,
}

/// Закрывает прежний поток и открывает первый из `choices`, какой выйдет. Возвращает его номер.
fn reopen(context: &mut AudioContext, choices: Vec<Choice>) -> Option<(usize, NonZeroU32)> {
    context.with(move |context| {
        STREAM.with_borrow_mut(|place| {
            // Два потока сразу движок не кормят.
            **place = None;
            for (index, choice) in choices.into_iter().enumerate() {
                let open = if choice.is_exclusive {
                    Stream::exclusive
                } else {
                    Stream::shared
                };
                match open(context, choice.device.clone()) {
                    Ok(stream) => {
                        let rate = stream.rate();
                        **place = Some(stream);
                        return Some((index, rate));
                    }
                    Err(error) => warn!("Не открылось {choice:?}: {error}"),
                }
            }
            None
        })
    })
}

pub struct StreamPlugin;

impl Plugin for StreamPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            PostStartup,
            start.in_set(SeedlingStartupSystems::StreamInitialization),
        )
        .add_systems(
            PostUpdate,
            (warn_of_restart, restart)
                .chain()
                .run_if(|output: Res<Output>| output.is_asked()),
        )
        .add_systems(
            Last,
            (watch, close.run_if(on_message::<AppExit>))
                .chain()
                .in_set(SeedlingSystems::PollStream),
        );
    }
}

fn start(mut context: ResMut<AudioContext>, mut commands: Commands) -> Result {
    let usual = Choice {
        device: None,
        is_exclusive: false,
    };
    let (_, rate) = reopen(&mut context, vec![usual]).ok_or("нет звукового устройства")?;
    commands.insert_resource(SampleRate::new(rate));
    commands.trigger(StreamStartEvent { sample_rate: rate });
    Ok(())
}

fn warn_of_restart(mut commands: Commands) {
    commands.trigger(PreStreamRestartEvent);
}

fn restart(
    mut context: ResMut<AudioContext>,
    mut output: ResMut<Output>,
    sample_rate: Res<SampleRate>,
    mut commands: Commands,
) {
    let choices = output.take_choices();
    let opened = reopen(&mut context, choices.clone());
    output.opened(opened.map(|(index, _)| choices[index].clone()));
    let Some((_, current_rate)) = opened else {
        return;
    };
    let previous_rate = sample_rate.get();
    sample_rate.set(current_rate);
    commands.trigger(StreamRestartEvent {
        previous_rate,
        current_rate,
    });
}

fn close(mut context: ResMut<AudioContext>) {
    context.with(|_| STREAM.with_borrow_mut(|stream| **stream = None));
}

/// Устройство отключили или его занял другой: звук переходит туда, где он возможен.
fn watch(mut context: ResMut<AudioContext>, mut output: ResMut<Output>) {
    let is_lost = context
        .with(|_| STREAM.with_borrow_mut(|stream| stream.as_mut().is_some_and(Stream::is_lost)));
    if is_lost {
        warn!("Звуковое устройство пропало");
        output.ask_again();
    }
}
