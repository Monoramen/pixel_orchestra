//! Общие проверки: проходят для каждой машины на обычных частотах дискретизации.

use std::array::from_fn;

use assert_no_alloc::{AllocDisabler, assert_no_alloc};
use synth_engine::{
    BASE_KEY, Destination, Engine, Event, FX_TRACK, FilterType, Kit, LfoMode, LfoWave, MachineKind,
    ParamId, TimedEvent, TrackKit,
};

#[global_allocator]
static ALLOCATOR: AllocDisabler = AllocDisabler;

const RATES: [f32; 3] = [44_100.0, 48_000.0, 96_000.0];

fn hit(offset: usize) -> TimedEvent {
    hit_key(offset, BASE_KEY)
}

fn hit_key(offset: usize, key: u8) -> TimedEvent {
    at(
        offset,
        Event::NoteOn {
            track: 0,
            key,
            velocity: 1.0,
        },
    )
}

fn at(offset: usize, event: Event) -> TimedEvent {
    TimedEvent {
        offset: offset as u32,
        event,
    }
}

fn engine(rate: f32, track: TrackKit) -> Engine {
    let mut kit = Kit::default();
    kit.tracks[0] = track;
    let mut engine = Engine::new(rate);
    engine.load_kit(&kit);
    engine
}

fn play(engine: &mut Engine, events: &[TimedEvent], length: usize) -> Vec<f32> {
    let (mut left, mut right) = (vec![0.0; length], vec![0.0; length]);
    assert_no_alloc(|| engine.process(events, &mut left, &mut right));
    left
}

fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |max, s| max.max(s.abs()))
}

/// Самая резкая смена наклона. Скачок волны на величину `x` даёт здесь не меньше `x`,
/// а громкий низкий тон почти ничего.
fn largest_kink(samples: &[f32]) -> f32 {
    samples
        .windows(3)
        .fold(0.0, |max, s| max.max((s[2] - 2.0 * s[1] + s[0]).abs()))
}

/// Простой повторяемый генератор для случайных проверок.
struct Random(u32);

impl Random {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as f32 / (1 << 24) as f32
    }

    fn below(&mut self, limit: usize) -> usize {
        (self.next() * limit as f32) as usize
    }
}

/// Чистый тон: без спада высоты, щелчка и перегруза.
fn pure_kick() -> TrackKit {
    TrackKit::new(MachineKind::KickDeep)
        .with(ParamId::Knob2, 4.0)
        .with(ParamId::Knob3, 0.0)
        .with(ParamId::Knob5, 0.0)
        .with(ParamId::Knob7, 0.0)
        .with(ParamId::Drift, 0.0)
}

fn release_key(offset: usize, key: u8) -> TimedEvent {
    at(offset, Event::NoteOff { track: 0, key })
}

#[test]
fn random_knobs_stay_in_range_and_fade_to_silence() {
    // Проверка долгая, поэтому каждая машина на каждой частоте идёт в своём потоке.
    std::thread::scope(|threads| {
        for machine in MachineKind::ALL {
            for rate in RATES {
                threads.spawn(move || check_random_knobs(machine, rate));
            }
        }
    });
}

fn check_random_knobs(machine: MachineKind, rate: f32) {
    let mut random = Random(1);
    for _ in 0..15 {
        let mut track = TrackKit::new(machine);
        // Половина ручек стоит на упоре: там поломки вероятнее.
        track.params = from_fn(|_| match random.below(4) {
            0 => 0.0,
            1 => 1.0,
            _ => random.next(),
        });
        let keys: [u8; 8] = from_fn(|_| random.below(128) as u8);
        let mut events: Vec<_> = keys
            .iter()
            .map(|key| hit_key(random.below(rate as usize), *key))
            .collect();
        events.sort_by_key(|event| event.offset);
        events.extend(keys.map(|key| release_key(rate as usize, key)));

        let mut engine = engine(rate, track);
        let sound = play(&mut engine, &events, rate as usize * 11);
        let track = (machine, track.params);
        assert!(sound.iter().all(|s| s.is_finite()), "{track:?}");
        // Громкость до +6 дБ, значит полный размах около 2, и запас на насыщение.
        assert!(peak(&sound) < 4.0, "{}: {track:?}", peak(&sound));
        assert_eq!(peak(&sound[rate as usize * 10..]), 0.0, "{track:?}");
    }
}

#[test]
fn default_hit_is_loud_enough_and_does_not_clip() {
    for machine in MachineKind::ALL {
        for rate in RATES {
            let mut engine = engine(rate, TrackKit::new(machine));
            let peak = peak(&play(&mut engine, &[hit(0)], rate as usize));
            println!("{machine:?}, {rate}: {peak:.2}");
            assert!((0.2..1.0).contains(&peak), "{machine:?}, {rate}: {peak}");
        }
    }
}

