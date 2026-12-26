//! Рамонь. Партии Ami на общих часах секвенсора.
mod score;

use super::*;
use crate::{sequencer::LOOP_STEPS, synth::CONCERT};
use Track::*;
use synth_engine::{
    BASE_KEY,
    ParamId::*,
    ambient::{Preset, Sends},
};

// Каналы 6–10 оставляем меню, шагам и погоде. На 11-м играет synth1.
const TOM: usize = CONCERT as usize + 1;
const CYMBAL: usize = TOM + 1;
const PIANO: usize = CYMBAL + 1;
const BELL: usize = PIANO + 1;
const _: () = assert!(BELL < synth_engine::TRACKS);
/// Арпеджио играет `Lead`: его ноты повторяет дилей.
pub(crate) const SENDS: Sends = Sends {
    reverb: &[Pad as u8, CONCERT, PIANO as u8, BELL as u8],
    delay: &[Lead as u8],
};

pub(crate) fn install(app: &mut App) {
    app.init_resource::<Song>()
        .init_resource::<Arrangement>()
        .add_systems(
            crate::ENTER_WORLD,
            |mut seq: ResMut<Sequencer>, clock: Res<Time<Audio>>| {
                seq.play(clock.now().0);
            },
        );
    let synth = Preset::Dusk
        .track()
        .with(Knob4, 13.0)
        .with(Knob6, 0.38)
        .with(AmpAttack, 0.48)
        .with(AmpRelease, 2.25)
        .with(Cutoff, 1150.0)
        .with(Level, -14.5);
    app.world_mut().resource_mut::<Song>().invite(synth);
}

#[derive(Resource)]
pub(crate) struct Arrangement {
    kits: [TrackKit; TRACKS],
    extra: [(usize, TrackKit); 4],
    free: [bool; TRACKS],
    last: Option<usize>,
    steps: Vec<Vec<score::Strike>>,
    tick: usize,
}

impl Default for Arrangement {
    fn default() -> Self {
        let kits = Track::ALL.map(|track| {
            let kit = track.first_sound().kit();
            match track {
                Kick => kit
                    .with(Knob1, 68.0)
                    .with(Knob2, 0.19)
                    .with(Knob3, 13.0)
                    .with(Knob5, 0.09)
                    .with(Level, -10.5),
                Snare => kit
                    .with(Knob1, 245.0)
                    .with(Knob2, 0.14)
                    .with(Knob3, 0.18)
                    .with(Knob4, 1450.0)
                    .with(Knob6, 4.0)
                    .with(Level, -14.0),
                Hat => TrackKit::new(MachineKind::Hat)
                    .with(Knob1, 320.0)
                    .with(Knob2, 0.055)
                    .with(Knob3, 6300.0)
                    .with(Level, -20.0)
                    .with(Pan, 0.14),
                Bass => kit
                    .with(Knob1, 3.0)
                    .with(Knob2, 0.0)
                    .with(Knob3, 12.0)
                    .with(Knob6, 0.29)
                    .with(Knob7, 0.12)
                    .with(Cutoff, 240.0)
                    .with(FilterDepth, 1.0)
                    .with(AmpAttack, 0.055)
                    .with(AmpRelease, 0.86)
                    .with(Level, -8.5),
                Lead => Preset::Felt
                    .track()
                    .with(Knob2, 0.14)
                    .with(AmpAttack, 0.025)
                    .with(AmpRelease, 1.1)
                    .with(Cutoff, 2200.0)
                    .with(Level, -9.0)
                    .with(Pan, -0.12),
                Pad => Preset::Strings
                    .track()
                    .with(Knob4, 17.0)
                    .with(AmpAttack, 0.92)
                    .with(AmpRelease, 3.4)
                    .with(Cutoff, 1450.0)
                    .with(Level, -13.0),
            }
        });
        let extra = [
            (
                TOM,
                TrackKit::new(MachineKind::Tom)
                    .with(Knob1, 158.0)
                    .with(Knob2, 0.28)
                    .with(Knob3, 4.0)
                    .with(Knob5, 0.11)
                    .with(Pan, -0.24)
                    .with(Level, -15.0),
            ),
            (
                CYMBAL,
                TrackKit::new(MachineKind::Cymbal)
                    .with(Knob1, 310.0)
                    .with(Knob2, 0.52)
                    .with(Knob3, 6100.0)
                    .with(Pan, 0.27)
                    .with(Level, -22.0),
            ),
            (
                PIANO,
                crate::concert::piano()
                    .with(AmpRelease, 1.45)
                    .with(Cutoff, 2800.0)
                    .with(Level, -14.0),
            ),
            (
                BELL,
                Preset::Bell
                    .track()
                    .with(Knob2, 1.7)
                    .with(Pan, -0.3)
                    .with(Level, -18.0),
            ),
        ];
        Self {
            kits,
            extra,
            free: [true; TRACKS],
            last: None,
            steps: score::arrange(),
            tick: 0,
        }
    }
}

impl Arrangement {
    pub(super) fn prepare(&mut self, song: &Song, sounds: &mut Sounds) {
        sounds.set_kit(CONCERT, song.kit(GUEST));
        for (channel, kit) in &self.extra {
            sounds.set_kit(*channel as u8, kit);
        }
        for i in 0..TRACKS {
            self.free[i] = song.is_track_empty(i);
            sounds.set_kit(
                i as u8,
                if self.free[i] {
                    &self.kits[i]
                } else {
                    song.kit(i)
                },
            );
        }
    }

