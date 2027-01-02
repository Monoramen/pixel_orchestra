//! Замер звуковых устройств: как часто они просят звук и сколько он идёт до колонок.
//! Окна нет, вместо звука тишина.
//!
//!     cargo run --example sound_delay

use std::time::{Duration, Instant};

use bevy_seedling::firewheel::cpal::cpal;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

fn main() {
    let host = cpal::default_host();
    let usual = host.default_output_device().and_then(|one| one.id().ok());
    for device in host.output_devices().expect("нет звуковых устройств") {
        let name = device
            .description()
            .map_or("без имени".into(), |about| format!("{about:?}"));
        let mark = if device.id().ok() == usual {
            " (выбрано в системе)"
        } else {
            ""
        };
        println!("{name}{mark}");
        measure(&device);
    }
}

fn measure(device: &cpal::Device) {
    let Ok(config) = device.default_output_config() else {
        return println!("  нет настроек");
    };
    let (sender, receiver) = std::sync::mpsc::channel();
    let channels = usize::from(config.channels());
    let stream = device.build_output_stream(
        config.config(),
        move |output: &mut [f32], info: &cpal::OutputCallbackInfo| {
            output.fill(0.0);
            let times = info.timestamp();
            let delay = times.playback.duration_since(times.callback);
            sender
                .send((Instant::now(), output.len() / channels, delay))
                .ok();
        },
        |error| eprintln!("{error}"),
        Some(Duration::from_secs(5)),
    );
    let Ok(stream) = stream else {
        return println!("  не открылось");
    };
    if stream.play().is_err() {
        return println!("  не играет");
    }
    std::thread::sleep(Duration::from_secs(2));
    drop(stream);
    let calls: Vec<_> = receiver.iter().skip(20).collect();
    if calls.len() < 2 {
        return println!("  звука не просит");
    }
    let gaps = calls.windows(2).map(|pair| pair[1].0 - pair[0].0);
    let mean = gaps.sum::<Duration>().as_secs_f64() / (calls.len() - 1) as f64;
    let delay = calls
        .iter()
        .map(|call| call.2)
        .sum::<Duration>()
        .as_secs_f64();
    println!(
        "  просит по {} сэмплов каждые {:.1} мс, до колонок {:.1} мс",
        calls[0].1,
        mean * 1000.0,
        delay / calls.len() as f64 * 1000.0
    );
}