#[test]
fn block_size_does_not_change_the_sound() {
    let length = 30_000;
    let lock = |offset, param, value| {
        let track = 0;
        at(
            offset,
            Event::Lock {
                track,
                param,
                value,
            },
        )
    };
    let events = [
        hit(0),
        lock(0, ParamId::Knob1, 0.9),
        hit(3_001),
        at(
            5_003,
            Event::Bend {
                track: 0,
                semitones: 1.5,
            },
        ),
        at(
            5_100,
            Event::Param {
                track: 0,
                param: ParamId::Pan,
                value: 0.1,
            },
        ),
        at(
            6_000,
            Event::Param {
                track: FX_TRACK,
                param: ParamId::Level,
                value: 0.7,
            },
        ),
        hit(9_999),
        lock(9_999, ParamId::Knob7, 1.0),
        hit(10_000),
        at(20_000, Event::AllOff),
        hit(20_100),
    ];

    for machine in MachineKind::ALL {
        let whole = play(
            &mut engine(48_000.0, TrackKit::new(machine)),
            &events,
            length,
        );
        for fixed in [Some(1), Some(64), Some(512), None] {
            let mut random = Random(7);
            let mut engine = engine(48_000.0, TrackKit::new(machine));
            let mut sound = Vec::new();
            while sound.len() < length {
                let start = sound.len();
                let size = fixed.unwrap_or_else(|| 1 + random.below(900));
                let end = length.min(start + size);
                let inside: Vec<_> = events
                    .iter()
                    .filter(|event| (start..end).contains(&(event.offset as usize)))
                    .map(|event| at(event.offset as usize - start, event.event))
                    .collect();
                sound.extend(play(&mut engine, &inside, end - start));
            }
            assert!(sound == whole, "{machine:?}, блок {fixed:?}");
        }
    }
}

#[test]
fn same_events_give_the_same_sound_but_hits_differ() {
    for machine in MachineKind::ALL {
        let second = 48_000;
        let events = [hit(0), hit(second * 8)];
        let run = || {
            play(
                &mut engine(48_000.0, TrackKit::new(machine)),
                &events,
                second * 9,
            )
        };
        let sound = run();
        assert!(sound == run(), "{machine:?}: результат не повторяется");
        assert!(
            sound[..second] != sound[second * 8..],
            "{machine:?}: удары одинаковы до бита"
        );
    }
}

/// Частота по переходам через ноль снизу вверх.
fn measure_hz(sound: &[f32], rate: f32) -> f64 {
    let crossings: Vec<f64> = sound
        .windows(2)
        .enumerate()
        .filter(|(_, pair)| pair[0] < 0.0 && pair[1] >= 0.0)
        .map(|(index, pair)| index as f64 + f64::from(pair[0] / (pair[0] - pair[1])))
        .collect();
    let periods = (crossings.len() - 1) as f64;
    periods * f64::from(rate) / (crossings[crossings.len() - 1] - crossings[0])
}

#[test]
fn kick_pitch_follows_tune_key_and_bend() {
    for rate in RATES {
        for (key, semitones) in [(BASE_KEY, 0.0), (BASE_KEY + 12, 0.0), (BASE_KEY - 5, 2.0)] {
            let mut engine = engine(rate, pure_kick().with(ParamId::Knob1, 50.0));
            let bend = at(
                0,
                Event::Bend {
                    track: 0,
                    semitones,
                },
            );
            let sound = play(&mut engine, &[bend, hit_key(0, key)], rate as usize);
            let hz = measure_hz(&sound[rate as usize / 10..], rate);
            let shift = f64::from(key) - f64::from(BASE_KEY) + f64::from(semitones);
            let expected = 50.0 * (shift / 12.0).exp2();
            let cents = 1200.0 * (hz / expected).log2();
            assert!(cents.abs() < 2.0, "{rate}, клавиша {key}: {cents} цента");
        }
    }
}

#[test]
fn chip_pitch_follows_tune_for_every_wave() {
    for rate in RATES {
        for wave in 0..4 {
            let track = TrackKit::new(MachineKind::Chip)
                .with(ParamId::Knob1, 440.0)
                .with(ParamId::Knob2, 2.0)
                .with(ParamId::Knob5, wave as f32)
                .with(ParamId::Knob8, 0.0)
                .with(ParamId::Drift, 0.0);
            let sound = play(&mut engine(rate, track), &[hit(0)], rate as usize);
            let hz = measure_hz(&sound[rate as usize / 10..rate as usize / 2], rate);
            let cents = 1200.0 * (hz / 440.0).log2();
            assert!(cents.abs() < 2.0, "{rate}, волна {wave}: {cents} цента");
        }
    }
}

