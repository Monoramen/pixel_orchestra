use std::{f64::consts::TAU, fs, path::Path};

use synth_engine::{Destination, Engine, Event, Kit, TimedEvent};

use super::*;
use crate::synth::{Foley, MASTER_VOLUME, Storm};

const RATE: usize = 48_000;

/// Эталон дорожки: громкость в LUFS, клавиши без сдвига, сколько секунд держать.
fn reference(track: Track) -> (f64, &'static [u8], f64) {
    match track {
        Track::Kick => (-14.7, &[BASE_KEY], 0.15),
        Track::Snare => (-19.5, &[BASE_KEY], 0.15),
        Track::Hat => (-31.1, &[BASE_KEY], 0.15),
        Track::Bass => (-20.7, &[36], 0.15),
        Track::Lead => (-18.8, &[60], 0.15),
        Track::Pad => (-21.7, &[60, 64, 67], 0.6),
    }
}

fn is_tonal(track: Track) -> bool {
    matches!(track, Track::Bass | Track::Lead | Track::Pad)
}

/// Аккорд: клавиши до сдвига, начало и длина в секундах, сила.
pub(crate) struct Note<'a> {
    pub keys: &'a [u8],
    pub start: f64,
    pub length: f64,
    pub velocity: f32,
}

pub(crate) fn render(kit: TrackKit, shift: i8, notes: &[Note], seconds: f64) -> [Vec<f32>; 2] {
    let offset = |seconds: f64| (seconds * RATE as f64) as u32;
    let mut events = Vec::new();
    for note in notes {
        for key in note.keys {
            let key = key.strict_add_signed(shift);
            events.push(TimedEvent {
                offset: offset(note.start),
                event: Event::NoteOn {
                    track: 0,
                    key,
                    velocity: note.velocity,
                },
            });
            events.push(TimedEvent {
                offset: offset(note.start + note.length),
                event: Event::NoteOff { track: 0, key },
            });
        }
    }
    events.sort_by_key(|event| event.offset);

    let mut set = Kit::default();
    set.tracks[0] = kit;
    let mut engine = Engine::new(RATE as f32);
    engine.load_kit(&set);
    let length = offset(seconds) as usize;
    let (mut left, mut right) = (vec![0.0; length], vec![0.0; length]);
    engine.process(&events, &mut left, &mut right);
    [left, right]
}

/// Одна нота полной силы, как в таблице образцов.
fn play_reference(preset: &Preset, seconds: f64) -> [Vec<f32>; 2] {
    let (_, keys, length) = reference(preset.track);
    let note = Note {
        keys,
        start: 0.0,
        length,
        velocity: 1.0,
    };
    render(preset.kit(), preset.shift, &[note], seconds)
}

/// Фильтр второго порядка: `b` — вход, `a` — обратная связь.
fn filter(samples: &[f64], b: [f64; 3], a: [f64; 2]) -> Vec<f64> {
    let (mut x, mut y) = ([0.0; 2], [0.0; 2]);
    samples
        .iter()
        .map(|&input| {
            let output = b[0] * input + b[1] * x[0] + b[2] * x[1] - a[0] * y[0] - a[1] * y[1];
            x = [input, x[0]];
            y = [output, y[0]];
            output
        })
        .collect()
}

/// Самое громкое окно 400 мс в LUFS: K-взвешивание по BS.1770 для 48 кГц.
pub(crate) fn loudness(channels: &[Vec<f32>; 2]) -> f64 {
    let weighted = channels.each_ref().map(|channel| {
        let samples: Vec<_> = channel.iter().copied().map(f64::from).collect();
        let shelf = filter(
            &samples,
            [1.53512485958697, -2.69169618940638, 1.19839281085285],
            [-1.69065929318241, 0.73248077421585],
        );
        filter(
            &shelf,
            [1.0, -2.0, 1.0],
            [-1.99004745483398, 0.99007225036621],
        )
    });
    let mut energy = vec![0.0];
    for (left, right) in weighted[0].iter().zip(&weighted[1]) {
        energy.push(energy[energy.len() - 1] + left * left + right * right);
    }
    let window = RATE * 2 / 5;
    let loudest = (window..energy.len())
        .map(|end| energy[end] - energy[end - window])
        .fold(0.0, f64::max);
    -0.691 + 10.0 * (loudest / window as f64).log10()
}

/// На сколько центов самый сильный тон рядом с `hz` отстоит от него.
fn cents_off(samples: &[f32], hz: f64) -> f64 {
    let strength = |cents: f64| {
        let step = TAU * hz * (cents / 1200.0).exp2() / RATE as f64;
        let (mut re, mut im) = (0.0, 0.0);
        for (index, sample) in samples.iter().enumerate() {
            let window = 1.0 - (TAU * index as f64 / samples.len() as f64).cos();
            let (sin, cos) = (step * index as f64).sin_cos();
            re += f64::from(*sample) * window * cos;
            im += f64::from(*sample) * window * sin;
        }
        re.hypot(im)
    };
    (-50..=50)
        .map(|cents| (f64::from(cents), strength(f64::from(cents))))
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map_or(f64::NAN, |(cents, _)| cents)
}

