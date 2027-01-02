//! Замер скорости: `cargo run --release --example speed`. Цель — не больше 10 % одного ядра.

use std::hint::black_box;
use std::time::Instant;

use synth_engine::ambient::Sends;
use synth_engine::{Engine, Event, Kit, MachineKind, ParamId, TRACKS, TimedEvent, TrackKit};

const RATE: usize = 48_000;
const BLOCK: usize = 512;
const SECONDS: usize = 20;

fn main() {
    // Худший случай волновых таблиц: все голоса движка, в каждом 14 копий.
    let wide = TrackKit::new(MachineKind::Wavetable).with(ParamId::Knob3, 13.0);
    let kit = Kit {
        tracks: [wide; TRACKS],
        ..Kit::default()
    };
    let mut engine = Engine::new(RATE as f32);
    engine.load_kit(&kit);
    let chords: Vec<_> = (0..24)
        .map(|index| TimedEvent {
            offset: 0,
            event: Event::NoteOn {
                track: index % 4,
                key: 40 + index,
                velocity: 1.0,
            },
        })
        .collect();
    run("24 голоса по 14 копий", engine, &chords);
    for machine in MachineKind::ALL {
        let name = format!("{TRACKS} × {machine:?}");
        measure(&name, [machine; TRACKS], 1);
    }
    let all = std::array::from_fn(|track| MachineKind::ALL[track % MachineKind::ALL.len()]);
    measure("все машины сразу", all, 1);
    let silent = Engine::with_ambience(RATE as f32, Sends::default());
    run("шиммер без нот", silent, &[]);
    // Аккорды на каждой дорожке упираются в предел голосов.
    measure("аккорды", [MachineKind::DualVco; TRACKS], 4);
}

/// Около шести ударов в секунду на каждой дорожке, LFO крутит срез, тишины нет.
fn measure(name: &str, machines: [MachineKind; TRACKS], notes: usize) {
    let tracks = machines.map(|machine| {
        TrackKit::new(machine)
            .with(ParamId::Cutoff, 2_000.0)
            .with(ParamId::Drive, 0.3)
            .with(ParamId::Lfo1Dest, 13.0)
            .with(ParamId::Lfo1Depth, 0.3)
    });
    let kit = Kit {
        tracks,
        ..Kit::default()
    };
    let mut engine = Engine::new(RATE as f32);
    engine.load_kit(&kit);
    let hits: Vec<_> = (0..TRACKS * notes)
        .map(|index| TimedEvent {
            offset: index as u32,
            event: Event::NoteOn {
                track: (index % TRACKS) as u8,
                key: 48 + (index / TRACKS * 4) as u8,
                velocity: 1.0,
            },
        })
        .collect();
    run(name, engine, &hits);
}

fn run(name: &str, mut engine: Engine, hits: &[TimedEvent]) {
    let (mut left, mut right) = ([0.0; BLOCK], [0.0; BLOCK]);

    let start = Instant::now();
    for block in 0..RATE * SECONDS / BLOCK {
        let events: &[TimedEvent] = if block % 16 == 0 { hits } else { &[] };
        engine.process(events, &mut left, &mut right);
        black_box((&left, &right));
    }
    let share = start.elapsed().as_secs_f64() / SECONDS as f64 * 100.0;
    println!("{name}: {share:.2} % одного ядра");
}