#[test]
fn retrigger_and_choke_do_not_click() {
    for rate in RATES {
        let half = rate as usize / 2;
        // Интервал сдвинут, чтобы удары попадали в разные места волны.
        let mut events: Vec<_> = (0..20)
            .map(|index| hit(index * (rate as usize / 50 + 37)))
            .collect();
        events.push(at(half, Event::AllOff));
        let sound = play(&mut engine(rate, pure_kick()), &events, rate as usize);

        let loudest = peak(&sound);
        let kink = largest_kink(&sound);
        // Один процент размаха, то есть −40 дБ.
        assert!(
            kink < loudest * 0.01,
            "{rate}: {kink} при размахе {loudest}"
        );
        assert_eq!(peak(&sound[half + rate as usize / 10..]), 0.0, "{rate}");
    }
}

#[test]
fn lock_lasts_until_the_next_note() {
    let quiet = Event::Lock {
        track: 0,
        param: ParamId::Level,
        value: 0.0,
    };
    let mut engine = engine(48_000.0, TrackKit::new(MachineKind::KickDeep));
    let events = [hit(0), at(0, quiet), hit(24_000)];
    let sound = play(&mut engine, &events, 48_000);
    assert_eq!(peak(&sound[..24_000]), 0.0);
    assert!(peak(&sound[24_000..]) > 0.2);
}

#[test]
fn midi_and_strange_events_are_safe_in_the_audio_thread() {
    let mut engine = Engine::new(48_000.0);
    let kit = Kit::default();
    let (mut left, mut right) = ([0.0; 256], [0.0; 256]);
    assert_no_alloc(|| {
        engine.load_kit(&kit);
        let note = engine.decode_midi(&[0x90, 36, 100]).expect("нота");
        let events = [
            at(100, note),
            // Не по порядку, за концом блока, несуществующая дорожка, не число.
            at(5, note),
            at(
                6,
                Event::Param {
                    track: 0,
                    param: ParamId::Knob1,
                    value: f32::NAN,
                },
            ),
            at(
                7,
                Event::NoteOn {
                    track: 200,
                    key: 255,
                    velocity: f32::INFINITY,
                },
            ),
            at(9_999, note),
        ];
        engine.process(&events, &mut left, &mut right);
        engine.process(&[], &mut [], &mut []);
    });
    assert!(peak(&left) > 0.0);
    assert!(left.iter().chain(&right).all(|s| s.is_finite()));
}

/// Голос без украшений: чистая волна, которая тянется, пока держат клавишу.
fn pure_vco(wave: usize) -> TrackKit {
    TrackKit::new(MachineKind::DualVco)
        .with(ParamId::Knob1, wave as f32)
        .with(ParamId::Knob6, 0.0)
        .with(ParamId::Drift, 0.0)
}

/// Одна копия волны `Spectra`, которая не дышит.
fn pure_spectra(shape: usize) -> TrackKit {
    TrackKit::new(MachineKind::Spectra)
        .with(ParamId::Knob1, shape as f32)
        .with(ParamId::Knob3, 0.0)
        .with(ParamId::Knob5, 0.0)
        .with(ParamId::Drift, 0.0)
}

/// Одна копия из волновой таблицы, которая не дышит.
fn pure_table(table: usize) -> TrackKit {
    TrackKit::new(MachineKind::Wavetable)
        .with(ParamId::Knob1, table as f32)
        .with(ParamId::Knob3, 0.0)
        .with(ParamId::Knob5, 0.0)
        .with(ParamId::Drift, 0.0)
}

/// Электропиано без биения, стука и обертонов: только камертон и датчик.
fn pure_rhodes() -> TrackKit {
    TrackKit::new(MachineKind::Rhodes)
        .with(ParamId::Knob3, 0.0)
        .with(ParamId::Knob6, 0.0)
        .with(ParamId::Knob7, 0.0)
        .with(ParamId::Drift, 0.0)
}

#[test]
fn melodic_machines_are_in_tune_from_c1_to_c7() {
    let modal = TrackKit::new(MachineKind::Modal)
        .with(ParamId::Knob2, 4.0)
        .with(ParamId::Knob3, 4.0)
        .with(ParamId::Knob8, 0.0)
        .with(ParamId::Drift, 0.0);
    let vcos = (0..4).map(pure_vco);
    let rhodes = pure_rhodes().with(ParamId::Knob5, 0.0);
    // Колокол мимо строя нарочно, у него высоту переходами через ноль не измерить.
    let spectra = [0, 1, 2, 4, 5].map(|shape| pure_spectra(shape).with(ParamId::Knob2, 0.0));
    let table = [pure_table(0), pure_table(1)];
    for track in vcos.chain([modal, rhodes]).chain(spectra).chain(table) {
        for rate in RATES {
            for key in (24..=96).step_by(12) {
                let sound = play(&mut engine(rate, track), &[hit_key(0, key)], rate as usize);
                let hz = measure_hz(&sound[rate as usize / 10..rate as usize / 2], rate);
                let expected = 440.0 * ((f64::from(key) - 69.0) / 12.0).exp2();
                let cents = 1200.0 * (hz / expected).log2();
                let machine = track.machine;
                assert!(
                    cents.abs() < 2.0,
                    "{machine:?}, {rate}, клавиша {key}: {cents}"
                );
            }
        }
    }
}

