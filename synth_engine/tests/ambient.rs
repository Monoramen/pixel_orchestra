use assert_no_alloc::{AllocDisabler, assert_no_alloc};
use synth_engine::{
    Engine, Event, TimedEvent,
    ambient::{self, Hall, Preset, Sends},
};

#[global_allocator]
static ALLOCATOR: AllocDisabler = AllocDisabler;

fn peak(samples: &[f32]) -> f32 {
    samples.iter().map(|x| x.abs()).fold(0.0, f32::max)
}

#[test]
fn every_channel_plays_and_releases() {
    let kit = ambient::kit();
    let rate = 24000;
    for (channel, preset) in Preset::ALL.into_iter().enumerate() {
        let mut engine = Engine::new(rate as f32);
        engine.load_kit(&kit);
        let key = if preset == Preset::Drone { 38 } else { 60 };
        let event = engine
            .decode_midi(&[0x90 | channel as u8, key, 100])
            .unwrap();
        let track = channel as u8;
        assert!(matches!(event, Event::NoteOn { track: t, key: k, .. } if t == track && k == key));
        let events = [
            TimedEvent { offset: 0, event },
            TimedEvent {
                offset: 4 * rate as u32,
                event: Event::NoteOff { track, key },
            },
        ];
        let mut l = vec![0.0; 12 * rate];
        let mut r = l.clone();
        assert_no_alloc(|| engine.process(&events, &mut l, &mut r));
        for samples in [&l, &r] {
            assert!(samples.iter().all(|x| x.is_finite()));
            assert!((0.001..1.0).contains(&peak(samples)), "{preset:?}");
            assert!(peak(&samples[11 * rate..]) < 1e-4, "{preset:?}");
        }
        println!(
            "{preset:?} peak {:.4} rms {:.4}",
            peak(&l),
            (l.iter().take(4 * rate).map(|x| x * x).sum::<f32>() / (4 * rate) as f32).sqrt()
        );
    }
}

#[test]
fn hall_diffuses_and_decays_across_blocks() {
    for rate in [44100, 48000, 96000] {
        let mut hall = Hall::new(rate as f32);
        let mut l = vec![0.0; 8 * rate];
        let mut r = l.clone();
        l[0] = 1.0;
        assert_no_alloc(|| {
            for (a, b) in l.chunks_mut(257).zip(r.chunks_mut(257)) {
                hall.process(a, b, 0.35);
            }
        });
        assert_eq!(l[0], 1.0);
        assert_ne!(l[1..rate], r[1..rate]);
        for samples in [&l, &r] {
            assert!(samples.iter().all(|x| x.is_finite()));
            assert!(peak(&samples[rate..2 * rate]) > 1e-5);
            assert!(peak(&samples[7 * rate..]) < 1e-5);
        }
    }
}

#[test]
fn ambience_touches_only_chosen_tracks_and_ignores_block_size() {
    let rate = 48_000;
    let render = |sends: Option<Sends>, block: usize| {
        let mut engine = match sends {
            Some(sends) => Engine::with_ambience(rate as f32, sends),
            None => Engine::new(rate as f32),
        };
        engine.load_kit(&ambient::kit());
        engine.process(
            &[TimedEvent {
                offset: 0,
                event: Event::NoteOn {
                    track: 0,
                    key: 60,
                    velocity: 0.8,
                },
            }],
            &mut [],
            &mut [],
        );
        let mut l = vec![0.0; 2 * rate];
        let mut r = l.clone();
        assert_no_alloc(|| {
            for (a, b) in l.chunks_mut(block).zip(r.chunks_mut(block)) {
                engine.process(&[], a, b);
            }
        });
        (l, r)
    };
    let dry = render(None, 512);
    assert!(peak(&dry.0) > 0.001);
    let elsewhere = Sends {
        reverb: &[1],
        delay: &[2],
    };
    assert_eq!(render(Some(elsewhere), 512), dry);
    let reverb = Sends {
        reverb: &[0],
        delay: &[],
    };
    let delay = Sends {
        reverb: &[],
        delay: &[0],
    };
    for sends in [reverb, delay] {
        let wet = render(Some(sends), 512);
        assert_ne!(wet, dry);
        assert_eq!(render(Some(sends), 77), wet);
    }
    assert_ne!(render(Some(reverb), 512), render(Some(delay), 512));
}