    pub(super) fn play(&mut self, at: StepAt, sounds: &mut Sounds, beats: &mut Beats) {
        let advance = match self.last.replace(at.step) {
            None => at.step,
            Some(last) if at.step > last => at.step - last,
            Some(last) => LOOP_STEPS - last + at.step,
        };
        self.tick = (self.tick + advance) % self.steps.len();
        let step = step_seconds(at.bpm);
        for strike in &self.steps[self.tick] {
            let track = strike.track;
            let channel = if track == GUEST {
                CONCERT
            } else if track >= TOM || self.free[track] {
                track as u8
            } else {
                continue;
            };
            let start = at.seconds + strike.offset * step;
            let length = strike.length * step;
            sounds.press(channel, strike.key, strike.velocity, When::At(start));
            sounds.note_off(channel, strike.key, When::At(start + length));
            if track < TRACKS {
                beats.send(Beat {
                    track,
                    start,
                    step,
                    length,
                    loud: strike.velocity >= 0.7,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth::{
        MASTER_VOLUME,
        bank::tests::{loudness, wav},
    };
    use synth_engine::Event;

    #[test]
    fn entering_ramon_starts_at_ninety_and_leaves_room_for_cards() {
        use crate::state::StatePlugin;
        use bevy::state::app::StatesPlugin;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, StatePlugin))
            .init_resource::<Time<Audio>>()
            .init_resource::<Sequencer>()
            .add_message::<StepDue>()
            .add_plugins(SongPlugin);
        install(&mut app);
        for state in [GameState::Menu, GameState::Explore] {
            app.world_mut()
                .resource_mut::<NextState<GameState>>()
                .set(state);
            app.update();
        }
        let seq = app.world().resource::<Sequencer>();
        assert!(seq.is_playing());
        assert_eq!(seq.bpm(), 90);
        let phrases = Phrases::built_in();
        app.world_mut()
            .resource_mut::<Song>()
            .take_card(Bass.first_sound_index(), &phrases.of(Bass)[0]);
        app.world_mut().write_message(StepDue(StepAt {
            step: 0,
            seconds: 0.0,
            bpm: 90,
            shift: 0,
        }));
        app.update();
        let score = app.world().resource::<Arrangement>();
        assert!(!score.free[Bass.index()]);
        assert!(score.free[Lead.index()]);
        assert!(
            app.world()
                .resource::<Sounds>()
                .events()
                .iter()
                .any(|(_, event)| matches!(event, Event::NoteOn { track: CONCERT, .. }))
        );
    }

    fn perform() -> (Vec<(f64, Event)>, f64) {
        let mut app = App::new();
        install(&mut app);
        let mut score = app.world_mut().remove_resource::<Arrangement>().unwrap();
        let mut sounds = Sounds::default();
        score.prepare(app.world().resource::<Song>(), &mut sounds);
        let mut beats = Beats::default();
        let ticks: usize = score.steps.len();
        let seconds = step_seconds(90);
        for i in 0..=ticks {
            let at = StepAt {
                step: i % LOOP_STEPS,
                bpm: 90,
                shift: 0,
                seconds: i as f64 * seconds,
            };
            if i == ticks {
                let mut extra = Sounds::default();
                score.play(at, &mut extra, &mut beats);
                assert_eq!(score.tick, 0);
            } else {
                score.play(at, &mut sounds, &mut beats);
            }
        }
        let mut events: Vec<_> = sounds
            .events()
            .iter()
            .map(|&(when, event)| {
                (
                    match when {
                        When::At(t) => t,
                        _ => 0.0,
                    },
                    event,
                )
            })
            .collect();
        events.sort_by(|a, b| a.0.total_cmp(&b.0));
        (events, ticks as f64 * seconds)
    }

    #[test]
    fn full_score_releases_every_key_before_the_loop() {
        let (events, end) = perform();
        let mut active = std::collections::HashSet::new();
        let mut tracks = std::collections::HashSet::new();
        for (time, event) in events {
            assert!(time < end);
            match event {
                Event::NoteOn { track, key, .. } => {
                    tracks.insert(track);
                    assert!(active.insert((track, key)), "{time} {track} {key}");
                }
                Event::NoteOff { track, key } => assert!(active.remove(&(track, key))),
                _ => {}
            }
        }
        assert!(active.is_empty());
        assert_eq!(tracks.len(), TRACKS + 1 + 4);
        for track in [TOM, CYMBAL, PIANO, BELL] {
            assert!(tracks.contains(&(track as u8)));
        }
    }

    #[test]
    #[ignore = "пишет WAV"]
    fn save_ramon() {
        let (events, end) = perform();
        let audio = crate::concert::tests::render_with_sends(&events, end + 8.0, Some(SENDS));
        println!(
            "{end:.2} s, {:.1} LUFS, peak {}",
            loudness(&audio),
            audio.iter().flatten().fold(0.0_f32, |p, x| p.max(x.abs()))
        );
        let [left, right] = audio;
        let volume = MASTER_VOLUME.linear();
        let samples = left
            .into_iter()
            .zip(right)
            .flat_map(|(l, r)| [l * volume, r * volume]);
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/ramon");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("ramon.wav"), wav(samples)).unwrap();
    }
}