/// Сила одной частоты (алгоритм Гёрцеля), в тех же единицах, что и размах синуса.
fn tone(sound: &[f32], hz: f64, rate: f64) -> f64 {
    let turn = std::f64::consts::TAU * hz / rate;
    let (mut re, mut im) = (0.0, 0.0);
    for (index, sample) in sound.iter().enumerate() {
        // Окно Ханна убирает след от краёв отрезка.
        let window = 1.0 - (std::f64::consts::TAU * index as f64 / sound.len() as f64).cos();
        let (sin, cos) = (turn * index as f64).sin_cos();
        re += f64::from(*sample) * window * cos;
        im += f64::from(*sample) * window * sin;
    }
    2.0 * re.hypot(im) / sound.len() as f64
}

#[test]
fn chord_holds_until_the_keys_are_released() {
    let second = 48_000;
    let chord = [60, 64, 67];
    let mut events: Vec<_> = chord.map(|key| hit_key(0, key)).into();
    events.push(release_key(second, 64));
    events.extend([60, 67].map(|key| release_key(2 * second, key)));
    let sound = play(&mut engine(48_000.0, pure_vco(3)), &events, 3 * second);

    let level = |part: &[f32], key: u8| {
        let hz = 440.0 * ((f64::from(key) - 69.0) / 12.0).exp2();
        tone(part, hz, 48_000.0)
    };
    let (all, two) = (
        &sound[second / 2..second],
        &sound[3 * second / 2..2 * second],
    );
    for key in chord {
        assert!(level(all, key) > 0.1, "клавиша {key} не звучит");
    }
    assert!(level(two, 60) > 0.1 && level(two, 67) > 0.1 && level(two, 64) < 0.001);
    assert_eq!(peak(&sound[5 * second / 2..]), 0.0);
}

#[test]
fn lfo_moves_the_pitch_by_the_exact_amount() {
    // Прямоугольник, период два такта: первый такт выше на полоктавы, второй ниже.
    let track = pure_vco(3)
        .with(ParamId::Lfo1Speed, 32.0)
        .with(ParamId::Lfo1Mult, 1.0)
        .with(ParamId::Lfo1Dest, 1.0)
        .with(ParamId::Lfo1Wave, LfoWave::Square as usize as f32)
        .with(ParamId::Lfo1Mode, LfoMode::Trigger as usize as f32)
        .with(ParamId::Lfo1Depth, 0.5);
    assert_eq!(Destination::ALL[1], Destination::Pitch);
    // При 240 ударах в минуту такт длится секунду.
    let events = [at(0, Event::Tempo { bpm: 240.0 }), hit(0)];
    let sound = play(&mut engine(48_000.0, track), &events, 96_000);
    let up = measure_hz(&sound[4_800..47_000], 48_000.0);
    let down = measure_hz(&sound[49_000..95_000], 48_000.0);
    let semitones = 12.0 * (up / down).log2();
    assert!((semitones - 12.0).abs() < 0.02, "{semitones}");
}

#[test]
fn glide_arrives_at_the_new_note() {
    let track = pure_vco(3).with(ParamId::Knob8, 0.4);
    let events = [hit_key(0, 48), release_key(24_000, 48), hit_key(24_000, 60)];
    let sound = play(&mut engine(48_000.0, track), &events, 96_000);
    let start = measure_hz(&sound[29_000..31_000], 48_000.0);
    let end = measure_hz(&sound[80_000..], 48_000.0);
    assert!((150.0..230.0).contains(&start), "{start}");
    assert!((end - 261.63).abs() < 0.2, "{end}");
}

#[test]
fn filter_envelope_opens_and_closes_the_sound() {
    let track = pure_vco(0)
        .with(ParamId::FilterType, FilterType::Low24 as usize as f32)
        .with(ParamId::Cutoff, 150.0)
        .with(ParamId::FilterDepth, 6.0)
        .with(ParamId::FilterDecay, 0.4);
    let sound = play(&mut engine(48_000.0, track), &[hit(0)], 48_000);
    let bright = |part: &[f32]| tone(part, 261.626 * 6.0, 48_000.0);
    let (open, closed) = (bright(&sound[1_000..5_000]), bright(&sound[40_000..]));
    assert!(open > 100.0 * closed, "{open} и {closed}");
}

