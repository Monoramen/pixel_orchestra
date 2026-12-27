//! Записывает звук в WAV: `cargo run --example render`.
//!
//! `machines.wav` — все машины по очереди, у каждой четыре удара: обычный, тихий, короткий, долгий.
//! `song.wav` — бит, бас, аккорды с LFO и маримба.
//! `ambient.wav` — медленные слои, электропиано и дождь в стереозале.
//! `guitar.wav` — электрогитара: нота от тихой к громкой, чистые аккорды, фраза с хрипом, глушение ладонью.
//! `rhodes.wav` — электропиано: нота от тихой к громкой, потом аккорды с педалью и стереотремоло.

use std::error::Error;
use std::fs;
use std::path::Path;

use synth_engine::ParamId::*;
use synth_engine::ambient::{self, Hall};
use synth_engine::{Destination, Engine, Event, Kit, MachineKind, TimedEvent, TrackKit};

const RATE: u32 = 48_000;
const BPM: f32 = 110.0;

fn main() -> Result<(), Box<dyn Error>> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/render");
    fs::create_dir_all(&folder)?;
    for (name, song) in [
        ("machines", machines()),
        ("song", song()),
        ("rhodes", rhodes()),
        ("guitar", guitar()),
        ("ambient", ambient_demo()),
    ] {
        let (mut left, mut right) = song.render();
        if name == "ambient" {
            Hall::new(RATE as f32).process(&mut left, &mut right, 0.32);
        }
        let peak = left
            .iter()
            .chain(&right)
            .fold(0.0_f32, |max, s| max.max(s.abs()));
        let path = folder.join(format!("{name}.wav"));
        fs::write(&path, wav(&left, &right, RATE))?;
        println!("{}, пик {peak:.2}", path.display());
    }
    Ok(())
}

struct Song {
    kit: Kit,
    events: Vec<(f32, Event)>,
    seconds: f32,
}

impl Song {
    fn note(&mut self, track: u8, key: u8, start: f32, length: f32, velocity: f32) {
        let on = Event::NoteOn {
            track,
            key,
            velocity,
        };
        self.events.push((start, on));
        self.events
            .push((start + length, Event::NoteOff { track, key }));
    }

    fn render(mut self) -> (Vec<f32>, Vec<f32>) {
        // Сортировка сохраняет порядок событий одного момента.
        self.events.sort_by(|a, b| a.0.total_cmp(&b.0));
        let events: Vec<_> = self
            .events
            .iter()
            .map(|(seconds, event)| TimedEvent {
                offset: (seconds * RATE as f32) as u32,
                event: *event,
            })
            .collect();
        let length = (self.seconds * RATE as f32) as usize;
        let (mut left, mut right) = (vec![0.0; length], vec![0.0; length]);
        let mut engine = Engine::new(RATE as f32);
        engine.load_kit(&self.kit);
        engine.process(&events, &mut left, &mut right);
        (left, right)
    }
}

fn ambient_demo() -> Song {
    let kit = Kit {
        master_level: 1.0, // +6 дБ для этой аранжировки.
        ..ambient::kit()
    };
    let bar = 240.0 / kit.tempo;
    let mut song = Song {
        kit,
        events: Vec::new(),
        seconds: 12.0 * bar + 9.0,
    };
    song.note(10, 60, 0.0, 11.5 * bar, 0.72);
    song.note(11, 60, 4.0 * bar, 7.0 * bar, 0.65);
    for (i, (bass, chord, melody)) in [
        (38, [53, 60, 64], [69, 76, 72]),
        (34, [53, 57, 62], [65, 72, 69]),
        (41, [55, 60, 64], [67, 69, 76]),
        (36, [52, 55, 62], [74, 67, 64]),
        (31, [50, 57, 58], [65, 69, 74]),
        (38, [53, 60, 64], [72, 69, 62]),
    ]
    .into_iter()
    .enumerate()
    {
        let t = 2.0 * bar * i as f32;
        song.note(0, bass, t, 1.96 * bar, 0.78);
        for key in chord {
            song.note(if i == 3 { 3 } else { 1 }, key, t, 1.92 * bar, 0.63);
        }
        song.note(if i % 2 == 0 { 2 } else { 4 }, chord[1], t + 0.6, 6.5, 0.54);
        song.note(5, melody[0], t + 1.8, 3.3, 0.64);
        song.note(6, melody[1], t + 3.2, 2.8, 0.53);
        song.note(7 + (i % 3) as u8, melody[2], t + 5.5, 1.5, 0.48);
    }
    song
}