#[test]
fn every_track_has_four_sounds_with_their_own_ids() {
    for track in Track::ALL {
        assert_eq!(BANK.iter().filter(|sound| sound.track == track).count(), 4);
    }
    for (index, preset) in BANK.iter().enumerate() {
        assert!(BANK[index + 1..].iter().all(|other| other.id != preset.id));
    }
}

/// `TrackKit::with` молча прижимает значение к краю: опечатка в единицах иначе не видна.
#[test]
fn every_knob_is_named_once_and_stays_in_its_range() {
    for Preset {
        id,
        machine,
        changes,
        ..
    } in &BANK
    {
        for (index, (param, units)) in changes.iter().enumerate() {
            let info = param.info(*machine);
            assert!(
                (info.min..=info.max).contains(units),
                "{id}, {}: {units}",
                info.name
            );
            assert!(
                changes[index + 1..].iter().all(|other| other.0 != *param),
                "{id}: {} дважды",
                info.name
            );
        }
    }
    let place = |place: f32| Destination::ALL[place as usize];
    assert_eq!(place(TO_LEVEL), Destination::Param(Level));
    assert_eq!(place(TO_CUTOFF), Destination::Param(Cutoff));
}

#[test]
fn every_sound_is_as_loud_as_its_track_and_fades_out() {
    let mut mistakes = Vec::new();
    for preset in &BANK {
        let sound = play_reference(preset, 10.0);
        assert!(
            sound.iter().flatten().all(|sample| sample.is_finite()),
            "{}",
            preset.id
        );
        let tail = sound
            .iter()
            .flat_map(|channel| &channel[9 * RATE..])
            .fold(0.0_f32, |max, sample| max.max(sample.abs()));
        assert!(tail < 1e-4, "{} не затих: {tail}", preset.id);

        let (mut expected, ..) = reference(preset.track);
        // Крэш долгий и звонкий: в силу бочки он заглушил бы всё остальное.
        if preset.id == "crash" {
            expected -= 5.0;
        }
        let error = loudness(&sound) - expected;
        println!("{}: {error:+.2} дБ от образца", preset.id);
        if error.is_nan() || error.abs() > 1.0 {
            mistakes.push(format!("{}: {error:+.2} дБ", preset.id));
        }
    }
    assert!(mistakes.is_empty(), "{mistakes:?}");
}

#[test]
fn bass_and_synths_are_in_tune() {
    for preset in BANK.iter().filter(|preset| is_tonal(preset.track)) {
        // Всё, что нарочно уводит высоту, выключается.
        let mut kit = preset.kit().with(Drift, 0.0).with(Lfo1Depth, 0.0);
        match preset.machine {
            MachineKind::DualVco => kit = kit.with(Knob4, 0.0),
            // Короткий звук `Crush` округляет до тишины раньше, чем кончится замер.
            // На высоту спад не влияет.
            MachineKind::Chip => kit = kit.with(Knob7, 0.0).with(Knob2, 2.0),
            _ => {}
        }
        let key = reference(preset.track).1[0];
        let note = Note {
            keys: &[key],
            start: 0.0,
            length: 1.0,
            velocity: 1.0,
        };
        let [left, _] = render(kit, preset.shift, &[note], 1.0);
        let semitones = f64::from(key) + f64::from(preset.shift) - f64::from(BASE_KEY);
        let hz = f64::from(MIDDLE_C) * (semitones / 12.0).exp2();
        // Начало пропускается: там высота ещё едет.
        let cents = cents_off(&left[RATE / 5..RATE * 7 / 10], hz);
        println!("{}: {cents:+} ц", preset.id);
        assert!(cents.abs() <= 5.0, "{}: {cents} ц", preset.id);
    }
}

#[test]
fn materials_are_as_loud_as_the_hat_and_fade_out() {
    let mut mistakes = Vec::new();
    for sound in Foley::ALL {
        let keys = [sound.key(3, 0)];
        let note = Note {
            keys: &keys,
            start: 0.0,
            length: 0.1,
            velocity: 1.0,
        };
        let samples = render(sound.kit(), 0, &[note], 4.0);
        let error = loudness(&samples) - reference(Track::Hat).0;
        println!("{sound:?}: {error:+.2} дБ от хэта");
        let tail = samples[0][3 * RATE..]
            .iter()
            .fold(0.0_f32, |max, sample| max.max(sample.abs()));
        if error.is_nan() || error.abs() > 1.0 || tail > 1e-3 {
            mistakes.push(format!("{sound:?}: {error:+.2} дБ, хвост {tail}"));
        }
    }
    assert!(mistakes.is_empty(), "{mistakes:?}");
}