#[test]
fn high_notes_do_not_whistle() {
    // Отражения верхних гармоник попадают между настоящими. Клавиша 96 — 2093 Гц.
    let hz = 440.0 * 2.0_f64.powf((96.0 - 69.0) / 12.0);
    let spectra = (0..6).map(|shape| pure_spectra(shape).with(ParamId::Knob2, 1.0));
    let tables = (0..12).map(|table| pure_table(table).with(ParamId::Knob2, 1.0));
    let vcos = (0..2).map(|wave| pure_vco(wave).with(ParamId::Drive, 0.5));
    for (wave, track) in vcos.chain(spectra).chain(tables).enumerate() {
        let sound = play(&mut engine(48_000.0, track), &[hit_key(0, 96)], 48_000);
        let part = &sound[8_000..40_000];
        // У `Sync` основной тон слаб, поэтому мера — самая громкая гармоника.
        let main = (1..=10)
            .map(|harmonic| tone(part, hz * f64::from(harmonic), 48_000.0))
            .fold(0.0, f64::max);
        // Ниже основного тона гармоник нет, всё, что там слышно, — отражения.
        let worst = (100..1_900)
            .step_by(3)
            .map(|hz| tone(part, f64::from(hz), 48_000.0))
            .fold(0.0, f64::max);
        let db = 20.0 * (worst / main).log10();
        println!("волна {wave}: отражения {db:.1} дБ");
        assert!(db < -45.0, "волна {wave}: {db}");
    }
}

/// Четырнадцать копий не громче одной, а высота у них общая.
#[test]
fn unison_is_wide_but_not_louder() {
    let rate = 48_000.0;
    let power = |copies: f32| {
        let kit = pure_table(0)
            .with(ParamId::Knob3, copies - 1.0)
            .with(ParamId::Knob4, 20.0);
        let sound = play(&mut engine(rate, kit), &[hit(0)], 192_000);
        (sound[9_600..].iter().map(|x| x * x).sum::<f32>() / 182_400.0).sqrt()
    };
    let one = power(1.0);
    for copies in [2.0, 7.0, 14.0] {
        let db = 20.0 * (power(copies) / one).log10();
        println!("{copies} копий: {db:.1} дБ");
        assert!(db.abs() < 2.5, "{copies}: {db}");
    }
}

/// Каждый новый фильтр оставляет своё: верх, ряд отзвуков или гласную.
#[test]
fn new_filters_shape_the_sound() {
    let rate = 48_000.0;
    let sound = |filter: FilterType, cutoff: f32| {
        let noise = TrackKit::new(MachineKind::Spectra)
            .with(ParamId::Knob2, 0.0)
            .with(ParamId::Knob3, 0.0)
            .with(ParamId::Knob5, 0.0)
            .with(ParamId::Drift, 0.0)
            .with(ParamId::FilterType, filter as usize as f32)
            .with(ParamId::Resonance, 0.8)
            .with(ParamId::Cutoff, cutoff);
        play(&mut engine(rate, noise), &[hit_key(0, 36)], 96_000)[48_000..].to_vec()
    };
    let hz = key_hz(36);
    let at = |sound: &[f32], number: f64| tone(sound, hz * number, f64::from(rate));
    let high = sound(FilterType::High24, 2_000.0);
    assert!(at(&high, 2.0) < 0.01 * at(&high, 32.0));
    // Гребёнка на втором тоне выделяет чётные гармоники.
    let comb = sound(FilterType::Comb, 2.0 * hz as f32);
    assert!(at(&comb, 2.0) > 2.0 * at(&comb, 1.0));
    assert!(at(&comb, 4.0) > 2.0 * at(&comb, 3.0));
    // «У» темнее, чем «И».
    let (dark, light) = (
        sound(FilterType::Vowel, 20.0),
        sound(FilterType::Vowel, 20_000.0),
    );
    let tilt = |sound: &[f32]| at(sound, 34.0) / at(sound, 12.0);
    assert!(tilt(&light) > 4.0 * tilt(&dark));
}

#[test]
fn ducked_track_gets_quiet_and_comes_back() {
    let second = 48_000;
    let duck = Event::Duck {
        track: 0,
        depth: 0.8,
    };
    let mut engine = engine(48_000.0, pure_vco(3));
    let sound = play(&mut engine, &[hit(0), at(second, duck)], 2 * second);
    let before = peak(&sound[second - 4_800..second]);
    let ducked = peak(&sound[second + 480..second + 1_440]);
    let after = peak(&sound[2 * second - 4_800..]);
    assert!(ducked < 0.4 * before, "{ducked} из {before}");
    assert!((after - before).abs() < 0.01 * before);
    assert!(largest_kink(&sound[second - 100..second + 2_000]) < 0.1);
}