fn machines() -> Song {
    let count = MachineKind::ALL.len() as f32;
    let mut song = Song {
        kit: Kit::default(),
        events: Vec::new(),
        seconds: count * 3.2,
    };
    // Машин больше, чем дорожек, поэтому они сменяют друг друга на одной.
    let track = 0;
    for (index, machine) in MachineKind::ALL.into_iter().enumerate() {
        let start = index as f32 * 3.2;
        song.events.push((start, Event::Machine { track, machine }));
        for (beat, velocity) in [1.0, 0.5, 1.0, 1.0].into_iter().enumerate() {
            let seconds = start + beat as f32 * 0.6;
            song.note(track, 60, seconds, 0.4, velocity);
            // Вторая ручка почти везде — затухание.
            let decay = [None, None, Some(0.15), Some(0.75)][beat];
            if let (Some(value), false) = (decay, machine.is_held()) {
                let param = Knob2;
                let lock = Event::Lock {
                    track,
                    param,
                    value,
                };
                song.events.push((seconds, lock));
            }
        }
    }
    song
}

fn song() -> Song {
    let step = 60.0 / BPM / 4.0;
    let kick = TrackKit::new(MachineKind::KickHard).with(Level, 0.0);
    let snare = TrackKit::new(MachineKind::Snare).with(Level, -5.0);
    let hat = TrackKit::new(MachineKind::Hat)
        .with(Level, -13.0)
        .with(Pan, 0.3)
        .with(Lfo1Dest, 3.0)
        .with(Lfo1Wave, 6.0)
        .with(Lfo1Depth, 0.15);
    let clap = TrackKit::new(MachineKind::Clap)
        .with(Level, -9.0)
        .with(Pan, -0.2);
    let bass = TrackKit::new(MachineKind::DualVco)
        .with(Knob2, 1.0)
        .with(Knob7, 0.5)
        .with(Level, -8.0)
        .with(Drive, 0.3)
        .with(FilterType, 1.0)
        .with(Cutoff, 180.0)
        .with(Resonance, 0.35)
        .with(FilterDepth, 3.5)
        .with(FilterDecay, 0.35);
    // Срез качается с периодом в два такта.
    let pad = TrackKit::new(MachineKind::DualVco)
        .with(Knob4, 14.0)
        .with(Level, -14.0)
        .with(AmpAttack, 0.05)
        .with(AmpRelease, 0.8)
        .with(FilterType, 1.0)
        .with(Cutoff, 900.0)
        .with(Resonance, 0.3)
        .with(Lfo1Mult, 1.0)
        .with(Lfo1Dest, 13.0)
        .with(Lfo1Depth, 0.2);
    let marimba = TrackKit::new(MachineKind::Modal)
        .with(Level, -11.0)
        .with(Pan, 0.25);

    let mut kit = Kit {
        tempo: BPM,
        master_level: Level.info(MachineKind::Chip).to_position(-4.0),
        ..Kit::default()
    };
    kit.tracks[..7].copy_from_slice(&[kick, snare, hat, clap, bass, pad, marimba]);
    let mut song = Song {
        kit,
        events: Vec::new(),
        seconds: 128.0 * step + 3.0,
    };

    let chords = [[57, 60, 64], [53, 57, 60], [48, 55, 64], [55, 59, 62]];
    let melody = [0, 12, 7, 0, 3, 12, 7, 10];
    for index in 0..128 {
        let start = index as f32 * step;
        let place = index % 16;
        let bar = index / 16;
        let chord = chords[bar % 4];
        if [0, 4, 8, 12, 14].contains(&place) {
            song.note(0, 60, start, step, 1.0);
        }
        if place % 8 == 4 {
            song.note(1, 60, start, step, 0.9);
            song.note(3, 60, start, step, 0.7);
        }
        song.note(2, 60, start, step, if place % 4 == 2 { 1.0 } else { 0.6 });
        if [0, 3, 6, 10, 11, 14].contains(&place) {
            let key = chord[0] - 24 + if place == 11 { 12 } else { 0 };
            song.note(4, key, start, step * 0.8, 0.9);
        }
        if place == 0 {
            for key in chord {
                song.note(5, key, start, step * 15.0, 0.8);
            }
        }
        if bar >= 4 && place % 2 == 0 {
            let tone = chord[melody[place / 2] % 3] + 12 + (place as u8 / 8) * 12;
            song.note(
                6,
                tone,
                start,
                step,
                0.6 + if place % 4 == 0 { 0.3 } else { 0.0 },
            );
        }
    }
    song
}