/// Погода — фон: даже в полную силу она не громче хэта, но слышна.
#[test]
fn storms_stay_behind_the_music_and_fade_out() {
    for storm in Storm::ALL {
        let blow = |strength| {
            let note = Note {
                keys: &[BASE_KEY],
                start: 0.0,
                length: 3.0,
                velocity: 1.0,
            };
            render(storm.kit(strength), 0, &[note], 5.5)
        };
        let samples = blow(1.0);
        let (full, weak) = (loudness(&samples), loudness(&blow(0.3)));
        println!("{storm:?}: {full:.1} LUFS, слабый {weak:.1}");
        assert!((-36.0..-31.0).contains(&full), "{storm:?}: {full}");
        assert!(weak < full - 8.0, "{storm:?}: {weak}");
        assert!(samples[0][5 * RATE..].iter().all(|s| s.abs() < 1e-3));
    }
}

/// Все звуки для прослушивания: `cargo test save_bank_sounds -- --ignored`, файлы в `target/bank/`.
/// Ударные играют два громких удара и тихий, бас и синт 1 — четыре ноты, синт 2 — два аккорда.
#[test]
#[ignore = "пишет файлы"]
fn save_bank_sounds() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/bank");
    fs::create_dir_all(&folder).unwrap();
    for preset in &BANK {
        let note = |keys, start, length, velocity| Note {
            keys,
            start,
            length,
            velocity,
        };
        let notes = match preset.track {
            Track::Kick | Track::Snare | Track::Hat => vec![
                note(&[BASE_KEY], 0.0, 0.15, 1.0),
                note(&[BASE_KEY], 0.6, 0.15, 1.0),
                note(&[BASE_KEY], 1.2, 0.15, 0.6),
            ],
            Track::Bass => vec![
                note(&[36], 0.0, 0.3, 1.0),
                note(&[40], 0.5, 0.3, 1.0),
                note(&[43], 1.0, 0.3, 1.0),
                note(&[48], 1.5, 0.8, 1.0),
            ],
            Track::Lead => vec![
                note(&[60], 0.0, 0.3, 1.0),
                note(&[64], 0.5, 0.3, 1.0),
                note(&[67], 1.0, 0.3, 1.0),
                note(&[72], 1.5, 0.8, 1.0),
            ],
            Track::Pad => vec![
                note(&[60, 64, 67], 0.0, 1.2, 1.0),
                note(&[64, 69, 74], 1.6, 1.2, 1.0),
            ],
        };
        let [left, right] = render(preset.kit(), preset.shift, &notes, 5.0);
        // Громкость такая же, как в игре.
        let volume = MASTER_VOLUME.linear();
        let samples = left.iter().zip(&right).flat_map(|(l, r)| [l, r]);
        let path = folder.join(format!("{}.wav", preset.id));
        fs::write(path, wav(samples.map(|sample| sample * volume))).unwrap();
    }
    for storm in Storm::ALL {
        for (name, strength) in [("weak", 0.4), ("strong", 1.0)] {
            let note = Note {
                keys: &[BASE_KEY],
                start: 0.0,
                length: 10.0,
                velocity: 1.0,
            };
            let [left, right] = render(storm.kit(strength), 0, &[note], 13.0);
            let volume = MASTER_VOLUME.linear();
            let samples = left.iter().zip(&right).flat_map(|(l, r)| [l, r]);
            let path = folder.join(format!("weather_{storm:?}_{name}.wav").to_lowercase());
            fs::write(path, wav(samples.map(|sample| sample * volume))).unwrap();
        }
    }
    for sound in Foley::ALL {
        let keys: Vec<_> = (0..6).map(|rung| [sound.key(rung, 0)]).collect();
        let notes: Vec<_> = keys
            .iter()
            .enumerate()
            .map(|(index, keys)| Note {
                keys,
                start: index as f64 * 0.3,
                length: 0.1,
                velocity: 1.0,
            })
            .collect();
        let [left, right] = render(sound.kit(), 0, &notes, 4.0);
        let volume = MASTER_VOLUME.linear();
        let samples = left.iter().zip(&right).flat_map(|(l, r)| [l, r]);
        let path = folder.join(format!("material_{sound:?}.wav").to_lowercase());
        fs::write(path, wav(samples.map(|sample| sample * volume))).unwrap();
    }
}

/// Стерео, 16 бит, каналы вперемежку.
pub(crate) fn wav(samples: impl Iterator<Item = f32>) -> Vec<u8> {
    let data: Vec<u8> = samples
        .flat_map(|sample| ((sample.clamp(-1.0, 1.0) * 32_767.0) as i16).to_le_bytes())
        .collect();
    let size = data.len() as u32;
    let rate = RATE as u32;
    let mut file = b"RIFF".to_vec();
    file.extend((36 + size).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16_u32.to_le_bytes());
    file.extend([1_u16, 2].map(u16::to_le_bytes).as_flattened());
    file.extend([rate, rate * 4].map(u32::to_le_bytes).as_flattened());
    file.extend([4_u16, 16].map(u16::to_le_bytes).as_flattened());
    file.extend(b"data");
    file.extend(size.to_le_bytes());
    file.extend(data);
    file
}