#[test]
fn machine_changes_on_the_fly_and_keeps_the_common_knobs() {
    let track = TrackKit::new(MachineKind::KickDeep).with(ParamId::Pan, -1.0);
    let mut engine = engine(48_000.0, track);
    for machine in MachineKind::ALL {
        let events = [at(0, Event::Machine { track: 0, machine }), hit(0)];
        let (mut left, mut right) = (vec![0.0; 9_600], vec![0.0; 9_600]);
        assert_no_alloc(|| engine.process(&events, &mut left, &mut right));
        assert!(peak(&left) > 0.1, "{machine:?} молчит");
        assert!(peak(&right) < 1e-4, "{machine:?}: панорама сбилась");
    }
}

/// Ветер тянется, пока его держат, повторная нота его не прерывает, а отпущенный он стихает.
#[test]
fn air_blows_until_it_is_released() {
    let second = 48_000;
    let wind = TrackKit::new(MachineKind::Air)
        .with(ParamId::Knob3, 0.0)
        .with(ParamId::Knob8, 0.0);
    let events = [hit(0), hit(2 * second), release_key(4 * second, BASE_KEY)];
    let sound = play(&mut engine(48_000.0, wind), &events, 6 * second);
    let level = |from: usize, to: usize| {
        let part = &sound[from..to];
        (part.iter().map(|s| s * s).sum::<f32>() / part.len() as f32).sqrt()
    };
    let steady = level(second, 2 * second);
    assert!(steady > 0.03, "{steady}");
    let after = level(2 * second, 2 * second + second / 4);
    assert!((after / steady - 1.0).abs() < 0.25, "{after} и {steady}");
    assert_eq!(peak(&sound[5 * second..]), 0.0);
}

/// Чем больше капель в секунду, тем громче дождь, а редкий распадается на отдельные удары.
#[test]
fn rain_gets_denser_with_its_knob() {
    let rain = |drops| {
        let track = TrackKit::new(MachineKind::Air)
            .with(ParamId::Knob5, drops)
            .with(ParamId::Knob8, 1.0);
        let sound = play(&mut engine(48_000.0, track), &[hit(0)], 4 * 48_000);
        let quiet = sound.iter().filter(|s| s.abs() < 1e-3).count();
        quiet as f32 / sound.len() as f32
    };
    let (rare, dense) = (rain(3.0), rain(400.0));
    assert!(rare > 0.6 && dense < 0.1, "{rare} и {dense}");
}

/// Главное в электропиано: от сильного удара растёт не только громкость, но и доля гармоник.
#[test]
fn rhodes_barks_when_it_is_played_hard() {
    let color = |velocity| {
        let event = Event::NoteOn {
            track: 0,
            key: BASE_KEY,
            velocity,
        };
        let sound = play(
            &mut engine(48_000.0, pure_rhodes()),
            &[at(0, event)],
            24_000,
        );
        let part = &sound[2_000..];
        let level = |number: f64| tone(part, 261.626 * number, 48_000.0);
        (level(1.0), level(2.0) / level(1.0))
    };
    let ((quiet, soft), (loud, hard)) = (color(0.4), color(1.0));
    println!("тихо {quiet:.3} и {soft:.3}, громко {loud:.3} и {hard:.3}");
    assert!(loud > 3.0 * quiet, "{loud} и {quiet}");
    assert!(hard > 2.0 * soft, "{hard} и {soft}");
}

#[test]
fn rhodes_is_as_loud_on_every_key_and_does_not_pile_up() {
    for key in (24..=96).step_by(6) {
        let hits: Vec<_> = (0..40).map(|index| hit_key(index * 4_801, key)).collect();
        let kit = TrackKit::new(MachineKind::Rhodes);
        let sound = play(&mut engine(48_000.0, kit), &hits, 40 * 4_801);
        let (first, all) = (peak(&sound[..4_801]), peak(&sound));
        println!("клавиша {key}: {first:.2}, при повторах {all:.2}");
        assert!((0.1..0.8).contains(&first), "клавиша {key}: {first}");
        assert!(all < 1.2, "клавиша {key}: {all}");
    }
}

#[test]
fn high_rhodes_notes_do_not_whistle() {
    let hz = 440.0 * 2.0_f64.powf((96.0 - 69.0) / 12.0);
    let track = pure_rhodes()
        .with(ParamId::Knob3, 1.0)
        .with(ParamId::Knob5, 1.0);
    let sound = play(&mut engine(48_000.0, track), &[hit_key(0, 96)], 48_000);
    let part = &sound[2_000..34_000];
    let worst = (100..1_500)
        .step_by(3)
        .map(|hz| tone(part, f64::from(hz), 48_000.0))
        .fold(0.0, f64::max);
    let db = 20.0 * (worst / tone(part, hz, 48_000.0)).log10();
    assert!(db < -45.0, "{db}");
}