fn guitar() -> Song {
    let clean = TrackKit::new(MachineKind::Guitar).with(AmpRelease, 0.15);
    let mut kit = Kit::default();
    // Чистая с обоими датчиками, хриплая с датчиком у порожка, та же под ладонью.
    kit.tracks[0] = clean;
    kit.tracks[1] = clean.with(Knob4, 0.1).with(Knob6, 0.5);
    kit.tracks[2] = kit.tracks[1].with(Knob7, 0.6);
    let mut song = Song {
        kit,
        events: Vec::new(),
        seconds: 21.0,
    };
    for index in 0..5_u8 {
        let velocity = 0.2 + 0.2 * f32::from(index);
        song.note(0, 52, f32::from(index) * 0.8, 0.7, velocity);
    }
    // Ми минор, до, соль, ре — перебором струн.
    let chords: [&[u8]; 4] = [
        &[40, 47, 52, 55, 59, 64],
        &[48, 52, 55, 60, 64],
        &[43, 47, 50, 55, 59, 67],
        &[50, 57, 62, 66],
    ];
    for (bar, chord) in chords.into_iter().enumerate() {
        for (index, key) in chord.iter().enumerate() {
            let start = 4.5 + bar as f32 * 2.0 + index as f32 * 0.018;
            song.note(0, *key, start, 1.85, 0.8);
        }
    }
    let lick = [64, 67, 69, 67, 64, 62, 64, 57, 60, 62, 64, 64];
    for (index, key) in lick.into_iter().enumerate() {
        song.note(1, key, 13.0 + index as f32 * 0.25, 0.23, 0.9);
    }
    for index in 0..12_u8 {
        let key = [40, 40, 52, 40][usize::from(index % 4)];
        song.note(2, key, 16.5 + f32::from(index) * 0.18, 0.16, 0.9);
    }
    song
}

fn rhodes() -> Song {
    let to_pan = Destination::ALL
        .iter()
        .position(|place| *place == Destination::Param(Pan))
        .expect("LFO умеет крутить панораму");
    // Звук ходит между колонками шесть раз за такт.
    let piano = TrackKit::new(MachineKind::Rhodes)
        .with(Level, -3.0)
        .with(Lfo1Speed, 48.0)
        .with(Lfo1Mult, 4.0)
        .with(Lfo1Dest, to_pan as f32)
        .with(Lfo1Depth, 0.25);
    let mut kit = Kit {
        tempo: 80.0,
        ..Kit::default()
    };
    kit.tracks[0] = piano;
    let mut song = Song {
        kit,
        events: Vec::new(),
        seconds: 23.0,
    };
    for index in 0..5_u8 {
        let velocity = 0.2 + 0.2 * f32::from(index);
        song.note(0, 60, f32::from(index) * 0.8, 0.6, velocity);
    }
    // Ре минор 9, соль 13, до мажор 9, ля 7 с пониженной 13.
    let chords = [
        [38, 53, 57, 60, 64],
        [43, 53, 57, 59, 64],
        [36, 52, 55, 59, 62],
        [45, 55, 61, 65, 71],
    ];
    let track = 0;
    for (bar, chord) in chords.into_iter().enumerate() {
        let start = 5.0 + bar as f32 * 3.0;
        song.events
            .push((start - 0.02, Event::Pedal { track, down: false }));
        song.events
            .push((start + 0.1, Event::Pedal { track, down: true }));
        for (index, key) in chord.into_iter().enumerate() {
            song.note(track, key, start + index as f32 * 0.012, 0.5, 0.75);
        }
        // Ответ верхним голосом.
        for (index, key) in [chord[4] + 12, chord[3] + 12, chord[4] + 7]
            .into_iter()
            .enumerate()
        {
            let velocity = [0.95, 0.6, 0.75][index];
            song.note(
                track,
                key,
                start + 1.125 + index as f32 * 0.375,
                0.3,
                velocity,
            );
        }
    }
    song.events
        .push((21.5, Event::Pedal { track, down: false }));
    song
}

/// Стерео, 16 бит.
fn wav(left: &[f32], right: &[f32], rate: u32) -> Vec<u8> {
    let data_size = left.len() as u32 * 4;
    let mut file = Vec::with_capacity(44 + data_size as usize);
    file.extend(b"RIFF");
    file.extend((36 + data_size).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16_u32.to_le_bytes());
    file.extend(1_u16.to_le_bytes());
    file.extend(2_u16.to_le_bytes());
    file.extend(rate.to_le_bytes());
    file.extend((rate * 4).to_le_bytes());
    file.extend(4_u16.to_le_bytes());
    file.extend(16_u16.to_le_bytes());
    file.extend(b"data");
    file.extend(data_size.to_le_bytes());
    for sample in left.iter().zip(right).flat_map(|(l, r)| [l, r]) {
        let value = (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16;
        file.extend(value.to_le_bytes());
    }
    file
}