/// Отпущенная клавиша глушит струну сразу, а при нажатой педали — вместе с педалью.
#[test]
fn pedal_holds_released_notes() {
    let second = 48_000;
    let pedal = |offset, down| at(offset, Event::Pedal { track: 0, down });
    let run = |events: &[TimedEvent]| {
        let kit = TrackKit::new(MachineKind::Rhodes);
        play(&mut engine(48_000.0, kit), events, 4 * second)
    };
    let off = release_key(second / 2, BASE_KEY);
    let plain = run(&[hit(0), off]);
    assert_eq!(peak(&plain[second..]), 0.0);

    let held = run(&[
        hit(0),
        pedal(second / 4, true),
        off,
        pedal(2 * second, false),
    ]);
    assert!(peak(&held[second..2 * second]) > 0.02);
    assert_eq!(peak(&held[5 * second / 2..]), 0.0);

    // Клавишу нажали снова: поднятая педаль её не трогает.
    let again = run(&[
        hit(0),
        pedal(second / 4, true),
        off,
        hit(second),
        pedal(2 * second, false),
    ]);
    assert!(peak(&again[3 * second..]) > 0.005);

    // «Заглушить всё» отпускает и педаль.
    let stopped = run(&[
        pedal(0, true),
        hit(0),
        at(second / 4, Event::AllOff),
        hit(second),
        release_key(3 * second / 2, BASE_KEY),
    ]);
    assert_eq!(peak(&stopped[2 * second..]), 0.0);
}

/// Гитара без случайностей: только струна и датчики.
fn pure_guitar() -> TrackKit {
    TrackKit::new(MachineKind::Guitar)
        .with(ParamId::Knob6, 0.0)
        .with(ParamId::Drift, 0.0)
}

fn key_hz(key: u8) -> f64 {
    440.0 * ((f64::from(key) - 69.0) / 12.0).exp2()
}

#[test]
fn guitar_effects_separate_the_channels_and_the_room_rings_after_release() {
    let render = |chorus, reverb| {
        let mut engine = engine(48_000.0, pure_guitar().with(ParamId::AmpRelease, 0.01));
        let mut left = vec![0.0; 120_000];
        let mut right = left.clone();
        assert_no_alloc(|| {
            engine.set_guitar_fx(0, chorus, reverb);
            engine.process(
                &[hit(0), release_key(4800, BASE_KEY)],
                &mut left,
                &mut right,
            );
        });
        let side = left
            .iter()
            .zip(right)
            .map(|(l, r)| l - r)
            .collect::<Vec<_>>();
        assert_eq!(peak(&left[115_200..]), 0.0);
        (peak(&side), peak(&left[12_000..]))
    };
    let (dry, tail) = render(0.0, 0.0);
    assert!(dry < 1e-6 && tail == 0.0);
    let (wide, tail) = render(0.14, 0.0);
    assert!(wide > 0.001 && tail == 0.0);
    let (wide, tail) = render(0.0, 0.17);
    assert!(wide > 0.001 && tail > 1e-5);
}

#[test]
fn held_guitar_keeps_ringing_without_effects() {
    for key in [40, 60, 64, 69] {
        let mut engine = engine(48_000.0, pure_guitar());
        engine.set_guitar_fx(0, 0.0, 0.0);
        let sound = play(&mut engine, &[hit_key(0, key)], 156_000);
        let level = |start| tone(&sound[start..start + 12_000], key_hz(key), 48_000.0);
        let db = 20.0 * (level(144_000) / level(6_000)).log10();
        println!("клавиша {key}, через 3 с: {db:.1} дБ");
        assert!((-35.0..-5.0).contains(&db), "{key}: {db}");
    }
}

#[test]
fn guitar_is_in_tune_over_its_whole_neck() {
    for rate in RATES {
        for key in (40..=96).step_by(7) {
            let sound = play(
                &mut engine(rate, pure_guitar()),
                &[hit_key(0, key)],
                rate as usize,
            );
            // В самом начале струна натянута щипком и звучит чуть выше.
            let part = &sound[rate as usize / 4..];
            let level = |cents: i32| {
                let hz = key_hz(key) * (f64::from(cents) / 1200.0).exp2();
                tone(part, hz, f64::from(rate))
            };
            let cents = (-30..=30).max_by(|a, b| level(*a).total_cmp(&level(*b)));
            let cents = cents.unwrap();
            println!("{rate}, клавиша {key}: {cents}");
            assert!(cents.abs() <= 3, "{rate}, клавиша {key}: {cents} ц");
        }
    }
}

#[test]
fn guitar_is_as_loud_on_every_key_and_does_not_pile_up() {
    for key in (40..=88).step_by(6) {
        let hits: Vec<_> = (0..40).map(|index| hit_key(index * 4_801, key)).collect();
        let kit = TrackKit::new(MachineKind::Guitar);
        let sound = play(&mut engine(48_000.0, kit), &hits, 40 * 4_801);
        let (first, all) = (peak(&sound[..4_801]), peak(&sound));
        println!("клавиша {key}: {first:.2}, при повторах {all:.2}");
        assert!((0.1..0.8).contains(&first), "клавиша {key}: {first}");
        assert!(all < 1.0, "клавиша {key}: {all}");
    }
}

/// Верхние гармоники струны гаснут раньше основного тона, а ладонь глушит её всю.
#[test]
fn guitar_string_gets_duller_and_the_palm_mutes_it() {
    let run = |kit| play(&mut engine(48_000.0, kit), &[hit_key(0, 52)], 96_000);
    let level = |sound: &[f32], start: usize, number: f64| {
        let part = &sound[start..start + 12_000];
        tone(part, key_hz(52) * number, 48_000.0)
    };
    let open = run(pure_guitar());
    let fall = |number| level(&open, 60_000, number) / level(&open, 2_000, number);
    assert!(fall(9.0) < 0.5 * fall(1.0), "{} и {}", fall(9.0), fall(1.0));

    let muted = run(pure_guitar().with(ParamId::Knob7, 0.7));
    let (rings, stops) = (level(&open, 40_000, 1.0), level(&muted, 40_000, 1.0));
    assert!(stops < 0.05 * rings, "{stops} и {rings}");
}

/// Хрип — это новые гармоники. Чистая гитара их не добавляет, громкость при этом почти та же.
#[test]
fn crunch_squeezes_the_guitar_but_keeps_it_as_loud() {
    let measure = |crunch| {
        let kit = pure_guitar().with(ParamId::Knob6, crunch);
        let loud = |velocity| {
            let note = Event::NoteOn {
                track: 0,
                key: 57,
                velocity,
            };
            let sound = play(&mut engine(48_000.0, kit), &[at(0, note)], 24_000);
            let power = sound.iter().map(|s| s * s).sum::<f32>() / sound.len() as f32;
            power.sqrt()
        };
        (loud(0.5), loud(1.0))
    };
    let ((quiet, clean), (squeezed, crunchy)) = (measure(0.0), measure(0.8));
    println!("чистая {quiet:.3} и {clean:.3}, хриплая {squeezed:.3} и {crunchy:.3}");
    assert!(crunchy / squeezed < 0.75 * clean / quiet);
    assert!(
        (0.5..2.5).contains(&(crunchy / clean)),
        "{crunchy} и {clean}"
    );
}

/// Толстая струна жёсткая: её верхние гармоники выше целых кратных, а основной тон на месте.
#[test]
fn thick_guitar_string_is_stiff() {
    let sound = play(
        &mut engine(48_000.0, pure_guitar()),
        &[hit_key(0, 40)],
        60_000,
    );
    let part = &sound[4_000..52_000];
    let sharp = |number: f64| {
        let level = |cents: i32| {
            let hz = key_hz(40) * number * (f64::from(cents) / 1200.0).exp2();
            tone(part, hz, 48_000.0)
        };
        (-20..=60)
            .max_by(|a, b| level(*a).total_cmp(&level(*b)))
            .unwrap()
    };
    let cents = [1.0, 6.0, 12.0].map(sharp);
    println!("{cents:?}");
    // У настоящей струны 1200 × log₂ √(1 + B × n²): 3 и 14 центов.
    assert!(cents[0].abs() <= 3 && cents[1] >= cents[0], "{cents:?}");
    assert!((7..=22).contains(&(cents[2] - cents[0])), "{cents:?}");
}

/// Две ноты на одной струне подряд не звучат, а в аккорде расходятся по разным струнам.
#[test]
fn one_guitar_string_plays_one_note() {
    // «До» и «ре» первой октавы лежат на второй струне.
    let both = |gap: usize| {
        let hits = [hit_key(0, 60), hit_key(gap, 62)];
        let mut engine = engine(48_000.0, pure_guitar());
        let sound = play(&mut engine, &hits, 72_000);
        let part = &sound[36_000..];
        tone(part, key_hz(60), 48_000.0) / tone(part, key_hz(62), 48_000.0)
    };
    let (chord, tune) = (both(600), both(14_400));
    println!("вместе {chord:.3}, подряд {tune:.3}");
    assert!(chord > 0.3 && tune < 0.05, "{chord} и {tune}");
}

#[test]
fn high_guitar_notes_do_not_whistle() {
    let track = pure_guitar().with(ParamId::Knob6, 0.6);
    let sound = play(&mut engine(48_000.0, track), &[hit_key(0, 88)], 48_000);
    let part = &sound[8_000..40_000];
    let worst = (150..1_100)
        .step_by(3)
        .map(|hz| tone(part, f64::from(hz), 48_000.0))
        .fold(0.0, f64::max);
    let db = 20.0 * (worst / tone(part, key_hz(88), 48_000.0)).log10();
    println!("отражения {db:.1} дБ");
    assert!(db < -45.0, "{db}");
}
